"use strict";
// Tabblad Programmeren: armaturen selecteren, waarden zetten, groepen, presets en cues opnemen.

const GROUPS = [
  ["intensity", "Intensiteit"], ["color", "Kleur"], ["position", "Positie"], ["beam", "Beam"], ["smoke", "Rook"], ["other", "Overig"],
];
const PRESET_KIND = { intensity: "intensity", color: "color", position: "position", beam: "beam" };
const QUICK_COLORS = [
  ["Wit", "#ffffff", { red: 1, green: 1, blue: 1, white: 1 }],
  ["Warm", "#ffc46b", { red: 1, green: 0.6, blue: 0.15, white: 1, amber: 1 }],
  ["Rood", "#ff2020", { red: 1 }],
  ["Oranje", "#ff8a00", { red: 1, green: 0.4, amber: 1 }],
  ["Geel", "#ffe600", { red: 1, green: 1 }],
  ["Groen", "#20d040", { green: 1 }],
  ["Cyaan", "#20e0ff", { green: 1, blue: 1 }],
  ["Blauw", "#2050ff", { blue: 1 }],
  ["Paars", "#9a40ff", { red: 0.5, blue: 1 }],
  ["Magenta", "#ff30d0", { red: 1, blue: 1 }],
];
// Theaterfilters (Lee). De kleuren zijn een benadering van wat de filter op een witte lamp doet.
const GEL_COLORS = [
  ["L002", "Rose Pink", "#ff5fb0"], ["L007", "Pale Yellow", "#fff6c4"], ["L008", "Dark Salmon", "#ff9a72"],
  ["L010", "Medium Yellow", "#ffe100"], ["L013", "Straw Tint", "#ffe7ae"], ["L020", "Medium Amber", "#ffb54d"],
  ["L021", "Gold Amber", "#ff9440"], ["L026", "Bright Red", "#e0002a"], ["L027", "Medium Red", "#c4001c"],
  ["L035", "Light Pink", "#ffc6d2"], ["L036", "Medium Pink", "#ff9fb8"], ["L048", "Rose Purple", "#d060c8"],
  ["L053", "Paler Lavender", "#e2daf6"], ["L058", "Lavender", "#9f70dc"], ["L068", "Sky Blue", "#4aa6ff"],
  ["L079", "Just Blue", "#2448ff"], ["L085", "Deeper Blue", "#1a2ec4"], ["L101", "Yellow", "#ffe800"],
  ["L103", "Straw", "#fff0c8"], ["L106", "Primary Red", "#f2002a"], ["L115", "Peacock Blue", "#00c4bc"],
  ["L117", "Steel Blue", "#aee2ea"], ["L119", "Dark Blue", "#1424a4"], ["L124", "Dark Green", "#00a050"],
  ["L126", "Mauve", "#b03090"], ["L132", "Medium Blue", "#2272ff"], ["L135", "Deep Golden Amber", "#ff6a00"],
  ["L139", "Primary Green", "#00a432"], ["L147", "Apricot", "#ffb07e"], ["L151", "Gold Tint", "#ffd8c8"],
  ["L152", "Pale Gold", "#ffdab0"], ["L161", "Slate Blue", "#70a8ff"], ["L164", "Flame Red", "#ff3412"],
  ["L181", "Congo Blue", "#3000a0"], ["L201", "Full CT Blue", "#a8c8ff"], ["L202", "Half CT Blue", "#d2e2ff"],
  ["L203", "Quarter CT Blue", "#e8efff"], ["L204", "Full CT Orange", "#ffc084"], ["L205", "Half CT Orange", "#ffd9aa"],
];
const COLOR_MIX = ["red", "green", "blue", "white", "amber", "uv", "cyan", "magenta", "yellow"];

let cmdText = "";
let lastWasCommand = false;
const sliderEls = new Map();  // attr -> {input, value, name}
let draggingAttr = null;
let xyEl = null;

function fixtures() { return S.show ? S.show.fixtures : []; }
function fixture(n) { return fixtures().find((f) => f.number === n); }
function selection() { return S.prog ? S.prog.selection : []; }
function progValues(n) { return (S.prog && S.prog.values[n]) || {}; }

