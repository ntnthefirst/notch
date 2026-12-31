//! A clipboard that exists inside this process only.
//!
//! It stands in for the clipboard of Windows in every test and in a test
//! profile. A script puts content on it the way a program would, and it
//! keeps a record of everything that was asked of it. It presses no keys
//! and reaches nothing outside the process.

use std::cell::RefCell;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use super::{
    Backing, Form, Glance, Holds, PasteError, PasteTarget, Picture, PictureForm, Port, ReadError,
    ReadLimits, Session, Subscription, Undeveloped,
};
use crate::clipboard::item::{CopiedText, RichFormat, RichText};
use crate::clipboard::privacy::{Permit, Signals};

/// What a program put on the clipboard: every form at once, as one copy
/// really holds them.
#[derive(Clone, Default)]
pub struct Clip {
    pub text: Option<String>,
    pub rich: Vec<RichText>,
    pub files: Option<Vec<PathBuf>>,
    pub picture: Option<Picture>,
    pub signals: Signals,
    pub source_app: Option<String>,
    /// Telling the formats fails with this.
    pub glance_error: Option<ReadError>,
    /// Reading any content fails with this.
    pub read_error: Option<ReadError>,
    /// Developing the picture fails with this.
    pub develop_error: Option<ReadError>,
}

impl Clip {
    pub fn text(text: &str) -> Self {
        Self {
            text: Some(text.to_owned()),
            ..Self::default()
        }
    }

    pub fn files(paths: &[&str]) -> Self {
        Self {
            files: Some(paths.iter().map(PathBuf::from).collect()),
            ..Self::default()
        }
    }

    pub fn picture(picture: Picture) -> Self {
        Self {
            picture: Some(picture),
            ..Self::default()
        }
    }

    pub fn with_rich(mut self, format: RichFormat, data: &[u8]) -> Self {
        self.rich.push(RichText {
            format,
            data: data.to_vec(),
        });
        self
    }

    pub fn with_signals(mut self, signals: Signals) -> Self {
        self.signals = signals;
        self
    }

    pub fn from_app(mut self, app: &str) -> Self {
        self.source_app = Some(app.to_owned());
        self
    }
}

/// One thing that was asked of the fake, in the order it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Subscribed,
    Unsubscribed,
    /// The clipboard was asked for while another program held it.
    Busy,
    Opened,
    Glanced,
    ReadFiles,
    ReadText,
    ReadPicture,
    Closed,
    Developed,
    /// A write of this many forms.
    Wrote(usize),
    Pasted(PasteTarget),
}

/// One form of a write, kept so that a test can look at it.
#[derive(Clone, PartialEq, Eq)]
pub enum Written {
    Text(String),
    Html(Vec<u8>),
    Rtf(Vec<u8>),
    Png(Vec<u8>),
    Files(Vec<PathBuf>),
}

impl Written {
    fn of(form: &Form<'_>) -> Self {
        match *form {
            Form::Text(text) => Self::Text(text.to_owned()),
            Form::Html(data) => Self::Html(data.to_vec()),
            Form::Rtf(data) => Self::Rtf(data.to_vec()),
            Form::Png(data) => Self::Png(data.to_vec()),
            Form::Files(paths) => Self::Files(paths.to_vec()),
        }
    }

    fn as_form(&self) -> Form<'_> {
        match self {
            Self::Text(text) => Form::Text(text),
            Self::Html(data) => Form::Html(data),
            Self::Rtf(data) => Form::Rtf(data),
            Self::Png(data) => Form::Png(data),
            Self::Files(paths) => Form::Files(paths),
        }
    }
}

impl fmt::Debug for Written {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_form().fmt(f)
    }
}

struct State {
    sequence: u32,
    sequence_hidden: bool,
    clip: Clip,
    own: bool,
    busy: u32,
    listeners: u32,
    open: bool,
    developing: Option<Result<Picture, ReadError>>,
    focused: Option<PasteTarget>,
    paste_error: Option<PasteError>,
    events: Vec<Event>,
    written: Vec<Vec<Written>>,
}

/// The scripted clipboard. Copies of it share one state, so a test can
/// keep one to script and to look, while the code under test owns another.
#[derive(Clone)]
pub struct FakePort {
    state: Rc<RefCell<State>>,
}

impl Default for FakePort {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                // Windows never gives zero to a clipboard it lets a
                // program see.
                sequence: 1,
                sequence_hidden: false,
                clip: Clip::default(),
                own: false,
                busy: 0,
                listeners: 0,
                open: false,
                developing: None,
                focused: None,
                paste_error: None,
                events: Vec::new(),
                written: Vec::new(),
            })),
        }
    }
}

impl FakePort {
    /// A program copies something. As on Windows, the report of it is a
    /// separate matter: whoever drives the fake passes it on.
    pub fn copy(&self, clip: Clip) {
        let mut state = self.state.borrow_mut();
        state.clip = clip;
        state.own = false;
        state.sequence += 1;
    }

    /// Another program holds the clipboard for the next `times` it is
    /// asked for, each time for longer than the app waits.
    pub fn hold_busy(&self, times: u32) {
        self.state.borrow_mut().busy = times;
    }

    /// Windows stops telling the number of the clipboard's state.
    pub fn hide_sequence(&self) {
        self.state.borrow_mut().sequence_hidden = true;
    }

    pub fn set_focused(&self, window: Option<PasteTarget>) {
        self.state.borrow_mut().focused = window;
    }

