//! The text of the fields of the running app as a screen reader reads it,
//! through UI Automation and a client of it.
//!
//! UI Automation keeps things per process and per desktop, so this runs in
//! a helper process of its own on a hidden desktop.

use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use notch::dev::desktop::IsolatedDesktop;
use notch::dev::guard::{self, REFUSAL};
use notch::pages::calendar::handles;
use notch::platform::com::{Apartment, Threading};
use notch::platform::message::Message;
use notch::platform::process::{Command, Outcome};
use notch::platform::window::{self, WindowId};
use notch::settings::pages::Page;
use notch::strings::{Lang, Text};
use notch::ui::Id;
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationValuePattern, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_NamePropertyId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::VARIANT;

use crate::support::App;

/// Plenty for what takes a few seconds.
const PATIENCE: Duration = Duration::from_secs(120);

const SIDE: Id = Id::new("settings.side");
const CALENDAR: u64 = 4;
const NOTES_SEARCH: Id = Id::new("notes").child("search");
const CLIP_SEARCH: Id = Id::new("clipboard").child("search");
const SECRET: &str = "https://example.com/private-key.ics";

/// Whether the user has a screen reader on. It would read a test out.
fn a_screen_reader_runs() -> bool {
    let mut runs = BOOL(0);
    // SAFETY: this question writes one BOOL, to a place that is valid for
    // it, and changes nothing.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut runs).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_err() || runs.as_bool()
}

/// What a client reads of one field.
#[derive(Debug, PartialEq)]
struct Read {
    value: String,
    protected: bool,
}

/// What a client of UI Automation finds under this name in `window`.
fn ask(window: WindowId, name: &str) -> Option<Read> {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    // SAFETY: COM is there on this thread, and the class makes objects with
    // this interface.
    let client: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.unwrap();
    // SAFETY: all objects are alive, the call checks the window, and names
    // are texts.
    unsafe {
        let root = client.ElementFromHandle(window.hwnd()).unwrap();
        let called = client
            .CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name))
            .unwrap();
        // A field and the words above it can have the same name.
        let edit = client
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_EditControlTypeId.0),
            )
            .unwrap();
        let field = client.CreateAndCondition(&called, &edit).unwrap();
        let element = root.FindFirst(TreeScope_Descendants, &field).ok()?;
        let value: IUIAutomationValuePattern =
            element.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
        Some(Read {
            value: value.CurrentValue().unwrap().to_string(),
            protected: element.CurrentIsPassword().unwrap().as_bool(),
        })
    }
}

impl App {
    /// The same from a thread of its own, as a screen reader is another
    /// program, while the app handles its messages.
    fn read(&self, window: WindowId, name: Text) -> Option<Read> {
        let name = name.get(Lang::Nl);
        let client = thread::spawn(move || ask(window, name));
        self.until(|_| client.is_finished());
        client.join().unwrap()
    }

    fn value_of(&self, name: Text) -> Option<String> {
        let read = self.read(self.panel_window(), name)?;
        assert!(!read.protected);
        Some(read.value)
    }

    fn type_on(&self, window: WindowId, text: &str) {
        for unit in text.encode_utf16() {
            window::send(window, Message::Char(unit));
        }
        self.pass(100);
    }
}

fn the_fields_of_the_pages(app: &App) {
    let panel = app.panel_window();
    app.open(Page::Notes);
    app.until(|app| app.look(|_, cx| cx.models.notes.is_some()));
    app.pass(2_000);
    assert_eq!(app.value_of(Text::NotesField).as_deref(), Some(""));
    app.type_on(panel, "[ ] melk");
    assert_eq!(app.value_of(Text::NotesField).as_deref(), Some("[ ] melk"));
    app.type_on(panel, " en brood");
    assert_eq!(
        app.value_of(Text::NotesField).as_deref(),
        Some("[ ] melk en brood")
    );
    app.click(NOTES_SEARCH);
    app.pass(500);
    app.type_on(panel, "brood");
    assert_eq!(app.value_of(Text::NotesSearch).as_deref(), Some("brood"));

    app.open(Page::Clipboard);
    assert_eq!(app.value_of(Text::NotesField), None);
    app.click(CLIP_SEARCH);
    app.pass(500);
    app.type_on(panel, "kaas");
    assert_eq!(app.value_of(Text::ClipSearch).as_deref(), Some("kaas"));

    app.open(Page::Calendar);
    assert_eq!(app.value_of(Text::ClipSearch), None);
    app.until(|app| app.shows(handles::FIELD));
    app.click(handles::FIELD);
    app.pass(500);
    app.type_on(panel, "tandarts");
    assert_eq!(app.value_of(Text::EntryName).as_deref(), Some("tandarts"));

    app.put_away();
    assert_eq!(app.value_of(Text::EntryName), None);
}

fn the_link_of_a_calendar(app: &App) {
    let window = app.open_settings();
    app.click_in(&window, SIDE.item(CALENDAR));
    let id = window.id();
    let empty = app.read(id, Text::PrefsLink).unwrap();
    assert!(empty.protected);
    assert_eq!(empty.value, "");

    app.click_in(&window, Id::new("settings.field.link"));
    app.type_on(id, SECRET);
    app.settle();
    let filled = app.read(id, Text::PrefsLink).unwrap();
    assert!(filled.protected);
    assert_eq!(filled.value, Text::ReaderFilledIn.get(Lang::Nl));

    // Any other field of the window tells its text.
    app.click_in(&window, Id::new("settings.field.name"));
    app.type_on(id, "Werk");
    app.settle();
    let name = app.read(id, Text::PrefsName).unwrap();
    assert_eq!((name.value.as_str(), name.protected), ("Werk", false));
}

#[test]
fn a_screen_reader_reads_the_text_of_fields() {
    if a_screen_reader_runs() {
        println!("skipped: a screen reader is on");
        return;
    }
    let output = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("notch fields {}.txt", std::process::id()));
    let isolated = IsolatedDesktop::create().unwrap();
    let child = Command::new(env::current_exe().unwrap())
        .arg("--exact")
        .arg("reader_fields::the_reader_and_the_fields")
        .arg("--ignored")
        .arg("--nocapture")
        .on_desktop(isolated.startup_name())
        .output_to(&output)
        .start()
        .unwrap();
    let outcome = child.wait(PATIENCE).unwrap();
    let printed = fs::read_to_string(&output).unwrap_or_default();
    let _ = fs::remove_file(&output);
    assert_eq!(outcome, Outcome::Exited(0), "{printed}");
    // Zero is also what it ends with when there was no test to run.
    assert!(printed.contains("1 passed"), "{printed}");
}

#[test]
#[ignore = "runs in the hidden helper process that the test above starts"]
fn the_reader_and_the_fields() {
    assert!(guard::check(false).is_ok(), "{REFUSAL}");
    let app = App::with_pages("reader-fields");
    the_fields_of_the_pages(&app);
    the_link_of_a_calendar(&app);
}