/** Huidige waarde van een attribuut van een armatuur: uit de programmer of de uitvoer. */
function valueOf(n, attr) {
  const p = progValues(n)[attr];
  if (typeof p === "number") return p;
  const o = S.output[n];
  return o && o[attr] !== undefined ? o[attr] : null;
}

// --- Tegels ----------------------------------------------------------------
function tileColor(n) {
  const o = S.output[n]; if (!o) return null;
  const c = (a) => (o[a] || 0) / FULL;
  const has = (a) => o[a] !== undefined;
  if (!COLOR_MIX.some(has)) return wheelColor(n, o);
  let r = c("red"), g = c("green"), b = c("blue");
  if (has("cyan") || has("magenta") || has("yellow")) { r = 1 - c("cyan"); g = 1 - c("magenta"); b = 1 - c("yellow"); }
  const w = c("white") * 0.6 + c("amber") * 0.3;
  r = Math.min(1, r + w); g = Math.min(1, g + w * 0.9); b = Math.min(1, b + w * 0.7);
  const hex = (x) => Math.round(x * 255).toString(16).padStart(2, "0");
  return "#" + hex(r) + hex(g) + hex(b);
}

/** Kleur van een kleurenwiel, als het profiel de kleur van het huidige vak kent. */
function wheelColor(n, o) {
  if (o.color_wheel === undefined) return null;
  const f = fixture(n); if (!f) return null;
  const c = f.controls.find((x) => x.attr === "color_wheel");
  if (!c || !c.ranges.some((r) => r.color)) return null;
  const v = o.color_wheel / 257;
  let best = null;
  for (const r of c.ranges) if (!best || Math.abs(r.value - v) < Math.abs(best.value - v)) best = r;
  return best && best.color ? best.color : null;
}

function renderTiles() {
  const box = $("tiles"); box.replaceChildren();
  const list = fixtures();
  $("tilesempty").hidden = list.length > 0;
  const sel = selection();
  for (const f of list) {
    const inProg = Object.keys(progValues(f.number)).length > 0;
    box.append(el("div", {
      class: "tile" + (sel.includes(f.number) ? " sel" : "") + (inProg ? " prog" : ""),
      dataset: { n: f.number }, role: "button", tabindex: 0,
      onclick: () => cmd("toggle", { fixture: f.number }),
    },
    el("span", { class: "n" }, String(f.number)),
    el("span", { class: "t", title: f.type_name }, f.label || f.type_name),
    el("span", { class: "lvl" }),
    el("span", { class: "sw", hidden: true }),
    f.moving_head ? el("span", { class: "mh" }, "MH") : null));
  }
  updateTiles();
}

function updateTiles() {
  for (const t of document.querySelectorAll("#tiles .tile")) {
    const n = Number(t.dataset.n);
    const o = S.output[n] || {};
    t.querySelector(".lvl").textContent = pctLabel(o.dimmer);
    const c = tileColor(n), sw = t.querySelector(".sw");
    sw.hidden = !c;
    if (c) sw.style.background = c;
  }
}

// --- Groepen ---------------------------------------------------------------
function renderGroups() {
  const box = $("groups"); box.replaceChildren();
  const groups = S.show ? S.show.groups : [];
  if (!groups.length) box.append(el("span", { class: "muted small" }, "Nog geen groepen. Selecteer armaturen en sla ze op als groep."));
  for (const g of groups) {
    box.append(el("button", {
      type: "button", title: "Groep " + g.id + ": " + g.fixtures.join(", ") + " (lang drukken of rechts klikken: verwijderen)",
      onclick: () => cmd("select_group", { id: g.id }),
      oncontextmenu: async (e) => {
        e.preventDefault();
        if (await ask("Groep " + g.id + " (" + g.name + ") verwijderen?", [], "Verwijderen")) cmd("delete_group", { id: g.id });
      },
    }, g.name));
  }
}

$("grp-store").onclick = async () => {
  if (!selection().length) { message("Selecteer eerst armaturen.", true); return; }
  const groups = S.show.groups;
  const next = groups.reduce((m, g) => Math.max(m, g.id), 0) + 1;
  const r = await ask("Selectie als groep opslaan", [
    { id: "id", label: "Groep", value: String(next), options: [[String(next), "Nieuwe groep (" + next + ")"], ...groups.map((g) => [String(g.id), "Vervang " + g.id + ": " + g.name])] },
    { id: "name", label: "Naam", value: "" },
  ], "Opslaan");
  if (r) cmd("store_group", { id: Number(r.id), name: r.name });
};