    /// Every paste from now on fails with this.
    pub fn fail_pastes(&self, error: PasteError) {
        self.state.borrow_mut().paste_error = Some(error);
    }

    pub fn is_listening(&self) -> bool {
        self.state.borrow().listeners > 0
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open
    }

    /// Everything asked so far, oldest first. Asking empties the record.
    pub fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut self.state.borrow_mut().events)
    }

    /// The forms of every write so far, oldest write first.
    pub fn written(&self) -> Vec<Vec<Written>> {
        self.state.borrow().written.clone()
    }

    fn log(&self, event: Event) {
        self.state.borrow_mut().events.push(event);
    }

    /// Whether the clipboard is taken this time. Counts the time off.
    fn taken(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let taken = state.busy > 0;
        if taken {
            state.busy -= 1;
            state.events.push(Event::Busy);
        }
        taken
    }
}

impl State {
    fn number(&self) -> u32 {
        if self.sequence_hidden {
            0
        } else {
            self.sequence
        }
    }
}

struct Listening(FakePort);

impl Subscription for Listening {}

impl Drop for Listening {
    fn drop(&mut self) {
        let mut state = self.0.state.borrow_mut();
        state.listeners = state.listeners.saturating_sub(1);
        state.events.push(Event::Unsubscribed);
    }
}

struct Open(FakePort);

impl Open {
    /// Notes a read of content and gives the error the script planned
    /// for it.
    fn read(&self, event: Event) -> Result<(), ReadError> {
        self.0.log(event);
        self.0.state.borrow().clip.read_error.map_or(Ok(()), Err)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut state = self.0.state.borrow_mut();
        state.open = false;
        state.events.push(Event::Closed);
    }
}

impl Session for Open {
    fn glance(&mut self) -> Result<Glance, ReadError> {
        self.0.log(Event::Glanced);
        let state = self.0.state.borrow();
        if let Some(error) = state.clip.glance_error {
            return Err(error);
        }
        Ok(Glance {
            sequence: state.number(),
            signals: state.clip.signals,
            own: state.own,
            holds: Holds {
                files: state.clip.files.is_some(),
                text: state.clip.text.is_some(),
                picture: state.clip.picture.is_some(),
            },
        })
    }

    fn source_app(&mut self) -> Option<String> {
        self.0.state.borrow().clip.source_app.clone()
    }

    fn files(&mut self, _: &Permit, _: &ReadLimits) -> Result<Vec<PathBuf>, ReadError> {
        self.read(Event::ReadFiles)?;
        let files = self.0.state.borrow().clip.files.clone();
        files.ok_or(ReadError::Unreadable)
    }

    fn text(&mut self, _: &Permit, _: &ReadLimits) -> Result<CopiedText, ReadError> {
        self.read(Event::ReadText)?;
        let state = self.0.state.borrow();
        let plain = state.clip.text.clone().ok_or(ReadError::Unreadable)?;
        Ok(CopiedText {
            plain,
            rich: state.clip.rich.clone(),
        })
    }

    fn picture(&mut self, _: &Permit, _: &ReadLimits) -> Result<Undeveloped, ReadError> {
        self.read(Event::ReadPicture)?;
        let mut state = self.0.state.borrow_mut();
        let picture = state.clip.picture.clone().ok_or(ReadError::Unreadable)?;
        let bytes = picture.png.clone();
        let planned = state.clip.develop_error.map_or(Ok(picture), Err);
        state.developing = Some(planned);
        Ok(Undeveloped {
            form: PictureForm::Png,
            bytes,
        })
    }
}

impl Port for FakePort {
    fn another(&self) -> Box<dyn Port> {
        Box::new(self.clone())
    }

    fn backing(&self) -> Backing {
        Backing::Scripted
    }

    fn subscribe(&mut self) -> Result<Box<dyn Subscription>, ReadError> {
        self.state.borrow_mut().listeners += 1;
        self.log(Event::Subscribed);
        Ok(Box::new(Listening(self.clone())))
    }

    fn sequence(&self) -> u32 {
        self.state.borrow().number()
    }

    fn open(&mut self) -> Result<Box<dyn Session + '_>, ReadError> {
        if self.taken() {
            return Err(ReadError::Busy);
        }
        self.state.borrow_mut().open = true;
        self.log(Event::Opened);
        Ok(Box::new(Open(self.clone())))
    }

    fn develop(&mut self, _: Undeveloped, _: &ReadLimits) -> Result<Picture, ReadError> {
        self.log(Event::Developed);
        let planned = self.state.borrow_mut().developing.take();
        planned.unwrap_or(Err(ReadError::Unreadable))
    }

    fn write(&mut self, forms: &[Form<'_>]) -> Result<(), PasteError> {
        if self.taken() {
            return Err(PasteError::Busy);
        }
        let mut state = self.state.borrow_mut();
        state.written.push(forms.iter().map(Written::of).collect());
        // What was written is the app's own: it shows as that, and a
        // test looks at it through `written`.
        state.clip = Clip::default();
        state.own = true;
        state.sequence += 1;
        state.events.push(Event::Wrote(forms.len()));
        Ok(())
    }

    fn focused(&self) -> Option<PasteTarget> {
        self.state.borrow().focused
    }

    fn paste(&mut self, target: PasteTarget) -> Result<(), PasteError> {
        if let Some(error) = self.state.borrow().paste_error {
            return Err(error);
        }
        self.log(Event::Pasted(target));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
