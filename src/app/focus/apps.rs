//! The tiles of the apps the page names: what the launcher lists, the app
//! in front and the app of a nudge.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{FocusPart, Wake};
use crate::appicons::system::MakeFetch;
use crate::appicons::{AppIcons, AppIdentity, Tile};
use crate::media::source;
use crate::pages::focus::{Apps, Named};
use crate::theme::focus::APP_TILE;

/// The icons, and what the launcher was last asked to find.
pub(super) struct Tiles {
    icons: AppIcons,
    /// Set from the thread that loads icons.
    arrived: Arc<AtomicBool>,
    scale: f32,
    typed: String,
}

impl Tiles {
    pub(super) fn new(fetch: Arc<MakeFetch>, wake: Wake) -> Self {
        let arrived = Arc::new(AtomicBool::new(false));
        let ready = Arc::clone(&arrived);
        let icons = AppIcons::new(fetch, move || {
            ready.store(true, Ordering::Release);
            wake();
        });
        Self {
            icons,
            arrived,
            scale: 1.0,
            typed: String::new(),
        }
    }

    fn tile(&mut self, app: &AppIdentity) -> Tile {
        self.icons.resolve(app, APP_TILE, self.scale)
    }

    /// The tile of a program of which only the file name is known.
    pub(super) fn program(&mut self, process: &str) -> Tile {
        self.tile(&AppIdentity::Program(process.to_owned()))
    }
}

impl FocusPart {
    /// The scale of the display the panel is on.
    pub fn set_scale(&mut self, scale: f32) {
        self.tiles.scale = scale;
    }

    /// The panel is gone: the page forgets what was typed, and the icons
    /// are let go.
    pub fn release(&mut self) {
        self.tiles.typed.clear();
        self.tiles.icons.release();
        self.system.tiles.clear();
    }

    pub(super) fn search(&mut self, typed: &str) {
        typed.clone_into(&mut self.tiles.typed);
        self.list_tiles();
    }

    /// Looks up the tiles of the apps the launcher lists now.
    pub(super) fn list_tiles(&mut self) {
        let Apps::Ready(catalog) = &self.system.apps else {
            return;
        };
        let launches = &self.system.launches;
        let hits = catalog.search(&self.tiles.typed, |id| {
            launches.get(id).copied().unwrap_or(0)
        });
        self.system.tiles = hits
            .iter()
            .map(|hit| {
                let app = AppIdentity::AppId(hit.app.id.clone());
                (hit.app.id.clone(), self.tiles.tile(&app))
            })
            .collect();
    }

    /// Names the app in front, for the quick actions.
    pub(super) fn name_front(&mut self) {
        let process = self.window.as_ref().map(|front| front.process.clone());
        let process = process.filter(|process| !process.is_empty());
        self.system.front = process.map(|process| Named {
            name: source::name(&process),
            tile: self.tiles.program(&process),
            app: process,
        });
    }

    /// Takes up the icons that were loaded since the last look. Returns
    /// whether there were any.
    pub(super) fn icons_arrived(&mut self) -> bool {
        if !self.tiles.arrived.swap(false, Ordering::AcqRel) {
            return false;
        }
        self.list_tiles();
        self.name_front();
        if let Some(nudge) = &self.board.nudge {
            let process = format!("{}.exe", nudge.app);
            self.board.nudge_tile = Some(self.tiles.program(&process));
        }
        true
    }
}
