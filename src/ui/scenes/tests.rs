//! The sheets of the gallery, looked over as a screen reader and the
//! keyboard meet them.

use super::*;
use crate::accessibility::{Tree, View, audit};
use crate::dev::offscreen::Offscreen;
use crate::reveal::Target;

type Draw = fn(&Canvas<'_>, &Variant) -> Result<Kit>;

const SHEETS: [(&str, Size, Draw); 4] = [
    ("controls", controls::SIZE, |canvas, variant| {
        controls::draw(canvas, variant, &SHELL)
    }),
    ("content", content::SIZE, |canvas, variant| {
        content::draw(canvas, variant, &SHELL)
    }),
    ("words", words::SIZE, words::draw),
    ("type", words::TYPE_SIZE, words::draw_type),
];

/// Draws every sheet at every size and in both languages, and hands
/// `check` the kit with what it recorded.
fn each_sheet(check: impl Fn(&str, &Kit, &Variant, Size)) {
    let offscreen = Offscreen::new().unwrap();
    for (name, size, draw) in SHEETS {
        for variant in Scene::new(name, size, Axes::LANG, |_, _| Ok(())).variants() {
            let target = offscreen.target(size, variant.scale.factor()).unwrap();
            let kit = target.draw(|canvas| draw(canvas, &variant)).unwrap();
            check(name, &kit, &variant, size);
        }
    }
}

#[test]
fn the_gallery_is_in_order_for_everyone() {
    each_sheet(|name, kit, _, _| {
        assert_eq!(audit(kit.frame()), [], "{name}");
    });
}

#[test]
fn everything_in_the_gallery_is_named_and_lies_where_it_belongs() {
    each_sheet(|name, kit, variant, size| {
        let view = View {
            shown: Target::Open,
            lang: variant.lang,
            origin: (300, 40),
            panel: Rect::new(0.0, 0.0, size.width, size.height),
            scale: variant.scale.factor(),
            focus: kit.interaction().focused(),
            text: &|_| None,
        };
        let tree = Tree::build(kit.frame(), &view);
        assert!(!tree.nodes().is_empty(), "{name}");
        for node in tree.nodes() {
            let what = (name, node.role, node.rect);
            assert!(!node.name.is_empty(), "no name: {what:?}");
            let parent = node.parent.and_then(|at| tree.get(at));
            let room = parent.map_or(tree.rect(), |parent| parent.rect);
            assert!(room.holds(&node.rect), "outside its parent: {what:?}");
        }
    });
}
