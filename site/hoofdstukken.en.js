// Verdeelt docs/manual.en.md over de pagina's van de Engelse site; zie
// hoofdstukken.js. `nl` is de slug van hetzelfde hoofdstuk in het Nederlands.
// Beeld, `smal` en `na` komen daarvandaan, alleen de titels, `alt` en `film` staan hier.
const NL = new Map(require("./hoofdstukken.js").flatMap((g) => g.lijst).map((p) => [p.slug, p]));
const h = (nl, slug, titel, koppen, alt, film) => {
  const { beeld, smal, na } = NL.get(nl);
  return { nl, slug, titel, koppen, beeld, smal, na, alt, film };
};
module.exports = [
  { groep: "Getting started", lijst: [
    h("installeren", "installing", "Installing", ["Installing"], undefined, { naam: "Installing Sterklicht", duur: 96 }),
    h("starten", "starting", "Starting and stopping", ["Starting", "Working with Sterklicht"], "The welcome screen: continue with the last show, new show, test show or open show", { naam: "Starting and the test show", duur: 92 }),
    h("testshow", "test-show", "The test show", ["Test show"], "The test show on the Stage tab, with Live light on"),
    h("demoshow", "showcase", "The showcase", ["Showcase"], undefined, { naam: "The showcase", duur: 108 }),
    h("scherm", "screen", "The screen", ["The screen layout"], undefined, { naam: "The screen", duur: 86 }),
  ] },
  { groep: "Connecting DMX", lijst: [
    h("netwerk", "network", "Art-Net and sACN", ["Choosing a network", "Numbering"], "The DMX outputs window, with Art-Net, sACN and USB-DMX adapters", { naam: "Connecting DMX", duur: 62 }),
    h("usb-dmx", "usb-dmx", "USB-DMX adapter", ["USB-DMX adapter (without a node)"], undefined, { naam: "USB-DMX adapter", duur: 102 }),
    h("nodes", "nodes", "Setting up Art-Net nodes", ["Finding and setting up Art-Net nodes"], undefined, { naam: "Setting up Art-Net nodes", duur: 98 }),
    h("rdm", "rdm", "RDM", ["RDM: finding and setting up fixtures remotely"], undefined, { naam: "RDM", duur: 102 }),
  ] },
  { groep: "Building a show", lijst: [
    h("patch", "patch", "Patch", ["Patch"], "The Patch tab with the fixtures of the test show", { naam: "Patching fixtures", duur: 88 }),
    h("gdtf-mvr", "gdtf-mvr", "GDTF and MVR", ["GDTF and MVR"], undefined, { naam: "GDTF and MVR", duur: 102 }),
    h("toneel", "stage", "Stage and Live light", ["Stage"], "The Stage tab: plan view with the beams of the fixtures", { naam: "Stage and Live light", duur: 78 }),
    h("programmeren", "programming", "Programming", ["Programming"], "The Programming tab with four washes selected and the colour wheel", { naam: "Programming", duur: 88 }),
    h("effecten", "effects", "Effects", ["Effects"], "The buttons for effects on intensity, colour, position and beam", { naam: "Effects", duur: 76 }),
    h("muziek", "music", "Effects to music", ["Effects to music"], undefined, { naam: "Effects to music", duur: 82 }),
    h("pixels", "pixels", "LED strips and LED bars", ["Pixels: LED strips and LED bars"], undefined, { naam: "LED strips and LED bars", duur: 96 }),
    h("beelden", "images", "Photos and GIFs", ["Photos and GIFs"], undefined, { naam: "Photos and GIFs", duur: 90 }),
    h("rook", "smoke", "Smoke and haze", ["Smoke and haze"], undefined, { naam: "Smoke and haze", duur: 88 }),
  ] },
  { groep: "Playing a show", lijst: [
    h("afspelen", "playback", "Playback and cues", ["Playback"], "The Playback tab with the cue list and the GO button", { naam: "Running a show", duur: 78 }),
    h("tijdcode", "timecode", "Timecode and clock time", ["Timecode and clock time"], undefined, { naam: "Timecode and clock time", duur: 106 }),
    h("macros", "macros", "Macros", ["Macros"], "A macro with three steps", { naam: "Macros", duur: 92 }),
    h("faders", "faders", "Faders and submasters", ["Faders"], "The Faders tab with submasters and the grandmaster", { naam: "Faders and submasters", duur: 104 }),
    h("uitvoer", "output", "Output and channels", ["Output", "Channels"], "The Output tab with all DMX channels", { naam: "Output and channels", duur: 86 }),
  ] },
  { groep: "Control surfaces and tablet", lijst: [
    h("bcf2000", "bcf2000", "Behringer BCF2000", ["Behringer BCF2000"], "The drawing of the BCF2000 in Settings, with the function of each element", { naam: "Behringer BCF2000", duur: 102 }),
    h("midicon", "midicon", "Elation MIDIcon", ["Elation MIDIcon"], "The drawing of the MIDIcon in Settings, with the function of each element", { naam: "Elation MIDIcon", duur: 102 }),
    h("stream-deck", "stream-deck", "Elgato Stream Deck", ["Elgato Stream Deck"], "The keys of the Stream Deck as you assign them in Settings", { naam: "Stream Deck", duur: 74 }),
    h("midi", "midi", "Other MIDI devices", ["Other MIDI devices"], undefined, { naam: "Other MIDI devices", duur: 82 }),
    h("triggers", "triggers", "OSC and MIDI Show Control", ["Timecode and triggers", "OSC apps on a tablet"], undefined, { naam: "OSC and MIDI Show Control", duur: 104 }),
    h("tablet", "tablet", "Tablet or phone", ["Tablet or phone"], "The Cues screen on a phone, with a large GO button", { naam: "Pairing a tablet", duur: 78 }),
    h("android", "android", "Android app", ["Android app"], "The start screen of the Android app: choose a show, control the fixtures and choose nodes", { naam: "The Android app", duur: 92 }),
  ] },
  { groep: "Settings", lijst: [
    h("bewaren", "saving", "Saving shows and backups", ["Saving the show"], undefined, { naam: "Saving your show", duur: 80 }),
    h("schermen", "screens", "Multiple screens", ["Multiple screens"], undefined, { naam: "Multiple screens", duur: 78 }),
    h("reservecomputer", "backup-computer", "Backup computer", ["Backup computer"], undefined, { naam: "Backup computer", duur: 126 }),
    h("updates", "updates", "Settings and updates", ["Settings", "Updates"], undefined, { naam: "Settings and updates", duur: 78 }),
    h("opties", "options", "Start-up options", ["Options"], undefined, { naam: "Start-up options", duur: 80 }),
  ] },
];
