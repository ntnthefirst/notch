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

### A test profile runs on the visible desktop when told to

- Status: unverified
- Needs: a dev build.
- Appears: nothing yet, because the panel has no window at this stage. Once
  it has one, this check shows the test panel at the top centre of the
  screen, and this entry must say how long and how to close it.
- Steps:
  1. Run:
     ```powershell
     $run = Start-Process target\debug\notch.exe -Wait -PassThru `
         -ArgumentList '--test-profile', 'target\manual\profile', '--allow-visible'
     $run.ExitCode
     ```
- Pass: the exit code is `0`.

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

## To your phone

### Files go to and from a real phone

- Status: unverified
- Needs: the page in Notch that starts sharing and shows the code. It does
  not exist yet: so far there is the server, the page the phone opens and
  the code itself, with nothing on the PC to start them. Until then this
  check cannot be done. When that page is built, step 2 must name the
  exact clicks.
- Appears: the first time sharing starts, a Windows Firewall prompt that
  asks whether Notch may be reached from the network. It stays until you
  answer it. After that only the sharing page of Notch, for as long as you
  keep sharing on. On the phone: the page in its browser.
- Steps:
  1. Put the PC and the phone on the same Wi-Fi network, one you trust.
  2. In Notch, start sharing with one small file offered to the phone.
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
  10. Leave PC and phone alone for ten minutes, with the phone page open.
  11. Start sharing again and reload the old page on the phone.
- Pass:
  - Step 4: the camera reads the code at once, from a normal distance.
  - Step 6: the file on the phone is the same as on the PC.
  - Step 7: each file shows its progress and ends as sent. Both are in the
    folder for received files, under their own names and whole. No file
    ending in `.part` is left.
  - Step 8: the photo is there twice, the second as `name (2).jpg`. The
    first is untouched.
  - Step 9: the phone says sending failed. Within half a minute the folder
    holds no new file and no `.part` file.
  - Step 10: sharing stops by itself, and the phone page says that sharing
    has stopped.
  - Step 11: the old page gets no answer, because every session has its own
    link.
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
the notifications (error 0x80070490). So Notch asks for the list every 3
seconds. The checks below are written with that in mind.

### A call in Teams is seen from start to end

- Status: unverified
- Needs: the calls page in Notch. It does not exist yet: so far there is
  the detection, with nothing on screen to show it. When the page is
  built, the steps must name the exact clicks. Also a Teams account and a
  microphone.
- Appears: Notch with its calls page, and Teams with a meeting, for as
  long as the meeting lasts.
- Steps:
  1. Start Notch. In Teams, start a meeting with "Meet now", microphone
     on, camera off.
  2. Turn the camera on in Teams, wait a few seconds, turn it off again.
  3. Put another window in front and minimise Teams. In Notch, click
     "return to call".
  4. Leave the meeting.
- Pass:
  - Step 1: within about a second Notch shows a call in Teams, counting
    from the moment the meeting took the microphone, with the camera off.
  - Step 2: the camera state in Notch follows, on and off.
  - Step 3: the Teams window is restored and comes in front.
  - Step 4: the call goes away after the short grace period.
- Why by hand: the tests feed made-up records and windows to the
  detection. A real meeting, the records Windows writes for it and the
  window Teams opens are not covered by any of them, and bringing a window
  in front is never done in a test.

### A call in Meet is seen in a browser

- Status: unverified
- Needs: the calls page in Notch, as above. A Google account and a
  microphone.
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
- Needs: the calls page in Notch, as above.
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
- Needs: the notifications page in Notch. It does not exist yet: so far
  there is the reading and the model, with nothing on screen to show them.
  When the page is built, the steps must name the exact clicks.
- Appears: the notifications page of Notch. Possibly, only after your
  click in step 2, a question from Windows whether Notch may read your
  notifications; it stays until you answer. And the Settings app of
  Windows, which you open yourself in step 3.
- Steps:
  1. Start Notch and open the notifications page. Do not click anything.
  2. Only if the page says that Notch may not read your notifications
     yet: click the button to allow it, and answer yes if Windows asks.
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
- Needs: the notifications page and the focus page in Notch, as above.
  WhatsApp Desktop or Outlook, and someone to send a message.
- Appears: the notifications page of Notch, the banner Windows itself
  shows for each message, and the app you click through to.
- Steps:
  1. With WhatsApp not in front, have someone send you a message. Or
     send yourself a mail in Outlook.
  2. Click the notification in Notch.
  3. Mute that app in Notch, receive another message, then unmute it.
  4. Turn hide-content mode on, look, and turn it off again.
  5. Dismiss one notification in Notch, then open the notification
     centre of Windows.
  6. Start a focus session, receive a message, and end the session.
  7. Search the data folder of Notch for a word from one of the messages.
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
  - Step 6: nothing new is shown during the session, and the session
    counts one held notification. It appears when the session ends.
  - Step 7: no file holds the word.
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
- Needs: a build in which the panel puts its icon in the tray. Until then
  this check cannot be done.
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

### The panel never gets a taskbar button

- Status: unverified
- Needs: a build in which the panel has its window.
- Appears: the panel at the top centre of the screen, until you close it.
- Steps:
  1. Start `target\release\notch.exe`.
  2. Look at the taskbar, press Alt+Tab, and press Win+Tab.
  3. Open the panel and look again.
- Pass: the logo is nowhere on the taskbar as a button, and the panel is
  not among the windows of Alt+Tab or Win+Tab, open or closed. The logo
  only shows in the tray.
- Why by hand: the taskbar belongs to the visible desktop.
