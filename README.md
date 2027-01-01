# Notch

Notch is a free panel for Windows that lives at the top edge of the screen and keeps music, calendar, mail, clipboard, files, notes, calls, notifications, focus and your AI tools within one push of the mouse.

![The open panel on the home page: a white bubble behind the home icon in the row of pages, the playing song with its controls, and this week with two appointments.](docs/images/home.png)

The pictures on this page are drawn by Notch itself from made-up sample data, in its solid dark look, over a plain background. Where Windows can draw it well, the panel is glass that blurs what lies behind it. In the settings you choose between `Automatisch` (Automatic), which picks glass where it can, and `Effen` (Solid).

No account, no telemetry, no ads. The app speaks Dutch and English. It follows the display language of Windows unless you choose one in the settings.

**Light.** Measured on a release build with the test tools, on a hidden desktop, on one PC with Windows 11 and 16 logical processors:

| | Measured |
| --- | --- |
| Processor, hidden | under 0.001% of the PC with the mouse still, 0.02% while it keeps moving |
| Processor, small notch with music | 0.38% of the PC, which is 6% of one processor |
| Memory, hidden | 9 MB after the start, at most 32 MB after every page was opened 1,200 times |
| Memory, open | at most 35 MB |
| Start | 0.13 to 0.16 seconds, without the time Windows takes to load the program |
| First picture after you ask for it | under 40 ms the first time, under 5 ms after that |
| Program | one file of 3.8 MB |

On a PC with fewer processors the shares are larger: with 4 of the same speed, music costs about 1.5%. Capturing the sound for the waveform and what Windows does to put the notch on screen are not in these numbers.

## The pages

- **Home**: shows by itself what there is right now, such as what plays, the week with today's agenda, or a running focus session. Or choose three widgets that always stay in their place.
- **Calendar**: a week strip that unfolds into a month, your own events typed as you would say them ("tomorrow 2:30pm dentist", "elke maandag 9u stand-up"), calendars of an account at iCloud, Fastmail, Nextcloud or another CalDAV server, calendars added by an iCal link, reminders (which you can switch off), and a Join button for Teams, Meet and Zoom.

![The calendar page as a month, with coloured dots on days with events, the agenda of today and a field to type a new event.](docs/images/calendar.png)

- **Media**: artwork, scrubbing, the controls the player offers, volume, several players side by side, a waveform of the real sound and a small live picture of a video window.

![The media page: artwork, title, waveform, progress bar, playback buttons, a list of players and the volume.](docs/images/media.png)

- **Tray**: a shelf for files. Drag a file to the top edge to keep it, convert it or send it to your phone, and drag it out again into any program.
  - Convert makes a new file beside the original: pictures, sound, video, PDF (merge, split, to pictures), office documents to PDF, PDF to Word, and ZIP.
  - To your phone shows a QR code. The phone downloads the files over your own network and can send files back, which arrive in Downloads.

![The tray page: files with thumbnails, two of them selected, with buttons to convert them or send them to a phone.](docs/images/tray.png)

- **Clipboard**: what you copied (text, links, code, colours, pictures, files), searchable, with pinning and pasting as plain text. With its page switched off nothing is recorded.

![The clipboard page: a search field, three copied items with numbers, and a preview of the first with a button to show it on a map.](docs/images/clipboard.png)

- **Notes**: type at once, saved as you go, with checklists, search and pinning. Dropped text becomes a note.
- **Calls**: which app is in a call and for how long, a mute button for the microphone, and a camera mirror that only starts when you ask.
- **Notifications**: what Windows receives, grouped by app, with muting per app and a mode that hides the content. Muting and holding count inside Notch only: Windows still shows its own pop-ups.
- **AI**: the sessions of your AI tools, the ones waiting for you first, and their questions with equally weighted answers.

![The AI page with a question from a Claude Code session and three answer buttons of the same size.](docs/images/ai-question.png)

- **Widgets**: small cards made by you or your AI. Weather, countdown, checklist, GitHub stars and system health come with Notch. Any widget can be removed; its file moves to `widgets\trash`, and your AI cannot bring it back under the same name while it is there.
- **Mail**: the newest messages of your inbox, unread first, and the chosen one as plain text. Gmail, iCloud, Fastmail and other mail servers over IMAP. Reading only: Notch sends, moves and deletes nothing, and marks a message as read only when you press the button.
- **Focus and system**: focus sessions with a progress ring, held notifications and a gentle nudge for distracting apps; a timer, volume, brightness, battery and an app launcher.

**What comes by itself.** The small notch only shows up unasked for a reminder, a question of an AI tool, a finished download, or a nudge during a focus session. It stays for a few seconds, never takes the keyboard and stays away in full screen; during a focus session only the nudge shows. What you wave away three times in a row stays away. Bring the notch up yourself and it offers what fits the app you work in: a small screen for a video, a PDF of the open document, converting the selected files, or the microphone and the mirror for a meeting.

A page only has an icon in the row when it has something to show: no AI page without a linked tool, no tray without files, no mail without an account. Home, calendar, notes and focus are always there. One switch in the settings brings all of them back, and there you also choose which pages take part and in which order.

