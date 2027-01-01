# Writing a widget

A widget is a small card in the Notch panel. It is described by one JSON
file. A widget is data, never code: it can show text, numbers, bars, rings,
lists and charts, open an `https` link, or report a named action. It cannot
do anything else, whatever the file says.

This page is for anyone who writes such a file, by hand or through a tool.
The machine-readable version is [`widget.schema.json`](widget.schema.json).
The app's own validator is the judge, and it is stricter than the schema:
see [What the schema cannot say](#what-the-schema-cannot-say).

## Where widgets live

Each widget is the file `widgets/<id>.json` in Notch's data folder. The
tools `set_widget`, `remove_widget` and `list_widgets` save, remove and
list them. A file you put there yourself is checked in the same way when it
is read. A file that does not pass is skipped with a reason and left as it
is.

A tool only reaches the widgets that a tool made. A widget you wrote
yourself, or one from a tool that you changed by hand afterwards, is yours:
no tool can replace it, remove it or see it in its list. A tool that tries
gets a sentence that says so.

A tool names the `id` beside the widget, and may leave it out of the widget
itself. When it is in both places, the two have to be the same. A widget
that does not pass is refused with the sentence of the validator, such as
`elements[0].type: must be one of: ...`, and nothing is saved.

There can be 32 widgets, and a file can be 32 KiB.

## The smallest widget

```json
{
  "id": "hello",
  "title": "Hello",
  "elements": [{ "type": "text", "text": "Hi there" }]
}
```

## The fields of a widget

| Field | Needed | What it is |
| --- | --- | --- |
| `id` | yes | The name of the widget and of its file. Lowercase letters, digits, `-` and `_`, starting with a letter or a digit, at most 40 characters. |
| `title` | yes | The text at the top of the card, at most 40 characters. |
| `elements` | yes | 1 to 12 elements, shown from top to bottom. |
| `size` | no | `small` (160 px wide, the default), `medium` (328) or `large` (496). Every card is 152 px high. |
| `accent` | no | `blue` (the default), `teal`, `green`, `amber`, `orange`, `red`, `pink` or `purple`. There are no other colours. |
| `params` | no | Up to 8 named values of at most 64 characters, used as `{{param.name}}`. |
| `source` | no | Where the data comes from. See [Data](#data). |
| `refresh` | no | Seconds between two refreshes. See [Data](#data). |
| `version` | no | The version of this format. Only `1` exists. |
| `$schema` | no | For your editor. The app ignores it. |

A field that is not in this table, or not in the table of its element, is
refused. So is a file with more than 32 elements in total.

### Text in two languages

Every text can be one string, or one string per language. Both `nl` and
`en` are needed then, and both are checked.

```json
{
  "id": "greeting",
  "title": { "nl": "Hallo", "en": "Hello" },
  "elements": [
    { "type": "text", "text": { "nl": "Fijne dag", "en": "Have a nice day" } }
  ]
}
```

## Elements

Each element has a `type`.

| Type | Fields | What it shows |
| --- | --- | --- |
| `text` | `text` (240), `style`: `body`, `caption` or `heading`, `lines`: 1 to 4 | A piece of text. |
| `stat` | `value` (60), `label` (60), `unit` (12) | One large value with a small label above it. |
| `progress` | `value`, `max`, `label` (60), `text` (60) | A bar. `text` stands at the end of the line above it. |
| `ring` | `value`, `max`, `label` (60), `text` (60) | A ring. `text` stands inside it, `label` under it. |
| `list` | `items`: 1 to 12 of `label` (60), `value` (60), `check` | Rows with a label and a value. |
| `chart` | `values`, `kind`: `line` or `bars`, `min`, `max` | A line or bars. |
| `button` | `label` (60), and either `open` or `action` | A button. |
| `row` | `items`: 1 to 4 elements | Elements side by side, equally wide. |

The number in brackets is the longest length in characters. Only the first
field of each row of the table is needed; a `button` needs its `label` and
exactly one of `open` and `action`.

- The `value` of a `progress` or a `ring` is a number, or exactly one
  `{{path}}` to a number in the data. The bar is full at `max`, which is
  100 when left out.
- The `values` of a `chart` are 1 to 120 numbers, or exactly one `{{path}}`
  to a list of numbers in the data. `min` and `max` fix the scale; left
  out, the scale follows the numbers.
- A `row` may hold a `row`, but that one may not hold another.

```json
{
  "id": "elements",
  "title": "Every element",
  "size": "large",
  "accent": "purple",
  "elements": [
    {
      "type": "row",
      "items": [
        { "type": "stat", "label": "Speed", "value": "42", "unit": "km/h" },
        { "type": "ring", "value": 3, "max": 4, "text": "3/4" },
        { "type": "list", "items": [{ "label": "Best", "value": "1:12" }, { "label": "Last" }] }
      ]
    },
    {
      "type": "row",
      "items": [
        { "type": "progress", "value": 63, "label": "Distance", "text": "63%" },
        { "type": "chart", "values": [3, 5, 4, 8, 6], "kind": "bars", "min": 0 }
      ]
    }
  ]
}
```

### Buttons

A button does one of two things, and nothing else.

- `open` opens an `https` link in the browser. No other kind of link is
  taken: not `http`, not a file, not a program.
- `action` reports a name, such as `mark_done`, to whoever made the widget.
  A name is lowercase letters, digits and `_`, starting with a letter, at
  most 32 characters.

```json
{
  "id": "buttons",
  "title": "Buttons",
  "elements": [
    { "type": "button", "label": "Open the site", "open": "https://example.com/" },
    { "type": "button", "label": "Done", "action": "mark_done" }
  ]
}
```

## Values in text

A text can hold values from the widget's data: `{{path.to.value}}`. The
path is the way into the JSON, with dots; a number picks an item from a
list, as in `{{days.0.high}}`. A value that is not there shows as `—`. It
never breaks the widget.

A value can pass through one filter:

| Filter | Example | Shows |
| --- | --- | --- |
| `fixed`, `fixed:N` | `{{temp \| fixed:1}}` | A number with N decimals (0 to 6, 0 when left out): `12.3` |
| `compact` | `{{stars \| compact}}` | A short number: `104k`, `1.2M` |
| `percent`, `percent:N` | `{{share \| percent}}` | A share as a percentage: 0.425 becomes `43%` |
| `degrees`, `degrees:N` | `{{temp \| degrees:1}}` | Degrees Celsius from the data, shown in Fahrenheit when Windows is set to that. A `unit` of `°C` beside it turns into `°F` |

That is all. There are no expressions, no conditions, no loops and no
other filters. Numbers are written the way the user's language writes
them, so `12.3` is `12,3` in Dutch.

`{{param.name}}` is replaced by the parameter of that name. Parameters
take no filter. A text can hold up to 8 values.

## Data

Without a `source` a widget shows only what its file says. With one, its
texts can use the data.

### `https`: JSON from the internet

```json
{
  "id": "stars",
  "title": "{{param.owner}}/{{param.repo}}",
  "params": { "owner": "rust-lang", "repo": "rust" },
  "source": {
    "type": "https",
    "url": "https://api.github.com/repos/{{param.owner}}/{{param.repo}}"
  },
  "refresh": 3600,
  "elements": [
    { "type": "stat", "label": "Stars", "value": "{{stargazers_count | compact}}" }
  ]
}
```

- The address starts with `https://`, is at most 512 characters, and
  names a server on the public internet. `localhost`, addresses in a home
  or company network, a name and password in the address, a `#` part, and
  `.` or `..` as a part of the path are refused.
- The address may use `{{param.name}}`, never data. A parameter is escaped,
  so it stays one part of the address.
- The request is a plain `GET`. It sends no cookies and no credentials.
  Up to 3 redirects are followed, each held to the same rules.
- The answer must be JSON of at most 256 KiB, within 20 seconds.
- `refresh` is 300 to 86400 seconds, 900 when left out. After a failure
  the app waits longer each time, up to 6 hours.

### `system`: this computer

`{ "type": "system" }` gives `cpu.percent`, `memory.percent`,
`memory.used_gb`, `memory.free_gb`, `memory.total_gb`, `battery.percent`,
`battery.charging` and `battery.plugged_in`. A computer without a battery
has no `battery`. `refresh` is 1 to 86400 seconds, 5 when left out.

### `countdown`: the time until a date

```json
{
  "id": "holiday",
  "title": "Holiday",
  "source": { "type": "countdown", "to": "2027-07-01", "from": "2027-01-01" },
  "elements": [
    { "type": "stat", "value": "{{days}}", "unit": "days" },
    { "type": "progress", "value": "{{percent}}" }
  ]
}
```

`to` is a date such as `2027-07-01` or a moment such as
`2027-07-01T09:30`, in the time of this computer. It gives `days`, `hours`,
`minutes` and `seconds` (the parts of what is left), `total_hours`,
`total_minutes`, `total_seconds`, and `passed`. With a `from` before `to`
it also gives `percent`: how far along the way it is. `refresh` is as for
`system`.

### `checklist`: things to tick off

```json
{
  "id": "packing",
  "title": "Packing",
  "source": { "type": "checklist" },
  "elements": [
    { "type": "progress", "value": "{{percent}}", "text": "{{done}}/{{total}}" },
    {
      "type": "list",
      "items": [
        { "label": "Passport", "check": "passport" },
        { "label": "Charger", "check": "charger" }
      ]
    }
  ]
}
```

A list item with a `check` can be ticked by clicking it. The `check` is
the name of the tick: a name as for an action, used once in the widget.
The ticks are kept in a file next to the widget. The data is `done`,
`left`, `total`, `percent`, and `ticked.<name>` for each tick. A checklist
needs at least one `check`, and takes no `refresh`.

## What fits on a card

The elements are stacked under the title. An element that does not fit is
left out, and so is everything after it; nothing is ever drawn over
something else. Text that is too long for its place ends in `…`. A list
shows the rows that fit, and a chart takes the room that is left. In a
`row` the cells are equally wide; cells narrower than 48 px are left out,
which in a small card means more than two.

A small card has room for about two elements, or five rows of a list.

## When a widget is refused

The validator stops at the first problem and names the field, for example:

```text
elements[2].items[0].label: must not be empty
```

## What the schema cannot say

The schema checks shapes, lengths and ranges. These rules are only in the
validator, so a file can pass the schema and still be refused:

- The rules for an address: only public servers, and the others above.
- The syntax of `{{...}}`, and that a parameter that is used exists.
- Data is used only with a `source`, and never in an address or a date.
- `refresh` fits the kind of source; a `check` needs the `checklist`
  source and is used once.
- At most 32 elements in total, and a `row` at most two deep.
- `min` is below `max`; `from` is before `to`; dates are real dates.
- No control characters, or characters that hide or reorder text.
- The size of the whole file.
