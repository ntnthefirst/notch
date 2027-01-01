# The UI kit

Every page is built from `src/ui`. There is no tree of widgets that lives
on: a page is a function that draws itself anew for every frame, one call
per element, and the kit keeps the little that has to outlive a frame.
How a page fits into the panel and how it is laid out is in
`docs/pages.md`.

## One frame, one event

```rust
const ADD: Id = Id::new("add");
const LIST: Id = Id::new("list");
const TITLE: Id = Id::new("title");

// Once per panel.
let mut kit = Kit::new()?;

// For every frame.
let env = Env { scale, now, pace, palette: &palette, caret_blink };
let (_, needs) = kit.paint(canvas, &env, |ui| {
    let [list, bar] = column(area, SPACE, [Track::Flex(1.0), Track::Fixed(CONTROL)]);
    ui.scroll_area(LIST, list, title, &mut self.scroll, length, |ui, content| {
        for (index, event) in events.iter().enumerate() {
            let row = Row::new(&event.title).value(&event.time);
            ui.row(LIST.item(index as u64), stacked_row(content, ROW, 0.0, index), row)?;
        }
        Ok(())
    })?;
    let [field, add] = row(bar, SPACE, [Track::Flex(1.0), Track::Fixed(ICON_BUTTON)]);
    ui.text_field(TITLE, field, &Field::new(title_name, &self.title))?;
    ui.icon_button(ADD, add, Button::new(add_name), Icon::Add)
})?;

// For every event the window gets, in DIPs.
match kit.handle(Event::Down(point), now) {
    Action::Activate(id) if id == ADD => self.add(),
    Action::Adjust { id, value, done } => self.set(id, value, done),
    Action::Point { id, pointed } if id == TITLE => {
        kit.point_text(id, &mut self.title, pointed, shift_is_down);
    }
    Action::Unused => { /* the window's own meaning, such as Escape */ }
    _ => {}
}
```

`needs` says what the frame still asks for. Draw the next frame at once
while `needs.animating`, set one timer for `needs.wake_at`, and do nothing
at all when `needs.is_idle()`. Call `kit.release()` when the panel hides,
and before the window replaces its render target: the pictures the kit
keeps belong to the render target they were handed to.

## Rules

- **Ids.** An id ties an element to its hover, press, focus and springs
  from one frame to the next, and is what a screen reader will know it by.
  Make them with `Id::new`, `.child` and `.item`, unique within a frame and
  the same in every frame.
- **Names.** Everything that can be used has a name in the language of the
  user, also when it only shows an icon. A label goes by its words; give it
  an `.id(...)` when they change, or a screen reader takes it for another
  element each time. A row records its second line and its value itself, and
  says "3 of 12" when it is told its place with `Row::position`. For what a
  page draws itself, hand the words that are not the name to `.also(...)` of
  the record.
- **Layout.** Rectangles in DIPs, cut with `ui::layout`: `inset`,
  `split_left` and its siblings, `row`, `column`, `Grid`, `place`. Elements
  snap themselves to the pixels of the display. Every number comes from
  `theme::kit`.
- **Colours.** By role from `env.palette`: `palette::DARK` and `LIGHT`, the glass
  sets `glass::GLASS` and `GLASS_LIGHT`, or `Palette::high_contrast` with what
  `platform::accessibility::contrast_theme` returned. `look::Chooser::palette`
  says which. An element never asks which one it has; the few colours
  without a role take `palette.is_light()`, such as
  `theme::calendar::colour_on`. Do not lay a
  surface of the glass palette on another one more than once: each lets more
  light through, and the contrast was checked for a control on a card.
- **Glass.** Every control is a piece of glass by itself when the palette is.
  For a card, draw its surface with `ui.card(rect, radius)`: it has the
  light of glass on it, and in the solid look the plain surface and rim.
- **Motion.** With `Pace::Reduced` in `env.pace` every state changes at once.
- **Text size.** Hand `platform::accessibility::text_scale()` to
  `kit.typesetter().set_text_scale` at start and when the setting changes.
  Controls keep their height: a label in one grows until it fills it.
  Everything else a page writes grows, and `docs/pages.md` says what gives
  way to it.
- **Scrolling.** The page owns a `Scroll` per area and hands it the wheel
  (`wheel`) and the touchpad (`pan`, `release`). `kit.frame().scroll_area_at`
  finds the area under the pointer.
- **Icons.** Always one of `icons::Icon`. `icon_button` takes an icon or
  a `Symbol`: `Symbol::Icon` shows the outline and fills while a toggle is
  on, `Symbol::Solid` is always filled, `Symbol::PlayPause` changes play
  into pause, and `Symbol::Struck` draws a slash on. `Row::icon` puts one
  before the words, `Row::accessory` one behind them, `Status::icon` one
  over the title, and `ui.icon` draws one anywhere, in a tone.
  A button whose icon has two forms without being on or off, such as play
  and pause, is a plain `Button` with `.second_form(...)`.
