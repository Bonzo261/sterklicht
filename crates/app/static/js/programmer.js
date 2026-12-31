"use strict";
// Tabblad Programmeren: armaturen selecteren, waarden zetten, groepen, presets en cues opnemen.

const GROUPS = [
  ["intensity", tx("Intensiteit")], ["color", tx("Kleur")], ["position", tx("Positie")], ["beam", "Beam"], ["smoke", tx("Rook")], ["other", tx("Overig")],
];
const PRESET_KIND = { intensity: "intensity", color: "color", position: "position", beam: "beam" };
const QUICK_COLORS = [
  [tx("Wit"), "#ffffff", { red: 1, green: 1, blue: 1, white: 1 }],
  ["Warm", "#ffc46b", { red: 1, green: 0.6, blue: 0.15, white: 1, amber: 1 }],
  [tx("Rood"), "#ff2020", { red: 1 }],
  [tx("Oranje"), "#ff8a00", { red: 1, green: 0.4, amber: 1 }],
  [tx("Geel"), "#ffe600", { red: 1, green: 1 }],
  [tx("Groen"), "#20d040", { green: 1 }],
  [tx("Cyaan"), "#20e0ff", { green: 1, blue: 1 }],
  [tx("Blauw"), "#2050ff", { blue: 1 }],
  [tx("Paars"), "#9a40ff", { red: 0.5, blue: 1 }],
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
  ["L126", "Mauve", "#b03090"], ["L132", "Medium Blue", "#2272ff"], ["L134", "Golden Amber", "#ff9048"],
  ["L135", "Deep Golden Amber", "#ff6a00"],
  ["L139", "Primary Green", "#00a432"], ["L147", "Apricot", "#ffb07e"], ["L151", "Gold Tint", "#ffd8c8"],
  ["L152", "Pale Gold", "#ffdab0"], ["L154", "Pale Rose", "#ffd0c8"], ["L161", "Slate Blue", "#70a8ff"],
  ["L164", "Flame Red", "#ff3412"],
  ["L180", "Dark Lavender", "#7a4cff"], ["L181", "Congo Blue", "#3000a0"], ["L195", "Zenith Blue", "#0048c0"],
  ["L201", "Full CT Blue", "#a8c8ff"], ["L202", "Half CT Blue", "#d2e2ff"],
  ["L203", "Quarter CT Blue", "#e8efff"], ["L204", "Full CT Orange", "#ffc084"], ["L205", "Half CT Orange", "#ffd9aa"],
];
const COLOR_MIX = ["red", "green", "blue", "white", "amber", "uv", "cyan", "magenta", "yellow"];

let cmdText = "";
let lastWasCommand = false;
const sliderEls = new Map();  // attr -> {input, value, name}
let draggingAttr = null;
let xyEl = null;

function fixtures() { return S.show ? S.show.fixtures : []; }
/** Lampen op nummer; opnieuw opgezocht als er een nieuwe show(stand) binnenkomt. */
let fixIndex = { list: null, map: new Map() };
function fixture(n) {
  const list = fixtures();
  if (fixIndex.list !== list) fixIndex = { list, map: new Map(list.map((f) => [f.number, f])) };
  return fixIndex.map.get(n);
}
function selection() { return S.prog ? S.prog.selection : []; }
/** De lampen waar je nu aan werkt: de selectie, of met volgende/vorige één lamp. */
function active() { return S.prog && S.prog.single ? [S.prog.single] : selection(); }
function progValues(n) { return (S.prog && S.prog.values[n]) || {}; }

/** Gekozen pixels van lamp `n` (leeg = de hele lamp). */
function chosenPixels(n) {
  const f = fixture(n), max = f && f.pixels ? f.pixels.length : 0;
  return ((S.prog && S.prog.pixels) || []).filter((p) => p <= max);
}
const perPixel = (attr) => attr === "dimmer" || COLOR_MIX.includes(attr);
/** Attribuut zonder pixelnummer: "px3:red" wordt "red". */
const baseAttr = (a) => a.replace(/^px\d+:/, "");
/** Waarde in een lijst waarden, of die van een van de pixels. */
function ownOrPixel(map, attr) {
  if (!map) return undefined;
  if (map[attr] !== undefined || !perPixel(attr)) return map[attr];
  const k = Object.keys(map).find((x) => x.startsWith("px") && baseAttr(x) === attr);
  return k && map[k];
}

/** Huidige waarde van een attribuut van een armatuur: uit de programmer of de uitvoer.
 *  Zijn er pixels gekozen, dan die van de eerste gekozen pixel. */
function valueOf(n, attr, pixel) {
  const px = perPixel(attr) ? pixel || chosenPixels(n)[0] : 0;
  if (px) {
    const v = progValues(n)["px" + px + ":" + attr];
    if (typeof v === "number") return v;
    if (attr === "dimmer") return FULL;
  }
  const p = progValues(n)[attr];
  if (typeof p === "number") return p;
  const o = S.output[n];
  return o && o[attr] !== undefined ? o[attr] : null;
}

