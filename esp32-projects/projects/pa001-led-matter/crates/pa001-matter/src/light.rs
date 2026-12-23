//! The Extended Color Light on endpoint 1.
//!
//! `rs-matter` keeps the state of every cluster, saves it and restores it at
//! startup. This module describes the light to it, and passes changes between it
//! and the panel.

use core::time::Duration;

use embassy_futures::select::{Either, select};
use log::info;
use pa001_core::color::{self, PRESETS};
use rs_matter::crypto::Rng;
use rs_matter::dm::clusters::app::color_control::{
    self, ColorCapabilitiesBitmap, ColorControlHandler, ColorControlHooks, SetDeviceColor,
};
use rs_matter::dm::clusters::app::level_control::{
    self, LevelControlHandler, LevelControlHooks, OptionsBitmap,
};
use rs_matter::dm::clusters::app::on_off::{self, EffectVariantEnum, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::decl::{
    color_control as color_decl, level_control as level_decl, on_off as on_off_decl,
    scenes_management,
};
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::clusters::groups::{self, ClusterHandler as _};
use rs_matter::dm::clusters::identify::{
    self, EffectIdentifierEnum, IdentifyAction, IdentifyHandler, IdentifyHooks, IdentifyTypeEnum,
};
use rs_matter::dm::clusters::scenes::{ScenesHandler, ScenesState};
use rs_matter::dm::devices::DEV_TYPE_EXTENDED_COLOR_LIGHT;
use rs_matter::dm::{Async, AsyncHandler, Cluster, Dataver, Endpoint, EndptId};
use rs_matter::persist::VENDOR_KEYS_START;
use rs_matter::{Matter, clusters, devices, with};

use crate::panel::Panel;

pub const ENDPOINT_ID: EndptId = 1;

/// White from cool (6500 K) to warm (2000 K), in mireds.
const COLDEST_MIREDS: u16 = 153;
const WARMEST_MIREDS: u16 = 500;

/// How long to blink for an effect, such as a controller's "okay".
const EFFECT_TIME: Duration = Duration::from_secs(2);

/// Where the state is saved. Changing these loses the saved state.
const ON_OFF_KEY: u16 = VENDOR_KEYS_START + 0x10;
const COLOR_KEY: u16 = VENDOR_KEYS_START + 0x11;
const LEVEL_KEY: u16 = VENDOR_KEYS_START + 0x12;

/// Scenes the light can remember. Each paired controller can use almost half.
pub type Scenes = ScenesState<16>;

pub const ENDPOINT: Endpoint<'static> = Endpoint::new(
    ENDPOINT_ID,
    devices!(DEV_TYPE_EXTENDED_COLOR_LIGHT),
    clusters!(
        desc::DescHandler::CLUSTER,
        identify::CLUSTER,
        groups::GroupsHandler::CLUSTER,
        scenes_management::FULL_CLUSTER,
        OnOff::CLUSTER,
        Level::CLUSTER,
        Color::CLUSTER,
    ),
);

pub struct Light<'a> {
    on_off: OnOffHandler<'a, OnOff<'a>, Level<'a>>,
    level: LevelControlHandler<'a, Level<'a>, OnOff<'a>>,
    color: ColorControlHandler<'a, Color<'a>, OnOff<'a>, Level<'a>>,
    identify: IdentifyHandler<Identify<'a>>,
    scenes: &'a Scenes,
}

impl<'a> Light<'a> {
    pub fn new(panel: &'a Panel, scenes: &'a Scenes, mut rand: impl Rng) -> Self {
        Self {
            on_off: OnOffHandler::new(
                Dataver::new_rand(&mut rand),
                ENDPOINT_ID,
                ON_OFF_KEY,
                OnOff(panel),
            )
            .with_scene_invalidator(scenes),
            level: LevelControlHandler::new(
                Dataver::new_rand(&mut rand),
                ENDPOINT_ID,
                LEVEL_KEY,
                Level(panel),
            )
            .with_scene_invalidator(scenes),
            color: ColorControlHandler::new(
                Dataver::new_rand(&mut rand),
                ENDPOINT_ID,
                COLOR_KEY,
                Color(panel),
            )
            .with_scene_invalidator(scenes),
            identify: IdentifyHandler::new_with(Dataver::new_rand(&mut rand), Identify(panel)),
            scenes,
        }
    }

