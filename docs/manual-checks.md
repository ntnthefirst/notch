# Manual checks

Notch is built and tested without showing anything: unit tests, scenes
drawn to images in memory, and windows on a hidden desktop. What is listed
here is the rest: checks that only mean something on the real, visible
desktop. A person does them, in one short session that was agreed on
beforehand. Nothing in this file is ever started by a script or a test.

Every check gives the exact steps, what will appear on screen and for how
long, and what counts as a pass. Its status is one of:

- `unverified`: nobody has done it yet on a visible desktop.
- `passed` or `failed`: with the date, the Windows version and the display
  scaling it was done on.

Run the commands in PowerShell, in the project folder. A check that needs a
dev build says so; make one with:

```powershell
powershell -NoProfile -File scripts/low.ps1 build --features dev
```

New checks go at the end of the section they belong to. A change that could
break a check that passed sets it back to `unverified`.

## The short session

One path through the real app on your own PC, at most 20 minutes, from the
first start to quitting and removing it. It covers what tests cannot prove.
Each step names the longer check, which you can do another time.

- Status: passed, all 15 steps, on 2027-01-01, Windows 11 26H2 (build 26300),
  at 100% scaling. The longer checks keep their own status.

**What appears.** The window of the first run, once. The notch and the panel
at the top edge, an icon in the tray, and the windows you open yourself.
There is no sound of its own.

**What of yours can change.** Notch writes to `%LOCALAPPDATA%\Notch`. Your
clipboard holds what you copy, the volume changes when you scroll in step 7,
and step 10 writes a new file beside a copy you made. Notch changes no
setting of Windows or of another program unless you flip one of its
switches; step 13 has you change the scaling yourself. Leave every switch
in the settings and on the AI page as it is. This path does not touch Claude,
Codex or the menu of Explorer, starts no call and sends nothing.

**How to stop at once.** Right-click the Notch icon in the tray and choose
`Afsluiten`. If that does not work, end `notch.exe` in Task Manager. Then
nothing of Notch is left running.

**Before you begin** (not part of the 20 minutes). Build with
`powershell -NoProfile -File scripts/low.ps1 build --release`. Have a music
player ready with the volume low, Notepad, and copies of two photos in
`Documents\notch-check`. If `%LOCALAPPDATA%\Notch` already exists, rename it,
so that the first run shows.

1. **First start.** Run `target\release\notch.exe`. Press `Volgende` twice,
   leaving `Starten met Windows?` off, then `Klaar`. Expected: three screens,
   then the window closes and the tray shows the Notch icon. Longer: `The
   window behaves as a window of Windows`.
2. **The top edge.** Move the pointer quickly along the top edge, then push
   against its middle and stay. Move away. Expected: nothing while passing;
   the notch comes out, grows into the panel and leaves again. Longer: `A
   push against the top edge brings the notch out, a touch does not`.
3. **Out of the way.** Type in Notepad and meanwhile open the panel, then
   click in Notepad just below it. Expected: every letter lands in Notepad and
   the click too; Notch has no taskbar button. Longer: `What lies beside the
   shell stays usable, and the keyboard stays put`.
4. **Full screen.** Make a video full-screen and push against the top edge.
   Press Esc. Expected: nothing shows over the video, and afterwards the
   notch comes out again. Longer: `The panel stays out of the way of
   full-screen`.
5. **Glass.** Show your wallpaper and open the panel. Expected: a dark blur of
   what lies behind it, easy to read, with nothing sticking out beside the
   corners. A solid panel is right where Windows cannot do glass; the settings
   say why under `Weergave`. Longer: `The blur is there and stays inside the
   panel`.
6. **Smooth.** Open and close the panel ten times, then swipe through the
   pages with two fingers or by dragging beside the buttons. Expected: even
   movement without a jump or a flash. Longer: `Glass is smooth` and `Swipes
   and the wheel on the open panel`.
7. **Music.** Play a track. On the small notch swipe sideways, turn the wheel,
   and click twice with the middle button. Open the page `Media` and pause.
   Expected: artwork and a moving waveform, the next track, the volume, mute
   and unmute. Set the volume back. Longer: `Swiping, scrolling and clicking
   on the small notch`.
8. **Copy and paste.** In Notepad copy two different lines. Put the cursor on
   an empty line, press Ctrl+Alt+V and Enter; then again with the key 2.
   Expected: the newest line, then the older one, pasted where you were typing.
   Longer: `An item from the history is pasted into the app you were in`.
9. **Files in and out.** Drag a photo from `notch-check` to the top edge and
   let go on `Bewaren`. Then drag it from the page `Bestanden` into another
   folder. Expected: it shows with its own picture, the folder gets a copy and
   the original stays. Longer: `Files dragged from Explorer land on each
   target`.
10. **Convert.** Choose that photo, press `Omzetten` and choose `PNG` (`JPG`
    for a PNG). Press `Toon in map`. Expected: a new file beside the original,
    which is unchanged. Longer: `Photos from a phone stay upright and keep
    their colours`.
11. **A note.** Open the page `Notities`, type `- melk`, Enter, `brood`, and
    close the panel at once. Open it again. Expected: two lines with boxes,
    all of it still there. Longer: `Writing, ticking and leaving`.
12. **A reminder.** On the page `Agenda` type the time two minutes from now,
    such as `14u32 test`, and press Enter. Click the event, set `Herinnering`
    to `Bij start`, and type on in Notepad. Expected: the small notch comes by
    itself and takes no key; press `Gezien`. Delete the event. Longer: `A
    reminder shows on the small notch`.
13. **Screens.** If you have a second screen or can change the scaling, do so
    and bring the notch out; then put it back. Expected: in the top middle of
    the main screen, sharp, without a restart. Longer: `The panel sits right
    on every screen layout`.
14. **Sleep and wake.** Put the PC to sleep for a minute and wake it. Push
    against the top edge and press Ctrl+Alt+N twice. Expected: the panel
    works as before, with your note, and the icon is still there once. Longer:
    `A reminder shows on the small notch` and `A real focus session and
    timer`.
15. **Quit and remove.** Choose `Afsluiten` from the tray icon. There is no
    uninstaller: delete `target\release\notch.exe` and, unless you want to
    keep your note, `%LOCALAPPDATA%\Notch`. Then run these.
    ```powershell
    Get-Process notch -ErrorAction SilentlyContinue
    Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    reg query 'HKCU\Software\Classes\*\shell'
    Get-ChildItem $env:TEMP -Filter 'notch-*'
    ```
    Expected: the icon is gone at once, no process, no value `Notch`, no key
    that starts with `Notch.` (an error that the key is not found is fine) and
    no folder. Your converted file stays, because it is yours. If you renamed
    a data folder before you began, rename it back. Longer:
    `Starting with Windows follows the switch and nothing else` and `The
    switch adds three entries and takes away exactly those`.

## Test system

### The background tests stay out of sight

- Status: unverified
- Appears: nothing. Takes about a minute.
- Steps:
  1. Open a text editor and keep typing in it during the next step.
  2. In a second window, run
     `powershell -NoProfile -File scripts/low.ps1 test --features dev`.
- Pass: the tests end with `test result: ok` for every group. While they
  ran, no window, console, dialog or taskbar button appeared, nothing
  flickered, no sound played, and every key you typed arrived in the
  editor.

### A test profile refuses to start on the visible desktop

- Status: unverified
- Needs: a dev build.
- Appears: nothing. Takes a few seconds.
- Steps:
  1. Run:
     ```powershell
     New-Item -ItemType Directory -Force target\manual | Out-Null
     $run = Start-Process target\debug\notch.exe -Wait -PassThru `
         -ArgumentList '--test-profile', 'target\manual\profile' `
         -RedirectStandardError target\manual\refusal.txt
     $run.ExitCode
     Get-Content target\manual\refusal.txt
     ```
- Pass: the exit code is `3`, the file holds one line that starts with
  `A test profile only runs on a hidden test desktop`, and nothing appeared
  on screen.
- Why by hand: the automated test checks the same refusal on a second
  hidden desktop, so that it can never show anything. Only this check runs
  it on the desktop that is really visible.

### The shell looks right on a real display

- Status: unverified
- Needs: a dev build.
- Appears: only the image viewer you open yourself, for as long as you keep
  it open. The render command itself shows nothing.
- Steps:
  1. Run
     `powershell -NoProfile -File scripts/low.ps1 run --features dev -- --render target/scenes`.
  2. In `target\scenes`, open `shell-small` and `shell-open` in the file
     that matches the scaling of your display (`@100`, `@150` or `@200`),
     in an image viewer set to actual size, not fitted to the window.
- Pass: the top of the black shape is one straight line along the top of
  the image. The shoulders flow out of that line in a smooth concave
  curve, without a step or a spike where they start. The lower corners are
  round without a kink or a flat spot. Straight edges are sharp, not grey.
  The left and right half are mirror images. The open panel looks like the
  small notch, grown.
- Why by hand: the same images are judged in the background, but not on
  your display at your scaling, by your eyes.

## Panel window

Every check here runs the test panel on the visible desktop. Start it with
the command below and close it afterwards with `taskkill /PID $run.Id`. It
shows a black shape at the top centre of the main screen, only while a
check asks for it, with the pages on it. A test profile talks to stand-ins:
no player, no calendar and no clipboard of yours is behind them.

A new test profile also opens the window of the first run, with three
screens. Press `Overslaan` on each, or close it, before you begin. It does
not come back for the same folder.

```powershell
$run = Start-Process target\debug\notch.exe -PassThru `
    -ArgumentList '--test-profile', 'target\manual\profile', '--allow-visible'
