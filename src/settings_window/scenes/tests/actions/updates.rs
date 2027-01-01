//! What the buttons about a newer version lead to.

use super::Window;
use crate::app::updates::UpdateAct;
use crate::settings_window::scenes::updates::Updates;
use crate::settings_window::{Section, SettingsEffect};
use crate::ui::Id;
use crate::updates::source;

const ABOUT: Id = Id::new("settings.about");

fn about(updates: Updates) -> Window {
    let mut window = Window::open(Section::About);
    updates.set(&mut window.stage.model);
    window.draw();
    window
}

#[test]
fn a_version_that_can_be_installed_has_a_button_for_it() {
    let mut window = about(Updates::Newer);
    let install = [SettingsEffect::Update(UpdateAct::Install)];
    assert_eq!(window.click(ABOUT.child("install")), install);
    let look = [SettingsEffect::Update(UpdateAct::Look)];
    assert_eq!(window.click(ABOUT.child("look")), look);
}

#[test]
fn where_notch_cannot_install_the_button_opens_the_release() {
    let page = [SettingsEffect::OpenSite(source::PAGE)];
    for state in [Updates::ByHand, Updates::NoAccess, Updates::Misplaced] {
        assert_eq!(about(state).click(ABOUT.child("page")), page);
    }
}

#[test]
fn nothing_starts_twice() {
    let mut window = about(Updates::Bare);
    assert!(window.click(ABOUT.child("install")).is_empty());
    assert!(window.click(ABOUT.child("look")).is_empty());
}