// --- Tegels ----------------------------------------------------------------
function tileColor(n) {
  const o = S.output[n]; if (!o) return null;
  return S.pixels[n] ? meanColor(S.pixels[n]) : colorOf(n, o);
}
/** Kleur van lamp `n` met deze waarden. */
function colorOf(n, o) {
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

/** Gemiddelde van een rij kleuren (#rrggbb). */
function meanColor(list) {
  const sum = [0, 0, 0];
  for (const c of list) { const v = parseInt(c.slice(1), 16); sum[0] += v >> 16; sum[1] += (v >> 8) & 255; sum[2] += v & 255; }
  return "#" + sum.map((x) => Math.round(x / Math.max(1, list.length)).toString(16).padStart(2, "0")).join("");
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

/** De tegels: per lamp de onderdelen die veranderen, en wat er nu op staat. */
let tileEls = new Map(), tileList = null;
function renderTiles() {
  const list = fixtures();
  // Alleen opnieuw opbouwen als de lampen zelf veranderd (kunnen) zijn; anders
  // zou elke stap van een fader alle tegels vervangen.
  if (tileList !== list) {
    tileList = list; tileEls = new Map();
    $("tilesempty").hidden = list.length > 0;
    $("tiles").replaceChildren(...list.map((f) => {
      const lvl = el("span", { class: "lvl" }), sw = el("span", { class: "sw", hidden: true });
      const box = el("div", {
        class: "tile", dataset: { n: f.number }, role: "button", tabindex: 0,
        onclick: () => cmd("toggle", { fixture: f.number }),
      },
      el("span", { class: "n" }, String(f.number)),
      el("span", { class: "t", title: f.type_name }, f.label || f.type_name),
      lvl, sw,
      f.moving_head ? el("span", { class: "mh" }, "MH") : null,
      el("span", { class: "park" }, tx("VAST")));
      tileEls.set(f.number, { box, lvl, sw, cls: "tile", text: "", color: null });
      return box;
    }));
  }
  const sel = new Set(selection());
  for (const [n, t] of tileEls) {
    const inProg = Object.keys(progValues(n)).length > 0;
    const cls = "tile" + (sel.has(n) ? " sel" : "") + (inProg ? " prog" : "") + (S.prog && S.prog.single === n ? " cur" : "") + (parked().includes(n) ? " parked" : "");
    if (t.cls !== cls) { t.cls = cls; t.box.className = cls; }
  }
  updateTiles();
}

function updateTiles() {
  for (const [n, t] of tileEls) {
    const text = pctLabel((S.output[n] || {}).dimmer), c = tileColor(n);
    if (t.text !== text) { t.text = text; t.lvl.textContent = text; }
    if (t.color !== c) {
      t.color = c;
      t.sw.hidden = !c;
      if (c) t.sw.style.background = c;
    }
  }
}

// --- Lijstweergave ----------------------------------------------------------
// Armaturen als lijst, met een kleur per waarde: geel = in de programmer,
// blauw = deze cue verandert hem, wit = deze cue zet hem (gelijk aan ervoor),
// grijs = getrackt uit een eerdere cue.
let fixView = localStorage.getItem("sterklicht-armaturen-weergave") || "tiles";
const STATE_RANK = { none: 0, tracked: 1, cue: 2, changed: 3, prog: 4 };
let cueStateKey = "", cueStateCache = null;

/** Per lamp per attribuut: wat de huidige cue zet, en wat er vóór die cue stond. */
function cueState() {
  const cues = S.show ? S.show.cues : [];
  const cur = S.play ? S.play.current : null;
  const key = cur + "|" + cues.length + "|" + cues.map((c) => c.changes).join(",");
  if (key === cueStateKey && cueStateCache) return cueStateCache;
  const before = {}, own = {};
  for (const c of cues) {
    if (c.number === cur) { Object.assign(own, c.values || {}); break; }
    for (const [n, attrs] of Object.entries(c.values || {})) before[n] = Object.assign(before[n] || {}, attrs);
  }
  if (!cues.some((c) => c.number === cur)) for (const k of Object.keys(before)) delete before[k];
  cueStateKey = key; cueStateCache = { before, own };
  return cueStateCache;
}

function attrState(n, attr, st) {
  if (ownOrPixel(progValues(n), attr) !== undefined) return "prog";
  const own = ownOrPixel(st.own[n], attr);
  const prev = ownOrPixel(st.before[n], attr);
  if (own !== undefined) return prev !== undefined && JSON.stringify(prev) === JSON.stringify(own) ? "cue" : "changed";
  return prev !== undefined ? "tracked" : "none";
}

function cellState(n, attrs, st) {
  let best = "none";
  for (const a of attrs) { const x = attrState(n, a, st); if (STATE_RANK[x] > STATE_RANK[best]) best = x; }
  return best;
}

function setFixView(v) {
  fixView = v; localStorage.setItem("sterklicht-armaturen-weergave", v);
  for (const b of document.querySelectorAll("#fixview button")) b.classList.toggle("on", b.dataset.view === v);
  $("tiles").hidden = v !== "tiles";
  $("fixlistwrap").hidden = v !== "list" || !fixtures().length;
  $("fixlegend").replaceChildren(...(v === "list"
    ? [el("i", { class: "st-prog" }, "programmer"), el("i", { class: "st-changed" }, tx("gewijzigd in cue")), el("i", { class: "st-cue" }, tx("uit cue")), el("i", { class: "st-tracked" }, tx("getrackt"))]
    : [tx("Tik om te selecteren · geel = in de programmer")]));
  $("fixlegend").classList.toggle("uitleg", v !== "list");
  if (v === "list") renderFixList();
}
for (const b of document.querySelectorAll("#fixview button")) b.onclick = () => setFixView(b.dataset.view);

const LIST_COLS = [
  ["int", (c) => c.group === "intensity"],
  ["color", (c) => c.group === "color"],
  ["pan", (c) => c.attr === "pan" || c.attr === "pan_fine"],
  ["tilt", (c) => c.attr === "tilt" || c.attr === "tilt_fine"],
  ["beam", (c) => c.group === "beam"],
  ["other", (c) => c.group !== "intensity" && c.group !== "color" && c.group !== "beam" && c.group !== "position"],
];

function renderFixList() {
  if (fixView !== "list") return;
  const body = $("fixrows"); body.replaceChildren();
  const sel = selection();
  for (const f of fixtures()) {
    const tr = el("tr", { dataset: { n: f.number }, class: (sel.includes(f.number) ? "sel" : "") + (S.prog && S.prog.single === f.number ? " cur" : "") + (parked().includes(f.number) ? " parked" : "") || null, onclick: () => cmd("toggle", { fixture: f.number }) },
      el("td", { class: "num" }, String(f.number)),
      el("td", { class: "name", title: f.type_name }, f.label || f.type_name));
    for (const [k, test] of LIST_COLS) {
      const attrs = f.controls.filter(test).map((c) => c.attr);
      tr.append(el("td", { class: "v " + k, dataset: { attrs: attrs.join(",") } }));
    }
    body.append(tr);
  }
  updateFixList();
}

function updateFixList() {
  if (fixView !== "list") return;
  const st = cueState();
  for (const tr of document.querySelectorAll("#fixrows tr")) {
    const n = Number(tr.dataset.n);
    for (const td of tr.querySelectorAll("td.v")) {
      const attrs = td.dataset.attrs ? td.dataset.attrs.split(",") : [];
      const state = attrs.length ? cellState(n, attrs, st) : "none";
      td.className = td.className.replace(/ st-\w+/g, "") + " st-" + state;
      if (!attrs.length) { td.textContent = ""; continue; }
      if (td.classList.contains("int")) td.textContent = pctLabel(valueOf(n, attrs.includes("dimmer") ? "dimmer" : attrs[0]));
      else if (td.classList.contains("color")) {
        const c = tileColor(n);
        td.replaceChildren(c ? el("span", { class: "sw", style: "background:" + c }) : "–");
      } else if (td.classList.contains("pan") || td.classList.contains("tilt")) {
        const v = valueOf(n, attrs[0]);
        td.textContent = v === null ? "–" : pct16(v) + "%";
      } else {
        const f = fixture(n);
        const used = attrs.filter((a) => attrState(n, a, st) !== "none");
        td.textContent = used.map((a) => (f.controls.find((c) => c.attr === a) || {}).label || a).join(", ") || "–";
      }
    }
  }
}

// --- Pools: groepen en presets als tegels -----------------------------------
// Bovenaan Programmeren: één rij tabjes (Groepen, Intensiteit, Kleur, Positie,
// Beam, Macro's) met de groepen, presets of macro's als tegels. Tik = toepassen,
// de laatste tegel slaat op. Rechts klikken of lang drukken = verwijderen (bij
// een macro: wijzigen).
const POOLS = [["group", tx("Groepen")], ["intensity", tx("Intensiteit")], ["color", tx("Kleur")], ["position", tx("Positie")], ["beam", "Beam"], ["macro", tx("Macro's")]];
let poolTab = localStorage.getItem("sterklicht-pool") || "group";
if (!POOLS.some(([k]) => k === poolTab)) poolTab = "group";

/** Rechts klikken of lang drukken (touch). */
function onHold(elm, fn) {
  let timer = 0, held = false;
  elm.addEventListener("contextmenu", (e) => { e.preventDefault(); if (!held) fn(); held = false; });
  elm.addEventListener("pointerdown", (e) => {
    if (e.pointerType === "mouse") return;
    held = false;
    timer = setTimeout(() => { held = true; fn(); }, 650);
  });
  const stop = () => clearTimeout(timer);
  elm.addEventListener("pointerup", stop);
  elm.addEventListener("pointerleave", stop);
  elm.addEventListener("pointercancel", stop);
  elm.addEventListener("click", (e) => { if (held) { e.stopImmediatePropagation(); e.preventDefault(); held = false; } }, true);
}

function renderPoolTabs() {
  const box = $("pooltabs"); box.replaceChildren();
  for (const [k, label] of POOLS) {
    const n = k === "group" ? (S.show ? S.show.groups.length : 0) : k === "macro" ? (S.show ? S.show.macros.length : 0) : (S.show ? S.show.presets.filter((p) => p.kind === k).length : 0);
    box.append(el("button", { type: "button", role: "tab", class: k === poolTab ? "on" : null, "aria-selected": k === poolTab ? "true" : "false",
      onclick: () => { poolTab = k; localStorage.setItem("sterklicht-pool", k); renderGroups(); } },
    label, n ? el("span", { class: "cnt" }, String(n)) : null));
  }
}

function poolTile(id, name, opts, onclick, onremove) {
  const t = el("button", { type: "button", class: "ptile" + (opts.on ? " on" : ""), disabled: opts.disabled, title: opts.title, onclick },
    el("span", { class: "pid" }, String(id)),
    opts.swatch ? el("span", { class: "sw", style: "background:" + opts.swatch }) : null,
    el("span", { class: "pname" }, name || "–"),
    opts.sub ? el("span", { class: "psub" }, opts.sub) : null);
  if (onremove) onHold(t, onremove);
  return t;
}

function renderGroups() {
  renderPoolTabs();
  $("poolhint").textContent = poolTab === "macro" ? tx("Tik = starten of stoppen · rechts klikken of lang drukken = wijzigen") : tx("Tik = toepassen · rechts klikken of lang drukken = verwijderen");
  const box = $("pool"); box.replaceChildren();
  if (!S.show) return;
  if (poolTab === "macro") { renderMacroPool(box); return; }
  const sel = selection();
  const same = (a) => a.length === sel.length && a.every((n) => sel.includes(n));
  if (poolTab === "group") {
    for (const g of S.show.groups) {
      box.append(poolTile(g.id, g.name, { on: sel.length && same(g.fixtures), sub: tx`${g.fixtures.length} lampen`, title: tx`Groep ${g.id}: ${g.fixtures.join(", ")}` },
        () => cmd("select_group", { id: g.id }),
        async () => { if (await ask(tx`Groep ${g.id} (${g.name}) verwijderen?`, [], tx("Verwijderen"))) cmd("delete_group", { id: g.id }); }));
    }
    box.append(el("button", { type: "button", class: "ptile add", title: tx("De selectie als groep opslaan"), onclick: storeGroup },
      el("span", { class: "plus" }, "+"), el("span", { class: "pname" }, tx("Groep opslaan"))));
    return;
  }
  const label = POOLS.find(([k]) => k === poolTab)[1];
  for (const p of S.show.presets.filter((x) => x.kind === poolTab)) {
    const usable = p.fixtures.some((f) => sel.includes(f));
    box.append(poolTile(p.id, p.name, { swatch: p.swatch, disabled: !usable, title: "Preset " + p.id + (usable ? "" : tx(" (geen van de geselecteerde lampen zit erin)")) },
      () => cmd("apply_preset", { id: p.id }),
      async () => { if (await ask(tx`Preset ${p.id} (${p.name}) verwijderen?`, [], tx("Verwijderen"))) cmd("delete_preset", { id: p.id }); }));
  }
  box.append(el("button", { type: "button", class: "ptile add", title: tx`De ${label.toLowerCase()}-waarden van de selectie als preset opslaan`,
    onclick: () => { if (!selection().length) { message(tx("Selecteer eerst armaturen."), true); return; } storePreset(poolTab, label); } },
  el("span", { class: "plus" }, "+"), el("span", { class: "pname" }, tx("Preset opslaan"))));
}

async function storeGroup() {
  if (!selection().length) { message(tx("Selecteer eerst armaturen."), true); return; }
  const groups = S.show.groups;
  const next = groups.reduce((m, g) => Math.max(m, g.id), 0) + 1;
  const r = await ask(tx("Selectie als groep opslaan"), [
    { id: "id", label: tx("Groep"), value: String(next), options: [[String(next), tx`Nieuwe groep (${next})`], ...groups.map((g) => [String(g.id), tx`Vervang ${g.id}: ${g.name}`])] },
    { id: "name", label: tx("Naam"), value: "" },
  ], tx("Opslaan"));
  if (r) cmd("store_group", { id: Number(r.id), name: r.name });
}

// --- Commandoregel ---------------------------------------------------------
function setCmd(t) {
  cmdText = t.replace(/\s+/g, " ").replace(/^ /, "");
  $("cmdtext").textContent = cmdText;
}

function key(k) {
  const words = { thru: " thru ", plus: " + ", minus: " - ", at: " @ ", full: tx(" vol", "commando"), out: tx(" uit", "commando"), group: tx(" groep ", "commando"), preset: " preset ", home: " home" };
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
  ["0", "0"], [DEC, "."], ["@", "at"], [tx("Vol"), "full"],
  [tx("Groep"), "group"], ["Preset", "preset"], [tx("Uit"), "out"], ["Home", "home"],
];
for (const [label, k] of KEYS) {
  $("keypad").append(el("button", { type: "button", class: k === "enter" ? "enter" : "", onclick: () => key(k) }, label));
}

// --- Keypad als zwevend paneel ----------------------------------------------
// Het keypad klapt uit boven de onderbalk en is te verslepen aan de kop.
// Vastgezet blijft het open als je van tabblad wisselt; anders gaat het dicht.
const kpPrefs = Object.assign({ open: false, pinned: false, x: null, y: null },
  JSON.parse(localStorage.getItem("sterklicht-keypad-" + screenNo) || "{}"));
function saveKp() { localStorage.setItem("sterklicht-keypad-" + screenNo, JSON.stringify(kpPrefs)); }
function placeKp() {
  const pop = $("keypadpop");
  if (kpPrefs.x === null) { pop.style.left = pop.style.top = pop.style.bottom = ""; return; }
  pop.style.bottom = "auto";
  const w = pop.offsetWidth, h = pop.offsetHeight;
  pop.style.left = Math.max(0, Math.min(innerWidth - w, kpPrefs.x)) + "px";
  pop.style.top = Math.max(0, Math.min(innerHeight - h, kpPrefs.y)) + "px";
}
function showKp(open) {
  kpPrefs.open = open; saveKp();
  $("keypadpop").hidden = !open;
  $("kp-toggle").classList.toggle("on", open);
  $("kp-pin").classList.toggle("on", kpPrefs.pinned);
  if (open) placeKp();
}
$("kp-toggle").onclick = () => showKp(!kpPrefs.open);
$("kp-close").onclick = () => showKp(false);
$("kp-pin").onclick = () => { kpPrefs.pinned = !kpPrefs.pinned; showKp(true); };
$("kp-head").addEventListener("pointerdown", (e) => {
  if (e.target.closest("button")) return;
  const pop = $("keypadpop"), r = pop.getBoundingClientRect();
  const dx = e.clientX - r.left, dy = e.clientY - r.top;
  $("kp-head").setPointerCapture(e.pointerId);
  const move = (ev) => { kpPrefs.x = ev.clientX - dx; kpPrefs.y = ev.clientY - dy; placeKp(); };
  const up = () => { $("kp-head").removeEventListener("pointermove", move); saveKp(); };
  $("kp-head").addEventListener("pointermove", move);
  $("kp-head").addEventListener("pointerup", up, { once: true });
});
$("kp-head").ondblclick = () => { kpPrefs.x = kpPrefs.y = null; saveKp(); placeKp(); };
on("tab", () => { if (kpPrefs.open && !kpPrefs.pinned) showKp(false); });
showKp(kpPrefs.open);

document.addEventListener("keydown", (e) => {
  if ((currentTab !== "prog" && !kpPrefs.open) || e.ctrlKey || e.metaKey || e.altKey) return;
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
  for (const n of active()) {
    const f = fixture(n); if (!f) continue;
    for (const c of f.controls) if (!out.has(c.attr)) out.set(c.attr, { ...c, fixture: n });
  }
  return out;
}

async function storePreset(kind, label) {
  const presets = S.show.presets.filter((p) => p.kind === kind);
  const next = S.show.presets.reduce((m, p) => Math.max(m, p.id), 0) + 1;
  const r = await ask(tx`${label}-preset opslaan`, [
    { text: tx`De ${label.toLowerCase()}-waarden van de geselecteerde armaturen in de programmer worden bewaard. Cues die de preset gebruiken, veranderen mee als je hem later bijwerkt.` },
    { id: "id", label: "Preset", value: String(next), options: [[String(next), tx`Nieuwe preset (${next})`], ...presets.map((p) => [String(p.id), tx`Bijwerken ${p.id}: ${p.name}`])] },
    { id: "name", label: tx("Naam (leeg = houden)"), value: "" },
  ], tx("Opslaan"));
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
  const pad = el("div", { class: "xy", "aria-label": tx("Pan en tilt") }, dot, lbl);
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
  const canvas = el("canvas", { width: WHEEL, height: WHEEL, class: "wheelc", "aria-label": tx("Kleurwiel") });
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
  for (const n of active()) for (const a of Object.keys(progValues(n))) out.add(baseAttr(a));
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
    box.append(el("button", { type: "button", title: tx`${code} ${name} (benadering)`, onclick: () => quickColor(hexToSpec(hex, controls), controls) },
      el("span", { class: "sw", style: "background:" + hex }), el("span", { class: "code" }, code), el("span", { class: "gname" }, name)));
  }
  return el("details", { class: "gelbox", open: attrPrefs.gels !== false,
    ontoggle: (e) => { attrPrefs.gels = e.target.open; saveAttrPrefs(); } },
  el("summary", null, tx("Filterkleuren (Lee)")), box);
}

/** Bouwt één soort (groep) op in `box`. */
function renderGroup(box, group, label, controls, onlyChanged, changed) {
  let list = [...controls.values()].filter((c) => c.group === group);
  const kind = PRESET_KIND[group];
  box.append(el("h3", null, label, el("span", { class: "spacer" }),
    kind ? el("button", { type: "button", onclick: () => storePreset(kind, label) }, tx("Preset opslaan")) : null));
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
  else if (onlyChanged) box.append(el("p", { class: "muted small" }, tx("Nog niets gewijzigd. Zet \u201cAlleen gewijzigd\u201d uit om alle schuiven te zien.")));
}

function renderAttrs() {
  const box = $("attrs"); box.replaceChildren();
  sliderEls.clear(); xyEl = null; wheelEl = null;
  const controls = selectedControls();
  const groups = GROUPS.filter(([g]) => [...controls.values()].some((c) => c.group === g));
  const tabs = [...groups, ["fx", tx("Effecten")]];
  if (groups.length > 1) tabs.push(["all", tx("Alles")]);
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
      onclick: () => { attrPrefs.tab = g; if (GROUPS.some(([x]) => x === g)) { attrPrefs.encGroup = g; encPage = 0; } saveAttrPrefs(); renderAttrs(); renderEnc(); } }, label));
  }
  $("attr-changed").checked = attrPrefs.changed;
  $("attr-compact").checked = attrPrefs.compact;
  box.classList.toggle("compact", attrPrefs.compact);
  $("fx-card").hidden = tab !== "fx";
  renderPixels();
  box.hidden = tab === "fx";
  $("attrcard").querySelector(".attropts").hidden = tab === "fx" || !selection().length;
  if (tab === "fx") return;
  if (!selection().length) {
    box.append(el("p", { class: "empty" }, tx("Selecteer armaturen met de tegels of de commandoregel, bijv. 1 thru 4 Enter.")));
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
        onclick: (e) => { e.preventDefault(); storePreset(kind, label); } }, tx("Preset opslaan")));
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
    const inProg = active().some((n) => ownOrPixel(progValues(n), attr) !== undefined);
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

