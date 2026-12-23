"use strict";
// Tabblad Afspelen: cuelijst, GO, Back, Pause en cues bewerken.

let selectedCue = null;

/** Hoe een cue start, kort voor de lijst. */
function triggerLabel(t) {
  if (!t || t.kind === "go") return "GO";
  if (t.kind === "follow") return tx("Volgt");
  if (t.kind === "timecode") return t.at;
  if (t.kind === "clock") return tx`Om ${clockLabel(t.at)}`;
  return tx`Na ${secs(t.seconds)}`;
}

/** Uitleg bij eigen tijden per soort. */
function timesLabel(times) {
  const names = { color: tx("kleur"), position: tx("positie"), beam: "beam" };
  return Object.entries(times || {}).map(([k, t]) => names[k] + " " + secs(t.fade) + (t.delay ? tx` na ${secs(t.delay)}` : "")).join(", ");
}

/** Wat de volgende cue gaat doen, voor Afspelen en de onderbalk. */
function autoLabel(p) {
  if (!p || !p.auto) return "";
  if (p.auto.kind === "follow") return tx("volgt vanzelf");
  if (p.auto.kind === "timecode") return tx`op tijdcode ${p.auto.at}`;
  if (p.auto.kind === "clock") return tx`om ${clockLabel(p.auto.at)}`;
  return tx`vanzelf over ${secs(p.auto_in ?? p.auto.seconds)}`;
}

/** 19:45:00 wordt 19:45; seconden alleen als ze er toe doen. */
function clockLabel(at) { return at.replace(/^(\d\d:\d\d):00$/, "$1"); }

function secs(t) { return (Math.round(t * 10) / 10).toString().replace(".", DEC) + " s"; }

function renderCues() {
  if (!S.show || editingCell) return;
  const cues = S.show.cues;
  $("showname").textContent = S.show.name || "Show";
  $("cuecount").textContent = cues.length === 1 ? "1 cue" : cues.length + " cues";
  $("cueempty").hidden = cues.length > 0;
  const body = $("cuerows"); body.replaceChildren();
  const cur = S.play && S.play.current, next = S.play && S.play.next;
  for (const c of cues) {
    const cls = [c.number === cur ? "current" : "", c.number === next ? "next" : "", c.number === selectedCue ? "sel" : ""].join(" ");
    const cell = (field, content, extra) => el("td", Object.assign({ dataset: { field } }, extra || {}), content);
    if (c.scene) body.append(el("tr", { class: "scene" }, el("td", { colspan: 7 }, c.scene)));
    body.append(el("tr", { class: cls, dataset: { cue: c.number }, onclick: (e) => cueRowClick(c, e) },
      cell("number", c.number),
      cell("label", [c.label || el("span", { class: "muted" }, "–"), c.note ? el("div", { class: "cuenote", title: c.note }, "✎ " + c.note) : null]),
      cell("fade_in", secs(c.fade_in), { class: "num" }),
      cell("fade_out", secs(c.fade_out), { class: "num" }),
      cell("delay", c.delay ? secs(c.delay) : "–", { class: "num" }),
      cell("trigger", triggerLabel(c.trigger), { class: "num trig" + (c.trigger && c.trigger.kind !== "go" ? " auto" : "") }),
      el("td", { class: "num" }, tx`${c.changes} wijz.`,
        c.times && Object.keys(c.times).length ? el("span", { class: "fxtag", title: tx`Eigen tijden: ${timesLabel(c.times)}` }, tx("tijden")) : null,
        c.parts && c.parts.length ? el("span", { class: "fxtag", title: c.parts.map((p, i) => tx`Deel ${i + 1}: ${fixtureList(p.fixtures)} in ${secs(p.fade_in)}${p.delay ? tx` na ${secs(p.delay)}` : ""}`).join("\n") }, (c.parts.length === 1 ? tx("1 deel") : tx`${c.parts.length} delen`)) : null,
        c.effects.length ? el("span", { class: "fxtag", title: c.effects.map((e) => e.name).join(", ") }, "+" + c.effects.length + " fx") : null,
        c.effects_off ? el("span", { class: "fxtag off", title: tx("Stopt de effecten van eerdere cues") }, tx("fx uit")) : null,
        c.smoke ? el("span", { class: "fxtag smoke", title: tx`Rook bij GO: ${cueSmokeLabel(c.smoke)}` }, tx("rook")) : null)));
  }
  const sc = cues.find((c) => c.number === selectedCue);
  if (selectedCue && !sc) selectCue(null);
  else if (sc) {
    renderCueEffects(sc);
    $("ce-title").textContent = "Cue " + sc.number + (sc.label ? " · " + sc.label : "");
    $("ce-fxoff").checked = sc.effects_off;
  }
}

