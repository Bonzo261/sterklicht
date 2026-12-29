"use strict";
// Effecten: een golf over de geselecteerde lampen (tabblad Programmeren),
// en "Effecten stoppen" op Afspelen.

const FX_PRESETS = [
  [tx("Intensiteit"), [["pulse", tx("Puls")], ["chase", tx("Looplicht")], ["strobe", tx("Knipper")], ["hit", tx("Klap")], ["flicker", tx("Flikker")], ["lightning", tx("Bliksem")], ["ramp", tx("Zaagtand")]]],
  [tx("Kleur"), [["rainbow", tx("Regenboog")], ["color_switch", tx("Kleurwissel")], ["color_wave", tx("Kleurgolf")]]],
  [tx("Positie"), [["circle", tx("Cirkel")], ["eight", tx("Acht")], ["pan_swing", tx("Zwaai pan")], ["tilt_swing", tx("Zwaai tilt")]]],
  ["Beam", [["zoom_pulse", tx("Zoom-puls")], ["iris_pulse", tx("Iris-puls")]]],
  [tx("Stappen"), [["steps", tx("Stappen-chase")]]],
];
const STEP_MODES = [["forward", tx("Heen")], ["backward", tx("Terug")], ["bounce", tx("Heen en terug")], ["random", tx("Willekeurig")]];
const POSITION_KINDS = ["circle", "eight", "pan_swing", "tilt_swing"];
const ORDERS = [
  ["selection", tx("Zoals gekozen")], ["reverse", tx("Andersom")],
  ["left_right", tx("Links → rechts")], ["right_left", tx("Rechts → links")],
  ["outside_in", tx("Buiten → midden")], ["inside_out", tx("Midden → buiten")],
];
const FX_GROUPS = [[0, tx("Elke lamp")], [2, tx("Om de 2")], [3, tx("Om de 3")], [4, tx("Om de 4")]];

// Snelheid: schuif 0..100 loopt logaritmisch van 1 tot 600 BPM.
const BPM_MIN = 1, BPM_MAX = 600;
const bpmToSlider = (b) => Math.round(Math.log(b / BPM_MIN) / Math.log(BPM_MAX / BPM_MIN) * 1000);
const sliderToBpm = (v) => Math.round(BPM_MIN * Math.pow(BPM_MAX / BPM_MIN, v / 1000) * 10) / 10;
// Op de maat: zoveel tellen duurt een rondje.
const BEATS = [[0.25, tx("¼ tel")], [0.5, tx("½ tel")], [1, tx("1 tel")], [2, tx("2 tellen")], [3, tx("3 tellen")], [4, tx("4 tellen (1 maat)")],
  [6, tx("6 tellen")], [8, tx("8 tellen (2 maten)")], [12, tx("12 tellen")], [16, tx("16 tellen (4 maten)")], [32, tx("32 tellen (8 maten)")]];
/** Een lengte om mee te beginnen: bij een looplicht een tel per lamp, anders wat het dichtst bij de snelheid van nu ligt. */
function firstBeats(e) {
  const k = e.kind, slots = e.groups > 1 ? e.groups : e.fixtures.length;
  if (k.type === "level" && k.wave === "chase" && !canPixels(e) && BEATS.some(([n]) => n === slots)) return slots;
  const want = ((S.music && S.music.bpm) || 120) / e.bpm;
  return [0.5, 1, 2, 4, 8, 16, 32].reduce((a, b) => (Math.abs(Math.log(b / want)) < Math.abs(Math.log(a / want)) ? b : a));
}
function toggleBeats(e) {
  e.beats = e.beats ? null : firstBeats(e);
  cmd("effect_edit", { effect: e });
}
function beatsRow(e) {
  const list = BEATS.some(([n]) => n === e.beats) ? BEATS : [...BEATS, [e.beats, tx`${String(e.beats).replace(".", DEC)} tellen`]];
  return el("div", { class: "fxrow" }, el("span", null, e.kind.type === "steps" ? tx("Eén stap") : tx("Eén rondje")),
    el("div", { class: "breed" }, fxSelect(list, e.beats, (v) => { e.beats = Number(v); cmd("effect_edit", { effect: e }); })));
}
function speedLabel(bpm) {
  const s = 60 / bpm;
  return Math.round(bpm) + " BPM · " + (s >= 10 ? Math.round(s) : s.toFixed(1).replace(".", DEC)) + " s";
}

