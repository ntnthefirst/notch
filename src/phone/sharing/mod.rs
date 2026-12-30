//! Opening the PC to a phone: the listener a phone on the same network
//! talks to.
//!
//! The network sits behind [`Sharing`]. A test profile gets the fake,
//! which shares with this computer alone and keeps what it receives in the
//! folder of the test profile. So no test ever opens a door on the network
//! of the user, or asks for a hole in their firewall.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemSharing;

use super::server::{Config, Offered, Server, StartError};
use super::session::Event;

/// Told of every received or downloaded file and when sharing stops, on
/// the threads of the server. It must hand that on and return.
pub type OnEvent = Box<dyn Fn(Event) + Send + Sync>;

/// How the app starts sharing.
pub trait Sharing {
    /// Starts a session. Only while the page with the code is showing,
    /// which the user opened. It shares until the server is dropped.
    fn start(
        &self,
        config: Config,
        offered: Vec<Offered>,
        on_event: OnEvent,
    ) -> Result<Server, StartError>;
}

#[cfg(test)]
mod tests {
    use super::fake::FakeSharing;
    use super::*;
    use crate::phone::session::Limits;
    use crate::phone::token::Token;
    use crate::platform::scratch::Scratch;
    use crate::strings::{Lang, Text};

    fn config(receive_folder: std::path::PathBuf) -> Config {
        Config {
            token: Token::from_random([1; 16]),
            receive_folder,
            language: Lang::Nl,
            limits: Limits::default(),
            page_active: true,
        }
    }

    #[test]
    fn the_fake_shares_with_this_computer_alone_and_in_its_own_folder() {
        let scratch = Scratch::new("sharing");
        let scene = FakeSharing::new(&scratch.path().join("profile"));
        let sharing: Box<dyn Sharing> = Box::new(scene.clone());
        let downloads = scratch.path().join("downloads");
        let config = config(downloads.clone());
        let server = sharing.start(config, Vec::new(), Box::new(|_| {})).unwrap();
        assert!(server.address().ip().is_loopback());
        assert!(server.link().starts_with("http://127.0.0.1:"));
        // The folder the app asked for is not made.
        assert!(!downloads.exists());
        assert!(scene.receive_folder().is_dir());
        let started = scene.started();
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].receive_folder, downloads);
    }

    #[test]
    fn a_pc_without_a_network_says_so() {
        let scratch = Scratch::new("no-network");
        let sharing = FakeSharing::new(scratch.path());
        sharing.fail_next(StartError::NoNetwork);
        let config = config(scratch.path().join("downloads"));
        let Err(error) = sharing.start(config, Vec::new(), Box::new(|_| {})) else {
            panic!("shared without a network");
        };
        assert_eq!(error.text(), Text::PhoneNoNetwork);
    }
}