// --- Pixels --------------------------------------------------------------------
// Ledbars, strips en pixelparren: kies met tikken of slepen welke pixels je
// kleurt. Niets gekozen = de hele lamp.
let pxKey = "", pxDrag = null;

/** De geselecteerde lamp met de meeste pixels: die staat model. */
function pixelModel() {
  return active().map(fixture).filter((f) => f && f.pixels).sort((a, b) => b.pixels.length - a.pixels.length)[0];
}

function renderPixels() {
  const f = pixelModel(), box = $("pixelgrid");
  // Alleen waar het iets doet: bij intensiteit en kleur.
  $("pixelbar").hidden = !f || !["intensity", "color", "all"].includes(shownTab);
  if (!f) { pxKey = ""; box.replaceChildren(); return; }
  const key = f.number + ":" + f.pixels.length;
  if (key !== pxKey) {
    pxKey = key; box.replaceChildren();
    // Meer rijen (een paneel): in dezelfde vorm. Anders gewoon achter elkaar.
    const rank = (k, dir) => {
      const vals = [...new Set(f.pixels.map((p) => Math.round(p[k] * 1000)))].sort((a, b) => dir * (a - b));
      return [vals.length, (p) => vals.indexOf(Math.round(p[k] * 1000)) + 1];
    };
    const [cols, col] = rank(0, 1), [rows, row] = rank(1, -1);
    const panel = rows > 1 && cols <= 32 && cols * rows <= 2 * f.pixels.length;
    box.classList.toggle("panel", panel);
    box.style.gridTemplateColumns = panel ? "repeat(" + cols + ", minmax(0, 34px))" : "";
    f.pixels.forEach((p, i) => box.append(el("span", { class: "px", dataset: { p: i + 1 }, title: "Pixel " + (i + 1),
      style: panel ? "grid-column:" + col(p) + ";grid-row:" + row(p) : null }, f.pixels.length <= 64 ? String(i + 1) : "")));
  }
  updatePixels();
}

