//! The AI page as a whole, off screen. Most of this is about what does
//! not answer a question.

use super::answers::DISMISS;
use super::overview::{notice_close, question_row};
use super::*;
use crate::ai::Tool;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::geometry::{Point, Rect};
use crate::pages::Input;
use crate::pages::scenes::ai as scene;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::world::World;
use crate::strings::Lang;
use crate::ui::{Element, Stroke};

const STATES: &[review::State] = &[
    ("sessions", scene::sessions),
    ("a question", scene::asked),
    ("six answers", scene::six_answers),
    ("crowded", scene::crowded),
    ("nothing linked", scene::nothing_linked),
    ("tools not there", scene::not_there),
    ("still loading", World::quiet),
];

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Ai)
}

fn view<'b>(bench: &'b mut Bench<'_>) -> &'b mut AiView {
    bench.world.ai.as_mut().unwrap()
}

fn asked(bench: &mut Bench<'_>) -> u64 {
    view(bench).questions[0].id
}

/// What the page asked of the app, apart from what every page may ask.
fn own(effects: &[Effect]) -> Vec<AiEffect> {
    let own = effects.iter().filter_map(|effect| match effect {
        Effect::Ai(effect) => Some(*effect),
        _ => None,
    });
    own.collect()
}

fn answers(bench: &Bench<'_>, question: u64) -> Vec<Element> {
    (0..6)
        .map(|index| answer_id(question, index))
        .filter(|id| bench.has(*id))
        .map(|id| bench.element(id))
        .collect()
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Ai, STATES);
}

#[test]
fn a_click_picks_exactly_the_answer_under_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let question = asked(&mut bench);
    for option in 0..3 {
        let effects = bench.click(answer_id(question, option));
        assert_eq!(own(&effects), [AiEffect::Answer { question, option }]);
    }
}

#[test]
fn no_answer_is_favoured() {
    let offscreen = Offscreen::new().unwrap();
    for world in [scene::asked(Lang::Nl), scene::six_answers(Lang::En)] {
        let mut bench = open(&offscreen, world);
        let question = asked(&mut bench);
        let given = view(&mut bench).questions[0].options.clone();
        let shown = answers(&bench, question);
        assert_eq!(shown.len(), given.len());
        let size = |rect: Rect| (rect.width(), rect.height());
        for (element, option) in shown.iter().zip(&given) {
            assert_eq!(size(element.rect), size(shown[0].rect));
            assert!(!element.selected && !element.disabled && element.guarded);
            assert_eq!(bench.host.kit().frame().name(element), option);
        }
        // In the order they were given, row by row.
        let order: Vec<(f32, f32)> = shown
            .iter()
            .map(|element| (element.rect.top(), element.rect.left()))
            .collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(bench.focused(), None);
    }
}

#[test]
fn a_key_answers_nothing_the_user_did_not_move_to() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let question = asked(&mut bench);
    for key in [Key::Enter, Key::Space, Key::Down, Key::Enter] {
        assert_eq!(own(&bench.key(key)), []);
    }

    // A press that is dragged off leaves the focus behind, without a ring.
    let at = bench.element(answer_id(question, 0)).rect.center();
    let mut effects = bench.act(Input::Down {
        at,
        shift: false,
        ctrl: false,
    });
    let away = Point::new(at.x, at.y + 400.0);
    effects.extend(bench.act(Input::Move(away)));
    effects.extend(bench.act(Input::Up(away)));
    bench.draw();
    effects.extend(bench.key(Key::Enter));
    effects.extend(bench.key(Key::Space));
    assert_eq!(own(&effects), []);
}

#[test]
fn the_keyboard_answers_once_the_user_moved_to_an_answer() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::six_answers(Lang::Nl));
    let question = asked(&mut bench);
    let last = answer_id(question, 5);
    for _ in 0..40 {
        if bench.focused() == Some(last) {
            break;
        }
        assert_eq!(own(&bench.key(Key::Tab)), []);
    }
    bench.settle();
    assert_eq!(bench.focused(), Some(last));
    let effects = bench.key(Key::Enter);
    let option = 5;
    assert_eq!(own(&effects), [AiEffect::Answer { question, option }]);
}

#[test]
fn closing_and_leaving_give_no_answer() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let question = asked(&mut bench);

    let escaped = bench.key(Key::Escape);
    assert_eq!(escaped, [Effect::Close]);

    let back = bench.click(BACK);
    assert_eq!(own(&back), []);
    assert!(answers(&bench, question).is_empty());
    bench.settle();
    bench.click(question_row(question));
    bench.settle();

    let closed = bench.click(DISMISS);
    assert_eq!(own(&closed), [AiEffect::DismissQuestion(question)]);
}

