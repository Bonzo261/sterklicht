"use strict";
// Sterklicht op tablet en telefoon: Toetsen, Stellen en Cues.

const $ = (id) => document.getElementById(id);
const FULL = 65535;
const R = { show: null, prog: null, play: null, ws: null, retry: 500, line: "", check: { fixtures: [], solo: true }, cur: null };

function el(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== null && v !== undefined && v !== false) e.setAttribute(k, v === true ? "" : v);
  }
  for (const c of kids.flat()) if (c !== null && c !== undefined && c !== false) e.append(c);
  return e;
}

let toastTimer = null;
function toast(text, bad) {
  const t = $("toast");
  t.textContent = text; t.className = "toast" + (bad ? " bad" : ""); t.hidden = !text;
  clearTimeout(toastTimer);
  if (text) toastTimer = setTimeout(() => { t.hidden = true; }, bad ? 4000 : 2200);
}

function send(obj) { if (R.ws && R.ws.readyState === 1) R.ws.send(JSON.stringify(obj)); else toast(tx("Geen verbinding met de lichttafel"), true); }
function cmd(op, extra) { send({ type: "show", cmd: Object.assign({ op }, extra || {}) }); }
function buzz() { if (navigator.vibrate) navigator.vibrate(12); }

// ---------------- Verbinding ----------------
function connect() {
  R.ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
  R.ws.onopen = () => { R.retry = 500; $("dot").classList.add("ok"); };
  R.ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    const fn = HANDLERS[m.type];
    if (fn) fn(m);
  };
  R.ws.onclose = () => {
    $("dot").classList.remove("ok");
    if (window.SC_READY) sceneLink(false);
    // Ingetrokken? Dan terug naar Koppelen.
    fetch("/tablet", { cache: "no-store" }).then((r) => {
      if (r.redirected && /\/koppelen/.test(r.url)) location.replace("/koppelen?terug=" + encodeURIComponent(location.pathname));
    }).catch(() => {});
    setTimeout(connect, R.retry);
    R.retry = Math.min(R.retry * 2, 5000);
  };
}

const HANDLERS = {
  you: (m) => applyAccess(m.access || "full"),
  showdata: (m) => { R.show = m; renderTabs(); if (R.page) showPage(R.page); renderGroups(); renderFixtures(); renderCues(); renderMacros(); },
  macros: (m) => { R.macros = m.running; updateMacros(); },
  programmer: (m) => {
    R.prog = m;
    if (m.check) { R.check = m.check; $("c-solo").checked = m.check.fixtures.length ? m.check.solo : $("c-solo").checked; }
    if (m.message) info(m.message, /^(fout|onbekend|kan niet|geen)/i.test(m.message));
    renderSelection(); renderFixtures(); renderCheck(); renderFx();
  },
  playback: (m) => { R.play = m; renderPlay(); },
  phone: (m) => applyPhone(m),
  smoke: (m) => renderSmoke(m),
  error: (m) => toast(m.message, true),
  hello: (m) => langCheck(m.lang),
  language: (m) => langCheck(m.lang),
  bye: () => toast(tx("Sterklicht is afgesloten"), true),
};

// ---------------- Effecten ----------------
const fxTaps = new Map();
function fxTapTablet(e) {
  const now = performance.now();
  const list = (fxTaps.get(e.id) || []).filter((t) => now - t < 3000);
  list.push(now); fxTaps.set(e.id, list.slice(-5));
  if (list.length < 2) return;
  const gaps = list.slice(1).map((t, i) => t - list[i]);
  const bpm = Math.round(60000 / (gaps.reduce((a, b) => a + b, 0) / gaps.length) * 10) / 10;
  cmd("effect_edit", { effect: Object.assign({}, e, { bpm: Math.min(600, Math.max(1, bpm)) }) });
}
let fxShownTablet = "";
function renderFx() {
  const list = (R.prog && R.prog.effects) || [];
  const key = JSON.stringify(list.map((e) => [e.id, e.name, Math.round(e.bpm), e.beats]));
  if (key === fxShownTablet) return;
  fxShownTablet = key;
  $("k-fxblock").hidden = !list.length;
  const box = $("k-fx"); box.replaceChildren();
  for (const e of list) {
    const row = document.createElement("div"); row.className = "fxrow";
    const name = document.createElement("span"); name.textContent = e.name + " · " + (e.beats ? tx("op de maat") : Math.round(e.bpm) + " BPM");
    const tap = document.createElement("button"); tap.textContent = "Tap"; tap.onclick = () => (e.beats ? cmd("beat_tap") : fxTapTablet(e));
    const stop = document.createElement("button"); stop.textContent = "Stop"; stop.className = "danger";
    stop.onclick = () => cmd("effect_stop", { id: e.id });
    row.append(name, tap, stop); box.append(row);
  }
  if (list.length > 1) {
    const all = document.createElement("button"); all.textContent = tx("Alle effecten stoppen"); all.className = "danger";
    all.onclick = () => cmd("effect_stop_all"); box.append(all);
  }
}

