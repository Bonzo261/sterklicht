"use strict";
// Macro's: meerdere handelingen onder één knop. Knoppen op Afspelen en in de
// pools op Programmeren, en het venster om een macro te maken of te wijzigen.
// Gebruikt groupName, presetName en subName uit admin.js.

S.macrosRunning = [];

const MACRO_SPEEDS = [["0.25", "¼×"], ["0.5", "½×"], ["1", tx("1× (normaal)")], ["2", "2×"], ["4", "4×"]];
const MACRO_ONOFF = [["true", tx("aan")], ["false", tx("uit")]];
const macroCues = () => ((S.show && S.show.cues) || []).map((c) => [c.number, c.number + (c.label ? " · " + c.label : "")]);
const macroSubs = (list) => ((S.show && S.show.submasters) || []).filter((s) => !list || s.cues).map((s) => [String(s.id), subName(s.id)]);
const macroSubCues = (step) => {
  const s = ((S.show && S.show.submasters) || []).find((x) => x.id === step.id);
  return ((s && s.cues) || []).map((c) => [c.number, c.number + (c.label ? " · " + c.label : "")]);
};

// Velden van een stap. `kind`: id/cue = keuze uit de show, bool, num, text.
const F_SUB = { key: "id", kind: "id", label: "Submaster", options: () => macroSubs(false), missing: "submaster" };
const F_LIST = { key: "id", kind: "id", label: tx("Cuelijst-fader"), options: () => macroSubs(true), missing: tx("cuelijst-fader") };
const F_LEVEL = { key: "level", kind: "num", label: tx("Niveau"), before: tx("naar"), after: "%", def: 100, max: 100 };
const F_FADE = { key: "fade", kind: "num", label: tx("Fadetijd"), before: "in", after: "s", def: 0, max: 3600 };

/** Alle handelingen: [groep, [[do, naam, velden]]]. */
const MACRO_STEPS = [
  [tx("Cuelijst"), [
    ["go", "GO", []],
    ["goto", tx("Ga naar cue"), [{ key: "cue", kind: "cue", label: "Cue", options: macroCues, missing: "cue" }]],
    ["back", "Back", []],
    ["pause", tx("Pause / verder"), []],
  ]],
  ["Faders", [
    ["sub", "Submaster", [F_SUB, F_LEVEL, F_FADE]],
    ["grandmaster", "Grandmaster", [F_LEVEL, F_FADE]],
    ["blackout", "Blackout", [{ key: "on", kind: "bool", label: "Blackout", options: () => [...MACRO_ONOFF, ["null", tx("omzetten")]] }]],
    ["sub_go", tx("GO cuelijst-fader"), [F_LIST]],
    ["sub_back", tx("Back cuelijst-fader"), [F_LIST]],
    ["sub_goto", tx("Ga naar cue op fader"), [F_LIST, { key: "cue", kind: "cue", label: "Cue", options: macroSubCues, missing: "cue" }]],
  ]],
  ["Programmer", [
    ["group", tx("Groep selecteren"), [{ key: "id", kind: "id", label: tx("Groep"), options: () => ((S.show && S.show.groups) || []).map((g) => [String(g.id), g.id + " · " + g.name]), missing: tx("groep") }]],
    ["preset", tx("Preset toepassen"), [{ key: "id", kind: "id", label: "Preset", options: () => ((S.show && S.show.presets) || []).map((p) => [String(p.id), p.id + " · " + p.name]), missing: "preset" }]],
    ["command", tx("Commando"), [{ key: "text", kind: "text", label: tx("Commando"), placeholder: tx("bijv. 1 thru 4 @ 50"), def: "" }]],
    ["clear", tx("Programmer wissen"), []],
  ]],
  [tx("Effecten"), [
    ["fx_stop", tx("Effecten stoppen"), []],
    ["fx_speed", tx("Snelheid alle effecten"), [{ key: "speed", kind: "speed", label: tx("Snelheid"), options: () => MACRO_SPEEDS, def: 1 }]],
  ]],
  [tx("Rook"), [
    ["smoke_burst", tx("Rookstoot"), []],
    ["haze", tx("Haze-timer"), [{ key: "on", kind: "bool", label: tx("Haze-timer"), options: () => MACRO_ONOFF }]],
    ["smoke_stop", tx("Rook-noodstop"), [{ key: "on", kind: "bool", label: tx("Noodstop"), options: () => MACRO_ONOFF }]],
  ]],
];
const macroDef = (d) => MACRO_STEPS.flatMap(([, l]) => l).find(([k]) => k === d);

const macroRunning = (id) => S.macrosRunning.find((r) => r.id === id);

/** Korte stand van een macro, voor op de knop. */
function macroState(m) {
  const r = macroRunning(m.id);
  if (!r) return m.steps.length === 1 ? tx("1 stap") : tx`${m.steps.length} stappen`;
  if (r.wait === null) return tx("fader loopt");
  return tx`stap ${r.step}/${r.steps}${r.wait ? " · " + r.wait + " s" : ""}`;
}

