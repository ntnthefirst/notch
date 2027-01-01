# How the app is wired

For whoever connects a part of the app to the panel, or wants to know what
calls what. Building a page is in `docs/pages.md`.

## Who owns what

| | Where | Owns |
|---|---|---|
| The panel | `src/panel` | The window, the shell, when a frame is due, what a press on the shell means, the keyboard it borrows |
| The stage | `src/app/stage` | The host of the pages, the parts, the settings, the last frame, the one timer of the parts |
| The host | `src/pages/host` | The pages, their order, where the user is in them |
| A part | `src/app/parts/<name>.rs` | Its ports, its models, its workers, its files |
| The run loop | `src/app/running.rs` | The panel, the hidden window, tray icon, shortcuts, full-screen watch, the pipe; who hears which message is in `running/reports.rs` |
| The rounds | `src/app/rounds.rs` | The claim on the profile, and passing the app on to a new version after an update |

Everything runs on the thread of the window, except the workers of a part.
A worker touches nothing: it leaves its news in a channel and calls its
`Wake`.

## One thing at a time

Whatever happens goes through `Stage::enter`:

1. The parts and the host are held.
2. Something happens: an input, a wake, a tick, the end of a frame.
3. The host says what it wants, and every part follows: `Part::follow`.
4. The timer is set to the earliest `Part::due`. Nothing due: no timer.
5. Everything is let go of.
6. What was asked for with `With::ask` is done, and what follows from that.

Never do anything in a part that makes Windows call the window again
before it returns: showing another window, taking the keyboard, dragging.
Ask for it. An `Ask` is done in step 6, when nobody is held. If something
does come in during steps 1 to 5, the end of a press, a wake and the
panel leaving the screen are kept and done in step 6. The rest is lost, as
it would have been a moment earlier.

### A frame

| | |
|---|---|
| The panel | asks the presenter for a frame and draws the shell |
| `Stage::draw` | new canvas: `Host::renew`. The panel starts to open: `Host::arrive`. It starts to shrink: `Part::closing` |
| | every part lends: `Set::lend`, which makes the `Models` |
| The host | draws the small notch, the open panel, or what is between, and returns its `Needs` |
| The panel | hands the frame to Windows, and sets its own timer from the `Needs` |
| `Stage::drawn` | first frame of opening: `Part::opening`. Then `Part::drawn`, and steps 3 to 6 |

The keyboard is taken in step 6, so after `opening`: a part that has to
know which window the user came from asks `With::desk` there.

The colours are taken from the `Chooser` while the content is drawn, so
after the presenter chose between glass and solid. A blur that fails makes
that same frame solid: the shell and the content are then drawn on it, the
content perhaps for the second time in one frame. What a part reads in a
frame may therefore not depend on being read once. When Windows or the
settings change the look, `Watch` or `reports::on_settings` tells the
chooser and the panel is drawn again.

A frame that fails is tried again after a while, on a new canvas.

### Which pages stand in the row

`src/pages/relevant.rs` says per page whether it has a use, from the models
alone. The host decides when the panel opens (`Host::arrive`, before the
first frame) and again whenever it draws with the strip at rest. So what the
rule reads has to be lent without the page having been shown: the AI part
reads whether a tool is linked when it starts, the widgets part looks whether
the folder holds a file each time the panel opens, and the notifications part
looks once each time it opens whether Windows lists a notification the notch
would show. That look keeps a yes or a no and nothing else.

The open page stays until the user leaves it. A page that is asked for
(`Host::open`, `Host::go_to`, `Effect::GoTo`, a drag) is shown whether it has
a use or not, and stays until the panel closes.

### An input

| | |
|---|---|
| The window | gets a message, `src/panel/input.rs` makes an `Input` of it in DIPs |
| `Stage::input` | the host resolves it against the last frame and returns effects |
| `Set::carry_out` | hands each `Effect` to its part: `src/app/parts/route.rs`, the only place that knows |
| | steps 3 to 6; the panel is drawn when something changed |
| The panel | hears whether the press belongs to something. If not, it may open the panel or put it away |

### Out of sight

When the panel leaves the screen every part hears `hidden`, the host drops
its pages, the wants become `NONE` and the parts follow that. From then on
no frame is drawn. The only timer that can be left is the one of a part
that has something due, such as a reminder.

At the end each part hears `close`, once: when the app ends, and also when
Windows signs out or shuts down, where the process is gone as soon as it
returns. So `close` writes first, and never waits for a network.

## The shape of a part

```rust
pub struct Tools { pub inbox: Box<dyn Inbox> }      // exactly its ports
pub struct Notifications { app: NotificationsApp }

impl Notifications {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self { .. }
    pub fn carry_out(&mut self, effect: &Effect, with: &mut With<'_>) { .. }
}

impl Part for Notifications {                       // only what it needs
    fn heard(&mut self, with: &mut With<'_>) { .. }
    fn follow(&mut self, with: &mut With<'_>) { .. }
    fn due(&self) -> Option<u64> { .. }
    fn close(&mut self) { .. }
}

impl Lends for Notifications {
    type Lent<'a> = &'a NotificationsApp;
    fn lend(&self) -> Self::Lent<'_> { &self.app }
}
impl Lend for &NotificationsApp {
    fn fill<'a>(&'a self, models: &mut Models<'a>) { .. }
}
```

