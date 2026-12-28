"use strict";
// Opgeslagen weergaven per scherm. Een weergave onthoudt hoe dit scherm erbij
// staat: werkstand, tabblad, de tabjes van pools en eigenschappen, tegels of
// lijst, het keypad en de stand van Toneel. Tik = terugroepen; Alt+1…9 ook.
// Ze worden per scherm in deze computer bewaard.

const VIEWS_KEY = () => "sterklicht-weergaven-" + screenNo;
let lastView = null;

function loadViews() {
  try { return JSON.parse(localStorage.getItem(VIEWS_KEY()) || "[]"); } catch { return []; }
}
function saveViews(list) { localStorage.setItem(VIEWS_KEY(), JSON.stringify(list)); }

function captureView() {
  return {
    mode: screenNo === 1 ? mode : null,
    tab: currentTab,
    attr: JSON.parse(JSON.stringify(attrPrefs)),
    pool: poolTab,
    panes: panes().map((p) => ({ ...p })),
    fixView,
    kp: { ...kpPrefs },
    stage: st.mode,
    stage3d: st.v3d,
  };
}

function applyView(v) {
  const s = v.state;
  if (screenNo === 1 && s.mode && MODES[s.mode]) { mode = s.mode; localStorage.setItem("sterklicht-stand", mode); }
  currentTab = s.tab;
  applyScreen();
  if (s.attr) { Object.assign(attrPrefs, s.attr); saveAttrPrefs(); renderAttrs(); renderEnc(); }
  if (s.pool) { poolTab = s.pool; localStorage.setItem("sterklicht-pool", poolTab); renderGroups(); }
  if (s.panes) { setPanes(s.panes); savePanes(); renderPresets(); }
  if (s.fixView) setFixView(s.fixView);
  if (s.stage) setStageMode(s.stage);
  if (s.stage3d !== undefined) set3d(s.stage3d);
  if (s.kp) { Object.assign(kpPrefs, s.kp); showKp(!!kpPrefs.open); placeKp(); }
  lastView = v.id;
  renderViewBtn();
  message(tx`Weergave ${v.id}${v.name ? " · " + v.name : ""}`);
}

function renderViewBtn() {
  const v = loadViews().find((x) => x.id === lastView);
  $("viewbtn").textContent = v ? tx`Weergave ${v.id}` : tx("Weergaven");
}

function renderViewPop() {
  const box = $("viewlist"); box.replaceChildren();
  const list = loadViews();
  for (const v of list) {
    const t = el("button", { type: "button", class: "ptile" + (v.id === lastView ? " on" : ""),
      title: tx`Weergave ${v.id}${v.id <= 9 ? " (Alt+" + v.id + ")" : ""}. Rechts klikken of lang drukken: overschrijven, hernoemen of verwijderen.`,
      onclick: () => { applyView(v); $("viewpop").hidden = true; } },
    el("span", { class: "pid" }, String(v.id)), el("span", { class: "pname" }, v.name || "–"),
    el("span", { class: "psub" }, TAB_NAMES[v.state.tab] || (v.state.tab === "admin" ? tx("Beheer") : "")));
    onHold(t, () => editView(v));
    box.append(t);
  }
  box.append(el("button", { type: "button", class: "ptile add", title: tx("Hoe dit scherm er nu bij staat als weergave bewaren"), onclick: storeView },
    el("span", { class: "plus" }, "+"), el("span", { class: "pname" }, tx("Opslaan"))));
}

async function storeView() {
  const list = loadViews();
  const next = list.reduce((m, v) => Math.max(m, v.id), 0) + 1;
  const r = await ask(tx("Weergave opslaan"), [
    { text: tx("Bewaart hoe dit scherm er nu bij staat: werkstand, tabblad, gekozen tabjes, tegels of lijst, het keypad en de stand van Toneel.") },
    { id: "id", label: tx("Weergave"), value: String(next), options: [[String(next), tx`Nieuwe weergave (${next})`], ...list.map((v) => [String(v.id), tx`Overschrijf ${v.id}: ${v.name || "–"}`])] },
    { id: "name", label: tx("Naam"), value: TAB_NAMES[currentTab] || "" },
  ], tx("Opslaan"));
  if (!r) return;
  const id = Number(r.id);
  const old = list.find((v) => v.id === id);
  const v = { id, name: r.name.trim() || (old && old.name) || "", state: captureView() };
  saveViews([...list.filter((x) => x.id !== id), v].sort((a, b) => a.id - b.id));
  lastView = id;
  renderViewBtn(); renderViewPop();
}

async function editView(v) {
  const r = await ask(tx`Weergave ${v.id}`, [
    { id: "name", label: tx("Naam"), value: v.name },
    { id: "what", label: tx("Wat wil je doen?"), value: "rename", options: [["rename", tx("Alleen de naam wijzigen")], ["overwrite", tx("Overschrijven met hoe het scherm nu staat")], ["delete", tx("Verwijderen")]] },
  ], tx("Doen"));
  if (!r) return;
  let list = loadViews();
  if (r.what === "delete") list = list.filter((x) => x.id !== v.id);
  else list = list.map((x) => x.id !== v.id ? x : { ...x, name: r.name.trim(), state: r.what === "overwrite" ? captureView() : x.state });
  saveViews(list);
  if (r.what === "delete" && lastView === v.id) lastView = null;
  renderViewBtn(); renderViewPop();
}

$("viewbtn").onclick = () => {
  const pop = $("viewpop");
  pop.hidden = !pop.hidden;
  if (!pop.hidden) renderViewPop();
};
$("viewclose").onclick = () => { $("viewpop").hidden = true; };
document.addEventListener("pointerdown", (e) => {
  if (!$("viewpop").hidden && !e.target.closest("#viewpop, #viewbtn, dialog")) $("viewpop").hidden = true;
});
document.addEventListener("keydown", (e) => {
  if (!e.altKey || e.ctrlKey || e.metaKey || !/^Digit[1-9]$/.test(e.code)) return;
  const v = loadViews().find((x) => x.id === Number(e.code.slice(5)));
  if (v) { e.preventDefault(); applyView(v); }
});
renderViewBtn();
