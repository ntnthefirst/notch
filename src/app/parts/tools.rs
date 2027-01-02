//! Hands out the ports: which part owns which.

use std::sync::Arc;

use crate::appicons::system::MakeFetch;
use crate::calls::mirror::Camera;
use crate::children::Children;
use crate::hotkeys::Hotkeys;
use crate::live_view::port::LiveView;
use crate::media::listening::Listening;
use crate::media::players::Players;
use crate::notifications::inbox::Inbox;
use crate::opener::Opener;
use crate::phone::sharing::Sharing;
use crate::ports::Ports;
use crate::smart::document::OpenDocument;
use crate::smart::downloads::Downloads;
use crate::smart::front::Front;
use crate::sound::{Shared, Sound};
use crate::system::dimmer::Dimmer;
use crate::system::installed::Installed;
use crate::system::meters::Meters;
use crate::tray::Tray as TrayIcon;
use crate::{calls, fullscreen, shelf};

use super::{
    ai, calendar, clipboard, focus, home, mail, media, notifications, settings, smart, tray,
    updates, widgets,
};

/// What each part gets.
pub struct Tools {
    pub home: home::Tools,
    pub media: media::Tools,
    pub calendar: calendar::Tools,
    pub tray: tray::Tools,
    pub clipboard: clipboard::Tools,
    pub calls: super::calls::Tools,
    pub notifications: notifications::Tools,
    pub focus: focus::Tools,
    pub ai: ai::Tools,
    pub widgets: widgets::Tools,
    pub settings: settings::Tools,
    pub smart: smart::Tools,
    pub mail: mail::Tools,
    pub updates: updates::Tools,
}

/// What the run loop keeps for itself.
pub struct Own {
    pub tray: Box<dyn TrayIcon>,
    pub hotkeys: Box<dyn Hotkeys>,
    pub screen: Box<dyn fullscreen::Screen>,
    /// Lent to every part, see [`With::calls`](super::With::calls).
    pub calls: Box<dyn calls::port::Port>,
    /// Used while no part is at work: Windows runs the messages of the
    /// panel until such a drag ends.
    pub carry: Box<dyn shelf::carry::Carry>,
}

/// Gives every port an owner. A new port does not compile until it has one
/// here.
pub fn hand_out(ports: Ports) -> (Own, Tools) {
    // Every port by name, several to a line so that they fit in one view.
    #[rustfmt::skip]
    let Ports {
        tray, hotkeys, screen, run_key, classes, clipboard, sound, players, listening,
        inbox, dimmer, meters, installed, icons, opener, calls, live_view, camera, front,
        document, downloads, network, sharing, children, carry, ai_tools, ai_gate, dial, program,
        #[cfg(feature = "dev")]
            fakes: _,
    } = ports;
    let own = Own {
        tray,
        hotkeys,
        screen,
        calls,
        carry,
    };
    let common = Common {
        sound: Shared::new(sound),
        opener,
        icons,
        front,
    };
    // The settings window reads it for a paste into a field.
    let pasting = clipboard.another();
    // The system view and the widget about this PC read the same meters.
    let (meters, health) = widgets::share(meters);
    let tools = Tools {
        home: home::Tools {
            opener: common.opener.clone(),
        },
        calls: calls_tools(&common, live_view.another(), camera),
        focus: focus_tools(&common, dimmer, meters, installed),
        notifications: notifications_tools(&common, inbox),
        media: media_tools(&common, players, listening, live_view),
        calendar: calendar::Tools {
            network: network.clone(),
        },
        tray: tray_tools(&common, children, sharing, document, downloads.clone()),
        clipboard: clipboard::Tools { port: clipboard },
        ai: ai::Tools {
            roots: ai_tools,
            gate: ai_gate,
        },
        updates: updates::Tools {
            network: network.clone(),
            program,
        },
        widgets: widgets::Tools {
            network,
            meters: health,
        },
        settings: settings::Tools {
            run_key,
            classes,
            clipboard: pasting,
        },
        smart: smart::Tools {
            front: common.front,
            downloads,
        },
        mail: mail::Tools { dial },
    };
    (own, tools)
}

/// The ports that more than one part gets.
struct Common {
    sound: Shared,
    opener: Arc<dyn Opener>,
    icons: Arc<MakeFetch>,
    front: Arc<dyn Front>,
}

impl Common {
    fn sound(&self) -> Box<dyn Sound> {
        Box::new(self.sound.clone())
    }
}

fn calls_tools(
    common: &Common,
    live_view: Box<dyn LiveView>,
    camera: Box<dyn Camera>,
) -> super::calls::Tools {
    super::calls::Tools {
        sound: common.sound(),
        live_view,
        camera,
    }
}

fn focus_tools(
    common: &Common,
    dimmer: Box<dyn Dimmer>,
    meters: Box<dyn Meters>,
    installed: Arc<dyn Installed>,
) -> focus::Tools {
    focus::Tools {
        sound: common.sound(),
        dimmer,
        meters,
        installed,
        opener: common.opener.clone(),
        front: common.front.clone(),
        icons: common.icons.clone(),
    }
}

fn notifications_tools(common: &Common, inbox: Box<dyn Inbox>) -> notifications::Tools {
    notifications::Tools {
        inbox,
        opener: common.opener.clone(),
        icons: common.icons.clone(),
    }
}

fn media_tools(
    common: &Common,
    players: Box<dyn Players>,
    listening: Box<dyn Listening>,
    live_view: Box<dyn LiveView>,
) -> media::Tools {
    media::Tools {
        players,
        listening,
        sound: common.sound(),
        live_view,
        icons: common.icons.clone(),
    }
}

fn tray_tools(
    common: &Common,
    children: Arc<dyn Children>,
    sharing: Box<dyn Sharing>,
    document: Arc<dyn OpenDocument>,
    downloads: Arc<dyn Downloads>,
) -> tray::Tools {
    tray::Tools {
        opener: common.opener.clone(),
        children,
        sharing,
        document,
        downloads,
    }
}