```

### A push against the top edge brings the notch out, a touch does not

- Status: unverified
- Needs: a dev build, and the test panel running as described above.
- Appears: the small black notch, about 5 cm wide, at the top centre of
  the main screen, for as long as the pointer stays near it.
- Steps:
  1. Move the pointer along the top edge of the screen, through the middle,
     without stopping. Do the same a few times, also quickly.
  2. Move the pointer to the middle of the top edge and keep pushing the
     mouse upwards for a moment.
  3. Move the pointer away and wait two seconds.
  4. Move the pointer to the middle of the top edge, let go of the mouse
     and wait two seconds.
  5. Move the pointer away, wait, then click a browser tab or a title bar
     button that lies under the middle of the top edge.
- Pass: nothing shows in step 1. In step 2 the notch slides out at once;
  it may go on to open, which the next check looks at. In step 3
  everything slides back in. In step 4 it comes out after about a
  second. In step 5 the click reaches the tab or button and no notch
  appears while the pointer stays there.
- Why by hand: the push is read from the mouse itself, which a test may
  not move.

### The panel opens under the pointer and leaves after it

- Status: unverified
- Needs: a dev build, and the test panel running as described above.
- Appears: the notch, growing into a black panel about 19 cm wide and
  5.5 cm high, until the pointer has been away from it for a second or two.
- Steps:
  1. Bring the notch out with a push and keep the pointer on it.
  2. Move the pointer around inside the open panel, then out of it and
     back in within a quarter of a second.
  3. Move the pointer well away and watch.
  4. Bring the notch out again and click it at once.
- Pass: in step 1 the notch grows into the panel after a short rest, with
  a soft landing and no jump. In step 2 it stays open. In step 3 it shrinks
  to the notch, and a little later the notch slides away. In step 4 the
  click opens it without waiting. The movement is smooth throughout, and
  the edges of the shape are sharp at rest.
- Why by hand: smoothness on a real display cannot be read from a hidden
  desktop.

### The notch comes at once and leaves every time

- Status: unverified
- Needs: Notch in normal use, and no pointer near the top edge.
- Appears: the small notch, twenty times.
- Steps:
  1. Quit Notch from its tray icon and start `target\release\notch.exe`.
     Press Ctrl+Alt+N as soon as the tray icon is there.
  2. Press Ctrl+Alt+N forty times, with about a second in between.
- Pass:
  - Step 1: the icon is there within a blink, and so is the notch.
  - Step 2: the notch comes out and slides away in turn. After the last
    time nothing of it is left along the top edge, not even a thin line,
    and Task Manager shows Notch at 0% CPU.
- Why by hand: on a hidden desktop the start is timed without loading the
  program, and nobody sees what is left on screen.

### What lies beside the shell stays usable, and the keyboard stays put

- Status: unverified
- Needs: a dev build, the test panel running as described above, a text
  editor with some text, maximised on the main screen, and a browser with a
  few tabs.
- Appears: the notch and the open panel, as in the checks above.
- Steps:
  1. Type in the editor. While typing, bring the notch out with the mouse
     and let the panel open.
  2. With the panel open, click the editor right next to the panel, and
     right below it.
  3. With only the notch out, select text in the editor and drag the
     selection across the screen just below the notch.
  4. Press Alt+Tab, then Win+Tab, and look at the taskbar.
  5. Maximise the browser. Drag it by its title bar up to the top edge and
     let go, so that it is maximised again.
  6. Click a browser tab that lies under the middle of the top edge, in its
     topmost row of pixels. Then press the button there, hold it for a
     second and let go.
  7. Drag a browser tab sideways along the top edge, through the middle.
- Pass: the typing never stops landing in the editor. The clicks in step 2
  place the text cursor in the editor. The drag in step 3 is not held up.
  The panel is not in the Alt+Tab list and has no taskbar button. In step 5
  the panel does not come out sooner than it does for a pointer that rests
  on the edge, and the browser is maximised as usual. In step 6 the tab is
  selected, both times. In step 7 the tab moves as it does without Notch.
- Why by hand: which window has the keyboard on the real desktop may not be
  touched by a test, and a real drag takes hold of the mouse.

### Dragging the notch up puts it away, a second start brings it back

- Status: unverified
- Needs: a dev build, and the test panel running as described above.
- Appears: the notch, until it is dragged away, and again after step 3.
- Steps:
  1. Bring the notch out, press the mouse button on it and drag upwards.
  2. Push against the top edge again and wait there for two seconds.
  3. Start the app a second time with the same command as above, but with
     `-Wait` in place of `-PassThru` and without `$run =`.
- Pass: in step 1 the notch slides away. In step 2 nothing comes out. The
  command in step 3 returns within a second or two, and the notch of the
  first panel slides out by itself.
- Why by hand: a drag with the real mouse.

### The panel sits right on every screen layout

- Status: unverified
- Needs: a dev build, and the test panel running as described above. A
  second monitor for step 3, if there is one.
- Appears: the notch, each time it is brought out.
- Steps:
  1. Bring the notch out and check that it hangs exactly in the middle of
     the top edge of the main screen, with nothing cut off.
  2. In Settings, System, Display, change the scaling of the main screen to
     another value and bring the notch out again. Change it back.
  3. Make the other monitor the main one, or arrange it to the left of or
     above this one, and bring the notch out on the main screen.
  4. If the taskbar can be put at the top on this PC, do so and bring the
     notch out.
- Pass: after every change the notch is in the top middle of the main
  screen at the right size, without restarting the app. With a taskbar at
  the top it hangs below the taskbar.
- Why by hand: real monitors and real scaling.

### Hidden and idle it uses next to nothing

- Status: unverified
- Needs: a dev build, the test panel running as described above, and Task
  Manager open on the Details tab with the columns CPU and Memory (private
  working set).
- Appears: nothing but Task Manager.
- Steps:
  1. Leave the mouse alone for a minute and watch the row of `notch.exe`.
  2. Move the mouse around the screen for a minute, away from the top
     edge, and watch again.
- Pass: the CPU column stays at `00` in both steps, and the memory stays
  well under 40 MB.
- Why by hand: the hidden desktop gets no real mouse, so the cost of a
  mouse in use was measured there with a made-up cursor only.

### Swipes and the wheel on the open panel

- Status: unverified
- Needs: Notch in normal use, a touchpad, and a mouse with a wheel that
  tilts if there is one.
- Appears: the open panel.
- Steps:
  1. On the open panel, swipe sideways with two fingers: slowly halfway and
     back, then on to the next page. Swipe once, fast.
  2. Tilt the wheel left and right on the open panel.
  3. Press beside every button, drag sideways with the button down, let go.
- Pass: in step 1 the page follows the fingers, falls back when let go
  before halfway, and a fast swipe turns exactly one page. In step 2 each
  tilt turns one page. In step 3 the page follows the pointer one to one,
  gives a little at the first and last page, and one swipe is one page.
- Why by hand: real touchpad and wheel input. The small notch is in `Home
  and the small notch`.

### The bubble flows along the page icons

- Status: unverified
- Appears: the panel.
- Steps:
  1. Open the panel and move the pointer slowly along the page icons, then
     quickly from one end to the other and back.
  2. Press on an icon, hold, and let go. Move the pointer out of the row.
  3. Close the panel. Open it with the pointer already where the last
     icon comes.
  4. Turn off "Animation effects" in Windows and do step 1 again.
  5. Pick another colour for the bubble under Appearance in the settings,
     and then glass. Open the panel after each.
- Pass:
  - Steps 1 and 2: one white bubble follows the pointer without a
    jump, stretches while it goes fast and settles softly. It gets a
    little smaller while you hold, and goes back to the open page once
    the pointer has left.
  - Step 3: the bubble does not fly in from the other side.
  - Step 4: the bubble is at the icon at once.
  - Step 5: it has the colour you picked, and the icon on it is easy to
    see all along the way.

### The pin keeps the small notch, and the settings open beside it

- Status: unverified
- Appears: the panel, the small notch and the settings window.
- Steps:
  1. Open the panel and press the pin at the top right. Move the pointer
     away.
  2. Play a video full screen, and leave full screen again.
  3. Open the panel, press the gear, and look at "Always visible" in the
     settings window. Close that window.
  4. Open the panel, press the pin again and move the pointer away.
- Pass:
  - Step 1: the panel stays open when you press and the pin is filled.
    Afterwards the small notch stays on screen.
  - Step 2: the notch is gone during full screen and is back after it.
  - Step 3: the panel closes, and the settings window comes in front with
    the keyboard and shows that the notch always stays.
  - Step 4: the notch goes away as it did before.

### A finger does what the mouse does

- Status: unverified
- Needs: a screen that can be touched, or a pen.
- Appears: Notch.
- Steps:
  1. Tap the small notch. Tap a tab, then a button on the page.
  2. Drag a page sideways with a finger, and a list up and down.
  3. Tap outside the panel.
- Pass: everything answers as it does to the mouse, nothing stays lit up
  where the finger was, and a tap outside lets the panel go.
- Why by hand: the tests make up the messages of a touch; whether Windows
  sends them in that order only shows on a real screen.

### Text through an input method

- Status: unverified
- Needs: Notch in normal use, the emoji panel of Windows (Win and the full
  stop), and a Japanese keyboard, which you can add in its settings.
- Appears: the panel on the calendar and notes pages, the settings window,
  and the window of the input method.
- Steps:
  1. Click the field on the calendar page and type a word with an accent
     that takes two keys.
  2. Open the emoji panel and pick one.
  3. With the Japanese keyboard type `nihon`, press Space, pick a word and
     press Enter. Start once more and press Escape.
  4. Do step 3 in a note of several lines.
  5. In the settings, under `Agenda`, type a name in the field `Naam` with
     the input method or with dead keys.
- Pass: the text is in the field once, nothing double. While composing it
  is marked in the field on the panel, the window of the input method stands
  right under the caret, and Escape leaves the field as it was. In step 5
  the text comes out as typed; text being composed is not shown in the
  field until it is done.
- Why by hand: an input method belongs to the real desktop.

### A reminder shows on the small notch

- Status: unverified
- Needs: Notch in normal use, and an event of your own a few minutes from
  now. To make one, open the calendar page, type for example `14u30 test`
  in `Nieuwe afspraak` and press Enter. Click the event and set
  `Herinnering` to `Bij start`.
- Appears: the small notch, by itself, at the time of the reminder.
- Steps:
  1. Go on typing in another window until it comes. Press the button with
     the timer on it (`Over 5 minuten weer`).
  2. Let one come while the PC is asleep, and wake it.
- Pass: in step 1 it comes without taking a single key from you, and returns
  five minutes later. In step 2 it is there soon after waking.
- Why by hand: the keyboard of the real desktop and a sleeping PC. That a
  reminder leaves by itself, waits for full screen and comes back when put
  off is tested on the hidden desktop with a clock that the test sets.

### A contrast theme, the text size and animations off are followed at once

- Status: unverified
- Needs: Notch in normal use, with `De notch` set to `Altijd zichtbaar`
  under `Algemeen` in its settings. This changes three settings of Windows;
  put each back afterwards.
- Appears: the settings of Windows and Notch; the colours of everything
  change for a while.
- Steps:
  1. In Windows Settings, Accessibility, Contrast themes, apply Night sky,
     look at the panel, then apply Desert, look again, and set it back to
     None.
  2. In Accessibility, Text size, set 150 percent, look, and set it back.
  3. In Accessibility, Visual effects, turn Animation effects off, move
     through the pages and scroll a list, and turn them on again.
- Pass: the small notch follows within a second each time, without a
  restart.
  - Step 1: the panel takes the colours of the theme, every control has an
    outline, what is chosen or under the pointer has the highlight colour
    with readable text on it, and nothing is told by colour alone.
  - Step 2: all text is larger, nothing overlaps, and what no longer fits
    ends in an ellipsis.
  - Step 3: states change at once, nothing slides or fades, and a loading
    ring stands still.
- Why by hand: a test never changes a real setting of Windows.

### A page that needs typing borrows the keyboard and gives it back

- Status: unverified
- Needs: the test panel running as described above, and Notepad.
- Appears: Notepad and the panel on the calendar page.
- Steps:
  1. Type a word in Notepad. Rest the pointer on the notch until the panel
     opens, go to the calendar, click its field and type a word there.
  2. Move the pointer away and wait until the panel has gone. Type on
     without clicking anything.
  3. Click the field again, then click in Notepad while the panel is still
     open, and type.
- Pass: in step 1 the second word is in the field and nothing of it in
  Notepad; the panel stays open while you type. In step 2 the text goes on
  in Notepad. In step 3 it goes to Notepad at once, and the panel does not
  take the keyboard back.
- Why by hand: which window has the keyboard on the real desktop may not
  be touched by a test.

## Glass

The panel is glass by itself where Windows allows it. The tests run on a
desktop that Windows does not draw, so they show that the window with the
blur is there, lies right below the panel and lets the mouse through. They
cannot show that a blur is seen at all.

### The blur is there and stays inside the panel

- Status: unverified
- Needs: Windows 11 with transparency effects on, the PC on mains power,
  and a light, a dark and a busy wallpaper.
- Appears: the panel at the top centre of the screen, opening and closing.
- Steps:
  1. Close or minimise everything, so the wallpaper shows. Open the panel
     over the light wallpaper, then over the dark and the busy one.
  2. Over the busy wallpaper, look at the lower corners and the sides.
  3. Open and close the panel ten times and watch its lower edge.
  4. Leave the panel open and drag a window with text along behind it.
  5. Do steps 2 and 3 on a screen at 100 percent and on one at 150 percent.
- Pass:
  - Step 1: the wallpaper shimmers through the lower part, blurred and dark.
    The top of the panel is as black as the edge of the screen, and the
    black runs out without a line or steps.
  - Step 2: nothing blurred or light sticks out beside the round corners, and
    the wallpaper next to the panel is sharp.
  - Step 3: the blur never shows below or beside the panel, not for a single
    frame. Nothing flashes, and nothing stays behind when the panel is gone.
  - Step 4: the blurred picture follows the window at once.
- Why by hand: only Windows makes the blur, and only on a screen.
- If the lower part is dark but sharp, or plain dark, there is no blur. Note
  the version of Windows with it.

### Text reads over any wallpaper

- Status: unverified
- Needs: as above, and a white window such as an empty page in a browser.
- Appears: the panel, over the white window.
- Steps:
  1. Open the panel over the white window and go through all pages.
  2. Look at the grey second lines, placeholders, hairlines, a disabled
     button and the red weekend days.
  3. Hold down a button.
  4. Do steps 1 and 2 over a dark wallpaper, and on a display at another
     scaling if there is one.
- Pass: every text is easy to read. Cards and buttons stand out from the
  panel by a light upper edge. Hairlines and edges are one sharp pixel, text
  is sharp without coloured fringes, and nothing is blurred at 100 percent.
  A button that is held down gets lighter and a little smaller.
- Why by hand: the tests work out the contrast for the lightest backdrop
  there is, but not how it feels.

### Glass is smooth

- Status: unverified
- Needs: as above. A screen of 120 Hz or more when there is one.
- Appears: the panel, opening and closing.
- Steps:
  1. Open and close the panel twenty times, at 100 and at 150 percent, over
     the busy wallpaper.
  2. Play a video in a window behind the panel and open it.
  3. In the settings, under `Weergave`, set `Materiaal` to `Effen` and do
     step 1 again. Set it back to `Automatisch`.
- Pass: the movement is as even as with the solid look, and the video does
  not stutter.
- Why by hand: what the blur costs is spent by Windows, outside Notch.

### Glass gives way and comes back

- Status: unverified
- Needs: as above, a laptop for step 2, and a second PC for step 4.
- Appears: the panel changes from glass to solid and back.
- Steps:
  1. Open the panel. Turn transparency effects off and on again: Windows
     Settings, Personalisation, Colours.
  2. Turn battery saver on and off.
  3. Turn on a contrast theme and turn it off.
  4. Sign in to this PC from another one with Remote Desktop, open the
     panel there, and go back to this PC.
- Pass: every time the panel is solid within a second, without a flash or a
  message, and glass again within a second after.
- Why by hand: tests may not change a setting of Windows.

### Clicks beside a glass panel reach what lies below

- Status: unverified
- Needs: as above, with a browser window at the top of the screen.
- Appears: the panel.
- Steps:
  1. Open the panel over the browser. Click a link right beside the panel
     and one right below it, less than a finger away.
  2. Drag a file from Explorer to the panel, and another one past it to a
     window below.
- Pass: both links work, the panel takes the file, and the window below takes
  the other one. The panel never gets the keyboard or a button in the
  taskbar.
- Why by hand: the tests only ask Windows for its own windows, not for one
  of another program.

## To your phone

### Files go to and from a real phone

- Status: unverified
- Needs: Notch in normal use, and a phone.
- Appears: the first time sharing starts, a Windows Firewall prompt that
  asks whether Notch may be reached from the network. It stays until you
  answer it. After that only the sharing page of Notch, for as long as you
  keep sharing on. On the phone: the page in its browser.
- Steps:
  1. Put the PC and the phone on the same Wi-Fi network, one you trust.
  2. Open the page `Bestanden`, choose one small file and press
     `Naar je telefoon`.
  3. The first time only: the firewall prompt appears. Allow access for
     private networks. If you refuse or close it, the phone cannot reach
     the PC and this check cannot pass; allow Notch afterwards under
     Windows Security, Firewall & network protection, Allow an app through
     firewall.
  4. Point the phone's camera at the code and open the link it reads.
  5. On the phone, look at the page: dark, in Dutch or English after the
     phone's language, with the warning that the connection is not
     encrypted, and the offered file with its size.
  6. Tap the download. Open the file on the phone.
  7. Choose two files to send: a photo, and a video of more than 100 MB.
  8. Send the same photo once more.
  9. Start sending the video again and switch the phone's Wi-Fi off halfway.
     Switch it on again after half a minute.
  10. Leave PC and phone alone for ten minutes, with the phone page open and
      the code on the PC.
  11. Start sharing again and reload the old page on the phone.
  12. Switch the Wi-Fi of the PC off and pull its network cable out. Start
      sharing once more.
- Pass:
  - Step 4: the camera reads the code at once, from a normal distance.
  - Step 6: the file on the phone is the same as on the PC.
  - Step 7: each file shows its progress and ends as sent. Both are in
    your Downloads folder, under their own names and whole. No file
    ending in `.part` is left.
  - Step 8: the photo is there twice, the second as `name (2).jpg`. The
    first is untouched.
  - Step 9: the phone says sending failed. Within half a minute the folder
    holds no new file and no `.part` file.
  - Step 10: sharing stops by itself, and the phone page says that sharing
    has stopped.
  - Step 11: the old page gets no answer, because every session has its own
    link.
  - Step 12: no code appears, and Notch says `Geen wifi of netwerk
    gevonden. Verbind je pc en probeer het opnieuw.`
  - Nothing else appeared on the PC at any point.
- Why by hand: the automated tests run the same server, but only on this
  PC's own loopback address, so that they can never raise the firewall
  prompt, and they talk to it with a plain connection instead of a browser.
  A real phone, its browser, its camera, the Wi-Fi network and the
  firewall are not covered by any of them.

## Calls and notifications

What was learned without showing anything, on Windows 11 build 26300: for
a program without a package, as Notch is, Windows reports notification
access as allowed without a question, and refuses to report changes to
the notifications (error 0x80070490). So Notch asks for the list: every 3
seconds while their page is on screen, every 15 seconds while a focus
session holds them back, once when the panel opens to see whether there is
one, and not at all at any other time (`docs/limits.md`). The checks below are written with that in mind.

### A call in Teams is seen from start to end

- Status: unverified
- Needs: a Teams account, a microphone and a second person or a second
  device in the meeting.
- Appears: Notch with its page `Gesprekken`, and Teams with a meeting, for
  as long as the meeting lasts.
- Steps:
  1. Start Notch. In Teams, start a meeting with "Meet now", microphone on,
     camera off.
  2. Turn the camera on in Teams, wait a few seconds, turn it off again.
  3. Press the button of the microphone on the calls page twice.
  4. Put another window in front and minimise Teams. Press `Naar gesprek`.
  5. Leave the meeting.
- Pass:
  - Step 1: within about a second Notch shows a call in Teams, counting from
    the moment the meeting took the microphone, with the camera off.
  - Step 2: the camera state in Notch follows, on and off.
  - Step 3: the others stop hearing you, and hear you again.
  - Step 4: the Teams window is restored and comes in front.
  - Step 5: the call goes away after the short grace period.
- Why by hand: the tests feed made-up records and windows to the detection.
  A real meeting, the records Windows writes for it, the window Teams opens
  and the real microphone are not covered by any of them.

### A call in Meet is seen in a browser

- Status: unverified
- Needs: a Google account and a microphone.
- Appears: Notch with its calls page, and a browser with a meeting.
- Steps:
  1. In Chrome or Edge, open `meet.google.com`, start a meeting and allow
     the microphone.
  2. Switch to another tab in the same browser window and wait ten
     seconds.
  3. Go back to the meeting and leave it.
- Pass:
  - Step 1: Notch shows a call in Meet.
  - Step 2: the call stays, although the window no longer says Meet.
  - Step 3: the call goes away.
- Why by hand: which title a browser gives a meeting, and how it holds
  the microphone, can only be seen with a real browser.

### Other uses of the microphone are not a call

- Status: unverified
- Appears: Notepad, Sound Recorder and a browser, each for a few seconds.
- Steps:
  1. With no meeting open, press Win+H and dictate a sentence into
     Notepad.
  2. Record a few seconds in Sound Recorder.
  3. In a browser, use voice search on a page that is not a meeting.
  4. Join a Discord voice channel, then close Discord to the tray.
- Pass:
  - Steps 1 to 3: Notch shows no call at any moment.
  - Step 4: Notch shows a call in Discord until the window is closed, and
    none after. That is a known limit, not a fault: a call needs a window
    to show for it, so that a record left behind by a crash is not taken
    for a call.
- Why by hand: needs a real microphone and the real apps.

### Notification access is asked for only after a click

- Status: unverified
- Appears: the notifications page of Notch. Possibly, only after your
  click in step 2, a question from Windows whether Notch may read your
  notifications; it stays until you answer. And the Settings app of
  Windows, which you open yourself in step 3.
- Steps:
  1. Start Notch and open the notifications page. Do not click anything.
  2. Only if the page says that Notch may not read your notifications
     yet: press Toegang geven, and answer yes if Windows asks.
  3. In Windows Settings, under Privacy & security, Notifications, turn
     notification access off. Open the notifications page of Notch again.
  4. Turn notification access on again and open the page once more.
- Pass:
  - Step 1: no question from Windows appears by itself. On a PC like the
    one described above the notifications are simply listed.
  - Step 2: after a yes, the notifications are listed. This path has
    never been run; write down what Windows showed.
  - Step 3: the page shows one sentence saying that reading notifications
    is off, and lists nothing.
  - Step 4: the list is back.
- Why by hand: asking for access can put a system dialog on screen, so no
  test ever does it, and the settings of Windows are never changed by a
  test.

### A WhatsApp or mail notification arrives and can be handled

- Status: unverified
- Needs: WhatsApp Desktop or Outlook, and someone to send a message.
- Appears: the notifications page of Notch, the banner Windows itself
  shows for each message, and the app you click through to.
- Steps:
  1. With WhatsApp not in front, have someone send you a message. Or
     send yourself a mail in Outlook.
  2. Click the message in Notch, or press `Openen`.
  3. Press `App dempen`, receive another message, then press `Weer tonen`.
  4. Press `Inhoud verbergen`, look, then press `Inhoud tonen`.
  5. Press the bin button under the messages of an app, then open the
     notification centre of Windows.
  6. Search the data folder of Notch for a word from one of the messages.
- Pass:
  - Step 1: within about 3 seconds the message is listed under its app,
    newest first, with its title and text.
  - Step 2: that app opens or comes in front.
  - Step 3: the group goes away and the new message is not shown. After
    unmuting, what Windows still holds comes back, without being
    announced as new.
  - Step 4: each app shows a count and no text. The text is back within
    about 3 seconds after turning the mode off.
  - Step 5: the notification is gone from Notch and stays gone, while
    Windows still lists it.
  - Step 6: no file holds the word.
- Why by hand: no test reads a real notification, and opening an app is
  never done in a test.
## Logo and icons

### The program file shows the logo in Explorer

- Status: unverified
- Appears: only the Explorer window you open yourself, for as long as you
  keep it open. The program is not started.
- Steps:
  1. Run `powershell -NoProfile -File scripts/low.ps1 build --release`.
  2. Open the folder `target\release` in Explorer and find `notch.exe`.
  3. Look at it in the views Details, Medium icons and Extra large icons.
  4. Switch Windows between the light and the dark mode for apps
     (Settings, Personalisation, Colours) and look again.
  5. Right-click `notch.exe`, choose Properties, and open the tab Details.
- Pass: in every view the file shows the logo: a dark rounded tile with a
  white line, a small white notch hanging from it and a blue panel behind
  the notch. In Details view the line and the notch are sharp, not grey
  or smeared, and the notch is still told apart from the panel. The tile
  stays visible on the dark background. The tab Details names the product
  Notch with the version from `Cargo.toml` and the copyright of the
  licence, and names no company.
- Why by hand: the tests read the icons and the details back out of the
  program file, but not how Explorer draws them at your scaling.

### The tray shows the mark in the ink of the taskbar

- Status: unverified
- Appears: the panel at the top centre of the screen and its icon in the
  tray, until you close the panel from the menu of that icon.
- Steps:
  1. Start `target\release\notch.exe`.
  2. Find the icon in the tray. If it is under the arrow, drag it out onto
     the taskbar.
  3. In Settings, Personalisation, Colours, set the Windows mode to Light,
     and then back to Dark.
  4. If you have a display at another scaling, move the taskbar to it, or
     change the scaling of this one, and look again.
- Pass: on the dark taskbar the mark is white, on the light one nearly
  black, and it changes within a moment of the switch, without a restart.
  It is one sharp line with the small notch below it and the panel as a
  lighter tone behind. It has the weight of the Windows icons next to it,
  and it is sharp at every scaling, never a blown up small picture.
- Why by hand: there is no tray on the hidden desktop the tests use.

## Media

All checks in this section use Notch in normal use, on the page `Media`. On
the page the picture is on the left, the controls are in the middle, and the
players, the output and the volume are on the right.

These checks play sound and change the volume. Do them with the volume low.

### Spotify and a browser are followed

- Status: unverified
- Needs: Spotify, and a browser with a video site open.
- Appears: Notch, and the two players you open yourself. Music plays.
- Steps:
  1. Start Notch. Play a track in Spotify.
  2. Play a video in the browser while Spotify keeps playing.
  3. Pause the video in the browser.
  4. Pause Spotify as well.
  5. In Notch, click the browser in the list on the right. Then press play
     in Spotify itself.
  6. Click the browser in that list once more.
  7. Skip to the next track in Spotify itself.
  8. Close Spotify.
- Pass:
  - Step 1: within a second Notch shows the title and artist of the track,
    as playing, and its position runs along with Spotify's own.
  - Step 2: Notch shows the video, the one that started last.
  - Step 3: Notch goes back to Spotify, because playing beats paused.
  - Step 4: Notch stays on Spotify, the one that played last, as paused.
    Its position stands still.
  - Step 5: Notch stays on the browser although Spotify plays.
  - Step 6: Notch goes to Spotify.
  - Step 7: title and artist change within a second and the position
    starts again near zero. It never shows the old position under the
    new title.
  - Step 8: Notch goes to the browser. Nothing of Spotify is left.
- Why by hand: the automated tests only list the sessions that happen to
  exist and never start a player. The rules for which session is shown are
  tested without Windows.

### The buttons reach the player

- Status: unverified
- Needs: Spotify playing a playlist, and a browser playing a video.
- Appears: Notch and the two players. Music plays.
- Steps:
  1. With Spotify shown in Notch, press pause, then play.
  2. Press next, then previous.
  3. Drag the timeline to about the middle, hold it there for three
     seconds, then let go.
  4. Start a drag on the timeline and press Escape.
  5. Click shuffle twice, and repeat three times.
  6. Click the browser in the list on the right and look at the buttons.
- Pass:
  - Step 1 and 2: Spotify does what was pressed, and Notch shows the new
    state within a second.
  - Step 3: while you hold, the timeline shows where you are and the music
    plays on undisturbed. On release the music jumps there once, and the
    timeline does not jump back first.
  - Step 4: nothing jumps.
  - Step 5: Spotify's own shuffle and repeat buttons follow.
  - Step 6: buttons the browser does not support, such as shuffle, are not
    offered.
- Why by hand: the automated tests must never send a command to a player.

### The picture belongs to the track

- Status: unverified
- Needs: Spotify playing an album, and a browser tab that plays sound
  without a picture.
- Appears: Notch and the two players. Music plays.
- Steps:
  1. Look at the picture in Notch while Spotify plays.
  2. Skip to a track from another album.
  3. Click the browser in the list on the right.
- Pass:
  - Step 1: the picture is the cover Spotify shows, sharp and not
    stretched.
  - Step 2: the picture changes with the title. The old cover is never
    shown under the new title for longer than a blink.
  - Step 3: no cover of Spotify is left on the browser's track.
- Why by hand: the automated tests read a picture only when a player
  happens to offer one, and never look at it.

### Mute and devices follow Windows

- Status: unverified
- Needs: two outputs, such as speakers and headphones that can be
  unplugged, and a microphone.
- Appears: Notch. In step 4 the sound page of Windows Settings opens and
  stays until you close it. Music plays, and the volume changes.
- Steps:
  1. Press the volume keys of the keyboard with the media page open.
  2. On the page `Gesprekken`, mute the microphone. Look at the input volume
     on the sound page of Windows Settings. Unmute it again.
  3. Switch the output in the quick settings of Windows.
  4. On the media page, click the name of the output, above the volume
     slider.
  5. Unplug the headphones.
- Pass:
  - Step 1: Notch follows the keys at once.
  - Step 2: Windows shows the microphone as muted, then as not muted.
  - Step 3: within a second Notch shows the name of the new output and its
    volume.
  - Step 4: the sound page of Windows Settings opens. Notch changes no
    device itself, because Windows offers apps no documented way to do so.
  - Step 5: within a second Notch shows the output that Windows went on
    with.
- Why by hand: the automated tests work on made-up devices. They never ask
  Windows for the volume or the devices, change one, or open a settings
  page. The wheel and the middle button are in `Home and the small notch`.

### A PC without a microphone or an output says so

- Status: unverified
- Needs: a PC without a microphone, or one whose microphones you can all
  switch off.
- Appears: Notch, and the sound page of Windows Settings that you open
  yourself.
- Steps:
  1. In Windows Settings, under System, Sound, switch off every input. Open
     the page `Gesprekken` of Notch.
  2. Switch off every output as well. Open the page `Media`, and scroll over
     the small notch.
  3. Switch everything on again and look at both pages once more.
- Pass:
  - Step 1: `Microfoon` reads `Niet gevonden` and its button is disabled.
  - Step 2: in place of the volume slider stands `Deze pc heeft niets om
    geluid op af te spelen.`, and scrolling does nothing.
  - Step 3: both work again, without a restart of Notch.
- Why by hand: which answer Windows gives when there is no device is only
  known from its documentation.

### The waveform moves with real sound only

- Status: unverified
- Needs: Task Manager open on the Details tab, with the CPU column shown.
- Appears: Notch. Music plays.
- Steps:
  1. With nothing playing anywhere, look at the waveform for ten seconds
     and at the CPU of `notch.exe`.
  2. Play music with a clear beat.
  3. Pause the music.
  4. Play again, then switch the output in the quick settings of Windows.
  5. Play again and hide the panel. Look at the CPU of `notch.exe`.
- Pass:
  - Step 1: every bar is down and still. The CPU stays at 0.
  - Step 2: the bars move with the music: low bars with the bass, high
    bars with the cymbals, loud and soft passages both visible. Nothing
    flickers.
  - Step 3: the bars come down calmly within about a second and then stay
    still.
  - Step 4: the bars follow the sound on the new output.
  - Step 5: the CPU of `notch.exe` goes back to 0 although music plays.
- Why by hand: no automated test listens to what plays or plays a sound.
  The waveform itself is tested with computed tones.

### The window that plays a video shows live in the panel

- Status: unverified
- Needs: a browser that plays a video without protection in a window that
  is not maximised, and a display at 125 percent or more if there is one.
- Appears: Notch, the browser, and inside the panel a small live picture of
  the browser window. Sound plays.
- Steps:
  1. Open the media page and click the browser in the list on the right.
     Click the button with the small screen, at the top of the controls.
  2. Look at the edges of the picture and at how it moves.
  3. Turn the wheel over the picture, with the pointer on a face or a word.
     Drag the picture to all sides. Click the minus until it is grey.
  4. Click the picture, then use the arrow keys.
  5. Make the browser window smaller while you watch, then minimise it,
     then restore it.
  6. Turn to another page of the panel and back. Then close the panel.
  7. Open the panel again and click the button with the small screen twice.
- Pass:
  - Step 1: the picture lies exactly in its frame, with round corners, and
    shows what is in the browser window without its title bar or a rim.
  - Step 2: it moves as smoothly as the video itself. The keyboard stays
    where it was, and no button appears on the taskbar.
  - Step 3: what is under the pointer stays under it while it zooms. The
    picture follows the hand and stops at the edges of the window. Zoomed
    out, all of the window shows.
  - Step 4: the picture moves and the page does not turn.
  - Step 5: the picture keeps its proportions. Minimised, the frame says
    `Dit venster is geminimaliseerd.` and nothing of the picture is left;
    restored, the picture is back within a second while the video plays.
  - Step 6: the picture is gone before the page or the panel starts to
    move. At no moment does it hang on the screen by itself.
  - Step 7: it comes back and goes away at once.
- Why by hand: Windows draws the picture as a layer of its own that no test
  can see, and the tests never show a window of the user.

### Protected video stays black in the live picture

- Status: unverified
- Needs: a video service that protects its films, such as Netflix, in a
  browser.
- Appears: Notch, the browser, and a live picture that is partly black.
  Sound plays.
- Steps:
  1. Play a film, open the media page, click the browser in the list and
     click the button with the small screen.
- Pass: the page around the film shows and the film itself is black. Beside
  the picture stands `Beveiligde video blijft zwart.`
- Why by hand: it takes an account with such a service.

## Claude Code, Claude and Codex

Everything in this section changes the settings of another program on this
PC, and only because you turn a switch in Notch. The switches are on the
page `AI`; after turning one on, Notch lists what it will add and waits for
`Koppelen`. Before each change Notch puts a copy of the file beside it,
named after the file with `.notch-backup-` and the time behind it. Notch
never removes those copies; delete them yourself once you are sure.

### Linking Claude Code brings a session and a question to Notch

- Status: unverified
- Needs: Claude Code on this PC.
- Appears: the terminal you start Claude Code in, and the Notch panel with
  its page of sessions, for as long as you keep them open.
- Steps:
  1. Close Claude Code, because it writes to its settings while it runs.
     Find the two files in the folder of your user profile: `.claude.json`
     and `.claude\settings.json`.
  2. In Notch, turn the switch for Claude Code on and press `Koppelen`.
  3. Open both files in a text editor.
  4. Start Claude Code in a project folder. Type `/mcp`, then `/hooks`.
  5. Give it a small task, such as: `list the files here`.
  6. Ask: `Use the ask_user tool of notch to ask me whether I want tea or
     coffee.` Answer in Notch.
  7. Ask the same again, with `timeout_seconds` set to 15, and do not
     answer. Ask once more and press `Niet antwoorden`.
  8. Quit Notch. Give Claude Code another small task, then ask it to send
     a notice through notch.
  9. Start Notch again and turn the switch for Claude Code off. Open both
     files again.
- Pass:
  - Step 2: Notch says it is linked. Beside each of the two files is one
    new copy with `.notch-backup-` in its name, the same as the file was.
  - Step 3: `.claude.json` has gained `notch` under `mcpServers`, with
    `"type": "http"`, the address `http://127.0.0.1:47600/mcp` or one with
    a port just above it, and a header `Authorization`. `settings.json` has gained one entry
    under `hooks` for each of `SessionStart`, `UserPromptSubmit`,
    `PreToolUse`, `PostToolUse`, `Notification`, `Stop` and `SessionEnd`,
    after any entries of your own. Nothing else in either file changed and
    nothing moved.
  - Step 4: `/mcp` lists `notch` as connected, with seven tools: `notify`,
    `set_status`, `ask_user`, `set_widget`, `remove_widget`,
    `list_widgets` and `read_events`. `/hooks` lists the seven hooks.
    Notch shows one session with the name of the project folder.
  - Step 5: the session reads as working while Claude Code is busy, as
    waiting for you when it asks for a permission, and as done when it
    stops. No second Notch starts and no window flashes when a hook runs.
    Claude Code feels as fast as without the link.
  - Step 6: the question shows on the small notch with `Bekijk`, and on the
    AI page with both options looking the same, none marked or chosen
    beforehand. Claude Code gets the option you picked.
  - Step 7: after 15 seconds the question is gone from Notch. Claude Code
    is told there was no answer, says so, and does not go on as if you had
    agreed. After `Niet antwoorden` it is told the same.
  - Step 8: Claude Code works as usual. It shows no error about a hook,
    and says that it cannot reach notch.
  - Step 9: Notch says it is unlinked. The `notch` entry and the seven
    hook entries are gone, your own entries are as they were, and each
    file has a second copy beside it.
