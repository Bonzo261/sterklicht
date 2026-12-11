"use strict";
// Gedeelde onderdelen: verbinding, tabbladen, meldingen en het netwerkvenster.

const $ = (id) => document.getElementById(id);
const FULL = 65535;
const S = {
  show: null,      // patch, groepen, presets, cues
  prog: null,      // programmer: selectie en waarden
  play: null,      // afspelen
  output: {},      // uitvoer per armatuur en attribuut
  panel: null,     // BCF2000
  masters: null,   // grandmaster, blackout, submasterfaders
  midi: null,      // andere MIDI-apparaten
};
const handlers = {};
let ws = null, retry = 500, stopped = false;

function on(type, fn) { (handlers[type] = handlers[type] || []).push(fn); }

function el(tag, props, ...children) {
  const e = document.createElement(tag);
  if (props) for (const [k, v] of Object.entries(props)) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "dataset") Object.assign(e.dataset, v);
    else if (v !== undefined && v !== null && v !== false) e.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat()) if (c !== null && c !== undefined && c !== false) e.append(c);
  return e;
}

function pct16(v) { return Math.round((v || 0) / FULL * 100); }
function pctLabel(v) { const p = pct16(v); return p === 0 ? "–" : p === 100 ? "Vol" : p + "%"; }

function message(text, bad) {
  $("message").textContent = text || "";
  $("message").className = bad ? "bad" : "";
}

function send(obj) {
  if (ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(obj));
}

/** Een showcommando sturen. */
function cmd(op, extra) { send({ type: "show", cmd: Object.assign({ op }, extra || {}) }); }

// Waarden tijdens slepen: hooguit één per beeldverversing.
const throttled = new Map();
let throttleScheduled = false;
function cmdThrottled(key, op, extra) {
  throttled.set(key, [op, extra]);
  if (!throttleScheduled) {
    throttleScheduled = true;
    requestAnimationFrame(() => {
      throttleScheduled = false;
      for (const [op2, ex] of throttled.values()) cmd(op2, ex);
      throttled.clear();
    });
  }
}

// --- Schermen en tabbladen -------------------------------------------------
// Elk venster is een "scherm" (1, 2 of 3) met zijn eigen tabbladen. Het nummer
// staat in het adres (?scherm=2) of wordt onthouden in deze browser.
const TAB_NAMES = { play: "Afspelen", prog: "Programmeren", stage: "Toneel", faders: "Faders", patch: "Patch", chan: "Kanalen", out: "Uitvoer" };
let screenNo = Number(new URLSearchParams(location.search).get("scherm")) || Number(localStorage.getItem("sterklicht-scherm")) || 1;
let currentTab = null;

function screenDef() {
  const list = (S.show && S.show.screens) || [];
  return list.find((x) => x.id === screenNo) || list[0] || { id: 1, name: "Scherm", tabs: Object.keys(TAB_NAMES) };
}

function setScreen(n) {
  screenNo = n;
  localStorage.setItem("sterklicht-scherm", String(n));
  const url = new URL(location.href);
  url.searchParams.set("scherm", String(n));
  history.replaceState(null, "", url);
  applyScreen();
}

function applyScreen() {
  const def = screenDef();
  for (const b of document.querySelectorAll("#tabs button")) b.hidden = !def.tabs.includes(b.dataset.tab);
  $("screenbtn").textContent = def.id + " · " + def.name;
  document.title = "Sterklicht · " + def.name;
  const saved = localStorage.getItem("sterklicht-tab-" + screenNo);
  let tab = currentTab || saved;
  if (tab !== "admin" && !def.tabs.includes(tab)) tab = def.tabs.includes(saved) ? saved : def.tabs[0];
  showTab(tab);
}

function showTab(tab) {
  currentTab = tab;
  localStorage.setItem("sterklicht-tab-" + screenNo, tab);
  for (const b of document.querySelectorAll("#tabs button, #adminbtn")) b.classList.toggle("on", b.dataset.tab === tab);
  for (const p of document.querySelectorAll(".page")) p.classList.toggle("active", p.id === "page-" + tab);
  // Op Afspelen staan GO, Back en Pause al groot in beeld; de rest van de onderbalk blijft.
  document.body.classList.toggle("tab-play", tab === "play");
  for (const fn of handlers["tab"] || []) fn(tab);
}
for (const b of document.querySelectorAll("#tabs button, #adminbtn")) b.onclick = () => showTab(b.dataset.tab);

$("screenbtn").onclick = async () => {
  const list = (S.show && S.show.screens) || [];
  const r = await ask("Welk scherm is dit venster?", [
    { text: "Elk scherm toont zijn eigen tabbladen. De indeling pas je aan bij Beheer › Schermen." },
    { id: "n", label: "Scherm", value: String(screenNo), options: list.map((x) => [String(x.id), x.id + " · " + x.name]) },
  ], "Kiezen");
  if (r) setScreen(Number(r.n));
};
// In het programmavenster (Sterklicht-desktop) is er window.__TAURI__.
const DESKTOP = window.__TAURI__ || null;
function desktopWindow() { return DESKTOP && DESKTOP.window.getCurrentWindow(); }

