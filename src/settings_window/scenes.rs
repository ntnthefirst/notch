//! Every section and every screen of the first run, drawn off screen.

mod accounts;
mod made_up;
mod stage;
#[cfg(test)]
mod tests;
mod tools;
mod updates;

use windows::core::Result;

use self::accounts::Accounts;
use self::stage::{Look, Stage};
use self::updates::Updates;
use super::Section;
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Size;
use crate::mail::account::Provider;
use crate::render::Canvas;
use crate::theme::settings_window::{DEFAULT_SIZE, MIN_SIZE};

/// Room to see a long section whole.
const TALL: Size = Size::new(DEFAULT_SIZE.width, 1160.0);

/// A window that fills a display.
const WIDE: Size = Size::new(1366.0, 728.0);

fn draw(canvas: &Canvas<'_>, variant: &Variant, look: Look) -> Result<()> {
    Stage::for_look(look, variant.lang)?.draw_on(canvas, variant.scale.factor())
}

macro_rules! scenes {
    ($($name:literal, $size:expr, $look:expr;)*) => {
        &[$(Scene::new($name, $size, Axes::LANG, |canvas, variant| {
            draw(canvas, variant, $look)
        })),*]
    };
}

pub const SCENES: &[Scene] = scenes![
    "settings-general", TALL, Look::of(Section::General);
    "settings-appearance", DEFAULT_SIZE, Look::of(Section::Appearance);
    "settings-home", DEFAULT_SIZE, Look::of(Section::Home);
    "settings-home-fixed", DEFAULT_SIZE, Look::of(Section::Home).fixed();
    "settings-home-text225", MIN_SIZE, Look::of(Section::Home).fixed().text(2.25);
    "settings-pages", TALL, Look::of(Section::Pages);
    "settings-calendar", TALL, Look::of(Section::Calendar);
    "settings-calendar-edit", TALL, Look::of(Section::Calendar).editing();
    "settings-calendar-remove", TALL, Look::of(Section::Calendar).removing();
    "settings-mail", TALL, Look::of(Section::Mail);
    "settings-mail-empty", TALL, Look::of(Section::Mail).bare();
    "settings-mail-other", TALL, Look::of(Section::Mail).at(Provider::Other);
    "settings-mail-outlook", TALL, Look::of(Section::Mail).at(Provider::Microsoft);
    "settings-mail-remove", TALL, Look::of(Section::Mail).removing();
    "settings-mail-text225", TALL, Look::of(Section::Mail).text(2.25);
    "settings-light-mail", TALL, Look::of(Section::Mail).light();
    "settings-accounts", TALL, Look::of(Section::Calendar).accounts(Accounts::Listed);
    "settings-accounts-add", TALL, Look::of(Section::Calendar).accounts(Accounts::Joining);
    "settings-accounts-google", TALL, Look::of(Section::Calendar).accounts(Accounts::Google);
    "settings-accounts-edit", TALL, Look::of(Section::Calendar).accounts(Accounts::Renewing);
    "settings-accounts-text225", TALL, Look::of(Section::Calendar).accounts(Accounts::Joining).text(2.25);
    "settings-notifications", DEFAULT_SIZE, Look::of(Section::Notifications);
    "settings-focus", TALL, Look::of(Section::Focus);
    "settings-focus-noaccess", TALL, Look::of(Section::Focus).unallowed();
    "settings-light-focus", TALL, Look::of(Section::Focus).unallowed().light();
    "settings-focus-text225", TALL, Look::of(Section::Focus).unallowed().text(2.25);
    "settings-notifications-text225", TALL, Look::of(Section::Notifications).text(2.25);
    "settings-light-notifications", DEFAULT_SIZE, Look::of(Section::Notifications).light();
    "settings-ai", TALL, Look::of(Section::Ai);
    "settings-ai-off", DEFAULT_SIZE, Look::of(Section::Ai).bare();
    "settings-ai-renew", TALL, Look::of(Section::Ai).renewing();
    "settings-ai-text225", TALL, Look::of(Section::Ai).text(2.25);
    "settings-privacy", TALL, Look::of(Section::Privacy);
    "settings-privacy-sure", TALL, Look::of(Section::Privacy).clearing();
    "settings-privacy-forget", TALL, Look::of(Section::Privacy).forgetting();
    "settings-light-privacy", TALL, Look::of(Section::Privacy).light();
    "settings-privacy-text225", TALL, Look::of(Section::Privacy).text(2.25);
    "settings-light-general", TALL, Look::of(Section::General).light();
    "settings-general-text225", TALL, Look::of(Section::General).text(2.25);
    "settings-about", DEFAULT_SIZE, Look::of(Section::About);
    "settings-about-looking", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Looking);
    "settings-about-current", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Current);
    "settings-about-off", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Off);
    "settings-about-newer", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Newer);
    "settings-about-newer-bare", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Bare);
    "settings-about-by-hand", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::ByHand);
    "settings-about-fetching", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Fetching);
    "settings-about-restarting", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Restarting);
    "settings-about-offline", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Offline);
    "settings-about-no-release", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Unreadable);
    "settings-about-no-access", TALL, Look::of(Section::About).updates(Updates::NoAccess);
    "settings-about-fell-back", TALL, Look::of(Section::About).updates(Updates::FellBack);
    "settings-about-misplaced", TALL, Look::of(Section::About).updates(Updates::Misplaced);
    "settings-about-newer-text225", TALL, Look::of(Section::About).updates(Updates::Newer).text(2.25);
    "settings-about-fell-back-text225", TALL, Look::of(Section::About).updates(Updates::FellBack).text(2.25);
    "settings-about-fetching-text225", TALL, Look::of(Section::About).updates(Updates::Fetching).text(2.25);
    "settings-light-about-newer", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Newer).light();
    "settings-light-about-fetching", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Fetching).light();
    "settings-light-about-fell-back", TALL, Look::of(Section::About).updates(Updates::FellBack).light();
    "settings-light-about-current", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Current).light();
    "settings-contrast-about-fetching", DEFAULT_SIZE, Look::of(Section::About).updates(Updates::Fetching).night();
    "settings-empty", DEFAULT_SIZE, Look::of(Section::Calendar).bare();
    "settings-problem", DEFAULT_SIZE, Look::of(Section::General).troubled();
    "settings-long", TALL, Look::of(Section::Calendar).long();
    "settings-small", MIN_SIZE, Look::of(Section::General);
    "settings-small-text225", MIN_SIZE, Look::of(Section::Pages).text(2.25);
    "settings-general-text150", DEFAULT_SIZE, Look::of(Section::General).text(1.5);
    "settings-calendar-text225", TALL, Look::of(Section::Calendar).text(2.25);
    "settings-contrast-night", DEFAULT_SIZE, Look::of(Section::Pages).night();
    "settings-contrast-desert", DEFAULT_SIZE, Look::of(Section::General).desert();
    "first-run-open", DEFAULT_SIZE, Look::first_run(0);
    "first-run-start", DEFAULT_SIZE, Look::first_run(1);
    "first-run-pages", TALL, Look::first_run(2);
    "first-run-pages-text225", MIN_SIZE, Look::first_run(2).text(2.25);
    "first-run-contrast", DEFAULT_SIZE, Look::first_run(1).night();
    "settings-light-general", TALL, Look::of(Section::General).light();
    "settings-light-appearance", DEFAULT_SIZE, Look::of(Section::Appearance).light();
    "settings-light-pages", TALL, Look::of(Section::Pages).light();
    "settings-light-calendar-edit", TALL, Look::of(Section::Calendar).editing().light();
    "settings-light-calendar-remove", TALL, Look::of(Section::Calendar).removing().light();
    "settings-light-accounts", TALL, Look::of(Section::Calendar).accounts(Accounts::Listed).light();
    "settings-light-accounts-add", TALL, Look::of(Section::Calendar).accounts(Accounts::Joining).light();
    "settings-light-ai", TALL, Look::of(Section::Ai).light();
    "settings-light-ai-renew", TALL, Look::of(Section::Ai).renewing().light();
    "settings-light-privacy", TALL, Look::of(Section::Privacy).light();
    "settings-light-problem", DEFAULT_SIZE, Look::of(Section::General).troubled().light();
    "settings-light-small-text225", MIN_SIZE, Look::of(Section::Pages).text(2.25).light();
    "first-run-light-open", DEFAULT_SIZE, Look::first_run(0).light();
    "first-run-light-start", DEFAULT_SIZE, Look::first_run(1).light();
    "first-run-light-pages", TALL, Look::first_run(2).light();
    "title-bar-maximized", WIDE, Look::of(Section::General).maximized();
    "title-bar-light-maximized", WIDE, Look::of(Section::General).maximized().light();
    "title-bar-inactive", MIN_SIZE, Look::of(Section::General).inactive();
    "title-bar-light-inactive", MIN_SIZE, Look::of(Section::General).inactive().light();
    "title-bar-minimize", MIN_SIZE, Look::of(Section::About).on("bar.minimize");
    "title-bar-maximize", MIN_SIZE, Look::of(Section::About).on("bar.maximize");
    "title-bar-close", MIN_SIZE, Look::of(Section::About).on("bar.close");
    "title-bar-close-held", MIN_SIZE, Look::of(Section::About).holding("bar.close");
    "title-bar-light-minimize", MIN_SIZE, Look::of(Section::About).on("bar.minimize").light();
    "title-bar-light-maximize", MIN_SIZE, Look::of(Section::About).on("bar.maximize").light();
    "title-bar-light-restore", MIN_SIZE, Look::of(Section::About).maximized().on("bar.maximize").light();
    "title-bar-light-close", MIN_SIZE, Look::of(Section::About).on("bar.close").light();
    "title-bar-contrast-close", MIN_SIZE, Look::of(Section::About).on("bar.close").night();
    "title-bar-contrast-light", MIN_SIZE, Look::of(Section::About).on("bar.maximize").desert();
    "title-bar-first-run-text225", MIN_SIZE, Look::first_run(0).text(2.25).light();
];
