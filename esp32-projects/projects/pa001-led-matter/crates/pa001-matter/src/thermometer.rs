//! The chip's temperature, as a sensor on endpoint 2.

use core::cell::RefCell;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use pa001_core::diag::TemperatureFilter;
use rs_matter::crypto::Rng;
use rs_matter::dm::clusters::decl::temperature_measurement::{
    AttributeId, ClusterHandler, FULL_CLUSTER, HandlerAdaptor,
};
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::clusters::identify::{self, IdentifyHandler};
use rs_matter::dm::devices::DEV_TYPE_TEMPERATURE_SENSOR;
use rs_matter::dm::{
    Async, AsyncHandler, ChainedHandler, Cluster, Dataver, Endpoint, EndptId, HandlerContext,
    ReadContext,
};
use rs_matter::error::Error;
use rs_matter::tlv::Nullable;
use rs_matter::{clusters, devices, with};

use crate::light::Identify;
use crate::panel::Panel;

pub const ENDPOINT_ID: EndptId = 2;

/// What the chip can measure, in 1/100 °C. Matter allows no values outside this.
const COLDEST: i16 = -1000;
const HOTTEST: i16 = 8000;

pub const ENDPOINT: Endpoint<'static> = Endpoint::new(
    ENDPOINT_ID,
    devices!(DEV_TYPE_TEMPERATURE_SENSOR),
    clusters!(
        desc::DescHandler::CLUSTER,
        identify::CLUSTER,
        Thermometer::CLUSTER,
    ),
);

/// The newest measurement, in 1/100 °C.
pub type Measurement = Signal<CriticalSectionRawMutex, i16>;

pub struct Thermometer<'a> {
    dataver: Dataver,
    measurement: &'a Measurement,
    filter: RefCell<TemperatureFilter>,
    identify: IdentifyHandler<Identify<'a>>,
}

impl<'a> Thermometer<'a> {
    pub fn new(measurement: &'a Measurement, panel: &'a Panel, mut rand: impl Rng) -> Self {
        Self {
            dataver: Dataver::new_rand(&mut rand),
            measurement,
            filter: RefCell::default(),
            identify: IdentifyHandler::new_with(
                Dataver::new_rand(&mut rand),
                Identify::new(panel, ENDPOINT_ID),
            ),
        }
    }

    /// Adds the sensor's clusters to `next`, which handles the other endpoints.
    pub fn handler<H: AsyncHandler + 'a>(
        &'a self,
        mut rand: impl Rng,
        next: H,
    ) -> impl AsyncHandler + 'a {
        ChainedHandler::new(
            |e, c| e == ENDPOINT_ID && c == Self::CLUSTER.id,
            Async(HandlerAdaptor(self)),
            next,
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

    fn reported(&self) -> Option<i16> {
        self.filter.borrow().last()
    }
}

impl ClusterHandler for Thermometer<'_> {
    const CLUSTER: Cluster<'static> = FULL_CLUSTER.with_attrs(with!(required)).with_cmds(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        loop {
            let measured = self.measurement.wait().await;
            let valid = (COLDEST..=HOTTEST).contains(&measured).then_some(measured);
            if self.filter.borrow_mut().update(valid) {
                let attribute = AttributeId::MeasuredValue as _;
                ctx.notify_attr_changed(ENDPOINT_ID, Self::CLUSTER.id, attribute);
            }
        }
    }

    fn measured_value(&self, _ctx: impl ReadContext) -> Result<Nullable<i16>, Error> {
        Ok(Nullable::new(self.reported()))
    }

    fn min_measured_value(&self, _ctx: impl ReadContext) -> Result<Nullable<i16>, Error> {
        Ok(Nullable::some(COLDEST))
    }

    fn max_measured_value(&self, _ctx: impl ReadContext) -> Result<Nullable<i16>, Error> {
        Ok(Nullable::some(HOTTEST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::WIFI;
    use embassy_futures::block_on;
    use embassy_futures::select::{Either, select};
    use rs_matter::Matter;
    use rs_matter::crypto::{Crypto, WeakTestOnlyRand, default_crypto};
    use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET};
    use rs_matter::dm::{EmptyHandler, Node};
    use rs_matter::im::{InteractionModel, InteractionModelState};
    use rs_matter::persist::MemKvBlobStore;
    use rs_matter::transport::MatterBuffers;
    use rs_matter::utils::init::InitMaybeUninit;
    use rs_matter::utils::timers::{Duration, Timer};

    /// Starts the sensor and runs `script` on it.
    fn run(script: impl AsyncFnOnce(&Thermometer, &Measurement)) {
        let matter: &Matter = Box::leak(Box::new_uninit()).init_with(Matter::init(
            &TEST_DEV_DET,
            WIFI.pairing().into(),
            &TEST_DEV_ATT,
            0,
        ));
        let kv = matter.kv(MemKvBlobStore::new());
        matter.startup(&kv).unwrap();

        let crypto = default_crypto(WeakTestOnlyRand::new_default(), DAC_PRIVKEY);
        let buffers =
            Box::leak(Box::<MatterBuffers>::new_uninit()).init_with(MatterBuffers::init());
        let state = Box::leak(Box::new(<InteractionModelState>::new()));
        let panel = Panel::new();
        let measurement = Measurement::new();
        let thermometer = Thermometer::new(&measurement, &panel, crypto.weak_rand().unwrap());
        let handler = thermometer.handler(crypto.weak_rand().unwrap(), EmptyHandler);
        let node = Node {
            endpoints: &[ENDPOINT],
        };
        let model = InteractionModel::new(matter, &crypto, buffers, (node, &handler), &kv, state);

        block_on(async {
            model.startup().await.unwrap();
            match select(model.run(), script(&thermometer, &measurement)).await {
                Either::First(result) => panic!("Matter stopped: {result:?}"),
                Either::Second(()) => {}
            }
        });
    }

    #[test]
    fn tells_matter_only_about_real_changes() {
        run(async |thermometer, measurement| {
            assert_eq!(thermometer.reported(), None);
            for (measured, reported, is_new) in [
                (4000, Some(4000), true),
                (4049, Some(4000), false),
                (4050, Some(4050), true),
                (4050, Some(4050), false),
                (-250, Some(-250), true),
                // The ends of the range, and just outside.
                (8000, Some(8000), true),
                (8001, None, true),
                (8100, None, false),
                (8000, Some(8000), true),
                (-1000, Some(-1000), true),
                (-1001, None, true),
                (i16::MIN, None, false),
                (-1000, Some(-1000), true),
            ] {
                // Matter sends a report when this version changes.
                let version = thermometer.dataver();
                measurement.signal(measured);
                Timer::after(Duration::from_millis(20)).await;
                assert_eq!(thermometer.reported(), reported, "{measured}");
                assert_eq!(thermometer.dataver() != version, is_new, "{measured}");
            }
        });
    }

    #[test]
    fn has_every_cluster_a_temperature_sensor_must_have() {
        // From TemperatureSensor.xml in the Matter 1.6 data model.
        const IDENTIFY: u32 = 0x0003;
        const DESCRIPTOR: u32 = 0x001d;
        const TEMPERATURE_MEASUREMENT: u32 = 0x0402;

        assert_eq!(ENDPOINT.device_types[0].dtype, 0x0302);
        for id in [IDENTIFY, DESCRIPTOR, TEMPERATURE_MEASUREMENT] {
            assert!(
                ENDPOINT.clusters.iter().any(|cluster| cluster.id == id),
                "cluster {id:#06x} is missing"
            );
        }
    }
}