/** Wat een stap doet, in gewone taal (voor de uitleg bij de knop). */
function macroStepLabel(st) {
  const def = macroDef(st.do);
  if (!def) return st.do;
  const vals = def[2].map((f) => {
    const v = st[f.key];
    if (f.key === "fade" && !v) return null;
    const o = f.options && f.options(st).find(([k]) => k === String(v));
    const text = o ? o[1] : f.missing ? tx`${v} (bestaat niet)` : String(v ?? "").replace(".", DEC);
    return (f.before ? f.before + " " : "") + text + (f.after ? (f.after === "%" ? "%" : " " + f.after) : "");
  });
  return (st.wait ? tx`na ${String(st.wait).replace(".", DEC)} s: ` : "") + [def[1], ...vals].filter((x) => x !== null).join(" ");
}

function macroTitle(m) {
  return "Macro " + m.id + "\n" + m.steps.map((st, i) => i + 1 + ". " + macroStepLabel(st)).join("\n");
}

const runMacro = (m) => cmd("macro_run", { id: m.id });

/** De knoppen op Afspelen. */
function renderMacroBar() {
  const list = (S.show && S.show.macros) || [];
  $("pl-macros").hidden = !list.length;
  $("pl-macrolist").replaceChildren(...list.map((m) => {
    const b = el("button", { type: "button", class: "macrobtn", dataset: { macro: m.id }, title: macroTitle(m), onclick: () => runMacro(m) },
      el("span", { class: "pname" }, m.name), el("span", { class: "psub" }, macroState(m)));
    onHold(b, () => editMacro(m));
    return b;
  }));
  updateMacros();
}

/** Stand op de knoppen bijwerken. De knoppen zelf blijven staan: elke seconde
 * nieuwe knoppen maken zou een tik die net bezig is laten mislukken. */
function updateMacros() {
  $("pl-macrostop").hidden = !S.macrosRunning.length;
  for (const b of document.querySelectorAll("[data-macro]")) {
    const m = ((S.show && S.show.macros) || []).find((x) => x.id === Number(b.dataset.macro));
    if (!m) continue;
    b.classList.toggle("on", !!macroRunning(m.id));
    b.querySelector(".psub").textContent = macroState(m);
  }
}

/** De macro's in de pools op Programmeren. */
function renderMacroPool(box) {
  for (const m of (S.show && S.show.macros) || []) {
    const t = poolTile(m.id, m.name, { on: !!macroRunning(m.id), sub: macroState(m), title: macroTitle(m) }, () => runMacro(m), () => editMacro(m));
    t.dataset.macro = m.id;
    box.append(t);
  }
  box.append(el("button", { type: "button", class: "ptile add", title: tx("Een nieuwe macro maken"), onclick: () => editMacro(null) },
    el("span", { class: "plus" }, "+"), el("span", { class: "pname" }, tx("Nieuwe macro"))));
}

// --- Maken en wijzigen ---------------------------------------------------------
let macroEdit = null; // { id, steps } in het venster

/** `place`: plek op het tabblad Presets voor een nieuwe macro. */
function editMacro(m, place) {
  macroEdit = { id: m ? m.id : null, place, steps: m ? JSON.parse(JSON.stringify(m.steps)) : [macroNewStep("go")] };
  $("mac-title").textContent = m ? "Macro " + m.id : tx("Nieuwe macro");
  $("mac-name").value = m ? m.name : "";
  $("mac-delete").hidden = $("mac-copy").hidden = !m;
  $("mac-err").textContent = "";
  renderMacroSteps();
  $("macrodlg").showModal();
  if (!m) $("mac-name").focus();
}

/** Een nieuwe stap met voor elk veld een eerste waarde. */
function macroNewStep(d, wait) {
  const st = { do: d, wait: wait || 0 };
  for (const f of macroDef(d)[2]) st[f.key] = macroFirst(f, st);
  return st;
}
function macroFirst(f, st) {
  if (f.def !== undefined) return f.def;
  const o = f.options(st)[0];
  return o ? macroParse(f, o[0]) : null;
}
function macroParse(f, v) {
  return f.kind === "id" || f.kind === "speed" ? Number(v) : f.kind === "bool" ? JSON.parse(v) : v;
}

function macroField(f, st, i) {
  const aria = tx`Stap ${i + 1}: ${f.label}`;
  if (f.kind === "num" || f.kind === "text") {
    const input = el("input", { type: "text", class: f.kind === "num" ? "mac-num" : "mac-text", inputmode: f.kind === "num" ? "decimal" : null,
      placeholder: f.placeholder, "aria-label": aria, value: String(st[f.key] ?? "").replace(".", f.kind === "num" ? DEC : ".") });
    input.oninput = () => { st[f.key] = f.kind === "num" ? numIn(input.value.trim() || "0") : input.value; };
    return el("label", { class: "mac-f" }, f.before ? el("span", null, f.before) : null, input, f.after ? el("span", null, f.after) : null);
  }
  const opts = f.options(st), v = st[f.key];
  const sel = el("select", { "aria-label": aria }, ...opts.map(([k, l]) => new Option(l, k)));
  if (f.missing && v === null) sel.prepend(new Option(tx`Nog geen ${f.missing}`, ""));
  else if (!opts.some(([k]) => k === String(v))) sel.prepend(new Option(f.missing ? tx`${v} (bestaat niet)` : String(v).replace(".", DEC) + "×", String(v)));
  sel.value = f.missing && v === null ? "" : String(v);
  sel.onchange = () => {
    st[f.key] = macroParse(f, sel.value);
    // Andere fader gekozen: de cue hoort bij die fader.
    if (st.do === "sub_goto" && f.key === "id") { st.cue = macroFirst(macroDef("sub_goto")[2][1], st); renderMacroSteps(); }
  };
  return el("label", { class: "mac-f" }, sel);
}

