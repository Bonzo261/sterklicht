<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-original.png" alt="Sterklicht" width="380">
  </picture>
</p>

<p align="center">
  <b>Lighting desk software for small theatre productions.</b><br>
  For Windows and Linux, with touchscreens, a tablet, a Behringer BCF2000, an Elation MIDIcon and an Elgato Stream Deck.
</p>

<p align="center">
  <a href="README.md">Nederlands</a> · <b>English</b>
</p>

![Sterklicht: the Programming screen](site/img/en/programmeren.webp)

Sterklicht is made for a performance with one operator and 1 to 4 universes
(it can handle 16).
The program runs on an ordinary PC or laptop and sends DMX to your nodes over
Art-Net or sACN, or directly through a USB-DMX adapter. It works like a large
lighting desk (command line, programmer, cue list with tracking), but without
a thick manual: the **?** button shows you on every screen what a button does.

The program speaks Dutch and English. You choose the language on the welcome screen
or under **Settings** › **Program** (in Dutch: **Beheer** › **Programma**).

## What it can do

**Setup**
- Patch with the built-in [Open Fixture Library](https://open-fixture-library.org): hundreds of fixtures, including moving heads, searchable by make, name, type and number of channels. You can make your own fixtures.
- Import and save manufacturers' profiles (GDTF) and complete lighting plans (MVR, from Vectorworks or grandMA3, for example).
- Plan view of the stage with bars, bridges and towers, and **Live light**: see where the light falls, in colour.
- **3D view** of the stage with beams, gobos, scenery and shadows, live with cues and effects. Aim moving heads by tapping a spot.
- Print a patch list with addresses, DIP switches and a stage plan.
- **RDM**: find fixtures remotely, make them flash (identify) and set their address, mode and name, through an Art-Net node or an Enttec DMX USB Pro with RDM.

**Programming**
- Command line (`1 thru 4 @ 70`), keypad, tiles or a list with colour codes, and an encoder bar.
- Groups and presets as tiles; presets by reference: change a preset and all cues that use it change too.
- **Presets** tab: groups, colour, position and beam in grids with fixed places.
- Colour wheel, Lee gel colours, pan/tilt pad.
- LED strips and LED bars with a separate colour for each pixel, and effects that run across them.
- Effects: waves (sine, sawtooth, …) and step chases, in cues and on submasters, also in time with the music.
- Photos, GIFs and videos across your fixtures and LED strips.
- **Oops**: undo up to 50 steps.

**Run**
- Cue list with tracking, fade in/out and delay, GO / Back / Pause, and editing cues in the list.
- Cues on timecode (MTC, LTC, Art-Net) or at a time of day, and starting them over OSC or MIDI Show Control.
- Submasters, grandmaster and blackout, also on the playback bar at the bottom of every screen.
- Backup computer: a second computer follows along and takes over the light if the first one fails.
- Macros: several actions with waiting times under one button, also on the Stream Deck, MIDIcon, BCF2000 and tablet.
- Smoke and haze as a separate layer, with an emergency stop.

**Control**
- 1 to 3 (touch)screens, each with its own tabs; the Setup / Programming / Run modes and saved views.
- Behringer BCF2000 with motorised faders (channels, or submasters and grandmaster).
- Elation MIDIcon: faders, buttons, pads and wheels with a standard layout; you can give each control its own function.
- Elgato Stream Deck without the Elgato software: pages with GO, masters, groups and presets; the buttons show live what is happening.
- Other MIDI devices: learn buttons and faders for GO, masters, effects and smoke.
- Tablet or phone as a remote control (paired with a code), at `http://sterklicht.local:8080`, also with a full-screen panel with faders and virtual tape, or with large scene buttons for people without lighting knowledge.
- Your own layout in an OSC app such as TouchOSC or Open Stage Control, with faders and buttons that follow along.
- Android app (trial version) that plays a show from your phone, without a PC.

**Safe**
- The show is saved after every change, with automatic backups.
- After a restart, Sterklicht carries on at the cue where it was.
- Update to a new version from within the program.

| Playback | Stage with Live light |
| --- | --- |
| ![Playback](site/img/en/es-spelen.webp) | ![Stage](site/img/en/toneel.webp) |

![The stage in 3D](docs/img/toneel-3d.png)

*The stage in 3D (this screenshot shows the Dutch version).*

## Quick start

1. Download the latest version from [Releases](https://github.com/Bonzo261/sterklicht/releases/latest):
   `…_x64-setup.exe` for Windows, `.AppImage` or `.deb` for Linux.
2. Start **Sterklicht** and choose **New show**, or look around in the **Showcase** first.
3. At the top right, under **Settings** › **Network** › **Set up outputs…**, choose the network card that goes to your node and Art-Net or sACN, or add your USB-DMX adapter.
4. **Patch** your fixtures (look them up in the library).
5. Go to **Programming**, tap fixtures, set them the way you want and press **Record**.
6. Go to **Run** and press **GO** (or the space bar).

The [manual](https://bonzo261.github.io/sterklicht/en/manual/) on the website explains everything in detail; it is also [here in the repo](docs/manual.en.md).

## What you need

- A PC or laptop with Windows 10/11 or Linux, 64-bit (see the system requirements below).
- An Art-Net or sACN node (or fixtures with a network connection), on a network
  cable, **or** a USB-DMX adapter: uDMX (Anyma and clones), Enttec DMX USB Pro
  (and compatible, such as DMXking ultraDMX), Open DMX / FTDI cable, Obsidian
  NX-DMX / Martin M-DMX or SandBox UMX2 (two universes from one box). On
  Windows, a uDMX needs the WinUSB driver once (installed with Zadig); the
  program explains how.
- Preferably one or more Full HD screens (1920×1080); smaller screens work too, Sterklicht scales to fit.
- Optional: a Behringer BCF2000, an Elation MIDIcon, an Elgato Stream Deck, other MIDI controllers, a tablet.

## System requirements

| | Minimum<br>up to 2 universes | Recommended<br>up to 4 universes | Large<br>up to 8 universes |
| --- | --- | --- | --- |
| **Processor** | 2 cores, e.g. Intel Core i3 or Pentium Silver/Gold, AMD Ryzen 3 or Athlon | 4 cores, from about 2016, e.g. Intel Core i5 (6th generation) or AMD Ryzen 5 | 4 or more cores, from about 2018, e.g. Intel Core i5 (8th generation) or AMD Ryzen 5 2600 |
| **Memory** | 4 GB | 8 GB | 8 GB, 16 GB with three screens |
| **Graphics** | Integrated graphics | Integrated graphics | Integrated graphics; Live light uses it for drawing |
| **Screen** | 1366×768 | 1920×1080, preferably touch | 1920×1080, preferably two screens |
| **Storage** | 1 GB free | SSD, 1 GB free | SSD, 1 GB free |
| **DMX** | One USB-DMX adapter per universe, or a node | Art-Net or sACN node(s) on a network cable | Nodes on a separate network card for the lighting network, with a gigabit switch; Art-Net to the node's IP address or sACN, not broadcast |

For all three:

- **Windows** 10 or 11, 64-bit. The program window uses Microsoft Edge
  WebView2, which is part of Windows 11. On Windows 10 the installer downloads
  it if necessary (the first installation then needs internet).
- **Linux** 64-bit (x86-64) with WebKitGTK 4.1: Ubuntu 22.04 or later,
  Linux Mint 21 or later, Debian 12 or later, Zorin OS 17 or later.
- **macOS** is not supported (yet): there is no Mac version.
- A wired network connection to the nodes; Wi-Fi is not reliable enough for
  DMX. A tablet used as a remote control can be on Wi-Fi.

Sterklicht itself is light: even with 8 full universes and effects,
calculating the light and sending DMX take less than a tenth of one processor
core. The screen decides what your computer needs to handle; the heaviest part
is **Stage** with a very large number of fixtures. On a simple laptop, set the
quality of **Live light** to **Low**. How this was measured is described in
[System requirements: how they were measured](docs/system-requirements.en.md).

## Status

Sterklicht is still in development and is being tested in a small theatre. What
it can do, what it can't do (yet) and which hardware has been tested is on the
[website](https://bonzo261.github.io/sterklicht/en/features.html). If you find
a bug or miss something, please open an
[issue](https://github.com/Bonzo261/sterklicht/issues).

## Documentation

| | |
| --- | --- |
| [Manual](docs/manual.en.md) | Installing, starting, network, all screens, BCF2000, Stream Deck, tablet |
| [Sterklicht OS](docs/sterklicht-os.en.md) | A mini PC that starts up as a lighting desk: installing, updating, building it yourself |
| [System requirements](docs/system-requirements.en.md) | How the system requirements were measured, and how to repeat the measurement |
| [Testing](docs/testen.md) (in Dutch) | Test lists for each part, for use on real equipment |
| [Development](docs/ontwikkelen.md) (in Dutch) | Structure of the code, building and releasing a version |
| [Changelog](CHANGELOG.md) (in Dutch) | What is new in each version |

## Made with

Rust ([axum](https://github.com/tokio-rs/axum), [midir](https://github.com/Boddlnagg/midir)),
[Tauri 2](https://tauri.app) for the program window, and the
[Open Fixture Library](https://open-fixture-library.org) (MIT) for the fixture profiles.

## Licence

Sterklicht is free software under the [GNU General Public License version 3](LICENSE)
(or later). You may use, share and modify it; anyone who distributes a modified
version must also share it under the GPL, with its source code. The fixture
profiles from the Open Fixture Library are covered by their own MIT licence, the
Permanent Marker font by the Apache licence 2.0.