// Cues bewerk je in de lijst zelf: tik een cue aan om hem te kiezen, tik dan
// een vakje (nummer, label, tijden) aan om het te wijzigen.
let editingCell = null;

function cueRowClick(c, e) {
  const td = e.target.closest("td");
  if (editingCell && td === editingCell.td) return;
  if (c.number === selectedCue && td && td.dataset.field) { editCell(c, td); return; }
  selectCue(c.number);
}

function editCell(c, td) {
  const field = td.dataset.field;
  if (field === "trigger") { editTrigger(c, td); return; }
  const isNum = field !== "label" && field !== "number";
  const val = field === "number" ? c.number : field === "label" ? c.label : String(c[field]).replace(".", DEC);
  const input = el("input", { type: "text", class: "cellin", value: val, inputmode: field === "label" ? null : "decimal", "aria-label": field });
  td.replaceChildren(input);
  editingCell = { td, number: c.number };
  input.focus(); input.select();
  let done = false;
  const finish = (save) => {
    if (done) return; done = true;
    editingCell = null;
    const v = input.value.trim();
    if (save && v !== val) {
      const args = { number: c.number };
      if (field === "number") { if (!v) { renderCues(); return; } args.new_number = v; selectedCue = v.replace(",", "."); }
      else if (field === "label") args.label = input.value;
      else {
        const x = Number(v.replace(",", ".").replace(/\s*s$/, ""));
        if (!Number.isFinite(x) || x < 0) { message(tx`Geen geldige tijd: ${v}`, true); renderCues(); return; }
        args[field] = x;
      }
      cmd("edit_cue", args);
    }
    renderCues();
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); finish(true); }
    else if (e.key === "Escape") { e.preventDefault(); finish(false); }
    else if (e.key === "Tab") {
      e.preventDefault(); finish(true);
      const order = ["number", "label", "fade_in", "fade_out", "delay"];
      const nf = order[(order.indexOf(field) + (e.shiftKey ? order.length - 1 : 1)) % order.length];
      const sel = (selectedCue || c.number);
      requestAnimationFrame(() => {
        const tr = document.querySelector('#cuerows tr[data-cue="' + CSS.escape(sel) + '"]');
        const cc = S.show.cues.find((x) => x.number === sel);
        const ntd = tr && tr.querySelector('td[data-field="' + nf + '"]');
        if (cc && ntd) editCell(cc, ntd);
      });
    }
  });
  input.addEventListener("blur", () => finish(true));
}

