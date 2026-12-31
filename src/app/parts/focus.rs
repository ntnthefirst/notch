//! Focus sessions, the timer and the system page. The app behind it is
//! [`FocusPart`](crate::app::focus::FocusPart).
//!
//! Besides its workers it listens to three notices of Windows: another
//! window in front, news about power and a change of the screens. Battery
//! saver is followed here for the whole app.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, Wake, With};
use crate::app::focus::{FocusPart, FocusPorts, Handed};
use crate::appicons::system::MakeFetch;
use crate::focus::{HeldNotification, NudgeRules, Phase};
use crate::opener::Opener;
use crate::pages::{Effect, Models, Want};
use crate::platform::power;
use crate::platform::service_window::{ServiceWindow, Subscription, message};
use crate::settings::focus::{Focus as Chosen, Length};
use crate::settings::pages::Page;
use crate::shelf::targets::Action as Dropped;
use crate::smart::front::Front;
use crate::sound::Sound;
use crate::system::dimmer::Dimmer;
use crate::system::installed::Installed;
use crate::system::meters::Meters;
use crate::system::quick::Action;
use crate::theme::focus::{NUDGE_AFTER_MS, NUDGE_INTERVAL_MS};

const FRONT: u8 = 1;
const POWER: u8 = 2;
const SCREENS: u8 = 4;
const SOUND: u8 = 8;

pub struct Tools {
    pub dimmer: Box<dyn Dimmer>,
    pub meters: Box<dyn Meters>,
    pub installed: Arc<dyn Installed>,
    pub opener: Arc<dyn Opener>,
    pub front: Arc<dyn Front>,
    pub icons: Arc<MakeFetch>,
    pub sound: Box<dyn Sound>,
}

/// What came in since the part was last called, and the call for it.
#[derive(Clone)]
struct News {
    bits: Arc<AtomicU8>,
    wake: Wake,
}

impl News {
    fn tell(&self, bit: u8) {
        self.bits.fetch_or(bit, Ordering::AcqRel);
        (self.wake)();
    }

    fn take(&self) -> u8 {
        self.bits.swap(0, Ordering::AcqRel)
    }
}

pub struct Focus {
    app: FocusPart,
    sound: Box<dyn Sound>,
    news: News,
    /// Whether another window in front is worth a look.
    watches_front: Rc<Cell<bool>>,
    _notices: [Subscription; 3],
    /// The system view is on screen.
    showing: bool,
    /// What the rest of the app was last told about battery saver.
    saver_told: bool,
    due: Option<u64>,
}

/// Has the notices of Windows that matter here come in as news.
fn listen(service: &ServiceWindow, news: &News, front: &Rc<Cell<bool>>) -> [Subscription; 3] {
    let (to, watched) = (news.clone(), Rc::clone(front));
    let foreground = service.subscribe(message::FOREGROUND, move |_| {
        if watched.get() {
            to.tell(FRONT);
        }
    });
    let to = news.clone();
    let supply = service.subscribe(message::POWER, move |values| {
        if power::is_change(values.wparam) {
            to.tell(POWER);
        }
    });
    let to = news.clone();
    let screens = service.subscribe(message::DISPLAY_CHANGE, move |_| to.tell(SCREENS));
    [foreground, supply, screens]
}

fn apply_settings(app: &mut FocusPart, chosen: &Chosen) {
    let apps = chosen.distracting.names();
    app.set_rules(NudgeRules::new(apps, NUDGE_AFTER_MS, NUDGE_INTERVAL_MS));
    let length = Length::ALL.iter().position(|one| *one == chosen.length);
    app.set_length(length.unwrap_or(0));
}

/// Has another part do a quick action.
fn hand_on(handed: Handed, with: &mut With<'_>) {
    let take = |action| Ask::Do(Effect::Take(action));
    let ask = match handed.action {
        Action::KeepSelection => take(Dropped::Keep(handed.files)),
        Action::ConvertSelection => take(Dropped::Convert(handed.files)),
        Action::SmallScreen => Ask::Open(Some(Page::Media)),
        // The camera only starts on a press on that page.
        Action::Mirror => Ask::Open(Some(Page::Calls)),
        // Which document is open is not known: it is dropped on the tray.
        Action::SaveAsPdf => Ask::Open(Some(Page::Tray)),
        // Done where it was asked.
        Action::MuteMicrophone => return,
    };
    with.ask(ask);
}