- Why by hand: the automated tests link and unlink made-up settings files
  in the build folder and talk to the server and the hooks directly. They
  never read the real settings of any program and never start Claude Code.
  Whether Claude Code reads the server from `.claude.json`, starts a hook
  with its arguments instead of through a shell, and hands over what the
  hook process expects, only shows with the real program.

### An entry you changed yourself stays when you unlink

- Status: unverified
- Needs: the same as the check above.
- Appears: the Notch panel, and the text editor you open yourself.
- Steps:
  1. Turn the switch for Claude Code on.
  2. In `.claude.json`, change the `timeout` of `notch` and save.
  3. Turn the switch off. Open the file again.
- Pass: Notch says it is unlinked and that what you changed yourself is
  still there. The `notch` entry with your change is still in
  `.claude.json`; the hooks are gone from `settings.json`.
- Why by hand: the automated tests cover this on made-up files. This is
  the same with a real file that the real program also writes to.

### A new key shuts a linked tool out until it is linked again

- Status: unverified
- Needs: Claude Code on this PC.
- Appears: the settings window of Notch, and the terminal you start Claude
  Code in.
- Steps:
  1. Turn the switch for Claude Code on. Open the settings of Notch, `AI`.
  2. Under `Verbinding`, press `Nieuwe sleutel`, then `Ja, vernieuwen`.
  3. Start Claude Code and type `/mcp`.
  4. Press `Opnieuw koppelen` beside Claude Code. Start Claude Code again
     and type `/mcp`.
  5. Turn the switch `AI-tools laten verbinden` off and look at `/mcp` once
     more. Turn it on and restart Notch and Claude Code.
  6. Turn the switch for Claude Code off.
- Pass:
  - Step 2: the line of Claude Code says that it still has the previous
    address or key.
  - Step 3: `notch` is listed as failed.
  - Step 4: `notch` is connected again.
  - Step 5: while the switch is off, `notch` cannot be reached and the
    settings say so beside Claude Code. Afterwards it is connected without
    linking again.
  - Step 6: `.claude.json` has no `notch` entry any more.
- Why by hand: the automated tests do all of this with a client of their
  own over the same address. How the real program shows a refused key, and
  that it does not start asking for a sign-in, only shows there.

### The ready command and JSON work in another tool

- Status: unverified
- Needs: Claude Code, and another program that takes an MCP server as JSON
  with a `url` and `headers`.
- Appears: the settings window of Notch, a terminal and the other program.
- Steps:
  1. With Claude Code not linked, turn on `AI-tools laten verbinden` in the
     settings of Notch, `AI`.
  2. Press `Opdracht kopiëren`. Open the clipboard page of Notch, and the
     clipboard history of Windows with `Win`+`V`.
  3. Paste the command in a terminal and run it. Start Claude Code and type
     `/mcp`. Undo it with `claude mcp remove --scope user notch`.
  4. Press `JSON kopiëren` and paste it in the settings of the other
     program.
- Pass:
  - Step 2: the command, which holds the key, is in neither history.
  - Step 3: `notch` is connected with its seven tools.
  - Step 4: the program lists the seven tools.
- Why by hand: the tests never touch the real clipboard and never start
  another program.

### Linking the Claude desktop app

- Status: unverified
- Needs: the Claude desktop app, and the switch for it on the AI page.
- Appears: the Claude desktop app you open yourself, and the Notch panel.
- Steps:
  1. Quit the Claude desktop app completely, also from the notification
     area.
  2. In Notch, turn the switch for Claude on.
  3. Open `%APPDATA%\Claude\claude_desktop_config.json` in a text editor.
  4. Start the Claude desktop app and look at its list of connectors or
     tools.
  5. Ask it to send a notice through notch with the title `hello`.
  6. Turn the switch off and open the file again.
- Pass:
  - Step 3: the file has gained `notch` under `mcpServers` and nothing
    else changed. If the file was there before, a copy with
    `.notch-backup-` in its name is beside it.
  - Step 4: `notch` is listed with its seven tools.
  - Step 5: the notice appears in Notch.
  - Step 6: the `notch` entry is gone and the rest is as it was.
- Why by hand: where the desktop app keeps its settings, and whether it
  reads them the way the tests assume, only shows with the real app. The
  app has no hooks, so Notch shows no sessions for it.

### Linking Codex

- Status: unverified
- Needs: Codex on this PC, and the switch for it on the AI page.
- Appears: the terminal you start Codex in, and the Notch panel.
- Steps:
  1. Close Codex. In Notch, turn the switch for Codex on.
  2. Open `.codex\config.toml` in the folder of your user profile.
  3. Start Codex in a project folder and give it a small task.
  4. Ask it to use the `ask_user` tool of notch, and wait a full minute
     before you answer in Notch.
  5. Turn the switch off and open the file again.
- Pass:
  - Step 2: the file has gained two blocks, each between a line that
    starts with `# Added by Notch` and the line `# End of what Notch
    added.`: at the very top a `notify` line, and at the very end the
    table `[mcp_servers.notch]`. Everything between them is untouched. If
    you already had a `notify` line of your own, only the block at the end
    was added and Notch says it linked without session status.
  - Step 3: when Codex finishes its turn, Notch shows the session as done,
    with the name of the project folder.
  - Step 4: Codex is still waiting after the minute and gets your answer.
  - Step 5: both blocks are gone. If Codex wrote nothing to the file in
    between, it is byte for byte what it was before step 1.
- Why by hand: the tests work on made-up files. Whether Codex accepts the
  two blocks, connects to the `url` with the header in `http_headers`, starts the program on `notify` with what the hook process
  expects, and waits as long as `tool_timeout_sec` says, only shows with
  the real program.
## Convert

These checks use Notch in normal use. Drop files on the target `Omzetten`,
or choose files on the page `Bestanden` and press `Omzetten`; the page then
shows what they can become. `Annuleren` stops a conversion. Use copies of
your own files in a folder made for the check, for example
`Documents\notch-check`.

### Photos from a phone stay upright and keep their colours

- Status: unverified
- Appears: the panel with the Convert page, and afterwards the Photos app
  that you open yourself.
- Steps:
  1. Copy three photos from a phone into the folder: one taken upright
     (portrait) as JPG, one taken upright as HEIC, and one screenshot as
     PNG.
  2. Drop the HEIC photo on the Convert page and choose `JPG`.
  3. Drop all three on the page and choose `PDF`.
  4. Open the new JPG in Photos, and the new PDF in your PDF reader.
- Pass:
  - Step 2: a JPG appears beside the HEIC with the same name. If Windows
    has no HEIC codec, the page says `Windows kan deze afbeelding niet
    openen.` and no file appears.
  - Step 4: the JPG and all three pages stand upright, not on their side.
    Colours look the same as in the originals shown next to them. Each
    page has the shape of its picture, without white borders.
  - The three originals are unchanged.
- Why by hand: the tests make their own small pictures with the codecs of
  Windows. They cannot make a HEIC file, and they cannot judge whether
  colours look right on a screen.

### PDFs from other programs survive merging and splitting

- Status: unverified
- Appears: the panel with the Convert page, and your PDF reader when you
  open the results.