/** Start van een cue kiezen: GO, Volgt, Na … s, op tijdcode of op een tijdstip. */
function editTrigger(c, td) {
  const t = c.trigger || { kind: "go" };
  const sel = el("select", { class: "cellin", "aria-label": "Start" },
    new Option("GO", "go"), new Option(tx("Volgt"), "follow"), new Option(tx("Na … s"), "wait"),
    new Option(tx("Tijdcode"), "timecode"), new Option(tx("Tijdstip"), "clock"));
  sel.value = t.kind;
  const sec = el("input", { type: "text", class: "cellin secs" });
  const now = el("button", { type: "button", class: "small", title: tx("De tijdcode van dit moment invullen"), onclick: () => { sec.value = S.time.code; sec.focus(); } }, tx("Nu"));
  // Het invulvak hoort bij de gekozen start: seconden, tijdcode of kloktijd.
  const fill = () => {
    const k = sel.value, same = k === t.kind;
    sec.hidden = k === "go" || k === "follow";
    sec.classList.toggle("time", k === "timecode" || k === "clock");
    now.hidden = k !== "timecode";
    sec.placeholder = k === "clock" ? "19:45" : k === "timecode" ? "00:01:30:00" : "";
    sec.setAttribute("aria-label", k === "clock" ? tx("Tijdstip") : k === "timecode" ? tx("Tijdcode") : tx("Seconden"));
    sec.value = k === "wait" ? (same ? String(t.seconds).replace(".", DEC) : "2")
      : k === "clock" ? (same ? clockLabel(t.at) : "")
      : k === "timecode" ? (same ? t.at : S.time ? S.time.code : "") : "";
  };
  fill();
  td.replaceChildren(el("span", { class: "trigedit" }, sel, sec, now));
  editingCell = { td, number: c.number };
  sel.focus();
  let done = false;
  const finish = (save) => {
    if (done) return; done = true;
    editingCell = null;
    if (save) {
      let trigger = { kind: sel.value };
      if (sel.value === "wait") {
        const x = Number(sec.value.trim().replace(",", ".").replace(/\s*s$/, ""));
        if (!Number.isFinite(x) || x < 0) { message(tx`Geen geldige tijd: ${sec.value}`, true); renderCues(); return; }
        trigger = { kind: "wait", seconds: x };
      } else if (sel.value === "timecode" || sel.value === "clock") {
        const at = sel.value === "clock" ? parseClock(sec.value) : parseTimecode(sec.value);
        // Niets ingevuld: laten zoals het was.
        if (!at && !sec.value.trim()) { renderCues(); return; }
        if (!at) { message(tx`Geen geldige tijd: ${sec.value}${sel.value === "clock" ? tx(" (bijv. 19:45)") : tx(" (bijv. 00:01:30:00)")}`, true); renderCues(); return; }
        trigger = { kind: sel.value, at };
      }
      if (JSON.stringify(trigger) !== JSON.stringify(t)) cmd("edit_cue", { number: c.number, trigger });
    }
    renderCues();
  };
  sel.addEventListener("change", () => {
    fill();
    if (!sec.hidden) { sec.focus(); sec.select(); } else finish(true);
  });
  const keys = (e) => {
    if (e.key === "Enter") { e.preventDefault(); finish(true); }
    else if (e.key === "Escape") { e.preventDefault(); finish(false); }
  };
  sel.addEventListener("keydown", keys);
  sec.addEventListener("keydown", keys);
  // Dicht als de focus het vak uit gaat (niet bij wisselen tussen keuze en seconden).
  td.addEventListener("focusout", () => setTimeout(() => { if (!td.contains(document.activeElement)) finish(true); }, 0));
}

/** Lampnummers als korte tekst: 1-4, 7. */
function fixtureList(list) {
  const n = [...list].sort((a, b) => a - b), out = [];
  for (let i = 0; i < n.length; i++) {
    let j = i;
    while (j + 1 < n.length && n[j + 1] === n[j] + 1) j++;
    out.push(j > i + 1 ? n[i] + "-" + n[j] : j === i + 1 ? n[i] + ", " + n[j] : String(n[i]));
    i = j;
  }
  return out.join(", ");
}

/** "1-4, 7", "1 thru 4 + 7" of "groep 2" naar lampnummers. Geeft null bij een fout. */
function parseFixtures(text) {
  const out = new Set();
  const t = text.toLowerCase().replace(/\s*(thru|t\/m|tot|to)\s*/g, "-").replace(/(groep|group)\s+/g, "g");
  for (const tok of t.split(/[\s,+]+/).filter(Boolean)) {
    let m;
    if ((m = tok.match(/^g(\d+)$/))) {
      const g = S.show.groups.find((x) => x.id === Number(m[1]));
      if (!g) return null;
      g.fixtures.forEach((f) => out.add(f));
    } else if ((m = tok.match(/^(\d+)-(\d+)$/))) {
      const a = Number(m[1]), b = Number(m[2]);
      if (b < a || b - a > 999) return null;
      for (let i = a; i <= b; i++) out.add(i);
    } else if (/^\d+$/.test(tok)) out.add(Number(tok));
    else return null;
  }
  return [...out];
}

