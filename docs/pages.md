# Building a page

A page is one view of the open panel. It draws itself with the kit
(`docs/ui-kit.md`) from models it is lent, keeps only what belongs to the
view, and answers the user with plain data: effects. It never calls
Windows and never touches a file, the clipboard or the network. That is
the app's work, and it is why a page can be drawn and clicked in a test.

`src/pages/home` is the page to look at beside this guide.

## The files of a page

For a page called `notes`:

| File | What goes in |
|---|---|
| `src/pages/notes.rs`, `src/pages/notes/*.rs` | The page: state, layout, drawing, answers. Under 400 lines each |
| `src/pages/notes/tests.rs` | `mod tests;` in `notes.rs`, under `#[cfg(test)]` and `#[cfg(feature = "dev")]` |
| `src/pages/scenes/notes.rs` | Its scenes, one line each in `scenes.rs` |
| `src/theme/notes.rs` | Its sizes, made of the ones in `theme::kit` |

And one or two lines in files every page shares, always at the end of the
list they belong to, so pages that are built side by side merge easily:

| File | Line |
|---|---|
| `src/pages/mod.rs` | `pub mod notes;` |
| `src/pages/host/book.rs` | `(PageId::Notes, make::<Notes>)` in `SHELF`; from then on the switcher can have it |
| `src/pages/relevant.rs` | When it has a use. A page that is not always there also gets a note in `src/settings_window/sections/pages.rs` |
| `src/pages/context.rs` | A field in `Models` and in its `Default`, for each model it reads |
| `src/pages/scenes/world.rs` | The same field in `World`, `new` and `lend` |
| `src/pages/effect.rs` | `Notes(NotesEffect)` in `Effect`, when it has wishes of its own |
| `src/strings/table/notes.rs` | Its texts, Dutch first; a new file also gets its two lines in `src/strings/table.rs` |

The name and the icon of every page are there already (`title` and `icon`
in `src/pages/page.rs`), and so is its place in the settings.

## The contract

```rust
const NOTES: Id = Id::new("notes");
const LIST: Id = NOTES.child("list");
const SEARCH: Id = NOTES.child("search");

#[derive(Default)]
pub struct Notes {
    scroll: Scroll,
    open: Option<NoteId>,
}

impl Page for Notes {
    fn id(&self) -> PageId { PageId::Notes }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let (list, note) = place.area().split_left(LIST_WIDTH, 2.0 * ZONE_GAP);
        hairline_between(ui, list, note);
        // Rows with `ui.row(LIST.item(index), ...)`, a field with
        // `ui.text_field`, a whole zone without content with `ui.status`.
        Ok(())
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) { /* below */ }
    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool { /* below */ }
    fn first_focus(&self) -> Option<Id> { Some(SEARCH) }
    fn wants(&self, cx: &Context<'_>) -> Wants { Wants::NONE }
}
```