- Steps:
  1. Put three PDFs in the folder: one saved from Word or another office
     program, one printed to PDF from a browser, and one from a scanner or
     a bank. Use ones with links, a table of contents or form fields if
     you have them.
  2. Drop all three on the page and choose `Samenvoegen`.
  3. Open `Samengevoegd.pdf` in Edge and, if you have it, in Adobe Reader.
     Leaf through all pages.
  4. Drop `Samengevoegd.pdf` on the page and choose `Splitsen`.
  5. Open the first and the last file in the new folder `Samengevoegd`.
  6. Drop a PDF that asks for a password on the page and choose
     `Splitsen`, then `Pagina's als JPG`.
- Pass:
  - Step 3: every page of the three files is there, in order, and looks
    as in the original: text, fonts, pictures, page size and direction.
    The reader shows no message about repairing or damage.
  - Step 5: each file holds exactly one page and looks as in the
    original. The files are named `Samengevoegd-01.pdf` and so on, with
    as many digits as the last page needs.
  - Step 6: both times the page says `Deze PDF is beveiligd en kan niet
    bewerkt worden.` and no file or folder appears.
  - Known and accepted: bookmarks, the table of contents and fillable
    form fields are not carried over; links to pages that are not in the
    same result do nothing.
- Why by hand: the tests merge and split PDFs they write themselves and
  check the results with the PDF reader of Windows. Files from real
  programs use far more of the format, and the tests cannot make a PDF
  with a real password.

### Pages of a PDF become sharp pictures at any display scaling

- Status: unverified
- Appears: the panel with the Convert page, and the Photos app that you
  open yourself.
- Steps:
  1. Note the scaling under Settings, System, Display (for example 150%).
  2. Drop a PDF of several A4 pages on the page and choose
     `Pagina's als PNG`.
  3. Open the first picture in the new folder, and look at its size under
     File info.
- Pass: there is one picture per page, named after the PDF with the page
  number. Text is sharp when zoomed to 100%. Each picture is about 1240 by
  1754 pixels, give or take two, whatever the scaling in step 1.
- Why by hand: Windows multiplies the size of a drawn page by the display
  scaling. The program measures that factor and takes it out, but the
  tests only ever run at the scaling this PC had.

### A ZIP opens in Explorer and nothing flashes

- Status: unverified
- Appears: the panel with the Convert page, and an Explorer window that
  you open yourself. No console window may appear at any time.
- Steps:
  1. Put these in the folder: a file named `-draft.txt`, a file named
     `@home.txt`, a file with accents such as `café été.txt`, and a
     subfolder with a few files, at least one of them larger than 500 MB.
  2. Select everything, drop it on the page and choose `ZIP`. Watch the
     screen while it runs.
  3. Open the new ZIP in Explorer and extract it to a new folder.
  4. Drop the large file on the page again, choose `ZIP`, and cancel
     halfway.
- Pass:
  - Step 2: progress moves, and no black console window flashes, not even
    for a moment.
  - Step 3: every file is there with its exact name, accents included,
    and the same size as the original.
  - Step 4: the progress stops at once, and the folder holds no new ZIP
    and no file ending in `.part`.
- Why by hand: no test starts the `tar.exe` of Windows. The tests check
  what it is told and that a failure leaves nothing behind; that it makes
  a good ZIP of these names, without a window, shows only here.

### A Word document becomes a PDF and Word never shows

- Status: unverified
- Appears: the panel with the Convert page. Word must never appear: no
  window, no taskbar button, no splash screen, no question.
- Needs: Microsoft Word installed. Close Word first.
- Steps:
  1. Put a `.docx` of a few pages with a picture and a table in a folder.
     Drop it on the page and choose `PDF`. Watch the screen and the
     taskbar while it runs, and the folder in Explorer with hidden files
     shown.
  2. Open the new PDF. Then open Task Manager, tab Details, and look for
     `WINWORD.EXE`. Look in `%TEMP%` for folders whose name starts with
     `notch-`.
  3. Open another document in Word yourself, type a few words without
     saving, and leave Word open. Drop the first `.docx` on the page
     again and choose `PDF`.
  4. Repeat step 1 with a `.docx` that was downloaded from a website or
     saved from an e-mail, and with one that contains macros (`.docm`).
  5. Drop a `.docx` that has a password to open it, and choose `PDF`.
  6. Drop a `.docx` with a picture that is linked instead of embedded,
     from the same folder, and choose `PDF`.
- Pass:
  - Step 1: nothing of Word is ever visible, no file starting with `~$`
    appears beside the original, and the PDF appears there, named after
    it.
  - Step 2: the PDF has every page, picture and table. `WINWORD.EXE` is
    gone from the list within a few seconds, and so is every `notch-`
    folder.
  - Step 3: a second PDF appears, named with `(2)`. Your own Word window
    stays as it was, with your unsaved words, and is still open after.
  - Step 4: the PDFs are made without any bar or question about
    protected view or macros, and no macro runs.
  - Step 5: at once the sentence `Dit bestand is beveiligd met een
    wachtwoord.`, no PDF, no file ending in `.part`, no `WINWORD.EXE`.
  - Step 6: note whether the linked picture is in the PDF. Word opens a
    copy in another folder, so a link to a file next to the original may
    not be found.
- Why by hand: no test may start Office. The tests drive the same code
  against a scripted stand-in, so that Word really stays hidden, opens
  what it is given and quits has only ever been reasoned, never seen.

### An Excel workbook and a PowerPoint deck become PDFs

- Status: unverified
- Appears: the panel with the Convert page. Excel and PowerPoint must
  never appear.
- Needs: Microsoft Excel and PowerPoint installed. Close both first.
- Steps:
  1. Drop an `.xlsx` with two filled sheets on the page and choose `PDF`.
  2. Drop a `.pptx` of a few slides on the page and choose `PDF`.
  3. Check Task Manager, tab Details, for `EXCEL.EXE` and `POWERPNT.EXE`.
  4. Open the `.pptx` of step 2 in PowerPoint yourself and leave it open,
     with an unsaved change. Drop that same file on the page again and
     choose `PDF`.
  5. Select a `.docx`, an `.xlsx` and a `.pptx` together, drop them and
     choose `PDF`.
- Pass:
  - Step 1 and 2: a PDF beside each original, both sheets and every
    slide in it, and nothing of Excel or PowerPoint on screen.
  - Step 3: neither program is still running.
  - Step 4: the PDF is made, without the unsaved change. Your own
    PowerPoint window is still open with your unsaved change, shows no
    extra presentation, and was not closed.
  - Step 5: three PDFs, one beside each original, and afterwards none of
    the three programs is running.
- Why by hand: as above. PowerPoint only ever runs once on a PC, so a
  conversion joins the one you have open; that it leaves your own
  presentation alone can only be seen with a real PowerPoint.

### A PDF becomes a Word document

- Status: unverified
- Appears: the panel with the Convert page. Word must never appear.
- Needs: Microsoft Word 2013 or later. Close Word first.
- Steps:
  1. Drop a PDF of a few pages of text on the page and choose `Word`.
  2. Open the new `.docx` in Word.
- Pass: a `.docx` beside the PDF with its text as text that can be
  edited. While it ran, no message of Word about converting a PDF was
  shown. If the conversion ends after three minutes with `Office is
  bezig of vroeg iets. Probeer het nog eens.`, Word asked that question
  unseen: note it here as a failure.
- Why by hand: no test may start Word, and whether Word keeps its
  question about PDFs to itself differs between versions.

### Office that asks a question is given up and ended

- Status: unverified
- Appears: the panel with the Convert page. Nothing of Office.
- Needs: Microsoft Word installed. Close Word first.
- Steps:
  1. Take an old `.doc` (the format of Word 97 to 2003) with a password
     to open it. Drop it on the page and choose `PDF`.
  2. Wait, at most three minutes, and watch Task Manager, tab Details.
- Pass: either the sentence `Dit bestand is beveiligd met een
  wachtwoord.` comes at once, or after at most three minutes the
  sentence `Office is bezig of vroeg iets. Probeer het nog eens.`. In
  both cases there is no PDF, no file ending in `.part`, and
  `WINWORD.EXE` is gone from Task Manager. The next time you start Word
  yourself it opens normally.
- Why by hand: the watch that ends a hanging Office is tested against a
  stand-in that hangs on purpose. Only a real Word shows whether ending
  it leaves anything behind.

### Documents become PDFs through LibreOffice on a PC without Office

- Status: unverified
- Appears: the panel with the Convert page. No LibreOffice window, no
  start screen, no console window.
- Needs: a PC without Microsoft Office and with LibreOffice installed.
  If LibreOffice is open, leave it open with a document of your own.
- Steps:
  1. Drop a `.docx`, an `.xlsx` and a `.pptx` on the page, one at a
     time, and choose `PDF` for each.
  2. Drop a PDF of text on the page and choose `Word`.
  3. Look in `%TEMP%` for folders whose name starts with `notch-`.
  4. Uninstall LibreOffice, or try on a PC with neither program: drop a
     `.docx` on the page.
- Pass:
  - Step 1: a PDF beside each original. The first one may take ten
    seconds longer. Your own LibreOffice window, if open, is untouched.
  - Step 2: a `.docx` beside the PDF that opens with its text.
  - Step 3: no such folder is left.
  - Step 4: `PDF` is not offered, and the page says `Voor PDF heb je
    Office of LibreOffice nodig.`
- Why by hand: no test may start LibreOffice. The tests check the exact
  command it is given and play its answer; that the real program accepts
  that command and stays hidden has not been seen.

### A video becomes an MP4 that plays, upright and in sync

- Status: unverified
- Appears: the panel with the Convert page, and the player you open the
  results with yourself.
- Steps:
  1. Drop a video of a minute or more on the page, for example a `.mov`
     or `.mkv`, and choose `MP4`.
  2. Play the result to the end, and jump to the middle once.
  3. Drop a video that was filmed with a phone held upright and choose
     `MP4`. Play the result.
  4. Drop the first video again and choose `Geluid als MP3`.
- Pass:
  - Step 1: progress moves steadily to the end; the new `.mp4` is beside
    the original.
  - Step 2: picture and sound stay together, also after the jump, and
    the length equals that of the original.
  - Step 3: the result stands upright in the player and in the
    thumbnail of Explorer, not on its side and not stretched.
  - Step 4: an `.mp3` with the sound of the whole video.
- Why by hand: the tests convert clips of one second that are written by
  the tests themselves and read the result back with Windows. They never
  play anything, and a video from a real phone or camera was never tried.

### A song changes format and keeps its length

- Status: unverified
- Appears: the panel with the Convert page, and the player you open the
  results with yourself.
- Steps:
  1. Drop a song of a few minutes on the page, for example an `.mp3`,
     and convert it once to each of `M4A`, `WAV` and `FLAC`.
  2. Play each result for a moment, and look at its length in the
     player.
- Pass: every result plays, sounds like the original and shows the same
  length to the second, the FLAC included. `MP3` itself was not offered
  for an `.mp3`.
- Why by hand: the tests check format and length of half a second of
  generated sound. They cannot hear it, and Windows does not report the
  length of a FLAC it wrote; whether a player shows it is unseen.

### Cancelling halfway leaves nothing behind

- Status: unverified
- Appears: the panel with the Convert page.
- Steps:
  1. Drop a long video on the page, choose `MP4`, and cancel when the
     progress is about halfway.
  2. Drop a large Word document or a deck of many slides on the page,
     choose `PDF`, and cancel right away.
  3. Check the folders, and Task Manager, tab Details.
- Pass: both stop within a few seconds. The folders hold no new file and
  no file ending in `.part`. After at most a minute no `WINWORD.EXE` or
  `POWERPNT.EXE` that you did not start yourself is running, and
  Word starts normally afterwards, without offering to recover anything.
- Why by hand: cancelling is tested against generated clips and a
  stand-in for Office. How a real Office takes being stopped halfway,
  and whether it complains the next time it starts, was never seen.

### Notch still closes after a PDF and a video were converted

- Status: unverified
- Appears: the panel with the Convert page.
- Needs: best tried on a PC with a graphics card of AMD or NVIDIA.
- Steps:
  1. Drop a PDF on the page and choose `Pagina's als PNG`, so its pages are
     drawn.
  2. Drop a short video on the page and choose `MP4`.
  3. Quit Notch from its menu. Open Task Manager, tab Details, and look
     for `notch.exe`. Then start Notch again.
- Pass: `notch.exe` is gone within a few seconds and Notch starts again
  normally.
- Fail: a `notch.exe` that stays in the list and cannot be ended there.
  Only a restart of the PC removes it. Note the graphics cards.
- Why by hand: a test program that had drawn a PDF, and had also drawn
  with Direct2D or converted sound or video, often crashed or hung inside
  the graphics driver when it ended, after all its work was done. Notch
  now ends without letting that driver clean up. In a test program that
  had converted sound and video this helped in 12 of 12 runs, but the
  real program was never seen to close after a conversion.

## The shelf

These checks use Notch in normal use, on the page `Bestanden`. The page, the
app behind it and the parts under them (reading a drop, the three targets,
the data that is dragged out, the thumbnails) are tested without a real drag
and without a window on screen, because a real drag takes hold of the mouse.

### Files dragged from Explorer land on each target

- Status: unverified
- Needs: an Explorer window with a few files you can miss (copies of a
  photo, a PDF and a text file), and a line of text selected in a browser or
  in Notepad.
- Appears: the panel at the top edge with its three targets, for as long
  as you drag. Afterwards the shelf, the convert page or the phone page.
- Steps:
  1. Drag one photo from Explorer to the top edge of the screen and hold
     it there. Do not let go yet.
  2. Move over `Bewaren`, `Omzetten` and `Naar je telefoon` in turn, then
     over the space between them, then away from the panel and back to the
     top edge. Look away and back: which target would take the file?
  3. Let go on `Bewaren`.
  4. Drag the photo, the PDF and the text file together to the top edge
     and let go on `Bewaren`.
  5. Drag the photo that is already kept to the top edge and let go on
     `Bewaren` once more.
  6. Drag the photo to the top edge and let go on `Omzetten`.
  7. Drag the PDF to the top edge and let go on `Naar je telefoon`.
  8. Drag a file to the top edge, move away from the panel and let go
     over the Explorer window it came from.
  9. Drag a file to the top edge and press Esc while over a target.
  10. Drag the selected line of text to the top edge and let go.
  11. In Explorer, look at the folder the files came from.
- Pass:
  - Step 1: the notch comes out within a quarter of a second and grows into
    the panel with the three targets while the button is still down, much
    sooner than for a pointer that only rests there. The picture of the file
    from Explorer stays under the pointer.
  - Step 2: the target under the pointer is clear at a glance: it lights up
    and the other two step back without disappearing. The pointer shows a
    shortcut arrow over `Bewaren` and a plus over the other two. Between the
    targets and outside the panel it shows the "not allowed" sign. The panel
    shrinks and leaves when the file has left it, and comes back at the
    edge.
  - Step 3: the photo is on the shelf, first in line, with its own
    thumbnail.
  - Step 4: all three are on the shelf, in the order Explorer gave them,
    in front of what was there. The photo is there once.
  - Step 5: nothing is added twice.
  - Step 6: the convert page opens with the photo. Step 7: the phone page
    opens with the PDF.
  - Steps 8 and 9: the targets go away and nothing was kept, converted or
    sent.
  - Step 10: the text becomes a note. It is not treated as a file.
  - Step 11: every file is still in its folder, unchanged, with the same
    name, size and date. Nothing was moved or deleted at any step.
- Why by hand: the tests build the data of a drag and call the drop target
  directly. Explorer's own drag, the pointer, the picture under it and the
  panel opening at the top edge only exist in a real drag on the visible
  desktop.

### Files go back out to Explorer and to another app

- Status: unverified
- Needs: at least four files on the shelf, one of
  them on another drive than the folder you drop into if you have one. An
  empty folder open in Explorer, and an app that takes dropped files: a
  new mail in a mail program, or a chat window in a browser.
- Appears: the panel with the shelf, and a picture of the file under the
  pointer while you drag.
- Steps:
  1. Drag one file from the shelf into the empty Explorer folder.
  2. Select three files on the shelf, with Ctrl and click, and drag one of
     them into the Explorer folder.
  3. Drag a file that is not selected, while the three still are.
  4. Drag one file from the shelf into the mail or chat window.
  5. Start dragging a file and press Esc.
  6. Start dragging a file and press the right mouse button as well.
  7. Drag a file from the shelf to the top edge and let go on `Bewaren`.
  8. Hold Shift while dragging a file into the Explorer folder, then try
     the same with Ctrl+Shift.
  9. Look at the folders the shelf files came from, and at the shelf.
- Pass:
  - Step 1: a copy is in the folder. The pointer showed a plus on the way.
  - Step 2: all three are copied, and the picture under the pointer
    followed the whole way.
  - Step 3: only that one file is copied.
  - Step 4: the app attaches the file.
  - Steps 5 and 6: the drag ends and nothing is copied.
  - Step 7: the shelf is as it was: the file is on it once.
  - Step 8: Shift does not move the file. The pointer shows "not allowed"
    or a plus, and the original stays. Ctrl+Shift makes a shortcut.
  - Step 9: every original is where it was, and the files are still on
    the shelf. Dragging out never moves a file and never takes it off the
    shelf.
- Why by hand: starting a real drag captures the mouse of whoever is
  using the PC, so no test ever does it. The tests cover what the drag
  carries and how it answers Windows, not Explorer or the other app
  taking the files.

### Thumbnails and the Space preview show the file itself

- Status: unverified
- Needs: on the shelf a photo, a video, a PDF, a text file, a folder, and a
  file that you then delete or rename in Explorer.
- Appears: the panel with the shelf, and the preview inside the panel
  while Space is held or toggled.
- Steps:
  1. Open the shelf and look at each file.
  2. Select the photo and press Space. Press Space again.
  3. Do the same for the PDF and for the text file.
  4. Hide the panel and open it again. Do this ten times, with Task Manager
     open.
  5. Look at the file that was deleted or renamed. Double-click it.
