# System requirements: how they were measured

This is the English version of the [Dutch page](systeemeisen.md). The
requirements themselves are in the [README](../README.en.md#system-requirements).
This page describes how they came about, so that the measurement can be repeated
after major changes.

## The measurement show

`build_large` in `crates/app/src/testshow.rs` creates a full rig of 468 channels
per universe: 8 spots (11 channels), 8 washes (15), 40 LED pars (RGBW) and 100
dimmers, 156 fixtures per universe in total. All fixtures are on the stage. Cue 1
turns everything on, with an effect running on every fixture (circle on the
spots, chase on washes and dimmers, rainbow on the pars). That is heavier than an
ordinary performance, where effects rarely run on all fixtures at once.

For comparison, the ordinary test show was measured too (23 fixtures, 1 universe).

## How to measure

```sh
cargo build --release -p sterklicht
MEETSHOW_DIR=/tmp/meet cargo test --release -p sterklicht meetshows -- --ignored
node tools/meten.js 8 prog 20   # show (1, 2, 4, 8, 16, demo, pixels), tab (play, prog, stage, 3d or -), seconds
STERKLICHT=/path/to/old/sterklicht node tools/meten.js 8 prog 20   # another version, to compare
cargo test --release -p sterklicht rekentijd -- --ignored --nocapture   # the calculation only, per frame
KWALITEIT=laag node tools/meten.js 8 stage 20   # Live light on Low
LIVELICHT_GL=1 node tools/meten.js 8 stage 20   # Live light always through WebGL
LIVE=0 node tools/meten.js 8 stage 20           # Stage without Live light
```

The script starts Sterklicht with the measurement show (Art-Net to 127.0.0.1, 44
refreshes per second), opens the control page in Chromium at Full HD, presses GO
and, after the fade, measures the processor load and memory of Sterklicht and of
the browser. It works on Linux, with Playwright.

## Results (12 December 2026)

Measured on a Linux machine with a 2.3 GHz Intel Xeon (4 cores), with Chromium
running without a graphics card (everything drawn in software, so the least
favourable situation for the screen). Processor: 100% = one core fully busy.

| | Fixtures | Sterklicht | Sterklicht memory | Screen: Playback | Screen: Programming | Screen: Stage with Live light | Screen memory |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Test show | 23 | 0.6% | 33 MB | – | 2.5% | 2% | 470 MB |
| 2 universes | 312 | 1.9% | 34 MB | 5% | 22% | 100% | 500–560 MB |
| 4 universes | 624 | 3.1% | 37 MB | 6% | 32% | 175–195% | 525–610 MB |
| 8 universes | 1248 | 7% | 40 MB | 10% | 44% | 245% | 530–715 MB |

What this shows:

- **Calculating the light and sending DMX are light work.** Even with 8 full
  universes and effects, Sterklicht itself uses less than a tenth of one core and
  about 40 MB. The output runs in its own thread and does not stutter when the
  screen is busy.
- **The screen determines the requirements.** The program window (WebView2 on
  Windows, WebKitGTK on Linux) uses about half a GB of memory; each extra screen
  is an extra window and costs more.
- **Live light with hundreds of fixtures was heavy** (the column above is the old
  version, with an SVG triangle per fixture). See below for how it is now.
- **Network:** 8 universes at 44 refreshes per second is about 1.5 Mbit/s. Any
  wired network can handle that; we don't recommend Wi-Fi for DMX.

## Live light, after the improvement

Live light is now drawn on a canvas underneath the stage: by the graphics chip
(WebGL) if there is one, otherwise simply by the processor. It is only redrawn
when something changes, and at most as often as the quality setting allows (Low
6, Normal 30, High 60 times per second). The output arrives 10 times per second,
so with effects running it is in practice drawn 10 times per second (6 on Low).
The fixtures themselves (the SVG on top) are now only updated when their colour,
position or selection changes.

The same machine and measurement show, on the Stage screen:

| | Without Live light | Live light, old | Live light Normal | Live light Low |
| --- | ---: | ---: | ---: | ---: |
| 2 universes | 22% | 100% | 26% | 22% |
| 4 universes | – | 175–195% | 35% | 32% |
| 8 universes | 58% | 245% | 62% | 55% |

This machine has no graphics chip, so Chromium only has WebGL in software
(SwiftShader), which is slower than the ordinary canvas (8 universes: 90% versus
62%). Sterklicht recognises software WebGL like this and uses the canvas instead.
With a real graphics chip, the chip does the drawing and Live light costs the
processor almost nothing.

What remains is mainly updating the fixtures themselves on the stage (1248
fixtures with 8 universes). Live light now adds little to that; on Low, nothing
measurable at all.

## Calculation, after the improvement of 24 December 2026

`pixels` is 16 universes full of LED strips (2720 pixels) with a rainbow across
all pixels. Old and new were measured one after the other on the same machine
(Linux, 4 cores, no graphics chip). The figures can't be compared with the tables
above, because those came from a different machine and an older version.

| | Old | New |
| --- | ---: | ---: |
| Sterklicht, 8 universes | 12% | 6% |
| Sterklicht, 16 universes | 34% | 11% |
| Sterklicht, 16 universes of LED strips | 24% | 11% |
| Programming screen, 8 universes | 50% | 21% |
| Stage screen with Live light, 8 universes | 72% | 66% |

- An effect remembers which fixtures take part and where they are in the row,
  until the show or the effect changes. Previously this was looked up again for
  every frame.
- The screens receive the frame that has just been sent out, instead of a
  calculation of their own. If nobody is watching, nothing is calculated for them.
- Programming only updates what changes and is in view.
- 3D keeps fixtures that are not moving on a light map of their own. If 4 fixtures
  move in the showcase, the light on the floor, backdrop and scenery takes 16 ms
  per image instead of 261 ms (without a graphics chip). If all fixtures move, it
  is as heavy as before.
