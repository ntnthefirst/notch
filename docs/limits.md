# What Windows does not let Notch do

Notch is a plain program: no installer package, no admin rights, and only
the documented parts of Windows. A few things cannot be done that way.
Each is listed here with what Notch does instead.

New entries go at the end. An entry says what is not possible, why, and
what happens instead, in that order.

## Notifications arrive with a delay

Windows tells only programs that are installed as a package when a
notification comes or goes; for Notch the request is refused (error
`0x80070490`, seen on Windows 11 build 26300).

Instead Notch asks Windows for the list of notifications at a fixed pace:
every 3 seconds while their page is on screen, and every 15 seconds while a
focus session holds them back. A notification can therefore show up to
3 seconds late on its page. Apart from that the list is looked at once
each time the panel opens, only to see whether there is a notification:
that decides whether the page stands in the row, and nothing of the list
is kept. At any other time nothing is asked, to keep Notch light: the page
catches up when it opens, and the small notch does not announce
notifications.

Every time reading starts, Notch asks for the reports again. When Windows
gives them and one has been seen to arrive, they are used and the list is
only asked for once a minute, to notice when the reports stop.

## Holding and muting notifications count inside Notch only

Windows offers no way for another program to hold back or silence its
pop-ups. "Hold notifications" and muted apps therefore only change what
Notch shows.

## The temperature unit follows the measurement system

Windows offers programs no separate setting for temperature. The weather
widget shows Fahrenheit when the region is set to the US measurement
system, and Celsius otherwise. A weather widget added before this was so
stays in Celsius until it is removed and added again.

## The Explorer entries are under "Show more options"

The first level of the right-click menu of Windows 11 is open only to
programs that are installed as a package.

Instead the three entries of Notch are in the classic menu, which opens with
"Show more options" or with Shift and a right-click. They are only there
after you switch them on in the settings.

## Screen sharing is not noticed

Windows has no documented way for a program to learn that another program
shares or records the screen.

Instead Notch stays away while Windows is in presentation mode and while a
program fills the whole screen: the closest signals there are. A screen
that is shared from an ordinary window is not noticed.

## The preview with Space is an enlarged thumbnail

Windows has no public way for a program to show a file the way a quick
look would.

Instead Notch asks Windows for the thumbnail of the file, as large as it
gives it, and shows that. A file whose kind has no thumbnail shows its
icon.

## Merging PDFs leaves forms and bookmarks behind

Windows can draw the pages of a PDF but cannot edit one, so Notch puts the
pages into the new file itself.

It takes every page with what the page needs to look the same. What
belongs to the document as a whole stays behind: bookmarks, the table of
contents and fillable form fields. A link to a page that is not in the
same result does nothing.

## Usage limits of AI tools are not shown

Claude Code, the Claude desktop app and Codex keep no documented file or
local service from which another program may read how much of a limit is
used.

Instead Notch shows only what these tools report to it themselves, such as
a session and a question that waits for you. It does not read their
private files and does not take over their status line.

## Converting a video does not use the graphics card

The encoders of graphics cards refuse small and unusual sizes, and a test
program that used one often failed to close, so Notch lets the processor
do this work, which takes longer on a long video.

## A video does not become a GIF

Windows has no part of its own that makes a good moving GIF out of a
video, so Notch offers MP4 and the sound of the video instead.

## A screen reader does not follow the caret in a text field

Notch draws its own text fields, so Windows knows nothing about the text in
them. To let a screen reader read by letter, word or line and follow the
selection, a program has to offer a second description of its text next to
the one of its controls. Notch does not offer that one yet.

Instead a screen reader gets the name of a field and all of its text, hears
when it changes, and can replace it. It says the keys you type by itself.

## Protected video stays black in the live picture

Windows leaves a video that is protected against copying out of every
picture it makes of a window. Notch cannot see that it happens, so the
media page says it beside every live picture.

## Glass blurs what lies behind it, but does not bend it

Windows draws the blur behind the panel itself and gives a program no
picture of what lies there. So Notch cannot bend the backdrop at the edges
of the glass, as real glass does. The only other way is to record the
screen all the time, which Notch does not do.

Instead the glass has a tint, a little grain, and edges that do not depend
on the backdrop. The tint is strong on purpose, dark in the dark look and
bright in the light one: text has to stay readable over a white window and
over a black film alike.

## There is no glass before Windows 11

Windows 10 has no documented way for a program like this to get the blur.
There the panel is always solid. It is also solid on Windows 11 while
transparency effects are off, in battery saver, under a contrast theme, and
in a session that is shown on another PC, also when you chose glass.