$("fullbtn").onclick = async () => {
  if (DESKTOP) {
    const w = desktopWindow();
    await w.setFullscreen(!(await w.isFullscreen()));
    return;
  }
  if (document.fullscreenElement) document.exitFullscreen();
  else document.documentElement.requestFullscreen().catch(() => message("Volledig scherm lukt hier niet; druk op F11.", true));
};
if (DESKTOP) {
  // Weergavegrootte. De bedienpagina is gemaakt voor 1920×1080; bij een kleiner
  // venster of Windows-schaal (125%, 150%) zoomt Sterklicht uit tot het past.
  // Ctrl + en Ctrl − maken alles groter of kleiner, Ctrl 0 zet het terug.
  const wv = DESKTOP.webview.getCurrentWebview();
  const KEY = "sterklicht-zoom-" + wv.label;
  let zoom = Number(sessionStorage.getItem("sterklicht-zoom-nu")) || 1;
  let extra = Number(localStorage.getItem(KEY)) || 1;
  const fit = (say) => {
    const w = innerWidth * zoom, h = innerHeight * zoom;  // venstermaat bij zoom 1
    const auto = Math.max(0.6, Math.min(1, w / 1600, h / 860));
    const z = Math.round(Math.max(0.4, Math.min(2.5, auto * extra)) * 100) / 100;
    if (Math.abs(z - zoom) > 0.005) {
      zoom = z; sessionStorage.setItem("sterklicht-zoom-nu", String(z));
      wv.setZoom(z).catch((e) => console.error("zoom", e));
    }
    if (say) message("Weergave " + Math.round(zoom * 100) + "% (Ctrl 0 = passend)");
  };
  let fitTimer = 0;
  addEventListener("resize", () => { clearTimeout(fitTimer); fitTimer = setTimeout(() => fit(false), 200); });
  document.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey)) return;
    const k = e.key;
    if (k === "+" || k === "=") extra = Math.min(2, extra * 1.1);
    else if (k === "-" || k === "_") extra = Math.max(0.5, extra / 1.1);
    else if (k === "0") extra = 1;
    else return;
    e.preventDefault();
    localStorage.setItem(KEY, String(extra));
    fit(true);
  });
  fit(false);
  // F11 werkt in het programmavenster niet vanzelf.
  document.addEventListener("keydown", (e) => { if (e.key === "F11") { e.preventDefault(); $("fullbtn").click(); } });
}
applyScreen();

// --- Vraagvenster ----------------------------------------------------------
/** Toont een venster met velden. `fields`: [{id, label, value, type, options}]. Geeft de waarden of null. */
function ask(title, fields, okLabel) {
  return new Promise((resolve) => {
    const dlg = $("askdlg");
    $("asktitle").textContent = title;
    const body = $("askbody"); body.replaceChildren();
    for (const f of fields || []) {
      if (f.text) { body.append(el("p", { class: "muted" }, f.text)); continue; }
      let input;
      if (f.options) {
        input = el("select", { id: "ask-" + f.id });
        for (const [v, l] of f.options) input.append(new Option(l, v));
        input.value = f.value || "";
      } else if (f.type === "checkbox") {
        input = el("input", { type: "checkbox", id: "ask-" + f.id });
        input.checked = !!f.value;
        body.append(el("label", { class: "row" }, input, " " + f.label));
        continue;
      } else {
        input = el("input", { type: f.type || "text", id: "ask-" + f.id, inputmode: f.inputmode });
        input.value = f.value ?? "";
      }
      body.append(el("label", { class: "field" }, f.label, input));
    }
    $("askok").textContent = okLabel || "OK";
    const done = (ok) => {
      dlg.close();
      if (!ok) return resolve(null);
      const out = {};
      for (const f of fields || []) {
        if (!f.id) continue;
        const i = $("ask-" + f.id);
        out[f.id] = f.type === "checkbox" ? i.checked : i.value;
      }
      resolve(out);
    };
    $("askform").onsubmit = (e) => { e.preventDefault(); done(true); };
    $("askcancel").onclick = () => done(false);
    dlg.oncancel = () => done(false);
    dlg.showModal();
    const first = body.querySelector("input,select");
    if (first) first.focus();
  });
}