// Kleine symbolen op de effectknoppen (32×16). Lijnen in de tekstkleur,
// kleureffecten in kleur.
const FX_ICONS = {
  pulse: '<path d="M0 8C2.7 0 5.3 0 8 8S13.3 16 16 8S21.3 0 24 8S29.3 16 32 8"/>',
  chase: '<circle cx="4" cy="8" r="2.5" class="f"/><circle cx="12" cy="8" r="2.5"/><circle cx="20" cy="8" r="2.5"/><circle cx="28" cy="8" r="2.5"/>',
  strobe: '<path d="M0 13H4V3H8V13H12V3H16V13H20V3H24V13H28V3H32"/>',
  flicker: '<path d="M0 10L3 5L5 12L8 3L11 9L13 6L16 13L19 4L22 10L25 7L28 12L32 5"/>',
  lightning: '<path class="f" d="M19 0L9 9H15L11 16L23 6H17L21 0Z"/>',
  hit: '<path d="M1 14V2L11 14V2L21 14V2L31 14"/>',
  ramp: '<path d="M1 14L11 2V14L21 2V14L31 2V14"/>',
  rainbow: '<rect x="1" y="3" width="6" height="10" fill="#ff3030" stroke="none"/><rect x="7" y="3" width="6" height="10" fill="#ffb000" stroke="none"/><rect x="13" y="3" width="6" height="10" fill="#30d040" stroke="none"/><rect x="19" y="3" width="6" height="10" fill="#2a7bff" stroke="none"/><rect x="25" y="3" width="6" height="10" fill="#b040ff" stroke="none"/>',
  color_switch: '<rect x="3" y="3" width="10" height="10" rx="2" fill="#ff3030" stroke="none"/><path d="M15 8H18"/><rect x="19" y="3" width="10" height="10" rx="2" fill="#2a60ff" stroke="none"/>',
  color_wave: '<path d="M0 8C2.7 0 5.3 0 8 8S13.3 16 16 8S21.3 0 24 8S29.3 16 32 8" stroke="url(#fxcw)" stroke-width="2.5"/>',
  circle: '<circle cx="16" cy="8" r="6"/><path d="M22 4L22 8L18 7" />',
  eight: '<path d="M16 8C12 2 5 2 5 8S12 14 16 8S27 2 27 8S20 14 16 8Z"/>',
  pan_swing: '<path d="M3 8H29M3 8L7 4M3 8L7 12M29 8L25 4M29 8L25 12"/>',
  tilt_swing: '<path d="M16 1V15M16 1L12 5M16 1L20 5M16 15L12 11M16 15L20 11"/>',
  zoom_pulse: '<path d="M4 8L28 1M4 8L28 15"/><path d="M4 8L28 5M4 8L28 11" opacity=".5"/>',
  iris_pulse: '<circle cx="16" cy="8" r="7"/><circle cx="16" cy="8" r="3.5" opacity=".6"/>',
  steps: '<path d="M1 14H8V10H16V6H24V2H31"/>',
};
function fxIcon(preset) {
  const body = FX_ICONS[preset];
  if (!body) return null;
  const span = el("span", { class: "fxicon", "aria-hidden": "true" });
  span.innerHTML = '<svg viewBox="0 0 32 16" width="32" height="16"><defs><linearGradient id="fxcw"><stop offset="0" stop-color="#2a60ff"/><stop offset="1" stop-color="#b040ff"/></linearGradient></defs>' + body + "</svg>";
  return span;
}

let fxBusy = 0;            // > 0 zolang er aan een schuif getrokken wordt
const taps = new Map();    // effect-id -> tijdstippen van tikken
let fxShown = "";

function effects() { return (S.prog && S.prog.effects) || []; }

function sendEffect(e) { cmdThrottled("fx" + e.id, "effect_edit", { effect: e }); }