- Pass:
  - Step 1: the photo, the video and the PDF show their own picture, the
    same one Explorer shows. The text file and the folder show the icon of
    their kind. A file may show its kind for a moment before its picture
    arrives; the panel never stalls while it waits.
  - Step 2: the photo appears enlarged inside the panel, sharp, in its own
    shape, and goes away again. No other window opens.
  - Step 3: the PDF shows its first page enlarged; the text file shows its
    icon enlarged.
  - Step 4: the pictures come back, at once or after a moment, with round
    corners without jagged edges, also at 150 percent. Memory does not grow.
  - Step 5: the file is still listed, marked `Niet gevonden`, and is not
    dropped from the shelf.
- Why by hand: the tests ask the real shell for thumbnails of small files
  they make themselves, which proves the pixels are right. Whether they
  look right in the panel, at the scaling of a real display and for the
  kinds of file other programs handle, only shows on screen. The preview
  is an enlarged thumbnail because Windows has no public way for a program
  to show a file the way a quick look would.

### The icons look right on a real display

- Status: unverified
- Needs: a dev build.
- Appears: only the image viewer you open yourself, for as long as you keep
  it open. The render command itself shows nothing.
- Steps:
  1. Run
     `powershell -NoProfile -File scripts/low.ps1 run --features dev -- --render target/scenes`.
  2. In `target\scenes`, open `icons-16`, `icons-20`, `icons-24`,
     `icons-32` and `icons-motion` in the file that matches the scaling of
     your display (`@100`, `@150`, `@200` or `@300`), in an image viewer
     set to actual size, not fitted to the window.
- Pass: on every sheet each icon stands twice, as an outline and filled,
  and both can be told for what they are at a glance. Lines are equally
  heavy across the sheet. Upright and level lines are sharp, not grey, also
  on the sheet of 16. No icon looks smaller, larger or off centre next to
  its neighbours. On the motion sheet every row goes in even steps from the
  first shape to the last: play to pause, the slash across the microphone,
  the check mark drawing itself; in the bottom rows, which are half
  transparent, no part of an icon is brighter than the rest.
- Why by hand: the same images are judged in the background, but not on
  your display at your scaling, by your eyes. Icons on the glass of the
  real panel can only be judged once a page draws them.
## Tied into Windows

The tray icon, the global shortcuts, the full-screen watch and the start
with Windows are tested in the background against stand-ins: a test never
puts an icon in the taskbar, claims a shortcut, looks at your windows or
writes the registry. The checks below are the first time each of them
meets the real thing. They need Notch running normally
(`target\release\notch.exe`): only then are the real tray, shortcuts and
windows behind them.

### The tray icon and its menu

- Status: unverified
- Appears: the Notch icon in the notification area of the taskbar, for as
  long as Notch runs, and its menu while you have it open.
- Steps:
  1. Start Notch. Find its icon next to the clock; it may be under the
     arrow that shows hidden icons.
  2. Rest the mouse on the icon.
  3. Click the icon.
  4. Right-click the icon, look at the menu, then click somewhere else.
  5. Click the icon so that the panel shows, then right-click the icon
     and choose `Verbergen`. Rest the mouse on the icon, right-click it
     again, and choose `Weer tonen`.
  6. Press Win+B, move to the Notch icon with the arrow keys, press Enter.
     Then press the menu key or Shift+F10 and close the menu with Esc.
  7. Right-click the icon and choose `Afsluiten`.
- Pass: the icon is the mark of the logo; how it looks is judged in `The
  tray shows the mark in the ink of the taskbar`. The tooltip says
  `Notch` while the notch or the panel shows, and `Notch is verborgen`
  while nothing of it shows. A click opens the panel. The menu opens at
  the icon and lists `Openen` (bold), `Verbergen` while something shows
  or `Weer tonen` while nothing does, `Instellingen`, a line, and
  `Afsluiten`; it closes when you click elsewhere or press Esc. Enter on
  the icon opens the panel like a click. After `Afsluiten` the icon is
  gone at once, not only when the mouse passes over it.

### The tray icon survives a restart of Explorer

- Status: unverified
- Appears: the taskbar and the desktop icons disappear and come back,
  within a few seconds.
- Steps:
  1. With Notch running, open Task Manager, select `Windows Explorer` and
     choose `Restart task`.
  2. When the taskbar is back, click the Notch icon, then press
     Ctrl+Alt+N twice.
  3. Sign out of Windows and in again with Notch set to start with
     Windows (see the last check of this section).
- Pass: the Notch icon is back within a few seconds, once and not twice,
  and the click and the shortcut work as before. After signing in the icon
  appears without starting Notch by hand, also when the taskbar took a
  while to come up.

### The global shortcuts on QWERTY and AZERTY

- Status: unverified
- Appears: the panel hides and comes back, and opens on the clipboard page.
  The settings window.
- Steps:
  1. With a US QWERTY layout active, click in a text editor so that it has
     the focus. Press Ctrl+Alt+N, and again. Press Ctrl+Alt+V.
  2. Switch to a Belgian AZERTY layout (Win+Space) and repeat step 1.
  3. Hold Ctrl+Alt+N down for two seconds.
  4. In the settings, under `Algemeen`, `Sneltoetsen`, press `Wijzigen`
     beside `Tonen en verbergen` and press Ctrl+Alt+J. Press Ctrl+Alt+N,
     then Ctrl+Alt+J.
  5. Start a second program that claims a global shortcut, such as
     PowerToys with a shortcut set to Ctrl+Alt+K. In Notch, change the
     shortcut to Ctrl+Alt+K.
  6. Change the shortcut to Ctrl+Alt+E. Afterwards press `Standaard`.
- Pass: in both layouts Ctrl+Alt+N hides the panel and brings it back, and
  Ctrl+Alt+V opens the clipboard page, while the editor keeps the focus and
  gets no stray character. Holding the keys toggles once, not over and
  over. After step 4 the old shortcut does nothing and the new one works at
  once. In step 5 Notch says `Een ander programma gebruikt deze sneltoets
  al`, the other program keeps it, and the clipboard shortcut still works.
  In step 6 Notch warns that Ctrl+Alt is the same as AltGr and names the
  euro sign that AltGr+E types on a Belgian keyboard.
- Why by hand: the tests register nothing with Windows, so that a test run
  can never take a shortcut away from you.

### The panel stays out of the way of full-screen

- Status: unverified
- Appears: whatever you open full-screen, for as long as you keep it so.
- Steps:
  1. On the monitor with the panel, open a video in a browser and make it
     full-screen (double-click the video, or F11 for the whole browser).
     Leave full-screen with Esc.
  2. Start a game or a video player in borderless full-screen and in
     exclusive full-screen on that monitor. Alt+Tab away and back.
  3. Start a slide show in a presentation program. Then end it, press
     Win+X, open the Mobility Center where your Windows has one, and turn
     the presentation settings on and off.
  4. With a second monitor: play a video full-screen on the monitor of
     the panel and click in a window on the other monitor. Then do it the
     other way round: the video on the other monitor.
  5. Turn on `Automatically hide the taskbar` and maximize a browser and
     an Explorer window on the monitor of the panel.
  6. Click on the desktop, press Win+Tab, press Alt+Tab.
- Pass: the panel goes away within a moment of the video, the game or the
  slide show filling its monitor, and comes back when that ends. It stays
  away while you work on the other monitor and the video still fills the
  monitor of the panel. It stays where it is for full-screen on the other
  monitor, for a maximized window over a hidden taskbar, for the desktop
  and for the window switchers. It stays away while the presentation
  settings are on. Write down any case in which the panel only notices
  after you click another window: that is the notice of the shell not
  arriving, most likely on a second monitor.
- Why by hand: the decision is tested on written-down window facts. Which
  facts real programs report, and whether the shell sends its notice for
  every monitor, only shows on a real desktop.

### Starting with Windows follows the switch and nothing else

- Status: unverified
- Appears: nothing, apart from Notch starting after you sign in.
- Steps:
  1. Before starting Notch for the first time, run:
     ```powershell
     New-Item -ItemType Directory -Force target\manual | Out-Null
     $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
     Get-ItemProperty $run | Out-File target\manual\run-before.txt
     ```
  2. Start Notch, use it for a while, quit it, and run the command again
     with `run-first.txt`.
  3. Turn `Starten met Windows` on, under `Algemeen` in the settings of
     Notch, and run the command again with `run-on.txt`. Sign out and in.
  4. Turn the switch off and run the command again with `run-off.txt`.
  5. Compare the files, for example with
     `Compare-Object (Get-Content target\manual\run-before.txt) (Get-Content target\manual\run-on.txt)`.
- Pass: `run-first.txt` equals `run-before.txt`: running Notch alone
  writes nothing. `run-on.txt` differs by exactly one value named `Notch`,
  holding the full path of `notch.exe` between quotes. Notch starts by
  itself after signing in. `run-off.txt` equals `run-before.txt` again,
  and every other value in the key is as it was throughout.
- Why by hand: the tests write to a stand-in and to a private registry
  file, never to your `Run` key.

## Widgets

### The fetcher reaches the services of the shipped widgets

- Status: unverified
- Appears: nothing. Takes a few seconds. It sends two requests from this
  computer: one to `api.open-meteo.com` and one to `api.github.com`.
- Steps:
  1. Make sure the computer is online.
  2. Run
     `powershell -NoProfile -File scripts/low.ps1 test the_shipped_sources_answer -- --ignored`.
- Pass: the run ends with `test result: ok. 1 passed`. That shows a
  request over HTTPS works on this computer, with its proxy settings, and
  that both services still answer with the values the widgets show. It
  also shows that the check of the address a request really reached lets
  a server on the internet through over HTTPS, directly or through your
  proxy; the tests only show that over plain HTTP on this computer.
- Why by hand: no test sends anything to the internet.
## System

The system view is on the page `Focus`, the one with the ring in the
switcher: click `Systeem` at its top left. The page is built and tested with
made-up parts; these checks use Notch in normal use
(`target\release\notch.exe`).

### Brightness of the laptop's own screen

- Status: unverified
- Needs: a laptop, and the system page.
- Appears: the system page of Notch, for as long as you keep it open. The
  screen gets darker and brighter while you move the slider.
- Steps:
  1. Note the brightness Windows shows under Settings, System, Display.
  2. Open the system page and look at the slider of the built-in screen.
  3. Drag the slider to its lowest end, to its highest end, and to about
     the middle. Wait a second at each.
  4. Look at the brightness in Windows Settings again.
  5. Change the brightness with the keys of the laptop, then close and
     reopen the system page.
  6. Pull the charger out and put it back in.
- Pass:
  - Step 2: the slider stands where Windows said, and the screen is
    called `Ingebouwd scherm` or `Built-in screen`.
  - Step 3: the screen follows the slider at once, without flicker, and
    the slider rests on the value the screen took.
  - Step 4: Windows shows the same value as the slider.
  - Step 5: the slider shows what the keys set.
  - Step 6: the brightness does not jump.
- Why by hand: the tests work on made-up screens and never ask for or set
  the brightness of a real one, so that no test can ever dim the display
  of whoever is working.

### Brightness of a plugged-in monitor

- Status: unverified
- Needs: a monitor on a cable, with DDC/CI switched on in its own menu, and
  the system page. For the last step a screen that cannot be dimmed from a
  PC, such as most beamers and televisions, or the same monitor with
  DDC/CI switched off.
- Appears: the system page of Notch. The monitor gets darker and brighter
  while you move its slider. Some monitors show their own brightness bar
  for a moment.
- Steps:
  1. Open the system page with the monitor connected.
  2. Drag the monitor's slider to its lowest end, to its highest end, and
     to about the middle. Wait a second at each.
  3. Change the brightness with the buttons on the monitor, then close and
     reopen the system page.
  4. On a laptop: move the slider of the built-in screen too.
  5. Pull the monitor's cable out, wait until Windows has rearranged the
     screens, and put it back in.
  6. Connect the screen that cannot be dimmed, or switch DDC/CI off, and
     reopen the system page.
- Pass:
  - Step 1: the monitor is listed under its own name, such as the model on
    its bezel, with a slider at its current brightness. On a laptop the
    built-in screen is listed once, above it.
  - Step 2: the monitor follows within about a second and the slider rests
    on the value it took. Notch stays responsive while it does.
  - Step 3: the slider shows what the buttons set.
  - Step 4: each slider changes its own screen only.
  - Step 5: the monitor leaves the list and comes back with its slider.
  - Step 6: that screen is simply not listed. Nothing else on the page
    changed, and there is no dead slider or error.
- Why by hand: monitors differ in what they answer over their cable, and
  the tests never ask one.

### Battery and battery saver

- Status: unverified
- Needs: a laptop running on its battery, and the system page. For the
  last step a desktop PC.
- Appears: the system page of Notch. The whole panel changes from glass to
  its solid dark look and back.
- Steps:
  1. In the settings, under `Weergave`, set `Materiaal` to `Automatisch`
     and open the system page.
  2. Compare the battery level with the one in the Windows taskbar.
  3. Put the charger in, wait a few seconds, and pull it out again.
  4. Turn battery saver on: Windows Settings, System, Power & battery, or
     the quick settings of the taskbar.
  5. Turn battery saver off again.
  6. Leave the page open on battery until the level in the taskbar drops
     by one.
  7. On a desktop PC, open the system page.
- Pass:
  - Step 2: the same percentage. On battery the page says `Op batterij`
    and, once Windows has an estimate, the time that is left.
  - Step 3: within a second the page says `Laadt op` or `Aangesloten` and
    the time left is gone; after pulling the charger it says `Op batterij`
    again.
  - Step 4: within a second the panel draws its solid look and the page
    says `Batterijbesparing aan`.
  - Step 5: the glass is back.
  - Step 6: the level on the page drops at the same moment.
  - Step 7: the page shows no battery line at all.
- Why by hand: the tests check that each reading is understood, but they
  do not ask Windows for one or listen to its power messages, and they
  cannot pull a plug or switch battery saver.

### Starting an app from the launcher

- Status: unverified
- Needs: the system page.
- Appears: the system page of Notch, and then the apps you start, which
  stay open until you close them.
- Steps:
  1. Open the system page and look at the middle column before typing.
  2. Type `reken` (or `calc`).
  3. Click Rekenmachine (Calculator), a packaged app, or press Enter.
  4. Open the launcher again, type `klad` (or `note`) and start Kladblok
     (Notepad).
  5. Start one classic desktop app that you installed yourself, such as a
     browser.
  6. Open the launcher again without typing.
  7. Type letters that fit no app, such as `qqqq`.
- Pass:
  - Step 1: within about two seconds the column shows apps.
  - Step 2: Rekenmachine is on top and highlighted.
  - Steps 3 to 5: each app opens once, in front, as it does from the Start
    menu. No dialog of Windows or Notch appears.
  - Step 6: the apps you just started are on top.
  - Step 7: `Geen app gevonden.`
  - Typing stays smooth throughout.
- Why by hand: the tests work on a made-up list. They never read which
  apps are installed and never start one, because an app that opens would
  land on the desktop of whoever is working.

### Files and links open where they belong

- Status: unverified
- Needs: on the shelf a text file with a space and an accent in its name and
  a folder; the widget with the GitHub stars, or an event with a meeting
  link.
- Appears: the program Windows has for the file, and your browser with one
  new tab. Both stay until you close them.
- Steps:
  1. On the page `Bestanden`, double-click the text file.
  2. Double-click the folder.
  3. Press the button on the card with the stars, or `Deelnemen` on the
     event, once with the browser closed and once with it open.
  4. Delete the text file in Explorer and double-click it on the shelf.
  5. Keep a file of a kind no program is installed for, and double-click it.
- Pass:
  - Step 1: the file opens in its own program, in front.
  - Step 2: Explorer opens on that folder.
  - Step 3: each click opens the page once, in the browser you set as the
    default. The panel does not freeze while the browser starts.
  - Step 4: `Dit bestand bestaat niet meer.`, and no dialog of Windows.
  - Step 5: one sentence in Notch, or the question of Windows which program
    to use. Write down which of the two it was.
- Why by hand: the tests write down what was to be opened and open nothing.

### Quick actions follow the app in front

- Status: unverified
- Needs: the system page.
- Appears: the system page of Notch, an Explorer window and a browser
  window that you open yourself.
- Steps:
  1. Open an Explorer window on a folder with a few files and select none.
     Open the system page.
  2. Select two files in Explorer and open the system page again.
  3. Open a second tab in the same Explorer window, on another folder, and
     select one file there. Open the system page again and click Bewaren.
  4. Bring a browser without a playing video to the front, then one that
     plays a video.
  5. Bring Notepad to the front.
  6. Minimise Notepad, then restore the Explorer window from the taskbar.
- Pass:
  - Step 1: Bewaren and Omzetten are listed but disabled, with
    `Selecteer eerst bestanden.`
  - Step 2: both are enabled.
  - Step 3: the tray receives the one file of the tab in front, not the
    two of the other tab.
  - Step 4: Klein scherm is disabled with `Er speelt geen video.`, then
    enabled.
  - Step 5: `Geen snelle acties voor deze app.`
  - Step 6: the actions of Explorer are back.
  - The page never showed the actions of Notch itself, and the selection
    in Explorer was never changed.
- Why by hand: no test may bring a window to the front or open Explorer on
  the desktop of whoever is working. The tests hand the watcher made-up
  notices on a hidden desktop and a made-up selection, but a real change
  of the window in front and a real selection are covered by none of
  them.

### A real focus session and timer

- Status: unverified
- Needs: the page with the ring, under `Focus`; an app you added under
  `Focus`, `Afleidende apps` in the settings; a program that sends
  notifications.
- Appears: the panel, and whatever apps you open yourself.
- Steps:
  1. Pick 25 minutes and click `Start`. Note the end time under the ring.
  2. Send yourself a notification.
  3. Bring the distracting app to the front and keep it there for a minute.
  4. Put the PC to sleep for two minutes and wake it.
  5. Click `Stop`, then `Klaar`.
  6. Start a timer of 5 minutes and wait for it to end.