/** Part cues: per deel lampen met eigen fade in, fade uit en delay. */
async function editCueParts(c) {
  const parts = c.parts || [];
  const rows = Math.min(4, parts.length + 1);
  const sel = (S.prog && S.prog.selection) || [];
  const fields = [{ text: tx("Lampen in een deel krijgen hun eigen fade in, fade uit en delay; de rest volgt de cue. Lampen: bijv. 1-4, 7 of groep 2. Leeg = deel weg.") }];
  for (let i = 0; i < rows; i++) {
    const p = parts[i];
    const v = (x) => String(x).replace(".", DEC);
    fields.push({ id: "f" + i, row: i, wide: true, label: tx`Deel ${i + 1}: lampen`, value: p ? fixtureList(p.fixtures) : (i === parts.length && sel.length ? fixtureList(sel) : "") });
    fields.push({ id: "i" + i, row: i, label: "In (s)", value: p ? v(p.fade_in) : v(c.fade_in), inputmode: "decimal" });
    fields.push({ id: "o" + i, row: i, label: tx("Uit (s)"), value: p ? v(p.fade_out) : v(c.fade_out), inputmode: "decimal" });
    fields.push({ id: "d" + i, row: i, label: "Delay (s)", value: p ? v(p.delay) : "0", inputmode: "decimal" });
  }
  const r = await ask(tx`Delen van cue ${c.number}`, fields, tx("Bewaren"));
  if (!r) return;
  const num = (v) => { const x = Number(String(v).trim().replace(",", ".")); return Number.isFinite(x) && x >= 0 ? x : null; };
  const out = [];
  for (let i = 0; i < rows; i++) {
    if (!r["f" + i].trim()) continue;
    const fixtures = parseFixtures(r["f" + i]);
    if (!fixtures || !fixtures.length) { message(tx`Deel ${i + 1}: lampen niet begrepen (${r["f" + i]})`, true); return; }
    const fade_in = num(r["i" + i]), fade_out = num(r["o" + i]), delay = num(r["d" + i] || "0");
    if (fade_in === null || fade_out === null || delay === null) { message(tx`Deel ${i + 1}: geen geldige tijd`, true); return; }
    out.push({ fixtures, fade_in, fade_out, delay });
  }
  cmd("edit_cue", { number: c.number, parts: out });
}

/** Eigen tijden per soort voor de gekozen cue. */
async function editCueTimes(c) {
  const t = c.times || {};
  const val = (k, f) => t[k] ? String(t[k][f]).replace(".", DEC) : "";
  const fields = [{ text: tx("Leeg = zoals de fade in van de cue. Intensiteit volgt altijd In, Uit en Delay van de cue.") }];
  for (const [k, name] of [["color", tx("Kleur")], ["position", tx("Positie")], ["beam", "Beam"]]) {
    fields.push({ id: k + "_fade", row: k, label: name + ": fade (s)", value: val(k, "fade"), inputmode: "decimal" });
    fields.push({ id: k + "_delay", row: k, label: name + ": delay (s)", value: val(k, "delay"), inputmode: "decimal" });
  }
  const r = await ask(tx`Tijden per soort · cue ${c.number}`, fields, tx("Bewaren"));
  if (!r) return;
  const times = {};
  const num = (v) => { const x = Number(v.trim().replace(",", ".")); return Number.isFinite(x) && x >= 0 ? x : null; };
  for (const k of ["color", "position", "beam"]) {
    const f = r[k + "_fade"].trim(), d = r[k + "_delay"].trim();
    if (!f && !d) continue;
    const fade = f ? num(f) : c.fade_in, delay = d ? num(d) : 0;
    if (fade === null || delay === null) { message(tx`Geen geldige tijd bij ${k}`, true); return; }
    times[k] = { fade, delay };
  }
  cmd("edit_cue", { number: c.number, times });
}