## A minimised window has no live picture

Windows keeps no picture of a window that is minimised. Notch says so in
the place of the picture, and shows it again once the window is back.

## Notch cannot switch the output

Windows has no documented way for a program to choose which device plays.

Instead the media page shows the device that plays, and a click on it
opens the page of Windows Settings where you choose another one.

## A calendar that was added by its link can only be read

A link to a calendar gives a copy to read. It has no way to change an
event, and no way to say that something changed.

So Notch shows those events without a pencil or a bin, and fetches the
calendar again every so often. Something that was just added elsewhere
shows after the next time, or at once with the round arrow on the calendar
page. Your own events live in Notch and can be changed there.

## Muting inside a call app is not seen

Windows says which app uses the microphone, but not whether you muted
yourself in Teams, Zoom or Meet.

Instead the button on the calls page mutes the microphone of Windows, which
every app hears. The button of the app itself keeps its own state.

## A refusal can only be undone in Windows Settings

Once the user said no to reading notifications, Windows does not ask again.

Instead the notifications page says that reading is off and offers to look
again after the user switched it on in Windows Settings.

## Checklist items that do not fit

Checklist items that do not fit on a card cannot be ticked from the page.

## A phone does not get folders

A browser on a phone downloads files one by one, and has no way to take in
a folder.

Notch leaves folders out and says so. Turned into a ZIP on the same page
they do go along.

## The connection to a phone is not encrypted

A phone only trusts a secure page whose certificate comes from a known
authority, and none gives one to a PC on a home network. A certificate of
its own would put a warning on the phone that teaches the wrong habit.

Instead the link holds a long random secret, sharing runs only while its
code is on the screen, and the page says plainly that others on the same
network can look in.

## The system page leaves a screen out if it cannot be dimmed

Many beamers, televisions and docks do not let a PC set their brightness,
and Windows offers no other way to dim them. Such a screen gets no slider;
change it with its own buttons.

## The app in front may show a plain tile

Windows gives the panel only the file name of the program in front, and an
icon can be read only from the whole path. Above the quick actions and in a
nudge such an app shows its maker's mark where Notch has it, and a plain
tile otherwise. The order of apps you use often is kept while Notch runs
and starts fresh after a restart.

## A download counts as done when nothing holds it any more

Windows says that a file appeared or got another name, not that a download
is complete. Notch takes it as done when a browser gives the file its final
name, or when a new file has stopped growing and no program holds it. A
program that writes a file in pieces with pauses between them can be
offered too early; opening it then shows what is there so far.

What appears in the Downloads folder without a browser, such as a file you
copy there, looks the same and is offered as well.

## The open document of Office is that of one window

Windows knows one running Word, Excel or PowerPoint by name. When you have
the same program running twice, which is rare, the one that started first
answers, also when the other is in front. A document that only exists in
the cloud, or that has changes you did not save, gives no PDF: Notch says so
and opens the tray. It never saves a document for you.

## The address for AI tools is open to every program on this PC

A program cannot keep an address on the PC to one Windows account: every
program on it, of every account, can connect to `127.0.0.1`. It could also
take the port while Notch is closed, and then a linked tool would send it
the key.

Instead every request has to carry a random key of 256 bits, requests that
come from a web page are refused, and what can be reached is small: the
tools never touch the clipboard, notes, calendar, notifications or files.
Notch keeps the key encrypted. The tools do not: it is readable in their
settings files, and in the copies Notch puts beside those before a change.
A new key makes the old ones worthless.

The connection is plain HTTP. It never leaves the PC.

## A tool at the address does not say in which folder it works

A program Notch starts knows its folder; a request to an address does not
carry it. When exactly one session of that tool is known through its hooks,
what the tool says is shown there. With more than one, it gets a row of its
own without a project rather than a guess.

Notch speaks the revision of the protocol of 2025-11-25 and older ones. A
tool that only speaks a newer one is refused. An answer that was broken off
halfway cannot be picked up again; the tool asks anew.

## A settings file made by linking stays after unlinking

Linking an AI tool that has no settings file yet has to create one. Notch
never deletes a settings file, also not one it created: by then the tool may
count on it.

Instead unlinking takes everything Notch added out of the file, so it stays
behind, empty of anything from Notch.

## A picture cannot be dragged out of the clipboard history

Other programs take a dragged picture as a file. The history lives in
memory only, and writing a picture to disk to drag it would break that.

Choose the picture and press Enter, or click it: it is put back on the
clipboard and pasted.

## Text marked as private cannot be pasted into Notch