function renderWaves() {
  const box = $("fx-waves"); box.replaceChildren();
  for (const [group, list] of FX_PRESETS) {
    box.append(el("div", { class: "fxgroup" }, el("span", { class: "muted small" }, group),
      list.map(([p, label]) => el("button", { type: "button", class: "fxbtn", onclick: () => cmd("effect_start", { preset: p }) }, fxIcon(p), label))));
    if (group === "Kleur") box.append($("fx-mediagroup"));
  }
}

const hex2 = (n) => n.toString(16).padStart(2, "0");
const toHex = (c) => "#" + c.map(hex2).join("");
const fromHex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

/** Kleuren van een kleureffect: aanpassen, erbij, eraf. */
function colorRow(e) {
  const k = e.kind;
  const row = el("div", { class: "fxcolors" });
  k.colors.forEach((c, i) => {
    const input = el("input", { type: "color", value: toHex(c), title: tx`Kleur ${i + 1}` });
    input.addEventListener("input", () => { k.colors[i] = fromHex(input.value); sendEffect(e); });
    input.addEventListener("focus", () => fxBusy++);
    input.addEventListener("change", () => { fxBusy = 0; });
    row.append(input);
  });
  if (k.colors.length > 2) row.append(el("button", { type: "button", title: tx("Laatste kleur eraf"), onclick: () => { k.colors.pop(); cmd("effect_edit", { effect: e }); } }, "−"));
  if (k.colors.length < 4) row.append(el("button", { type: "button", title: tx("Kleur erbij"), onclick: () => { k.colors.push([255, 255, 255]); cmd("effect_edit", { effect: e }); } }, "+"));
  const smooth = el("input", { type: "checkbox", checked: k.smooth });
  smooth.onchange = () => { k.smooth = smooth.checked; cmd("effect_edit", { effect: e }); };
  row.append(el("label", { class: "row" }, smooth, tx(" Vloeiend")));
  return el("div", { class: "fxrow" }, el("span", null, tx("Kleuren")), row);
}

/** Korte omschrijving van een stap: de preset(s) of het aantal waarden. */
function stepLabel(step, i) {
  const names = new Set();
  let raw = 0;
  for (const attrs of Object.values(step.values)) {
    for (const v of Object.values(attrs)) {
      if (typeof v === "object" && v) {
        const p = ((S.show && S.show.presets) || []).find((x) => x.id === v.preset);
        names.add(p ? p.name : "preset " + v.preset);
      } else raw++;
    }
  }
  const parts = [...names];
  if (raw) parts.push(raw === 1 ? tx("1 waarde") : tx`${raw} waarden`);
  return (i + 1) + ". " + (parts.join(", ") || tx("leeg"));
}

/** Stappen van een stappen-chase: lijst, erbij (programmer of preset), volgorde, overvloeien. */
function stepRows(e) {
  const k = e.kind;
  const chips = el("div", { class: "fxsteps" });
  k.steps.forEach((st, i) => chips.append(el("span", { class: "fxstep" }, stepLabel(st, i),
    el("button", { type: "button", title: tx("Stap weghalen"), onclick: () => cmd("effect_remove_step", { id: e.id, index: i }) }, "×"))));
  if (!k.steps.length) chips.append(el("span", { class: "muted small" }, tx("Nog geen stappen. Zet een stand in de programmer en tik op + Stap, of kies een preset.")));
  const presets = ((S.show && S.show.presets) || []);
  const pick = el("select", { title: tx("Stap uit een preset") },
    el("option", { value: "" }, "+ Preset…"),
    presets.map((p) => el("option", { value: p.id }, p.name)));
  pick.onchange = () => {
    if (pick.value) cmd("effect_add_step", { id: e.id, preset: Number(pick.value) });
    pick.value = "";
  };
  const add = el("div", { class: "fxadd" },
    el("button", { type: "button", title: tx("Huidige stand van de programmer als stap"), onclick: () => cmd("effect_add_step", { id: e.id }) }, tx("+ Stap")),
    presets.length ? pick : null);
  const once = el("input", { type: "checkbox", checked: k.once });
  once.onchange = () => { k.once = once.checked; cmd("effect_edit", { effect: e }); };
  return [
    el("div", { class: "fxrow" }, el("span", null, tx("Stappen")), chips, add),
    el("div", { class: "fxrow" }, el("span", null, tx("Volgorde")),
      fxSelect(STEP_MODES, k.mode, (v) => { k.mode = v; cmd("effect_edit", { effect: e }); }),
      el("label", { class: "row" }, once, tx(" Eén keer"))),
    fxSlider(tx("Overvloeien"), 0, 100, Math.round(k.crossfade), (v) => v + "%", (v) => { k.crossfade = v; sendEffect(e); }),
  ];
}

