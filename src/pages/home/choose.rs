//! Which widgets the home page shows when it chooses by itself: what
//! plays, the week or the time, and what is in use, as long as there is
//! something behind it. Nothing here reads a model or a clock.

use crate::settings::home::{PLACES, Widget};
use crate::theme::home::{HOLD_MS, LINGER_MS};

/// The one thing that matters most, and whether it can wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Matter {
    #[default]
    None,
    /// A question, a meeting, a call, work that has ended.
    Urgent,
    /// Something that can be done for the app in front.
    Offer,
}

/// What the battery has to say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Charge {
    #[default]
    None,
    Low,
    Charging,
}

/// What there is at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    /// A player has something, playing or paused.
    pub music: bool,
    /// There is a calendar, or an event.
    pub calendar: bool,
    pub matter: Matter,
    /// A focus session or a timer is going on.
    pub focus: bool,
    pub battery: Charge,
    /// The tray holds files.
    pub files: bool,
    /// The note on top has items that are still to be done.
    pub tasks: bool,
}

/// A widget that has a reason to be there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    widget: Widget,
    /// It does not wait for the place of another.
    urgent: bool,
}

impl Facts {
    /// What is in use, the most important first.
    fn in_use(&self) -> Vec<Candidate> {
        let all = [
            (self.matter == Matter::Urgent, Widget::Now, true),
            (self.focus, Widget::Focus, true),
            (self.battery == Charge::Low, Widget::Battery, true),
            (self.matter == Matter::Offer, Widget::Now, false),
            (self.files, Widget::Tray, false),
            (self.tasks, Widget::Notes, false),
            (self.battery == Charge::Charging, Widget::Battery, false),
        ];
        let there = all.into_iter().filter(|(there, ..)| *there);
        there
            .map(|(_, widget, urgent)| Candidate { widget, urgent })
            .collect()
    }
}

/// A widget that has a place.
#[derive(Clone, Copy, Debug)]
struct Held {
    widget: Widget,
    since_ms: u64,
    /// Since when it has no reason to be there any more.
    idle_ms: Option<u64>,
}

/// The choice, and what it has to remember so that widgets do not swap
/// back and forth.
#[derive(Clone, Debug, Default)]
pub(super) struct Choice {
    held: Vec<Held>,
    recheck_ms: Option<u64>,
}

impl Choice {
    /// The widgets to show at `now_ms`, from left to right: at least one
    /// and at most three.
    pub(super) fn of(&mut self, facts: &Facts, now_ms: u64) -> Vec<Widget> {
        let room = PLACES - 1 - usize::from(facts.music);
        self.seat(&facts.in_use(), room, now_ms);
        let time = if facts.calendar {
            Widget::Calendar
        } else {
            Widget::Clock
        };
        let mut widgets = Vec::with_capacity(PLACES);
        if facts.music {
            widgets.push(Widget::Music);
        } else if facts.calendar && self.held.is_empty() {
            // A week alone has the time beside it.
            widgets.push(Widget::Clock);
        }
        widgets.push(time);
        widgets.extend(self.held.iter().map(|held| held.widget));
        widgets
    }

    /// When the choice can change although nothing else does.
    pub(super) const fn recheck_ms(&self) -> Option<u64> {
        self.recheck_ms
    }

