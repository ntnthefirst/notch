//! To-dos on the page: typing one, the switch, ticking, and what of
//! earlier days is still open.

use super::*;

#[test]
fn a_line_that_starts_as_a_to_do_saves_one_and_the_switch_makes_it_an_event() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    for switched in [false, true] {
        bench.click(entry::FIELD);
        bench.enter("taak kaas kopen vrijdag");
        bench.settle();
        if switched {
            bench.click(entry::TASK);
            bench.settle();
        }
        let effects = asked(&bench.key(Key::Enter));
        let [CalendarEffect::Add(draft)] = &effects[..] else {
            panic!("{effects:?}");
        };
        assert_eq!(draft.summary, "kaas kopen");
        assert_eq!(draft.task.is_some(), !switched);
        bench.settle();
    }
}

#[test]
fn today_shows_what_is_still_open_and_a_box_ticks_it() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).with_todos();
    let mut bench = open(&offscreen, world);
    bench.settle();
    let now = bench.world.wall().instant();
    let agenda = bench.world.calendar.agenda();
    let months = bench.world.calendar.store.clone();
    let items = agenda::items(&agenda, today(), today(), now);
    // The sample week starts after the one that is late: the store holds
    // it, and the plan of the page finds it.
    assert!(months.own_events().iter().any(|event| event.is_open_task()));
    let open_task = |item: &Item<'_, '_>| item.entry.event.is_open_task();
    let index = items.iter().position(open_task).unwrap();
    let tick = agenda::tick_id(index);
    bring_into_view(&mut bench, tick);
    let effects = asked(&bench.click(tick));
    assert!(
        matches!(effects[..], [CalendarEffect::Tick(_)]),
        "{effects:?}"
    );
}