// ---------------- Rook ----------------
let smokeState = null;
function renderSmoke(s) {
  smokeState = s;
  const has = s.machines > 0;
  const b = $("smokestop");
  b.hidden = !has;
  b.classList.toggle("active", s.stop);
  b.textContent = s.stop ? tx("Noodstop: loslaten") : tx("Rook uit");
  $("smokeon").hidden = !has || !s.on;
  $("smokeon").textContent = s.burst_left ? tx`Rook ${String(s.burst_left).replace(".", DEC)} s` : tx("Rook aan");
  $("q-smoke").hidden = !has;
  $("q-burst").disabled = s.stop;
  $("q-burst").textContent = tx`Rookstoot ${Math.round(s.settings.burst.level)}% · ${String(s.settings.burst.seconds).replace(".", DEC)} s`;
}
$("smokestop").onclick = () => cmd("smoke_stop", { on: !(smokeState && smokeState.stop) });
$("q-burst").onclick = () => cmd("smoke_burst", {});

// ---------------- Macro's ----------------
R.macros = [];
function renderMacros() {
  const list = (R.show && R.show.macros) || [];
  $("q-macros").hidden = !list.length;
  $("q-macros").replaceChildren(...list.map((m) => {
    return el("button", { "data-macro": m.id, onclick: () => {
      if ($("q-lock").checked) return toast(tx("GO is vergrendeld"));
      buzz(); cmd("macro_run", { id: m.id });
    } }, el("b", null, m.name), el("span"));
  }));
  updateMacros();
}
/** Alleen de stand bijwerken; de knoppen blijven staan zodat een tik niet verloren gaat. */
function updateMacros() {
  for (const b of $("q-macros").children) {
    const r = R.macros.find((x) => x.id === Number(b.dataset.macro));
    b.classList.toggle("on", !!r);
    b.lastElementChild.textContent = !r ? "" : r.wait === null ? tx("fader loopt") : tx`stap ${r.step}/${r.steps}${r.wait ? " · " + r.wait + " s" : ""}`;
  }
}

// ---------------- Rechten ----------------
// Een tablet kan op de lichttafel beperkt zijn tot afspelen of meekijken.
// De lichttafel controleert dat zelf ook; hier verbergen we wat niet mag.
R.access = "full";
function applyAccess(a) {
  R.access = a;
  const full = a === "full";
  document.body.classList.toggle("access-play", a === "play");
  document.body.classList.toggle("access-view", a === "view");
  renderTabs();
  $("fulllink").hidden = !full;
  const badge = $("accessbadge");
  badge.hidden = full || a === "scenes";
  badge.textContent = a === "play" ? tx("Alleen afspelen") : a === "view" ? tx("Meekijken") : "";
  if (!full) showPage(R.page);
}

/** De schermen die dit toestel mag zien; het eerste is de terugval. */
function pages() {
  const scenes = R.show && R.show.scenes.buttons.length ? ["scenes"] : [];
  if (R.school) return ["scenes"];
  if (R.phone) return ["cues", ...scenes];
  if (R.access === "scenes") return ["scenes"];
  if (R.access === "view") return ["cues"];
  // Alleen afspelen: Cues, de faders van het paneel en de scèneknoppen.
  if (R.access === "play") return ["cues", "panel", ...scenes];
  return ["keys", "check", "cues", "panel", ...scenes];
}
function renderTabs() {
  const ok = pages();
  for (const b of $("tabs").children) b.hidden = !ok.includes(b.dataset.p);
  $("tabs").hidden = ok.length < 2;
}