    /// Adds the light's clusters to `next`, which handles the other endpoints.
    pub fn handler<H: AsyncHandler + 'a>(
        &'a self,
        matter: &'a Matter<'a>,
        mut rand: impl Rng,
        next: H,
    ) -> impl AsyncHandler + 'a {
        // Dimming to zero switches the light off, and so on.
        self.on_off.init(Some(&self.level));
        self.level.init(Some(&self.on_off));
        self.color.init(Some(&self.on_off));

        let scenes = ScenesHandler::new(
            Dataver::new_rand(&mut rand),
            matter,
            self.scenes,
            (&self.on_off, (&self.level, (&self.color, ()))),
        );

        rs_matter::dm::ChainedHandler::new(
            |e, c| e == ENDPOINT_ID && c == OnOff::CLUSTER.id,
            Async(on_off::HandlerAdaptor(&self.on_off)),
            next,
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == Level::CLUSTER.id,
            Async(level_control::HandlerAdaptor(&self.level)),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == Color::CLUSTER.id,
            Async(color_control::HandlerAdaptor(&self.color)),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == scenes_management::FULL_CLUSTER.id,
            scenes.adapt(),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == groups::GroupsHandler::CLUSTER.id,
            Async(
                groups::GroupsHandler::new_with_identify(
                    Dataver::new_rand(&mut rand),
                    matter,
                    &self.identify,
                )
                .adapt(),
            ),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == identify::CLUSTER.id,
            Async(identify::HandlerAdaptor(&self.identify)),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
        )
    }
}

pub struct OnOff<'a>(&'a Panel);

impl OnOffHooks for OnOff<'_> {
    const CLUSTER: Cluster<'static> = on_off_decl::FULL_CLUSTER
        .with_features(on_off_decl::Feature::LIGHTING.bits())
        .with_attrs(with!(
            required;
            on_off_decl::AttributeId::OnOff
                | on_off_decl::AttributeId::GlobalSceneControl
                | on_off_decl::AttributeId::OnTime
                | on_off_decl::AttributeId::OffWaitTime
                | on_off_decl::AttributeId::StartUpOnOff
        ))
        .with_cmds(with!(
            on_off_decl::CommandId::Off
                | on_off_decl::CommandId::On
                | on_off_decl::CommandId::Toggle
                | on_off_decl::CommandId::OffWithEffect
                | on_off_decl::CommandId::OnWithRecallGlobalScene
                | on_off_decl::CommandId::OnWithTimedOff
        ));

    fn set_on_off(&self, on: bool) {
        self.0.update_light(|light| light.on = on);
    }

    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}

    async fn run<F: Fn(on_off::OutOfBandMessage)>(&self, notify: F) {
        let changes = &self.0.changes;
        loop {
            let message = match select(changes.toggle.wait(), changes.switch_on.wait()).await {
                Either::First(()) => on_off::OutOfBandMessage::Toggle,
                Either::Second(()) => on_off::OutOfBandMessage::On,
            };
            info!("SW1: {message:?}");
            notify(message);
        }
    }
}

pub struct Level<'a>(&'a Panel);

impl LevelControlHooks for Level<'_> {
    const MIN_LEVEL: u8 = 1;
    const MAX_LEVEL: u8 = 254;
    const FASTEST_RATE: u8 = 50;
    const CURRENT_LEVEL: Option<u8> = Some(Self::MAX_LEVEL);
    const OPTIONS: OptionsBitmap = OptionsBitmap::empty();
    const CLUSTER: Cluster<'static> = level_decl::FULL_CLUSTER
        .with_features(level_decl::Feature::LIGHTING.bits() | level_decl::Feature::ON_OFF.bits())
        .with_attrs(with!(
            required;
            level_decl::AttributeId::CurrentLevel
                | level_decl::AttributeId::RemainingTime
                | level_decl::AttributeId::MinLevel
                | level_decl::AttributeId::MaxLevel
                | level_decl::AttributeId::OnOffTransitionTime
                | level_decl::AttributeId::OnLevel
                | level_decl::AttributeId::OnTransitionTime
                | level_decl::AttributeId::OffTransitionTime
                | level_decl::AttributeId::DefaultMoveRate
                | level_decl::AttributeId::Options
                | level_decl::AttributeId::StartUpCurrentLevel
        ))
        .with_cmds(with!(
            level_decl::CommandId::MoveToLevel
                | level_decl::CommandId::Move
                | level_decl::CommandId::Step
                | level_decl::CommandId::Stop
                | level_decl::CommandId::MoveToLevelWithOnOff
                | level_decl::CommandId::MoveWithOnOff
                | level_decl::CommandId::StepWithOnOff
                | level_decl::CommandId::StopWithOnOff
        ));

    fn set_device_level(&self, level: u8) -> Result<Option<u8>, ()> {
        self.0.update_light(|light| light.level = level);
        Ok(Some(level))
    }

    #[cfg(test)]
    async fn run<F: Fn(level_control::OutOfBandMessage)>(&self, notify: F) {
        loop {
            let level = self.0.changes.level.wait().await;
            notify(level_control::OutOfBandMessage::MoveToLevel {
                with_on_off: true,
                level,
                transition_time: None,
                options_mask: OptionsBitmap::empty(),
                options_override: OptionsBitmap::empty(),
            });
        }
    }
}

