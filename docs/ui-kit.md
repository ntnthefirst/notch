# The UI kit

Every page is built from `src/ui`. There is no tree of widgets that lives
on: a page is a function that draws itself anew for every frame, one call
per element, and the kit keeps the little that has to outlive a frame.

## One frame, one event

```rust
const ADD: Id = Id::new("add");
const LIST: Id = Id::new("list");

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
    ui.button(ADD, bar, Button::new(add).primary())
})?;

// For every event the window gets, in DIPs.
match kit.handle(Event::Down(point), now) {
    Action::Activate(id) if id == ADD => self.add(),
    Action::Adjust { id, value, done } => self.set(id, value, done),
    Action::Point { id, at, phase } => self.place_caret(id, at, phase),
    Action::Unused => { /* the window's own meaning, such as Escape */ }
    _ => {}
}
```

`needs` says what the frame still asks for. Draw the next frame at once
while `needs.animating`, set one timer for `needs.wake_at`, and do nothing
at all when `needs.is_idle()`. Call `kit.release()` when the panel hides.

## Rules

- **Ids.** An id ties an element to its hover, press, focus and springs
  from one frame to the next, and is what a screen reader will know it by.
  Make them with `Id::new`, `.child` and `.item`, unique within a frame and
  the same in every frame.
- **Layout.** Rectangles in DIPs, cut with `ui::layout`: `inset`,
  `split_left` and its siblings, `row`, `column`, `Grid`, `place`. Elements
  snap themselves to the pixels of the display. Every number comes from
  `theme::kit`.
- **Colours.** By role from `env.palette`: `palette::DARK`, or
  `Palette::high_contrast` with what `platform::accessibility::contrast_theme`
  returned. An element never asks which of the two it has.
- **Motion.** With `Pace::Reduced` in `env.pace` every state changes at once.
- **Text size.** Hand `platform::accessibility::text_scale()` to
  `kit.typesetter().set_text_scale` at start and when the setting changes.
- **Scrolling.** The page owns a `Scroll` per area and hands it the wheel
  (`wheel`) and the touchpad (`pan`, `release`). `kit.frame().scroll_area_at`
  finds the area under the pointer.
- **Text fields.** A `Field` shows the text, caret, selection and
  composition of an editor. Typing goes to the editor, not through the kit;
  `kit.text_index_at` turns a point into a place in the text.
- **Icons.** `icon_button` and `Status::glyph` take a function that paints
  a mark into a square in a colour.
- **Own drawing.** Use `ui.painter()`, and `ui.record(id, role, rect)` so
  pointer, keyboard and screen reader know what was drawn.

## Elements

| Call on `Ui` | Shows |
|---|---|
| `label` | Text in a style and tone, trimmed or clamped to lines |
| `button`, `chip`, `icon_button` | Plain, primary, quiet and danger buttons; a tooltip from `detail` |
| `switch`, `slider`, `segmented` | On or off, a value in a range, one of a few choices |
| `progress_bar`, `progress_ring` | A share done, or busy when it is `None` |
| `row`, `section_header` | A list row with slots at both ends; a title over a hairline |
| `scroll_area` | Longer content, with fading edges and a bar while it moves |
| `text_field` | One or several lines of an editor |
| `status` | A zone that is empty, loading or failed |
| `number` | A `Rolling` number whose digits roll when it changes |

## Looking at it

`powershell -NoProfile -File scripts/low.ps1 run -q --features dev -- --render target/scenes`
writes every scene as a picture, without a window. The `kit-*` pictures
show each element in each state at 100, 150 and 200 percent, on the shell,
on a solid card and in two contrast themes.