function fxSlider(label, min, max, value, fmt, onInput) {
  const out = el("span", { class: "fxval" }, fmt(value));
  const input = el("input", { type: "range", min, max, value });
  input.addEventListener("pointerdown", () => fxBusy++);
  const done = () => { fxBusy = Math.max(0, fxBusy - 1); };
  input.addEventListener("pointerup", done);
  input.addEventListener("pointercancel", done);
  input.addEventListener("change", () => { fxBusy = 0; });
  input.addEventListener("input", () => { const v = Number(input.value); out.textContent = fmt(v); onInput(v); });
  return el("label", { class: "fxrow" }, el("span", null, label), input, out);
}

function fxSelect(options, value, onChange) {
  const s = el("select", { onchange: () => onChange(s.value) },
    options.map(([v, l]) => el("option", { value: v, selected: String(v) === String(value) }, l)));
  return s;
}

function fxTap(e) {
  const now = performance.now();
  const list = (taps.get(e.id) || []).filter((t) => now - t < 3000);
  list.push(now);
  taps.set(e.id, list.slice(-5));
  if (list.length < 2) return;
  const gaps = list.slice(1).map((t, i) => t - list[i]);
  const avg = gaps.reduce((a, b) => a + b, 0) / gaps.length;
  e.bpm = Math.min(BPM_MAX, Math.max(BPM_MIN, Math.round(60000 / avg * 10) / 10));
  cmd("effect_edit", { effect: e });
}

const MEDIA_AREAS = [["lamps", tx("Lampen")], ["stage", tx("Toneel")]];
const MEDIA_VIEWS = [["top", tx("Van boven")], ["front", tx("Vanuit de zaal")]];
const MEDIA_MOTIONS = [["still", tx("Stil")], ["left", tx("Naar links")], ["right", tx("Naar rechts")], ["up", tx("Omhoog")], ["down", tx("Omlaag")]];
const mediaList = () => (S.show && S.show.media) || [];
const mediaOf = (e) => mediaList().find((m) => m.id === e.kind.media);
/** Een stilstaande foto heeft geen snelheid. */
const isStill = (e) => e.kind.type === "media" && e.kind.motion === "still" && (mediaOf(e) || {}).frames === 1;
/** De video van dit effect, als het er een is. */
const videoOf = (e) => { const m = e.kind.type === "media" && mediaOf(e); return m && m.video ? m : null; };
const clock = (s) => Math.floor(s / 60) + ":" + String(Math.floor(s % 60)).padStart(2, "0");
const mediaTime = (m) => (m.video ? clock(m.seconds) : m.seconds.toFixed(1).replace(".", DEC) + " s");

/** Snelheid van een video: 100% is zoals hij is opgenomen. */
function videoSpeed(e, m) {
  const normal = 60 / m.seconds;
  return fxSlider(tx("Snelheid"), 25, 400, Math.round(e.bpm / normal * 100),
    (v) => v + "% · " + clock(m.seconds * 100 / v), (v) => { e.bpm = normal * v / 100; sendEffect(e); });
}
function videoRow(e) {
  const box = el("input", { type: "checkbox", checked: !!e.kind.once });
  box.onchange = () => { e.kind.once = box.checked; cmd("effect_edit", { effect: e }); };
  return el("div", { class: "fxrow" }, el("span", null, tx("Video")),
    el("button", { type: "button", onclick: () => cmd("effect_restart", { id: e.id }) }, tx("Vanaf het begin")),
    el("label", { class: "row", title: tx("Aan: na één keer blijft het laatste beeld staan. Uit: de video begint steeds opnieuw.") }, box, " " + tx("Eén keer")));
}