/// Every way to set a color. The device type requires xy and color temperature,
/// and Home Assistant's color wheel uses hue and saturation.
const COLOR_FEATURES: u32 = color_decl::Feature::HUE_AND_SATURATION.bits()
    | color_decl::Feature::ENHANCED_HUE.bits()
    | color_decl::Feature::COLOR_LOOP.bits()
    | color_decl::Feature::XY.bits()
    | color_decl::Feature::COLOR_TEMPERATURE.bits();

pub struct Color<'a>(&'a Panel);

impl ColorControlHooks for Color<'_> {
    const CLUSTER: Cluster<'static> = color_decl::FULL_CLUSTER
        .with_features(COLOR_FEATURES)
        .with_attrs(with!(
            required;
            color_decl::AttributeId::CurrentHue
                | color_decl::AttributeId::CurrentSaturation
                | color_decl::AttributeId::RemainingTime
                | color_decl::AttributeId::CurrentX
                | color_decl::AttributeId::CurrentY
                | color_decl::AttributeId::ColorTemperatureMireds
                | color_decl::AttributeId::ColorMode
                | color_decl::AttributeId::Options
                | color_decl::AttributeId::NumberOfPrimaries
                | color_decl::AttributeId::EnhancedCurrentHue
                | color_decl::AttributeId::EnhancedColorMode
                | color_decl::AttributeId::ColorLoopActive
                | color_decl::AttributeId::ColorLoopDirection
                | color_decl::AttributeId::ColorLoopTime
                | color_decl::AttributeId::ColorLoopStartEnhancedHue
                | color_decl::AttributeId::ColorLoopStoredEnhancedHue
                | color_decl::AttributeId::ColorCapabilities
                | color_decl::AttributeId::ColorTempPhysicalMinMireds
                | color_decl::AttributeId::ColorTempPhysicalMaxMireds
                | color_decl::AttributeId::CoupleColorTempToLevelMinMireds
                | color_decl::AttributeId::StartUpColorTemperatureMireds
        ))
        .with_cmds(with!(
            color_decl::CommandId::MoveToHue
                | color_decl::CommandId::MoveHue
                | color_decl::CommandId::StepHue
                | color_decl::CommandId::MoveToSaturation
                | color_decl::CommandId::MoveSaturation
                | color_decl::CommandId::StepSaturation
                | color_decl::CommandId::MoveToHueAndSaturation
                | color_decl::CommandId::MoveToColor
                | color_decl::CommandId::MoveColor
                | color_decl::CommandId::StepColor
                | color_decl::CommandId::MoveToColorTemperature
                | color_decl::CommandId::EnhancedMoveToHue
                | color_decl::CommandId::EnhancedMoveHue
                | color_decl::CommandId::EnhancedStepHue
                | color_decl::CommandId::EnhancedMoveToHueAndSaturation
                | color_decl::CommandId::ColorLoopSet
                | color_decl::CommandId::StopMoveStep
                | color_decl::CommandId::MoveColorTemperature
                | color_decl::CommandId::StepColorTemperature
        ));
    const COLOR: Option<SetDeviceColor> = Some(to_matter(PRESETS[3]));
    /// Matter uses the same bits for these as for the features.
    const COLOR_CAPABILITIES: ColorCapabilitiesBitmap =
        ColorCapabilitiesBitmap::from_bits_truncate(COLOR_FEATURES as u16);
    const COLOR_TEMP_PHYSICAL_MIN_MIREDS: u16 = COLDEST_MIREDS;
    const COLOR_TEMP_PHYSICAL_MAX_MIREDS: u16 = WARMEST_MIREDS;

    fn set_device_color(&self, target: SetDeviceColor) -> Result<(), ()> {
        self.0
            .update_light(|light| light.color = from_matter(target));
        Ok(())
    }

    async fn run<F: Fn(color_control::OutOfBandMessage)>(&self, notify: F) {
        loop {
            let color = self.0.changes.color.wait().await;
            info!("SW1: {color:?}");
            notify(color_control::OutOfBandMessage::Update(to_matter(color)));
        }
    }
}

