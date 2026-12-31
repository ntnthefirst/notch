//! What the smart layer shows on the small notch, and what a press on it
//! asks for.

use super::super::draw::WORDS;
use super::*;
use crate::ai::Tool;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::{Input, PageId};
use crate::strings::Lang;

const MEETING_APP: &[Offer] = &[Offer::MuteMicrophone, Offer::Mirror];

fn small(offscreen: &Offscreen, world: World) -> Bench<'_> {
    let mut bench = Bench::new(offscreen, world);
    bench.draw_small();
    bench
}

fn press(bench: &mut Bench<'_>, id: Id) -> Vec<Effect> {
    let at = bench.element(id).rect.center();
    let (shift, ctrl) = (false, false);
    bench.act(Input::Down { at, shift, ctrl });
    bench.act(Input::Up(at))
}

const fn smart(effect: SmartEffect) -> Effect {
    Effect::Smart(effect)
}

#[test]
fn a_question_leads_to_its_page_and_answers_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).asked_by(Some(Tool::Codex));
    let mut bench = small(&offscreen, world);
    assert_eq!(bench.name(WORDS), "Codex");
    assert_eq!(bench.name(FIGURE), Text::AiQuestion.get(Lang::Nl));
    let waved = press(&mut bench, DISMISS);
    assert_eq!(waved, [smart(SmartEffect::Dismiss)]);
    let opened = press(&mut bench, NOTCH);
    assert_eq!(opened, [smart(SmartEffect::Taken), Effect::Open]);
    assert_eq!(bench.host.current(), Some(PageId::Ai));
}

#[test]
fn a_download_offers_what_can_be_done_with_it() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).with_download("foto.png", true);
    let mut bench = small(&offscreen, world);
    assert_eq!(bench.name(WORDS), "foto.png");
    for action in [
        DownloadAction::Open,
        DownloadAction::Keep,
        DownloadAction::Convert,
    ] {
        let asked = press(&mut bench, download(action));
        assert_eq!(asked, [smart(SmartEffect::Download(action))]);
    }
    // A press beside the buttons opens the panel and nothing else.
    assert_eq!(press(&mut bench, WORDS), [Effect::Open]);

    let world = World::new(Lang::Nl).with_download("a.exe", false);
    let bench = small(&offscreen, world);
    assert!(!bench.has(download(DownloadAction::Convert)));
}

#[test]
fn the_nudge_goes_back_to_the_window_of_the_work() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).with_nudge().with_nudge_on_the_notch();
    let mut bench = small(&offscreen, world);
    assert!(matches!(
        press(&mut bench, BACK).as_slice(),
        [
            Effect::ShowApp(_),
            Effect::Focus(FocusEffect::IgnoreNudge),
            Effect::Smart(SmartEffect::Taken)
        ]
    ));
    // Without such a window there is nothing to go back to.
    let bench = small(&offscreen, World::new(Lang::Nl).with_nudge_on_the_notch());
    assert!(!bench.has(BACK));
    assert!(bench.has(DISMISS));
}

#[test]
fn what_fits_the_app_in_front_can_be_done_from_the_notch() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = World::quiet(Lang::Nl)
        .in_front("Zoom", MEETING_APP, 0)
        .offered_on_the_notch();
    world.microphone = Some(true);
    let mut bench = small(&offscreen, world);
    assert_eq!(bench.name(WORDS), "Zoom");
    let mute = offer(Offer::MuteMicrophone);
    // Muted already: the same button undoes it.
    assert_eq!(bench.name(mute), Text::MicrophoneUnmute.get(Lang::Nl));
    let asked = press(&mut bench, mute);
    assert_eq!(asked, [smart(SmartEffect::Offer(Offer::MuteMicrophone))]);
    let files = World::quiet(Lang::Nl)
        .in_front("Verkenner", &[Offer::Convert], 3)
        .offered_on_the_notch();
    assert_eq!(small(&offscreen, files).name(WORDS), "3 bestanden");
}

#[test]
fn a_reminder_goes_before_a_notice() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl)
        .with_reminder("Tandarts", Some(10))
        .with_download("foto.png", true);
    let mut bench = small(&offscreen, world);
    assert_eq!(bench.name(WORDS), "Tandarts");
    let opened = press(&mut bench, NOTCH);
    assert!(!opened.contains(&smart(SmartEffect::Taken)));
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
}

#[test]
fn what_fits_only_has_room_beside_the_clock_the_music_and_a_call() {
    let room = |world: World| world.lend(1.0, crate::pages::smart::has_room);
    let zoom = |world: World| world.in_front("Zoom", MEETING_APP, 0);
    let pdf = |world: World| world.in_front("Word", &[Offer::SaveAsPdf], 0);
    let quiet = || World::quiet(Lang::Nl);
    assert!(room(pdf(quiet())));
    assert!(room(pdf(quiet().with_media(State::Full))));
    assert!(!room(pdf(quiet().with_focus(State::Full))));
    assert!(!room(pdf(quiet().with_call(State::Full))));
    assert!(room(zoom(quiet().with_call(State::Full))));
    assert!(!room(quiet()));
}