- Pass:
  - Step 2: the page counts it under `Bewaarde meldingen` and shows nothing
    of what it says. The notification shows on its own page only after the
    session.
  - Step 3: the app is named with `Terug naar je focus?` under it, once.
    Nothing is closed, hidden or blocked. `Terug` brings the app you
    worked in before to the front, `Negeer` puts the hint away.
  - Step 4: the time left is shorter by the time the PC slept.
  - Step 5: a summary appears and goes away.
  - Step 6: the page says `Tijd!` without a sound.
- Why by hand: the tests hand in the time, the window in front and the
  notifications; none of them is real.

## Files from Explorer

The entries in the menu of Explorer are tested against a stand-in for the
registry, and the helpers that Explorer starts are tested as hidden
processes that talk to a stand-in for the panel: a test never writes your
registry and never reaches your panel. The checks below are the first time
both meet the real Explorer. They need Notch running normally
(`target\release\notch.exe`). The switch is `Notch in het menu van
Verkenner`, under `Algemeen` in the settings. Do them on Windows 11 and on
Windows 10.

The entries are classic menu entries. On Windows 11 they sit under `Meer
opties weergeven` (or Shift+F10), never on the first level of the menu:
only a packaged app with an identity can add entries there, and Notch is
not one. That is expected and not a failure.

### The switch adds three entries and takes away exactly those

- Status: unverified
- Appears: nothing, apart from the settings of Notch.
- Steps:
  1. With the switch off, run:
     ```powershell
     New-Item -ItemType Directory -Force target\manual | Out-Null
     reg query 'HKCU\Software\Classes\*' /s | Out-File target\manual\menu-before.txt
     ```
     An error that the key was not found is fine: the file is then empty.
  2. Start Notch, use it for a while, and run the command again with
     `menu-first.txt`.
  3. Turn `Notch in het menu van Verkenner` on and run the command again
     with `menu-on.txt`. Look in the data folder of Notch for
     `explorer-menu.json`.
  4. Turn the switch off and run the command again with `menu-off.txt`.
  5. Compare the files, for example with
     `Compare-Object (Get-Content target\manual\menu-before.txt) (Get-Content target\manual\menu-on.txt)`.
- Pass: `menu-first.txt` equals `menu-before.txt`: running Notch alone
  writes nothing. `menu-on.txt` differs by exactly three keys under
  `*\shell`, named `Notch.Keep`, `Notch.Convert` and `Notch.Send` (and by
  `shell` itself when it was not there before). Each holds its text, an
  `Icon` and `MultiSelectModel`, and a key `command` with the full path of
  `notch.exe` between quotes, the option and `"%1"`. While the switch is
  on, `explorer-menu.json` lists those same keys. `menu-off.txt` equals
  `menu-before.txt` again, the file is gone, and every other key is as it
  was throughout.
- Why by hand: the tests write to a stand-in and to a private registry
  file, never to your own classes.

### Each entry brings one file to Notch

- Status: unverified
- Appears: the menu of Explorer while you have it open, and the panel of
  Notch when a file arrives.
- Steps:
  1. Turn the switch on. Do not restart Explorer or sign out.
  2. In Explorer, right-click a file with a space and an accent in its
     name, for example `café plan (2).pdf`. On Windows 11 choose `Meer
     opties weergeven`.
  3. Choose `Vastmaken in Notch`.
  4. Do the same and choose `Omzetten met Notch`, then `Naar je telefoon
     met Notch`.
  5. Repeat step 3 with a file on another drive or a network share, and
     with a file in a folder whose name holds `&` or `%`.
  6. Quit Notch and choose one of the entries again.
  7. Turn the switch off and right-click a file again.
- Pass: the three entries are there right after the switch, each with the
  logo of Notch in front of it and its text in the display language. Each
  one brings exactly that file to Notch, on the shelf, in Convert and
  ready to send to your phone. No console window flashes and nothing
  takes the focus away apart from the panel. With Notch not running,
  nothing happens and nothing appears; write that down, it is how this
  version behaves. After the switch is off the entries are gone, again
  without restarting Explorer. Write down if they only appear or
  disappear after Explorer restarts.
- Why by hand: which entries Explorer shows, with which icon, and what it
  puts on the command line, only shows in the real Explorer.

### Several files arrive as one selection

- Status: unverified
- Appears: the menu of Explorer and the panel of Notch, as above.
- Steps:
  1. Turn the switch on. Select five files in Explorer, right-click one of
     them and choose `Vastmaken in Notch`.
  2. Do the same with thirty files and `Omzetten met Notch`.
  3. Do the same with exactly a hundred files, and then with more than a
     hundred.
  4. Select two files and a folder and open the menu.
- Pass: the files of one selection arrive together, as one group and
  once, a moment after the last one: five on the shelf, thirty in Convert.
  Nothing flashes while Explorer starts a helper for each file, and the PC
  stays usable. Write down what happens from a hundred files on: Windows
  documents a limit of a hundred for this kind of entry and may leave the
  entries out of the menu above it. Write down whether the entries show
  when a folder is part of the selection.
- Why by hand: how Explorer starts the helpers for a selection, and up to
  how many files, is its own behaviour.

### A moved Notch repairs its entries only on the switch

- Status: unverified
- Appears: the menu of Explorer and the settings of Notch.
- Steps:
  1. Turn the switch on and quit Notch. Run the command of the first check
     with `menu-here.txt`.
  2. Move the folder of `notch.exe` to another place and start it from
     there. Run the command again with `menu-moved.txt`.
  3. Turn the switch off and on again and run the command with
     `menu-repaired.txt`. Choose one of the entries on a file.
  4. Turn the switch off and run the command with `menu-gone.txt`.
- Pass: `menu-moved.txt` equals `menu-here.txt`: starting Notch from the
  new place changes nothing by itself. `menu-repaired.txt` names the new
  place in every `command` and `Icon`, and the entry reaches the Notch
  that runs. `menu-gone.txt` equals `menu-before.txt` of the first check.
- Why by hand: the tests move the program on paper only.
## UI kit

Every page is made from one set of controls. These checks try them where
they are: buttons and lists on `Klembord`, the slider on `Media`, the
switch between `Focus` and `Systeem`, and the text fields of the calendar,
the clipboard search and the notes. How they look over glass and under a
contrast theme is in `Glass` and `Panel window`, their pictures are in `The
shelf`.

### Pointer, keyboard and touchpad drive the controls

- Status: unverified
- Needs: Notch in normal use, a clipboard history longer than its page,
  music with a volume you may change, and a touchpad for step 5.
- Appears: the panel, until you close it.
- Steps:
  1. Move the pointer over the controls, press a button, drag off it and
     let go, then click it.
  2. Rest the pointer on an icon button for a second.
  3. Press Tab through a page, use the arrow keys in the switch between
     `Focus` and `Systeem` and in the clipboard list, and press Space and
     Enter on a button.
  4. Drag the volume slider, and press Escape while dragging.
  5. Scroll the list with two fingers, flick it, and pull it past its end.
     Then scroll it with a mouse wheel.
  6. Click in a text field, type, double-click a word, triple-click, drag
     over some letters, and leave the panel alone for a minute with the
     caret in the field.
- Pass:
  - Step 1: controls lighten under the pointer and more when held; a button
    let go beside itself does nothing.
  - Step 2: its tooltip appears after about half a second and goes when the
    pointer leaves.
  - Step 3: a ring shows which control has the keyboard, only after a key
    was used; arrows move within a group; Space and Enter press.
  - Step 4: the knob stays under the pointer; Escape puts it back.
  - Step 5: the list follows the fingers, coasts after a flick, gives and
    comes back at its ends, fades at an edge that hides rows, and all of it
    is smooth.
  - Step 6: one click puts the caret, two take the word, three the whole
    line, dragging selects from where the press began. The caret blinks,
    never disappears while typing, and Task Manager shows Notch at 0% CPU
    while it only blinks.
- Why by hand: tests never send real input, and smoothness and processor use
  only mean something on a visible display.

### Typing in a field feels like Windows

- Status: unverified
- Needs: Notch in normal use, on the page `Notities`. Step 3 changes the
  double-click speed of Windows; put it back afterwards.
- Appears: the panel, until you close it.
- Steps:
  1. In a note, type three lines of unequal length, of which one is long
     enough to wrap. Move with the arrows, with Ctrl+arrows, Home, End,
     Ctrl+Home and Ctrl+End, and the same with Shift held.
  2. Press Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Z and Ctrl+Y, and
     Ctrl+Backspace and Ctrl+Delete in the middle of a sentence.
  3. In Settings, Bluetooth and devices, Mouse, Additional mouse settings,
     set the double-click speed to slow, restart Notch, and double-click a
     word slowly.
- Pass:
  - Step 1: Up and Down keep their column across a short line and follow the
    lines as they wrap; Home and End stay on the line the caret is on; Shift
    stretches the selection.
  - Step 2: each does what it does in Notepad; undo takes typing back in
    words, not letters.
  - Step 3: the slow double click still takes the word.
- Why by hand: tests hand keys to the controls as values and never send real
  input.

## Clipboard

There is one clipboard for the whole PC, and the hidden desktop the tests
use shares it. So no test reads it, writes to it, listens to it or presses
a key for a paste, not even once. The tests cover everything around it with
a clipboard that exists inside the test: what is kept and what is refused,
the byte layouts, the pictures, the keys of a paste, and the page itself.
The part that talks to the real clipboard of Windows is covered by none of
them.

All of them use Notch in normal use. "The history" is the page `Klembord`,
which Ctrl+Alt+V opens. What is copied while Notch is not running is not in
it.

### Copied text, formatted text, files and pictures are kept

- Status: unverified
- Needs: Notepad, a browser, Explorer and the Snipping Tool.
- Appears: Notch with its clipboard page, and those four programs, for a
  few minutes.
- Steps:
  1. Start Notch. In Notepad, type a line, select it and press Ctrl+C.
  2. In a browser, select a few words of a page that hold a link and some
     bold text, and press Ctrl+C.
  3. In Explorer, select one file and press Ctrl+C. Then select three
     files and press Ctrl+C.
  4. Press Win+Shift+S and drag a rectangle of about a quarter of the
     screen. Then press Print Screen for the whole screen.
  5. Open a picture in Paint, press Ctrl+A and Ctrl+C. Click somewhere
     else, then press Ctrl+A and Ctrl+C again.
  6. In Notepad, copy the line of step 1 once more.
  7. Open the history after each step.
- Pass:
  - Step 1: the line is the newest item, with Notepad as the program it
    came from.
  - Step 2: the words are the newest item, with the browser as source.
  - Step 3: one item for the single file and one for the three, each with
    the names of the files.
  - Step 4: one item for each picture, shown as a picture of the right
    shape.
  - Step 5: one item for the picture from Paint, not two.
  - Step 6: the line is not there twice. The item of step 1 moved to the
    front.
  - Nothing is slow: a copy in another program finishes at once, also the
    whole screen of step 4.
- Why by hand: needs the real clipboard, which no test may touch.

### What a password manager copies is never kept

- Status: unverified
- Needs: a password manager that runs as a program of
  its own, such as KeePassXC, Bitwarden or 1Password, with a made-up entry
  in it. Use no real password for this check.
- Appears: Notch with its clipboard page and the password manager.
- Steps:
  1. Copy a line in Notepad, so that the history has a newest item you
     know.
  2. In the password manager, copy the password of the made-up entry with
     its copy button.
  3. Open the history.
  4. Paste into Notepad with Ctrl+V.
  5. Wait until the password manager clears the clipboard, if it does,
     and open the history again.
- Pass:
  - Step 3: the newest item is still the line of step 1. The password is
    nowhere in the history, not as an item, not in the search.
  - Step 4: the password is pasted. Notch did not take it off the
    clipboard or change it.
  - Step 5: nothing was added.
- Known limit, not a fault: a password manager marks its copies so that
  programs such as Notch leave them alone, and Notch obeys every such
  mark. A password copied by hand from a web page, or by a browser
  extension that sets no mark, looks like any other text and is kept.
  Delete such an item from the history yourself.
- Why by hand: needs the real clipboard and a real password manager.

### What is copied in a private browser window is not kept

- Status: unverified
- Needs: Edge or Chrome, and Firefox if you use it.
- Appears: Notch with its clipboard page and a private browser window.
- Steps:
  1. Copy a line in Notepad, so that the history has a newest item you
     know.
  2. Open an InPrivate or Incognito window. Select a few words on a page
     and press Ctrl+C.
  3. In the same window, copy the address from the address bar.
  4. Open the history.
  5. Repeat steps 2 to 4 in a private window of Firefox.
- Pass: the newest item is still the line of step 1 after every copy.
- If it fails: write down the browser and its version. A browser decides
  for itself whether it marks what is copied in a private window. Notch
  can only obey a mark that is there, and a browser that sets none cannot
  be told apart from a normal window. In that case this is recorded in the
  README as a limit of that browser.
- Why by hand: needs the real clipboard and a real browser.

### An item from the history is pasted into the app you were in

- Status: unverified
- Needs: the items of the first check in the history, Notepad, Word and an
  Explorer window.
- Appears: Notch with its clipboard page, Notepad and Word. Notch presses
  Ctrl+V for you in the window you were typing in: this is the only place
  where it presses keys, and only after your click or key on an item.
- Steps:
  1. Click in an empty Notepad window, so that it has the cursor. Open the
     history and press Enter. Open it again and click the formatted words
     from the browser.
  2. Open it again and press the key of the number 2, on the number row
     without Shift, and then once with Shift.
  3. Open it again, type part of a line and press Shift+Enter.
  4. Click in an empty Word document and choose the formatted words. Choose
     the same item again with Shift held, which pastes plain text. Then
     choose a picture.
  5. With an Explorer folder in front, choose the item of three files.
  6. Choose an older text item, then press Ctrl+V yourself in Notepad.
  7. Open the history, close the Notepad window from the taskbar, then press
     Enter.
  8. Back in Notepad, open it and hold Enter down for a second.
  9. Open the history once more.
- Pass:
  - Step 1: the newest line appears in Notepad, once, at the cursor, then
    the words. Notepad has the keyboard again afterwards.
  - Step 2: the second line is pasted, on a Belgian keyboard as on a US one;
    with Shift it arrives without formatting. No digit is left in the search
    field.
  - Step 3: the line that was searched for arrives as plain text.
  - Step 4: the words appear with their link and bold text, then without any
    formatting. The picture appears as it was copied.
  - Step 5: the three files are copied into the folder.
  - Step 6: Ctrl+V pastes that older item: choosing an item also puts it on
    the clipboard.
  - Step 7: Notch says `Plakken lukte niet. Druk zelf op Ctrl+V.`, and
    Ctrl+V in another app pastes the line.
  - Step 8: the line is pasted once, and no empty lines follow it.
  - Step 9: pasting added no new items. No item is there twice.
  - No key stays stuck: after each paste, typing a letter gives that letter
    and not a shortcut.
- Known limit, not a fault: Windows does not let a normal program press keys
  in a window that runs as administrator. Pasting into such a window puts
  the item on the clipboard and then needs your own Ctrl+V.
- Why by hand: pressing keys in another window and replacing what is on the
  clipboard are never done in a test.

## App tiles

The page `Meldingen` and the list of players show app tiles. The parts under
them (which app gets a mark, reading an icon from Windows, the gray, the
cache, where an icon lands on the pixels) are tested in the background, and
a scene draws the tiles with painted icons.

### Apps show their own icon in clear gray

- Status: unverified
- Appears: the panel at the top centre of the screen, until you close it.
- Steps:
  1. Let three or four of your own apps show up in the panel: play
     something in a browser or a music app, and let a chat or mail app
     send a notification. Take one app with a dark icon and one with a
     pale icon if you have them.
  2. Open the panel and look at the small square beside each entry.
  3. If you have GitHub Desktop, let it show up as well.
  4. If you have a display at another scaling, move the panel to it and
     look again.
- Pass: each square shows the icon of the right app, in gray, with no
  colour left in it. Dark icons are as easy to make out on the dark square
  as pale ones. The icons are sharp at every scaling, sit in the middle of
  their square and look about equally large. GitHub Desktop shows the
  white GitHub mark. The icon of nine dots shows for a moment at most, or
  for an app Windows has no icon for.
- Why by hand: the scenes draw only icons of Windows itself, and nothing
  in the tests looks at the apps on your PC.

## Home and the small notch

These checks use Notch in normal use. What each state looks like, what every
control asks for and where the keyboard goes is tested in the background;
the scenes `small-notch`, `home-*` and `panel-*` show the pictures.

### Swiping, scrolling and clicking on the small notch

- Status: unverified
- Needs: a music app with a list that plays. A touchpad for step 3.
- Appears: the small notch at the top centre of the screen. This changes
  what you hear: the track and the volume.
- Steps:
  1. Play something. Look at the small notch.
  2. Press on it with the mouse, drag to the left and let go. Then drag to
     the right.
  3. Rest the pointer on it and swipe sideways with two fingers, once with
     a long flick that coasts on.
  4. Open the volume slider of Windows beside Notch. Turn the mouse wheel
     up a few notches, one at a time, then down. Then turn it fast.
  5. Click it with the middle button, twice, then once more. Turn the wheel
     up one notch.
  6. Click it. Close the panel with Escape. Then rest the pointer on it
     without a click.
  7. Pause the music, and wait ten minutes.
- Pass:
  - Step 1: the artwork stands on the left and a waveform on the right that
    moves with the sound, not by itself. Nothing else is on it.
  - Step 2: left is the next track, right the one before. The panel does
    not open.
  - Step 3: one track per swipe, also with the long flick.
  - Step 4: the volume shows for a moment in the place of the music and
    matches the slider of Windows. A calm turn goes in steps of two percent,
    a fast one covers more, without jumping to the end. Afterwards the music
    is back.
  - Step 5: Windows shows the output as muted, then not, without a change of
    the volume. While muted the speaker is struck through; the wheel turns
    the sound on again.
  - Step 6: both open the panel.
  - Step 7: while paused the bars are a row of dots. After ten minutes the
    date and the time are there.
- Why by hand: tests never touch your music, the volume or the real
  mouse, and a touchpad cannot be imitated.

### The small notch shows what matters most

- Status: unverified
- Needs: a calendar with an event that starts in about twelve minutes, and
  a call you can start by yourself.