Password managers mark what they copy, so that clipboard histories leave
it alone. Notch does not read such text at all, also not when you paste it
into one of its own fields: a note, for one, is saved as a plain file.

Pasting it in any other program works as always. In Notch it has to be
typed.

## Not every icon leads to its app

Windows offers no way to show a program that has hidden itself in the
notification area without a window, and a bare file name such as
`Spotify.exe` is not enough to start it. It also does not say which window
an AI tool runs in.

Instead an icon is only a button while the app has a window or an app id
that the Start menu knows. Without either it is a plain picture. The
sessions of AI tools have no button.

## Which window an icon leads to is a best guess

Windows does not say which window of a program plays a song or sent
something.

Instead Notch takes the window of that program whose title mentions the
song, and otherwise the one that was in front last. For a browser that can
be a window with another tab in front.

## Mail of Outlook.com and Microsoft 365 cannot be read

Since September 2024 Microsoft takes no name and password from a mail
program, also not a password made for one app. It wants a sign-in on its
own page, for a program that is registered with Microsoft. Notch is not.

Instead the settings say so when you choose Outlook, and ask for nothing.
The mail client can already sign in with what such a page gives
(`XOAUTH2`), so only the sign-in itself is missing.

## A message shows as plain text

A mail can be a web page with its own pictures, colours and code. Showing
it as one takes a browser inside Notch, and fetching its pictures tells the
sender that and when you read it.

Instead Notch turns a message into text. Pictures are left out, files are
named but not fetched, and a link shows which site it leads to and opens
only when you press it. Of a very long message only the start is fetched,
and the page says so. The button in the corner opens the mail of Gmail,
iCloud and Fastmail in the browser for the rest.

## Notch does not sync with an iPhone itself

Apple gives Windows programs no way to reach the calendar on a device.

Instead Notch works with the iCloud account behind it: what you add in
Notch shows on the iPhone and the other way round, as soon as both have
spoken to iCloud. It takes an app password that you make yourself at Apple;
your usual password is refused there. Changing your Apple password ends
all app passwords.

## Google and Microsoft calendars can only be read

Both let other programs write only after a sign-in that the maker of the
program has to register with them, and Google lets no password in at all.
Notch does not have that sign-in.

Instead it reads them through the secret iCal address of Google Calendar or
the published ICS link of Outlook. Whoever has such a link can see the
calendar, and a school or company can turn it off. New events made
elsewhere appear only when Google or Microsoft updates the link, which can
take hours.

## A repeating event of an account is not changed from Notch

Changing one appointment of a series touches the whole series on the
server. A mistake there would reach all your devices, so Notch shows such
events and leaves changing them to the calendar app of the provider.

## Two changes at once: the server wins

When an event was changed on the server after Notch last saw it, that
version stays. Yours is not thrown away: it becomes an event of your own in
Notch, with a note that says so.

## An account keeps a window of time

Notch fetches the events from a year back up to three years ahead. Older
and later ones stay on the server and do not show.

## A calendar server at home cannot be added

Notch only contacts public addresses over HTTPS with a valid certificate,
so that nothing can send your password astray. A Nextcloud that is only
reachable inside your own network, or with a certificate of its own making,
is refused.

## A to-do stays on this PC

A calendar server such as that of iCloud takes events only, and Apple keeps
its reminders out of reach of other programs.

Instead a to-do is always kept in Notch, also when new events go to an
account.

## An update proves where it comes from, not who made it

Windows can only tell who made a program when it is signed with a
certificate, and Notch has none.

Instead Notch takes a new version only from its own page on GitHub, over
HTTPS, and only when its size and its SHA-256 are the ones GitHub gives for
it. That proves that the file is the one GitHub offers. Whoever gets into
the GitHub account of Notch could offer another one. Nothing installs
before you press the button, and Windows may warn about a copy that you
download yourself.

## Losing power in the middle of an update

Windows lets nobody replace a program that runs, so an update renames two
files: the old version steps aside, and the new one takes its name. Windows
has no way to do both at once.

Everything that fails is undone, and what an interrupted update leaves
behind is removed the next time Notch starts. The same goes for an old
version that is still in use, as by the Claude desktop app, which runs a
`notch.exe` of its own until it closes.

Only when the PC stops exactly
between the two names there is no `notch.exe`. The old version is then
beside it as `notch.exe.old-` with sixteen letters and digits. Give it back
its name `notch.exe`, and everything works as before.

## Notch does not update itself where it may not write

Changing files in a folder such as `Program Files` takes admin rights, which
Notch never asks for.

Instead the settings say so and open the release page, where you download
the new version yourself.
