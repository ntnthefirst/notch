//! Hands out the ports: which part owns which.

use crate::hotkeys::Hotkeys;
use crate::ports::Ports;
use crate::sound::{Shared, Sound};
use crate::tray::Tray as TrayIcon;
use crate::{calls, fullscreen, shelf};

use super::{
    ai, calendar, clipboard, focus, home, media, notifications, settings, smart, tray, widgets,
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
    let Ports {
        tray,
        hotkeys,
        screen,
        run_key,
        classes,
        clipboard,
        sound,
        players,
        listening,
        inbox,
        dimmer,
        meters,
        installed,
        icons,
        opener,
        calls,
        live_view,
        camera,
        front,
        document,
        downloads,
        network,
        sharing,
        children,
        carry,
        ai_tools,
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
    let sound = Shared::new(sound);
    let another = || -> Box<dyn Sound> { Box::new(sound.clone()) };
    // The settings window reads it for a paste into a field.
    let pasting = clipboard.another();
    // The system view and the widget about this PC read the same meters.
    let (meters, health) = widgets::share(meters);
    let tools = Tools {
        home: home::Tools {
            opener: opener.clone(),
        },
        calls: super::calls::Tools {
            sound: another(),
            live_view: live_view.another(),
            camera,
        },
        focus: focus::Tools {
            sound: another(),
            dimmer,
            meters,
            installed,
            opener: opener.clone(),
            front: front.clone(),
            icons: icons.clone(),
        },
        notifications: notifications::Tools {
            inbox,
            opener: opener.clone(),
            icons: icons.clone(),
        },
        media: media::Tools {
            players,
            listening,
            sound: another(),
            live_view,
            icons,
        },
        calendar: calendar::Tools {
            network: network.clone(),
        },
        tray: tray::Tools {
            opener,
            children,
            sharing,
            document,
            downloads: downloads.clone(),
        },
        clipboard: clipboard::Tools { port: clipboard },
        ai: ai::Tools { roots: ai_tools },
        widgets: widgets::Tools {
            network,
            meters: health,
        },
        settings: settings::Tools {
            run_key,
            classes,
            clipboard: pasting,
        },
        smart: smart::Tools { front, downloads },
    };
    (own, tools)
}