const fn to_matter(color: color::Color) -> SetDeviceColor {
    match color {
        color::Color::HueSaturation { hue, saturation } => SetDeviceColor::HueSaturation {
            enhanced_hue: hue,
            saturation,
        },
        color::Color::Xy { x, y } => SetDeviceColor::Xy { x, y },
        color::Color::Temperature { mireds } => SetDeviceColor::ColorTemperature { mireds },
    }
}

const fn from_matter(color: SetDeviceColor) -> color::Color {
    match color {
        SetDeviceColor::HueSaturation {
            enhanced_hue,
            saturation,
        } => color::Color::HueSaturation {
            hue: enhanced_hue,
            saturation,
        },
        SetDeviceColor::Xy { x, y } => color::Color::Xy { x, y },
        SetDeviceColor::ColorTemperature { mireds } => color::Color::Temperature { mireds },
    }
}

pub struct Identify<'a>(&'a Panel);

impl IdentifyHooks for Identify<'_> {
    fn identify_type(&self) -> IdentifyTypeEnum {
        IdentifyTypeEnum::LightOutput
    }

    fn identify(&self, action: IdentifyAction) {
        self.0.identify_for(match action {
            IdentifyAction::Time(seconds) => Duration::from_secs(seconds.into()),
            IdentifyAction::Effect(
                EffectIdentifierEnum::StopEffect | EffectIdentifierEnum::FinishEffect,
                _,
            )
            | IdentifyAction::Cancel => Duration::ZERO,
            IdentifyAction::Effect(..) => EFFECT_TIME,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use embassy_futures::block_on;
    use pa001_core::color::Rgb;
    use rs_matter::crypto::{Crypto, WeakTestOnlyRand, default_crypto};
    use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET};
    use rs_matter::dm::{EmptyHandler, Node};
    use rs_matter::im::{InteractionModel, InteractionModelState};
    use rs_matter::persist::MemKvBlobStore;
    use rs_matter::transport::MatterBuffers;
    use rs_matter::utils::init::InitMaybeUninit;
    use rs_matter::utils::timers::{Duration as TimerDuration, Timer};

    use crate::identity::WIFI;
    use crate::panel::Controls;

    const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    /// The light with everything around it but the network and the chip.
    struct Device<'a> {
        matter: &'a Matter<'a>,
        panel: &'a Panel,
        light: &'a Light<'a>,
        controls: Controls<'a>,
        uptime: Duration,
    }

    impl Device<'_> {
        /// Presses or releases SW1 for some simulated time, then gives Matter
        /// time to react. Returns what the LED showed.
        async fn sw1(&mut self, pressed: bool, time: Duration) -> Vec<Rgb> {
            let sample = Duration::from_millis(4);
            let mut shown = vec![];
            for _ in 0..time.as_millis() / sample.as_millis() {
                self.uptime += sample;
                shown.push(self.controls.step(pressed, sample, self.uptime));
            }
            Timer::after(TimerDuration::from_millis(20)).await;
            shown
        }

        async fn press_once(&mut self) {
            self.sw1(true, Duration::from_millis(100)).await;
            self.sw1(false, Duration::from_millis(500)).await;
        }

        async fn press_twice(&mut self) {
            self.sw1(true, Duration::from_millis(100)).await;
            self.sw1(false, Duration::from_millis(100)).await;
            self.press_once().await;
        }

        async fn led(&mut self) -> Rgb {
            self.sw1(false, Duration::from_millis(4)).await[0]
        }
    }

    /// Starts the device with what `store` holds and runs `script` on it.
    fn run(store: &MemKvBlobStore, script: impl AsyncFnOnce(&mut Device)) {
        let matter: &Matter = Box::leak(Box::new_uninit()).init_with(Matter::init(
            &TEST_DEV_DET,
            WIFI.pairing().into(),
            &TEST_DEV_ATT,
            0,
        ));
        let kv = matter.kv(store.clone());
        matter.startup(&kv).unwrap();

        let crypto = default_crypto(WeakTestOnlyRand::new_default(), DAC_PRIVKEY);
        let buffers =
            Box::leak(Box::<MatterBuffers>::new_uninit()).init_with(MatterBuffers::init());
        let state = Box::leak(Box::new(<InteractionModelState>::new()));
        let scenes = Box::leak(Box::new_uninit()).init_with(Scenes::init());
        let panel: &Panel = Box::leak(Box::new(Panel::new()));
        let light: &Light = Box::leak(Box::new(Light::new(
            panel,
            scenes,
            crypto.weak_rand().unwrap(),
        )));
        let handler = light.handler(matter, crypto.weak_rand().unwrap(), EmptyHandler);
        let node = Node {
            endpoints: &[ENDPOINT],
        };
        let model = InteractionModel::new(matter, &crypto, buffers, (node, &handler), &kv, state);

        block_on(async {
            model.startup().await.unwrap();
            let mut device = Device {
                matter,
                panel,
                light,
                controls: Controls::new(panel, false),
                uptime: Duration::ZERO,
            };
            let script = async {
                Timer::after(TimerDuration::from_millis(20)).await;
                script(&mut device).await;
            };
            match select(model.run(), script).await {
                Either::First(result) => panic!("Matter stopped: {result:?}"),
                Either::Second(()) => {}
            }
        });
    }

    #[test]
    fn a_press_toggles_the_light_in_matter_and_on_the_led() {
        run(&MemKvBlobStore::new(), async |device| {
            assert!(!device.light.on_off.on_off());
            assert_eq!(device.led().await, DARK);

            device.press_once().await;
            assert!(device.light.on_off.on_off());
            assert_ne!(device.led().await, DARK);

            device.press_once().await;
            assert!(!device.light.on_off.on_off());
            assert_eq!(device.led().await, DARK);
        });
    }

    #[test]
    fn letting_go_after_a_start_does_nothing() {
        run(&MemKvBlobStore::new(), async |device| {
            device.controls = Controls::new(device.panel, true);
            device.sw1(true, Duration::from_millis(300)).await;
            device.sw1(false, Duration::from_millis(500)).await;
            assert!(!device.light.on_off.on_off());

            device.press_once().await;
            assert!(device.light.on_off.on_off());
        });
    }

    #[test]
    fn color_brightness_and_power_survive_a_restart() {
        let store = MemKvBlobStore::new();
        let mut before = None;
        run(&store, async |device| {
            // Switches the light on, then goes to the second color.
            device.press_twice().await;
            assert!(device.light.on_off.on_off());
            assert_eq!(device.panel.light().color, PRESETS[0]);
            device.press_twice().await;
            assert_eq!(device.panel.light().color, PRESETS[1]);
            let Rgb { r, g, b } = device.led().await;
            assert!(g > 50 && r < 2 && b < 2, "{r} {g} {b}");

            before = Some(device.panel.light());
            // Matter saves changes after three seconds, to spare the flash.
            Timer::after(TimerDuration::from_millis(3500)).await;
        });
        run(&store, async |device| {
            assert_eq!(Some(device.panel.light()), before);
            assert!(device.light.on_off.on_off());
        });
        // A new device is off and white.
        run(&MemKvBlobStore::new(), async |device| {
            assert_eq!(device.panel.light().color, PRESETS[3]);
            assert!(!device.light.on_off.on_off());
        });
    }

    #[test]
    fn brightness_survives_a_power_cut_while_off() {
        let store = MemKvBlobStore::new();
        let mut on = None;
        run(&store, async |device| {
            device.panel.changes.level.signal(44);
            Timer::after(TimerDuration::from_millis(500)).await;
            on = Some(device.panel.light());
            assert_eq!(on.map(|light| (light.on, light.level)), Some((true, 44)));
            device.press_once().await;
            assert!(!device.panel.light().on);
            Timer::after(TimerDuration::from_millis(3500)).await;
        });
        run(&store, async |device| {
            assert!(!device.panel.light().on);
            device.press_once().await;
            assert_eq!(Some(device.panel.light()), on);
        });
    }

    #[test]
    fn holding_sw1_opens_pairing_and_then_resets() {
        let store = MemKvBlobStore::new();
        run(&store, async |device| {
            assert_eq!(device.matter.reboot_count(), 1);
            let crypto = default_crypto(WeakTestOnlyRand::new_default(), DAC_PRIVKEY);
            let kv = device.matter.kv(store.clone());
            let serve = device.panel.serve(device.matter, &crypto, kv);
            let hold = async {
                assert!(!device.matter.comm_window_state().is_open());
                let shown = device.sw1(true, Duration::from_secs(7)).await;
                assert_eq!(shown[1000], DARK, "4 s: nothing yet");
                assert!(
                    shown[1300..]
                        .iter()
                        .any(|c| c.g > 20 && c.b > 20 && c.r == 0)
                );
                assert!(!device.matter.comm_window_state().is_open(), "too early");

                device.sw1(false, Duration::from_millis(100)).await;
                // Also long enough to save the number of restarts.
                Timer::after(TimerDuration::from_millis(1300)).await;
                assert!(device.matter.comm_window_state().is_open());
                let shown = device.sw1(false, Duration::from_secs(4)).await;
                assert!(shown.iter().any(|c| c.g > 5 && c.b > 5 && c.r == 0));
                assert!(!device.light.on_off.on_off(), "holds never toggle");

                let shown = device.sw1(true, Duration::from_secs(12)).await;
                assert!(shown[2600..].iter().all(|c| c.g == 0 && c.b == 0));
                assert!(shown[2600..].iter().any(|c| c.r > 50));
                device.sw1(false, Duration::from_millis(100)).await;
                Timer::after(TimerDuration::from_secs(2)).await;
            };
            match select(serve, hold).await {
                Either::First(()) => {}
                Either::Second(()) => panic!("no factory reset"),
            }
        });
        run(&store, async |device| {
            assert_eq!(device.matter.reboot_count(), 2);
        });
    }

    #[test]
    fn identifying_blinks_and_then_shows_the_light_again() {
        run(&MemKvBlobStore::new(), async |device| {
            let blinks = |shown: &[Rgb]| {
                let starts = |w: &&[Rgb]| w[0] == DARK && w[1] != DARK;
                shown.windows(2).filter(starts).count()
            };
            Identify(device.panel).identify(IdentifyAction::Time(5));
            let shown = device.sw1(false, Duration::from_secs(8)).await;
            assert!((4..=6).contains(&blinks(&shown)), "{}", blinks(&shown));
            assert_eq!(shown.last(), Some(&DARK));

            Identify(device.panel).identify(IdentifyAction::Time(60));
            Identify(device.panel).identify(IdentifyAction::Cancel);
            let shown = device.sw1(false, Duration::from_secs(3)).await;
            assert_eq!(blinks(&shown), 0);
        });
    }

    #[test]
    fn announces_the_same_color_features_everywhere() {
        let capabilities = Color::COLOR_CAPABILITIES.bits();
        assert_eq!(u32::from(capabilities), Color::CLUSTER.feature_map);
    }

    #[test]
    fn has_every_cluster_an_extended_color_light_must_have() {
        // From ExtendedColorLight.xml in the Matter 1.6 data model.
        const IDENTIFY: u32 = 0x0003;
        const GROUPS: u32 = 0x0004;
        const ON_OFF: u32 = 0x0006;
        const LEVEL_CONTROL: u32 = 0x0008;
        const DESCRIPTOR: u32 = 0x001d;
        const SCENES_MANAGEMENT: u32 = 0x0062;
        const COLOR_CONTROL: u32 = 0x0300;

        assert_eq!(ENDPOINT.device_types[0].dtype, 0x010d);
        for id in [
            IDENTIFY,
            GROUPS,
            ON_OFF,
            LEVEL_CONTROL,
            DESCRIPTOR,
            SCENES_MANAGEMENT,
            COLOR_CONTROL,
        ] {
            assert!(
                ENDPOINT.clusters.iter().any(|cluster| cluster.id == id),
                "cluster {id:#06x} is missing"
            );
        }
    }
}