The panel opens where you left it, also after a restart. When that page has nothing to show any more, it opens on the first one. If you would rather always start on the same page, switch this off in the settings and pick one.

One bubble follows the mouse along the icons. It is white (black in the light look), or a colour you pick, or glass. At the right end of the row a gear opens the settings, and a pin keeps the small notch on screen.

The notch, the panel and the settings window are light or dark together. They follow what Windows uses for apps, as it changes, or you choose light or dark yourself. A contrast theme goes before either.

## Opening and using it

The panel stays out of sight until you want it. Full-screen programs suppress it. The pin at the top right of the panel keeps the small notch always on screen.

It hangs from the top of your main screen. Animations, contrast themes, text size, the 12 or 24 hour clock, the order of day and month, and the temperature unit of the weather widget follow Windows. The panel itself does not grow with the text size: what you read follows it all the way, names and labels stop earlier.

**Pointer**

- Push the mouse against the top centre of the screen. Only touching the edge does nothing; resting there for about a second also works, and much shorter while you drag a file.
- A small notch appears. Rest on it or click it to open the panel. Move away and it closes.
- Drag the notch upwards to tuck it away.
- On the small notch: swipe sideways to change track, scroll to change the volume, middle-click to mute.
- On the open panel: swipe sideways to change page.
- The tray icon opens the panel, hides or shows it, opens the settings and quits. When there is a newer version it has an entry for that too.

**Shortcuts**, both of which you can change or switch off:

| Keys | Does |
| --- | --- |
| `Ctrl+Alt+N` | Hides the panel, or brings it back |
| `Ctrl+Alt+V` | Opens the clipboard |

To Windows, `Ctrl+Alt` is the same as AltGr. A shortcut can therefore take a character away from your keyboard; the settings warn you when it does.

**Keyboard**, in the open panel: `Tab` moves between controls, `Left` and `Right` change page, `Ctrl+Tab` does so from anywhere, `Escape` closes. On the clipboard page, type to search, `Enter` pastes the chosen result, `1` to `9` paste directly while the search is empty, `Shift` pastes plain text and `Delete` removes. Controls are described to screen readers.

**Touch**: a finger or a pen does what the main mouse button does, so dragging with it swipes too. There are no gestures for more than one finger on a touchscreen. A two-finger swipe on a touchpad counts as a swipe or scroll.

## Privacy

What is kept is in `%LOCALAPPDATA%\Notch`:

- your settings;
- notes as text files, and deleted notes until you remove them for good;
- your own events, and calendar links encrypted for your Windows account;
- mail accounts, with their passwords encrypted for your Windows account. Removing an account removes both;
- for each calendar account its server, your name there and the names of its calendars, with the app password encrypted for your Windows account;
- the last copy received of each calendar you added by a link or an account, and the changes that still have to be sent, so they are there while you are offline. This copy is not encrypted;
- the list of files on the shelf (their places, not copies);
- widgets, and a record of what was added to other programs;
- when Notch last looked for a newer version, and what it found;
- the key with which AI tools reach Notch, encrypted for your Windows account;
- if Notch learns which page or format you use per app, only the names, which you can see and reset under Privacy. The offers you waved away are kept the same way, and cleared with it.

Clipboard history, notifications and mail live in memory only and are gone when Notch closes. Switch off the clipboard page or "remember the clipboard" under Privacy and nothing new is recorded. What a program marks as not to be recorded stays out of the history.

To offer a finished download, Notch hears from Windows which files appear in your Downloads folder. Their names are not kept. Turn the switch off and the folder is not followed.

Nothing about you is sent anywhere. Notch makes these connections:

