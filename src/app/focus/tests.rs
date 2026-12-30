//! The whole way with fakes: a click on the page, the effect, the port,
//! the model and the next frame.

use std::sync::Arc;

use super::{FocusPart, FocusPorts, Handed};
use crate::appicons::fake::FakeIcons;
use crate::dev::offscreen::Offscreen;
use crate::focus::Phase;
use crate::notifications::OpenError;
use crate::opener::fake::{FakeOpener, Opened};
use crate::pages::focus::{Apps, ids};
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::{Effect, PageId, Want};
use crate::smart::front::fake::FakeFront;
use crate::smart::front::{FrontWindow, WindowId};
use crate::sound::fake::{Call, FakeSound};
use crate::sound::{Level, SoundError};
use crate::strings::Lang;
use crate::system::battery::Reading;
use crate::system::brightness::{Kind, Percent, Screen};
use crate::system::dimmer::fake::{Call as DimCall, FakeDimmer};
use crate::system::installed::Unlisted;
use crate::system::installed::fake::FakeInstalled;
use crate::system::launcher::App;
use crate::system::meters::fake::FakeMeters;
use crate::system::quick::Action;
use crate::theme::clock::{HOUR_MS, MINUTE_MS};

/// A PC of fakes.
#[derive(Default)]
struct Pc {
    dimmer: FakeDimmer,
    meters: FakeMeters,
    installed: FakeInstalled,
    opener: FakeOpener,
    front: FakeFront,
    sound: FakeSound,
    icons: FakeIcons,
}

impl Pc {
    fn new() -> Self {
        let pc = Self::default();
        pc.sound.put_output(Some(Level {
            volume: 0.5,
            muted: false,
        }));
        pc.sound.put_microphone(Some(false));
        pc.dimmer.put(vec![Screen {
            kind: Kind::BuiltIn,
            name: String::new(),
            brightness: Ok(Percent::new(60)),
        }]);
        pc.installed.put(Ok(vec![App {
            name: "Kladblok".to_owned(),
            id: "Sample.Kladblok".to_owned(),
        }]));
        pc
    }

    fn part(&self) -> FocusPart {
        let ports = FocusPorts {
            dimmer: Box::new(self.dimmer.clone()),
            meters: Box::new(self.meters.clone()),
            installed: Arc::new(self.installed.clone()),
            opener: Arc::new(self.opener.clone()),
            front: Arc::new(self.front.clone()),
            icons: self.icons.maker(),
        };
        FocusPart::new(ports, Lang::Nl, Arc::new(|| {}))
    }

    fn bring(&self, process: &str, class: &str) {
        self.front.put(Some(FrontWindow {
            window: WindowId::from_raw(7),
            process: process.to_owned(),
            window_class: class.to_owned(),
        }));
    }
}

/// What the run loop does between an input and the next frame.
struct Run<'a> {
    pc: Pc,
    part: FocusPart,
    bench: Bench<'a>,
}

impl<'a> Run<'a> {
    fn new(offscreen: &'a Offscreen, pc: Pc) -> Self {
        let part = pc.part();
        let world = World::quiet(Lang::Nl).at(0);
        let bench = Bench::open(offscreen, world, PageId::Focus);
        let mut run = Self { pc, part, bench };
        run.frame();
        run
    }

    /// Lends the part to the pages and draws.
    fn frame(&mut self) {
        let wanted = self.bench.wants().has(Want::System);
        self.part.show(wanted, &mut self.pc.sound);
        self.part.finish_work();
        let world = &mut self.bench.world;
        world.focus = self.part.session().cloned();
        world.timer = self.part.timer().copied();
        world.focus_board = Some(self.part.board().clone());
        world.system = Some(self.part.system().clone());
        world.sound = self.part.sound();
        self.bench.settle();
    }

    /// Carries out what the page asked, and draws the answer.
    fn carry_out(&mut self, effects: Vec<Effect>) -> Vec<Handed> {
        let now = self.bench.world.now_ms();
        let handed = effects
            .iter()
            .filter_map(|effect| self.part.apply(effect, now, &mut self.pc.sound))
            .collect();
        self.frame();
        handed
    }

    fn click(&mut self, id: crate::ui::Id) -> Vec<Handed> {
        let effects = self.bench.click(id);
        self.carry_out(effects)
    }

    fn system(&mut self) {
        let effects = self.bench.click(ids::SYSTEM_TAB);
        self.carry_out(effects);
    }

    fn later(&mut self, ms: u64) -> Option<crate::focus::Nudge> {
        self.bench.world.wait(ms as f64 / 1_000.0);
        let nudge = self.part.tick(self.bench.world.now_ms());
        self.frame();
        nudge
    }
}