function updatePixels() {
  const f = pixelModel(); if (!f) return;
  const chosen = new Set(pxDrag ? pxDrag.set : (S.prog && S.prog.pixels) || []);
  const colors = S.pixels[f.number], all = tileColor(f.number) || "#000";
  for (const e of $("pixelgrid").children) {
    const p = Number(e.dataset.p);
    e.style.backgroundColor = colors ? colors[p - 1] : all;
    e.classList.toggle("on", chosen.has(p));
  }
  $("pixelinfo").textContent = chosen.size ? tx`${chosen.size === 1 ? "Pixel " + [...chosen][0] : chosen.size + " pixels"}: kleur en intensiteit gaan alleen daarheen` : tx("Tik of sleep om losse pixels te kiezen");
  $("px-all").classList.toggle("on", !chosen.size);
}
{
  const box = $("pixelgrid");
  const at = (e) => { const t = document.elementFromPoint(e.clientX, e.clientY); const x = t && t.closest("#pixelgrid .px"); return x ? Number(x.dataset.p) : 0; };
  box.addEventListener("pointerdown", (e) => {
    const p = at(e); if (!p) return;
    e.preventDefault(); box.setPointerCapture(e.pointerId);
    const had = new Set((S.prog && S.prog.pixels) || []);
    // Begin je op een gekozen pixel, dan haal je weg; anders komt erbij.
    pxDrag = { from: p, add: !had.has(p), had, set: had };
    move(p);
  });
  const move = (p) => {
    const d = pxDrag, set = new Set(d.had);
    for (let i = Math.min(d.from, p); i <= Math.max(d.from, p); i++) if (d.add) set.add(i); else set.delete(i);
    d.set = set; updatePixels();
  };
  box.addEventListener("pointermove", (e) => { if (pxDrag) { const p = at(e); if (p) move(p); } });
  const end = () => {
    if (!pxDrag) return;
    const list = [...pxDrag.set]; pxDrag = null;
    choosePixels(list);
  };
  box.addEventListener("pointerup", end);
  box.addEventListener("pointercancel", () => { pxDrag = null; updatePixels(); });
}
function choosePixels(list) {
  // Meteen tonen; het antwoord van de lichttafel volgt.
  if (S.prog) S.prog.pixels = list.sort((a, b) => a - b);
  updatePixels();
  cmd("select_pixels", { pixels: list });
}
$("px-all").onclick = () => choosePixels([]);
$("px-odd").onclick = () => { const f = pixelModel(); if (f) choosePixels(f.pixels.map((_, i) => i + 1).filter((i) => i % 2)); };
$("px-swap").onclick = () => {
  const f = pixelModel(); if (!f) return;
  const had = new Set((S.prog && S.prog.pixels) || []);
  choosePixels(f.pixels.map((_, i) => i + 1).filter((i) => !had.has(i)));
};
on("showdata", () => { pxKey = ""; renderPixels(); });
on("programmer", () => { if (!pxDrag) renderPixels(); });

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
$("rec-fader").onclick = () => recordOnFader();
$("prog-clear").onclick = () => cmd("clear");
$("prog-blind").onclick = () => cmd("blind", {});
$("prog-preview").onclick = async () => {
  const cues = S.show ? S.show.cues : [];
  if (!cues.length) { message(tx("Er zijn nog geen cues om te bekijken."), true); return; }
  const def = (S.play && (S.play.next || S.play.current)) || cues[0].number;
  const r = await ask("Preview", [
    { text: tx("Dit scherm toont de gekozen cue in plaats van het toneel: tegels, lijst, encoders en Live licht. Op het toneel verandert niets. Staat Blind aan, dan zie je je programmer over de cue heen.") },
    { id: "cue", label: "Cue", value: def, options: cues.map((c) => [c.number, c.number + (c.label ? " · " + c.label : "")]) },
  ], tx("Bekijken"));
  if (r) startPreview(r.cue);
};
on("programmer", (m) => {
  $("prog-blind").classList.toggle("on", !!m.blind);
  $("prog-blind").setAttribute("aria-pressed", m.blind ? "true" : "false");
});
$("prog-home").onclick = () => cmd("home");
$("prog-release").onclick = () => cmd("release", { attr: null });
$("sel-all").onclick = () => cmd("select", { fixtures: fixtures().map((f) => f.number) });
$("sel-none").onclick = () => cmd("select", { fixtures: [] });