function selectCue(n) {
  selectedCue = selectedCue === n ? null : n;
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  $("cueedit").hidden = !c;
  if (c) {
    $("ce-title").textContent = "Cue " + c.number + (c.label ? " · " + c.label : "");
    $("ce-fxoff").checked = c.effects_off;
    $("ce-smoke").hidden = !(S.smoke && S.smoke.machines > 0) && !c.smoke;
    renderCueEffects(c);
  }
  renderCues();
}

/** Effecten van de gekozen cue, met × om er een weg te halen. */
function renderCueEffects(c) {
  const box = $("ce-fx"); box.replaceChildren();
  box.hidden = !c.effects.length;
  if (!c.effects.length) return;
  box.append(el("span", { class: "muted small" }, tx("Effecten in deze cue:")));
  for (const e of c.effects) {
    box.append(el("span", { class: "fxstep" }, e.name + (e.beats ? tx(" (op de maat)") : ""),
      el("button", { type: "button", title: tx("Effect uit deze cue halen"),
        onclick: () => cmd("cue_remove_effect", { number: c.number, id: e.id }) }, "×")));
  }
}

function cueLabel(n) {
  const c = S.show && n ? S.show.cues.find((x) => x.number === n) : null;
  return c ? c.label : "";
}

function renderPlayback() {
  const p = S.play; if (!p) return;
  $("pl-current").textContent = p.current || "–";
  $("pl-current-label").textContent = p.current ? cueLabel(p.current) : tx("Nog geen cue");
  const cueOf = (n) => n && S.show ? S.show.cues.find((c) => c.number === n) : null;
  const cn = cueOf(p.current), nn = cueOf(p.next);
  $("pl-note").textContent = cn && cn.note ? cn.note : "";
  $("pl-note").hidden = !(cn && cn.note);
  $("pl-nextnote").textContent = nn && nn.note ? tx`Volgende: ${nn.note}` : "";
  $("pl-nextnote").hidden = !(nn && nn.note);
  $("pl-next").textContent = p.next ? p.next + (cueLabel(p.next) ? " · " + cueLabel(p.next) : "") : tx("Einde van de lijst");
  $("pl-auto").textContent = autoLabel(p);
  $("pl-auto").hidden = !p.auto;
  const mib = p.mib || [];
  $("pl-mibnote").textContent = mib.length ? tx`Move in Black: ${mib.length === 1 ? tx`lamp ${mib[0]}` : tx`${mib.length} lampen`} in het donker klaar voor cue ${p.next}` : "";
  $("pl-mibnote").hidden = !mib.length;
  $("pl-progress").style.width = Math.round(p.progress * 100) + "%";
  $("pl-pause").classList.toggle("paused", p.paused);
  $("pl-pause").textContent = p.paused ? tx("Verder") : "Pause";
  $("pl-go").disabled = !p.next && !p.paused;
}

function renderProgHint() {
  const n = S.prog ? Object.keys(S.prog.values).length : 0;
  $("pl-prog").textContent = n ? tx`Let op: de programmer heeft waarden voor ${n} armatuur/armaturen; die gaan voor de cuelijst. Clear ze op Programmeren.` : "";
}

on("showdata", () => { renderCues(); renderPlayback(); });
on("playback", () => { renderPlayback(); renderCues(); });
on("programmer", (m) => {
  renderProgHint();
  if (m.message && currentTab === "play") message(m.message);
});