// ---------------- Telefoon-app ----------------
// Zonder pc: alleen Cues en Scènes, en de show en het licht regel je op /telefoon.
function applyPhone(m) {
  const first = !R.phone;
  R.phone = true;
  document.body.classList.add("phone");
  // Schoolstand: alleen de knoppen. Wie hier komt, doet de instellingen weer op slot.
  R.school = !!m.school;
  if (m.school && !m.school.locked) send({ type: "school", cmd: { op: "lock" } });
  $("fulllink").href = R.school ? "/telefoon?pincode" : "/telefoon";
  $("fulllink").textContent = R.school ? tx("Instellingen", "schoolstand") : "‹ " + tx("Show en licht");
  $("fulllink").removeAttribute("title");
  $("q-light").hidden = $("sc-light").hidden = m.sending;
  renderTabs();
  // Heeft de show scèneknoppen, dan is dat het scherm waar je voor komt.
  if (first) showPage(pages().at(-1));
}
$("q-light").onclick = $("sc-light").onclick = () => { buzz(); send({ type: "phone_light", on: true }); };

// ---------------- Tabbladen ----------------
function showPage(p) {
  // Vóór de show er is, is nog niet bekend of er scèneknoppen zijn.
  if (!pages().includes(p) && (R.show || p !== "scenes")) p = pages()[0];
  if (R.page && R.page !== "panel") R.before = R.page;
  R.page = p;
  document.body.classList.toggle("panel", p === "panel");
  document.body.classList.toggle("scenes", p === "scenes");
  for (const b of $("tabs").children) b.classList.toggle("on", b.dataset.p === p);
  for (const s of document.querySelectorAll(".page")) s.hidden = s.id !== "p-" + p;
  localStorage.setItem("sterklicht-tabletpagina", p);
  if (p === "panel" && window.PN_READY) renderPanel();
  if (p === "scenes" && window.SC_READY) renderScenes();
}
$("tabs").onclick = (e) => { const b = e.target.closest("button"); if (b) showPage(b.dataset.p); };

// ---------------- Toetsen ----------------
// De commandoregel staat ook op het paneel.
function info(text, bad) { R.selInfo = false; for (const i of document.querySelectorAll(".cmdinfo")) { i.textContent = text || ""; i.classList.toggle("bad", !!bad); } }

function renderLine() {
  for (const c of document.querySelectorAll(".cmd")) c.replaceChildren(R.line ? R.line : el("span", { class: "ph" }, tx("Typ bijv. 1 Thru 4 @ 70")));
}

function enter() {
  const text = R.line.trim();
  if (!text) return;
  cmd("command", { text });
  R.line = ""; renderLine();
}

function key(k) {
  buzz();
  if (k === "enter") return enter();
  if (k === "back") {
    R.line = R.line.replace(/(\s*(thru|groep|group|vol|uit|full|out|[@+\-])\s*|.)$/i, "");
    return renderLine();
  }
  if (k === "full" || k === "out") {
    const word = k === "full" ? tx("vol", "commando") : tx("uit", "commando");
    R.line = (/@\s*$/.test(R.line) ? R.line : R.line.trimEnd() + " @ ") + word;
    return enter();
  }
  R.line = (R.line + k).replace(/\s{2,}/g, " ").replace(/^\s+/, "");
  renderLine();
}
$("keypad").onclick = (e) => { const b = e.target.closest("button"); if (b) key(b.dataset.k); };

function selection() { return R.prog ? R.prog.selection : []; }