    /// Gives the `room` places to those who ask for one. Who sits keeps
    /// the place it has, and new ones come after it.
    fn seat(&mut self, asking: &[Candidate], room: usize, now_ms: u64) {
        let asks = |widget| asking.iter().any(|asks| asks.widget == widget);
        for held in &mut self.held {
            held.idle_ms = if asks(held.widget) {
                None
            } else {
                held.idle_ms.or(Some(now_ms))
            };
        }
        self.held.retain(|held| {
            held.idle_ms
                .is_none_or(|idle| lingers(held.widget) && now_ms < idle + LINGER_MS)
        });
        let mut ranked = asking.to_vec();
        for held in self.held.iter().filter(|held| held.idle_ms.is_some()) {
            ranked.push(Candidate {
                widget: held.widget,
                urgent: false,
            });
        }
        let plain: Vec<Widget> = ranked.iter().take(room).map(|asks| asks.widget).collect();
        ranked.sort_by_key(|asks| (!asks.urgent, !self.is_kept(asks.widget, now_ms)));
        ranked.truncate(room);

        let chosen = |widget| ranked.iter().any(|asks| asks.widget == widget);
        self.held.retain(|held| chosen(held.widget));
        for asks in &ranked {
            if !self.held.iter().any(|held| held.widget == asks.widget) {
                self.held.push(Held {
                    widget: asks.widget,
                    since_ms: now_ms,
                    idle_ms: None,
                });
            }
        }
        self.recheck_ms = self.next_change(&plain);
    }

    /// Whether `widget` came so short ago that it keeps its place.
    fn is_kept(&self, widget: Widget, now_ms: u64) -> bool {
        self.held.iter().any(|held| {
            held.widget == widget && (now_ms < held.since_ms + HOLD_MS || held.idle_ms.is_some())
        })
    }

    /// When someone who sits has to make way: for what `plain` rank would
    /// have there, or because its reason is gone.
    fn next_change(&self, plain: &[Widget]) -> Option<u64> {
        let leaves = self.held.iter().filter_map(|held| match held.idle_ms {
            Some(idle) => Some(idle + LINGER_MS),
            None if !plain.contains(&held.widget) => Some(held.since_ms + HOLD_MS),
            None => None,
        });
        leaves.min()
    }
}

