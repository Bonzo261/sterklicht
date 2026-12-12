"use strict";
// Tabblad Uitvoer: de echte DMX-waarde per kanaal, na alles.

const out = { universe: Number(localStorage.getItem("sterklicht-out-u")) || 1, unit: localStorage.getItem("sterklicht-out-unit") || "pct", values: [], cells: [], built: null };

/** Welk armatuur zit op dit kanaal? Geeft [armatuur, kanaal binnen het armatuur] of null. */
function fixtureAt(u, ch) {
  if (!S.show) return null;
  for (const f of S.show.fixtures) {
    if (f.universe === u && ch >= f.address && ch < f.address + f.footprint) return [f, ch - f.address];
  }
  return null;
}

function buildOut() {
  const grid = $("outgrid");
  const key = out.universe + "|" + (S.show ? S.show.fixtures.map((f) => f.number + ":" + f.universe + ":" + f.address + ":" + f.footprint).join(",") : "");
  if (out.built === key) return;
  out.built = key;
  grid.replaceChildren();
  out.cells = [];
  let shade = false;
  for (let ch = 1; ch <= 512; ch++) {
    const fx = fixtureAt(out.universe, ch);
    const cell = el("div", { class: "oc", dataset: { ch } }, el("span", { class: "ch" }, String(ch)), el("span", { class: "val" }, ""));
    if (fx) {
      const [f, off] = fx;
      if (off === 0) { shade = !shade; cell.classList.add("start"); cell.append(el("span", { class: "fx" }, String(f.number))); }
      cell.classList.add(shade ? "fa" : "fb");
      cell.title = "Kanaal " + ch + " · armatuur " + f.number + (f.label ? " " + f.label : "") + " (" + f.type_name + "), kanaal " + (off + 1) + " van " + f.footprint;
    } else {
      cell.title = "Kanaal " + ch + " · niet gepatcht";
    }
    cell.onclick = () => message(cell.title + " = " + fmtOut(out.values[ch - 1] || 0));
    grid.append(cell);
    out.cells.push(cell);
  }
}

function fmtOut(v) {
  if (out.unit === "dmx") return String(v);
  const p = Math.round(v / 255 * 100);
  return p === 100 ? "Vol" : p + "%";
}

function renderOut() {
  if (currentTab !== "out") return;
  buildOut();
  const vals = out.values;
  for (let i = 0; i < 512; i++) {
    const v = vals[i] || 0, c = out.cells[i];
    const t = v === 0 ? "" : fmtOut(v);
    const val = c.children[1];
    if (val.textContent !== t) {
      val.textContent = t;
      c.style.setProperty("--lvl", (v / 255 * 100).toFixed(1) + "%");
      c.classList.toggle("on", v > 0);
    }
  }
}

function renderOutBar() {
  const n = (S.dmxout || []).length || 1;
  const box = $("out-universes"); box.replaceChildren();
  for (let u = 1; u <= n; u++) {
    box.append(el("button", { type: "button", class: u === out.universe ? "on" : "", onclick: () => {
      out.universe = u; localStorage.setItem("sterklicht-out-u", String(u)); out.built = null; renderOutBar(); renderOut();
    } }, String(u)));
  }
  for (const b of document.querySelectorAll("#out-unit button")) b.classList.toggle("on", b.dataset.unit === out.unit);
}
for (const b of document.querySelectorAll("#out-unit button")) b.onclick = () => {
  out.unit = b.dataset.unit; localStorage.setItem("sterklicht-out-unit", out.unit);
  for (const c of out.cells) c.children[1].textContent = "-";
  renderOutBar(); renderOut();
};

on("dmxout", (m) => {
  const first = !S.dmxout || S.dmxout.length !== m.values.length;
  S.dmxout = m.values;
  if (out.universe > m.values.length) out.universe = 1;
  out.values = m.values[out.universe - 1] || [];
  if (first) renderOutBar();
  renderOut();
});
on("showdata", () => { out.built = null; renderOut(); });
on("tab", (t) => { if (t === "out") { out.values = (S.dmxout || [])[out.universe - 1] || []; renderOutBar(); for (const c of out.cells) c.children[1].textContent = "-"; renderOut(); } });
