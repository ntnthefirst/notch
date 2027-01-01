//! The whole way through the clipboard page, with the scripted clipboard at
//! the edge: what another program copies, what the page shows, what the
//! user does and what is put back and pasted.
//!
//! The service window is made on a hidden desktop. The clipboard is the
//! fake one: the real one is shared with the user.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

use super::*;
use crate::clipboard::item::Content;
use crate::clipboard::port::fake::{Clip, Event, FakePort, Written};
use crate::clipboard::port::{Backing, Picture};
use crate::dev::desktop::IsolatedDesktop;
use crate::dev::offscreen::Offscreen;
use crate::geometry::Size;
use crate::pages::clipboard::{DELETE, PAUSE, row_id};
use crate::pages::scenes::World;
use crate::pages::scenes::bench::PANEL;
use crate::pages::{Context, Effect, Host, Input, PageId, Typing};
use crate::platform::png::Codec;
use crate::platform::service_window::{Message, message};
use crate::render::Canvas;
use crate::ui::{Id, Key, Stroke};

/// How long a test waits for another thread before it gives up.
const PATIENCE: Duration = Duration::from_secs(20);
const EDITOR: PasteTarget = PasteTarget(0x1234);

struct Rig<'a> {
    offscreen: &'a Offscreen,
    window: &'a ServiceWindow,
    scripted: FakePort,
    app: ClipboardApp,
    host: Host,
    world: World,
    woken: mpsc::Receiver<()>,
}

/// Runs `test` with an app on a service window of a hidden desktop, the
/// panel not yet open.
fn rig(tag: &str, test: impl FnOnce(&mut Rig<'_>) + Send) {
    let class = format!("Notch.ClipboardTest.{tag}.{}", std::process::id());
    IsolatedDesktop::create()
        .unwrap()
        .run(|| {
            let window = ServiceWindow::create(&class).unwrap();
            let offscreen = Offscreen::new().unwrap();
            let scripted = FakePort::default();
            assert_eq!(scripted.backing(), Backing::Scripted);
            let (wake, woken) = mpsc::channel();
            let parts = Parts {
                port: Box::new(scripted.clone()),
                lang: Lang::Nl,
                wake: std::sync::Arc::new(move || {
                    let _ = wake.send(());
                }),
                page_on: true,
                keep: true,
            };
            let app = ClipboardApp::start(&window, parts);
            test(&mut Rig {
                offscreen: &offscreen,
                window: &window,
                scripted,
                app,
                host: Host::new().unwrap(),
                world: World::quiet(Lang::Nl),
                woken,
            });
        })
        .unwrap();
}

impl Rig<'_> {
    /// Another program copies, and Windows reports it.
    fn copy(&mut self, clip: Clip) {
        self.scripted.copy(clip);
        let values = Message {
            wparam: 0,
            lparam: 0,
        };
        let handle = self.window.handle();
        handle.post(message::CLIPBOARD_CHANGE, values).unwrap();
        let mut waiting = MSG::default();
        // SAFETY: `waiting` is valid for writes and reads, and a null
        // window means every window of this thread.
        unsafe {
            while PeekMessageW(&mut waiting, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&waiting);
            }
        }
        self.app.take_in();
    }

    /// The panel opens on the clipboard, with `EDITOR` in front before it.
    fn open(&mut self) {
        self.scripted.set_focused(Some(EDITOR));
        self.app.opening();
        self.host.open(Some(PageId::Clipboard));
        self.frame();
        self.frame();
        self.scripted.take_events();
    }

    fn lent<T>(&mut self, act: impl FnOnce(&mut Host, &Context<'_>) -> T) -> T {
        let lent = self.app.lend().unwrap();
        let host = &mut self.host;
        self.world.lend(1.0, |cx| {
            let mut cx = *cx;
            cx.models.clipboard = Some(lent.model());
            act(host, &cx)
        })
    }

    fn frame(&mut self) {
        let size = Size::new(PANEL.width(), PANEL.height());
        let target = self.offscreen.target(size, 1.0).unwrap();
        let drawn = target.draw(|canvas: &Canvas<'_>| {
            self.lent(|host, cx| host.draw_open(canvas, cx, PANEL))
                .map(|_| ())
        });
        drawn.unwrap();
        self.world.wait(1.0);
        let wants = self.lent(|host, cx| host.wants(cx));
        self.app.set_wants(wants);
    }

    /// Carries out what the page asks for, as the run loop would. Returns
    /// whether the panel has to close for a paste.
    fn carry_out(&mut self, effects: Vec<Effect>) -> bool {
        let mut close = false;
        for effect in effects {
            match effect {
                Effect::Clipboard(effect) => close |= self.app.carry_out(effect) == After::Paste,
                Effect::CopyText(text) => {
                    self.app.copy_text(&text);
                }
                other => panic!("{other:?}"),
            }
        }
        self.frame();
        close
    }

    fn press(&mut self, key: Key) -> bool {
        let effects = self.lent(|host, cx| {
            let mut effects = host.input(Input::Key(Stroke::new(key)), cx);
            effects.extend(host.input(Input::KeyUp(key), cx));
            effects
        });
        self.carry_out(effects)
    }

    fn click(&mut self, id: Id) -> bool {
        let at = self.host.kit().frame().get(id).unwrap().rect.center();
        let effects = self.lent(|host, cx| {
            let (shift, ctrl) = (false, false);
            let mut effects = host.input(Input::Down { at, shift, ctrl }, cx);
            effects.extend(host.input(Input::Up(at), cx));
            effects
        });
        self.carry_out(effects)
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.lent(|host, cx| host.input(Input::Text(Typing::Char(c)), cx));
        }
        self.frame();
    }

    /// The texts of the history, newest first.
    fn texts(&self) -> Vec<String> {
        let lent = self.app.lend().unwrap();
        let items = lent.model().history.items().iter();
        items
            .filter_map(|item| item.text().map(str::to_owned))
            .collect()
    }

    fn id(&self, index: usize) -> ItemId {
        let lent = self.app.lend().unwrap();
        lent.model().history.items()[index].id()
    }

    fn problem(&self) -> Option<String> {
        let lent = self.app.lend().unwrap();
        lent.model().problem.map(str::to_owned)
    }

    fn pasted(&self) -> bool {
        self.scripted.take_events().contains(&Event::Pasted(EDITOR))
    }

    fn last_written(&self) -> Vec<Written> {
        self.scripted.written().pop().unwrap_or_default()
    }
}