/// Whether `widget` has something true to show for a moment after its
/// reason is gone: the last item that was ticked, the battery that is
/// full.
const fn lingers(widget: Widget) -> bool {
    matches!(widget, Widget::Notes | Widget::Battery)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Widget::{Battery, Calendar, Clock, Focus, Music, Notes, Now, Tray};

    fn at_once(facts: Facts) -> Vec<Widget> {
        Choice::default().of(&facts, 1_000)
    }

    /// Every combination of what there can be.
    fn all() -> Vec<Facts> {
        let mut all = Vec::new();
        for bits in 0..32_u32 {
            let bit = |at: u32| bits >> at & 1 == 1;
            for matter in [Matter::None, Matter::Urgent, Matter::Offer] {
                for battery in [Charge::None, Charge::Low, Charge::Charging] {
                    all.push(Facts {
                        music: bit(0),
                        calendar: bit(1),
                        focus: bit(2),
                        files: bit(3),
                        tasks: bit(4),
                        matter,
                        battery,
                    });
                }
            }
        }
        all
    }

    #[test]
    fn with_nothing_at_all_there_is_the_time() {
        assert_eq!(at_once(Facts::default()), [Clock]);
    }

    #[test]
    fn only_what_there_is_something_behind_shows_and_never_twice() {
        for facts in all() {
            let widgets = at_once(facts);
            assert!((1..=PLACES).contains(&widgets.len()), "{facts:?}");
            for (at, widget) in widgets.iter().enumerate() {
                assert!(!widgets[..at].contains(widget), "{facts:?}");
                let there = match widget {
                    Music => facts.music,
                    Calendar => facts.calendar,
                    Clock => !facts.calendar || widgets.len() == 2,
                    Now => facts.matter != Matter::None,
                    Focus => facts.focus,
                    Notes => facts.tasks,
                    Tray => facts.files,
                    Battery => facts.battery != Charge::None,
                    Widget::Clipboard => false,
                };
                assert!(there, "{widget:?} with {facts:?}");
            }
            assert_eq!(widgets.contains(&Calendar), facts.calendar, "{facts:?}");
            assert_eq!(widgets.first() == Some(&Music), facts.music, "{facts:?}");
        }
    }

    #[test]
    fn the_week_alone_has_the_time_beside_it() {
        let week = Facts {
            calendar: true,
            ..Facts::default()
        };
        assert_eq!(at_once(week), [Clock, Calendar]);
        let music = Facts {
            music: true,
            ..week
        };
        assert_eq!(at_once(music), [Music, Calendar]);
    }

    #[test]
    fn what_matters_more_goes_first() {
        let busy = Facts {
            music: true,
            calendar: true,
            matter: Matter::Urgent,
            focus: true,
            battery: Charge::Low,
            files: true,
            tasks: true,
        };
        assert_eq!(at_once(busy), [Music, Calendar, Now]);
        let quiet = Facts {
            music: false,
            matter: Matter::Offer,
            focus: false,
            ..busy
        };
        assert_eq!(at_once(quiet), [Calendar, Battery, Now]);
        let calm = Facts {
            matter: Matter::None,
            battery: Charge::Charging,
            ..quiet
        };
        assert_eq!(at_once(calm), [Calendar, Tray, Notes]);
    }

    const WEEK: Facts = Facts {
        music: false,
        calendar: true,
        matter: Matter::None,
        focus: false,
        battery: Charge::None,
        files: false,
        tasks: false,
    };

    #[test]
    fn a_widget_keeps_its_place_while_others_come_and_go() {
        let mut choice = Choice::default();
        let notes = Facts {
            music: true,
            tasks: true,
            ..WEEK
        };
        assert_eq!(choice.of(&notes, 0), [Music, Calendar, Notes]);
        // Files rank higher, and wait until the note has been there for
        // a while.
        let both = Facts {
            files: true,
            ..notes
        };
        assert_eq!(choice.of(&both, 1_000), [Music, Calendar, Notes]);
        assert_eq!(choice.recheck_ms(), Some(HOLD_MS));
        assert_eq!(choice.of(&both, HOLD_MS), [Music, Calendar, Tray]);
        // Nothing waits any more, so nothing has to be looked at again.
        assert_eq!(choice.recheck_ms(), None);
        // A session the user starts does not wait.
        let started = Facts {
            focus: true,
            ..both
        };
        let now = HOLD_MS + 1_000;
        assert_eq!(choice.of(&started, now), [Music, Calendar, Focus]);
    }

    #[test]
    fn who_sits_does_not_move_over_for_who_comes() {
        let mut choice = Choice::default();
        let notes = Facts {
            tasks: true,
            ..WEEK
        };
        assert_eq!(choice.of(&notes, 0), [Calendar, Notes]);
        let focus = Facts {
            focus: true,
            ..notes
        };
        assert_eq!(choice.of(&focus, 1_000), [Calendar, Notes, Focus]);
        assert_eq!(choice.of(&focus, 9 * HOLD_MS), [Calendar, Notes, Focus]);
    }

    #[test]
    fn the_last_item_that_is_ticked_stays_in_sight_for_a_moment() {
        let mut choice = Choice::default();
        let notes = Facts {
            tasks: true,
            ..WEEK
        };
        choice.of(&notes, 0);
        let late = 10 * HOLD_MS;
        assert_eq!(choice.of(&WEEK, late), [Calendar, Notes]);
        assert_eq!(choice.recheck_ms(), Some(late + LINGER_MS));
        // Ticked off again, it is as it was.
        assert_eq!(choice.of(&notes, late + 1), [Calendar, Notes]);
        assert_eq!(choice.recheck_ms(), None);
        choice.of(&WEEK, late + 2);
        assert_eq!(choice.of(&WEEK, late + 2 + LINGER_MS), [Clock, Calendar]);
        // A player that closes leaves at once: there is nothing to show.
        let music = Facts {
            music: true,
            ..WEEK
        };
        choice.of(&music, 0);
        assert_eq!(choice.of(&WEEK, 1), [Clock, Calendar]);
    }
}
