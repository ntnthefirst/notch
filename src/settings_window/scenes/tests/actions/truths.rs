//! What the sections say about what they can and cannot do.

use super::Window;
use crate::notifications::Access;
use crate::settings::pages::Page;
use crate::settings_window::Section;
use crate::ui::Id;

#[test]
fn holding_cannot_be_switched_while_there_is_nothing_to_hold() {
    let hold = Id::new("settings.focus.hold");
    let mut window = Window::open(Section::Focus);
    assert_eq!(window.click(hold).len(), 1);
    assert!(window.shows("Windows toont zelf nog pop-ups"));

    window.stage.model.notification_access = Some(Access::Denied);
    window.draw();
    assert_eq!(window.click(hold), []);
    assert!(window.shows("mag je meldingen niet lezen"));

    window.stage.model.notification_access = Some(Access::Allowed);
    let pages = &mut window.stage.model.settings.pages;
    pages.set_enabled(Page::Notifications, false);
    window.draw();
    assert_eq!(window.click(hold), []);
    assert!(window.shows("De pagina Meldingen staat uit"));
}

#[test]
fn privacy_names_everything_that_is_kept() {
    let window = Window::open(Section::Privacy);
    for words in [
        "Agenda-accounts",
        "niet versleuteld",
        "nog verstuurd",
        "de pagina Bestanden",
        "meldingen en mail",
    ] {
        assert!(window.shows(words), "{words}");
    }
}
