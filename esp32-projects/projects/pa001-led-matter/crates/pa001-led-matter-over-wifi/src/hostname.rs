//! Gives the board a name in the router's list of devices.

use core::future::pending;

use rs_matter_embassy::enet::EnetStackId;
use rs_matter_embassy::enet::net::iface::Iface;
use rs_matter_embassy::enet::net::iface::dhcpv4::DhcpConfig;
use rs_matter_embassy::enet::net::wire::DhcpOption;
use rs_matter_embassy::matter::dm::clusters::gen_diag::NetifDiag;
use rs_matter_embassy::matter::dm::networks::NetChangeNotif;
use rs_matter_embassy::matter::error::Error;
use rs_matter_embassy::stack::UserTask;
use rs_matter_embassy::stack::net::{NativeTask, NetStack};
use static_cell::StaticCell;

/// Sends the name with every DHCP request.
#[derive(Clone, Copy)]
pub struct Hostname(&'static [DhcpOption<'static>]);

impl Hostname {
    /// Call this only once.
    pub fn new(name: &'static str) -> Self {
        static OPTIONS: StaticCell<[DhcpOption; 1]> = StaticCell::new();
        Self(OPTIONS.init([DhcpOption::hostname(name.as_bytes())]))
    }
}

impl UserTask for Hostname {
    async fn run<S, N>(&mut self, net_stack: S, _netif: N) -> Result<(), Error>
    where
        S: NetStack,
        N: NetifDiag + NetChangeNotif,
    {
        net_stack.run_native(*self).await;
        #[cfg(feature = "diagnostics")]
        crate::signal::log(_netif).await;
        // Matter would stop if this returned.
        pending().await
    }
}

impl<'a> NativeTask<'a> for Hostname {
    type StackId = EnetStackId;
    type Output = ();

    async fn run(self, iface: Iface<'a>) {
        let mut config = DhcpConfig::default();
        config.outgoing_options = self.0;
        iface.set_dhcpv4(Some(config)).unwrap();
    }
}