// --- Commandoregel ---------------------------------------------------------
function setCmd(t) {
  cmdText = t.replace(/\s+/g, " ").replace(/^ /, "");
  $("cmdtext").textContent = cmdText;
}

function key(k) {
  const words = { thru: " thru ", plus: " + ", minus: " - ", at: " @ ", full: " vol", out: " uit", group: " groep ", preset: " preset ", home: " home" };
  if (k === "back") {
    let t = cmdText.trimEnd();
    t = /[\d.]$/.test(t) ? t.slice(0, -1) : t.replace(/\s*\S+$/, "");
    setCmd(t + (!t || /[\d.]$/.test(t) ? "" : " "));
  }
  else if (k === "clear") setCmd("");
  else if (k === "enter") runCmd();
  else setCmd(cmdText + (words[k] || k));
}

function runCmd() {
  const t = cmdText.trim();
  if (!t) return;
  lastWasCommand = true;
  cmd("command", { text: t });
}

const KEYS = [
  ["7", "7"], ["8", "8"], ["9", "9"], ["Thru", "thru"], ["⌫", "back"],
  ["4", "4"], ["5", "5"], ["6", "6"], ["+", "plus"], ["C", "clear"],
  ["1", "1"], ["2", "2"], ["3", "3"], ["−", "minus"], ["Enter", "enter"],
  ["0", "0"], [",", "."], ["@", "at"], ["Vol", "full"],
  ["Groep", "group"], ["Preset", "preset"], ["Uit", "out"], ["Home", "home"],
];
for (const [label, k] of KEYS) {
  $("keypad").append(el("button", { type: "button", class: k === "enter" ? "enter" : "", onclick: () => key(k) }, label));
}

