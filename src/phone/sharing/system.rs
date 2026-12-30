//! The real door: the network the PC and the phone are both on.

use std::net::{IpAddr, SocketAddr};

use super::{Config, Offered, OnEvent, Server, Sharing, StartError};
use crate::phone::address::choose;
use crate::platform::adapters;

/// Any free port will do: the phone reads it from the code.
const ANY_PORT: u16 = 0;

/// The local network of this PC. Making it opens nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSharing;

impl Sharing for SystemSharing {
    fn start(
        &self,
        config: Config,
        offered: Vec<Offered>,
        on_event: OnEvent,
    ) -> Result<Server, StartError> {
        // An unreadable list of networks is as good as none.
        let networks = adapters::list().unwrap_or_default();
        let address = choose(&networks).ok_or(StartError::NoNetwork)?;
        let bind = SocketAddr::new(IpAddr::V4(address), ANY_PORT);
        Server::start(bind, config, offered, on_event)
    }
}