- **Pictures.** `ui.image(id, rect, Image::new(name, picture))` shows the
  `platform::bitmap::Pixels` of a thumbnail or of artwork with round
  corners. `Picture::Loading` is a quiet surface on which the picture fades
  in when it is `Ready`; `Picture::Missing` shows the `fallback` icon.
  A picture fills its place (`Scaling::Cover`) or shows whole inside it
  (`.contain()`). The page keeps the `Arc<Pixels>`; the kit hands them to
  the render target once, made smaller first when they are much larger
  than shown, and lets go of them when the image is no longer drawn.
  That making smaller happens while the frame is drawn, so decode and
  scale large artwork on a worker and hand the kit a picture of about
  the size it shows.
- **Light.** `ui.painter().glow(center, radius, color)` lights the shell
  around something, with the strength of `palette.glow`, which is none
  under a contrast theme.
- **Own drawing.** Use `ui.painter()`, and `ui.record(id, role, rect)` so
  pointer, keyboard and screen reader know what was drawn. `ui.levels(id,
  on)` says how far such an element is into hover, press, focus and on,
  moving as the kit's own controls do; `ui.focus_ring` draws its ring.
- **Cutting off.** `ui.clipped(rect, fade, |ui| ...)` shows what is drawn
  inside it through `rect` alone, with sharp sides or fading ones. What is
  cut off takes no pointer.

## Text fields

The page owns one `edit::Editor` for every field. The editor holds the
text, the caret, the selection, the composition and what can be undone,
and knows every rule about text: what a word is, what Backspace takes,
that a field of one line has no line breaks. The field knows where the
text stands on screen. So:

| The editor | The field and the kit |
|---|---|
| Text, caret, anchor, composition, undo | Draw them: selection, blinking caret, underlined composition |
| Motions by character, word and text | Keys to motions and edits: `kit.type_key` |
| Lines as the text has them | Lines as they wrap: Up, Down, Home and End in a field of several lines |
| `select_word_at`, `set_caret` | A point to a place in the text; one, two and three presses, dragging: `kit.point_text` |
| `copy`, `cut`, `paste` | Never touch the clipboard: `type_key` only says which of them is due |

A key goes to `kit.handle` first, which moves the keyboard on with Tab.
With the keyboard on a text field it answers `Action::Unused` for every
other key, and the page hands the key on:

```rust
if kit.interaction().focused() == Some(TITLE) {
    let stroke = Stroke { key, shift, ctrl };
    match kit.type_key(TITLE, &mut self.title, stroke) {
        Typed::Used => {}
        // The page owns the clipboard.
        Typed::Copy => self.copy(self.title.copy()),
        Typed::Cut => self.copy(self.title.cut().as_deref()),
        Typed::Paste => self.paste_into_title(),
        Typed::Unused => { /* Escape; Enter, Up, Down in a field of one line */ }
    }
}
```

Characters and the composition of an input method go straight to the
editor (`insert`, `set_composition`, `commit_composition`);
`kit.caret_rect(id)` is where the window of the input method belongs. Hand
`platform::accessibility::double_click()` to
`kit.interaction_mut().set_double_click` at start, so two presses count as
a double click as fast as the user set it. Draw a frame after every change
of an editor.

## Elements

| Call on `Ui` | Shows |
|---|---|
| `label` | Text in a style and tone, trimmed or clamped to lines |
| `button`, `small_button`, `chip`, `icon_button` | Plain, primary, quiet and danger buttons; a tooltip from `detail` |
| `switch`, `slider`, `segmented` | On or off, a value in a range, one of a few choices |
| `progress_bar`, `progress_ring` | A share done, or busy when it is `None` |
| `row`, `section_header` | A list row with slots at both ends; a title over a hairline |
| `scroll_area` | Longer content, with fading edges and a bar while it moves |
| `text_field` | One or several lines of an editor. `.plain()` leaves the surface out, `.style()` sets the text in another style, `.ticks()` draws checklist boxes (`Kit::box_at` says which one is under the pointer); `Kit::scroll_field` moves a long text with the wheel |
| `icon`, `image` | An icon of the family in a tone; a picture, or what stands in for it |
| `status` | A zone that is empty, loading or failed |
| `number` | A `Rolling` number whose digits roll when it changes |

## Looking at it

`powershell -NoProfile -File scripts/low.ps1 run -q --features dev -- --render target/scenes`
writes every scene as a picture, without a window. The `kit-*` pictures
show each element in each state at 100, 150 and 200 percent, on the shell,
on a solid card, on glass and in two contrast themes. The `glass-*`
pictures show pages as glass over a few wallpapers.

## For everyone

A page is not done until this passes in its tests, for a frame it drew with
content, one without, and one with the longest words it can get:

```rust
assert_eq!(accessibility::audit(kit.frame()), []);
```

It finds a control without a name, an id that is used twice, an element that
sticks out of the one it is part of, a target that is too small to hit next
to its neighbours, and a Tab key that jumps back up or to the left.