document.addEventListener("keydown", (e) => {
  if (currentTab !== "prog" || e.ctrlKey || e.metaKey || e.altKey) return;
  const t = e.target;
  if (t && (t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA")) return;
  if (document.querySelector("dialog[open]")) return;
  const map = { "+": "plus", "-": "minus", "@": "at", "Enter": "enter", "Backspace": "back", "Escape": "clear",
    ",": ".", ".": ".", "t": "thru", "f": "full", "o": "out", "g": "group", "p": "preset", "h": "home", " ": null };
  if (/^[0-9]$/.test(e.key)) { key(e.key); e.preventDefault(); }
  else if (e.key in map) { e.preventDefault(); if (map[e.key]) key(map[e.key]); }
});

on("programmer", (m) => {
  if (m.message) {
    $("cmdmsg").textContent = m.message; $("cmdmsg").className = "cmdmsg";
    if (lastWasCommand) setCmd("");
  }
  lastWasCommand = false;
});
on("error", (m) => {
  if (lastWasCommand) { $("cmdmsg").textContent = m.message; $("cmdmsg").className = "cmdmsg bad"; }
  lastWasCommand = false;
});

// --- Attributen ------------------------------------------------------------
/** Alle bedieningen van de geselecteerde armaturen, per attribuut (van de eerste armatuur die hem heeft). */
function selectedControls() {
  const out = new Map();
  for (const n of selection()) {
    const f = fixture(n); if (!f) continue;
    for (const c of f.controls) if (!out.has(c.attr)) out.set(c.attr, { ...c, fixture: n });
  }
  return out;
}

function presetButtons(kind) {
  const presets = (S.show ? S.show.presets : []).filter((p) => p.kind === kind);
  const sel = selection();
  const box = el("div", { class: "presets" });
  for (const p of presets) {
    const usable = p.fixtures.some((f) => sel.includes(f));
    box.append(el("button", {
      type: "button", disabled: !usable, title: "Preset " + p.id + " (lang drukken of rechts klikken: verwijderen)",
      onclick: () => cmd("apply_preset", { id: p.id }),
      oncontextmenu: async (e) => {
        e.preventDefault();
        if (await ask("Preset " + p.id + " (" + p.name + ") verwijderen?", [], "Verwijderen")) cmd("delete_preset", { id: p.id });
      },
    }, p.swatch ? el("span", { class: "sw", style: "background:" + p.swatch }) : null, p.name));
  }
  return presets.length ? box : null;
}

async function storePreset(kind, label) {
  const presets = S.show.presets.filter((p) => p.kind === kind);
  const next = S.show.presets.reduce((m, p) => Math.max(m, p.id), 0) + 1;
  const r = await ask(label + "-preset opslaan", [
    { text: "De " + label.toLowerCase() + "-waarden van de geselecteerde armaturen in de programmer worden bewaard. Cues die de preset gebruiken, veranderen mee als je hem later bijwerkt." },
    { id: "id", label: "Preset", value: String(next), options: [[String(next), "Nieuwe preset (" + next + ")"], ...presets.map((p) => [String(p.id), "Bijwerken " + p.id + ": " + p.name])] },
    { id: "name", label: "Naam (leeg = houden)", value: "" },
  ], "Opslaan");
  if (r) cmd("store_preset", { id: Number(r.id), name: r.name, kind, merge: Number(r.id) !== next });
}

function slider(c) {
  const input = el("input", { type: "range", min: 0, max: 1000, "aria-label": c.label });
  const v = el("span", { class: "v" });
  const name = el("span", { class: "name" }, c.label);
  input.addEventListener("pointerdown", () => { draggingAttr = c.attr; });
  const up = () => { draggingAttr = null; };
  input.addEventListener("pointerup", up);
  input.addEventListener("pointercancel", up);
  input.addEventListener("input", () => {
    const val = Math.round(Number(input.value) / 1000 * FULL);
    v.textContent = pct16(val) + "%";
    cmdThrottled("attr:" + c.attr, "set", { attr: c.attr, value: val });
  });
  sliderEls.set(c.attr, { input, v, name, fixture: c.fixture });
  const row = el("div", { class: "slider" }, name, input, v);
  if (!c.ranges.length) return row;
  const ranges = el("div", { class: "ranges" });
  for (const r of c.ranges.slice(0, 24)) {
    ranges.append(el("button", { type: "button", title: r.name, onclick: () => cmd("set", { attr: c.attr, value: r.value * 257 }) },
      r.color ? el("span", { class: "sw", style: "background:" + r.color }) : null, r.name));
  }
  return el("div", null, row, ranges);
}

function xyPad(fixtureNo) {
  const dot = el("span", { class: "dotp" });
  const lbl = el("span", { class: "lbl" });
  const pad = el("div", { class: "xy", "aria-label": "Pan en tilt" }, dot, lbl);
  const set = (e) => {
    const r = pad.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    const y = Math.min(1, Math.max(0, (e.clientY - r.top) / r.height));
    place(x * FULL, y * FULL);
    cmdThrottled("xy-pan", "set", { attr: "pan", value: Math.round(x * FULL) });
    cmdThrottled("xy-tilt", "set", { attr: "tilt", value: Math.round(y * FULL) });
  };
  const place = (pan, tilt) => {
    dot.style.left = (pan / FULL * 100) + "%";
    dot.style.top = (tilt / FULL * 100) + "%";
    lbl.textContent = "Pan " + pct16(pan) + "% · Tilt " + pct16(tilt) + "%";
  };
  pad.addEventListener("pointerdown", (e) => { pad.setPointerCapture(e.pointerId); draggingAttr = "xy"; set(e); });
  pad.addEventListener("pointermove", (e) => { if (draggingAttr === "xy") set(e); });
  const up = () => { draggingAttr = null; };
  pad.addEventListener("pointerup", up);
  pad.addEventListener("pointercancel", up);
  xyEl = { place, fixture: fixtureNo };
  return pad;
}

function quickColor(spec, controls, drag) {
  const attrs = COLOR_MIX.filter((a) => controls.has(a));
  const cmy = attrs.includes("cyan") || attrs.includes("magenta") || attrs.includes("yellow");
  for (const a of attrs) {
    let v = spec[a] || 0;
    if (cmy && (a === "cyan" || a === "magenta" || a === "yellow")) {
      const src = { cyan: "red", magenta: "green", yellow: "blue" }[a];
      v = 1 - (spec[src] || 0);
    }
    if (drag) cmdThrottled("col:" + a, "set", { attr: a, value: Math.round(v * FULL) });
    else cmd("set", { attr: a, value: Math.round(v * FULL) });
  }
}

// --- Kleurwiel ---------------------------------------------------------------
// Rondom = kleur (tint), van midden naar rand = verzadiging (midden is wit).
// De helderheid regel je met de intensiteit.
let wheelEl = null;
const WHEEL = 240;

function hsvToRgb(h, s, v) {
  const f = (n) => { const k = (n + h * 6) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); };
  return [f(5), f(3), f(1)];
}
function rgbToHs(r, g, b) {
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  let h = 0;
  if (d > 0) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h /= 6; if (h < 0) h += 1;
  }
  return [h, max === 0 ? 0 : d / max];
}