let lastSelection = "";
on("showdata", () => { renderGroups(); renderTiles(); renderAttrs(); renderFixList(); setFixView(fixView); });
on("playback", () => { if (progShown()) updateFixList(); });
on("programmer", () => {
  renderTiles();
  renderGroups();
  renderFixList();
  const key = active().join(",");
  const ck = [...changedAttrs()].sort().join(",");
  if (key !== lastSelection || (ck !== changedKey && !draggingAttr)) { lastSelection = key; renderAttrs(); } else updateAttrs();
  const n = S.prog ? Object.keys(S.prog.values).length + (S.prog.effects || []).length : 0;
  $("rec-update").disabled = $("rec-record").disabled = $("rec-fader").disabled = n === 0;
});
// Alleen bijwerken wat in beeld is; op een ander tabblad scheelt dat veel werk.
const progShown = () => currentTab === "prog";
function updateProg() { updateTiles(); updateAttrs(); updateFixList(); updatePixels(); updateEnc(); }
on("output", () => { if (progShown()) updateProg(); });

// --- Encoderbalk -------------------------------------------------------------
// Onderaan Programmeren: kies een soort (Intensiteit, Kleur, …) en de
// eigenschappen staan op 8 encoders. Slepen (omhoog = meer), scrollen of − / +.
// Dezelfde 8 eigenschappen liggen op de draaiknoppen van de BCF2000 (stand Kanalen).
const ENC_PER_PAGE = 8;
const encEls = new Map();   // attr -> {ring, val, fixture, ranges}
let encPage = 0, encKey = "", encSent = null, encDrag = null;
const RING = 2 * Math.PI * 20;

