//! The real notification area, through the shell.

use windows::Win32::UI::WindowsAndMessaging::HICON;

use super::{Anchor, Command, Entry, Look, Menu, Taskbar, Tray, Unavailable, taskbar};
use crate::brand;
use crate::platform::icon::Icon;
use crate::platform::module::Module;
use crate::platform::popup_menu::{self, Line};
use crate::platform::service_window::{Handle, message};
use crate::platform::{notify_icon, registry_value};

/// Where Windows keeps the theme of the taskbar and the Start menu.
const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TASKBAR_THEME: &str = "SystemUsesLightTheme";

/// The notification area of the taskbar. The shell reports on the icon to
/// the service window, as [`message::TRAY`].
pub struct ShellTray {
    window: Handle,
    /// The picture that was loaded last, with the taskbar it is for.
    picture: Option<(Taskbar, Icon)>,
}

impl ShellTray {
    /// Nothing is put in the notification area until [`Tray::add`].
    pub fn new(window: Handle) -> Self {
        Self {
            window,
            picture: None,
        }
    }

    fn picture(&mut self, taskbar: Taskbar) -> Result<HICON, Unavailable> {
        let loaded = match self.picture.take() {
            Some((loaded_for, icon)) if loaded_for == taskbar => icon,
            _ => load(taskbar).map_err(|_| Unavailable)?,
        };
        let raw = loaded.raw();
        self.picture = Some((taskbar, loaded));
        Ok(raw)
    }
}

impl Tray for ShellTray {
    fn taskbar(&self) -> Taskbar {
        taskbar::from_setting(registry_value::read_number(PERSONALIZE_KEY, TASKBAR_THEME))
    }

    fn add(&mut self, look: &Look) -> Result<(), Unavailable> {
        let picture = self.picture(look.taskbar)?;
        notify_icon::add(self.window.raw(), message::TRAY, picture, look.tooltip)
            .then_some(())
            .ok_or(Unavailable)
    }

    fn update(&mut self, look: &Look) -> Result<(), Unavailable> {
        let picture = self.picture(look.taskbar)?;
        notify_icon::modify(self.window.raw(), message::TRAY, picture, look.tooltip)
            .then_some(())
            .ok_or(Unavailable)
    }

    fn remove(&mut self) {
        notify_icon::remove(self.window.raw());
    }

    fn choose(&mut self, menu: &Menu, at: Anchor) -> Option<Command> {
        let lines: Vec<Line<'_>> = menu
            .entries
            .iter()
            .map(|entry| match *entry {
                Entry::Item { command, label } => Line::Item {
                    number: command.number(),
                    label,
                },
                Entry::Separator => Line::Separator,
            })
            .collect();
        let default = menu.default.number();
        popup_menu::choose(self.window.raw(), &lines, default, at.x, at.y)
            .and_then(Command::from_number)
    }
}

/// The mark of the logo in the ink for a taskbar, from the program file,
/// at the size the notification area shows it.
fn load(taskbar: Taskbar) -> windows::core::Result<Icon> {
    let program = Module::current()?;
    brand::tray_icon(&program, taskbar, notify_icon::dpi())
}