function colorWheel(controls, fixtureNo) {
  const canvas = el("canvas", { width: WHEEL, height: WHEEL, class: "wheelc", "aria-label": "Kleurwiel" });
  const ctx = canvas.getContext("2d");
  const img = ctx.createImageData(WHEEL, WHEEL), R = WHEEL / 2;
  for (let y = 0; y < WHEEL; y++) for (let x = 0; x < WHEEL; x++) {
    const dx = x - R + 0.5, dy = y - R + 0.5, d = Math.hypot(dx, dy), i = (y * WHEEL + x) * 4;
    if (d > R) continue;
    const h = (Math.atan2(dy, dx) / (2 * Math.PI) + 1) % 1;
    const [r, g, b] = hsvToRgb(h, d / R, 1);
    img.data[i] = r * 255; img.data[i + 1] = g * 255; img.data[i + 2] = b * 255;
    img.data[i + 3] = d > R - 1 ? 128 : 255;
  }
  ctx.putImageData(img, 0, 0);
  const mark = el("div", { class: "wheelmark" });
  const wrap = el("div", { class: "wheel" }, canvas, mark);
  const place = (h, sat) => {
    const a = h * 2 * Math.PI, rr = sat * (R - 2);
    mark.style.left = (R + Math.cos(a) * rr) + "px";
    mark.style.top = (R + Math.sin(a) * rr) + "px";
    mark.hidden = false;
  };
  const pick = (e) => {
    const b = canvas.getBoundingClientRect();
    const dx = (e.clientX - b.left) / b.width * WHEEL - R, dy = (e.clientY - b.top) / b.height * WHEEL - R;
    const h = (Math.atan2(dy, dx) / (2 * Math.PI) + 1) % 1, sat = Math.min(1, Math.hypot(dx, dy) / R);
    const [r, g, bl] = hsvToRgb(h, sat, 1);
    place(h, sat);
    quickColor({ red: r, green: g, blue: bl }, controls, true);
  };
  canvas.addEventListener("pointerdown", (e) => { draggingAttr = "wheel"; canvas.setPointerCapture(e.pointerId); pick(e); });
  canvas.addEventListener("pointermove", (e) => { if (draggingAttr === "wheel") pick(e); });
  const up = () => { if (draggingAttr === "wheel") draggingAttr = null; };
  canvas.addEventListener("pointerup", up);
  canvas.addEventListener("pointercancel", up);
  mark.hidden = true;
  wheelEl = { place, mark, fixture: fixtureNo };
  return wrap;
}

function updateWheel() {
  if (!wheelEl || draggingAttr === "wheel") return;
  const n = wheelEl.fixture, get = (a) => valueOf(n, a);
  let r = get("red"), g = get("green"), b = get("blue");
  if (r === null && get("cyan") !== null) { r = FULL - get("cyan"); g = FULL - (get("magenta") || 0); b = FULL - (get("yellow") || 0); }
  if (r === null || g === null || b === null) { wheelEl.mark.hidden = true; return; }
  if (Math.max(r, g, b) === 0) { wheelEl.mark.hidden = true; return; }
  const [h, sat] = rgbToHs(r / FULL, g / FULL, b / FULL);
  wheelEl.place(h, sat);
}

// --- Indeling van het eigenschappenvak ---------------------------------------
// Tabjes per soort (Intensiteit, Kleur, ...), plus Effecten en Alles. "Alleen gewijzigd"
// toont alleen wat in de programmer staat; "Compact" zet schuiven in twee kolommen.
// In "Alles" kun je soorten inklappen; dat wordt onthouden.
const attrPrefs = Object.assign({ tab: "intensity", changed: false, compact: false, collapsed: [] },
  JSON.parse(localStorage.getItem("sterklicht-eigenschappen") || "{}"));
