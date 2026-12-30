<h1 align="center">SleekTB</h1>
<p align="center">A glass taskbar for Windows 11: a floating bar of islands, and one pill that grows into whatever you need.</p>
<p align="center"><a href="https://github.com/cxmt-stack/SleekTB/releases/latest">Download</a> · <a href="CHANGELOG.md">What is new</a> · <a href="#credits">Credits</a></p>

![The bar, with a red number on apps that have new notifications](docs/images/bar.png)

SleekTB takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program written in
Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **Built on [Smooth](https://github.com/fursonek/smooth) by fursonek.** SleekTB is Comet's edition of Smooth, with many
> features added on top. Everything Smooth does, SleekTB does too. See [Credits](#credits).

## What SleekTB adds

**Start and search**
- The Start button and the Windows key open search right out of the apps island. The pill in the middle opens it too.
- **Recent apps**: the apps you opened last, above your recent files. **Clear** empties either list, and a right click takes
  one item off. Nothing is deleted.
- **Red notification badges** on apps, on the bar and in Start. They count the notifications an app sent since you last used
  it, and go away when you switch to it.

**Windows**
- **Peek**: point at the picture of a window above its app, and that window shows where it is while the others turn to glass,
  as on the Windows taskbar. Moving away ends it at once.
- **Show desktop** also takes down games and other full-screen apps, and brings everything back on the next press.
- **Window tiling** with Ctrl+Alt+G, and **nine workspaces** (Win+Alt+1–9) that open a set of apps already arranged.
  Win+Alt+0 opens everything from last time. A workspace can be emptied again.
- **Six Alt+Tab styles** (Grid, Ribbon, Carousel, List, Map, Icons), with a preview in the settings.

**Copy text from the screen**
- **Win+Shift+T** lets you draw a box over anything, a picture, a video or a game, and copies the text in it. Every
  screenshot also has a *Copy text* button. The text is read by Windows on your PC; nothing goes online.

**Music**
- A **full-size player with synced lyrics** from lrclib.net. The lines glide along as the song plays, and long lines wrap.

![The player with synced lyrics](docs/images/player.png)

**Discord**
- A **Discord call panel**: mute, deafen and hang up in Discord itself, and pick Discord's microphone and speakers with a right
  click. A step-by-step guide in the settings sets it up with an app of your own.

![The Discord call panel](docs/images/voice-discord.png)

**The home panel**
- Notes, a calculator and email (Gmail, iCloud, Outlook and others over IMAP) next to the stash, to-dos, alerts and calendar.
  A click on the clock opens it.

![The home panel](docs/images/home.png)

**The look**
- A **roundness** slider, from the pill to a box with soft corners.
- Glow dials for volume and brightness, white pointers drawn to match, and the desktop's right-click menu in the same glass.
- Drag islands, the pill too, along the bar. Drag the settings window wherever you like. While the settings are in use they
  keep an icon after your apps.
- A downloads ring on the bar, and a pill for calls.

![Appearance settings](docs/images/settings-look.png)

**Starting and staying**
- *Start with Windows* uses a task that runs the moment you sign in, so the Windows taskbar is barely seen.
- **Updates from this repository only.** *Settings → About → Check for updates* looks here, and *Install* puts the new
  version in place within a second or two. *Update automatically* does that by itself a few times a day; it is off until you
  switch it on, and never updates during a game.

![Start, with recent apps and badges](docs/images/start.png)

## Getting it

Download `SleekTB.exe` from the [latest release](https://github.com/cxmt-stack/SleekTB/releases/latest). It is one file:

```
SleekTB.exe --try        beside the Windows taskbar, no keys taken
SleekTB.exe              the real thing
SleekTB.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows SmartScreen may warn the first time: choose **More info → Run anyway**. Each release is built
here on GitHub from this code, with a checksum and a proof of where it was built.

`--quit` ends it and `--uninstall` removes it, with everything it added elsewhere. Settings, notes and the rest live in
`%LOCALAPPDATA%\Smooth` (the folder keeps the original name, so that nothing is lost). Needs Windows 11 on x64.

**Updates** are checked before they go in: the file must come from this repository's releases, match the checksum GitHub
keeps, and start as SleekTB of the new version. If it does not start, the old one takes its place again.

**Your taskbar always comes back.** What the taskbar was like is written down before it is hidden, and a tiny second process puts
it back if SleekTB quits, crashes or is killed. No system file is touched and no administrator rights are needed. If all else
fails: `SleekTB.exe --restore`.

To build it yourself, get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, and run `cargo build --release`; the
program is then in `target\release`.

## Privacy

There is no telemetry and no account. SleekTB talks to the network only for what you ask for or switch on:

| | |
|---|---|
| New versions | when you press *Check for updates*, or a few times a day with *Update automatically*, to [GitHub](https://github.com/cxmt-stack/SleekTB/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| Lyrics | the title, artist and length of the song, to [lrclib.net](https://lrclib.net) |
| Email | your mail server, over an encrypted connection |
| Discord | Discord on your PC, through its local connection, and discord.com once to sign in |
| Calendars | the `.ics` addresses you add |
| GitHub activity | your public contributions page, once you enter a user name |
| AI plan limits | the `https://` addresses you add, if any |

Passwords, the Discord client secret and Discord's sign-in tokens are kept in the Windows Credential Manager on your PC, never
in a file. Login codes found in notifications stay in memory unless you pin one. The clipboard list is a folder on your PC and
nothing else, and it leaves out what password managers mark as private.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs.
- Badges count notifications, so an app shows one only if its notifications are on in Windows and in the app.
- Peek uses a function of Windows that is not documented. If a Windows update takes it away, the pictures simply stop peeking.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.

## Credits

- **SleekTB** is made by **Comet** · GitHub [cxmt-stack](https://github.com/cxmt-stack) · Discord **@cxmt**
- **Built on [Smooth](https://github.com/fursonek/smooth) by fursonek** and its contributors. The bar, the pill, the glass, the
  guard that gives the taskbar back and much more are their work, and their history is kept in this repository. Thank you for
  making it free software.
- Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0. Lyrics from [lrclib.net](https://lrclib.net).

## Licence

SleekTB, like Smooth, is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in
anything, under MIT or Apache 2.0.

SleekTB is an independent project, not affiliated with or endorsed by Microsoft, Discord or the authors of Smooth. Windows is a
trademark of Microsoft.
