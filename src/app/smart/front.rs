//! The app that was in front when the panel came, and what the notch can
//! do for it. It is looked at once; it is not followed.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use crate::app::parts::Wake;
use crate::calls::CallApp;
use crate::media::{SessionId, source};
use crate::settings::pages::{Page, Pages};
use crate::smart::context::{self, AppClass, Foreground, Offer};
use crate::smart::document::{Program, program_of};
use crate::smart::front::{Front, FrontWindow, WindowId};
use crate::theme::system::QUICK_FILES_MAX;

/// The window in front and what is known about it.
#[derive(Clone, PartialEq, Eq)]
pub struct InFront {
    pub window: FrontWindow,
    /// The files that are selected in it.
    pub files: Vec<PathBuf>,
    /// The session that plays a video in it.
    pub video: Option<SessionId>,
}

impl InFront {
    pub const fn new(window: FrontWindow) -> Self {
        Self {
            window,
            files: Vec::new(),
            video: None,
        }
    }

    fn class(&self) -> AppClass {
        context::classify(&self.window.process, &self.window.window_class)
    }

    /// Whether it can have files selected.
    pub fn holds_files(&self) -> bool {
        self.class() == AppClass::Files
    }

    /// The program of Office to ask for its document.
    pub fn office(&self) -> Option<Program> {
        program_of(&self.window.process, &self.window.window_class)
    }

    /// What fits it, as far as there is a page to do it on.
    pub fn offers(&self, pages: &Pages) -> Vec<Offer> {
        let shown = pages.visible();
        let has = |page| shown.contains(&page);
        let offers = context::offers(&Foreground {
            process: &self.window.process,
            window_class: &self.window.window_class,
            video_playing: self.video.is_some(),
            selected_files: self.files.len(),
        });
        let doable = offers.iter().filter(|offer| match offer {
            Offer::SmallScreen => has(Page::Media),
            Offer::Convert | Offer::SaveAsPdf => has(Page::Tray),
            Offer::Mirror => has(Page::Calls),
            Offer::MuteMicrophone => true,
        });
        doable.copied().collect()
    }

    /// What people call the app.
    pub fn name(&self) -> String {
        let process = &self.window.process;
        match self.class() {
            AppClass::Word => "Word".to_owned(),
            AppClass::Excel => "Excel".to_owned(),
            AppClass::PowerPoint => "PowerPoint".to_owned(),
            _ => CallApp::of_program(process)
                .map_or_else(|| source::name(process), |app| app.name().to_owned()),
        }
    }
}

type Selected = (WindowId, Vec<PathBuf>);

/// Asks Explorer which files are selected. It can take its time, so this
/// happens on a thread that lives for one question.
#[derive(Default)]
pub struct Selecting {
    answer: Option<Receiver<Selected>>,
}

impl Selecting {
    /// Asks about `window` and calls `wake` with the answer. While an
    /// earlier question waits there is no second one.
    pub fn ask(&mut self, front: &Arc<dyn Front>, window: WindowId, wake: &Wake) {
        if self.answer.is_some() {
            return;
        }
        let (tell, answer) = channel();
        let (front, wake) = (Arc::clone(front), Arc::clone(wake));
        let asking = move || {
            // A selection that cannot be read is no reason to say anything:
            // nobody asked for it.
            let files = front.selected_files(window, QUICK_FILES_MAX);
            let _ = tell.send((window, files.unwrap_or_default()));
            wake();
        };
        let name = "notch-selection".to_owned();
        if thread::Builder::new().name(name).spawn(asking).is_ok() {
            self.answer = Some(answer);
        }
    }

    /// The answer, once it is there.
    pub fn take(&mut self) -> Option<Selected> {
        match self.answer.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => None,
            answer => {
                self.answer = None;
                answer.ok()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn in_front(process: &str, window_class: &str) -> InFront {
        InFront::new(FrontWindow {
            window: WindowId::from_raw(1),
            process: process.to_owned(),
            window_class: window_class.to_owned(),
        })
    }

    #[test]
    fn an_app_goes_by_the_name_people_use() {
        let name = |process| in_front(process, "").name();
        assert_eq!(name("WINWORD.EXE"), "Word");
        assert_eq!(name("EXCEL.EXE"), "Excel");
        assert_eq!(name("POWERPNT.EXE"), "PowerPoint");
        assert_eq!(name("ms-teams.exe"), "Teams");
        assert_eq!(name("msedge.exe"), "Microsoft Edge");
    }

    #[test]
    fn only_what_can_be_done_is_offered() {
        let mut pages = Settings::default().pages;
        let mut browser = in_front("msedge.exe", "Chrome_WidgetWin_1");
        assert_eq!(browser.offers(&pages), []);
        browser.video = Some(SessionId(1));
        assert_eq!(browser.offers(&pages), [Offer::SmallScreen]);
        let mut folder = in_front("explorer.exe", "CabinetWClass");
        assert!(folder.holds_files());
        assert_eq!(folder.offers(&pages), []);
        folder.files.push(PathBuf::from("a.png"));
        assert_eq!(folder.offers(&pages), [Offer::Convert]);
        let meeting = in_front("zoom.exe", "");
        assert_eq!(
            meeting.offers(&pages),
            [Offer::MuteMicrophone, Offer::Mirror]
        );
        // A page the user turned off is no place to go.
        for page in [Page::Media, Page::Tray, Page::Calls] {
            pages.set_enabled(page, false);
        }
        assert_eq!(browser.offers(&pages), []);
        assert_eq!(folder.offers(&pages), []);
        assert_eq!(meeting.offers(&pages), [Offer::MuteMicrophone]);
        assert_eq!(in_front("winword.exe", "").offers(&pages), []);
    }
}