#[test]
fn a_session_runs_holds_notifications_and_ends_with_them() {
    let offscreen = Offscreen::new().unwrap();
    let mut run = Run::new(&offscreen, Pc::new());
    assert!(!run.part.hold("slack.exe", 1));
    run.click(ids::START);
    assert!(run.part.session().is_some());
    assert!(run.part.hold("slack.exe", 2));
    assert!(run.part.take_released().is_empty());
    let now = run.bench.world.now_ms();
    let left = run.part.next_wake_ms(now).unwrap() - now;
    assert!(left > 24 * MINUTE_MS && left <= 25 * MINUTE_MS, "{left}");

    // The PC sleeps through the end: the session is over, not longer.
    run.later(10 * HOUR_MS);
    assert!(run.part.session().is_none());
    let summary = run.part.board().summary.clone().unwrap();
    assert!(summary.completed);
    assert_eq!(summary.focused_ms, 25 * MINUTE_MS);
    assert_eq!(summary.held, 1);
    assert_eq!(run.part.take_released().len(), 1);
}

#[test]
fn a_distracting_app_gets_a_nudge_and_nothing_else_happens_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.bring("Discord.exe", "Chrome_WidgetWin_1");
    let mut run = Run::new(&offscreen, pc);
    run.click(ids::START);
    let nudge = run.later(MINUTE_MS).unwrap();
    assert_eq!(nudge.app, "discord");
    assert_eq!(run.part.board().nudge.as_ref(), Some(&nudge));
    assert!(run.pc.opener.opened().is_empty());

    run.pc.bring("Code.exe", "Chrome_WidgetWin_1");
    run.part.front_changed(run.bench.world.now_ms());
    assert_eq!(run.part.board().nudge, None);
}

#[test]
fn a_timer_runs_out_and_is_put_away() {
    let offscreen = Offscreen::new().unwrap();
    let mut run = Run::new(&offscreen, Pc::new());
    let now = run.bench.world.now_ms();
    let start = crate::pages::focus::FocusEffect::StartTimer(5 * MINUTE_MS);
    run.carry_out(vec![Effect::Focus(start)]);
    assert_eq!(run.part.next_wake_ms(now), Some(now + 5 * MINUTE_MS));
    run.later(HOUR_MS);
    let after = run.bench.world.now_ms();
    assert_eq!(run.part.timer().unwrap().phase(after), Phase::Done);
    assert_eq!(run.part.next_wake_ms(after), None);
}

#[test]
fn nothing_is_read_until_the_system_view_shows() {
    let offscreen = Offscreen::new().unwrap();
    let run = Run::new(&offscreen, Pc::new());
    assert_eq!(run.pc.installed.lists(), 0);
    assert!(run.pc.dimmer.calls().is_empty());
    assert!(!run.pc.meters.is_listening());
    assert_eq!(run.part.system().apps, Apps::Loading);
}

#[test]
fn the_system_view_reads_and_changes_the_pc_through_its_ports() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.meters.put_power(Ok(Reading {
        ac_line: 0,
        battery_flag: 0,
        percent: 64,
        status_flag: 0,
        seconds_left: 3_600,
    }));
    let mut run = Run::new(&offscreen, pc);
    run.system();
    assert!(run.pc.meters.is_listening());
    assert_eq!(run.part.system().battery.unwrap().percent, 64);
    assert_eq!(run.part.system().screens.len(), 1);
    assert!(matches!(&run.part.system().apps, Apps::Ready(apps) if apps.len() == 1));

    let now = run.bench.world.now_ms();
    run.carry_out(vec![Effect::SetVolume(0.25), Effect::SetMuted(true)]);
    assert_eq!(
        run.pc.sound.calls(),
        [Call::SetVolume(0.25), Call::SetMuted(true)]
    );
    assert_eq!(run.part.sound().map(|sound| sound.muted), Some(true));

    let dim = |percent| {
        Effect::Focus(crate::pages::focus::FocusEffect::SetBrightness {
            screen: 0,
            percent: Percent::new(percent),
        })
    };
    for percent in [70, 80, 90] {
        run.part.apply(&dim(percent), now, &mut run.pc.sound);
    }
    run.frame();
    let calls = run.pc.dimmer.calls();
    assert_eq!(calls.last(), Some(&DimCall::Set(0, Percent::new(90))));
    assert_eq!(
        run.part.system().screens[0].brightness,
        Ok(Percent::new(90))
    );
}

