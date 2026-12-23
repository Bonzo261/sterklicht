"use strict";
// Trackingoverzicht op Afspelen: alle cues onder elkaar, alle lampen naast
// elkaar. Per vakje zie je of de cue die lamp verandert, of de waarde gelijk
// blijft (blok), of hij doorloopt uit een eerdere cue (getrackt).

const TRACK_KINDS = [["intensity", tx("Intensiteit")], ["color", tx("Kleur")], ["position", tx("Positie")], ["beam", "Beam"], ["other", tx("Overig")]];
let cueView = localStorage.getItem("sterklicht-cueweergave") === "tracking" ? "tracking" : "list";
let trackKind = localStorage.getItem("sterklicht-trackingsoort") || "intensity";
if (!TRACK_KINDS.some(([k]) => k === trackKind)) trackKind = "intensity";

function trackAttrs(f, kind) {
  return f.controls.filter((c) => kind === "other"
    ? !["intensity", "color", "position", "beam"].includes(c.group)
    : c.group === kind).map((c) => c.attr).filter((a) => !a.endsWith("_fine"));
}

const sameVal = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Korte tekst voor een waarde: procent, of de naam van de preset. */
function trackText(v, attr) {
  if (v === undefined) return "";
  if (typeof v === "object" && v && v.preset !== undefined) return presetName(v.preset);
  if (attr === "dimmer") return pctLabel(v);
  return pct16(v) + "%";
}

function setCueView(v) {
  cueView = v; localStorage.setItem("sterklicht-cueweergave", v);
  for (const b of document.querySelectorAll("#cueview button")) b.classList.toggle("on", b.dataset.view === v);
  $("trackwrap").hidden = v !== "tracking";
  document.querySelector("#page-play .cuelist > .tablewrap").hidden = v === "tracking";
  $("trackkinds").hidden = v !== "tracking";
  renderTracking();
}

function renderTrackKinds() {
  $("trackkinds").replaceChildren(...TRACK_KINDS.map(([k, l]) => el("button", { type: "button", class: "small" + (k === trackKind ? " on" : ""),
    onclick: () => { trackKind = k; localStorage.setItem("sterklicht-trackingsoort", k); renderTrackKinds(); renderTracking(); } }, l)));
}

function renderTracking() {
  if (cueView !== "tracking" || !S.show) return;
  const cues = S.show.cues;
  const fx = fixtures().map((f) => [f, trackAttrs(f, trackKind)]).filter(([, a]) => a.length);
  const table = $("tracktable");
  const head = el("tr", null, el("th", { class: "cue" }, "Cue"),
    ...fx.map(([f]) => el("th", { title: f.label || f.type_name }, String(f.number))));
  const rows = [];
  const state = {}; // lamp -> attr -> waarde tot nu toe
  const p = S.play || {};
  for (const c of cues) {
    const tr = el("tr", { dataset: { cue: c.number },
      class: [c.number === p.current ? "current" : "", c.number === p.next ? "next" : "", c.number === selectedCue ? "sel" : ""].join(" ").trim() || null,
      onclick: () => { selectCue(c.number); renderTracking(); } },
      el("th", { class: "cue", title: c.label || "" }, c.number, c.label ? el("span", null, c.label) : null));
    for (const [f, attrs] of fx) {
      const own = (c.values || {})[f.number] || {};
      const before = state[f.number] || {};
      let kind = "none", text = "", title = [];
      for (const a of attrs) {
        if (own[a] !== undefined) {
          const blk = before[a] !== undefined && sameVal(before[a], own[a]);
          if (!blk) kind = "changed";
          else if (kind !== "changed") kind = "block";
          title.push(a + ": " + trackText(own[a], a) + (blk ? tx(" (blok)") : ""));
        } else if (before[a] !== undefined) {
          if (kind === "none") kind = "tracked";
          title.push(tx`${a}: ${trackText(before[a], a)} (getrackt)`);
        }
      }
      // Wat er in het vakje staat: de hoofdwaarde van deze soort.
      const main = attrs.includes("dimmer") ? "dimmer" : attrs[0];
      const v = own[main] !== undefined ? own[main] : before[main];
      text = trackKind === "intensity" || trackKind === "position" ? trackText(v, main)
        : v !== undefined && typeof v === "object" ? trackText(v, main) : kind === "none" ? "" : "•";
      const off = main === "dimmer" && v === 0 && kind === "changed";
      tr.append(el("td", { class: "st-" + kind + (off ? " off" : ""), title: title.join("\n") || null }, text));
      state[f.number] = Object.assign({}, before, own);
    }
    rows.push(tr);
  }
  table.replaceChildren(el("thead", null, head), el("tbody", null, ...rows));
  $("trackempty").hidden = cues.length > 0 && fx.length > 0;
  const cur = table.querySelector("tr.current");
  if (cur && !table.dataset.scrolled) { cur.scrollIntoView({ block: "nearest" }); table.dataset.scrolled = "1"; }
}

for (const b of document.querySelectorAll("#cueview button")) b.onclick = () => setCueView(b.dataset.view);
renderTrackKinds();
setCueView(cueView);
on("showdata", renderTracking);
let lastTrackPlay = "";
on("playback", (m) => {
  const k = m.current + "|" + m.next;
  if (k !== lastTrackPlay) { lastTrackPlay = k; renderTracking(); }
});