| Method | When | What for |
|---|---|---|
| `draw` | Every frame the page is on screen | Draw in `place.area()`. Something that changes by itself asks for its next frame: `ui.wake_at(cx.next_tick(MINUTE_MS))`, `ui.wake_at(cx.next_day())`, `ui.animate()` while it moves |
| `act` | The user used an element the page drew | `Activate(id)`, `Adjust { id, value, done }`, `Point { id, pointed }` |
| `loose` | A key, typed text or the wheel that no element took | Return `true` when the page used it |
| `drag` | A press goes sideways inside the panel, wherever it began | Return `true` at `Begin` when there is something to pull there, such as a strip that scrolls; then `Move` and `End` follow, and the control under the press lets go. Otherwise it may become a swipe that turns the page |
| `shown`, `hidden` | The page comes on screen and leaves it | `shown` takes from the models what the view starts with; `hidden` lets go of everything large |
| `hovered`, `dropped` | Another program drags something over the page, or drops it | See [Drags](#drags) |
| `lifted` | A press on an element travels with the button down | See [Drags](#drags) |
| `first_focus` | The page opens | The field to type in at once, if that is what the page is for |
| `wants` | After every frame | What the app keeps going only while the page shows |

What to count on:

- **A page lives from the first time the panel shows it until the panel
  closes.** What the user left in it is there when they come back to it
  while the panel is open. After that the page is dropped.
- **`hidden` cannot ask for anything.** What must be kept is asked for at
  the moment it changes, not when the page goes.
- **Two pages show while one slides in**, both with the same `Context`. A
  page may be drawn partly outside the panel; do not think about it.
- **Everything the page draws is inside one group** of the host's. Name
  every id under one of your own (`NOTES.child(...)`), so no two pages
  share one. A list uses `LIST.item(key)` with a key that stays with the
  thing, not with its place in the list.
- **Models are lent for the frame.** `None` means the app does not have
  it (yet): draw the quiet state, never an error.
- **Time comes in.** `cx.now_ms()` is the clock of the models,
  `cx.wall.local` what a clock on the wall shows. Never read a clock.

## Effects

```rust
fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
    match action {
        Action::Activate(ADD) => reply.ask(Effect::Notes(NotesEffect::Create)),
        Action::Activate(id) => self.open = self.note_of(id, cx).or(self.open),
        Action::Point { id: SEARCH, pointed } => reply.point_text(SEARCH, &mut self.search, pointed),
        _ => {}
    }
}
```

These are there for every page:

| Effect | The app |
|---|---|
| `Media { session, command }` | Sends a command to a media session |
| `SetVolume`, `SetMuted` | Changes the device that plays |
| `OpenLink(Link)` | Opens the browser. `Link::parse` takes only `https` to a public address, `Link::to_meeting` the link of a meeting |
| `ShowApp(WindowId)` | Brings the window of an app to the front |
| `CopyText(Copied)` | Puts text on the clipboard |
| `PasteText` | Reads the clipboard and answers with `Typing::Pasted` |
| `GoTo(PageId)` | Nothing: the host turns the page itself |
| `Open`, `Close` | Opens or closes the panel |
| `Take(Action)` | Does what a drop asks for: keep, convert or send files, or make a note of text |
| `Carry(Carried)` | Lets the user drag files out of the panel, to a folder or another program |

`reply.how()` says how the user got at the element: with which key or how
many clicks, and whether Shift or Ctrl was held. A row that opens on a
double click, and picks more than one with Ctrl, looks there.

A page with wishes of its own defines an enum beside itself and adds one
line to `Effect`:

```rust
/// What the notes page asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum NotesEffect {
    Create,
    Delete(NoteId),
    Edit(NoteId, TextEdit),
}
```

Rules: an effect names a thing by its id and holds no reference, no
closure and no handle; `Debug` never shows what the user wrote (wrap it as
`Copied` does); and an effect says what the user wants, not how. Check
again that it still makes sense at the moment it is asked: the model may
have changed since the frame. When a second page needs the same effect,
move it up to `Effect` itself.

## Drags

Three things look alike and are not the same:

- `hovered` and `dropped`: another program drags files or text over the
  panel.
- `lifted`: the user takes something out of the panel, to a folder or
  another program. It is asked of the element under the press, after a few
  DIPs in any direction.
- `drag`: the user pulls at the page itself, such as a strip of days. It is
  asked of the page, after a little more and only sideways.

A press is one of them at most. `lifted` comes first, so a page can have
both: a tile that can be taken out goes along, and a pull that begins
beside it moves the strip. When neither has a use for it, it may turn the
page.

What another program drags over the panel reaches the page that is open:

```rust
fn hovered(&mut self, hover: Hover<'_>, cx: &Context<'_>) -> Feedback {
    let takes = matches!(hover, Hover::Over { offer: Offer::Text, .. });
    self.is_target = takes;
    if takes { Feedback::Copy } else { Feedback::None }
}

fn dropped(&mut self, payload: Payload, at: Point, cx: &Context<'_>, reply: &mut Reply<'_>) -> Feedback {
    let Payload::Text(text) = payload else { return Feedback::None };
    reply.ask(Effect::Take(targets::Action::Note(text)));
    Feedback::Copy
}
```

- The answer is what the pointer shows. `Feedback` has no "move" on
  purpose: a program that hears it deletes the file it came from.
- A page that answers `None` leaves the drag to another. The host goes to
  the page that takes files (`Tray`) or text (`Notes`), when there is one.
- `Hover::Gone` ends it, also after a drop. A page that showed targets
  takes them away then.

To let something be dragged out, answer `lifted`. The host calls it once
when a press on one of your elements travels a few DIPs with the button
down. Ask for `Effect::Carry` and return `true`, and the press is no click
any more. Sliders, text fields and viewports follow the pointer themselves
and are never lifted.

## Text fields

Whose text is it?

- **It belongs to the view**, like a search. The page has the `Editor`.
  Hand it the pointer with `reply.point_text`, and in `loose` the rest:

  ```rust
  match input {
      Loose::Key(stroke) => reply.type_key(SEARCH, &mut self.search, stroke),
      Loose::Text(typing) => typing.enter(&mut self.search),
      Loose::Wheel(wheel) => wheel.scroll(&mut self.scroll, cx),
  }
  ```

- **A model keeps it**, like a note. The page draws the editor of the
  model and hands on what the user did, as a `TextEdit`. The app has it
  carried out, on the model and with the keys of the field on screen, by
  `Host::edit_text(field, editor, edit)`:

  ```rust
  Loose::Key(stroke) if stroke.key != Key::Escape => {
      reply.ask(Effect::Notes(NotesEffect::Edit(note, TextEdit::Key(stroke))));
      true
  }
  ```

With more than one field, look at `reply.kit.interaction().focused()` to
see which one has the keyboard. The clipboard goes through effects by
itself. The host asks for the keyboard while a field has the focus and
gives it back after; a page does nothing for that. `Want::Keyboard` is for
a page that takes typing without a field.

Keys that `loose` leaves (`false`) go on to the host: Left and Right turn
the page, Escape closes the panel. Ctrl+Tab turns the page from anywhere.
Take Escape only to close something inside the page, such as a search.

## Pictures that travel

`place.picture(ui, ARTWORK, rect, image, mark)` draws the artwork of what
plays, on every page that shows it: while the notch grows or shrinks it
moves between the small notch and the page. Never draw it with `ui.image`.
A picture only one view has is a plain `ui.image`. The kit lets go of a
picture when a frame no longer draws it; the page never keeps its own copy.

## Layout

The page has 688 by 152 DIPs, `theme::pages::PAGE_WIDTH` and
`PAGE_HEIGHT`. The host keeps the margin around it (16) and the band above
it (36) with the switcher in its middle and, at its right end, the buttons
for the settings and the pin. Always read the size from `place.area()`.

- **No title.** The switcher says which page it is. The first line of the
  page is its content.
- **Zones.** One, two or three side by side, with a hairline between
  them: `three_zones`, or `area.split_left(width, 2.0 * ZONE_GAP)` with
  `hairline_between`. No cards around zones: the hairline is enough. Good
  widths are 128 for one figure, 200 to 256 for a list, and the rest for
  what the page is about.
- **Tops and bottoms line up.** Every zone starts at the top of the area.
  The main controls of a zone stand against its bottom edge, 28 high, so
  they line up across zones.
- **One thing first.** Decide what the eye lands on. A page has at most
  one large picture (over 72) and one `DISPLAY` figure, a zone at most one
  `HEADLINE`. The rest is `TITLE`, `BODY` and `CAPTION`. There are no other
  sizes.
- **Headers.** Only over a list among other lists: `ui.section_header`,
  24 high, at the top of its zone. A list that is the whole zone has none.
- **Lists.** Rows of 36, or 48 with a second line, in a `scroll_area` as
  high as the zone. Four rows fit: nothing important below the fourth.
- **Tiles.** Pictures in rows and columns stand in a group with
  `Role::Grid`: one stop for Tab, and the arrows go to the tile they point
  at, also one that is scrolled out of view. Draw the rows in view and one
  more on each side, so there is always a tile to go to, and `reveal` the
  one that has the keyboard. The tray does it (`tray/files.rs`).
- **Distances.** On the grid of 4: 4 inside a group, 8 between things that
  belong together, 12 between groups, 16 around a hairline. Fixed sizes go
  in the page's theme file, with a name.
- **Forms.** Fields under each other need more air than the 8 between
  other things, or their borders read as one table: 12 (`SPACE_WIDE`)
  between two fields, 4 between a caption and its field, 16 (`SPACE_ZONE`)
  above the row with the buttons. Three fields and a row of buttons fill
  the page exactly; with more, use two columns or two steps.
- **The main button.** At most one `.primary()` on a page, for what the
  user most likely came for. A chosen chip or a plain button that is on is
  filled with the same family of blue and looks like a second main button
  beside it. So keep the two apart: a choice of a few is a `segmented`, a
  picked row is a `Row` that is selected, an on and off setting is a
  `switch`. Chips that can be on stand in another zone than the main
  button. A button that shows another icon while something goes on, such as
  pause, is not on: use `Button::second_form`.
- **Nothing jumps.** A control that is not there leaves its place empty.
  A figure that changes is `.tabular()` or a `ui.number`.

### Large text

Windows can ask for text of 225 percent, and the panel does not grow. So
not every text can, and what gives way is decided by what it is, on every
page the same:

| Text | Style | Grows to |
|---|---|---|
| What the user came to read: an event, a message, a note | as it is | 225% |
| A name beside its picture or figure | `text::name(ui, STYLE)` | 150% |
| What frames the content: labels, dates, headers | `text::frame(ui, STYLE)` | 125% |
| Labels in buttons, chips, segments | the kit fits them | what the control holds |

Then show less, not smaller:

- Never assume the height of a line: `text::line(ui, style)`. Never assume
  a width: `text::width`, `text::lines`, `ui.button_width`.
- Place rows with `layout::stack`. Each row has a rank: 0 always shows, and
  when they do not all fit the highest goes first. Small print goes before
  labels, labels before names, and the thing itself never.
- Lists have rows of the height their text needs, and show fewer.
- A picture beside text gives up room before the text is cut. Home changes
  to a smaller artwork from 140 percent.

### States

Every page has all of these, designed, before it is done: full, empty,
loading, failed, and far too much. Empty says in one short line what is
not there, and in a second what to do about it. Failed shows the model's
own sentence, and keeps showing what there was. Loading is a spinner with
a word, or a quiet surface where a picture comes; never a page that jumps
when the content is there. Use `ui.status` for a whole zone. A zone that
is empty now and then keeps the places of what comes there instead, as the
music on a fixed Home does: a quiet surface for the picture, the words
beside it.

Home shows only what there is, unless the user fixed its places. Which
widgets those are is decided in `home/choose.rs`, without a model or a
clock; `home/arrange.rs` finds the room, and `home/board.rs` takes the page
from the one arrangement to the next. A new widget is a value of
`settings::home::Widget`, a width, a rank and a file with one `draw`.

Draw with `ui.palette()` roles alone and both contrast themes work. There
every surface has the colour of the shell: one you draw yourself needs a
line in `palette.rim` around it, or nobody sees it. With
`Pace::Reduced` the kit stops moving by itself; only what a page moves by
hand has to look at `cx.env.pace`.

## Scenes

The scenes are how a page is looked at: pictures, without a window.

```rust
use super::{Stage, World};

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    Stage::show(canvas, variant, PageId::Notes, &World::new(variant.lang), 1.0)
}
```

with `mod notes;` and
`Scene::new("notes", OPEN, Axes::LANG, notes::usual)` in `scenes.rs`. The
last argument of `show` is the text size. A scene that needs a click or a
hover makes a `Stage`, and calls `draw`, `act` and `draw` again.

`World` is the app at the fixed moment of `src/dev/sample`: a Tuesday,
10:56, with a meeting at 11:00. All its content comes from those samples;
add the one of your page with a `with_notes(State)`. Never make up content
in a scene. Make scenes for: usual, empty, failed, busy with the longest
texts, busy at 1.5 and at 2.25, and one contrast theme.

```
powershell -NoProfile -File scripts/low.ps1 run -q --features dev -- --render target/scenes
```

Look at the pictures at 100, 150 and 200 percent, in both languages, more
than once: what does the eye land on first, and is that right?

## Tests

```rust
const STATES: &[review::State] = &[
    ("usual", World::new),
    ("empty", World::quiet),
    ("long", World::long),
];

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Notes, STATES);
}
```

`review` draws every state in both languages, at three scales and three
text sizes, and fails when an element lies outside the page or over
another, has no name, or is too small to hit. It sees what the frame
records, so record what you draw yourself with `ui.record`.
It also runs `accessibility::audit`: one id per element, every part inside
what holds it, and Tab going down and to the right.

`Bench` is a panel to use: `Bench::open(&offscreen, world, page)`, then
`click(id)`, `key(Key::Enter)`, `enter("melk")`, each returning the effects
it led to, and `element(id)`, `name(id)`, `focused()`, `wants()` to look at
what is there. Test at least: every control asks for the right effect; a
control of something that is gone asks for nothing; the page at rest asks
for no frames (`!bench.draw().animating`).

## For the app

What the window and the app do with the host. A page worker can skip this.
It is done in `src/app/stage`; the order of things is in `docs/wiring.md`.

| The app | The host |
|---|---|
| Draws the shell, then the content | `draw_small`, `draw_open`, or `draw_between` while the notch grows; the `Needs` that come back are the next frame |
| Gets input, in DIPs from the corner of the panel | `input(Input, &cx)`, and carry out the effects that come back |
| Has to know whose a press is | `is_held()`: a control, a pull or a swipe has it. Any other press may put the panel away, or open it |
| Draws on a new canvas | `renew()` first: pictures made for the old one cannot be drawn on it |
| After every frame and all input | Compare `wants(&cx)` with the last one. `Want::Keyboard` coming on is `take_focus_for_typing`, going off is `give_focus_back`; the others start and stop their source |
| `Effect::Open` | Open the panel. For a page that is asked for, `host.open(page)` first; call `host.arrive(&cx)` before the first frame of the panel opening |
| `Effect::ShowSettings` | Close the panel and show the settings window, as the entry in the tray menu does |
| `Effect::Pin(on)` | Change `settings.general.mode` the usual way. The host hears of it through `set_pinned`, and never flips the pin by itself |
| An input method opens | Its window goes beside `caret_rect()` |
| The panel is gone from the screen | `hide()`: every page, picture and layout is let go of |
| The settings change | `set_pages`, `set_text_scale` |

Drags, for whoever implements `panel::Drops`:

| The app | The host |
|---|---|
| `hover(offer, at)` | `drag_over(&offer, at, &cx)`; the answer goes back. A drag that brings the panel out opens it on `page_for(&offer)` |
| `left()` | `drag_left(&cx)` |
| `dropped(payload, at)` | `dropped(payload, at, &cx)`: the answer goes back, the effects are carried out |
| `takes_files()` | Whether `page_for` has a page for files |
| `handed(action)` | Nothing: it is `Effect::Take(action)` without a drop. Open the panel on `Tray` when the files are to be converted or sent |
| `Effect::Carry` | `Carry::carry` on the thread of the window, with nothing borrowed: Windows runs the messages of the window until the drag ends |

## Before you say it is done

- [ ] Every state of the page has a scene, and you looked at all of them.
- [ ] `review` passes with the longest content there is.
- [ ] Every icon without words has a tooltip; every control has a name.
- [ ] The page works with the keyboard alone, and Escape does what one
      expects.
- [ ] One main button at most, and no chosen chip beside it.
- [ ] No number in drawing code, no text outside the table.
- [ ] Nothing the user wrote can end up in `Debug` or a log.
- [ ] At rest it asks for no frames; hidden it holds no pictures.
- [ ] `docs/manual-checks.md` has a section for what only a person can see.
- [ ] `scripts/check.ps1` ends with `All checks passed.`