#[test]
fn answers_that_just_appeared_take_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let first = asked(&mut bench);
    bench.click(BACK);
    bench.settle();
    bench.click(question_row(first));
    assert!(bench.element(answer_id(first, 0)).disabled);
    assert_eq!(own(&bench.click(answer_id(first, 0))), []);
    bench.settle();
    assert_eq!(own(&bench.click(answer_id(first, 0))).len(), 1);

    // The same holds when the page comes on screen again.
    bench.host.open(Some(PageId::Home));
    bench.settle();
    bench.host.open(Some(PageId::Ai));
    bench.draw();
    bench.world.wait(0.1);
    bench.draw();
    assert_eq!(own(&bench.click(answer_id(first, 0))), []);
}

#[test]
fn a_question_that_changed_since_the_frame_cannot_be_answered() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let question = asked(&mut bench);
    let at = bench.element(answer_id(question, 0)).rect.center();
    view(&mut bench).questions[0].options[0] = "Alles verwijderen".to_owned();
    let mut effects = bench.act(Input::Down {
        at,
        shift: false,
        ctrl: false,
    });
    effects.extend(bench.act(Input::Up(at)));
    assert_eq!(own(&effects), []);
}

#[test]
fn a_question_that_ran_out_cannot_be_answered() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::asked(Lang::Nl));
    let question = asked(&mut bench);
    let at = bench.element(answer_id(question, 0)).rect.center();
    bench.world.wait(3600.0);
    let mut effects = bench.act(Input::Down {
        at,
        shift: false,
        ctrl: false,
    });
    effects.extend(bench.act(Input::Up(at)));
    bench.draw();
    assert_eq!(own(&effects), []);
    assert!(answers(&bench, question).is_empty());
    assert!(!bench.has(question_row(question)));
}

#[test]
fn a_question_that_ended_is_not_replaced_by_the_next_one() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::quiet(Lang::Nl).with_ai(State::Busy));
    let ids: Vec<u64> = view(&mut bench).questions.iter().map(|q| q.id).collect();
    let at = bench.element(answer_id(ids[0], 0)).rect.center();
    view(&mut bench).questions.remove(0);
    bench.draw();
    assert!(ids.iter().all(|id| answers(&bench, *id).is_empty()));
    assert!(bench.has(question_row(ids[1])));
    bench.settle();
    // Nor does a press where an answer stood pick one of the next.
    assert!(!matches!(
        own(&bench.click_at(at)).as_slice(),
        [AiEffect::Answer { .. }]
    ));
}

#[test]
fn a_switch_shows_what_changes_before_it_links() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::sessions(Lang::Nl));
    let desktop = switch_id(Tool::ClaudeDesktop);
    assert_eq!(own(&bench.click(desktop)), []);
    assert!(bench.has(confirm::LINK) && !bench.has(desktop));
    bench.settle();
    assert_eq!(own(&bench.click(confirm::CANCEL)), []);
    bench.settle();
    bench.click(desktop);
    bench.settle();
    let effects = bench.click(confirm::LINK);
    assert_eq!(own(&effects), [AiEffect::Link(Tool::ClaudeDesktop)]);

    bench.settle();
    let off = bench.click(switch_id(Tool::ClaudeCode));
    assert_eq!(own(&off), [AiEffect::Unlink(Tool::ClaudeCode)]);
}

#[test]
fn escape_leaves_the_list_of_changes_without_linking() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::sessions(Lang::Nl));
    bench.click(switch_id(Tool::ClaudeDesktop));
    assert_eq!(bench.key(Key::Escape), []);
    assert!(!bench.has(confirm::LINK));
}

#[test]
fn a_tool_that_is_not_there_cannot_be_switched() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::not_there(Lang::En));
    for tool in Tool::ALL {
        assert!(bench.element(switch_id(tool)).disabled);
        assert_eq!(own(&bench.click(switch_id(tool))), []);
    }
}

#[test]
fn a_notice_can_be_closed() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, scene::sessions(Lang::Nl));
    let notice = view(&mut bench).notices[0].id;
    for _ in 0..40 {
        if bench.focused() == Some(notice_close(notice)) {
            break;
        }
        bench.press(Stroke::new(Key::Tab));
    }
    bench.settle();
    let effects = bench.key(Key::Enter);
    assert_eq!(own(&effects), [AiEffect::DismissNotice(notice)]);
}

#[test]
fn a_waiting_question_goes_first_on_the_small_notch_and_the_home_tile() {
    use crate::pages::smart::{Ranking, Showing};

    let world = World::new(Lang::Nl).with_ai(State::Waiting);
    world.lend(1.0, |cx| {
        let mut ranking = Ranking::default();
        ranking.update(cx);
        assert!(matches!(ranking.small(cx), Showing::Question(_)));
    });

    let offscreen = Offscreen::new().unwrap();
    let mut bench = Bench::open(&offscreen, world, PageId::Home);
    let frame = bench.host.kit().frame();
    let look = frame
        .elements()
        .iter()
        .find(|element| frame.name(element) == "Bekijk")
        .map(|element| element.rect.center())
        .unwrap();
    // It opens the page; it answers nothing.
    let effects = bench.click_at(look);
    assert_eq!(own(&effects), []);
    bench.settle();
    let question = asked(&mut bench);
    assert!(bench.has(answer_id(question, 0)));
}
