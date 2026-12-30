//! The notifications page in every state: a morning of messages, a busy
//! one, none, hidden, muted, without permission, large text and a contrast
//! theme.

use super::{Stage, World};
use crate::appicons::{AppIdentity, Tile, brand};
use crate::dev::sample::State;
use crate::dev::sample::notifications as sample;
use crate::dev::scenes::Variant;
use crate::notifications::{Center, ListenError, OpenError};
use crate::pages::notifications::{NotificationsState, NotificationsTrouble};
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::settings::notifications::MutedApp;
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::gallery::DESERT;
use crate::ui::Id;

/// What the app would lend the page, owned by the world.
#[derive(Debug, Default)]
pub struct Listed {
    pub problem: Option<ListenError>,
    pub loading: bool,
    pub center: Center,
    pub tiles: Vec<(String, Tile)>,
    pub muted: Vec<MutedApp>,
    pub trouble: Option<NotificationsTrouble>,
}

impl Listed {
    pub fn new(state: State, lang: Lang) -> Self {
        let Some(sample) = sample::sample(state, lang) else {
            return Self::default();
        };
        let mut listed = Self {
            problem: sample.access.problem(),
            center: sample.center,
            ..Self::default()
        };
        listed.resolve_tiles();
        listed
    }

    /// Only the marks Notch draws itself: a scene asks Windows for no icon.
    fn resolve_tiles(&mut self) {
        let tile = |app: &str| {
            let app = AppIdentity::AppId(app.to_owned());
            brand::find(&app).map_or(Tile::Generic, Tile::Brand)
        };
        let groups = self.center.groups();
        self.tiles = groups
            .iter()
            .map(|group| (group.key.to_owned(), tile(group.app_id)))
            .collect();
    }

    /// Mutes the app of the group at `index`, as a click on its button
    /// would.
    pub fn mute(&mut self, index: usize) {
        let groups = self.center.groups();
        let Some(app) = groups.get(index).map(|group| MutedApp {
            key: group.key.to_owned(),
            name: group.app_name.to_owned(),
        }) else {
            return;
        };
        self.center.set_muted(&app.key, true);
        self.muted.push(app);
    }

    pub fn state(&self) -> NotificationsState<'_> {
        NotificationsState {
            problem: self.problem,
            loading: self.loading,
            center: &self.center,
            tiles: &self.tiles,
            muted: &self.muted,
            trouble: self.trouble,
        }
    }
}

impl World {
    #[must_use]
    pub fn with_notifications(mut self, state: State) -> Self {
        self.notifications = Some(Listed::new(state, self.lang));
        self
    }

    /// Takes over what the app has, for a test that drives the app.
    pub fn show_notifications(&mut self, state: &NotificationsState<'_>) {
        self.notifications = Some(Listed {
            problem: state.problem,
            loading: state.loading,
            center: state.center.clone(),
            tiles: state.tiles.to_vec(),
            muted: state.muted.to_vec(),
            trouble: state.trouble,
        });
    }
}

fn listed(variant: &Variant, state: State) -> World {
    // At the moment of the samples, so their ages are as written.
    World::quiet(variant.lang).at(0).with_notifications(state)
}

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Notifications, world, text)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Full), 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Busy), 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Empty), 1.0)
}

pub(super) fn ask(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Waiting), 1.0)
}

pub(super) fn denied(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Failing), 1.0)
}

pub(super) fn loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = listed(variant, State::Empty);
    if let Some(listed) = &mut world.notifications {
        listed.loading = true;
    }
    show(canvas, variant, &world, 1.0)
}

pub(super) fn hidden(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = listed(variant, State::Busy);
    if let Some(listed) = &mut world.notifications {
        listed.center.set_hide_content(true);
    }
    show(canvas, variant, &world, 1.0)
}

/// A muted app, chosen by a click on its row.
pub(super) fn muted(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = listed(variant, State::Full);
    let Some(listed) = &mut world.notifications else {
        return Ok(());
    };
    listed.mute(0);
    let Some(row) = listed
        .muted
        .first()
        .map(|app| Id::new("notifications").child("muted").child(&app.key))
    else {
        return Ok(());
    };
    let mut stage = Stage::new(canvas, variant, PageId::Notifications)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        let Some(at) = host.kit().frame().get(row).map(|row| row.rect.center()) else {
            return;
        };
        host.input(
            Input::Down {
                at,
                shift: false,
                ctrl: false,
            },
            cx,
        );
        host.input(Input::Up(at), cx);
        host.input(Input::Leave, cx);
    });
    stage.draw(&world)?;
    // Until the highlight has moved to the row that was clicked.
    world.wait(1.0);
    stage.draw(&world)
}

/// An app that would not open.
pub(super) fn failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = listed(variant, State::Full);
    if let Some(listed) = &mut world.notifications {
        listed.trouble = Some(NotificationsTrouble::Open(OpenError::NotFound));
    }
    show(canvas, variant, &world, 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Busy), 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &listed(variant, State::Busy), 2.25)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = listed(variant, State::Full);
    world.palette = Palette::high_contrast(&DESERT);
    show(canvas, variant, &world, 1.0)
}