function renderSelection() {
  const sel = selection();
  const vals = R.prog ? R.prog.values : {};
  const lv = sel.map((n) => vals[n] && vals[n].dimmer).filter((v) => typeof v === "number");
  if (!lv.length) { $("lvl-val").textContent = sel.length ? "–" : tx("geen selectie"); }
  else {
    const p = Math.round(lv[0] / FULL * 100);
    $("lvl-val").textContent = p + "%";
    if (document.activeElement !== $("lvl")) $("lvl").value = p;
  }
  $("lvl").disabled = !sel.length;
  for (const b of document.querySelectorAll("[data-lvl]")) b.disabled = !sel.length;
  // Alleen een lege regel of de vorige selectie vervangen, geen melding.
  if (!R.line && (R.selInfo || !$("cmdinfo").textContent)) { info(sel.length ? tx`Selectie: ${compact(sel)}` : ""); R.selInfo = true; }
}

/** [1,2,3,5] → "1 t/m 3, 5" */
function compact(list) {
  const s = [...list].sort((a, b) => a - b), out = [];
  for (let i = 0; i < s.length; i++) {
    let j = i;
    while (j + 1 < s.length && s[j + 1] === s[j] + 1) j++;
    out.push(j > i ? s[i] + tx(" t/m ") + s[j] : String(s[i]));
    i = j;
  }
  return out.join(", ");
}

let lvlTimer = null;
function setLevel(p) {
  clearTimeout(lvlTimer);
  lvlTimer = setTimeout(() => cmd("set", { attr: "dimmer", value: Math.round(p / 100 * FULL) }), 40);
  $("lvl-val").textContent = p + "%";
}
$("lvl").oninput = () => setLevel(Number($("lvl").value));
for (const b of document.querySelectorAll("[data-lvl]")) b.onclick = () => { buzz(); $("lvl").value = b.dataset.lvl; setLevel(Number(b.dataset.lvl)); };

function renderGroups() {
  const groups = R.show ? R.show.groups : [];
  const mk = (target, onTap) => {
    const box = $(target); box.replaceChildren();
    for (const g of groups) box.append(el("button", { onclick: () => { buzz(); onTap(g); } }, g.name || tx`Groep ${g.id}`));
    if (!groups.length) box.append(el("span", { class: "muted" }, tx("Nog geen groepen. Maak ze op de lichttafel bij Programmeren.")));
  };
  mk("groups", (g) => cmd("select_group", { id: g.id }));
  $("groups").parentElement.classList.toggle("nogroups", !groups.length);
  mk("c-groups", (g) => startCheck(g.fixtures));
}

$("k-clear").onclick = () => { buzz(); R.line = ""; renderLine(); cmd("clear"); info(tx("Programmer leeggemaakt")); };
$("k-record").onclick = () => { buzz(); cmd("record", { number: null, mode: "track" }); };

// ---------------- Stellen ----------------
function fixtures() { return R.show ? [...R.show.fixtures].sort((a, b) => a.number - b.number) : []; }
function fixName(f) { return f.label || f.type_name; }

function startCheck(list) {
  buzz();
  cmd("check", { fixtures: list, solo: $("c-solo").checked });
}

function step(dir) {
  const all = fixtures();
  if (!all.length) return;
  const cur = R.check.fixtures.length === 1 ? R.check.fixtures[0] : null;
  let i = cur === null ? (dir > 0 ? -1 : 0) : all.findIndex((f) => f.number === cur);
  i = (i + dir + all.length) % all.length;
  startCheck([all[i].number]);
}

function renderCheck() {
  const list = R.check.fixtures, on = list.length > 0;
  $("checkbadge").hidden = !on;
  $("c-stop").disabled = !on;
  const now = $("c-num").parentElement;
  now.classList.toggle("live", on);
  if (!on) { $("c-num").textContent = "–"; $("c-name").textContent = tx("Tik op een lamp om hem vol aan te zetten"); return; }
  if (list.length === 1) {
    const f = fixtures().find((x) => x.number === list[0]);
    $("c-num").textContent = list[0];
    $("c-name").textContent = f ? fixName(f) + " · " + f.universe + "." + f.address : "";
  } else {
    $("c-num").textContent = tx`${list.length} lampen`;
    $("c-name").textContent = compact(list);
  }
}

