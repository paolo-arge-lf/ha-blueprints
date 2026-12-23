//! The Extended Color Light on endpoint 1.
//!
//! `rs-matter` keeps the state of every cluster, saves it and restores it at
//! startup. This module describes the light to it and passes on each change.

use core::future::{Future, pending};

use log::info;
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
use rs_matter::dm::clusters::identify::{self, IdentifyHandler};
use rs_matter::dm::clusters::scenes::{ScenesHandler, ScenesState};
use rs_matter::dm::devices::DEV_TYPE_EXTENDED_COLOR_LIGHT;
use rs_matter::dm::{Async, AsyncHandler, Cluster, Dataver, Endpoint, EndptId};
use rs_matter::persist::VENDOR_KEYS_START;
use rs_matter::{Matter, clusters, devices, with};

pub const ENDPOINT_ID: EndptId = 1;

/// White from cool (6500 K) to warm (2000 K), in mireds.
const COLDEST_MIREDS: u16 = 153;
const WARMEST_MIREDS: u16 = 500;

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
    on_off: OnOffHandler<'a, OnOff, Level>,
    level: LevelControlHandler<'a, Level, OnOff>,
    color: ColorControlHandler<'a, Color, OnOff, Level>,
    scenes: &'a Scenes,
}

impl<'a> Light<'a> {
    pub fn new(scenes: &'a Scenes, mut rand: impl Rng) -> Self {
        Self {
            on_off: OnOffHandler::new(Dataver::new_rand(&mut rand), ENDPOINT_ID, ON_OFF_KEY, OnOff)
                .with_scene_invalidator(scenes),
            level: LevelControlHandler::new(
                Dataver::new_rand(&mut rand),
                ENDPOINT_ID,
                LEVEL_KEY,
                Level,
            )
            .with_scene_invalidator(scenes),
            color: ColorControlHandler::new(
                Dataver::new_rand(&mut rand),
                ENDPOINT_ID,
                COLOR_KEY,
                Color,
            )
            .with_scene_invalidator(scenes),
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
            Async(groups::GroupsHandler::new(Dataver::new_rand(&mut rand), matter).adapt()),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == identify::CLUSTER.id,
            Async(IdentifyHandler::new(Dataver::new_rand(&mut rand)).adapt()),
        )
        .chain(
            |e, c| e == ENDPOINT_ID && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
        )
    }
}

pub struct OnOff;

impl OnOffHooks for OnOff {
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
        info!("Light: {}", if on { "on" } else { "off" });
    }

    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}
}

pub struct Level;

impl LevelControlHooks for Level {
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
        info!("Light: level {level}");
        Ok(Some(level))
    }
}

/// Every way to set a color. The device type requires xy and color temperature,
/// and Home Assistant's color wheel uses hue and saturation.
const COLOR_FEATURES: u32 = color_decl::Feature::HUE_AND_SATURATION.bits()
    | color_decl::Feature::ENHANCED_HUE.bits()
    | color_decl::Feature::COLOR_LOOP.bits()
    | color_decl::Feature::XY.bits()
    | color_decl::Feature::COLOR_TEMPERATURE.bits();

pub struct Color;

impl ColorControlHooks for Color {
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
    const COLOR: Option<SetDeviceColor> = Some(SetDeviceColor::ColorTemperature { mireds: 250 });
    /// Matter uses the same bits for these as for the features.
    const COLOR_CAPABILITIES: ColorCapabilitiesBitmap =
        ColorCapabilitiesBitmap::from_bits_truncate(COLOR_FEATURES as u16);
    const COLOR_TEMP_PHYSICAL_MIN_MIREDS: u16 = COLDEST_MIREDS;
    const COLOR_TEMP_PHYSICAL_MAX_MIREDS: u16 = WARMEST_MIREDS;

    fn set_device_color(&self, target: SetDeviceColor) -> Result<(), ()> {
        info!("Light: color {target:?}");
        Ok(())
    }

    fn run<F: Fn(color_control::OutOfBandMessage)>(&self, _notify: F) -> impl Future<Output = ()> {
        pending()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
