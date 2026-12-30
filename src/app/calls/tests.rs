//! Calls from end to end, with fakes: what Windows records, the frame,
//! the click, the port that is asked and the frame after it.

use std::sync::Arc;

use super::*;
use crate::calls::mirror::fake::FakeCamera;
use crate::calls::port::fake::FakeCalls;
use crate::calls::{NotRaised, mirror};
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::{State, calls};
use crate::pages::PageId;
use crate::pages::calls::MIRROR_BUTTON;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::world::minutes;
use crate::sound::fake::{Call as Asked, FakeSound};
use crate::strings::Lang;
use crate::ui::{Id, Key};

const MUTE: Id = Id::new("calls").child("mute");
const RETURN: Id = Id::new("calls").child("return");
const MIRROR_PICTURE: Id = Id::new("calls").child("mirror");

struct Scene {
    calls: FakeCalls,
    sound: FakeSound,
    camera: FakeCamera,
    app: CallsApp,
}

impl Scene {
    /// A PC with a microphone, in the call of the samples.
    fn new() -> Self {
        let sample = calls::sample(State::Full, Lang::Nl).unwrap();
        let calls = FakeCalls::new();
        calls.put_windows(sample.windows);
        calls.put_usage(Ok(sample.usage));
        let sound = FakeSound::new();
        sound.put_microphone(Some(false));
        let mut scene = Self {
            calls,
            sound,
            camera: FakeCamera::new(),
            app: CallsApp::default(),
        };
        let mut port = scene.calls.clone();
        scene
            .app
            .start(&mut port, &mut scene.sound.clone(), Box::new(|| {}));
        scene
    }

    /// Lends the models to the bench, as the run loop would, and draws.
    fn frame(&self, bench: &mut Bench<'_>) {
        let state = self.app.state();
        bench.world.call = self.app.call().cloned();
        bench.world.microphone = state.microphone;
        bench.world.mirror = state.mirror.map(Arc::clone);
        bench.world.camera_trouble = state.camera_trouble;
        bench.world.call_trouble = state.trouble;
        bench.draw();
    }

    /// What the run loop does with what a click asked for.
    fn carry_out(&mut self, bench: &mut Bench<'_>, effects: &[Effect]) {
        for effect in effects {
            assert!(
                self.app
                    .effect(effect, &self.calls, &mut self.sound.clone())
            );
        }
        let mut camera = self.camera.clone();
        let wants = bench.wants();
        self.app.follow(wants, &mut camera, Box::new(|| {}));
        self.frame(bench);
    }

    fn click(&mut self, bench: &mut Bench<'_>, id: Id) {
        let effects = bench.click(id);
        self.carry_out(bench, &effects);
    }

    fn open<'a>(&self, offscreen: &'a Offscreen) -> Bench<'a> {
        let world = World::quiet(Lang::Nl).at(minutes(3));
        let mut bench = Bench::open(offscreen, world, PageId::Calls);
        self.frame(&mut bench);
        bench
    }
}

#[test]
fn the_microphone_is_muted_and_heard_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    assert_eq!(bench.name(MUTE), "Microfoon dempen");
    scene.click(&mut bench, MUTE);
    assert_eq!(bench.name(MUTE), "Dempen opheffen");
    scene.click(&mut bench, MUTE);
    let asked = [
        Asked::SetMicrophoneMuted(true),
        Asked::SetMicrophoneMuted(false),
    ];
    assert_eq!(scene.sound.calls(), asked);
}

#[test]
fn going_back_raises_the_window_of_the_call_or_says_why_not() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    scene.click(&mut bench, RETURN);
    assert_eq!(scene.calls.raised().len(), 1);
    scene.calls.refuse(true);
    scene.click(&mut bench, RETURN);
    let refused = CallTrouble::Raise(NotRaised::Refused);
    assert_eq!(scene.app.state().trouble, Some(refused));
}

#[test]
fn a_call_that_ends_leaves_the_page() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    assert!(bench.has(RETURN));
    scene.calls.put_usage(Ok(Vec::new()));
    scene.app.refresh(&scene.calls);
    scene.frame(&mut bench);
    assert!(!bench.has(RETURN));
    assert_eq!(live_view(&bench.host, scene.app.call()), None);
}

#[test]
fn the_live_view_has_its_place_until_the_mirror_takes_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    let view = live_view(&bench.host, scene.app.call()).unwrap();
    assert_eq!(Some(view.window), scene.app.call().map(|call| call.window));
    assert_eq!(view.place.width(), crate::theme::calls::PICTURE_WIDTH);
    scene.click(&mut bench, MIRROR_BUTTON);
    assert_eq!(live_view(&bench.host, scene.app.call()), None);
}

#[test]
fn the_camera_runs_only_while_the_mirror_is_on_screen() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    assert_eq!(scene.camera.opened(), 0);

    scene.click(&mut bench, MIRROR_BUTTON);
    assert!(scene.camera.is_on());
    let picture = mirror::mirrored(2, 2, &[7; 16]).unwrap();
    scene.camera.show(Ok(Arc::new(picture)));
    scene.app.camera_frame();
    assert!(scene.app.state().mirror.is_some());

    // The button closes it.
    scene.click(&mut bench, MIRROR_BUTTON);
    assert!(!scene.camera.is_on() && scene.app.state().mirror.is_none());

    // So does Escape, which leaves the panel open.
    scene.click(&mut bench, MIRROR_BUTTON);
    let effects = bench.key(Key::Escape);
    assert!(effects.is_empty());
    scene.carry_out(&mut bench, &effects);
    assert!(!scene.camera.is_on());

    // Leaving the page.
    scene.click(&mut bench, MIRROR_BUTTON);
    bench
        .world
        .lend(1.0, |cx| bench.host.go_to(PageId::Home, cx));
    bench.settle();
    scene.carry_out(&mut bench, &[]);
    assert!(!scene.camera.is_on());

    // And hiding the panel.
    bench
        .world
        .lend(1.0, |cx| bench.host.go_to(PageId::Calls, cx));
    bench.settle();
    scene.click(&mut bench, MIRROR_BUTTON);
    bench.host.hide();
    let wants = bench.wants();
    scene
        .app
        .follow(wants, &mut scene.camera.clone(), Box::new(|| {}));
    assert!(!scene.camera.is_on());
}

#[test]
fn a_camera_that_fails_says_so_and_is_tried_again_on_request() {
    let offscreen = Offscreen::new().unwrap();
    let mut scene = Scene::new();
    let mut bench = scene.open(&offscreen);
    scene.camera.fail_with(Some(CameraError::Denied));
    scene.click(&mut bench, MIRROR_BUTTON);
    let sentence = CameraError::Denied.sentence(Lang::Nl);
    assert_eq!(bench.name(MIRROR_PICTURE), sentence);

    // It gives up while running as well.
    scene.camera.fail_with(None);
    scene.click(&mut bench, MIRROR_BUTTON);
    scene.click(&mut bench, MIRROR_BUTTON);
    assert!(scene.camera.is_on());
    scene.camera.show(Err(CameraError::NotFound));
    scene.app.camera_frame();
    assert!(!scene.camera.is_on());
    assert_eq!(
        scene.app.state().camera_trouble,
        Some(CameraError::NotFound)
    );
}