`Start` has the hidden window, the data folder, the settings, the hub of
the AI tools, the shortcuts and `wake(Name)`. `With` has the time, the
settings, how Windows is set up, what the pages want, the last frame, the
port of the windows and calls, and `ask`. Every method of `Part` says in
its own comment when it is called.

Home, media and calendar are connected, and so is the glass, which is no
part but what draws the panel. `calendar.rs` is the one to look at: it has
a worker, a timer, and a reminder nobody asked for.

## Connecting one

1. Fill in its file in `src/app/parts`. The app behind it, in `src/app`,
   says in its module doc what it has to be told. Its ports arrive
   already, its effects are routed already, and what it lends is asked for
   already: `Set`, `route.rs` and `tools.rs` stay as they are.
2. Test it as below, in a file of its own in `tests/app`, and go through
   its section in `docs/manual-checks.md`.
3. Change its line in the table of `src/app/parts/mod.rs`, and add its page
   to `PAGES` in `src/dev/stress.rs`.

The parts that are left can be connected side by side, in three groups:

| | Files in `src/app/parts` | The app behind them, in `src/app` | In `neighbours.rs` |
|---|---|---|---|
| a | `tray.rs`, `clipboard.rs`, `notes.rs` | `tray`, `clipboard`, `notes` | |
| b | `calls.rs`, `notifications.rs`, `focus.rs`, `ai.rs`, `widgets.rs` | `calls`, `notifications`, `focus`, `ai`, `widgets` | `calls_and_focus` |
| c | `settings.rs`, `smart.rs`, `accessibility.rs` | and `src/settings_window`, `src/smart`, `src/accessibility` | `settings` |

A group touches the files of its own row and no others: not those of
another row, and not the stage, `running.rs`, `set.rs`, `route.rs`,
`tools.rs`, `with.rs` or a part that is connected. If something is missing
there, say so instead of changing it. Step 3 is in files that all of them
share: it is done by whoever puts the groups together, as is the line with
`mod` in `tests/app/main.rs` when two of them add one.

What each of the other parts finds ready for it:

| Part | |
|---|---|
| tray | `SaveOpenDocument` for the PDF of what is open in Office, `take` for drops and for files from Explorer, `takes_files` to open the door for both, `dragged_out` |
| clipboard | `opening` before the keyboard is taken, `Ask::Close`, `Ask::Type`, `copy_text` and `paste_text` for every page |
| notes | `take`, `takes_text`, `Ask::Do` for what its own effects lead to, `close` to write |
| calls | Its own port in `With::calls`, a sound port, `shares_screen` |
| notifications, focus | `neighbours::calls_and_focus`; `Focus::is_running` keeps reminders away, `Ask::Saving` tells the calendar that Windows saves the battery, `Focus::volume` is asked before media while the system page shows |
| ai | `Start::hub`, `Changed::Answered` after a tool was answered |
| widgets | `widgets::host`, which answers the tools |
| settings | `show`, `Start::shortcuts`, `Ask::Settings` and `Changed::Settings`, `neighbours::settings` |
| smart | `With::situation` for the rule on what nobody asked for; `neighbours::appearances` lets its notices and the reminders of the calendar take turns, `neighbours::video` says what plays in the app in front |
| accessibility | `object` for `WM_GETOBJECT`, `drawn`, `announce`, `hidden` |
| updates | `act` for the buttons in the settings, `view` for what they show, `Ask::Newer` for the gear and the tray menu, `Ask::Restart` once the new program is in its place |

The sound port is shared: each part has one of its own and hears every
change. Until focus is connected nobody asks Windows about battery saver,
and the calendar fetches as if it is off.

## Testing

A part is tested without a window beside its app in `src/app`. That it is
wired is tested in `tests/app`, with the whole app on a desktop nobody
sees, a test profile and the fakes:

```rust
let app = App::with_pages("name");       // a folder of its own
app.fakes().players.tell(song());
app.open(Page::Media);                   // with the pointer on it
app.click(PLAY);                         // by the id of the element
assert!(app.fakes().players.calls()...);
app.leave();
app.assert_asleep();                     // no frame, no want, no timer
```

`until` lets workers do their work, `stage().timer()` is what the timer is
set to, `look` shows the host and the models. `cargo run --features dev --
--stress <file>` opens every connected page a few hundred times and writes
down memory and handles; `--idle-cost <file>` what the hidden app costs, and
the small notch while a song plays, and how fast the app starts and shows.

## An update

The part `updates` looks and fetches on a thread of its own. What it found
is a file beside the program, held open and checked. Then, in this order:

1. The part renames the two files and asks `Ask::Restart`. The stage keeps
   the successor and closes the panel the way quitting does, so that
   every part writes what it has.
2. `rounds::run` lets go of the window, the icon, the shortcuts and the
   claim on the profile.
3. It starts the new program with `--after-update` and waits for its
   report. The new one reports when it has run for two seconds.
4. With the report the old process ends, and the new one removes its file.
   Without it the new one is stopped, the files go back, and the same
   process starts a new round. `updates.json` keeps what the settings
   tell about it.

`--after-update` and the name of the event are what older versions expect
of every newer one. They stay as they are.