function encGroup(groups) {
  const g = attrPrefs.encGroup;
  if (groups.some(([x]) => x === g)) return g;
  if (groups.some(([x]) => x === attrPrefs.tab)) return attrPrefs.tab;
  return groups.length ? groups[0][0] : null;
}

function encLabel(attr, v, ranges) {
  if (v === null) return "–";
  if (ranges && ranges.length) {
    const v8 = v >> 8;
    let best = null;
    for (const r of ranges) if (r.value <= v8 && (!best || r.value >= best.value)) best = r;
    if (best) return best.name;
  }
  return pct16(v) + "%";
}

function encSet(attr, v) {
  v = Math.max(0, Math.min(FULL, Math.round(v)));
  const e = encEls.get(attr);
  if (e) { e.cur = v; drawEnc(attr, v); }
  cmdThrottled("attr:" + attr, "set", { attr, value: v });
}

function drawEnc(attr, v) {
  const e = encEls.get(attr); if (!e) return;
  const f = v === null ? 0 : v / FULL;
  e.ring.setAttribute("stroke-dasharray", (f * RING).toFixed(1) + " " + RING.toFixed(1));
  e.val.textContent = encLabel(attr, v, e.ranges);
  const ends = fanOn ? fanEnds(attr) : null;
  if (ends) e.val.textContent = pct16(ends[0]) + "–" + pct16(ends[1]) + "%";
  e.box.classList.toggle("prog", active().some((n) => ownOrPixel(progValues(n), attr) !== undefined));
}