/// A picture of eight by eight red pixels, as the history gets it.
fn red_square() -> Picture {
    let codec = Codec::new().unwrap();
    let mut writer = codec.writer(8, 8).unwrap();
    writer.rows(&[0, 0, 255, 255].repeat(64)).unwrap();
    Picture {
        width: 8,
        height: 8,
        png: writer.finish().unwrap(),
        fingerprint: 1,
    }
}

fn text(text: &str) -> Written {
    Written::Text(text.to_owned())
}

#[test]
fn a_copy_shows_on_the_page_and_enter_pastes_it_where_the_user_was() {
    rig("paste", |rig| {
        rig.copy(Clip::text("eerste"));
        rig.copy(Clip::text("tweede"));
        rig.open();
        assert_eq!(rig.texts(), ["tweede", "eerste"]);
        rig.press(Key::Down);
        assert!(rig.press(Key::Enter), "the panel has to close");
        // Nothing is sent while the panel has the keyboard.
        assert!(!rig.pasted());
        assert!(rig.app.paste_now());
        assert!(rig.pasted());
        assert_eq!(rig.last_written(), [text("eerste")]);
    });
}

#[test]
fn without_a_window_to_paste_into_the_item_is_left_on_the_clipboard() {
    rig("no-target", |rig| {
        rig.copy(Clip::text("blijft"));
        rig.app.opening();
        rig.host.open(Some(PageId::Clipboard));
        rig.frame();
        assert!(!rig.press(Key::Enter));
        assert_eq!(rig.last_written(), [text("blijft")]);
        let gone = PasteError::NotPasted.sentence(Lang::Nl);
        assert_eq!(rig.problem(), Some(gone));
    });
}

#[test]
fn a_window_that_has_gone_is_said_and_the_item_stays_on_the_clipboard() {
    rig("gone", |rig| {
        rig.copy(Clip::text("blijft"));
        rig.open();
        rig.scripted.fail_pastes(PasteError::NotPasted);
        assert!(rig.press(Key::Enter));
        assert!(!rig.app.paste_now());
        assert_eq!(rig.last_written(), [text("blijft")]);
        assert!(rig.problem().is_some());
    });
}

#[test]
fn delete_pin_and_clear_change_the_history() {
    rig("change", |rig| {
        for copied in ["een", "twee", "drie"] {
            rig.copy(Clip::text(copied));
        }
        rig.open();
        rig.click(DELETE);
        assert_eq!(rig.texts(), ["twee", "een"]);
        let oldest = rig.id(1);
        let pin = ClipEffect::Pin {
            id: oldest,
            pinned: true,
        };
        rig.app.carry_out(pin);
        rig.app.carry_out(ClipEffect::ClearAll);
        rig.frame();
        assert_eq!(rig.texts(), ["een"]);
        assert!(rig.host.kit().frame().get(row_id(oldest)).is_some());
    });
}

#[test]
fn forgetting_under_privacy_takes_the_pinned_items_too() {
    rig("forget", |rig| {
        rig.copy(Clip::text("vast"));
        let id = rig.id(0);
        rig.app.carry_out(ClipEffect::Pin { id, pinned: true });
        assert_eq!(rig.app.pinned(), 1);
        rig.app.carry_out(ClipEffect::ForgetAll);
        assert!(rig.texts().is_empty());
        assert_eq!(rig.app.pinned(), 0);
    });
}