- Appears: the small notch.
- Steps:
  1. Play music and wait until the event is ten minutes away.
  2. Start the call before the event is two minutes away.
  3. Wait until the event has started, and five minutes more.
  4. End the call.
- Pass: between ten and two minutes before the event the notch shows its
  name and the minutes left. The call takes its place, and gives it back
  two minutes before the start, whatever else goes on. Five minutes after
  the start the call is there, and after the call the music. Nothing
  flickers back and forth between two things.
- Why by hand: the choice is tested for every combination, but not with a
  real call and a real calendar at the same time.

### The artwork travels into the page

- Status: unverified
- Appears: the notch, the panel, and the notch again.
- Steps:
  1. Play something with artwork. Open the panel by a click on the notch,
     and close it again. Do this five times, once in the middle of the
     movement.
  2. Open the panel while the music is paused.
  3. Turn off animation effects in the accessibility settings of Windows,
     and do step 1 once more.
- Pass:
  - Step 1: there is one picture, and it grows from its place on the notch
    into its place on the page without a jump, a second copy or a flash.
    The small tile of the music app comes with the page. A soft light in
    the colour of the picture goes on around it once it has arrived. In
    the middle of the movement it turns around from where it is.
  - Step 2: the same, without the light.
  - Step 3: the picture is at its place at once.
- Why by hand: the pictures of the scenes show single moments. Whether the
  movement is smooth only shows on a display.

### Home in daily use

- Status: unverified
- Needs: at least one calendar with events this week.
- Appears: the panel, until you close it.
- Steps:
  1. Open the panel at arm's length, and look away after a second. What did
     you see first?
  2. Use previous, play and next. Then play a video in a browser that has
     no next track.
  3. Compare the week and the two events with your own calendar.
  4. Within ten minutes before a meeting with a link, press the button to
     join.
  5. Press Tab a few times, Left and Right, Ctrl+Tab, and Escape.
- Pass:
  - Step 1: the artwork, then today and the time. Nothing shouts.
  - Step 2: each button does what it says at once; play turns into pause.
    With the video, buttons it does not support are not there, and play
    stays at its place.
  - Step 3: today is blue, the weekend a quiet red, each dot has the colour
    of a calendar with something on that day. The events are the next two,
    with the right times.
  - Step 4: the browser or the meeting app opens the right meeting.
  - Step 5: a ring shows where the keyboard is, a page you come back to has
    it where you left it, and Escape closes the panel.
- Why by hand: judging the first look, feeling a swipe and opening a real
  meeting are for a person.

### Home chooses its widgets

- Status: unverified
- Appears: the panel, until you close it.
- Steps:
  1. Settings, `Start`, `Automatisch`. Open the panel with nothing playing
     and then start music from another device or with the media keys while
     the panel is open. Stop it again by closing the player.
  2. Start a focus session from the page with nothing going on, go back to
     Home, and stop the session there.
  3. Hold the mouse button down on the week while the music starts.
  4. On a laptop: pull out the charger and plug it in again with the panel
     open.
  5. Settings, `Start`, `Vast`: put three other widgets in the places, one
     of them one that stands elsewhere already.
  6. Put the kept files in a place and drag one from there to Explorer.
- Pass:
  - Steps 1 and 2: the old widgets fade, the lines between them slide, the
    new ones come up. Nothing jumps and nothing flickers. The artwork still
    grows out of the small notch when the panel opens, also where it is
    large.
  - Step 3: nothing moves until you let go.
  - Step 4: the battery shows while it charges and goes a moment later.
  - Step 5: the two change places, and the panel follows at once.
  - Step 6: Explorer copies the file, and it stays on the tray.
- Why by hand: whether a change is calm only shows on a display, and real
  players, chargers and drags are not there in the background.

### The week moves on at midnight

- Status: unverified
- Appears: the panel, over midnight. Best on a Sunday, when the whole week
  changes as well.
- Steps: open the panel at 23:58 with nothing playing, keep the pointer on
  it and wait until 00:01.
- Pass: at midnight the blue day moves to the next one, the time and the
  date change with it where they show, and the events are those of the new
  day. On Sunday the strip changes to the new week and Monday is blue.
  Nothing else moves.
- Why by hand: the test does this with a clock of its own, not with that of
  Windows.
## Screen reader

The lists, fields and sliders for these checks are on the pages `Klembord`
(a list), `Agenda` (a text field) and `Media` (the volume slider). What a
screen reader is given and what comes back from it is tested in the
background, with a client of UI Automation on a hidden desktop. What
Narrator makes of it is only known here.

The keys are those of the standard layout. "Narrator" stands for the
Caps Lock or the Insert key. Words in quotes come from Notch and have to be
exact. Around them Narrator says the kind of control, its state and its
place in its own words. On a Windows in English the names are English too:
"Notch-paneel" is "Notch panel".

Every check starts with Narrator on and ends with it off: Windows+Ctrl+Enter
does both. It talks out loud, so use headphones or warn the room. It may
show its own start window the first time.

### Narrator finds the small notch and the open panel

- Status: unverified
- Needs: something for the small notch to show, such as music.
- Appears: Narrator and its blue frame, the small notch and the panel.
- Steps:
  1. Turn on mouse mode with Narrator+Alt+M and point at the small notch.
  2. Open the panel and point at an empty part of it.
  3. Press Alt+Narrator+Down, then Narrator+Right a few times.
  4. Hide the panel. Press Narrator+Right and Narrator+Left ten times each,
     and Narrator+Tab.
  5. Turn mouse mode off again.
- Pass:
  - Step 1: "Notch" or the name of what you point at in it.
  - Step 2: "Notch-paneel".
  - Step 3: Narrator goes into the panel and names one element at a time,
    in the order they are read on screen. The blue frame lies exactly
    around each, also on a display with another scaling.
  - Step 4: nothing of Notch is named and no frame stays where it was.
  - The app you were working in keeps the keyboard in steps 1 to 4.

### Narrator goes through the page switcher

- Status: unverified
- Appears: Narrator and the panel.
- Steps:
  1. Open the panel and go to the page switcher with Narrator+Right.
  2. Go along the pages with Narrator+Right.
  3. Press Narrator+Enter on a page that is not open.
  4. Press Narrator+Enter on the page that is open now.
- Pass:
  - Step 2: each page is called by its name, as a tab, with its place such
    as 2 of 6. The open one is said to be selected, and only that one.
  - Step 3: that page opens and Narrator says that it is selected.
  - Step 4: nothing changes.

### Narrator says that something was copied

- Status: unverified
- Needs: an answer to copy, such as the one the clipboard page offers for a
  sum: copy `12*12` in Notepad first.
- Appears: Narrator and the panel.
- Steps:
  1. Open the panel on `Klembord` and go to `Uitkomst kopiëren` with
     Narrator+Right.
  2. Press Narrator+Enter.
- Pass:
  - Step 2: Narrator says "Gekopieerd", once, and does not read out what
    was copied because of it.

### Narrator reads a list

- Status: unverified
- Needs: a clipboard history that is longer than fits on its page.
- Appears: Narrator and the panel.
- Steps:
  1. Go to the first row with Narrator+Right.
  2. Go on with Narrator+Right until well past the last row in view.
  3. Press Narrator+Enter on a row.
- Pass:
  - Step 1: all the words of the row, the grey ones too, and its place in
    the whole list.
  - Step 2: the list scrolls along, and every row is named once.
  - Step 3: the same happens as after a click on that row.

### Narrator reads and fills a text field

- Status: unverified
- Needs: the line to type an event on the page `Agenda`.
- Appears: Narrator and the panel.
- Steps:
  1. Go to the field with Narrator+Right.
  2. Click in the field, type a short word, and press Narrator+Tab.
  3. Move through the word with Left and Right.
- Pass:
  - Step 1: the name of the field, that it can be edited, and the text in
    it.
  - Step 2: Narrator says the keys as you type them, and then the name with
    the new text.
  - Step 3: the caret moves. Narrator does not say the letters it passes:
    that is a known limit, see `docs/limits.md`.

### Narrator reads and moves a slider

- Status: unverified
- Needs: the volume slider on the page `Media`. This changes your volume;
  put it back afterwards.
- Appears: Narrator and the panel.
- Steps:
  1. Go to the slider with Narrator+Right.
  2. Give it the keyboard with Narrator+' and press Right and Left a few
     times.
- Pass:
  - Step 1: the name of the slider and its value.
  - Step 2: each press moves the knob one step, and Narrator says the new
    value once.

## The calendar page

### The calendar feels like one thing that moves

- Status: unverified
- Needs: a calendar with events this week and next, among them one of your
  own that repeats.
- Appears: the panel, on the calendar page.
- Steps:
  1. Pull the strip of days with the mouse and let go while you move. Do
     the same with two fingers on a touchpad, slowly and fast.
  2. Turn the wheel of a mouse over the days, one notch at a time.
  3. Go past the end of a month and watch the name of the month.
  4. Click the arrow under the month. While it unfolds, click it again,
     and once more.
  5. With the month open, turn the wheel over it, and walk through it with
     the arrow keys.
  6. Click an event, then Escape. Press Escape until the panel is gone.
- Pass:
  - Step 1: the strip follows the pointer one to one, runs on when it is
    thrown, slows down evenly and comes to rest with a day in the middle.
    The page does not turn.
  - Step 2: one notch is one day.
  - Step 3: the new month pushes the old one away once, without flicker.
  - Step 4: the week on the strip becomes the week in the month. It turns
    around at once from where it is, without a jump, at the full frame
    rate of the screen.
  - Step 5: the months slide up or down, and the ring of the keyboard is
    always on a day you can see.
  - Step 6: each Escape puts away one thing: the event, the month, the
    panel.
- Why by hand: the tests look at places and moments. Whether it feels like
  one movement, and the inertia of a real touchpad, are for a person.

### Typing an event saves what the preview shows

- Status: unverified
- Appears: the panel, on the calendar page.
- Steps:
  1. Click the line `Nieuwe afspraak` under the days and type
     `morgen 14u30 tandarts`, one letter at a time.
  2. Press Enter.
  3. Type `elke maandag 9u stand-up` and click the plus.
  4. Open the event of tomorrow, click the pencil, change the time and
     press Enter.
  5. Delete it with the bin, and click Herstellen (Undo) under the agenda.
  6. Quit Notch, start it again and look at the same days.
- Pass:
  - Step 1: under the line the event appears as it will be, and changes
    while you type. Nothing is in the agenda yet.
  - Step 2: the page goes to tomorrow, and the event is there at 14:30.
  - Step 3: it is on every Monday, with a dot.
  - Step 4: it moves. A reminder that was set stays.
  - Step 5: it is gone at once, and back after the click. The way back
    stays for about ten seconds.
  - Step 6: everything is as you left it.
- Why by hand: the tests do this with a made-up folder. This is the first
  time it is the real one, with a real keyboard.

### A calendar link is fetched, and comes back after being offline

- Status: unverified
- Needs: the secret iCal link of a calendar of your own.
- Appears: the settings window and the panel. Notch contacts the server of
  that calendar.
- Steps:
  1. In the settings, under `Agenda`, paste the link with Ctrl+V in `Link`
     under `Agenda via een link` and press `Toevoegen`. Open the calendar page.
  2. Compare today and the coming week with the calendar itself, with an
     event in another time zone, one that lasts all day and one time of a
     series that was moved.
  3. Turn on airplane mode and click the round arrow (`Nu bijwerken`). Turn airplane mode off and click it again.
  4. Open the `calendar` folder in the data folder of Notch and search the
     files for a part of the link.
- Pass:
  - Step 1: the events appear within a few seconds. The page shows the name
    of the calendar and never its link.
  - Step 2: every title, time and day is the same.
  - Step 3: offline, the events stay and one sentence says why they may be
    old. After the second click it is gone.
  - Step 4: the link is nowhere to be found.
- Why by hand: the tests contact nobody. A real calendar has things in it
  that no test thought of.
### An iCloud account goes both ways

- Status: unverified
- Needs: internet, an Apple Account with two-factor authentication, and an
  iPhone or icloud.com with the same account. Make a calendar for the test.
  You make the app password and type it yourself, and can revoke it at
  account.apple.com afterwards.
- Appears: the settings window, the panel, and a page in the browser.
- Steps:
  1. In the settings, under `Agenda`, press `Toevoegen` at `Account
     toevoegen`, keep `iCloud`, and press `Open account.apple.com`. Follow
     the steps and press `Verbinden`.
  2. At `Nieuwe afspraken komen in`, choose the calendar for the test. On
     the calendar page type `morgen 14u test` and press Enter.
  3. Change the event on the iPhone. Press `Nu bijwerken` in the settings.
  4. Delete it in Notch, and wait ten seconds.
  5. Turn off the network, add another event, and turn the network on.
  6. Press `Verwijderen` at the account, and then `Ja, verwijderen`.
- Pass: the calendars come with their name and colour, and the password is
  never readable on screen. What is made in step 2 and 5 comes on the
  iPhone, the change of step 3 comes in Notch, and after step 4 the event is
  gone in both. Step 6 takes the account out of Notch and nothing off the
  iPhone.
- Why by hand: no test signs in to a real server. The same steps are tested
  against a server in memory.

### A Nextcloud or Fastmail account is found

- Status: unverified
- Needs: an account at either, and an app password you made there.
- Appears: the settings window.
- Steps:
  1. Add the account under `Agenda`. For Nextcloud type only the name of
     the server, such as `cloud.example.com`.
  2. Do it once with a wrong password.
- Pass: the calendars appear; with the wrong password one sentence says so,
  the rest of the form stays filled in and nothing is added.
- Why by hand: real servers differ from each other in what they answer.

## The calls page

### The mirror shows you and lets go of the camera

- Status: unverified
- Appears: the panel and the light of your camera.
- Steps:
  1. Open the calls page while you are not in a call and press `Spiegel`.
  2. Move your left hand.
  3. Press `Spiegel sluiten`, open it again and turn to another page, open it
     again and close the panel.
  4. Turn the camera off in the privacy settings of Windows and press
     Spiegel.
  5. Start a call with your camera on and press Spiegel.
- Pass:
  - Step 1: your picture within two seconds, and no light for the
    microphone.
  - Step 2: the hand moves on the same side, as in a mirror, smoothly.
  - Step 3: the light of the camera goes out each time within a second.
  - Step 4: one sentence says the camera is off, and Notch stays usable.
  - Step 5: the mirror shows you and the call keeps its picture.
- Why by hand: no test switches a camera on.

## The widgets page

### Widgets with real data

- Status: unverified
- Appears: the panel on the widgets page.
- Steps:
  1. Open the widgets page on a new data folder and press `Widget kiezen`.
  2. Add the weather for your own town, the GitHub stars and the checklist.
  3. Turn the network off, wait for the next refresh and open the page again.
  4. Turn the network on. Press the button on the stars card.
  5. Tick an item, close the app and start it again.
  6. Edit a widget file so it is no longer JSON, with the page closed and
     then open.
- Pass:
  - Step 2: the form names the server before anything is asked, and each
    card fills within a few seconds.
  - Step 3: the cards keep their figures, say how old they are and why.
  - Step 4: the warning goes away by itself; the browser opens the project.
  - Step 5: the tick is still there.
  - Step 6: the card keeps its last content and says what is wrong.
- Why by hand: tests use a server, a browser and a computer that are fakes.

## The tray page

### A conversion from the tray page, with the panel closed meanwhile

- Status: unverified
- Needs: copies of three photos in a folder made for the check.
- Appears: the panel and Explorer.
- Steps:
  1. Keep the three photos. Click one, then another with Ctrl held, then the
     first again with Shift held. Double-click one.
  2. Press `Omzetten` and choose `JPG` or `PNG`. While it runs, close the
     panel and look at the small notch.
  3. Open the panel. Drag what was made straight into an Explorer folder,
     then press `Toon in map`.
- Pass:
  - Step 1: choosing works as in Explorer, and the double click opens the
    photo in its own app.
  - Step 2: the small notch shows a check mark and `Klaar`, and gives way to
    the music or the time after a while.
  - Step 3: the new files are in the folder, and the originals are as they
    were.
- Why by hand: real drags and a double click on a real file are for a
  person.

### The tray with the keyboard alone

- Status: unverified
- Needs: more than ten files on the tray.
- Appears: the panel, and one file in the app it belongs to.
- Steps:
  1. Press Tab until a file has the ring. Walk with the four arrows past
     the last row in view, then press End and Home.
  2. Press Space, look, press Space again. Press Space and Escape.
  3. Press Ctrl+Space on two files, then Delete.
  4. Press Enter on a file.
- Pass:
  - Step 1: the ring goes where the arrow points, the list follows softly,
    and the ring never leaves the view.
  - Step 2: the file shows large; both ways back end on the same file.
  - Step 3: both files leave the list. In Explorer they are still there.
  - Step 4: the file opens.
- Why by hand: the tests press the same keys; whether the ring is easy to
  follow only shows on a display.
## The clipboard page

Run this together with the checks under "Clipboard" above.

### A text and files are dragged out of the history

- Status: unverified
- Needs: Explorer and a text editor.
- Appears: the panel, and what is dropped.
- Steps:
  1. Copy a line of text and two files.
  2. Drag the line from the list into the editor.
  3. Drag the files from the list into a folder.
- Pass:
  - Step 2: the line is inserted where it is dropped.
  - Step 3: the folder gets copies, and the originals stay where they are.
- Why by hand: a real drag takes hold of the mouse.

## The notes page

### Writing, ticking and leaving

- Status: unverified
- Appears: the panel.
- Steps:
  1. Open the notes and type at once, without clicking. Type `- melk`,
     Enter, `brood`, Enter, Enter.
  2. Click a box, then click beside the words of that line. Press
     Ctrl+Enter.
  3. Close the panel straight after typing, quit Notch from the tray,
     start it again and open the notes.
- Pass:
  - Step 1: the letters are in the note; the lines get boxes and the empty
    one ends the list.
  - Step 2: the box ticks and nothing is selected; beside the words the
    caret lands there; Ctrl+Enter ticks the line of the caret.
  - Step 3: the same note is open with everything in it.
