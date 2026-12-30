//! Keeps the facts behind the look up to date, on what Windows reports.

use std::rc::Rc;

use super::{Chooser, Facts};
use crate::platform::service_window::{ServiceWindow, Subscription, message};
use crate::platform::{power, session};

/// While this lives, the chooser hears of every change of a fact. Nothing
/// is polled: each of the facts has a message that says it may have
/// changed, and then all of them are read again.
pub struct Watch {
    _messages: [Subscription; 4],
    // Windows may refuse either. The facts then stay as they were read
    // last, until another message comes.
    _power: Option<power::Subscription>,
    _session: Option<session::Subscription>,
}

impl Watch {
    /// Starts with a fresh reading for `chooser`. From then on `changed`
    /// is called when the look became another one, on the thread of
    /// `service`: the moment to draw the panel anew. `read` is
    /// [`crate::platform::look_facts::read`], except in a test.
    pub fn start(
        service: &ServiceWindow,
        chooser: Rc<Chooser>,
        read: impl Fn() -> Facts + 'static,
        changed: impl Fn() + 'static,
    ) -> Self {
        chooser.set_facts(read());
        let look_again: Rc<dyn Fn()> = Rc::new(move || {
            if chooser.set_facts(read()) {
                changed();
            }
        });
        let on = |number: u32, matters: fn(usize) -> bool| {
            let look_again = Rc::clone(&look_again);
            service.subscribe(number, move |values| {
                if matters(values.wparam) {
                    look_again();
                }
            })
        };
        Self {
            _messages: [
                // Transparency and contrast themes.
                on(message::SETTING_CHANGE, |_| true),
                on(message::POWER, power::is_change),
                // A session that goes to another PC gets its screen too.
                on(message::DISPLAY_CHANGE, |_| true),
                on(message::SESSION_CHANGE, session::is_change),
            ],
            _power: power::Subscription::register(service.handle().raw()).ok(),
            _session: session::Subscription::register(service.handle().raw()).ok(),
        }
    }
}

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use std::cell::Cell;

    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

    use super::*;
    use crate::dev::desktop::IsolatedDesktop;
    use crate::look::Look;
    use crate::settings::appearance::Surface;

    /// Sends the message as Windows does. Some of them cannot be queued.
    fn say(service: &ServiceWindow, number: u32, kind: usize) {
        // SAFETY: the window belongs to this thread, and none of these
        // messages reads its second value as a pointer when it is null.
        unsafe { SendMessageW(service.handle().raw(), number, WPARAM(kind), LPARAM(0)) };
    }

    #[test]
    fn every_kind_of_message_makes_it_look_again() {
        let class = format!("Notch.Test.Look.{}", std::process::id());
        let test = move || {
            let service = ServiceWindow::create(&class).unwrap();
            let chooser = Rc::new(Chooser::new(Surface::Automatic, Facts::UNKNOWN));
            let facts = Rc::new(Cell::new(Facts::IDEAL));
            let told = Rc::new(Cell::new(0));
            let (source, sink) = (Rc::clone(&facts), Rc::clone(&told));
            let watch = Watch::start(
                &service,
                Rc::clone(&chooser),
                move || source.get(),
                move || sink.set(sink.get() + 1),
            );
            // The first reading is for whoever starts the watch, not news.
            assert_eq!((chooser.look(), told.get()), (Look::Glass, 0));

            let news = [
                (message::SETTING_CHANGE, 0),
                (message::POWER, power_changed()),
                (message::DISPLAY_CHANGE, 32),
                (message::SESSION_CHANGE, session::REMOTE_CONNECT),
            ];
            for (count, (number, kind)) in news.into_iter().enumerate() {
                let remote = count % 2 == 0;
                facts.set(Facts {
                    remote,
                    ..Facts::IDEAL
                });
                say(&service, number, kind);
                assert_eq!(told.get(), count + 1, "message {number:#x}");
            }
            // Nothing changed, so there is nothing to tell.
            say(&service, message::SETTING_CHANGE, 0);
            assert_eq!(told.get(), 4);

            drop(watch);
            facts.set(Facts::UNKNOWN);
            say(&service, message::SETTING_CHANGE, 0);
            assert_eq!((chooser.look(), told.get()), (Look::Glass, 4));
        };
        IsolatedDesktop::create().unwrap().run(test).unwrap();
    }

    fn power_changed() -> usize {
        (0..usize::MAX)
            .find(|kind| power::is_change(*kind))
            .unwrap()
    }
}
