//! Connects the LED and SW1 with Matter.
//!
//! The LED and SW1 run in an interrupt, so they never wait for Matter. This is
//! everything that the two sides tell each other.

use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;

use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use log::{info, warn};
use pa001_core::color::{Color, Light, PRESETS, Rgb, Shade};
use pa001_core::gesture::{Action, Button};
use pa001_core::overlay::Signals;
use rs_matter::Matter;
use rs_matter::crypto::Crypto;
use rs_matter::persist::KvBlobStoreAccess;
use rs_matter::utils::timers::{Duration as TimerDuration, Instant, Timer};

/// How long SW1 opens pairing for. This is the shortest time Matter allows.
const PAIRING_SECS: u16 = 3 * 60;

/// How often to look for changes that nothing announces.
const CHECK_INTERVAL: TimerDuration = TimerDuration::from_millis(250);

/// When to save the number of restarts. A device that keeps crashing before this
/// doesn't wear out its flash.
const HEALTHY_AFTER: TimerDuration = TimerDuration::from_secs(if cfg!(test) { 1 } else { 30 });

/// How often to save the hours of use.
const SAVE_INTERVAL: TimerDuration = TimerDuration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy)]
struct State {
    light: Light,
    /// Time left to identify the light.
    identify: Duration,
    pairing_open: bool,
}

enum Request {
    OpenPairing,
    FactoryReset,
}

/// A change made with SW1, which Matter must follow.
pub(crate) struct Changes {
    pub toggle: Signal<CriticalSectionRawMutex, ()>,
    pub switch_on: Signal<CriticalSectionRawMutex, ()>,
    pub color: Signal<CriticalSectionRawMutex, Color>,
    /// Stands in for a controller.
    #[cfg(test)]
    pub level: Signal<CriticalSectionRawMutex, u8>,
}

pub struct Panel {
    state: Mutex<CriticalSectionRawMutex, State>,
    pub(crate) changes: Changes,
    request: Signal<CriticalSectionRawMutex, Request>,
    alive: AtomicBool,
}

impl Panel {
    /// Starts with the LED off, until Matter has loaded the last state.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                light: Light {
                    on: false,
                    level: 254,
                    color: PRESETS[3],
                },
                identify: Duration::ZERO,
                pairing_open: false,
            }),
            changes: Changes {
                toggle: Signal::new(),
                switch_on: Signal::new(),
                color: Signal::new(),
                #[cfg(test)]
                level: Signal::new(),
            },
            request: Signal::new(),
            alive: AtomicBool::new(false),
        }
    }

    pub fn light(&self) -> Light {
        self.state.lock(|state| state.light)
    }

    pub(crate) fn update_light(&self, change: impl FnOnce(&mut Light)) {
        self.update(|state| change(&mut state.light));
    }

    pub(crate) fn identify_for(&self, time: Duration) {
        self.update(|state| state.identify = time);
    }

    /// Whether [`Panel::serve`] has run since the last call.
    pub fn take_alive(&self) -> bool {
        self.alive.swap(false, Ordering::Relaxed)
    }

    /// Does what holding SW1 asks for, and saves the number of restarts and the
    /// hours of use. Returns when SW1 asks for a factory reset.
    pub async fn serve(
        &self,
        matter: &Matter<'_>,
        crypto: impl Crypto,
        kv: impl KvBlobStoreAccess,
    ) {
        let mut logged = None;
        let mut next_save = Instant::now() + HEALTHY_AFTER;
        loop {
            match select(self.request.wait(), Timer::after(CHECK_INTERVAL)).await {
                Either::First(Request::FactoryReset) => return,
                Either::First(Request::OpenPairing) => {
                    match matter.open_basic_comm_window(PAIRING_SECS, &crypto, &()) {
                        Ok(()) => info!("SW1: pairing is open for {PAIRING_SECS} s"),
                        // Such as when it is open already.
                        Err(error) => warn!("SW1: can't open pairing: {error:?}"),
                    }
                }
                Either::Second(()) => {}
            }
            let pairing_open = matter.comm_window_state().is_open();
            self.update(|state| state.pairing_open = pairing_open);
            self.alive.store(true, Ordering::Relaxed);

            if Instant::now() >= next_save {
                next_save += SAVE_INTERVAL;
                let saved = matter
                    .persist_reboot_count(&kv)
                    .and_then(|()| matter.persist_operational_hours(&kv));
                if let Err(error) = saved {
                    warn!("Can't save the restarts and hours: {error:?}");
                }
            }

            let light = self.light();
            if logged != Some(light) {
                info!("{light:?}");
                logged = Some(light);
            }
        }
    }

    fn update(&self, change: impl FnOnce(&mut State)) -> State {
        self.state.lock(|state| {
            change(state);
            *state
        })
    }
}

/// Reads SW1 and decides what the LED shows.
pub struct Controls<'a> {
    panel: &'a Panel,
    button: Button,
    frame: u32,
    shown: (Light, Shade),
}

impl<'a> Controls<'a> {
    /// `pressed` is whether SW1 is pressed already. That press does nothing.
    pub fn new(panel: &'a Panel, pressed: bool) -> Self {
        let light = panel.light();
        Self {
            panel,
            button: Button::new(pressed),
            frame: 0,
            shown: (light, light.shade()),
        }
    }

    /// Call every few milliseconds. Returns what to send to the LED.
    pub fn step(&mut self, pressed: bool, elapsed: Duration, uptime: Duration) -> Rgb {
        if let Some(action) = self.button.update(pressed, elapsed) {
            self.act(action);
        }
        let state = self
            .panel
            .update(|state| state.identify = state.identify.saturating_sub(elapsed));
        let signals = Signals {
            holding: self.button.holding(),
            identifying: !state.identify.is_zero(),
            pairing_open: state.pairing_open,
        };

        let light = signals.apply(state.light, uptime);
        if light != self.shown.0 {
            self.shown = (light, light.shade());
        }
        self.frame = self.frame.wrapping_add(1);
        self.shown.1.frame(self.frame)
    }

    fn act(&self, action: Action) {
        match action {
            Action::Toggle => self.panel.changes.toggle.signal(()),
            Action::NextColor => {
                let light = self
                    .panel
                    .update(|state| state.light.color = state.light.color.next_preset())
                    .light;
                self.panel.changes.color.signal(light.color);
                if !light.on {
                    self.panel.changes.switch_on.signal(());
                }
            }
            Action::OpenPairing => self.panel.request.signal(Request::OpenPairing),
            Action::FactoryReset => self.panel.request.signal(Request::FactoryReset),
        }
    }
}