- **GitHub**, over HTTPS, to see whether there is a newer version: at most once a day by itself, or when you press `Nu kijken` (Look now). It sends no account, no key and nothing about you beyond what any request shows a server, which is your IP address and the name and version of the app. A switch under `Over` (About) in the settings turns the daily look off.
- **Calendar links** that you added, over HTTPS.
- **Calendar accounts** that you added, over HTTPS. Your app password goes only to the server of that account; for iCloud also to the numbered server Apple keeps your calendars on. What you add, change or delete in such a calendar goes there too.
- **Mail servers** of the accounts you added, over TLS with a certificate that Windows trusts and never without. Only while the mail page is open and a minute after, unless you let Notch look for new mail in the background. Pictures in a message are never fetched, and links open only when you press them.
- **Widget sources** that you or your AI added, over HTTPS to public addresses, without cookies or credentials. The weather and GitHub widgets ask [Open-Meteo](https://open-meteo.com/) and the GitHub API once you switch them on.
- **To your phone**, only while its code is on screen: a small server on your own network that asks for a long random secret in the address. **This connection is not encrypted**, so others on the same network can look in.

Links and buttons you click open in your browser. The connection your AI tools use to reach Notch stays on the PC, needs a key, and gives them no access to your clipboard, notes, calendar, mail, notifications, files or keystrokes.

## Updates

The settings show your version under `Over` (About). When there is a newer one you read there what is new, the gear in the panel gets a small dot and the menu of the tray icon an extra entry. Nothing else tells you, and nothing installs by itself.

One press on `Installeren en opnieuw starten` (Install and restart) downloads the new version from GitHub, checks it, puts it in the place of the old one and starts it. Your notes and settings are saved first, and starting with Windows and linked AI tools keep working, because the program stays where it was. If the new version does not start, the old one comes back and the settings say so. If Notch may not write in its own folder, such as in `Program Files`, it says so and opens the release page for you.

**The program is not signed with a certificate.** Notch checks that what it downloads is exactly the file GitHub offers for that version. That does not prove who made it, and Windows can warn you the first time you start a copy that you downloaded yourself.

## Requirements

- Windows 10 22H2 or Windows 11, 64-bit.
- No administrator rights and no installer.
- Optional: Microsoft Office or LibreOffice to turn office documents into PDF. Microsoft Word or LibreOffice turns a PDF into a Word document.

## Building from source

Released versions are on the [releases page](https://github.com/ntnthefirst/notch/releases): one `notch.exe`, without an installer. Put it in a folder of your own, so that it can update itself.

To build it yourself you need [rustup](https://rustup.rs/). The project pins the GNU toolchain (`stable-x86_64-pc-windows-gnu`, in `rust-toolchain.toml`), so neither Visual Studio nor the Windows SDK is needed.

```powershell
powershell -NoProfile -File scripts/low.ps1 build --release
```

The program is then `target\release\notch.exe`. The scripts run cargo at low priority and put the linker tools of the toolchain on the path.

`scripts/check.ps1` runs everything a change has to pass: formatting, lints, tests and the release build.

Work happens on `dev`. A release needs a higher version in `Cargo.toml` and an entry for it in [CHANGELOG.md](CHANGELOG.md); `scripts/release.ps1` says whether there is something to release. With `-Publish` it builds the program and puts it on GitHub, which is for the build machine to do.

The `dev` feature holds the test and drawing tools and is never part of a release build. It runs the app against stand-ins in a folder of its own, and draws every page to PNG files without a window:

```powershell
powershell -NoProfile -File scripts/low.ps1 run --features dev -- --render target/scenes
powershell -NoProfile -File scripts/pictures.ps1
```

The second command makes the pictures on this page again. Checks that only mean something on a real screen are listed in [docs/manual-checks.md](docs/manual-checks.md).

## What Windows does not allow

- Notifications are read while their page is open, up to 3 seconds late, and during a focus session. Each time the panel opens Notch also looks once whether there is one, to decide whether the page shows. The small notch does not announce them.
- The Explorer entries sit under "Show more options" on Windows 11.
- A screen shared from an ordinary window is not noticed, so the panel can still appear.
- Glass does not bend what lies behind it, and Windows 10 has no glass.
- Notch cannot switch the sound output; it opens the Windows setting instead.
- It cannot see whether you muted yourself inside Teams, Zoom or Meet.
- Calendars added by a link can only be read, so Google and Outlook too. In an account, events that repeat can only be read.
- Mail of Outlook.com and Microsoft 365 cannot be read yet: Microsoft takes no passwords from mail programs, only a sign-in of its own.

More, with the reasons: [docs/limits.md](docs/limits.md).

## Linking AI tools

Notch can be linked to Claude Code, the Claude desktop app and Codex, each with its own switch in the settings. Nothing changes until you flip it.

| Tool | What is added | Where |
| --- | --- | --- |
| Claude Code | An MCP server at an address, and hooks that report the state of a session | `.claude.json` and `.claude\settings.json` in your user folder |
| Claude desktop app | An MCP server that is started as a program | `Claude\claude_desktop_config.json` in `%APPDATA%` |
| Codex | An MCP server at an address, and a notify line | `.codex\config.toml` in your user folder |

The file is copied aside first. Everything Notch did not add stays as it is, and unlinking removes what was added, unless you changed it yourself.

Claude Code and Codex talk to Notch at `http://127.0.0.1:47600/mcp`, or at the next free port, and have to send a random key with every request. Only programs on this PC can reach that address. Notch listens there only while a tool is linked to it or while you switch on **Connection** in the settings under AI. There you can also copy the address, a ready command or JSON for other tools, and make a new key; linked tools then have to be linked again. The key is readable in the settings of each tool you link, and in the copies made beside those files. The settings file of the Claude desktop app can only start programs, so that app keeps using `notch.exe --mcp`. Links from before this address existed keep working.

Through the MCP server a tool can send a notice, set its status, ask you a question, and add or remove its own widgets. No answer is never treated as consent. Usage limits of these tools are not shown, because they offer no documented way to read them.

Two other switches change something outside Notch, and are also off until you flip them: starting with Windows, and the entries in the Explorer menu.

## Widgets

A widget is one JSON file: data, never code. Its buttons can only open an `https` link or report an action. See [docs/widgets.md](docs/widgets.md) and the [schema](docs/widget.schema.json).

## Licence and third parties

MIT, see [LICENSE](LICENSE). Services, marks and their terms are listed in [THIRD_PARTY.md](THIRD_PARTY.md). Product names belong to their owners; Notch is not affiliated with or endorsed by them.