/** Knoppen voor foto's, GIF's en video's: starten, weghalen, en een bestand kiezen. */
function renderMedia() {
  const box = $("fx-media"); if (!box) return;
  const list = mediaList();
  const key = JSON.stringify(list);
  if (box.dataset.key === key) return;
  box.dataset.key = key;
  box.replaceChildren(...list.map((m) => el("span", { class: "fxmedia" },
    el("button", { type: "button", class: "fxbtn", title: m.missing ? tx`${m.name}: het videobestand staat niet op deze computer` : m.name + (m.frames > 1 ? " (" + mediaTime(m) + ")" : ""),
      onclick: () => cmd("effect_media", { media: m.id }) },
      m.missing ? "⚠" : el("img", { src: "/beeld/" + m.id + "?n=" + encodeURIComponent(m.name), alt: "" }), el("span", { class: "naam" }, m.name)),
    el("button", { type: "button", class: "weg", title: tx`${m.name} uit de show halen`, "aria-label": tx`${m.name} uit de show halen`,
      onclick: () => cmd("media_remove", { id: m.id }) }, "×"))));
}

/** Foto's, GIF's en video's inlezen; zijn er lampen gekozen, dan loopt de laatste meteen. */
async function addMedia(files) {
  const label = $("fx-medialabel");
  const text0 = label.firstChild, was = text0.data;
  label.classList.add("bezig");
  let id = 0;
  for (const f of files) {
    try {
      const name = encodeURIComponent(f.name.replace(/\.[^.]+$/, ""));
      const r = isVideo(f)
        ? await sendVideo(f, name, (p) => { text0.data = tx("Video inlezen…") + p; })
        : await fetch("/beeld?naam=" + name, { method: "POST", body: f });
      const text = await r.text();
      if (!r.ok) throw new Error(r.status === 413 ? tx("het bestand is te groot") : text);
      id = Number(text);
    } catch (err) { errorUntil = performance.now() + 6000; message(f.name + ": " + err.message, true); }
  }
  text0.data = was;
  label.classList.remove("bezig");
  if (id && selection().length) cmd("effect_media", { media: id });
}

/** Instellingen van een beeld: waar het ligt en hoe het schuift. */
function mediaRows(e) {
  const k = e.kind;
  const pick = (list, key) => fxSelect(list, k[key], (v) => { k[key] = v; cmd("effect_edit", { effect: e }); });
  const places = (S.show && S.show.stage && S.show.stage.places) || {};
  const loose = e.fixtures.filter((n) => !places[n]).length;
  return [
    videoOf(e) ? videoRow(e) : null,
    el("div", { class: "fxrow" }, el("span", null, tx("Vlak")), pick(MEDIA_AREAS, "area"), pick(MEDIA_VIEWS, "view")),
    el("div", { class: "fxrow" }, el("span", null, tx("Beweging")), pick(MEDIA_MOTIONS, "motion"), canPixels(e) ? pixelToggle(e) : null),
    loose ? el("p", { class: "muted small" }, loose === e.fixtures.length
      ? tx("Deze lampen staan nog niet op het Toneel. Het beeld ligt er nu op volgorde van kiezen overheen.")
      : tx`${loose === 1 ? tx("1 lamp staat") : tx`${loose} lampen staan`} nog niet op het Toneel en ${loose === 1 ? tx("doet") : tx("doen")} niet mee.`) : null,
  ];
}

/** Kan dit effect over losse pixels lopen (kleur of intensiteit, op een lamp met pixels)? */
function canPixels(e) {
  const k = e.kind;
  return (k.type === "rainbow" || k.type === "colors" || k.type === "media" || (k.type === "level" && k.attribute === "dimmer"))
    && e.fixtures.some((n) => { const f = fixture(n); return f && f.pixels; });
}
function pixelToggle(e) {
  const box = el("input", { type: "checkbox", checked: !e.whole });
  box.onchange = () => { e.whole = !box.checked; cmd("effect_edit", { effect: e }); };
  return el("label", { class: "row", title: tx("Aan: het effect loopt over de pixels. Uit: elke bar of strip doet mee als één lamp.") }, box, tx(" Per pixel"));
}

