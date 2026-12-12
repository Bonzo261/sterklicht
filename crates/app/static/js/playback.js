"use strict";
// Tabblad Afspelen: cuelijst, GO, Back, Pause en cues bewerken.

let selectedCue = null;

function secs(t) { return (Math.round(t * 10) / 10).toString().replace(".", ",") + " s"; }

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
    body.append(el("tr", { class: cls, dataset: { cue: c.number }, onclick: (e) => cueRowClick(c, e) },
      cell("number", c.number),
      cell("label", c.label || el("span", { class: "muted" }, "–")),
      cell("fade_in", secs(c.fade_in), { class: "num" }),
      cell("fade_out", secs(c.fade_out), { class: "num" }),
      cell("delay", c.delay ? secs(c.delay) : "–", { class: "num" }),
      el("td", { class: "num" }, c.changes + " wijz.",
        c.effects.length ? el("span", { class: "fxtag", title: c.effects.map((e) => e.name).join(", ") }, "+" + c.effects.length + " fx") : null,
        c.effects_off ? el("span", { class: "fxtag off", title: "Stopt de effecten van eerdere cues" }, "fx uit") : null,
        c.smoke ? el("span", { class: "fxtag smoke", title: "Rook bij GO: " + cueSmokeLabel(c.smoke) }, "rook") : null)));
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
  const isNum = field !== "label" && field !== "number";
  const val = field === "number" ? c.number : field === "label" ? c.label : String(c[field]).replace(".", ",");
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
        if (!Number.isFinite(x) || x < 0) { message("Geen geldige tijd: " + v, true); renderCues(); return; }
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
  box.append(el("span", { class: "muted small" }, "Effecten in deze cue:"));
  for (const e of c.effects) {
    box.append(el("span", { class: "fxstep" }, e.name,
      el("button", { type: "button", title: "Effect uit deze cue halen",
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
  $("pl-current-label").textContent = p.current ? cueLabel(p.current) : "Nog geen cue";
  $("pl-next").textContent = p.next ? p.next + (cueLabel(p.next) ? " · " + cueLabel(p.next) : "") : "Einde van de lijst";
  $("pl-progress").style.width = Math.round(p.progress * 100) + "%";
  $("pl-pause").classList.toggle("paused", p.paused);
  $("pl-pause").textContent = p.paused ? "Verder" : "Pause";
  $("pl-go").disabled = !p.next && !p.paused;
}

function renderProgHint() {
  const n = S.prog ? Object.keys(S.prog.values).length : 0;
  $("pl-prog").textContent = n ? "Let op: de programmer heeft waarden voor " + n + " armatuur/armaturen; die gaan voor de cuelijst. Clear ze op Programmeren." : "";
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
  if (await ask("Alles naar de beginstand?", [{ text: "Alle armaturen gaan in 2 seconden naar hun beginstand (uit). De cuelijst begint daarna weer bij de eerste cue." }], "Naar beginstand")) cmd("reset");
};
$("ce-fxoff").onchange = () => { if (selectedCue) cmd("edit_cue", { number: selectedCue, effects_off: $("ce-fxoff").checked }); };
$("ce-copy").onclick = async () => {
  if (!selectedCue || !S.show) return;
  const cues = S.show.cues;
  const last = cues.length ? Math.floor(Number(cues[cues.length - 1].number)) + 1 : 1;
  const r = await ask("Cue " + selectedCue + " kopiëren", [
    { text: "De nieuwe cue krijgt precies hetzelfde beeld, label en tijden. Cues erna blijven zoals ze zijn. Een nummer tussen twee cues (bijv. 2.5) kan ook." },
    { id: "to", label: "Nieuw cuenummer", value: String(last), inputmode: "decimal" },
  ], "Kopiëren");
  if (r) cmd("copy_cue", { number: selectedCue, new_number: r.to.trim() || null });
};
$("ce-smoke").onclick = () => {
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  if (c) editCueSmoke(c);
};
$("ce-goto").onclick = () => selectedCue && cmd("goto", { number: selectedCue });
$("ce-delete").onclick = async () => {
  if (!selectedCue) return;
  if (await ask("Cue " + selectedCue + " verwijderen?", [{ text: "Wat deze cue veranderde, loopt dan niet meer door naar de volgende cues." }], "Verwijderen")) {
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