function saveAttrPrefs() { localStorage.setItem("sterklicht-eigenschappen", JSON.stringify(attrPrefs)); }
let shownTab = null;
let changedKey = "";

/** Attributen die bij de geselecteerde armaturen in de programmer staan. */
function changedAttrs() {
  const out = new Set();
  for (const n of selection()) for (const a of Object.keys(progValues(n))) out.add(a);
  return out;
}

function hexToSpec(hex, controls) {
  const r = parseInt(hex.slice(1, 3), 16) / 255, g = parseInt(hex.slice(3, 5), 16) / 255, b = parseInt(hex.slice(5, 7), 16) / 255;
  if (!controls.has("white")) return { red: r, green: g, blue: b };
  // RGBW: het gemeenschappelijke deel uit de witte led halen geeft een mooiere kleur.
  const w = Math.min(r, g, b);
  return { red: r - w, green: g - w, blue: b - w, white: w };
}

function gelPalette(controls) {
  const box = el("div", { class: "gels" });
  for (const [code, name, hex] of GEL_COLORS) {
    box.append(el("button", { type: "button", title: code + " " + name + " (benadering)", onclick: () => quickColor(hexToSpec(hex, controls), controls) },
      el("span", { class: "sw", style: "background:" + hex }), el("span", { class: "code" }, code), el("span", { class: "gname" }, name)));
  }
  return el("details", { class: "gelbox", open: attrPrefs.gels !== false,
    ontoggle: (e) => { attrPrefs.gels = e.target.open; saveAttrPrefs(); } },
  el("summary", null, "Filterkleuren (Lee)"), box);
}

/** Bouwt één soort (groep) op in `box`. */
function renderGroup(box, group, label, controls, onlyChanged, changed) {
  let list = [...controls.values()].filter((c) => c.group === group);
  const kind = PRESET_KIND[group];
  box.append(el("h3", null, label, el("span", { class: "spacer" }),
    kind ? el("button", { type: "button", onclick: () => storePreset(kind, label) }, "Preset opslaan") : null));
  if (kind) { const p = presetButtons(kind); if (p) box.append(p); }
  if (group === "color" && list.some((c) => COLOR_MIX.includes(c.attr))) {
    const sw = el("div", { class: "swatches" });
    for (const [name, css, spec] of QUICK_COLORS) {
      sw.append(el("button", { type: "button", title: name, style: "background:" + css, onclick: () => quickColor(spec, controls) }));
    }
    const mixer = [...controls.values()].find((c) => COLOR_MIX.includes(c.attr));
    box.append(el("div", { class: "colorrow" }, colorWheel(controls, mixer.fixture), sw));
    box.append(gelPalette(controls));
  }
  if (group === "position" && controls.has("pan") && controls.has("tilt")) {
    box.append(xyPad(controls.get("pan").fixture));
  }
  if (onlyChanged) list = list.filter((c) => changed.has(c.attr));
  const grid = el("div", { class: "sliders" });
  for (const c of list) {
    if (group === "position" && xyEl && (c.attr === "pan" || c.attr === "tilt")) continue;
    grid.append(slider(c));
  }
  if (grid.childElementCount) box.append(grid);
  else if (onlyChanged) box.append(el("p", { class: "muted small" }, "Nog niets gewijzigd. Zet \u201cAlleen gewijzigd\u201d uit om alle schuiven te zien."));
}