function renderFixtures() {
  const box = $("c-fixtures"); box.replaceChildren();
  const on = new Set(R.check.fixtures);
  for (const f of fixtures()) {
    box.append(el("button", { class: on.has(f.number) ? "on" : null, onclick: () => startCheck([f.number]) },
      el("b", null, String(f.number)), el("span", null, f.label || f.type_name)));
  }
  if (!box.children.length) box.append(el("p", { class: "hint" }, tx("Nog niets gepatcht.")));
}

$("c-prev").onclick = () => step(-1);
$("c-next").onclick = () => step(1);
$("c-stop").onclick = () => { buzz(); cmd("check", { fixtures: [] }); };
$("c-solo").onchange = () => { if (R.check.fixtures.length) cmd("check", { fixtures: R.check.fixtures, solo: $("c-solo").checked }); };

// ---------------- Cues ----------------
function cueByNumber(n) { return R.show && n ? R.show.cues.find((c) => c.number === n) : null; }

function renderPlay() {
  const p = R.play || {};
  const cur = cueByNumber(p.current), next = cueByNumber(p.next);
  $("q-cur").textContent = p.current || "–";
  $("q-curlabel").textContent = cur ? (cur.label || "Cue " + cur.number) : tx("Nog geen cue");
  $("q-next").textContent = next ? next.number + (next.label ? " · " + next.label : "") : tx("Einde van de lijst");
  $("q-prog").style.width = Math.round((p.fading ? p.progress : 1) * 100) + "%";
  $("q-pause").classList.toggle("on", !!p.paused);
  $("q-pause").textContent = p.paused ? tx("Verder") : "Pause";
  $("cuebadge").replaceChildren(p.current ? el("span", null, "Cue ", el("b", null, p.current), cur && cur.label ? " · " + cur.label : "") : tx("Geen cue"));
  if (R.cur !== p.current || R.next !== p.next) { R.cur = p.current; R.next = p.next; renderCues(); }
}

function renderCues() {
  const ul = $("q-list"); ul.replaceChildren();
  const cues = R.show ? R.show.cues : [];
  const p = R.play || {};
  for (const c of cues) {
    const li = el("li", { class: c.number === p.current ? "cur" : c.number === p.next ? "next" : null },
      el("span", { class: "n" }, c.number),
      el("span", null, c.label || ""),
      el("span", { class: "t" }, c.fade_in + "s"));
    li.onclick = () => {
      if (R.access === "view") return;
      if ($("q-lock").checked) { toast(tx("GO is vergrendeld")); return; }
      if (confirmGoto === c.number) { cmd("goto", { number: c.number }); confirmGoto = null; toast(tx`Naar cue ${c.number}`); }
      else { confirmGoto = c.number; toast(tx`Tik nog een keer om naar cue ${c.number} te gaan`); setTimeout(() => { if (confirmGoto === c.number) confirmGoto = null; }, 2500); }
    };
    ul.append(li);
  }
  if (!cues.length) ul.append(el("li", { class: "empty" }, tx("Nog geen cues. Neem ze op bij Toetsen of op de lichttafel.")));
  const cur = ul.querySelector(".cur");
  if (cur) cur.scrollIntoView({ block: "nearest" });
}
let confirmGoto = null;

$("q-go").onclick = () => { buzz(); cmd("go"); };
$("q-back").onclick = () => { if ($("q-lock").checked) return toast(tx("GO is vergrendeld")); buzz(); cmd("back"); };
$("q-pause").onclick = () => { buzz(); cmd("pause"); };
$("q-lock").onchange = () => {
  const lock = $("q-lock").checked;
  $("q-go").disabled = lock; $("q-back").disabled = lock;
  localStorage.setItem("sterklicht-golock", lock ? "1" : "");
};

// ---------------- Start ----------------
$("q-lock").checked = !!localStorage.getItem("sterklicht-golock");
$("q-lock").onchange();
showPage(localStorage.getItem("sterklicht-tabletpagina") || "keys");
renderLine();
// Scherm aan houden waar dat kan (tijdens stellen en de voorstelling).
if (navigator.wakeLock) {
  const wake = () => navigator.wakeLock.request("screen").catch(() => {});
  wake();
  document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") wake(); });
}
connect();