#[test]
fn what_fails_says_so_in_one_sentence() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.installed.put(Err(Unlisted(5)));
    let mut run = Run::new(&offscreen, pc);
    run.system();
    assert!(matches!(run.part.system().apps, Apps::Failed(_)));

    run.pc.dimmer.fail(true);
    let dim = crate::pages::focus::FocusEffect::SetBrightness {
        screen: 0,
        percent: Percent::MAX,
    };
    run.carry_out(vec![Effect::Focus(dim)]);
    assert!(run.part.system().level_note.is_some());
    assert_eq!(
        run.part.system().screens[0].brightness,
        Ok(Percent::new(60))
    );

    run.pc.sound.fail_with(Some(SoundError::Output(5)));
    run.carry_out(vec![Effect::SetMuted(true)]);
    let sentence = SoundError::Output(5).sentence(Lang::Nl);
    assert_eq!(
        run.part.system().level_note.as_deref(),
        Some(sentence.as_str())
    );
}

#[test]
fn an_app_is_opened_once_and_a_failure_is_said() {
    let offscreen = Offscreen::new().unwrap();
    let mut run = Run::new(&offscreen, Pc::new());
    run.system();
    run.bench.click(ids::SEARCH);
    run.bench.enter("klad");
    let effects = run.bench.key(crate::ui::Key::Enter);
    run.carry_out(effects.clone());
    let opened = Opened::App("Sample.Kladblok".to_owned());
    assert_eq!(run.pc.opener.opened(), [opened]);
    assert_eq!(run.part.system().launches.get("Sample.Kladblok"), Some(&1));
    assert_eq!(run.part.system().launch_note, None);

    run.pc.opener.fail_with(Some(OpenError::NotFound));
    run.carry_out(effects);
    assert!(run.part.system().launch_note.is_some());
}

#[test]
fn the_selection_of_explorer_goes_along_with_a_quick_action() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.bring("explorer.exe", "CabinetWClass");
    pc.front.select(Ok(vec![r"C:\Sample\geheim.txt".into()]));
    let mut run = Run::new(&offscreen, pc);
    run.system();
    let keep = crate::pages::focus::FocusEffect::Quick(Action::KeepSelection);
    let handed = run.carry_out(vec![Effect::Focus(keep)]);
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0].files.len(), 1);
    assert!(!format!("{handed:?}").contains("geheim"));
}

#[test]
fn a_meeting_app_can_be_muted_from_here() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.bring("ms-teams.exe", "TeamsWebView");
    let mut run = Run::new(&offscreen, pc);
    run.system();
    let mute = crate::pages::focus::FocusEffect::Quick(Action::MuteMicrophone);
    assert!(run.carry_out(vec![Effect::Focus(mute)]).is_empty());
    assert!(
        run.pc
            .sound
            .calls()
            .contains(&Call::SetMicrophoneMuted(true))
    );
    assert_eq!(run.part.system().microphone_muted, Some(true));
}

#[test]
fn the_launcher_has_tiles_for_what_it_lists() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.installed.put(Ok(["Kladblok", "Klok", "Verkenner"]
        .map(|name| App {
            name: name.to_owned(),
            id: format!("Sample.{name}"),
        })
        .to_vec()));
    let mut run = Run::new(&offscreen, pc);
    run.system();
    let listed = |run: &Run<'_>| -> Vec<String> {
        let tiles = run.part.system().tiles.iter();
        tiles.map(|(id, _)| id.clone()).collect()
    };
    assert_eq!(listed(&run).len(), 3);

    run.bench.click(ids::SEARCH);
    let effects = run.bench.enter("kl");
    run.carry_out(effects);
    assert_eq!(listed(&run), ["Sample.Kladblok", "Sample.Klok"]);

    run.part.release();
    assert!(listed(&run).is_empty());
}

#[test]
fn a_nudge_knows_the_app_and_the_way_back() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.bring("Code.exe", "Chrome_WidgetWin_1");
    let mut run = Run::new(&offscreen, pc);
    run.click(ids::START);
    run.pc.bring("Discord.exe", "Chrome_WidgetWin_1");
    run.part.front_changed(run.bench.world.now_ms());
    run.later(MINUTE_MS).unwrap();
    assert!(run.part.board().nudge_tile.is_some());
    assert_eq!(run.part.board().back, Some(crate::calls::WindowId(7)));

    let ignore = crate::pages::focus::FocusEffect::IgnoreNudge;
    run.carry_out(vec![Effect::Focus(ignore)]);
    assert_eq!(run.part.board().nudge, None);
}

#[test]
fn the_app_in_front_is_named_above_its_actions() {
    let offscreen = Offscreen::new().unwrap();
    let pc = Pc::new();
    pc.bring("explorer.exe", "CabinetWClass");
    let mut run = Run::new(&offscreen, pc);
    run.system();
    let front = run.part.system().front.clone().unwrap();
    assert!(!front.name.is_empty());
}
