use super::*;
use crate::widgets::layout::HitAction;
use crate::widgets::model::Size;

fn texts(card: &Card, lang: Lang) -> Vec<String> {
    let items = card.layout(lang).items.into_iter();
    items
        .filter_map(|item| match item {
            Item::Text(run) => Some(run.text),
            _ => None,
        })
        .collect()
}

fn missing(card: &Card, lang: Lang) -> usize {
    let items = card.layout(lang).items.into_iter();
    items
        .filter(|item| matches!(item, Item::Text(run) if run.missing))
        .count()
}

#[test]
fn the_shipped_widgets_show_their_data_without_a_gap() {
    for lang in Lang::ALL {
        let sample = sample(State::Full, lang).unwrap();
        assert_eq!(sample.cards.len(), shipped::ALL.len());
        for card in &sample.cards {
            let id = card.widget.id.as_str();
            assert!(shipped::find(id).is_some());
            assert_eq!(missing(card, lang), 0, "{id}");
            assert_eq!(card.layout(lang).hidden, 0, "{id}");
            assert!(card.problem.is_none());
        }
        assert!(sample.skipped.is_empty());
        assert_eq!(sample.layouts().len(), sample.cards.len());
    }
}

#[test]
fn the_cards_say_what_the_moment_makes_of_them() {
    let sample = sample(State::Full, Lang::Nl).unwrap();
    let shown = |index: usize| texts(&sample.cards[index], Lang::Nl);
    assert!(shown(0).contains(&"Weer in Utrecht".to_owned()));
    // From Tuesday 10:56 to the start of Friday: two days and thirteen hours.
    assert!(shown(1).contains(&"2".to_owned()), "{:?}", shown(1));
    assert!(shown(1).iter().any(|text| text.starts_with("13 uur")));
    assert!(shown(2).contains(&"2/3".to_owned()));
    assert!(shown(3).contains(&"kraanvogel-studio/zeewind".to_owned()));
    assert!(shown(4).contains(&"23%".to_owned()));
    assert_eq!(sample.cards[2].ticks.len(), 2);
}

#[test]
fn widgets_on_the_network_wait_and_fail() {
    for lang in Lang::ALL {
        let waiting = sample(State::Waiting, lang).unwrap();
        let unanswered = waiting.cards.iter().filter(|card| card.data.is_none());
        let unanswered: Vec<&Card> = unanswered.collect();
        assert_eq!(unanswered.len(), 2);
        for card in unanswered {
            assert!(missing(card, lang) > 0 && card.problem.is_none());
        }

        let failing = sample(State::Failing, lang).unwrap();
        let problems = failing
            .cards
            .iter()
            .filter_map(|card| card.problem.as_ref());
        let problems: Vec<&String> = problems.collect();
        assert_eq!(problems.len(), 2);
        assert!(problems[1].contains("429"));
        let skipped = &failing.skipped;
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains(files::BROKEN_NAME), "{}", skipped[0]);
    }
    assert!(sample(State::Empty, Lang::Nl).unwrap().cards.is_empty());
}

#[test]
fn hand_written_widgets_pass_the_validator_and_fill_their_cards() {
    for lang in Lang::ALL {
        let sample = sample(State::Busy, lang).unwrap();
        assert_eq!(sample.cards.len(), shipped::ALL.len() + 2);
        let sprint = &sample.cards[5];
        assert_eq!(sprint.widget.size, Size::Large);
        assert!(
            texts(sprint, lang)
                .iter()
                .any(|text| text.chars().count() > 150)
        );
        let build = &sample.cards[6];
        assert_eq!(missing(build, lang), 0);
        let hits = build.layout(lang).hits;
        assert!(matches!(&hits[0].action, HitAction::Report(action) if action == "rebuild"));
    }
}