#[test]
fn nothing_copied_while_paused_is_ever_looked_at() {
    rig("pause", |rig| {
        rig.open();
        rig.click(PAUSE);
        assert!(!rig.scripted.is_listening());
        rig.scripted.take_events();
        rig.copy(Clip::text("geheim"));
        assert_eq!(rig.scripted.take_events(), Vec::new());
        assert!(rig.texts().is_empty());
        rig.click(PAUSE);
        assert!(rig.scripted.is_listening());
        rig.copy(Clip::text("daarna"));
        assert_eq!(rig.texts(), ["daarna"]);
    });
}

#[test]
fn a_page_that_is_switched_off_records_nothing_and_forgets_what_it_had() {
    rig("page-off", |rig| {
        rig.copy(Clip::text("eerst"));
        let id = rig.id(0);
        rig.app.carry_out(ClipEffect::Pin { id, pinned: true });
        rig.app.allow(false, true);
        assert!(!rig.scripted.is_listening(), "the listener is released");
        assert!(rig.texts().is_empty(), "also what was pinned is gone");
        rig.scripted.take_events();
        rig.copy(Clip::text("geheim"));
        assert_eq!(rig.scripted.take_events(), Vec::new());
        rig.app.allow(true, true);
        assert!(rig.scripted.is_listening());
        assert!(rig.texts().is_empty(), "it starts afresh");
        rig.copy(Clip::text("daarna"));
        assert_eq!(rig.texts(), ["daarna"]);
    });
}

#[test]
fn not_remembering_is_the_same_as_pausing() {
    rig("keep-off", |rig| {
        rig.copy(Clip::text("eerder"));
        rig.app.allow(true, false);
        assert!(!rig.scripted.is_listening());
        assert!(rig.app.lend().unwrap().model().paused);
        rig.scripted.take_events();
        rig.copy(Clip::text("geheim"));
        assert_eq!(rig.scripted.take_events(), Vec::new());
        // What was kept before stays, as with the button.
        assert_eq!(rig.texts(), ["eerder"]);
        rig.app.carry_out(ClipEffect::Pause(false));
        assert!(rig.scripted.is_listening());
        assert!(!rig.app.lend().unwrap().model().paused);
    });
}

#[test]
fn what_a_password_manager_marks_as_private_is_not_even_a_row() {
    rig("private", |rig| {
        let signals = crate::clipboard::privacy::Signals {
            exclude_from_monitors: true,
            ..Default::default()
        };
        rig.copy(Clip::text("wachtwoord").with_signals(signals));
        rig.open();
        assert!(rig.texts().is_empty());
    });
}

#[test]
fn the_answer_of_a_sum_goes_on_the_clipboard() {
    rig("sum", |rig| {
        rig.copy(Clip::text("1250 * 1,21"));
        rig.open();
        rig.click(crate::pages::clipboard::OFFER);
        assert_eq!(rig.last_written(), [text("1512,5")]);
    });
}

#[test]
fn a_search_is_typed_and_its_first_result_is_pasted() {
    rig("search", |rig| {
        rig.copy(Clip::text("appel"));
        rig.copy(Clip::text("peer"));
        rig.open();
        rig.typed("app");
        assert!(rig.press(Key::Enter));
        assert!(rig.app.paste_now());
        assert_eq!(rig.last_written(), [text("appel")]);
    });
}

#[test]
fn a_picture_is_unpacked_elsewhere_and_let_go_when_the_page_hides() {
    rig("picture", |rig| {
        rig.copy(Clip::picture(red_square()));
        rig.open();
        let end = Instant::now() + PATIENCE;
        loop {
            let _ = rig.woken.recv_timeout(Duration::from_millis(50));
            rig.app.take_in();
            let lent = rig.app.lend().unwrap();
            let item = &lent.model().history.items()[0];
            let Content::Image(image) = item.content() else {
                panic!("no picture");
            };
            if matches!(lent.model().pictures.find(image, 4), Found::Ready(_)) {
                break;
            }
            assert!(Instant::now() < end, "it never came");
        }
        assert!(rig.app.pictures.kept() > 0);
        rig.host.hide();
        rig.app.set_wants(Wants::NONE);
        assert_eq!(rig.app.pictures.kept(), 0);
    });
}

#[test]
fn what_was_copied_is_not_in_the_debug_of_the_model() {
    rig("debug", |rig| {
        rig.copy(Clip::text("zeer geheim"));
        let lent = rig.app.lend().unwrap();
        let shown = format!("{:?}", lent.model());
        assert!(!shown.contains("geheim"), "{shown}");
    });
}