// --- Fan ---------------------------------------------------------------------
// Met Fan aan spreidt een encoder de waarde over de lampen: de eerste lamp
// gaat omlaag, de laatste omhoog en het midden blijft staan.
let fanOn = false;

/** Lampen waar je aan werkt die dit attribuut hebben, in volgorde van selecteren. */
function withAttr(attr) {
  return active().filter((n) => { const f = fixture(n); return f && f.controls.some((c) => c.attr === attr); });
}

/** Waarde van de eerste en de laatste lamp (alleen bij twee of meer lampen), of
 *  van de eerste en laatste gekozen pixel. */
function fanEnds(attr) {
  const list = withAttr(attr);
  if (perPixel(attr) && S.prog && S.prog.pixels.length) {
    const px = list.flatMap((n) => chosenPixels(n).map((p) => [n, p]));
    if (px.length < 2) return null;
    return [px[0], px[px.length - 1]].map(([n, p]) => valueOf(n, attr, p) || 0);
  }
  if (list.length < 2) return null;
  return [valueOf(list[0], attr) || 0, valueOf(list[list.length - 1], attr) || 0];
}

/** Spreiding `d` erbij: de eerste lamp omlaag, de laatste omhoog. */
function fanSet(attr, a, b, d) {
  const clamp = (x) => Math.max(0, Math.min(FULL, Math.round(x)));
  const from = clamp(a - d), to = clamp(b + d);
  const e = encEls.get(attr);
  if (e) { e.ring.setAttribute("stroke-dasharray", (from / FULL * RING).toFixed(1) + " " + RING.toFixed(1)); e.val.textContent = pct16(from) + "–" + pct16(to) + "%"; }
  cmdThrottled("fan:" + attr, "fan", { attr, from, to });
}

// --- Volgende / vorige en highlight -------------------------------------------
function renderStep() {
  const p = S.prog, sel = selection();
  const i = p && p.single ? sel.indexOf(p.single) : -1;
  $("step-info").textContent = i >= 0 ? tx`Lamp ${p.single} (${i + 1} van ${sel.length})` : sel.length > 1 ? tx`${sel.length} lampen` : "";
  $("step-all").hidden = i < 0;
  for (const id of ["step-prev", "step-next"]) $(id).disabled = sel.length < 2;
  $("hl-btn").classList.toggle("on", !!(p && p.highlight));
  $("hl-btn").setAttribute("aria-pressed", p && p.highlight ? "true" : "false");
  $("solo-btn").classList.toggle("on", !!(p && p.solo));
  $("solo-btn").setAttribute("aria-pressed", p && p.solo ? "true" : "false");
  $("solobadge").hidden = !(p && p.solo);
  // Staan alle gekozen lampen al vast, dan maakt de knop ze los.
  const held = allParked();
  $("park-btn").disabled = !sel.length;
  $("park-btn").textContent = held ? tx("Losmaken") : tx("Parkeren");
  $("park-btn").classList.toggle("on", held);
  $("park-btn").setAttribute("aria-pressed", held ? "true" : "false");
  $("fan-btn").classList.toggle("on", fanOn);
  $("fan-btn").setAttribute("aria-pressed", fanOn ? "true" : "false");
}
$("step-prev").onclick = () => cmd("step", { dir: -1 });
$("step-next").onclick = () => cmd("step", { dir: 1 });
$("step-all").onclick = () => cmd("step", { dir: 0 });
$("hl-btn").onclick = () => cmd("highlight", {});
$("fan-btn").onclick = () => { fanOn = !fanOn; renderStep(); updateEnc(); };
on("programmer", renderStep);

// --- Solo en parkeren ----------------------------------------------------------
function parked() { return (S.show && S.show.parked) || []; }
function allParked() {
  const list = active(), held = parked();
  return list.length > 0 && list.every((n) => held.includes(n));
}
$("solo-btn").onclick = () => cmd("solo", {});
$("solobadge").onclick = () => cmd("solo", { on: false });
$("park-btn").onclick = () => cmd("park", { fixtures: active(), on: !allParked() });
$("parkbadge").onclick = async () => {
  const list = parked();
  if (!list.length) return;
  const names = list.map((n) => { const f = fixture(n); return n + (f && f.label ? " (" + f.label + ")" : ""); });
  const r = await ask(tx("Geparkeerde lampen"), [
    { text: tx`Deze lampen staan vast: ${names.join(", ")}.` },
    { text: tx("Maak je ze los, dan volgen ze meteen weer de show. Eén lamp losmaken doe je op Programmeren.") },
  ], tx("Alles losmaken"));
  if (r) cmd("park", { fixtures: list, on: false });
};
on("showdata", () => {
  const n = parked().length;
  $("parkbadge").hidden = !n;
  $("parkbadge").textContent = n === 1 ? tx`Lamp ${parked()[0]} vast` : tx`${n} lampen vast`;
  renderStep();
});

