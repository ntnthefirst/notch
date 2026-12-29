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
