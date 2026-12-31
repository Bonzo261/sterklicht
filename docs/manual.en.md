# Manual

How to install, start and use Sterklicht. This is the English version of the
[Dutch manual](handleiding.md). Back to the [README](../README.en.md).

## Installing

The latest version is under [Releases](https://github.com/Bonzo261/sterklicht/releases/latest).
Choose the file for your computer (see the table below). If you already have
Sterklicht, you can also use **Settings** › **Updates**.

Want the very latest test version? GitHub automatically builds a version for
Windows and Linux with every change:

1. Open the **Actions** tab of this repository.
2. Click the top green run.
3. At the bottom, under **Artifacts**, download `sterklicht-windows` or `sterklicht-linux`.
4. Unpack the zip file.

It contains:

| File | What it is |
| --- | --- |
| `Sterklicht_…_x64-setup.exe` | Windows: installs Sterklicht as a program (with a shortcut in the Start menu) |
| `Sterklicht_…_amd64.deb` | Linux (Ubuntu, Debian, Mint): install with `sudo apt install ./Sterklicht_…_amd64.deb` |
| `Sterklicht_…_amd64.AppImage` | Linux, without installing: `chmod +x` and double-click |
| `Sterklicht_…_android.apk` | Android 8 or later: play shows without a PC (see [Android app](#android-app)); as a test version it is a separate download, `sterklicht-android` |
| `sterklicht.exe` / `sterklicht` | The **browser version**: no window of its own, the control page opens in your browser (handy without a screen, or for testing) |

The Windows installer follows the language of Windows: Dutch on a Dutch
Windows, English on any other (up to version 0.10.0 it is always in Dutch).

Does the window stay empty (white or grey) on Linux? After 10 seconds Sterklicht offers to carry on in the browser. On Zorin OS 18.1 the font cache is often the cause: run `find ~/.cache/fontconfig -type l -delete && fc-cache -f` and start again. Also useful: `STERKLICHT_DEVTOOLS=1 Sterklicht` opens the web inspector; the log is in `~/.local/share/Sterklicht/logboek.txt`.

## Starting

**The program (recommended).** Start **Sterklicht** from the Start menu
(Windows) or the applications menu (Linux). Sterklicht opens in its own window,
without a black console window. The first time, Windows may warn that it does
not recognise the installer (it is not signed): choose **More info** ›
**Run anyway**.

- **Stopping:** close the window (Sterklicht asks first), or **Settings** ›
  **Quit Sterklicht**. The show is saved.
- If you start Sterklicht again while it is already running, the window that
  is already open comes to the front.
- **F11** (or ⛶) makes a window full screen.
- **Display size:** the control page is made for 1920×1080. If the window is
  smaller, or Windows is set to 125% or 150% scaling, Sterklicht zooms out by
  itself until everything fits. **Ctrl +** and **Ctrl −** make everything larger
  or smaller (remembered per screen), and **Ctrl 0** resets it.
- Messages go into a log: `%LOCALAPPDATA%\Sterklicht\logboek.txt`
  (Windows) or `~/.local/share/Sterklicht/logboek.txt` (Linux).

**The browser version.** Double-click `sterklicht.exe` (Windows) or start
`./sterklicht` in a terminal (Linux; the first time you may need
`chmod +x sterklicht`). A black window with messages opens, and the control page
opens in your browser. If the browser does not open by itself, go to
<http://localhost:8080>. To stop: **Settings** › **Quit Sterklicht**, close the
black window, or press Ctrl+C in it. Closing only the browser does not stop
Sterklicht.

Don't run the program and the browser version at the same time: they use the
same port and the same show.

A **tablet** always uses the browser (see **Settings** › **Tablet**), even if
you use the program on the computer.

### Choosing a network

Go to **Settings** › **Network** and click **Set up outputs…**. There you choose:

- the **network card** that leads to the nodes, for example the cable to your node and not the Wi-Fi;
- **Art-Net**: on or off, and broadcast on that card or straight to one or more nodes (IP addresses);
- **sACN**: on or off, and multicast or to one node.

Your choice takes effect at once, without the lights dropping out, and is saved
for next time in `%APPDATA%\Sterklicht\instellingen.json` (Windows) or
`~/.config/Sterklicht/instellingen.json` (Linux). If the chosen card is missing
at start-up (cable unplugged), Sterklicht picks one itself and tells you.

By default Art-Net is on, as broadcast, with 2 universes.

Sending **straight to nodes** (unicast) is usually more reliable over Wi-Fi than
broadcast. Under Art-Net, choose **Straight to these nodes** and enter the IP
address of each node, or click **Search and add nodes**. Next to the address you
choose which universes that node gets, for example `1, 3-5`; empty means all of
them. A node that is switched off does not disturb the others. If there are
fixtures on a universe that no node gets, **Settings** › **Network** says so.

Choose the **Number of universes** (1 to 16) in the same window. Only universes
with fixtures go out on the network, plus universes where you raise a single
channel on **Channels**. So an empty show sends nothing. When you remove the last
fixture from a universe, it is sent at 0 for two more seconds, so no light stays
on. A USB DMX adapter always receives its universe. When you open a show that
uses more universes, they are added automatically.

If you don't have a node yet, you can build one from a Raspberry Pi and a
USB-DMX adapter, with the [Sterklicht node](https://bonzo261.github.io/sterklicht/en/node.html).

Want to see whether the signal arrives? The Android app
[Art-Net Sniffer](https://bonzo261.github.io/sterklicht/en/sniffer.html) shows which
Art-Net and sACN is coming in on your network.

### USB-DMX adapter (without a node)

Without a node, DMX can also come straight out of the computer through a
USB-DMX adapter. Under **Settings** › **Network** › **Set up outputs…** you find
**USB DMX adapters**. Connect the adapter, click **Search again** and then
**Add adapter**. For each adapter, choose the type and the universe it sends.
You can do this alongside Art-Net and sACN (for example universe 1 over USB and
universe 2 through a node), or instead of them (then turn Art-Net off).

| Type | Examples | Note |
|---|---|---|
| **uDMX** | Anyma uDMX and its many clones | Windows: install the **WinUSB** driver once with [Zadig](https://zadig.akeo.ie) (choose "uDMX", driver WinUSB, Install Driver). Linux: taken care of by the .deb package; with the AppImage you add a udev rule once (shown in the program). |
| **DMX USB Pro** | Enttec DMX USB Pro, DMXking ultraDMX Pro/Micro, Eurolite USB-DMX512 Pro | Shows up as a COM port (Windows) or `/dev/ttyUSB…` (Linux). No COM port? In Device Manager, turn on "Load VCP" under Advanced. |
| **Open DMX / FTDI** | Enttec Open DMX USB, cheap "USB to DMX" cables | Sterklicht generates the DMX signal itself, about 40 times per second. |
| **SandBox UMX2** | Sand Network Systems UMX2 | Two connectors (DMX 1 and DMX 2), so two universes. Choose the firmware `sbumx2.bix` from the SandNet installation once, with **Choose firmware for UMX2…**; that file belongs to Sand and is not included in Sterklicht. Windows: WinUSB via Zadig. Linux: taken care of by the .deb package; with the AppImage you add a udev rule once (shown in the program). |

On Linux, Pro and Open DMX need access to the serial port:
`sudo usermod -aG dialout $USER`, then log in again.

If the adapter is unplugged, you see this at the bottom with the outputs; as
soon as it is back, the lights carry on by themselves. Only one program at a time
can use an adapter: close QLC+ or any other lighting program.

### Finding and setting up Art-Net nodes

Under **Settings** › **Network** › **Art-Net nodes**, press **Search**.
Sterklicht then asks all Art-Net nodes on the network to identify themselves
(ArtPoll). After a few seconds it shows for each node the name, the IP address,
the MAC address, the universe on each output (A, B, C, D) and the message from
the node itself. A ● after an output means that DMX is passing through it at
that moment.

With **Set up…** you give a node another short or long name and choose the
universe for each output (ArtAddress). All outputs of one node lie in the same
block of 16 universes (1–16, 17–32, …): this is an Art-Net rule. After sending,
Sterklicht queries the node again so you can see whether it worked. Not every
node can be set up remotely; in that case nothing changes and you set it up
with its own software or buttons.

Other settings, such as failsafe, merge or the network address, can't be sent
over Art-Net. For those, **Open web interface** opens the node's own web page
(`http://<IP address>`) in the browser of this computer. Not every node has a
web interface.

If Sterklicht finds nothing, check that the node is on, that the cable is in
properly and that the computer is on the same network as the node (for example
both with an address in 2.x.x.x or 10.x.x.x). If another program on the
computer is already using Art-Net, searching usually still works, but some nodes
may not answer.

### RDM: finding and setting up fixtures remotely

With RDM, Sterklicht and the fixtures talk back and forth over the same DMX
cable. Under **Settings** › **RDM fixtures**, press **Search**. After a few
seconds you see for each fixture:

- the name, the manufacturer and the type (as reported by the fixture itself);
- the UID (the unique number of the fixture) and the kind (fixture, dimmer, smoke…);
- the node or adapter it is reached through, and the universe;
- the DMX address and the mode (with the number of channels);
- **In the patch**: ✓ with the fixture number if the patch has a fixture at
  exactly that address. ⚠ means that the number of channels does not match the
  patch, or that the fixture uses channels that belong to another fixture in the
  patch. "not patched" = there is nothing at that address.

For each fixture:

- **Identify** makes the fixture show itself (flashing, moving or an indicator;
  this differs per fixture). Press again (**Identify off**) to stop, or
  **Identify all off** at the top.
- **Set up…** sends a new name, a new DMX address and/or another mode to the
  fixture itself. Under **or: address of a fixture from the patch** you choose a
  fixture from the patch: the real fixture then gets that address and, if needed,
  the mode with the same number of channels. That way you set all fixtures to
  match the patch in one go, without climbing a ladder. The address has to stay
  within the universe the fixture is connected to.
- **Patch…** opens Patch with the universe, address and name already filled in
  (and the type, if Sterklicht has a profile with the same name). You choose the
  type yourself and press **Add**.
- **↻** reads the fixture again.

Once you have searched, **Patch** also has an **RDM** column: it shows for each
fixture which real fixture was found at that address.

Searching changes nothing on the fixtures; nothing is sent to a fixture until you
press **Send** or **Identify**.

**What can do RDM?** Not every output can talk back to the fixtures:

| Output | RDM |
|---|---|
| Art-Net node with RDM | Yes. The node finds the fixtures itself; Sterklicht asks for its list (ArtTodRequest) and sends the questions through the node (ArtRdm). Not every node supports RDM, and on some you have to turn it on in the node itself. |
| Enttec DMX USB Pro (with RDM) and compatible | Yes, directly over USB. Sterklicht finds the fixtures itself, in between the DMX. Older Pros and some clones can't do RDM: no fixtures are found then. |
| uDMX | No: a uDMX can only send. |
| Open DMX / FTDI cable | No. |
| sACN | No: sACN has no RDM (turn on Art-Net for RDM; sACN can stay on next to it). |

After a search, the area below the **Search** button shows for each output what
was found, or why it could not be searched. The fixtures have to support RDM as
well; older and cheaper ones often don't, and then they are not in the list
(they keep working normally).

An RDM fixture has to be connected to an RDM-capable splitter, or directly to
the node. An ordinary DMX splitter only lets the signal out onto the line, not
back.

### Options

You can also pass options when starting, for example
`sterklicht.exe --artnet 2.0.0.10 --universes 4` (this works for the program too,
through a shortcut). Network options then apply only to that session and take
precedence over the saved choice.

| Option | What it does |
| --- | --- |
| `--artnet <IP>` | Art-Net to this address: the IP of your node, or a broadcast address such as `2.255.255.255`. Several nodes: `--artnet 2.0.0.10,2.0.0.11` |
| `--no-artnet` | Don't send Art-Net |
| `--sacn` | Also send sACN, by multicast |
| `--sacn-unicast <IP>` | sACN directly to one node |
| `--interface <IP>` | IP address of the network card that leads to the nodes |
| `--universes <N>` | Number of universes, 1 to 64 (otherwise the choice in Settings › Network) |
| `--port <N>` | Port of the control page (default 8080) |
| `--reserve-port <N>` | Port between main and backup computer (default 8088, the same on both) |
| `--network` | Make the control page available to other devices (such as a tablet) |
| `--no-browser` | Don't open the browser automatically |
| `--no-bcf2000` | Don't look for a BCF2000 |
| `--no-streamdeck` | Don't look for a Stream Deck |

`sterklicht --help` lists all options.

### Numbering

Universes and channels count from 1, as on a lighting desk.

| Sterklicht | Art-Net | sACN |
| --- | --- | --- |
| Universe 1 | Net 0, subnet 0, universe 0 | Universe 1 |
| Universe 2 | Net 0, subnet 0, universe 1 | Universe 2 |

## The screen layout

![Programming](img/programmeren.png)

**Top bar.** On the left are the three **modes** (on screen 1 only):

| Mode | Tabs |
| --- | --- |
| Setup | Patch, Stage, Channels, Output |
| Programming | Programming, Stage, Faders, Channels, Output |
| Run | Playback, Faders, Stage |

A mode shows only the tabs you need at that point (and that belong to this
screen), and remembers which tab you were on. On the right are the status of the
network and the BCF2000, the **programmer badge** ("Programmer · 4", as long as
there is something in the programmer, with **Clear** next to it), **Views**,
**?**, the screen number, full screen and **Settings**.

**Bottom bar** (on every screen):

- the **command line**, with the latest message below it, **Oops** and **↷**
  (see below) and **Keypad**. Keypad opens a floating keypad that you can drag by
  its header (double-click the header = back to its place). With **Pin** it stays
  open when you change tabs;
- the **current cue** with its progress, and the next cue;
- the **playback bar**: 7 submasters and the grandmaster, the same 8 faders as
  the BCF2000 in Masters mode. ▲ and ▼ change the page;
- **Blackout**, **Pause**, **Back** and **GO**. On Playback, large Pause, Back
  and GO buttons are already on screen, so they are left out of the bottom bar.

**Oops (undo).** Oops reverses the last change to the show or the programmer, up
to 50 steps back; **↷** does it again. Hover over it to see what will be undone.
On the keyboard: **Ctrl+Z** and **Ctrl+Y** (or Ctrl+Shift+Z). Dragging a slider
counts as one step. GO, Back, the masters, Focusing and smoke don't count. After a
restart the history starts empty (the backups remain).

**Help mode (?).** The help texts are hidden to keep the screen calm. Tap **?**
and they appear; tapping a button or box then does nothing except show what it
is. **?** again or **Esc** turns help mode off.

**Views.** With **Views** you save how a screen is arranged: mode, tab, the
selected sub-tabs, tiles or list, the keypad and the state of Stage. Tap a view
to return to it, or press **Alt+1** to **Alt+9**. Right-click or long press =
rename, overwrite or delete. Views are saved per screen on this computer, not in
the show file.

## Working with Sterklicht

At start-up Sterklicht asks what you want: **resume** the last show (at
the cue where you were), start a **new show**, or **open a show** (a show file).
If you have several screens open, the welcome screen closes on all of them as
soon as you choose on one.

The control page has these tabs.

### Patch

On the right, choose a type, mode, quantity, number and address, and press
**Add**. Sterklicht fills in the first free number and address. Built in are a
dimmer, LED RGB, LED RGBW and LED dimmer + RGB.

For other fixtures (such as moving heads), the **fixture library** is built into
the program: a copy of the [Open Fixture Library](https://open-fixture-library.org)
with hundreds of fixtures. Press **Search…** next to Type (or **Search the
library…** under Profiles) and type a make or name, for example `robe`,
`par rgbw` or `b117`. You can also filter by kind (Moving Head, Color
Changer, …) and by number of channels: handy for an unbranded fixture of which
you only have the channel table in the manual. **Add** puts the profile into
your show and makes it available under Add fixtures. Channels that switch
function are supported too, and on LED bars, pixel tubes and pixel pars every
pixel gets its own colour (see [Pixels](#pixels-led-strips-and-led-bars)). For
that, choose the mode with the pixels: the short mode colours the whole bar at
once.

You update the library under **Settings** › **Fixture library**: **Update via
internet** gets the latest version from GitHub. If the lighting computer has
no internet, download the zip from
[github.com/OpenLightingProject/open-fixture-library](https://github.com/OpenLightingProject/open-fixture-library)
on another computer (**Code** › **Download ZIP**) and choose it with **Update
from zip file…**. Profiles that are already in your show don't change.

A single file works too: on open-fixture-library.org choose **Download** ›
**Open Fixture Library JSON** and import it with **Import profile (GDTF,
OFL)…**. The same button imports **GDTF** files: profiles published by the
manufacturers themselves, see [GDTF and MVR](#gdtf-and-mvr).

If your fixture isn't there, make it yourself with **Create your own fixture…**:
enter a manufacturer and name, and for each channel a name and a function
(intensity, red, pan, gobo, … or a name of your own). You make a 16-bit function
(such as Pan with Pan fine) with a second channel that has the same function and
the **Fine** box ticked. Under **Start** you set the initial value (colour
channels default to 255), and under **Ranges** you can enter fixed settings, such
as `Open=0, Strobe=128`; these appear as buttons when programming. A fixture can
have several modes. With **Edit** you change a profile later (an imported OFL
or GDTF profile too), with **Copy** you make a variant of it.

**Sharing profiles.** [The website](https://bonzo261.github.io/sterklicht/en/profiles.html)
has profiles made by others. You import them with **Import profile (GDTF,
OFL)…**. If you made a fixture yourself, press **Share…** under **Profiles**.
Sterklicht saves the profile as a zip file and opens the form for submitting it
in your browser. You need a free GitHub account for that. The profile only
appears on the website after it has been checked. To give it to just one person,
save it with **GDTF** and send them that file.

With **Print patch list** you make a list to take on stage: for each fixture the
number, name, type, mode, address (from and to) and the setting of the DIP
switches (switch 1 = 1, 2 = 2, 3 = 4, … 9 = 256). Choose the order: by number, by
address (per universe) or by position on stage. If there are fixtures on the
**Stage** tab, a second page is added with the stage plan, showing the number and
address of each fixture. In the browser's print window, choose a printer or
**Save as PDF**.

**Invert and limits.** Select one or more fixtures in the list and press
**Invert and limits…**. There you set for each fixture:

- **Invert pan** or **Invert tilt**, for a moving head that hangs the other way
  round;
- **Swap pan and tilt**, for a fixture that hangs a quarter turn rotated;
- **Maximum intensity**, for example 80% for a fixture that is too bright or that
  you want to spare. Full is then 80%.

This only applies at the DMX output: cues, presets, Live light and the tiles
simply stay correct, so in a position preset an inverted fixture moves the same
way as the others. Swapping comes first, then inverting. The **Options** column
shows what is set for each fixture.

**Swapping fixtures.** If a different type of fixture is rigged than the one you
made the show with, select the fixtures in the list and press **Swap…**. Choose
the new type and the mode. Numbers, names, position on stage and groups stay.
Cues, presets, submasters and the programmer move along:

- an RGB colour is converted to CMY if the new fixture only has CMY, and the
  other way round;
- white that the new fixture doesn't have is merged into red, green and blue;
- a gobo, colour slot or prism goes to the slot with the same name (or the same
  colour) on the new fixture. If there is no slot with that name, the value stays
  and Sterklicht tells you how many there are;
- values for something the new fixture doesn't have (such as pan on a par) are
  kept but do nothing. Swap back and they work again.

If the new mode has more channels, tick **Readdress one after another**: the
fixtures are then placed one after the other, from the address of the first. If
it doesn't fit, nothing changes and you see why. A profile that is not in the
show yet has to be imported or taken from the library first. **Edit** also
converts the values if you change the type or mode there. You can undo a swap.

### GDTF and MVR

**GDTF** is the file format in which manufacturers such as Robe, Clay Paky, GLP
and Elation publish the profiles of their fixtures. You find them (with a free
account) on [gdtf-share.com](https://gdtf-share.com) and often on the
manufacturer's site. Under **Profiles** on Patch choose **Import profile (GDTF,
OFL)…** and the `.gdtf` file; the profile is then ready under Add fixtures. All
modes, colour wheels, gobos and shutter settings come along, and for bars and
pixel pars the position of each pixel too. Zones of a wash and the separate
lamps of a blinder are pixels as well. Sterklicht does not use the 3D models in
the file.

**MVR** is a complete lighting plan from a drawing program such as Vectorworks or
Capture, or from another desk such as grandMA3. To import one:

1. On Patch choose **Import lighting plan (MVR)…** and the `.mvr` file. Nothing
   changes yet: you first see what is in the plan and what does not work.
2. If a number already exists in your show, choose whether those fixtures are
   **updated** (type, address and position from the plan; your cues, names and
   inversions are kept) or **added** with a new number. Updating is useful when
   you receive a new version of the same plan.
3. Choose whether the **position on the stage** comes along, and where the
   **origin** of the plan is. It is usually the centre of the front edge;
   Sterklicht makes a suggestion. The stage grows if necessary.
4. Press **Import**. If it isn't right, **Oops** undoes everything in one go.

Fixtures get the number, name and address from the plan. Without an address they
get the first free one. Fixtures on the same bar, bridge or tower also hang on a
hanging position with that name in Sterklicht. Good to know:

- A fixture whose profile is not in the plan is skipped. Import the GDTF file
  first and then the plan again (with updating).
- Plans from Capture sometimes hold profiles that do not say what the channels
  do. The fixtures still get their place and address, and Sterklicht tells you.
  Select them on Patch and use **Swap…** to give them a profile from the library.
- If a fixture does not fit because another one is already at that address, the
  overview says so.
- If the plan uses more universes than Sterklicht has now, they are added, up to
  universe 16. The overview tells you so.
- Truss, scenery and other 3D objects do not come along.
- The rotation of moving heads in 3D has not been checked with real fixtures yet.

**Saving** works too, under **Profiles** on Patch:

- **GDTF** next to a profile in your show saves that profile as a `.gdtf` file.
  That is how you pass on a profile you made, also to someone who does not use
  Sterklicht. It holds no 3D model.
- **Save lighting plan (MVR)** saves all fixtures with their profile, number,
  name, address, position and hanging position, for example for a drawing
  program. Cues, presets, groups, scenery, and the inversions and limits of
  fixtures do not go along. So always keep your show as a show file as well.

In the program window the file goes to the Downloads folder; the bottom of the
screen says where. Opening the files in grandMA3, Vectorworks and Capture
themselves has not been tested yet.

### Stage

A plan view of the stage, with the audience at the bottom. Set the width and
depth on the right (in metres). Place fixtures by tapping them under **Not on
the stage yet** and then tapping the stage, or with **All in a row at the front**.

- **Move**: drag a fixture to its place (steps of 25 cm). On the right you then
  set the height, the rotation (0° = towards the audience) and the tilt (0° =
  straight down, 90° = horizontal, 180° = straight up), or take it off the stage.
  A moving head tilts with its own tilt.
- **Select**: tap fixtures, or drag a box around several at once. The selection is
  the same as on Programming, so you can set a colour or intensity straight away.
  Under **Groups** you select a whole group with one tap.
- **Several at once**: select fixtures (or a group) and, in Move, drag one of the
  selected fixtures: the whole selection moves along. On the right you then set
  the height or rotation of all of them, and with **Align** and **Distribute
  evenly** you line them up neatly.
- **Rotating**: in Move, a selected fixture has a yellow handle. Drag it round to
  rotate the fixture (steps of 5°). If the fixture is part of a selection, the
  whole selection gets the same direction. With Live light on, the beam turns
  along at once.
- **Place selection**: if the selected fixtures are not on stage yet, choose
  **Place selection** and tap the stage. They are placed side by side, one metre
  apart.

**Hanging positions**: in **Hanging positions** you draw your venue. Around the
stage are the wings (left and right) and the house (in front of the front edge);
you set how wide they are under **Stage size**. Add:

- **Bar**: a pipe above the stage, from side to side.
- **FOH bridge**: a bridge above the audience, from side to side.
- **Side bridge**: a bridge along the side (in the wings or the house).
- **Tower**: a tower in the wings; fixtures on it keep their own height.

**Add standard layout** adds an FOH bridge, a proscenium bridge, two bars and four
towers in one go. Drag a hanging position to its place; tap it to enter the name,
height and the start and end points precisely. A fixture that you drag onto a
hanging position in Move (or put on it with Place selection) snaps to it and
takes on the height of the bar or bridge. If you move the hanging position later,
the fixtures move along. Fixtures on an FOH bridge point towards the stage at once
(rotation 180°). The patch list shows for each fixture which hanging position it
is on, and **By hanging position / place** sorts the list that way.

With **Live light** you see the beam of each fixture: a triangle from the fixture
to where the light hits the floor, in its colour and as bright as its intensity.
Ordinary fixtures shine in the direction of their **rotation** (0° = towards the
audience, 180° = upstage) and **tilt** (40° if you leave it empty), moving heads
according to pan and tilt. The beam is 30° (moving head 18°, or according to the
zoom if there is one); the higher the fixture hangs, the longer and wider the
triangle. It is an approximation to see quickly what is on, not a lighting
calculation.

Next to the **Live light** button you choose the **quality**. **Normal** draws the
beams at most 30 times per second; without a graphics chip they turn into pools
of light when more than 120 fixtures are on. **Low** always draws pools and
refreshes 6 times per second: choose this on a simple laptop with many fixtures.
**High** always draws beams, as often as the screen can manage. Sterklicht draws
Live light with the graphics chip if there is one, and only when something
changes. The choice applies per screen.

Every fixture shows its colour and intensity live. A moving head (square outline)
shows with a line roughly where it is pointing.

**3D view**: tap **3D** and you see the stage in space, with the hanging
positions, the fixtures, their beams and the pools of light on the floor and the
backdrop. Everything is at the positions and heights of the plan view, and runs
live with cues, effects and the programmer (and with Preview).

- **Looking around**: drag to rotate, drag with the right mouse button, Shift or
  two fingers to move, and zoom with the wheel or by pinching. **House**,
  **Angled**, **Side** and **Top** are fixed viewpoints.
- **Selecting**: tap a fixture; tap next to it to clear the selection. On the
  right you then set height, rotation and tilt and see the beam move at once.
  Moving fixtures and drawing hanging positions is done in the plan view: tap
  **3D** again.
- **Aiming**: turn on **Aim**, select moving heads and tap where they should
  shine: the floor, the backdrop, scenery or a figure. Pan and tilt go into the
  programmer for each fixture, so you record them in a cue or preset as usual.
  Drag the yellow cross to adjust. A yellow dotted line shows where each selected
  fixture is pointing, even when it is off. Each fixture takes the shortest turn;
  if it can't reach the spot, it stays where it is and you get a message.
  **Note:** aiming has not been tested with real moving heads yet. Whether it
  matches the real stage depends on position, height and rotation on Stage. If a
  real fixture turns the other way, turn on **Invert pan** or **Invert tilt** in
  Patch.
- **Haze**: how clearly you see the beams in the air. Fully to the left you see
  only the pools of light. This only affects the picture; it does not control the
  hazer.
- **Gobos**: you see a gobo in the pool of light and as streaks in the beam, and
  it rotates if the profile knows when it rotates. They are standard shapes
  (dots, stars, lines, …), chosen by the name in the profile; not the actual
  picture in your fixture.
- **Strobe and shutter**: a fixture with the shutter closed is dark, and a strobe
  flashes slowly, however fast the real one is set.
- **Quality** is the same choice as for Live light. Low draws no beams.

A free-standing moving head lower than 1.5 m stands on the floor in 3D and points
straight up at its centre. How far it turns and how wide the beam is comes from the
profile; if it isn't in there, Sterklicht assumes 540° pan, 270° tilt and a beam
of 18° (ordinary fixture 30°). Fixtures that were already in your show only know
those angles once you add their profile from the library again. 3D remains an
approximation: light does not bounce. Each screen remembers whether 3D is on and
where you are looking from. 3D uses the graphics chip (WebGL); it also works
without one, but less sharp and less smooth.

**Scenery**: in **Scenery** (and always in 3D) you put blocks, walls, columns and
figures on the stage. In 3D they catch light and cast shadows, so you see whether
a face is lit and where a wall blocks the light.

- Add a piece on the right and drag it to its place (steps of 10 cm). In 3D, tap
  it first; then you can drag it.
- On the right you set the name, colour, dimensions, rotation and position. With
  **Above the floor** you raise something, for example a figure on a 0.4 m riser.
- Scenery is part of the show and controls nothing. A maximum of 100 pieces; if
  there are more than 24 shapes in one beam (a figure counts as two), only the
  nearest ones cast a shadow.

### Programming

Tap fixtures, or type on the command line (also with the keyboard):

| Input | Meaning |
| --- | --- |
| `1 thru 10 @ 70` | fixtures 1 to 10 at 70% |
| `1 + 3 + 5 @ full` | 1, 3 and 5 at full |
| `1 thru 10 - 4 @ 30` | 1 to 10 except 4 at 30% |
| `group 2 @ 50` | group 2 at 50% |
| `@ out` | the selection off |
| `1 thru 4 preset 3` | preset 3 on fixtures 1 to 4 |
| `5 home` | moving head 5 to its home position |
| `clear` | empty the programmer |

On the keyboard: `t` = thru, `f` = full, `o` = out, `g` = group, `p` = preset,
`h` = home, Enter = execute, Esc = clear the line.

On the right are the intensity, colour (a **colour wheel** and quick colours; in
the wheel, going round sets the colour and going from centre to edge sets the
saturation), position (a pad for pan/tilt) and beam (gobo, shutter, …) of the
selection. What is in the programmer takes precedence over the cue list; tiles
with a yellow border have values in the programmer.

With the tabs on the right (Intensity, Colour, Position, Beam, Other, Effects,
All) you choose what you see. **Changed only** shows only what is already in the
programmer, **Compact** puts the sliders in two columns. Under Colour there is
also a palette of **gel colours (Lee)**.

- **Pools**: at the top are the groups and presets as tiles, with the tabs Groups,
  Intensity, Colour, Position and Beam. Tap a tile to apply it. The last tile
  (**+**) saves the selection as a group, or the values of the selection as a
  preset. Long press or right-click = delete.
- **Presets tab**: four grids side by side, by default Groups, Colour, Position
  and Beam. With the list above a grid you put something else there, such as
  Intensity or Macros; each screen remembers its own choice.
  - Tap a group and then presets to apply them. A yellow border = active now. A
    faint tile has nothing for the selected fixtures.
  - Every tile has a fixed place: if you delete one, that place stays empty. Tap
    an empty place (**+**) to store there. Each page has 21 places; use ◀ and ▶ to
    turn pages.
  - Colour tiles show the colours of the fixtures, position tiles show the stage
    from above with a dot where each fixture hits the floor (house at the bottom),
    and beam tiles show the shape of the beam. With many fixtures you see a few.
  - **Move**: drag a tile, or tap it and then the new place. If something is
    already there, they swap. Tap Move again (or Esc) when you are done. The number
    of a preset does not change, so cues, control surfaces and the command line
    stay correct.
  - **Update**, **Name** and **Delete**: tap the button and then the tile.
  - You can also put the tab on a second screen under Settings › Screens, or open
    it on a tablet via **Full**.
- **Presets** are stored by reference: cues remember which preset they use. If you
  change the preset later, all those cues change too.
- **Fixtures** are shown as **tiles** or as a **list**. The list shows for each
  fixture the intensity, colour, pan, tilt, beam and other values, with a colour
  for each value: yellow = in the programmer, blue = the current cue changes it,
  white = the current cue sets it (same as before), grey = tracked from an earlier
  cue.
- **Encoder bar** at the bottom: choose a kind, and the properties of the
  selection are on 8 encoders. Drag (up or right = more), scroll, or use − and +.
  For a colour wheel or gobo wheel the encoder shows the name of the slot. A
  yellow outline = the property is in the programmer. The same 8 are on the
  encoders of the BCF2000 (Channels mode).
- **Fixture by fixture** (on the right in the encoder bar): with **Fixture ▶** and
  **◀ Fixture** you work on one fixture of the selection at a time, in the order in
  which you selected them. That fixture gets a yellow outline, and encoders,
  sliders, presets and Home apply only to it. **All fixtures** returns to the
  whole selection. **Highlight** puts the fixtures you are working on at full in
  open white, so you can see which one it is. A colour or position from the
  programmer does stay. Highlight never ends up in a cue.
- **Fan**: turn on Fan and turn an encoder. The value then spreads over the
  fixtures: the first goes down, the last goes up and the middle stays put. The
  encoder shows the value of the first and the last fixture, for example
  `25–75%`. Handy for a fan of pan positions or a gradient in intensity.

**Record** makes a new cue (number empty = automatic, or type for example `2.5`).
**Update** adds the programmer to the current (or typed) cue. After recording, the
programmer is empty and the cue list is on that cue, so the stage stays the same.
A cue stores only what it changes; the rest tracks through from earlier cues.
With **Cue only**, a change applies in that one cue only.

**Blind.** With **Blind** (next to Record) you work in the programmer without the
stage changing. What you set does not go to the fixtures; the audience keeps
seeing the running cue. A blue **BLIND** then shows at the top. If you record, the
cue goes into the list, but the cue list stays where it was. Turn Blind off to see
the programmer live again.

**Solo.** With **Solo** (next to Highlight) only the fixtures you are working on
stay lit; the rest go out for now. Handy to see what a single fixture does. If you
select another fixture, Solo follows, also with **Fixture ▶**. If nothing is
selected, nothing changes. Meanwhile a yellow **Solo** button shows at the top; tap
it, or Solo again, and everything is lit as it was. **Clear** turns Solo off as
well. Solo never ends up in a cue, and in Blind nothing changes on stage.

**Park.** With **Park** you hold the selected fixtures exactly as they are on stage
at that moment: intensity, colour, position and beam. After that they no longer
respond to anything, including GO, faders, Clear, Focusing, Solo, the grandmaster
and **Blackout**. That is handy for work light that has to stay on, or for a
broken fixture that has to stay off (set it to 0 and park it).

- A parked fixture gets an orange edge with **PARKED**, and the top bar shows for
  example **2 fixtures parked**.
- **Unpark** (the same button, when all selected fixtures are parked) lets them
  follow the show again. To unpark everything at once, tap **2 fixtures parked** at
  the top.
- Want to change a parked fixture? Unpark it, set it and park it again.
- Parking is stored in the show: the fixtures are still parked after a restart.
  Keep that in mind before a performance.
- Smoke and haze cannot be parked, so **Smoke off** always works.

**Preview.** With **Preview…** you choose a cue (the next one by default) and see
on this screen what it looks like: tiles, list, Stage and Live light then show
that cue, with a purple dotted border and **Preview cue 3 ✕** at the top. The
output to the fixtures does not change. In Blind you see the programmer on top of
that cue, so you can update a cue in the dark. Tap ✕ to stop. On Playback you can
do the same with **Preview** below the cue list, for the selected cue. Preview
applies only to the screen on which you turn it on.

### Effects

**Programming** has an **Effects** block. Select fixtures (or a group) and tap an
effect. It runs at once and builds up over a second.

- **Intensity**: Pulse, Chase, Strobe, Hit (bright, then fading), Flicker,
  Lightning, Sawtooth.
- **Colour**: Rainbow, Colour change (jumps between 2 to 4 colours) and Colour
  wave (smooth). Tap a colour box to choose the colour; **+** and **−** add or
  remove colours. Works on RGB(W) and CMY fixtures; white and amber go down so
  that the colour stays saturated.
- **Position**: Circle, Figure 8, Pan swing, Tilt swing, around the position the
  fixture has now. So aim first, then add the effect. At 100% size it swings at
  most a quarter of the pan/tilt range.
- **Beam**: Zoom pulse and Iris pulse, for fixtures with zoom or iris.
- **Step chase**: fixed looks one after another, one step per beat. Put a look in
  the programmer and tap **+ Step**, or choose a preset under **+ Preset…** (if
  you change that preset later, the chase changes too). Order: Forward, Backward,
  Back and forth or Random; **Once** stops at the last step. **Crossfade** makes
  the steps blend into each other (0% = hard jumps). Fixtures that have no
  intensity in a step are off in that step.

- **Image**: a photo or GIF over your fixtures. See [Photos and GIFs](#photos-and-gifs).

Fixtures that can't take part (a dimmer in a colour effect, a par in a circle) are
simply skipped by the effect.

**Effects in cues and on faders.** Press **Record** while an effect is running:
the effect goes into the cue (even if the programmer is otherwise empty) and
carries on without a hitch. An effect keeps running in the following cues, until a
cue with **Effects off** (tick it when editing the cue). If you record the same
effect again later, that cue changes the effect instead of starting a second one.
In the cue list, "+1 fx" marks a cue with an effect; when editing you take it out
with **×**. With **Faders → Store programmer to submaster**, a running effect goes
onto the fader: the fader is then the strength of the effect.

- **Speed** in BPM (cycles per minute), also with **Tap**: tap two or more times on
  the beat.
- **Size**: how far it swings. A fixture that is already on (from the cue or the
  programmer) dips from that value; a fixture that is off goes from 0 to the size.
- **Spread**: 0% = all fixtures together, 100% = neatly one after another.
- **Order**: as selected, reversed, or by position on stage from left to right, or
  from the outside to the centre (fixtures without a place on stage come last).
  **Every 2nd/3rd/4th**: alternating fixtures together, for example for a chase in
  two groups.
- **Stop** lets the effect fade away in a second. **Clear** and **Stop effects** (on
  Playback) stop everything.

Focusing always takes precedence over an effect, and grandmaster and blackout
simply work on it.

### Effects to music

Sterklicht can listen to the music and run effects on the beat.

1. Connect the sound. A line cable from the mixer to a line input or USB sound card
   works best. A microphone near a speaker is possible too.
2. Under **Settings › Music**, choose the **Audio input** and switch on **Listen**.
   The bar shows whether sound is coming in. After about five seconds of music it
   says "beat found", with the tempo.
3. On **Programming**, switch on **On the beat** for a running effect and choose how
   many beats **One cycle** takes. In a chase over four fixtures, 4 beats means the
   next fixture on every beat. For a step chase you choose how long **One step** takes.

You record such an effect in a cue or put it on a fader as usual. Hit with 1 beat and
Colour change with 2 or 4 beats already work well on a few LED pars.

At the top of Effects, and on **Playback**, a bar shows the four beats of the bar, the
tempo, **Listen** and **Tap along**.

**Tap along.** Sterklicht hears the beats, but not which one is the 1. Tap once on
the 1 and all effects start there. Tap four times or more and you set the tempo as
well. That helps when the light runs at half or double the speed you want, or falls
exactly between the beats. It also works without an audio input. You can put the
function **Tap the beat** on a button of your control surface.

**If the music stops**, the light carries on at the last tempo. Sterklicht picks up a
new song by itself after a few seconds.

**Is the light too late or too early?** Enter a number of milliseconds under **Light
earlier**, for example 40.

**Where it works less well.** Music with clear drums or bass works best. Quiet or
classical music, a changing tempo and many voices through a microphone make it hard.
Tap along yourself in that case, or use cues.

**Together with LTC.** Timecode and music may share one input, on different channels.
Choose the channel with the music under **Channel**. For effects on the beat, the
speed faders work in steps: half, normal or double speed.

### Pixels: LED strips and LED bars

On LED strips, LED bars, pixel tubes and pixel pars, every pixel can have its own
colour and intensity.

**Patching.** You look up a bar or tube in the fixture library; choose the mode
with the pixels. For an LED strip, go to Patch and choose **Create LED strip…** under
Profiles: enter the number of pixels, the length and the order of the colours
(printed on the strip or set in the controller, often GRB). The strip is then ready
under Add fixtures. You need a controller that understands Art-Net, sACN or DMX.
One universe holds 170 RGB pixels or 128 RGBW pixels; if the strip is longer, patch
it in sections.

Did you already have such a bar in a show from before this version? Add the profile
from the library again to get the pixels. Values that you recorded per pixel as
separate functions back then have to be made again.

**Colours.** If you select a bar or strip, you first simply colour the whole
fixture. The Intensity and Colour tabs also show its **Pixels**: tap or drag over
the boxes to select some of them, and colour and intensity go only there. With
**Fan** a value spreads over the selected pixels. **Whole fixture** clears the
choice again. Good to know:

- If you then give the whole fixture a colour, the separate colours disappear.
- The intensity of a pixel counts within that of the fixture: with the fixture at
  50% and the pixel at 50%, the pixel is at 25%. If the fixture is off, you see
  nothing.
- Separate pixels simply go into cues, presets and submasters, and fade along.

**Effects.** Effects on colour and intensity (rainbow, chase, fire) run across the
pixels, also over several strips. With the order **Left → right**, Sterklicht looks
at where each pixel is on stage, so a strip that hangs the other way round runs
correctly by itself. Turn **Per pixel** off to have each bar take part as one
fixture.

**On the Stage tab** a strip is shown at its true length, with the colour of each
pixel. Turn it with the handle or the Rotation box: at 0° it lies from side to side,
with pixel 1 on the left. In 3D a strip is still one fixture, with the average
colour of its pixels.

### Photos and GIFs

Lay a photo or GIF over your fixtures: each fixture takes the colour the image has
at its position. On LED strips and bars this applies per pixel. It works with all
fixtures that mix colours: pars, spots, moving heads, bars and strips.

1. Put the fixtures in their place on **Stage**.
2. Select them on **Programming** and raise their intensity. The image controls
   only the colour.
3. Under **Effects**, tap **Photo or GIF…** and choose a file (JPG, PNG, WebP, BMP
   or GIF, at most 40 MB). The image runs at once and gets its own button, so you
   can use it again later.

Then you set:

- **Plane**: **Fixtures** fits the image exactly around the selected fixtures,
  **Stage** covers the whole stage. **From above** looks at the plan: the top of the
  image is upstage. **From the house** uses the height of the fixtures, handy for
  fixtures above each other.
- **Motion**: makes the image slide left, right, up or down, once around per
  cycle. That way an ordinary photo moves too.
- **Speed**: a GIF starts at its own speed.
- **Strength**: how much of the image covers the colour of the fixtures.

Like any effect, an image goes into cues and onto faders. Good to know:

- Few fixtures mean a coarse image: with four pars you see four patches of colour.
  In that case choose images with large, bright colours.
- Black in the image is off.
- For moving heads it matters where they hang, not where they shine.
- Sterklicht makes the image small (64 points wide or high, at most 150 frames) and
  stores it in the show. With **×** you remove it, as long as no cue or fader uses
  it.
- You can't import videos yet. Turn them into a GIF, preferably shorter than half a
  minute.

### Smoke and haze

Patch your smoke machine or hazer like a fixture: with a profile from the library
(kind Smoke or Hazer) or one of the built-in profiles (**Smoke machine**, **Smoke
machine with fan**, **Hazer**). Sterklicht recognises the smoke channel and the
fan. If a machine has an "off" section at the bottom of the channel (for example
0–31 does nothing), any value above 0 still turns it on. Two smoke channels (on/off
and amount) share one slider.

- **Haze level in a cue**: select the hazer, put **Smoke** (and the **Fan**) in the
  programmer and record. It tracks like any other value.
- **Playback → Smoke and haze**: **Burst** (80% · 4 s by default), **Smoke** for as
  long as you hold it, and the **Haze timer** (by default 5 s on, every 60 s, at
  40%). You change the defaults with **Settings…**. Burst and hold go to the smoke
  machines, the timer to the hazers (if you have only one kind, to that one).
- **Smoke in a cue**: edit the cue and tap **Smoke…**: a burst, and/or starting or
  stopping the haze timer. This happens on GO to that cue (not on Back).
- **Smoke off** (top right, also on the tablet) is the emergency stop: all smoke and
  haze at 0 until you release it again.

Safety: grandmaster, blackout, Focusing and effects leave the smoke alone. A smoke
machine (not a hazer) that gets smoke from a cue for longer than the maximum
duration (30 s by default) switches off by itself, with a message. After starting
Sterklicht, the smoke from the cue list only takes part after the first GO.

### Playback

**GO** (or the space bar) starts the next cue, **Back** goes back, **Pause** holds a
fade (GO or Pause again continues).

You edit cues **in the list itself**: tap a cue, then tap the number, the label or a
time to change it. **Enter** saves, **Tab** goes to the next box, **Esc** cancels.
Below the list are the buttons for the selected cue: **Effects off**, **Go to**,
**Copy…**, **Smoke…** and **Delete**. **Copy** makes a new cue. The copy gets exactly
the same look, label and times; the cues after it stay as they were. A number
between two cues (such as `2.5`) is fine too.

**Scenes and notes.** With **Note…** below the list you give the selected cue a
**scene heading** and a **note**. The scene heading appears as a yellow heading
above the cue, so you see the list by scene. The note is shown small below the
label, and large under **Current cue** while that cue is running. Under **Next** you
see the note of the next cue, for example "GO when the door closes".

**Cues that start by themselves.** The **Start** column shows how a cue begins:

| Start | What happens |
| --- | --- |
| GO | Normal: the cue waits for GO |
| Follow | Starts by itself as soon as the previous cue is completely finished (fade and delay) |
| After … s | Starts by itself that many seconds after the previous cue began |
| Timecode | Starts when the timecode passes this point (see [Timecode and clock time](#timecode-and-clock-time)) |
| Clock time | Starts every day at this time, for example 19:45 |

Tap the Start box of the selected cue to change it. That way you make a sequence
that runs on a single GO, for example lightning or a sunrise in steps. A sequence
only runs by itself after GO, not after Back or Go to. Pause holds it as well. Under
**Next** (on Playback and in the bottom bar) you see "follows by itself" or "by
itself in 2.5 s".

**Times per kind.** With **Times…** you give colour, position and beam their own fade
time and delay. Intensity always follows In, Out and Delay of the cue. So a colour
can change over 6 seconds while the light comes up in 2, or a moving head can wait 1
second before it moves. A cue with separate times gets the label **times** in the
list.

**Parts (part cues).** With **Parts…** you give small groups of fixtures within one
cue their own fade in, fade out and delay. Type the fixtures as `1-4, 7` or
`group 2`; for a new part the current selection is already filled in. Fixtures that
are not in a part follow the times of the cue. So the front can come up in 3
seconds, for example, while the backlight starts after 2 seconds and takes 6.
Separate times for colour, position and beam also apply to the parts. A cue with
parts gets the label **2 parts** (hover over it to see which).

**Tracking overview.** With **Tracking** (next to List, above the cue list) you see
all cues below each other and all fixtures side by side. Choose the kind above it:
Intensity, Colour, Position, Beam or Other. Each box shows what the cue does with
that fixture:

| Box | Meaning |
| --- | --- |
| light, bold | the cue changes the value |
| with a border | block: the cue sets the same value again (the fixture doesn't change, but later changes in earlier cues no longer track past this point) |
| grey | tracked: the value carries on from an earlier cue |
| red | the fixture goes off in this cue |
| empty | the fixture has not been used yet |

For intensity and position the value is in the box, for colour and beam the name of
the preset (or a dot). Hover over a box to see all values. The running cue has a
yellow border; tap a cue to select it, just like in the list.

**Move in Black.** You turn this on with the **Move in Black** button above the cue
list. Fixtures that are off and come on in the next cue then get their colour,
position and beam from that cue while it is still dark. On GO they come on correctly
straight away, without you seeing them turn or change colour. Preparing starts when
the cue is finished, after a short wait (1 s by default), and takes 2 s by default;
you set both with the same button. Under **Next** you see how many fixtures are
ready. Smoke and intensity are never prepared.

### Timecode and clock time

With timecode the lighting runs exactly in step with music or video. A time is
hours:minutes:seconds:frames, for example `00:01:30:12`; `1:30` is fine too.

In **Settings › Timecode and triggers**, choose where the time comes from:

| Source | When |
| --- | --- |
| Sterklicht's own clock | You start the clock yourself, together with the music |
| MIDI timecode (MTC) | An audio program or recorder sends MTC through a MIDI connection |
| Art-Net timecode | A media server or other program sends ArtTimeCode over the network |
| LTC (audio signal) | The timecode is recorded as sound on a track of a recorder, player or audio program |

MTC through the connection of the BCF2000 or MIDIcon does not work: those belong to
their own unit.

**Connecting LTC.** Connect the timecode track to a line input of the computer or of
a USB sound card and choose it under **Audio input**. If you don't see the input,
press **Search inputs again**. Left, right or another channel makes no difference,
and Sterklicht recognises the frame rate itself. Below it you see whether sound is
coming in and whether it contains timecode. If it doesn't work: turn the input up or
down, and turn noise suppression off. LTC that runs backwards is not read. Never send
LTC to the house speakers: it sounds like a loud, harsh beeping.

On **Playback**, the **Timecode** button (above the cue list) shows a box with the
time. If there are timed cues in the show, it is there automatically.

- **Start**, **To start** and **To time…** control the internal clock.
- **Cues follow** on: timecode and clock start cues. Off: only you do.
- **Record times**: let the time run and press GO at the right moments. Each cue gets
  the time at which you pressed. Cues on Follow, After … s or Clock time stay as they
  were. While recording, the timecode itself starts nothing.

**Spooling.** If the time jumps, the cue list goes to the cue that belongs there. If
you spool back to before the first time, the cue stays. If the timecode drops out,
the light stays as it is and you can simply carry on with GO. When the time comes
back, the list picks it up again.

**Clock time** uses the clock of the computer and works independently of the
timecode. If you start Sterklicht after that time, the cue is not caught up. All of
this applies to the main cue list, not to the cue list faders.

### Macros

A **macro** puts several actions under one button, for example "go to cue 6, wait 3
seconds, go to cue 1 and bring the front to 50% in 5 seconds". Macros belong to the
show and are saved in it.

**Making one.** On **Programming**, choose the **Macros** tab at the top and tap **New
macro**. Give it a name and add actions with **+ Step**:

| Kind | Actions |
| --- | --- |
| Cue list | GO, Back, Pause, Go to cue |
| Faders | Submaster or grandmaster to a level (with a fade time), blackout on/off/toggle, GO, Back and Go to cue on a cue list fader |
| Programmer | Select a group, apply a preset, a command such as `1 thru 4 @ 50`, clear the programmer |
| Effects | Stop effects, speed of all effects |
| Smoke | Smoke burst, haze timer on/off, smoke emergency stop on/off |

Under **Wait first** you enter how many seconds a step waits, counted from the start of
the previous step. With 0 it runs together with the previous one. A step does not wait
for a fade to finish: if you run a submaster for 5 seconds and something should only
happen after that, give the next step a waiting time of 5 seconds.

**Using one.** Tap the macro, on Programming or in the **Macros** bar below the cue
list on **Playback**. While it runs, the button lights up and you see which step it is
on. **Tapping it again stops it**: the steps still to come are dropped, and a fader
stays where it is. **Stop** on the right in the bar stops all macros. If you move a
fader yourself while a macro is running it, you take over; the rest of the macro
carries on.

**Changing one.** Right-click or long press the macro to open it again. You can also
copy or delete it there.

If a step fails (for example because a preset has been deleted), you see a message with
the name and the step, and the other steps simply carry on. If a cue gets another
number, "Go to cue" follows. What a macro does in the programmer you undo with Oops;
cues, faders, blackout and smoke you can't.

**On a control surface.** In **Settings** › **Control** you assign **Start/stop macro**
with the macro number to a button of the Stream Deck, the MIDIcon, the BCF2000 or
another MIDI device. The light or the key is on while the macro runs; on the Stream
Deck you also see the name and the step. **Stop all macros** can go on a button too. On
the tablet the macros are under **Cues**, also on a tablet that may only play back.

### Faders

Submasters, grandmaster and blackout. Prepare something on **Programming** and press
**Store programmer to submaster** here. With the fader you add those fixtures (the
highest intensity wins; the submaster takes over colour and position as soon as it is
above 0). The **grandmaster** dims everything, **Blackout** puts everything to black
(the button flashes red while blackout is on).

The first 7 submasters and the grandmaster are also in the bottom bar of every screen
(the playback bar).

**Group masters.** With **New group master…** you make a fader that dims all fixtures of
a group, on top of the cues, submasters and the programmer. A group master is at full
when you make it (and after opening a show); slide it down to lower the group, or
close it to turn the group off. That way you can keep the front a little lower during a
scene, for example, without changing cues. It leaves colour and position alone, and
Focusing and Highlight too.

**Cue list faders.** A fader can also play its own cue list, separate from the main cue
list: for example a series of colours for a band, or a look that you bring in during
the performance. Make one with **New cue list fader…** or record directly from
Programming with **To fader…** (choose "New cue list fader" there as well). On the fader
itself, **+ Record cue** adds the programmer as the next cue.

- **Fader up** starts the first cue; the fader is the strength of the list. Intensity
  adds to the main list (the highest wins), and the fader takes over colour and
  position.
- **GO** and **Back** below the fader go to the next or previous cue, with the times of
  that cue. GO on a closed fader opens it at once.
- Tap a cue to go straight to it; with ✎ you change the label and times or delete the
  cue. The running cue is blue, the next one has a dotted border.
- **Fader down** releases the list: next time it starts at cue 1 again.
- Effects that you include when recording run along, with the fader as their strength.

In the playback bar, a cue list fader has **GO** below it with the running cue. On the
BCF2000 (Masters mode) the top button above such a fader is its GO, and on the Stream
Deck you can put **GO cue list fader** on a key.

**Scene buttons.** For people who control the light without faders, such as a teacher with a
tablet, you can turn submasters into large buttons. Press **Scene buttons…** and tick the
submasters that get a button. For each button you choose:

- the **colour** of the button on the screen (this doesn't change the light);
- **In and out**: how many seconds the light takes to fade in and out;
- **Always separate**: this button doesn't go off when you choose another scene. Handy for
  house lights.

Use the arrows to put the buttons in order. At the top you choose whether the screen starts
with **One at a time** or **Together**. A cue list fader can be a button too: turning it on
starts its first cue. A group master can't be a button. How to use the buttons is explained
under [Tablet or phone](#tablet-or-phone).

### Output

What is really going out now, per DMX channel, as a percentage or 0–255: everything
combined (cue list, programmer, submasters, single channels, grandmaster and
blackout). A yellow line marks the start of each fixture; tap a channel to see which
fixture it belongs to.

### Channels

The single DMX channels, and the bank of the BCF2000. Single channels come on top of the
fixtures: the highest value wins.

### Saving the show

Sterklicht saves the show automatically after every change, with the previous version as
a backup, and after a restart carries on at the cue where it was:

- Windows: `%APPDATA%\Sterklicht\show.json`
- Linux: `~/.config/Sterklicht/show.json`

Under **Settings** › **Show file** you can download the show (for another computer, for
example), open a show or start a new one.

Sterklicht also makes **automatic backups**: at start-up, every 10 minutes if something
has changed, and before a show is opened or restored. The latest 50 are kept (the
`back-ups` folder next to the show). You restore one under **Settings** › **Backups**.

### Test show

To try Sterklicht without lights of your own, choose **Test show** on the welcome screen
or **Settings** › **Show file** › **Load test show**. The current show goes into a backup
first. The test show is a small theatre of 12 x 8 m with:

- 4 spots with colour wheel and gobo (1–4) on Bar 2, 4 LED washes (11–14) on Bar 1, 8 LED
  RGBW pars (21–28) on the floor upstage, 6 front lights (31–36) on the FOH bridge and a
  hazer (41);
- groups Spots, Washes, Pars, Front, Moving heads and Pars even;
- colour presets (White, Red, Amber, Blue, Green, Purple), position presets (Centre,
  Audience, Backdrop) and a beam preset;
- six cues: Preshow, Entrance, Dialogue (spots come in 1 s later, a part cue), Red, Party
  (starts by itself 4 s after Red, with effects) and End;
- four submasters, one of them with a colour wave over the pars;
- two macros: Interval and Applause.

On **Stage**, turn on **Live light** and press GO: you see the colours and beams on the
plan at once.

### Showcase

The **showcase** shows everything Sterklicht can do. Choose **Showcase** on the welcome
screen or **Settings** › **Show file** › **Load showcase**; the current show goes into a
backup first. You get a concert stage of 14 x 9 m with a band and 59 fixtures: spots and
washes on the bars, spots on the floor fanning upwards, a ring of LED pars above the band,
pars on two towers, blinders, a hazer and an LED wall of 8 strips with 32 pixels each. It
uses 3 universes; if Sterklicht has fewer, they are added automatically.

Open **Stage**, turn on **Live light** or choose **3D**, and press GO:

| Cues | What you see |
| --- | --- |
| 1–2 Doors open | A photo slides across the LED wall; the haze timer runs |
| 3–7 On the beat | Effects on the beat, a GIF of fire, a burst of smoke and a cue that follows by itself |
| 8–9 Ballad | Two spots on the singer, already turned in the dark by Move in Black |
| 10–17 Light show | A cue every 8 seconds, on timecode |
| 18–19 Finish | Applause and end |

- **Light show on timecode:** on **Playback**, press **Start** under **Timecode** on the right. Cues
  10 to 17 run by themselves, in just under a minute. GO works too.
- **On the beat:** without music the effects run at 120 beats per minute. Turn on
  **Listen** in **Settings** › **Music**, or tap along.
- **Faders:** an ordinary submaster, a group master (the LED wall), a cue list fader and
  faders with an image or effect on them.
- **Macros:** four examples, including a blinder and smoke with moving spots.
- **Lighting plan:** on Patch, use **Save lighting plan (MVR)** to see how the plan arrives
  in your drawing program.
- **Aiming:** in 3D, choose the spots, turn on **Aim** and tap someone in the band.

On the plan you see the LED wall pixel by pixel. In 3D each strip has one colour, the
average of its pixels.

> Do you have lights connected? Turn the outputs off or the grandmaster down first. The
> showcase has its own patch and also sends smoke, bright flashes and fast movements.

### Multiple screens

Each browser window is a **screen** with its own tabs. By default:

| Screen | Tabs |
| --- | --- |
| 1 · Playback | everything |
| 2 · Programming | Programming, Patch, Channels, Output |
| 3 · Faders | Faders, Channels, Output |

At the top right you see (and change) which screen a window is. Only screen 1 has the
modes; the other screens show all their tabs. Under **Settings** › **Screens** you change
names and tabs, and open a screen in its own window. Drag that window to the right
monitor and press ⛶ (or F11) for full screen.

In the **program**, Sterklicht remembers for each screen which monitor it was on and
whether it was full screen. Screens that were open when you quit Sterklicht open again by
themselves next time. A screen that you close yourself stays closed.

In the **browser version** a window remembers its number; you can also open
`http://localhost:8080/?scherm=2` directly.

### Settings

Everything to do with the rig: **Network** (DMX to the nodes), **RDM fixtures** (setting up
fixtures remotely), **Show file**, **Backups**, **MIDI devices**, **Tablet**, **Screens**
and where the files are.

**Language.** Sterklicht speaks Dutch and English. Choose the language under
**Settings › Program** (in Dutch: **Beheer › Programma**), or on the welcome screen at
startup. All screens and tablets switch straight away; the light and your show do not
change. Names you gave yourself stay as they are. The test show gets its names in the
language that is active when you load it. The log file and the command line options are
always in Dutch.

### Backup computer

A second computer running Sterklicht follows the show. If the first one fails, the second
takes over the light: same cue, same point in the fade, and the same state of faders,
programmer, effects, macros and smoke.

**What you need**

- Two computers with the same version of Sterklicht, on the same switch as the nodes.
  Preferably with a cable; Wi-Fi can stutter.
- The right outputs in **Settings** › **Network** on both, and the same number of
  universes. If something doesn't match, **Settings** › **Backup computer** says so.

**Pairing**

1. On the computer you operate: **Settings** › **Backup computer** › **This is the main
   computer**.
2. On the other one: **This is the backup**, then **Pair** next to the name of the main
   computer. If it isn't listed, enter its IP address.
3. Both screens show the same code. Choose **Allow** on the main computer.

The backup now receives the show from the main computer (its own show is backed up first)
and no longer sends anything to the network itself. You can't operate it in that state. At
the top of the main computer you see **Backup** with a green dot as long as the backup is
ready.

**If the main computer fails**

- After 1.5 seconds of silence the backup takes over the light. Until then the nodes hold
  the last look. To decide for yourself, turn off **Take over automatically**; you then
  press **Bring light here**.
- When the main computer returns, it first follows the backup. The light only goes back when
  you press **Hand back light** (on the backup) or **Bring light here** (on the main
  computer). There is no jump.
- If you simply quit the main computer, the backup does not take over. That way the light
  doesn't suddenly come back on after the show. So always move the light across first if you
  want to restart the main computer during a show.
- If only the cable was loose and both are still on, the computer you operated last keeps
  the light.

**Good to know**

- **Art-Net**: some nodes merge the output of two computers for up to 10 seconds after the
  last packet (the highest value wins). Fixtures that have to go down in that time follow a
  little later. This doesn't apply to sACN: the backup sends with priority 101 and the main
  computer with 100.
- **USB-DMX** is attached to one computer. If you have one adapter, set it up on both and
  move the plug after the takeover. If the backup has its own adapter, that one keeps
  sending the same state; put a DMX merger or switch in between.
- Control surfaces, MIDI, timecode settings and tablets are set up separately on each
  computer. If timecode comes in over MIDI or audio, it has to go to both.
- Smoke that you hold by hand stops at the takeover.
- Windows may ask whether Sterklicht is allowed on the network: allow it. The connection
  uses port 8088 (TCP and UDP).

### Other MIDI devices

With any other MIDI device (a keyboard, pad controller or fader box) you teach Sterklicht
what each button does. Connect the device, choose a function under **MIDI devices**, press
**Learn** and move the button or fader. The assignment is saved. Functions: GO, Back, Pause,
Blackout, Grandmaster, a submaster, **Stop effects**, **Speed of all effects**, **Speed of
submaster effects** (fader or encoder: centre = normal, fully left ¼×, right 4×),
**Smoke off** (emergency stop), **Smoke burst**, **Smoke (hold)** (smoke for as long as the
button is pressed) and **Haze timer on/off**.

**GO to cue** (with the cue number), **Timecode start/stop** and **Timecode to start** are
available too. Besides notes and CCs you can learn a **Program Change**.

### Timecode and triggers

Here you choose where the timecode comes from (see
[Timecode and clock time](#timecode-and-clock-time)), and whether other programs may start
cues. **Last received** shows what came in and whether it worked.

- **OSC**: over the network, for example from a sound computer, a tablet app or a Raspberry
  Pi. Turn it on and send to the address and port shown there (port 8000 by default, UDP). If
  Windows asks whether Sterklicht may use the network, choose **Allow**. You need to
  [pair](#osc-apps-on-a-tablet) a new device first.
- **MIDI Show Control**: GO (with or without a cue number), STOP (= Pause), RESUME, ALL OFF
  (= blackout), RESTORE and RESET. Set the same device number in the other program.

| OSC message | What happens |
| --- | --- |
| `/sterklicht/go`, `/back`, `/pause` | GO, Back, Pause |
| `/sterklicht/cue/5` | GO to cue 5 (or `/sterklicht/cue` with value 5) |
| `/sterklicht/blackout 1` | Blackout on; `0` is off |
| `/sterklicht/grandmaster 0.8` | Grandmaster, 0.0 to 1.0 |
| `/sterklicht/sub/3 0.5` | Submaster 3, 0.0 to 1.0 |
| `/sterklicht/subgo/3` | GO on cue list fader 3 |
| `/sterklicht/group/2`, `/preset/4` | Select a group, apply a preset |
| `/sterklicht/macro/3`, `/macrostop` | Start macro 3 (or stop it if it is running), stop all macros |
| `/sterklicht/smokeburst`, `/smokestop` | Smoke burst, smoke emergency stop on/off |
| `/sterklicht/tijdcode/start`, `/stop`, `/begin` | Internal timecode clock |
| `/sterklicht/beattap` | Tap the beat, see [Effects to music](#effects-to-music) |

Every address begins with `/sterklicht`. A button that also sends a 0 on release works fine:
that 0 doesn't count. Only `blackout` listens to the 0 as well.

### OSC apps on a tablet

A ready-made layout for TouchOSC is on the site, under
[Connections](https://bonzo261.github.io/sterklicht/en/connections.html).

With an app such as TouchOSC or Open Stage Control you build your own control panel on a
tablet. The faders and buttons in the app follow Sterklicht, also when someone else moves
them on the desk or the BCF2000.

1. In **Settings** › **Timecode and triggers**, tick **Receive OSC over the network**.
2. In the app, enter the IP address shown there. Send to port 8000, receive on port 9000
   (the **feedback port**). In TouchOSC you find this under Connections, OSC, as UDP.
3. Touch a button or fader in the app. On the desk **OSC app wants to pair** appears, with a
   code and the IP address. If your layout has a text field with the address
   `/sterklicht/tekst/koppelen`, it shows the same code. If it matches, press **Allow**.

Until you press Allow, the app does nothing, and that first touch doesn't count either. If
you choose **Deny**, that device doesn't ask again until you turn OSC off and on or restart
Sterklicht. Under **Paired OSC apps** you can revoke a pairing. This applies to every device
that sends OSC, so also to a sound computer. A program on the desk itself doesn't need to pair.

A paired app may do everything in the table above. Sterklicht recognises the app by its IP
address: if the tablet gets another address, you pair again. That is less strict than with a
regular tablet, so use OSC on a network with a password, not on the venue's public Wi-Fi.

**Making your own layout.** Give a fader or button an address from the table, with values
from 0 to 1. Sterklicht sends the state back on the same address. Write the addresses in
lower case.

- Make buttons momentary. They light up while the function is on, for example with `pause`,
  `smokestop`, `subtoggle/3`, `macro/3`, `group/2` and `cue/5`.
- Make `blackout` a toggle.
- A text field gets a name or cue from one of these addresses:

| Address for a text field | What it shows |
| --- | --- |
| `/sterklicht/tekst/cue`, `/tekst/volgende` | The current and the next cue |
| `/sterklicht/tekst/sub/3` | Name of submaster 3 |
| `/sterklicht/tekst/subgo/3` | The current cue of cue list fader 3 |
| `/sterklicht/tekst/group/2`, `/preset/4`, `/macro/3` | Name of a group, preset or macro |
| `/sterklicht/tekst/koppelen` | The code, then "Paired" |

While you are moving a fader yourself, Sterklicht leaves it alone. A quarter of a second
after you stop, the app gets the real state.

### Updates

Shortly after starting, Sterklicht checks whether there is a new version (a yellow dot then
appears on **Settings**). With **Check for updates** you look yourself. **Update now**
downloads the new version: on Windows the installer starts and Sterklicht quits (the show is
kept); with the AppImage on Linux the file is replaced and you start again. With the .deb
package the download page opens. Don't update during a performance.

### Tablet or phone

In **Settings** › **Tablet**, tick the box and restart Sterklicht. The addresses to open on
the tablet (same Wi-Fi/network) are then shown there. The easiest is
`http://sterklicht.local:8080`: it stays the same even if the computer gets another IP
address (iPad, iPhone, Windows, macOS and most Android devices know such `.local` names). If
that doesn't work, use the IP address below it. If two copies of Sterklicht run on the same
network, use the IP address as well.

On a tablet or phone you get dedicated screens that scale along, in landscape and portrait
(**Full** at the top right takes you to the normal controls):

- **Keypad**: the keypad of the programmer (`1 Thru 4 @ 70`, Enter; **Full** and **Out**
  execute at once), a slider and quick buttons for the intensity of the selection, your
  groups, **Clear programmer** and **Record**.
- **Focusing**: tap a fixture and it comes on at full in open white (moving heads to the
  centre); with **Other fixtures off** the rest goes off. ◀ and ▶ step through the fixtures
  one by one. The show and the programmer don't change: with **Stop** everything is as it
  was. Meanwhile the desk shows a yellow **Focusing** button at the top, with which you can
  stop it there too.
- **Cues**: the current and next cue, the cue list (tap twice = go to that cue), and large
  buttons **GO**, **Back** and **Pause**. With **Lock GO**, a phone in your pocket can't
  press anything.
- **Panel**: a control panel that fills the screen. Choose the layout at the top;
  **Close** takes you back.
  - **Faders**: eight submasters at a time (◀ and ▶ for the others), the grandmaster,
    Blackout and GO. Drag from anywhere on a fader; it does not jump to your finger.
    **Flash** puts a fader at full for as long as you hold it. A cue list fader has **GO**
    there, a group master **Out** or **Full**.
  - **Programming**: select fixtures with a group or the keypad and roll the wheels with
    your finger; up is more. Yellow = in the programmer. Your presets of the same kind are
    below.
  - **Both**: four faders next to the wheels and the keypad. This does not fit on a phone.
  - **Tape**: tap **Tape** and then a **+** below a fader to stick a piece, or tap a piece
    of tape to change it. Write with your finger or choose **Type**. You choose the colour of
    the tape and the pen, and **Longer** extends the piece under the next faders. **Undo
    stroke** removes the last line, **Wipe clean** everything and **Pull off** the whole
    piece. The tape is saved in the show and appears on every tablet. It belongs to the
    position of the fader: if you put something else on that fader, the tape stays.
- **Scenes** (only if the show has [scene buttons](#faders)): large buttons to turn scenes on
  and off. One tap is on, another tap is off; the light fades in and out smoothly.
  - **One at a time**: if you choose another scene, the previous one fades out while the new
    one fades in. A fixture that is in both stays on and changes colour.
  - **Together**: scenes stay on over each other until you turn them off. If they share a
    fixture, the highest brightness counts and the colour of the scene chosen last.
  - **All off** fades out all scenes. **Brightness** is the grandmaster.

You have to **pair** a tablet first. When it opens the address for the first time, it asks for
a name and shows a four-digit code. The desk then shows **Tablet wants to pair** with the name
and the same code. If the code matches, press **Allow**; otherwise **Deny**. A paired tablet
remembers this and can take control straight away next time. Under **Paired tablets** you see
which tablets there are and whether they are connected now; with **Revoke** you take the access
away again (the tablet then goes back to the pairing screen at once). Only the desk itself can
approve tablets, quit Sterklicht and turn tablet access on or off.

**Tablet permissions.** Next to each paired tablet you choose what it may do:

- **All**: Keypad, Focusing, Cues and Panel (as above);
- **Playback only**: the faders of the Panel and the Cues screen, with GO, Back, Pause, jumping to a cue, macros, the
  smoke burst and the smoke emergency stop. Handy for a stage manager or a second operator;
- **Scenes only**: only the Scenes screen, without tabs or other buttons;
- **View only**: only see which cue is running and what comes next.

A restricted tablet doesn't get the full controls either (the desk's address sends it to the
tablet screens), and the desk itself checks what comes in. If you change the permissions, the
tablet gets them at once; it doesn't have to pair again.

### Android app

With the Android app you play a show from your phone or tablet, without a PC. The phone then
sends Art-Net to your nodes itself. You create and edit the show on the PC. If you only want
to control the PC remotely, you don't need this app: see
[Tablet or phone](#tablet-or-phone).

The app is a trial version. Practise with your own fixtures before you use it for a
performance.

**Installing.** You need Android 8 or later. On your phone, download the file
`Sterklicht_…_android.apk` and open it. The app is not in the Play Store, so Android asks
whether you want to allow apps from this source. Install a new version over the old one; your
show is kept. If you had a test version from before the first release with the app, uninstall
that first.

**There are two ways to put a show on your phone:**

- **Open a file**: choose a show file that is on your phone.
- **Get from the PC**: on the PC, tick the box in **Settings** › **Tablet**, as for a tablet,
  and connect the phone to the same network. The app looks for the PC; if it finds nothing,
  enter the address shown on the PC. Allow the phone on the PC if the same code is shown
  there. The app gets the show straight away. If you change it on the PC later, press **Get
  from the PC** again and then **Get the show**.

The phone has its own copy. Changes you make on the PC afterwards don't come across by
themselves.

**Choosing nodes.** Press **Search for nodes** and tap the nodes your fixtures are connected
to. If the app doesn't find one, enter its IP address. **The whole network** (broadcast) works
too, but stutters sooner on Wi-Fi.

**Playing the show.**

1. Quit Sterklicht on the PC. If both are sending, the fixtures flicker.
2. Press **Control the fixtures**. Only then does the phone send anything to your nodes.
3. Press **Playback**. You get the Cues screen, with **GO**, **Back** and **Pause**.
   If your show has [scene buttons](#faders), the Scenes screen opens; switch to Cues at the
   bottom. Here, **All off** also fades out a cue that is still on.

The light keeps running if you go to another app or turn the screen off. Meanwhile the Android
notifications show **Sterklicht is running**; **Stop** closes the app completely. After
stopping, many nodes hold the last look. If you want to end in the dark, first play a cue with
everything off.

**Does the light stutter?** That is usually the Wi-Fi. Connect the nodes to the router with a
network cable, so that only the phone is wireless. If the nodes are on Wi-Fi as well, each node
gets the signal at a slightly different moment. You notice this mostly with fast, hard changes:
fixtures on different nodes then don't switch at exactly the same time. Fixtures on the same
node do.

**What the app doesn't do:** programming, sACN, USB-DMX adapters, MIDI control surfaces, Stream
Deck and effects to live music.

## Behringer BCF2000

Connect the BCF2000 with USB (set it to USB mode, preset 1 as from the factory). Sterklicht
finds it by itself, also if you connect it later or unplug it for a moment. A green dot then
appears next to **BCF2000** at the top of the page.

If the dot is **yellow**, the unit sends messages that Sterklicht doesn't know: it is on another
preset, or preset 1 has been changed at some point. On the unit, choose preset 1 with the PRESET
buttons at the bottom right. If that doesn't help, press **Send layout to the BCF2000** in
Settings › Control › BCF2000. Sterklicht then sets preset 1 of the unit correctly itself (this
takes about 7 seconds). All buttons become ordinary push buttons.

If you want to keep the preset on the unit as it is, open **MIDI layout of the panel** below that
button and enter the MIDI channel and, for each row, the CC number of the first element (for
example channel 10, fader 1 = CC 1, encoder 1 = CC 41, top button 1 = CC 21, bottom button 1 =
CC 11). **Factory layout** resets everything.

It also works without Sterklicht, on Linux with `amidi -l` (find the port) and
`amidi -p hw:1,0,0 -i 50 -s sterklicht-bcf2000.syx`. You make that file with
`cargo run -p sterklicht-control --example bcf2000_syx`.

The unit has two modes: **Channels** and **Masters**. Switch by **pressing the eighth encoder**,
or on the **Faders** tab.

In both modes:

| On the BCF2000 | What it does |
| --- | --- |
| Bottom row button 1 | Back |
| Bottom row button 2 | GO |
| Bottom row button 3 | Pause (light on when paused) |

**Channels mode**: the 8 faders control 8 DMX channels at a time, a "bank". On the screen those
channels are blue. With ◀ ▶ on **Channels**, or **Bring here**, you move the bank.

| On the BCF2000 | What it does |
| --- | --- |
| Fader 1–8 | Channel of the bank |
| Top row buttons 1–8 | Channel at full, or off again. The light is on when the channel is on |
| Bottom row buttons 5 and 6 | Previous / next universe |
| Bottom row buttons 7 and 8 | Previous / next 8 channels |
| Encoder 1–8 | The 8 encoders of the encoder bar on Programming (the ring of lights shows the value) |

**Masters mode**:

| On the BCF2000 | What it does |
| --- | --- |
| Fader 1–7 | Submaster 1–7 (or 8–14 etc., see below) |
| Fader 8 | Grandmaster |
| Top row buttons 1–7 | Submaster at full, or off again |
| Top row button 8 | Blackout on/off (light = blackout) |
| Bottom row buttons 5 and 6 | Previous / next 7 submasters |
| Encoder 1–7 | Speed of the effects on that submaster (centre = normal) |
| Encoder 8 (turning) | Speed of all effects |

The speeds are also on **Faders**: below a submaster with an effect ("Speed 2×", tap = back to
normal) and under Masters (**Speed of all effects**, double tap = normal).

When something changes on a screen, the motorised faders move along.

**Linux:** if the BCF2000 doesn't work, check that your user is in the `audio` group.

## Elation MIDIcon

Connect the MIDIcon with USB. Sterklicht recognises it by itself and uses the fixed MIDI layout
from Elation's manual; you don't have to set anything on the unit itself. This is about the first
MIDIcon, with 8 faders, 32 buttons and 12 pads.

The default layout:

| On the MIDIcon | What it does |
| --- | --- |
| Fader 1–8 | Submaster 1–8 (8 further per page) |
| Master | Grandmaster |
| Blackout | Blackout (light = blackout) |
| Top button (a) below a playback | Submaster on/off; on a cue list fader GO |
| Bottom button (c) below a playback | Submaster at full while you press (flash) |
| Buttons 1–16 on the right | Group 1–16 |
| Buttons 17–32 on the right | Preset 1–16 |
| S1, S2, S3, S4 | GO, Back, Pause, clear programmer |
| Pads 1–5 | Smoke burst, smoke (hold), haze timer, smoke emergency stop, stop effects |
| Wheel 1 | Speed of all effects |

The page buttons on the left go through the submasters, those on the right through the groups and
presets, 16 pages each. The lights and the displays follow.

**Assigning your own functions** is done in **Settings** › **Control** › **Elation MIDIcon**. Tap an
element on the drawing (or press the button on the unit) and choose another function. Your own
choice is shown in yellow and applies on every page.

**Not found?** Sterklicht looks for a MIDI port with "MIDIcon" in its name. On some computers it has
another name, for example "USB Audio Device". In that case enter part of that name under **MIDIcon
not found?**.

## Elgato Stream Deck

Sterklicht talks to the Stream Deck over USB itself; you don't need the Elgato software. Connect the
Stream Deck and it works within a few seconds, also if you connect it later or unplug it for a
moment. All models with screen keys work (Original/MK1, MK.2, Mini, XL, Neo, +); Sterklicht
recognises the model itself.

**Close the Elgato Stream Deck app** (and remove it from start-up): two programs on one Stream Deck
at the same time doesn't go well.

The Stream Deck has **pages**. The default layout (15 keys):

| Page 1 | | | | |
| --- | --- | --- | --- | --- |
| GO | Back | Pause | Blackout | Page › |
| Sub 1 | Sub 2 | Sub 3 | Sub 4 | Sub 5 |
| Group 1 | Group 2 | Group 3 | Group 4 | Erase |

| Page 2 | | | | |
| --- | --- | --- | --- | --- |
| Sub 6 | Sub 7 | Sub 8 | Sub 9 | Page › |
| Preset 1 | Preset 2 | Preset 3 | Preset 4 | Preset 5 |
| Stop effects | Smoke burst | Haze timer | | Sub 10 |

Every key shows what it does, with the names from your show (group "Front", submaster "Front
light"). The keys show what is happening:

- **GO** shows the next cue (number and name), or "End".
- A **submaster** that is on, a **group** that is selected, and **Pause** light up yellow. A
  submaster goes to full while you hold the key (flash).
- **Blackout** flashes red while blackout is on.
- **Page ›** goes to the next page (after the last one, back to the first) and shows which page you
  are on.

**Assigning your own functions** is done in **Settings** › **Control** › **Stream Deck**. The keys are
shown there as on the device. Tap a key (or press it on the Stream Deck itself) and choose a
function, a text of your own and a colour. With **+ Page** you make an extra page. The layout and the
brightness are saved on this computer and apply to every show. **Reset all to default** brings
back the default layout.

**Linux:** the .deb package takes care of access to the Stream Deck (after installing, unplug it and
plug it in again once). With the AppImage, the command for the udev rule is in Settings under "Stream
Deck not found?".