// --- Status ----------------------------------------------------------------
function renderStatus(outputs) {
  const s = $("status"); s.replaceChildren();
  if (!outputs.length) { s.textContent = "Geen uitgang actief: er gaat geen DMX naar buiten"; return; }
  for (const o of outputs) {
    const text = o.name + (o.ok ? "" : ": " + (o.error || "fout"));
    s.append(el("span", { title: text }, el("span", { class: "dot " + (o.ok ? "ok" : "bad") }), text));
  }
}
on("status", (m) => renderStatus(m.outputs));
on("surface", (m) => {
  S.panel = m;
  $("paneldot").className = "dot " + (m.name ? "ok" : "");
  $("panelname").textContent = m.name ? "BCF2000" : "Geen BCF2000";
  $("panelname").title = m.name || "Sluit een BCF2000 aan via USB";
});
on("error", (m) => message(m.message, true));
on("bye", () => {
  stopped = true;
  document.body.replaceChildren(el("div", { class: "bye" },
    el("img", { src: "/logo.png", alt: "Sterklicht" }),
    el("h2", null, "Sterklicht is afgesloten"),
    el("p", { class: "muted" }, "De show is bewaard. Je kunt dit venster sluiten.")));
});
on("showdata", (m) => { S.show = m; applyScreen(); });
on("masters", (m) => { S.masters = m; });
on("midi", (m) => { S.midi = m; });
on("programmer", (m) => { S.prog = m; });
on("playback", (m) => { S.play = m; });
on("output", (m) => { S.output = m.levels; });

function connect() {
  ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
  ws.onopen = () => { retry = 500; message(""); };
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.type !== "error" && m.type !== "status" && m.type !== "output" && m.type !== "playback" && $("message").className === "bad" && !netWarn()) message("");
    for (const fn of handlers[m.type] || []) fn(m);
  };
  ws.onclose = () => {
    if (stopped) return;
    if (S.tablet !== undefined && S.tablet !== null) {
      // Een tablet: is de koppeling ingetrokken? Dan terug naar Koppelen.
      fetch("/", { cache: "no-store" }).then((r) => { if (r.redirected && /\/koppelen/.test(r.url)) location.replace("/koppelen?terug=" + encodeURIComponent(location.pathname + location.search)); }).catch(() => {});
    }
    message("Verbinding met Sterklicht verbroken. Opnieuw verbinden…", true);
    $("status").textContent = "Niet verbonden";
    setTimeout(connect, retry);
    retry = Math.min(retry * 2, 5000);
  };
}

// --- Netwerk ---------------------------------------------------------------
let netInfo = null, netDirty = false;
const IP = /^(25[0-5]|2[0-4]\d|1?\d?\d)(\.(25[0-5]|2[0-4]\d|1?\d?\d)){3}$/;
function netWarn() { return netInfo && netInfo.warnings.length > 0; }

function showWarnings() {
  const w = netInfo ? netInfo.warnings : [];
  if (w.length) message(w.join(" "), true);
  const box = $("netwarn"); box.replaceChildren();
  for (const t of w) box.append(el("p", { class: "warn" }, t));
}

function fillNetwork() {
  if (!netInfo) return;
  const s = netInfo.settings, sel = $("iface");
  sel.replaceChildren(new Option("Automatisch (het systeem kiest)", ""));
  for (const i of netInfo.interfaces) sel.append(new Option(i.name + " · " + i.ip, i.ip));
  if (s.interface && !netInfo.interfaces.some((i) => i.ip === s.interface)) {
    sel.append(new Option("Niet gevonden: " + s.interface, s.interface));
  }
  sel.value = s.interface || "";
  $("artnet").checked = s.artnet;
  document.querySelector('[name=artmode][value=' + (s.artnet_target ? "node" : "broadcast") + ']').checked = true;
  $("arttarget").value = s.artnet_target || "";
  $("sacn").checked = s.sacn;
  document.querySelector('[name=sacnmode][value=' + (s.sacn_target ? "node" : "multicast") + ']').checked = true;
  $("sacntarget").value = s.sacn_target || "";
  $("neterr").textContent = "";
  netDirty = false;
}

function readNetwork() {
  const node = (mode, input, label) => {
    if (document.querySelector("[name=" + mode + "]:checked").value !== "node") return null;
    const v = $(input).value.trim();
    if (!IP.test(v)) throw new Error("Vul bij " + label + " een geldig IP-adres in, bijvoorbeeld 2.0.0.10.");
    return v;
  };
  return {
    interface: $("iface").value || null,
    artnet: $("artnet").checked,
    artnet_target: $("artnet").checked ? node("artmode", "arttarget", "Art-Net") : null,
    sacn: $("sacn").checked,
    sacn_target: $("sacn").checked ? node("sacnmode", "sacntarget", "sACN") : null,
  };
}

on("network", (m) => { netInfo = m; showWarnings(); if ($("netdlg").open && !netDirty) fillNetwork(); });
$("netform").addEventListener("input", () => { netDirty = true; });
$("arttarget").addEventListener("focus", () => { document.querySelector("[name=artmode][value=node]").checked = true; });
$("sacntarget").addEventListener("focus", () => { document.querySelector("[name=sacnmode][value=node]").checked = true; });
$("netbtn").onclick = () => { netDirty = false; fillNetwork(); $("netdlg").showModal(); send({ type: "getnetwork" }); };
$("netcancel").onclick = () => $("netdlg").close();
$("netsave").onclick = () => {
  try {
    send({ type: "network", settings: readNetwork() });
    netDirty = false;
    $("netdlg").close();
  } catch (e) {
    $("neterr").textContent = e.message;
  }
};
