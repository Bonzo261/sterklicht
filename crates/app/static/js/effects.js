"use strict";
// Effecten: een golf over de geselecteerde lampen (tabblad Programmeren),
// en "Effecten stoppen" op Afspelen.

const WAVES = [
  ["sine", "Puls"], ["chase", "Looplicht"], ["square", "Knipper"],
  ["flicker", "Flikker"], ["lightning", "Bliksem"], ["ramp", "Zaagtand"],
];
const ORDERS = [
  ["selection", "Zoals gekozen"], ["reverse", "Andersom"],
  ["left_right", "Links → rechts"], ["right_left", "Rechts → links"],
  ["outside_in", "Buiten → midden"], ["inside_out", "Midden → buiten"],
];
const FX_GROUPS = [[0, "Elke lamp"], [2, "Om de 2"], [3, "Om de 3"], [4, "Om de 4"]];

// Snelheid: schuif 0..100 loopt logaritmisch van 1 tot 600 BPM.
const BPM_MIN = 1, BPM_MAX = 600;
const bpmToSlider = (b) => Math.round(Math.log(b / BPM_MIN) / Math.log(BPM_MAX / BPM_MIN) * 1000);
const sliderToBpm = (v) => Math.round(BPM_MIN * Math.pow(BPM_MAX / BPM_MIN, v / 1000) * 10) / 10;
function speedLabel(bpm) {
  const s = 60 / bpm;
  return Math.round(bpm) + " BPM · " + (s >= 10 ? Math.round(s) : s.toFixed(1).replace(".", ",")) + " s";
}

let fxBusy = 0;            // > 0 zolang er aan een schuif getrokken wordt
const taps = new Map();    // effect-id -> tijdstippen van tikken
let fxShown = "";

function effects() { return (S.prog && S.prog.effects) || []; }

function sendEffect(e) { cmdThrottled("fx" + e.id, "effect_edit", { effect: e }); }

function renderWaves() {
  const box = $("fx-waves"); box.replaceChildren();
  for (const [w, label] of WAVES) {
    box.append(el("button", { type: "button", onclick: () => cmd("effect_start", { wave: w }) }, label));
  }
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

function renderEffects() {
  const list = effects();
  const key = JSON.stringify(list);
  if (key === fxShown || fxBusy) return;
  fxShown = key;
  const box = $("fx-list"); box.replaceChildren();
  $("fx-stop").hidden = list.length === 0;
  $("fx-empty").hidden = list.length > 0;
  for (const src of list) {
    const e = JSON.parse(JSON.stringify(src));
    const lamps = e.fixtures.length === 1 ? "1 lamp" : e.fixtures.length + " lampen";
    box.append(el("div", { class: "fx", dataset: { id: e.id } },
      el("div", { class: "fxhead" },
        el("b", null, e.name), el("span", { class: "muted small" }, lamps),
        el("span", { class: "spacer" }),
        el("button", { type: "button", class: "tap", onclick: () => fxTap(e) }, "Tap"),
        el("button", { type: "button", class: "danger", onclick: () => cmd("effect_stop", { id: e.id }) }, "Stop")),
      fxSlider("Snelheid", 0, 1000, bpmToSlider(e.bpm), (v) => speedLabel(sliderToBpm(v)), (v) => { e.bpm = sliderToBpm(v); sendEffect(e); }),
      fxSlider("Grootte", 0, 100, Math.round(e.size), (v) => v + "%", (v) => { e.size = v; sendEffect(e); }),
      fxSlider("Spreiding", 0, 100, Math.round(e.spread), (v) => v + "%", (v) => { e.spread = v; sendEffect(e); }),
      el("div", { class: "fxrow" },
        el("span", null, "Volgorde"),
        fxSelect(ORDERS, e.order, (v) => { e.order = v; cmd("effect_edit", { effect: e }); }),
        fxSelect(FX_GROUPS, e.groups, (v) => { e.groups = Number(v); cmd("effect_edit", { effect: e }); }))));
  }
}

$("fx-stop").onclick = () => cmd("effect_stop_all");
$("pl-fxstop").onclick = () => cmd("effect_stop_all");
document.addEventListener("pointerup", () => { if (fxBusy) { fxBusy = 0; renderEffects(); } });
on("programmer", () => {
  renderEffects();
  const n = effects().length;
  $("pl-fxstop").hidden = n === 0;
  $("pl-fxstop").textContent = n === 1 ? "Effect stoppen" : "Effecten stoppen (" + n + ")";
});
renderWaves();
