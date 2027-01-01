//! The shelf of the scenes: every page there is, and a stand-in that
//! shows only its name for each page that is not built yet. So the
//! switcher always has all its tabs, and a new page shows up in its
//! scenes as soon as it is on the shelf of the host.

use crate::pages::host::{Factory, SHELF};
use crate::pages::{Context, Page, PageId, Place, icon, title};
use crate::render::Result;
use crate::ui::{Id, Status, Tone, Ui};

/// The page at place `N` of [`PageId::ALL`].
#[derive(Default)]
struct StandIn<const N: usize>;

impl<const N: usize> Page for StandIn<N> {
    fn id(&self) -> PageId {
        PageId::ALL[N]
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let id = self.id();
        let name = title(id).get(cx.lang);
        let status = Status::empty(name, "").icon(icon(id), Tone::Tertiary);
        ui.status(Id::new("stand-in").child(id.code()), place.area(), status)
    }
}

const fn stand_in<const N: usize>() -> (PageId, Factory) {
    (PageId::ALL[N], || Box::new(StandIn::<N>))
}

const STAND_INS: [(PageId, Factory); PageId::ALL.len()] = [
    stand_in::<0>(),
    stand_in::<1>(),
    stand_in::<2>(),
    stand_in::<3>(),
    stand_in::<4>(),
    stand_in::<5>(),
    stand_in::<6>(),
    stand_in::<7>(),
    stand_in::<8>(),
    stand_in::<9>(),
    stand_in::<10>(),
    stand_in::<11>(),
];

/// A shelf with every page, real where there is one.
pub fn shelf() -> Vec<(PageId, Factory)> {
    let real = |page: PageId| SHELF.iter().find(|(id, _)| *id == page).copied();
    STAND_INS
        .into_iter()
        .map(|stand_in| real(stand_in.0).unwrap_or(stand_in))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shelf_has_every_page_once_and_each_is_the_page_it_says() {
        let shelf = shelf();
        assert_eq!(shelf.len(), PageId::ALL.len());
        for ((page, make), expected) in shelf.iter().zip(PageId::ALL) {
            assert_eq!(page, expected);
            assert_eq!(make().id(), *page);
        }
    }
}