function encoder(c) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 48 48"); svg.setAttribute("aria-hidden", "true");
  const back = document.createElementNS(ns, "circle"), ring = document.createElementNS(ns, "circle");
  for (const r of [back, ring]) { r.setAttribute("cx", 24); r.setAttribute("cy", 24); r.setAttribute("r", 20); }
  back.setAttribute("class", "rback"); ring.setAttribute("class", "rval");
  ring.setAttribute("transform", "rotate(-90 24 24)");
  svg.append(back, ring);
  const val = el("b", { class: "encval" }, "–");
  const step = (d) => {
    if (fanOn && fanEnds(c.attr)) { const [a, b] = fanEnds(c.attr); fanSet(c.attr, a, b, d * FULL / 100); return; }
    const cur = valueOf(c.fixture, c.attr) || 0; encSet(c.attr, cur + d * FULL / 100);
  };
  const box = el("div", { class: "enc", dataset: { attr: c.attr }, title: tx`${c.label}: slepen, scrollen of − / +` },
    svg,
    el("div", { class: "enctext" }, el("span", { class: "encname" }, c.label), val),
    el("div", { class: "encbtns" },
      el("button", { type: "button", "aria-label": tx`${c.label} lager`, onclick: () => step(-1) }, "−"),
      el("button", { type: "button", "aria-label": tx`${c.label} hoger`, onclick: () => step(1) }, "+")));
  box.addEventListener("pointerdown", (e) => {
    if (e.target.closest("button")) return;
    e.preventDefault();
    box.setPointerCapture(e.pointerId);
    encDrag = { attr: c.attr, y: e.clientY, x: e.clientX, v: valueOf(c.fixture, c.attr) || 0, fan: fanOn ? fanEnds(c.attr) : null };
    draggingAttr = c.attr;
  });
  box.addEventListener("pointermove", (e) => {
    if (!encDrag || encDrag.attr !== c.attr) return;
    // 240 px slepen = het hele bereik; omhoog of naar rechts = meer.
    const d = (encDrag.y - e.clientY) + (e.clientX - encDrag.x);
    if (encDrag.fan) fanSet(c.attr, encDrag.fan[0], encDrag.fan[1], d / 240 * FULL);
    else encSet(c.attr, encDrag.v + d / 240 * FULL);
  });
  const end = () => { if (encDrag && encDrag.attr === c.attr) { encDrag = null; draggingAttr = null; } };
  box.addEventListener("pointerup", end);
  box.addEventListener("pointercancel", end);
  box.addEventListener("wheel", (e) => { e.preventDefault(); step(e.deltaY < 0 ? 1 : -1); }, { passive: false });
  encEls.set(c.attr, { ring, val, box, fixture: c.fixture, ranges: c.ranges, cur: null });
  return box;
}

function renderEnc() {
  const controls = selectedControls();
  const groups = GROUPS.filter(([g]) => [...controls.values()].some((c) => c.group === g));
  const group = encGroup(groups);
  const list = group ? [...controls.values()].filter((c) => c.group === group) : [];
  const pages = Math.max(1, Math.ceil(list.length / ENC_PER_PAGE));
  encPage = Math.min(encPage, pages - 1);
  const shown = list.slice(encPage * ENC_PER_PAGE, (encPage + 1) * ENC_PER_PAGE);
  const changed = changedAttrs();
  const key = [group, encPage, active().join(","), shown.map((c) => c.attr).join(","), [...changed].sort().join(",")].join("|");
  if (key !== encKey && !encDrag) {
    encKey = key;
    const bar = $("enc-groups"); bar.replaceChildren();
    for (const [g, label] of groups) {
      const touched = [...controls.values()].some((c) => c.group === g && changed.has(c.attr));
      bar.append(el("button", { type: "button", role: "tab", class: (g === group ? "on" : "") + (touched ? " touched" : ""),
        "aria-selected": String(g === group),
        onclick: () => { attrPrefs.encGroup = g; encPage = 0; if (shownTab !== "all" && shownTab !== "fx") attrPrefs.tab = g; saveAttrPrefs(); renderAttrs(); renderEnc(); } }, label));
    }
    $("enc-page").textContent = pages > 1 ? tx`Pagina ${encPage + 1} / ${pages}` : "";
    $("enc-prev").hidden = $("enc-next").hidden = pages < 2;
    const box = $("enc-list"); box.replaceChildren(); encEls.clear();
    if (!selection().length) box.append(el("p", { class: "muted small encempty" }, tx("Selecteer armaturen; hun eigenschappen komen dan op de encoders.")));
    for (const c of shown) box.append(encoder(c));
    $("enc-hint").textContent = S.panel && S.panel.name
      ? (S.panel.mode === "channels" ? tx`BCF2000-draaiknoppen 1–${Math.max(1, shown.length)} volgen deze balk` : tx("BCF2000 staat op Masters: draaiknoppen = effectsnelheid"))
      : "";
  }
  updateEnc();
  // De draaiknoppen van de BCF2000 volgen de encoderbalk van het scherm dat Programmeren toont.
  if (currentTab === "prog") {
    const attrs = shown.map((c) => c.attr).join(",");
    if (attrs !== encSent) { encSent = attrs; send({ type: "panel_encoders", attrs: shown.map((c) => c.attr) }); }
  }
}

function updateEnc() {
  for (const [attr, e] of encEls) {
    if (encDrag && encDrag.attr === attr) continue;
    drawEnc(attr, valueOf(e.fixture, attr));
  }
}
$("enc-prev").onclick = () => { encPage = Math.max(0, encPage - 1); renderEnc(); };
$("enc-next").onclick = () => { encPage += 1; renderEnc(); };

on("showdata", renderEnc);
on("programmer", renderEnc);
on("surface", () => { encKey = ""; renderEnc(); });
on("tab", (t) => { if (t === "prog") { encSent = null; if (tileList === fixtures()) updateProg(); renderEnc(); } });