- Why by hand: tests send these as window input to a copy of the page, not
  through a real keyboard, and do not restart the program.

## The settings window

### The window behaves as a window of Windows

- Status: unverified
- Appears: the settings window, on two displays if there are two, and
  Narrator in step 5.
- Steps:
  1. Open the settings from the tray, and again while they are open.
  2. Look at the taskbar button.
  3. Resize, move to a second display with another scaling, close and open
     again.
  4. Under `Pagina's`, drag a page to another place with the mouse and a
     touchpad.
  5. Walk through every section with the keyboard, then with Narrator.
  6. With an empty data folder, start Notch and go through the three screens
     of the first run.
- Pass:
  - Step 1: one window, which comes to the front.
  - Step 2: the app's icon.
  - Step 3: sharp at both scalings, the same place and size after reopening,
    never smaller than its contents allow.
  - Step 4: the page follows the pointer.
  - Step 5: everything is reached and read by name.
  - Step 6: three screens, nothing switched on without a click, and they do
    not come back.
- Why by hand: focus, the taskbar, two displays, touchpads and screen readers
  cannot be tried without the visible desktop.

### The title bar it draws is one to Windows

- Status: unverified
- Appears: the settings window, on two displays if there are two with
  another scaling; its menu; the snap layouts of Windows 11.
- Steps:
  1. Open the settings with Windows apps on light, then again on dark.
  2. Drag the window by the empty part of its title bar, also by the name.
     Double click there, twice. Drag it while it is maximised.
  3. Drag it against the top, a side and a corner of the display, and across
     to the other display.
  4. Rest the pointer on the button that maximises. Choose a layout.
  5. Hover, press and click each button. Press one, slide off it and let go.
  6. Resize from every edge and corner, above all from the top, also above
     the buttons. Do it fast.
  7. Maximise and push the pointer into the top right corner; click. Do the
     same with a taskbar that hides itself, on each edge, and fetch it.
  8. Right click the title bar; press Alt+Space; press Alt, and F10, by
     themselves, and then Tab.
  9. With the window open, switch apps to light and to dark, and turn a
     contrast theme on and off.
  10. Click another window and come back.
  11. Repeat steps 1, 2, 6 and 10 on Windows 10.
- Pass:
  - Step 1: no flash of white or of another colour before it is drawn.
  - Steps 2 and 3: as any window; snapping shows its preview, and the window
    is sharp at once on the other display.
  - Step 4: the layouts show at the button while it stays lit.
  - Step 5: the button under the pointer lights up, the last one red. One
    that is slid off does nothing and goes dark.
  - Step 6: the pointer shows the right arrows, and no strip at the right or
    the bottom is ever empty or white.
  - Step 7: the corner closes it, nothing falls outside the display, and the
    taskbar comes when it is called.
  - Step 8: the menu of Windows, with what does not apply in grey. Alt and
    F10 do nothing, and Tab works right after.
  - Step 9: all of it changes at once, the edge included, and the notch and
    the panel with it.
  - Step 10: mark, name and buttons dim and come back.
  - Steps 1 to 10: round corners, a shadow and one thin line around it on
    Windows 11, the line along the top too.
  - Step 11: square corners, and no clear or coloured row along the top.
- Why by hand: what Windows draws around a window, its layouts, its menu
  and a drag need the real desktop. The tests send the messages and look at
  what the window answers and draws.

### Light or dark, for the notch, the panel and this window together

- Status: unverified
- Steps:
  1. Settings, Appearance: leave `Kleuren` at `Automatisch`, pin the notch,
     open the panel and switch apps to light and to dark in the settings of
     Windows.
  2. Choose `Licht` and then `Donker` while the panel is open.
  3. Choose `Licht`. Open the panel over a white window, a dark window, a
     busy wallpaper and a film, as glass and with `Effen`.
  4. Go over the icons of the pages with each colour of the bubble.
  5. Turn a contrast theme on and off.
- Pass:
  - Steps 1 and 2: notch, panel and window change at once, without a frame
    that is half light and half dark.
  - Step 3: everything can be read. On white, a thin line shows where the
    panel and the notch end; there is no grey box around them.
  - Step 4: the black bubble has a white icon, and glass shows.
  - Step 5: the theme decides, and the chosen look comes back after it.
- Why by hand: the blur, real wallpapers and the moment of the change need
  the real desktop. The tests check the contrast of every pair of colours
  over the worst backdrops.

## What the notch does by itself

The tests use real files in a folder of their own, a made-up app in front
and a stand-in for Office, on a desktop nobody sees.

### A real download is offered once it is done

- Status: unverified
- Needs: a browser, and the switch `Klare downloads aanbieden` under General
  in the settings, which is on by itself.
- Appears: the small notch, for a few seconds.
- Steps:
  1. Download a picture and a large file in Edge, Chrome and Firefox. Type
     in another window meanwhile.
  2. Press Openen, Bewaren and Omzetten on one download each, and the cross
     on another.
  3. Download several files at once.
  4. Convert a file that is in Downloads, and send one from your phone.
  5. Start a download, then a film in full screen.
  6. Turn the switch off and download something.
- Pass:
  - Step 1: nothing shows before the file has its final name. The notch then
    comes, leaves after some eight seconds, and no letter you typed was lost.
  - Step 2: the file opens in its own program, stands in the tray, or waits
    for a format.
  - Step 3: one offer, about the newest.
  - Step 4: neither is offered.
  - Step 5: nothing shows over the film.
  - Step 6: nothing shows.
- Why by hand: no test may use a real browser or the real Downloads folder.

### A question of a tool is noticed while you work

- Status: unverified
- Needs: a linked AI tool.
- Appears: the small notch, for some ten seconds.
- Steps:
  1. Have the tool ask something while you type elsewhere.
  2. Leave it alone. Have it ask again and click the notch.
  3. Have it ask during a focus session, then stop the session.
- Pass:
  - Step 1: the notch names the tool, and the letters keep going where you
    type.
  - Step 2: it leaves and the tool still waits; the click opens the AI page
    and answers nothing.
  - Step 3: it only comes after the session.
- Why by hand: whether it is noticed without getting in the way is for a
  person to say.

### The nudge brings you back

- Status: unverified
- Steps:
  1. Start a focus session from a window you work in, then keep a
     distracting app in front for a minute.
  2. Press the arrow on the small notch.
- Pass:
  - Step 1: `Terug naar focus?` shows for some eight seconds.
  - Step 2: the window you worked in is in front again.
- Why by hand: Windows only lets another window come to the front on the
  desktop of the user.

### The document that is open in Word becomes a PDF

- Status: unverified
- Needs: Word, Excel and PowerPoint.
- Appears: the Office windows you open yourself, and the panel.
- Steps:
  1. Open a saved document in Word, bring up the panel and press `Opslaan
     als PDF` on the home page or on the small notch.
  2. Type a letter, do not save, and press it again.
  3. Do the same with a new document that was never saved.
  4. Repeat the first step in Excel and in PowerPoint.
  5. Open a dialog in Word, such as Page Setup, and press it.
- Pass:
  - Step 1: a PDF appears beside the document. The document stays open, in
    front of the same page, and is not marked as changed.
  - Steps 2 and 3: `Sla je document eerst op.` in the tray, and the document
    is as you left it.
  - Step 4: as step 1.
  - Step 5: after at most ten seconds the tray says it finds no document.
    Nothing in Word closes.
- Why by hand: no test may talk to the Office of the user.

### A video in the browser gets its small screen in one press

- Status: unverified
- Steps:
  1. Play a video in Edge, bring up the panel, and press `Klein scherm` on
     the home page.
- Pass: the media page opens with the live picture of the video.
- Why by hand: the tests use a stand-in for the live picture and the player.

## Only the pages with something to show

### The row follows what there is

- Status: unverified
- Steps:
  1. With nothing playing, copied or linked, and the notification centre of
     Windows empty, bring up the panel. Close it, send yourself a
     notification and bring it up again.
  2. Keep it open, start a song, and stop the player again.
  3. Settings, Pages: press the button with the arrow out of a box (`Nu openen` in its
     tooltip) in the rows of Widgets and of Gesprekken.
- Pass:
  - Step 1: the row holds Start, Agenda, Notities and Focus, plus what has
    something on this PC. Meldingen is absent at first and stands in the row
    the second time, shortly after the panel is out, without the open page
    moving.
  - Step 2: the media tab appears and goes without the open page moving. While
    the media page is open it stays until you turn to another page.
  - Step 3: the panel opens on that page.
- Why by hand: real media, real notification access and how the row looks
  while it changes.

### The panel opens where you left it

- Status: unverified
- Steps:
  1. Open the calendar page, let the panel close and open it again.
  2. Quit Notch from its tray icon, start it and open the panel.
  3. Play a song, open the media page and close the panel. Quit the
     player, wait a moment and open the panel again.
  4. Settings, Pages: turn `Verdergaan waar je was` off, choose Start, open
     the calendar page, close the panel and open it.
- Pass:
  - Steps 1 and 2: the panel opens on the calendar.
  - Step 3: it opens on the first icon of the row, because the media page
    has nothing to show any more.
  - Step 4: it opens on Start.
- Why by hand: the tests do this with stand-ins; a real restart and the
  first picture after it only show on the real screen.

## From an icon to its app

### An icon brings the app forward

- Status: unverified
- Steps:
  1. Play a song in Spotify, minimise Spotify, bring up the panel and rest
     the pointer on the small tile on the picture.
  2. Press the tile. Do the same on the media page, and on the tile in the
     list of players.
  3. Close Spotify to the notification area and bring up the panel again.
  4. Play a video in Edge with a second Edge window open, and press the tile.
- Pass:
  - Step 1: the tile grows a little and the tooltip says `Naar Spotify`.
  - Step 2: Spotify comes in front, restored, and the panel closes.
  - Step 3: the desktop Spotify has no button then (a plain picture); the
    Store Spotify starts or shows itself when pressed.
  - Step 4: the window with the video in its title comes forward.
- Why by hand: only a real click gives Windows the right to bring another
  window forward.

### Notifications, clipboard and the app in front

- Status: unverified
- Steps:
  1. With a notification of an app that is already open, press its line on
     the notifications page; then close that app and press again.
  2. Copy text in a browser, open the clipboard page and press the line
     under the preview that names the browser.
  3. On the system page, press the tile above the quick actions.
- Pass: each time the app comes in front (or starts, in the second half of
  step 1) and the panel closes. All of it also works with Tab and Enter, and
  a screen reader reads `Naar` with the name of the app.
- Why by hand: real windows of other programs.
### To-dos and the button that fetches

- Status: unverified
- Steps:
  1. Calendar page: type `todo kaas kopen vrijdag` and press Enter. Type
     `taak bellen vandaag`, press the `Taak` switch in the preview twice.
  2. Tick the box of a to-do, and press it again.
  3. With a calendar added by its link, press the round arrow and rest the
     pointer on it.
  4. Restart Notch.
- Pass:
  - Step 1: the preview says `Taak`; the day gets a small hollow ring after
    its dots, also on the strip of Start.
  - Step 2: the title is struck through and the ring goes once all of that
    day are ticked; the second press brings both back.
  - Step 3: the arrow turns only while fetching, and the tooltip says
    `Bijgewerkt om` with the time, or what went wrong.
  - Step 4: the to-dos and their ticks are still there.
- Why by hand: real files in the data folder and a real feed on the network.
## Waves and bare icons

### The waveform breathes with a loud song

- Status: unverified
- Steps:
  1. Play a loud song with a steady beat and look at the small notch for half
     a minute, then open the media page.
  2. Wait for a quiet passage, then pause.
- Pass:
  - Step 1: no bar stays at the top. The beat stands out and the bars move
    fluently, without jumps.
  - Step 2: the quiet passage is clearly lower. At pause the bars sink into a
    row of dots within a second or two.
- Why by hand: movement over time with real music.

### Icon buttons come up under the pointer

- Status: unverified
- Steps:
  1. On the media, notes, clipboard and files pages, move the pointer over an
     icon button, press it, and walk the buttons with Tab.
  2. Do the same once with a contrast theme.
- Pass: at rest there is only the icon; a round ground comes up softly on
  hover, press and keyboard focus. Play/pause and a switch that is on keep
  their ground. With a contrast theme every button keeps its outline.
- Why by hand: the softness of the change and the system theme.
## Mail

### An account of your own is read, and nothing is changed by itself

- Status: unverified
- Needs: a Gmail, iCloud or Fastmail account with a password made for one
  app, and that mail open on a phone or in the browser.
- Appears: the settings window, a page of the provider in your browser, and
  the panel. Notch contacts the mail server.
- Steps:
  1. Settings, `Mail`: choose the provider, press `Pagina openen` and make
     the password there. Fill in the address and the password and press
     `Verbinden`. Try it with a wrong password first.
  2. Bring up the panel and open the mail page. Compare the senders, the
     subjects and the times with the mail on your phone.
  3. Open an unread message, one from a shop or a newsletter, and one with a
     file. Look on the phone whether they are still unread.
  4. Press the button that marks a message as read, and look again.
  5. Press a link in a message, and the button that opens the browser.
  6. Keep the page open and send yourself a mail.
  7. Turn on airplane mode and turn it off after a minute.
  8. Close the panel, and after two minutes look in Resource Monitor, tab
     Network, whether `notch.exe` still has a connection to port 993.
  9. Search the folder `%LOCALAPPDATA%\Notch` for a part of the password and
     for the subject of a message. Then remove the account.
- Pass:
  - Step 1: the page of the provider is the one where such a password is
    made. The wrong password gives one sentence under the account, and the
    right one says `Verbonden` within a few seconds.
  - Step 2: the same messages, unread ones first, with readable letters.
  - Step 3: text without pictures or pieces of code, and every message is
    still unread on the phone.
  - Step 4: only that message is read.
  - Step 5: each opens in your own browser, at the right place.
  - Step 6: the message appears by itself within a few seconds.
  - Step 7: one sentence says there is no connection, the messages stay, and
    it goes on by itself.
  - Step 8: there is no connection.
  - Step 9: neither is found, and after removing, the page is gone from the
    row.
- Why by hand: the tests use a server of their own. Only a real one shows
  how it signs in, and only a real inbox has mail no test thought of.

### New mail in the background costs next to nothing

- Status: unverified
- Steps:
  1. Switch on the background in Settings, `Mail`, close everything and
     leave the PC alone for an hour. Put it to sleep once and wake it.
  2. Look at the processor time of `notch.exe` in Task Manager before and
     after. Send yourself a mail and open the page.
- Pass: less than two seconds of processor time in that hour, and the new
  message is there as the page opens, also after the sleep.
- Why by hand: it needs a real server that keeps a connection for an hour.

## Updates

### A real update from GitHub, from the dot to the new version

- Status: unverified
- Needs: two versions on the releases page, both with the update check in
  them, and the older one in a folder of your own. The repository has to be
  public.
- Appears: the panel, the settings window, and for a moment no icon in the
  tray while one version passes the app on to the other. Notch contacts
  GitHub.
- Steps:
  1. Switch on `Starten met Windows`, link Claude Code if you use it,
     and type a line in a note.
  2. Leave the PC alone for a little over five minutes. Open the panel and
     look at the gear, then right-click the tray icon and press the entry
     about the new version.
  3. Compare what is new with the release on GitHub. Press the button to
     install, and look at the progress, the tray icon and the panel.
  4. Open the settings again and look at the version. Look in the folder of
     `notch.exe`, and at the note.
  5. Sign out of Windows and in again. Ask Claude Code for the state of
     Notch.
- Pass:
  - Step 2: a small dot on the gear and the entry in the menu, and no
    notification, window or sound before you pressed.
  - Step 3: within a minute Notch is back. No window flashes, and Windows
    asks nothing.
  - Step 4: the new number, `Je hebt de nieuwste versie`, only `notch.exe`
    in the folder without `.old-` or `.update-` behind it, and the line in
    the note.
  - Step 5: Notch starts with Windows, in its new version, and the tool
    still reaches it.
- Why by hand: the tests pass the app on between real processes, but the
  release comes from a folder. Only this shows GitHub itself, and what a
  virus scanner and SmartScreen think of a program they never saw.

### The last release, fetched without a window

- Status: passed on 2027-01-02, with version 1.0.0
- Appears: nothing. The test fetches the last release from GitHub to a
  temporary folder, checks it and puts it in the place of a file that stands
  for the program. Nothing of it is started.
- Steps: run
  `powershell -NoProfile -File scripts/low.ps1 test --lib the_last_release_can -- --ignored`.
- Pass: the run ends with `test result: ok. 1 passed`. That shows that the
  answer and the file of GitHub are what Notch expects of them.
- Why by hand: no test sends anything to the internet by itself.

### An update without internet, and in a folder Notch may not write in

- Status: unverified
- Needs: an older version, as above.
- Steps:
  1. Turn on airplane mode, open Settings, `Over`, and press `Nu kijken`.
     Turn it off and press again.
  2. Press the button to install, and turn on airplane mode while it
     downloads. Turn it off again.
  3. Quit Notch. Copy the older `notch.exe` to a new folder in
     `C:\Program Files`, start it there, and press the button to install.
     Press `Openen op GitHub`.
  4. Quit it and remove that folder.
- Pass:
  - Steps 1 and 2: one sentence says that GitHub cannot be reached. The old
    version goes on, and trying again works.
  - Step 3: it says that it may not write there, Windows never asks for
    admin rights, and the release page opens in your browser.
- Why by hand: a real connection that goes away, and the real rights of
  that folder.
## Settings of Windows that Notch follows

### Time, date and temperature

- Status: unverified
- Steps:
  1. With Notch running, open Windows Settings, `Time & language`,
     `Language & region`, `Regional format`, and choose English (United
     States).
  2. Open the notch: look at the clock, the week, the agenda, the mail list
     and the weather widget (removed and added again).
  3. Set the format back.
- Pass: after step 1 the clock has AM or PM, the month stands before the
  day and the weather is in Fahrenheit, without a restart and with nothing
  cut off. After step 3 it is as before.
- Why by hand: it changes a real setting of Windows.

