"use strict";
// Tabblad Afspelen: cuelijst, GO, Back, Pause en cues bewerken.

let selectedCue = null;

function secs(t) { return (Math.round(t * 10) / 10).toString().replace(".", ",") + " s"; }

function renderCues() {
  if (!S.show) return;
  const cues = S.show.cues;
  $("showname").textContent = S.show.name || "Show";
  $("cuecount").textContent = cues.length === 1 ? "1 cue" : cues.length + " cues";
  $("cueempty").hidden = cues.length > 0;
  const body = $("cuerows"); body.replaceChildren();
  const cur = S.play && S.play.current, next = S.play && S.play.next;
  for (const c of cues) {
    const cls = [c.number === cur ? "current" : "", c.number === next ? "next" : "", c.number === selectedCue ? "sel" : ""].join(" ");
    body.append(el("tr", { class: cls, onclick: () => selectCue(c.number) },
      el("td", null, c.number),
      el("td", null, c.label || el("span", { class: "muted" }, "–")),
      el("td", { class: "num" }, secs(c.fade_in)),
      el("td", { class: "num" }, secs(c.fade_out)),
      el("td", { class: "num" }, c.delay ? secs(c.delay) : "–"),
      el("td", { class: "num" }, c.changes + " wijz.",
        c.effects.length ? el("span", { class: "fxtag", title: c.effects.map((e) => e.name).join(", ") }, "+" + c.effects.length + " fx") : null,
        c.effects_off ? el("span", { class: "fxtag off", title: "Stopt de effecten van eerdere cues" }, "fx uit") : null,
        c.smoke ? el("span", { class: "fxtag smoke", title: "Rook bij GO: " + cueSmokeLabel(c.smoke) }, "rook") : null)));
  }
  const sc = cues.find((c) => c.number === selectedCue);
  if (selectedCue && !sc) selectCue(null);
  else if (sc) renderCueEffects(sc);
}

function selectCue(n) {
  selectedCue = selectedCue === n ? null : n;
  const c = S.show && S.show.cues.find((x) => x.number === selectedCue);
  $("cueedit").hidden = !c;
  if (c) {
    $("ce-number").value = c.number;
    $("ce-label").value = c.label;
    $("ce-in").value = c.fade_in;
    $("ce-out").value = c.fade_out;
    $("ce-delay").value = c.delay;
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
$("ce-save").onclick = () => {
  const num = (id) => { const v = $(id).value.trim(); return v === "" ? null : Number(v.replace(",", ".")); };
  const n = $("ce-number").value.trim();
  cmd("edit_cue", {
    number: selectedCue,
    new_number: n && n !== selectedCue ? n : null,
    label: $("ce-label").value,
    fade_in: num("ce-in"), fade_out: num("ce-out"), delay: num("ce-delay"),
    effects_off: $("ce-fxoff").checked,
  });
  if (n) selectedCue = n.replace(",", ".");
};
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
