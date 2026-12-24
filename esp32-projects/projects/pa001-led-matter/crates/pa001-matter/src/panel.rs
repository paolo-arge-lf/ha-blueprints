//! Connects the LED and SW1 with Matter.
//!
//! The LED and SW1 run in an interrupt, so they never wait for Matter. This is
//! everything that the two sides tell each other.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use core::time::Duration;

use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use log::{info, warn};
use pa001_core::color::{Light, PRESETS, Rgb, Shade};
use pa001_core::gesture::{Action, Button};
use pa001_core::overlay::Signals;
use rs_matter::Matter;
use rs_matter::crypto::Crypto;
use rs_matter::dm::EndptId;
use rs_matter::persist::{KvBlobStoreAccess, Persist, REBOOT_COUNT_KEY};
use rs_matter::utils::timers::{Duration as TimerDuration, Instant, Timer};

use crate::identity::VERSION_KEY;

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
    /// Time left to identify the device, by the endpoint that was asked to. The
    /// root endpoint can't be asked.
    identify: [Duration; 3],
    pairing_open: bool,
}

enum Request {
    OpenPairing,
    FactoryReset,
}

/// What SW1 asks for. Matter does it, which also updates the LED. Matter can be
/// busy with something else, so these also hold several presses.
pub(crate) struct Changes {
    pub power: Signal<CriticalSectionRawMutex, Power>,
    /// How many presets to go forward.
    pub color: Signal<CriticalSectionRawMutex, u8>,
    /// Stands in for a controller.
    #[cfg(test)]
    pub level: Signal<CriticalSectionRawMutex, u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Power {
    On,
    Off,
    Toggle,
}

impl Power {
    /// Both changes as one, or `None` if they cancel out.
    fn then(self, next: Self) -> Option<Self> {
        match (self, next) {
            (_, Self::On | Self::Off) => Some(next),
            (Self::On, Self::Toggle) => Some(Self::Off),
            (Self::Off, Self::Toggle) => Some(Self::On),
            (Self::Toggle, Self::Toggle) => None,
        }
    }
}

pub struct Panel {
    state: Mutex<CriticalSectionRawMutex, State>,
    pub(crate) changes: Changes,
    request: Signal<CriticalSectionRawMutex, Request>,
    alive: AtomicBool,
    led_errors: AtomicU32,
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
                identify: [Duration::ZERO; 3],
                pairing_open: false,
            }),
            changes: Changes {
                power: Signal::new(),
                color: Signal::new(),
                #[cfg(test)]
                level: Signal::new(),
            },
            request: Signal::new(),
            alive: AtomicBool::new(false),
            led_errors: AtomicU32::new(0),
        }
    }

    pub fn light(&self) -> Light {
        self.state.lock(|state| state.light)
    }

    pub(crate) fn update_light(&self, change: impl FnOnce(&mut Light)) {
        self.update(|state| change(&mut state.light));
    }

    pub(crate) fn identify_for(&self, endpoint: EndptId, time: Duration) {
        self.update(|state| state.identify[usize::from(endpoint)] = time);
    }

    /// Whether [`Panel::serve`] has run since the last call.
    pub fn take_alive(&self) -> bool {
        self.alive.swap(false, Ordering::Relaxed)
    }

    pub fn count_led_error(&self) {
        self.led_errors.fetch_add(1, Ordering::Relaxed);
    }

    /// How often updating the LED failed.
    pub fn led_errors(&self) -> u32 {
        self.led_errors.load(Ordering::Relaxed)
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
        let mut restarts_saved = false;
        let mut next_save = Instant::now() + HEALTHY_AFTER;
        loop {
            match select(self.request.wait(), Timer::after(CHECK_INTERVAL)).await {
                Either::First(Request::FactoryReset) => {
                    // `rs-matter` forgets everything else in a factory reset.
                    for key in [REBOOT_COUNT_KEY, VERSION_KEY] {
                        if let Err(error) = Persist::new(&kv).remove(key) {
                            warn!("Can't forget {key:#x}: {error:?}");
                        }
                    }
                    return;
                }
                Either::First(Request::OpenPairing) => {
                    // `()` because nothing here can reach Matter's subscriptions.
                    // Controllers still find the open device, but one that
                    // watches the window itself isn't told.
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
                next_save = Instant::now() + SAVE_INTERVAL;
                if !restarts_saved {
                    match matter.persist_reboot_count(&kv) {
                        Ok(()) => restarts_saved = true,
                        Err(error) => warn!("Can't save the restarts: {error:?}"),
                    }
                }
                if let Err(error) = matter.persist_operational_hours(&kv) {
                    warn!("Can't save the hours: {error:?}");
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
        let state = self.panel.update(|state| {
            for left in &mut state.identify {
                *left = left.saturating_sub(elapsed);
            }
        });
        let signals = Signals {
            holding: self.button.holding(),
            identifying: state.identify.iter().any(|left| !left.is_zero()),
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
            Action::Toggle => self.change_power(Power::Toggle),
            Action::NextColor => {
                let color = &self.panel.changes.color;
                color.signal(color.try_take().unwrap_or(0).wrapping_add(1));
                self.change_power(Power::On);
            }
            Action::OpenPairing => self.panel.request.signal(Request::OpenPairing),
            Action::FactoryReset => self.panel.request.signal(Request::FactoryReset),
        }
    }

    /// Adds to what Matter hasn't done yet. Matter can't run in the middle of
    /// this, because this runs in an interrupt.
    fn change_power(&self, change: Power) {
        let power = &self.panel.changes.power;
        let change = match power.try_take() {
            Some(waiting) => waiting.then(change),
            None => Some(change),
        };
        if let Some(change) = change {
            power.signal(change);
        }
    }
}
