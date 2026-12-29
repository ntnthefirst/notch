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