function renderAttrs() {
  const box = $("attrs"); box.replaceChildren();
  sliderEls.clear(); xyEl = null; wheelEl = null;
  const controls = selectedControls();
  const groups = GROUPS.filter(([g]) => [...controls.values()].some((c) => c.group === g));
  const tabs = [...groups, ["fx", "Effecten"]];
  if (groups.length > 1) tabs.push(["all", "Alles"]);
  let tab = attrPrefs.tab;
  if (!tabs.some(([g]) => g === tab)) tab = selection().length ? (groups[0] || ["fx"])[0] : null;
  shownTab = tab;
  const changed = changedAttrs();
  changedKey = [...changed].sort().join(",");
  const bar = $("attrtabs"); bar.replaceChildren();
  for (const [g, label] of tabs) {
    const touched = g !== "fx" && g !== "all" && [...controls.values()].some((c) => (g === c.group) && changed.has(c.attr));
    bar.append(el("button", { type: "button", role: "tab", class: (g === tab ? "on" : "") + (touched ? " touched" : ""),
      "aria-selected": String(g === tab), dataset: { tab: g },
      onclick: () => { attrPrefs.tab = g; saveAttrPrefs(); renderAttrs(); } }, label));
  }
  $("attr-changed").checked = attrPrefs.changed;
  $("attr-compact").checked = attrPrefs.compact;
  box.classList.toggle("compact", attrPrefs.compact);
  $("fx-card").hidden = tab !== "fx";
  box.hidden = tab === "fx";
  $("attrcard").querySelector(".attropts").hidden = tab === "fx" || !selection().length;
  if (tab === "fx") return;
  if (!selection().length) {
    box.append(el("p", { class: "empty" }, "Selecteer armaturen met de tegels of de commandoregel, bijv. 1 thru 4 Enter."));
    return;
  }
  if (tab === "all") {
    for (const [group, label] of groups) {
      const sec = el("details", { class: "attrgroup", open: !attrPrefs.collapsed.includes(group),
        ontoggle: (e) => {
          const set = new Set(attrPrefs.collapsed);
          if (e.target.open) set.delete(group); else set.add(group);
          attrPrefs.collapsed = [...set]; saveAttrPrefs();
        } }, el("summary", null, label));
      renderGroup(sec, group, label, controls, attrPrefs.changed, changed);
      sec.querySelector("h3").remove();
      const kind = PRESET_KIND[group];
      if (kind) sec.querySelector("summary").append(el("button", { type: "button", class: "small",
        onclick: (e) => { e.preventDefault(); storePreset(kind, label); } }, "Preset opslaan"));
      box.append(sec);
    }
  } else {
    const [, label] = groups.find(([g]) => g === tab);
    renderGroup(box, tab, label, controls, attrPrefs.changed, changed);
  }
  updateAttrs();
}
$("attr-changed").onchange = () => { attrPrefs.changed = $("attr-changed").checked; saveAttrPrefs(); renderAttrs(); };
$("attr-compact").onchange = () => { attrPrefs.compact = $("attr-compact").checked; saveAttrPrefs(); renderAttrs(); };

function updateAttrs() {
  updateWheel();
  for (const [attr, s] of sliderEls) {
    const val = valueOf(s.fixture, attr);
    const inProg = selection().some((n) => progValues(n)[attr] !== undefined);
    s.name.classList.toggle("prog", inProg);
    if (draggingAttr === attr) continue;
    if (val !== null) { s.input.value = Math.round(val / FULL * 1000); s.v.textContent = pct16(val) + "%"; }
    else s.v.textContent = "";
  }
  if (xyEl && draggingAttr !== "xy") {
    const pan = valueOf(xyEl.fixture, "pan"), tilt = valueOf(xyEl.fixture, "tilt");
    if (pan !== null && tilt !== null) xyEl.place(pan, tilt);
  }
}

// --- Opnemen ---------------------------------------------------------------
function recordMode() { return $("rec-cueonly").checked ? "cue_only" : "track"; }
$("rec-record").onclick = () => {
  cmd("record", { number: $("rec-number").value.trim() || null, mode: recordMode() });
  $("rec-number").value = "";
};
$("rec-update").onclick = () => {
  cmd("update", { number: $("rec-number").value.trim() || null, mode: recordMode() });
  $("rec-number").value = "";
};
$("prog-clear").onclick = () => cmd("clear");
$("prog-home").onclick = () => cmd("home");
$("prog-release").onclick = () => cmd("release", { attr: null });
$("sel-all").onclick = () => cmd("select", { fixtures: fixtures().map((f) => f.number) });
$("sel-none").onclick = () => cmd("select", { fixtures: [] });

let lastSelection = "";
on("showdata", () => { renderGroups(); renderTiles(); renderAttrs(); });
on("programmer", () => {
  renderTiles();
  const key = selection().join(",");
  const ck = [...changedAttrs()].sort().join(",");
  if (key !== lastSelection || (ck !== changedKey && !draggingAttr)) { lastSelection = key; renderAttrs(); } else updateAttrs();
  const n = S.prog ? Object.keys(S.prog.values).length + (S.prog.effects || []).length : 0;
  $("rec-update").disabled = $("rec-record").disabled = n === 0;
});
on("output", () => { updateTiles(); updateAttrs(); });
