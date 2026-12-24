//! Writes the board's role in the Thread network to the log.

use core::future::pending;

use embassy_time::Timer;
use log::info;
use pa001_matter::health::LOG_INTERVAL;
use rs_matter_embassy::matter::dm::clusters::gen_diag::NetifDiag;
use rs_matter_embassy::matter::dm::networks::NetChangeNotif;
use rs_matter_embassy::matter::error::Error;
use rs_matter_embassy::ot::OtStackId;
use rs_matter_embassy::ot::openthread::OpenThread;
use rs_matter_embassy::stack::UserTask;
use rs_matter_embassy::stack::net::{NativeTask, NetStack};

pub struct LogRole;

impl UserTask for LogRole {
    async fn run<S, N>(&mut self, net_stack: S, _netif: N) -> Result<(), Error>
    where
        S: NetStack,
        N: NetifDiag + NetChangeNotif,
    {
        net_stack.run_native(Self).await;
        // Matter would stop if this returned.
        pending().await
    }
}

impl<'a> NativeTask<'a> for LogRole {
    type StackId = OtStackId;
    type Output = ();

    async fn run(self, thread: OpenThread<'a>) {
        loop {
            info!("Thread role: {:?}", thread.device_role());
            Timer::after(LOG_INTERVAL).await;
        }
    }
}
