//! Frames presented to a real window, over a blur that only pretends.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::E_FAIL;

use super::*;
use crate::dev::desktop::IsolatedDesktop;
use crate::look::Facts;
use crate::platform::window::{Class, Handler, Message, Window};
use crate::settings::appearance::Surface;

/// A blur that writes down what is asked of it and fails when told.
#[derive(Default)]
struct Journal {
    told: RefCell<Vec<&'static str>>,
    broken: Cell<bool>,
}

struct Scripted(Rc<Journal>);

impl Blur for Scripted {
    fn show(&mut self, _: PxRect, _: Pane) -> Result<()> {
        self.0.told.borrow_mut().push("show");
        match self.0.broken.get() {
            true => Err(E_FAIL.into()),
            false => Ok(()),
        }
    }

    fn hide(&mut self) {
        self.0.told.borrow_mut().push("hide");
    }
}

impl Drop for Scripted {
    fn drop(&mut self) {
        self.0.told.borrow_mut().push("gone");
    }
}

fn scripted(journal: &Rc<Journal>) -> (GlassPresenter, Rc<Chooser>) {
    let chooser = Rc::new(Chooser::new(Surface::Automatic, Facts::IDEAL));
    let journal = Rc::clone(journal);
    let make: Maker = Box::new(move |_| {
        journal.told.borrow_mut().push("make");
        Ok(Box::new(Scripted(Rc::clone(&journal))))
    });
    let presenter = GlassPresenter::with(Rc::clone(&chooser), make).unwrap();
    (presenter, chooser)
}

fn frame(shell: ShellGeometry) -> Frame {
    Frame {
        origin: crate::platform::px::PxPoint::new(0, 0),
        size: crate::platform::px::PxSize::new(800, 224),
        scale: 1.0,
        shell,
        catch: None,
    }
}

/// Runs a test with a window to present to, on a desktop nobody sees.
fn with_window(test: impl FnOnce(WindowId) + Send) {
    let desktop = IsolatedDesktop::create().unwrap();
    let work = || {
        let name = format!("Notch.Test.GlassFrame.{:?}", std::thread::current().id());
        let class = Class::register(&name).unwrap();
        let window = Window::overlay(class, Rc::new(Silent)).unwrap();
        test(window.id());
    };
    desktop.run(work).unwrap();
}

struct Silent;

impl Handler for Silent {
    fn message(&self, _: WindowId, _: Message) -> Option<isize> {
        None
    }
}

fn present(presenter: &mut GlassPresenter, window: WindowId, shell: ShellGeometry) {
    presenter.present(window, &frame(shell)).unwrap();
}

#[test]
fn the_blur_comes_with_the_open_panel_and_goes_when_it_hides() {
    with_window(|window| {
        let journal = Rc::new(Journal::default());
        let (mut presenter, _) = scripted(&journal);
        present(&mut presenter, window, ShellGeometry::small(296.0));
        assert!(journal.told.borrow().is_empty());
        present(&mut presenter, window, ShellGeometry::open(40.0));
        present(&mut presenter, window, ShellGeometry::small(296.0));
        presenter.release();
        assert_eq!(*journal.told.borrow(), ["make", "show", "hide", "gone"]);
    });
}

#[test]
fn a_look_that_is_solid_makes_no_blur() {
    with_window(|window| {
        let journal = Rc::new(Journal::default());
        let (mut presenter, chooser) = scripted(&journal);
        chooser.set_setting(Surface::Solid);
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert!(journal.told.borrow().is_empty());
        // Turned solid while the panel is open, it goes at once.
        chooser.set_setting(Surface::Automatic);
        present(&mut presenter, window, ShellGeometry::open(40.0));
        chooser.set_setting(Surface::Solid);
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert_eq!(*journal.told.borrow(), ["make", "show", "gone"]);
    });
}

#[test]
fn a_failure_is_solid_in_the_same_frame_and_is_not_tried_again() {
    with_window(|window| {
        const ON_THE_GLASS: (i32, i32) = (400, 150);
        let journal = Rc::new(Journal::default());
        let (mut presenter, chooser) = scripted(&journal);
        let opacity = |presenter: &GlassPresenter| {
            let (x, y) = ON_THE_GLASS;
            presenter.picture.opacity_at(x, y).unwrap()
        };
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert!(opacity(&presenter) < 255);

        journal.broken.set(true);
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert_eq!(opacity(&presenter), 255);
        assert_eq!(chooser.look(), Look::Solid);
        assert_eq!(journal.told.borrow().last(), Some(&"gone"));

        journal.told.borrow_mut().clear();
        journal.broken.set(false);
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert!(journal.told.borrow().is_empty());
        assert_eq!(opacity(&presenter), 255);

        // Something changed, so it is worth another try.
        let saving = Facts {
            battery_saver: Some(true),
            ..Facts::IDEAL
        };
        assert!(!chooser.set_facts(saving));
        assert!(chooser.set_facts(Facts::IDEAL));
        present(&mut presenter, window, ShellGeometry::open(40.0));
        assert_eq!(*journal.told.borrow(), ["make", "show"]);
        assert!(opacity(&presenter) < 255);
    });
}

#[test]
fn a_picture_that_cannot_be_shown_is_a_failure_of_glass_too() {
    let journal = Rc::new(Journal::default());
    let (mut presenter, chooser) = scripted(&journal);
    let nowhere = WindowId::from_raw(0);
    let shell = ShellGeometry::open(40.0);
    // The solid picture has no window to go to either.
    assert!(presenter.present(nowhere, &frame(shell)).is_err());
    assert_eq!(chooser.look(), Look::Solid);
    assert_eq!(*journal.told.borrow(), ["make", "show", "gone"]);
}
