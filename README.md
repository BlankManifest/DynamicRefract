<p align="center"><img src="docs/images/logo.png" width="112" alt=""></p>
<h1 align="center">DynamicRefract</h1>
<p align="center">A Windows 11 taskbar with a dynamic island in the middle.</p>

![The bar: a coding agent and the music share the island, a timer and the next event sit beside it as bubbles](docs/images/island.jpg)

On an iPhone, whatever is going on lives in one place at the top of the screen, and grows when you want to know more.
DynamicRefract does that for a PC. Your music, your timer, your next meeting, your headphones, a login code and the AI
agents working for you all share the middle of the taskbar, and none of them needs a window to tell you how it is doing.

It takes the place of the Windows taskbar and is one native program written in Rust. It is built on
[Smooth](https://github.com/fursonek/smooth), see [where it comes from](#where-it-comes-from).

> **State: early, and made for one person's desk.** It is in daily use on one PC, so expect rough edges on others and please
> [report them](https://github.com/BlankManifest/DynamicRefract/issues). [Download it here](#getting-it); the Windows taskbar comes back whenever you quit.

## The island

**Two things at once.** Two activities share the island, both readable. The third and fourth become round bubbles beside it.

**Nothing to tell, no space taken.** An activity without anything useful to say, like paused music or an agent that has not
started on anything, is only ever a bubble. The island stays as it was.

**What needs you comes first.** An agent with a question moves to the front. Notifications, login codes, the volume and
headphones that connect take the island for a few seconds, then hand it back.

**Point at it and it grows.** Rest the pointer on an activity and it opens where it is. Click a bubble to bring it to the front.
How long to rest is yours to choose, from 0.3 to 1 second.

**At the top, if you like.** One switch moves the island to the top edge of the screen, like the notch of a phone. It stays in sight there, over
full-screen films too but never over games, and the bar comes when you touch the bottom edge. Right-click the bar and choose
*Turn the notch on*; the same click turns it off again.

![The island hanging from the top edge, with an agent and a download](docs/images/notch.jpg)

| | |
|---|---|
| ![An agent with its last steps, how long each took, and what it has done in all](docs/images/agent.jpg) | ![The player with playlist, shuffle, repeat and a heart for Liked Songs](docs/images/player.jpg) |
| **Agents, step by step.** What an agent in T3 Code or Claude Code is doing now, its last steps, and how much it has run and changed. | **A player worth opening.** Cover, album, seeking, shuffle and repeat. With Spotify connected also the playlist, the next three songs, a heart for Liked Songs, and a plus that puts the song in one of your playlists. |
| ![An agent asks whether it may run a command, with buttons to allow or deny it](docs/images/answer.jpg) | ![A question from an agent with three answers to choose from](docs/images/question.jpg) |
| **Answer an agent where it asks.** Read the whole command, then allow or deny it, without looking for its window. | **Or pick an answer.** What cannot be answered from here opens the right place with one click. |
| ![AirPods with the levels of both sides and the case](docs/images/headphones.jpg) | ![A message, readable in full, with buttons to open or dismiss it](docs/images/message.jpg) |
| **Headphones.** They show up when they connect, with the charge of each side and the case for AirPods, which also stays on the bar as a small widget. When they are not connected, a click on it connects them. They warn at 20 % and again at 10 %, and tell about how long they will last. | **Messages in full.** Read a notification to the end where it appeared, then open it, dismiss it, or mute the app it came from. |

**What takes a while** is in the island too: downloads with the time that is left, files the Explorer copies, and builds and tests
started from a terminal or an editor, with a word when they are done or have failed.

**Music without opening anything.** Scroll over the song to skip it, click the moving lines to pause. If you switch on *Lyrics*, the line being
sung is in the island.

**Calls.** Events from your calendar that have a link to Zoom, Meet, Teams and others get a *Join* button ten minutes before, and move to the front
for the last five. While a program listens to your microphone, a small light beside the island says so. One click mutes it for all programs, and
after the call it is on again by itself.

## The rest of the bar

These come from Smooth, and are part of the program:

- **The bar:** islands for apps, date and weather, memory, processor, disks, network and more. Drag them into any order. It can stay,
  hide, or only hide while a window reaches it, on one screen or all of them.
- **App icons** with the badges programs give them, previews of their windows even when minimised, and room to drag a file over one to bring its window up.
- **Start and search** with the Windows key: apps, settings, files, sums, and shortcuts like `timer 10`.
- **What you copied** with <kbd>Win</kbd>+<kbd>V</kbd>, pictures included, and screenshots that wait in the island to be dragged into a chat.
- **Alt+Tab** with live windows: type to filter, press a number to jump.
- **Quick settings:** Wi-Fi, Bluetooth, sound, a volume for each app, brightness, and the icons of background programs.
- **AI plan limits:** how much is left of each plan, and when it starts over.
- 16 languages, a dark and a light theme, colours from the wallpaper, and names for screen readers.

<details>
<summary>Keys</summary>

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app |
| <kbd>Win</kbd>+<kbd>B</kbd> | the icons of background programs |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |

Each of them can be handed back to Windows under *Settings → Shortcuts*.
</details>

## Getting it

1. You need Windows 11 on x64. Download `DynamicRefract.exe` from the [latest release](https://github.com/BlankManifest/DynamicRefract/releases/latest). It is one file, with nothing to install.
2. Open it. It is not signed, so Windows may say it protected your PC: choose *More info*, then *Run anyway*. If you would rather not, read the code and
   [build it yourself](#building-it). Each release comes with a checksum and a proof that GitHub built it from this code.
3. A short welcome asks whether to replace the taskbar and take the Windows key.

**To go back,** right-click the bar and choose *Quit*. The Windows taskbar is there again. New versions are offered by the island itself.

From a terminal it also knows:

```
DynamicRefract.exe --try        beside the Windows taskbar, no keys taken
DynamicRefract.exe              the real thing
DynamicRefract.exe --quit       ends it, and the Windows taskbar is back
DynamicRefract.exe --restore    brings the Windows taskbar back, if all else fails
```

Settings live in `%LOCALAPPDATA%\DynamicRefract`.

**If you use Smooth,** you can keep it. Both have their own settings, and DynamicRefract starts with a copy of yours. Starting one takes the
place of the other, so going back is one double-click.

### Building it

With [Rust](https://rustup.rs) and the C++ build tools of Visual Studio:

```
git clone https://github.com/BlankManifest/DynamicRefract
cd DynamicRefract
cargo build --release -p smooth-shell
```

The program is then `target\release\DynamicRefract.exe`.

### Connecting Spotify

Playing, skipping, shuffle and repeat work without this, with any player. The playlist and Liked Songs are only known to
Spotify itself, which asks for a Premium account and an app of your own. That takes a few minutes, once:

1. Open *Settings → Home panel → Spotify* and press *Open*. On Spotify's page, make an app and tick *Web API*.
2. As its redirect URI, paste the address the settings show: `http://127.0.0.1:43110/callback`.
3. Copy the app's *Client ID* into the settings. The client secret is not needed.
4. Press *Connect* and agree in the browser. Spotify asks again after about six months.

Playlists that Spotify makes itself may not tell their name. If you connected before the next songs and playlists were there, press *Sign in again* once.

### Answering agents

Questions from **T3 Code** can be answered right away. Its own command line does the answering, so nothing has to be set up. It takes one
question at a time with one answer; anything else opens T3 Code.

Permissions come from **Claude Code**, in a terminal, in the Claude app, or inside T3 Code. Switch on *Settings → Home panel → Answer Claude Code
from here*. That adds a [hook](https://code.claude.com/docs/en/hooks) to `~/.claude/settings.json`, and switching it off takes the hook out again. The
usual dialog still appears, and whichever is answered first counts. A command that is too long to show in full, or that has invisible
characters in it, can only be answered where it was asked.

## Safe to try

- What the Windows taskbar was like is written down before it is hidden. A second, tiny process puts it back if the
  program quits, crashes or is killed.
- No system file is touched, nothing is injected into other programs, and no administrator rights are needed.

## What it costs

A taskbar should not be felt. Nothing runs while nothing happens, and Windows' own compositor does the moving.

Measured in daily use on a laptop with a Core Ultra 7 155H and one 2560×1600 screen, Windows 11, December 2026:

| | |
|---|---|
| Program file | 5 MB |
| Private memory | 38 MB, and 2 MB for the process that guards the taskbar |
| Processor with music playing and an agent at work | 2–4 % of one core of 22, most of it for the sound wave |
| Reading what the agents do | 5 ms, and only when something has changed |

With no music, the author of Smooth measured 0.4–0.9 % of one core for the same shell on a desktop PC.

## Privacy

No telemetry and no account. These leave your computer, and all but the first only once you switch them on:

| | |
|---|---|
| New versions | a question to GitHub a few times a day; can be switched off under *Settings → About* |
| Spotify | which song is playing, what comes next, its cover, whether you like it, and your playlists, from and to your own account |
| Lyrics | title, artist and length of the song, to [lrclib.net](https://lrclib.net); not for what a browser plays |
| Weather | the town you typed, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page |
| Calendars, AI plan limits | the addresses you add |

These stay on it:

- **Agents** are read from the files T3 Code and Claude Code keep on your computer: titles, states, and the kind of each step with the
  name of its file or command. Of what is said only the question or the command an agent is waiting on. Each of the two has a switch under *Settings → Home panel*.
- **Downloads** are seen in your Downloads folder. Browsers built on Chromium are asked how large the file is going to be: from their history only the
  entries of downloads that are under way are read. This too has a switch.
- **The Spotify sign-in** is stored encrypted for your Windows account. The program never sees your password.
- **AirPods** announce their charge over Bluetooth, and the program listens while they are connected.
- **What you copy** is kept in a list that is encrypted for your Windows account; pictures are ordinary files. What a password manager copies is never kept, and
  what looks like a password is left out too. That is a guess, and can miss one.
- **The microphone** is never listened to. Windows says which programs use it.
- **Login codes** are found in notifications on your computer and are not written to the disk unless you pin one.

## Known limits

- Windows gives virtual desktops, Win+Tab, night light and casting no public interface, so those stay with Windows.
- On some PCs Windows shows plain black where live glass should show what is behind it. *Settings → Appearance → Background → Wallpaper* looks
  the same over the desktop, and costs less.
- While a program that runs as administrator is in front, the Windows key and Alt+Tab behave as usual.
- Ordinary chats in the Claude app cannot be seen, only Claude Code, in a terminal or in the app.
- Noise cancelling of AirPods cannot be switched. Windows only lets a driver speak to them that way, and this program installs none.
- Permissions of agents in T3 Code that are not Claude can be seen, but only answered there.
- Builds tell how long they have been going on, not how far they are. Those an agent runs belong to the agent and are not shown twice.
- Touch screens and ARM64 have not been tried.

## Plans

- A bar that shrinks to something small when it is not needed.
- A liquid glass look.

## Where it comes from

DynamicRefract is a fork of **[Smooth](https://github.com/fursonek/smooth)** by [fursonek](https://github.com/fursonek) and its contributors,
who built the shell this stands on: the bar, Start, Alt+Tab, the clipboard, the glass and the springs.
If you want a calm, finished-looking taskbar for Windows 11, start there.

What this fork has added since December 2026: the island with several activities, agents step by step, notifications and the player that grow out of
the island, the notch, answering agents, downloads and builds, headphones, Spotify, lyrics, calls, and running as a program of its own beside Smooth. Badges, minimised previews, dragging onto apps and several fixes were proposed
for Smooth by others; their names are on the commits. Problems with this version belong
[here](https://github.com/BlankManifest/DynamicRefract/issues), not with Smooth.

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it.
Those two and the names in the code still say *Smooth* in many places, so that its improvements can be brought in easily.

## Licence

[GNU GPL, version 3](LICENSE), like Smooth. The crates `motion`, `shapes` and `compose` are also available under MIT or Apache 2.0.
The pictures of AirPods are from [AirPodsDesktop](https://github.com/SpriteOvO/AirPodsDesktop) (GPL-3.0), which also showed how to read their charge.
Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Not affiliated with Microsoft, Apple, Spotify, Anthropic or T3 Code. The names belong to their owners. The pictures on this page are drawn by the
program itself, with made-up data.