$("pl-go").onclick = () => cmd("go");
$("pl-back").onclick = () => cmd("back");
$("pl-pause").onclick = () => cmd("pause");
$("pl-reset").onclick = async () => {
  if (await ask(tx("Alles naar de beginstand?"), [{ text: tx("Alle armaturen gaan in 2 seconden naar hun beginstand (uit). De cuelijst begint daarna weer bij de eerste cue.") }], tx("Naar beginstand"))) cmd("reset");
};
$("ce-fxoff").onchange = () => { if (selectedCue) cmd("edit_cue", { number: selectedCue, effects_off: $("ce-fxoff").checked }); };
$("ce-times").onclick = () => {
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  if (c) editCueTimes(c);
};
$("ce-parts").onclick = () => {
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  if (c) editCueParts(c);
};
$("ce-copy").onclick = async () => {
  if (!selectedCue || !S.show) return;
  const cues = S.show.cues;
  const last = cues.length ? Math.floor(Number(cues[cues.length - 1].number)) + 1 : 1;
  const r = await ask(tx`Cue ${selectedCue} kopiëren`, [
    { text: tx("De nieuwe cue krijgt precies hetzelfde beeld, label en tijden. Cues erna blijven zoals ze zijn. Een nummer tussen twee cues (bijv. 2.5) kan ook.") },
    { id: "to", label: tx("Nieuw cuenummer"), value: String(last), inputmode: "decimal" },
  ], tx("Kopiëren"));
  if (r) cmd("copy_cue", { number: selectedCue, new_number: r.to.trim() || null });
};
$("ce-smoke").onclick = () => {
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  if (c) editCueSmoke(c);
};
$("ce-note").onclick = async () => {
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  if (!c) return;
  const r = await ask(tx`Cue ${c.number}: scène en notitie`, [
    { text: tx("Een scènekop staat als tussenkopje boven de cue in de lijst. De notitie zie je bij Huidige cue en Volgende, bijv. \"wacht op de deur\" of \"GO op het woord 'licht'\".") },
    { id: "scene", label: tx("Scènekop (leeg = geen)"), value: c.scene || "", wide: true },
    { id: "note", label: tx("Notitie"), value: c.note || "", wide: true },
  ], tx("Bewaren"));
  if (r) cmd("edit_cue", { number: c.number, scene: r.scene, note: r.note });
};
$("ce-goto").onclick = () => selectedCue && cmd("goto", { number: selectedCue });
$("ce-preview").onclick = () => selectedCue && startPreview(selectedCue);
$("ce-delete").onclick = async () => {
  if (!selectedCue) return;
  if (await ask(tx`Cue ${selectedCue} verwijderen?`, [{ text: tx("Wat deze cue veranderde, loopt dan niet meer door naar de volgende cues.") }], tx("Verwijderen"))) {
    cmd("delete_cue", { number: selectedCue });
  }
};

// Spatie = GO op het tabblad Afspelen (niet tijdens typen).
document.addEventListener("keydown", (e) => {
  if (currentTab !== "play" || e.repeat) return;
  const t = e.target;
  if (t && (t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
  if (document.querySelector("dialog[open]")) return;
  if (e.code === "Space") { e.preventDefault(); cmd("go"); }
});

// --- Move in Black -----------------------------------------------------------
function renderMib() {
  const m = S.show && S.show.mib; if (!m) return;
  $("pl-mib").classList.toggle("on", m.on);
  $("pl-mib").setAttribute("aria-pressed", m.on ? "true" : "false");
  $("pl-mib").textContent = m.on ? tx("Move in Black aan") : "Move in Black";
}
$("pl-mib").onclick = async () => {
  const m = S.show.mib;
  const fmt = (x) => String(x).replace(".", DEC);
  const r = await ask("Move in Black", [
    { text: tx("Lampen die nu uit staan en in de volgende cue aangaan, krijgen in het donker alvast hun kleur, positie en beam. Dan zie je ze niet bewegen als ze aangaan.") },
    { id: "on", type: "checkbox", label: tx("Move in Black aan"), value: m.on },
    { id: "delay", label: tx("Wachten na de cue (s)"), value: fmt(m.delay), inputmode: "decimal", row: 0 },
    { id: "fade", label: tx("Klaarzetten in (s)"), value: fmt(m.fade), inputmode: "decimal", row: 0 },
  ], tx("Bewaren"));
  if (!r) return;
  const num = (v) => Number(String(v).replace(",", "."));
  cmd("move_in_black", { on: r.on, delay: num(r.delay), fade: num(r.fade) });
};
on("showdata", renderMib);