function renderEffects() {
  const list = effects();
  const key = JSON.stringify([list, mediaList(), Object.keys((S.show && S.show.stage && S.show.stage.places) || {})]);
  if (key === fxShown || fxBusy) return;
  fxShown = key;
  const box = $("fx-list"); box.replaceChildren();
  $("fx-stop").hidden = list.length === 0;
  $("fx-empty").hidden = list.length > 0;
  for (const src of list) {
    const e = JSON.parse(JSON.stringify(src));
    const lamps = e.fixtures.length === 1 ? tx("1 lamp") : tx`${e.fixtures.length} lampen`;
    box.append(el("div", { class: "fx", dataset: { id: e.id } },
      el("div", { class: "fxhead" },
        el("b", null, e.name), el("span", { class: "muted small" }, lamps),
        el("span", { class: "spacer" }),
        isStill(e) || videoOf(e) ? null : el("button", { type: "button", class: "tap",
          [e.beats ? "onpointerdown" : "onclick"]: () => (e.beats ? cmd("beat_tap") : fxTap(e)),
          title: e.beats ? tx("Tik mee met de muziek; de eerste tik is de 1") : tx("Tik de snelheid") }, "Tap"),
        isStill(e) || videoOf(e) ? null : el("button", { type: "button", class: "opmaat" + (e.beats ? " on" : ""), "aria-pressed": e.beats ? "true" : "false",
          title: tx("Loopt mee met de maat van de muziek"), onclick: () => toggleBeats(e) }, tx("Op de maat")),
        el("button", { type: "button", class: "danger", onclick: () => cmd("effect_stop", { id: e.id }) }, "Stop")),
      isStill(e) ? null : videoOf(e) ? videoSpeed(e, videoOf(e)) : e.beats ? beatsRow(e) : fxSlider(tx("Snelheid"), 0, 1000, bpmToSlider(e.bpm), (v) => speedLabel(sliderToBpm(v)), (v) => { e.bpm = sliderToBpm(v); sendEffect(e); }),
      fxSlider(["steps", "media"].includes(e.kind.type) ? tx("Sterkte") : tx("Grootte"), 0, 100, Math.round(e.size),
        POSITION_KINDS.includes(e.kind.type) ? (v) => tx`${v}% (max ${Math.round(v / 4)}% uitslag)` : (v) => v + "%",
        (v) => { e.size = v; sendEffect(e); }),
      e.kind.type === "colors" ? colorRow(e) : null,
      e.kind.type === "steps" ? stepRows(e) : e.kind.type === "media" ? mediaRows(e) : [
        fxSlider(tx("Spreiding"), 0, 100, Math.round(e.spread), (v) => v + "%", (v) => { e.spread = v; sendEffect(e); }),
        el("div", { class: "fxrow" },
          el("span", null, tx("Volgorde")),
          fxSelect(ORDERS, e.order, (v) => { e.order = v; cmd("effect_edit", { effect: e }); }),
          fxSelect(FX_GROUPS, e.groups, (v) => { e.groups = Number(v); cmd("effect_edit", { effect: e }); }),
          canPixels(e) ? pixelToggle(e) : null)]));
  }
}

$("fx-stop").onclick = () => cmd("effect_stop_all");
$("pl-fxstop").onclick = () => cmd("effect_stop_all");
document.addEventListener("pointerup", () => { if (fxBusy) { fxBusy = 0; renderEffects(); } });
on("programmer", () => {
  renderEffects();
  const n = effects().length;
  $("pl-fxstop").hidden = n === 0;
  $("pl-fxstop").textContent = n === 1 ? tx("Effect stoppen") : tx`Effecten stoppen (${n})`;
});
renderWaves();
on("showdata", () => { renderMedia(); renderEffects(); });
$("fx-mediafile").onchange = (e) => { const files = [...e.target.files]; e.target.value = ""; addMedia(files); };