function renderMacroSteps() {
  const { steps } = macroEdit;
  $("mac-rows").replaceChildren(...steps.map((st, i) => {
    const kind = el("select", { "aria-label": tx`Stap ${i + 1}: handeling` }, ...MACRO_STEPS.map(([g, list]) =>
      el("optgroup", { label: g }, ...list.map(([k, l]) => new Option(l, k)))));
    kind.value = st.do;
    kind.onchange = () => { steps[i] = macroNewStep(kind.value, st.wait); renderMacroSteps(); };
    const wait = el("input", { type: "text", class: "mac-num", inputmode: "decimal", "aria-label": tx`Stap ${i + 1}: wachten (s)`, value: String(st.wait || 0).replace(".", DEC) });
    wait.oninput = () => { st.wait = numIn(wait.value.trim() || "0"); };
    const move = (d) => () => { const [x] = steps.splice(i, 1); steps.splice(i + d, 0, x); renderMacroSteps(); };
    return el("tr", null,
      el("td", { class: "num" }, String(i + 1)),
      el("td", null, el("label", { class: "mac-f" }, wait, el("span", null, "s"))),
      el("td", null, kind),
      el("td", null, el("div", { class: "mac-fields" }, ...macroDef(st.do)[2].map((f) => macroField(f, st, i)))),
      el("td", { class: "act" },
        el("button", { type: "button", disabled: i === 0, onclick: move(-1), title: tx("Stap omhoog"), "aria-label": tx("Stap omhoog") }, "▲"),
        el("button", { type: "button", disabled: i === steps.length - 1, onclick: move(1), title: tx("Stap omlaag"), "aria-label": tx("Stap omlaag") }, "▼"),
        el("button", { type: "button", class: "danger", disabled: steps.length === 1, onclick: () => { steps.splice(i, 1); renderMacroSteps(); }, title: tx("Stap weghalen"), "aria-label": tx("Stap weghalen") }, "×")));
  }));
}

/** Controleert het venster. Geeft de uitleg van de eerste fout, of null. */
function macroProblem(steps) {
  for (const [i, st] of steps.entries()) {
    const at = tx`Stap ${i + 1}: `;
    const bad = (v, max) => !Number.isFinite(v) || v < 0 || v > max;
    if (bad(st.wait, 3600)) return tx`${at}de wachttijd gaat van 0 tot 3600 seconden.`;
    for (const f of macroDef(st.do)[2]) {
      const v = st[f.key];
      if (f.kind === "num" && bad(v, f.max)) return tx`${at + f.label.toLowerCase()} gaat van 0 tot ${f.max}.`;
      if (f.kind === "text" && !v.trim()) return tx`${at}vul een commando in.`;
      if (f.missing && v === null) return tx`${at}er is nog geen ${f.missing} in deze show.`;
    }
  }
  return null;
}

function saveMacro(id, name) {
  const problem = macroProblem(macroEdit.steps);
  $("mac-err").textContent = problem || "";
  if (problem) return;
  cmd("macro_store", { id, name, steps: macroEdit.steps, place: macroEdit.place });
  $("macrodlg").close();
}
$("mac-save").onclick = () => saveMacro(macroEdit.id, $("mac-name").value);
$("mac-copy").onclick = () => saveMacro(null, tx`${$("mac-name").value.trim() || "Macro"} kopie`);
$("mac-cancel").onclick = () => $("macrodlg").close();
$("mac-add").onclick = () => {
  macroEdit.steps.push(macroNewStep("go"));
  renderMacroSteps();
  const rows = $("mac-rows");
  rows.lastElementChild.scrollIntoView({ block: "nearest" });
  rows.lastElementChild.querySelectorAll("select")[0].focus();
};
$("mac-delete").onclick = async () => {
  const { id } = macroEdit;
  $("macrodlg").close();
  if (await ask(tx`Macro ${id} verwijderen?`, [{ text: tx("Een knop op een paneel met deze macro doet dan niets meer. Met Oops haal je hem terug.") }], tx("Verwijderen"))) cmd("macro_delete", { id });
};
$("pl-macrostop").onclick = () => cmd("macro_stop");

on("macros", (m) => {
  S.macrosRunning = m.running;
  updateMacros();
});
on("showdata", renderMacroBar);