impl Focus {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let ports = FocusPorts {
            dimmer: tools.dimmer,
            meters: tools.meters,
            installed: tools.installed,
            opener: tools.opener,
            front: tools.front,
            icons: tools.icons,
        };
        let news = News {
            bits: Arc::default(),
            wake: start.wake(Name::Focus),
        };
        let mut app = FocusPart::new(ports, start.look.lang, Arc::clone(&news.wake));
        apply_settings(&mut app, &start.settings.focus);
        // A value Windows keeps: whether battery saver is on already.
        app.power_changed();
        let watches_front = Rc::new(Cell::new(false));
        Self {
            _notices: listen(start.service, &news, &watches_front),
            app,
            sound: tools.sound,
            news,
            watches_front,
            showing: false,
            saver_told: false,
            due: None,
        }
    }

    /// What only the focus and system page asks for.
    pub fn carry_out(&mut self, effect: &Effect, with: &mut With<'_>) {
        if let Some(handed) = self.app.apply(effect, with.now.ms, &mut *self.sound) {
            hand_on(handed, with);
        }
        with.redraw();
    }

    /// Sets or mutes the volume from the system page. Returns whether it
    /// was done here; the media part does it otherwise.
    pub fn volume(&mut self, effect: &Effect, with: &mut With<'_>) -> bool {
        self.carry_out(effect, with);
        true
    }

    /// Whether a focus session is going on, during which nothing shows
    /// that nobody asked for.
    pub fn is_running(&self, now_ms: u64) -> bool {
        let session = self.app.session();
        session.is_some_and(|session| session.phase(now_ms) != Phase::Done)
    }

    /// Whether there is a session that holds notifications back. One whose
    /// time is up still does until it has been finished.
    pub fn holds(&self) -> bool {
        self.app.session().is_some()
    }

    pub fn hold(&mut self, app: &str, id: u64) {
        self.app.hold(app, id);
    }

    /// The notifications that waited for the end of a session.
    pub fn take_released(&mut self) -> Vec<HeldNotification> {
        self.app.take_released()
    }

    fn show(&mut self, on: bool) {
        self.showing = on;
        if on {
            let news = self.news.clone();
            // Without the reports the levels are those of this moment.
            let _ = self.sound.watch(Box::new(move |_| news.tell(SOUND)));
        } else {
            self.sound.stop_watching();
        }
        self.app.show(on, &mut *self.sound);
    }
}

impl Part for Focus {
    fn heard(&mut self, with: &mut With<'_>) {
        let news = self.news.take();
        if news & FRONT != 0 {
            self.app.front_changed(with.now.ms);
        }
        if news & POWER != 0 {
            self.app.power_changed();
        }
        if news & SCREENS != 0 {
            self.app.screens_changed();
        }
        if news & SOUND != 0 && self.showing {
            self.app.sound_changed(&mut *self.sound);
        }
        let found = self.app.receive();
        // Out of sight none of these notices changes what is drawn.
        with.redraw_if(found || (self.showing && news != 0));
    }

    fn follow(&mut self, with: &mut With<'_>) {
        if with.scene.is_some() {
            self.app.set_scale(with.scale());
        }
        let showing = with.wants.has(Want::System);
        if showing != self.showing {
            self.show(showing);
            with.redraw();
        }
        let in_session = self.app.session().is_some();
        self.watches_front.set(in_session || self.showing);
        let saver = self.app.system().saver;
        if saver != self.saver_told {
            self.saver_told = saver;
            with.ask(Ask::Saving(saver));
        }
        self.due = self.app.next_wake_ms(with.now.ms);
    }

    fn due(&self) -> Option<u64> {
        self.due
    }

    fn tick(&mut self, with: &mut With<'_>) {
        // A nudge stands on the focus page; the small notch has no place
        // for one.
        self.app.tick(with.now.ms);
        with.redraw();
    }

    fn hidden(&mut self, _: &mut With<'_>) {
        self.app.release();
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        match what {
            Changed::Settings => apply_settings(&mut self.app, &with.settings.focus),
            Changed::Awake => {
                self.app.power_changed();
                self.app.tick(with.now.ms);
            }
            Changed::Windows => self.app.set_lang(with.look.lang),
            Changed::Saving | Changed::Answered => {}
        }
    }

    fn close(&mut self) {
        self.sound.stop_watching();
    }
}

impl Lend for &FocusPart {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.focus = self.session();
        models.timer = self.timer();
        models.focus_board = Some(self.board());
        models.system = Some(self.system());
    }
}

impl Lends for Focus {
    type Lent<'a> = &'a FocusPart;

    fn lend(&self) -> &FocusPart {
        &self.app
    }
}
