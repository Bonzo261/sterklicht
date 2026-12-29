"use strict";
// Gedeelde onderdelen: verbinding, tabbladen, meldingen en het netwerkvenster.

const $ = (id) => document.getElementById(id);
const FULL = 65535;
const S = {
  show: null,      // patch, groepen, presets, cues
  prog: null,      // programmer: selectie en waarden
  play: null,      // afspelen
  output: {},      // uitvoer per armatuur en attribuut
  pixels: {},      // kleur per pixel, alleen van lampen met losse pixels
  panel: null,     // BCF2000
  masters: null,   // grandmaster, blackout, submasterfaders
  midi: null,      // andere MIDI-apparaten
  time: null,      // tijdcode en triggers van buitenaf
};
const handlers = {};
let ws = null, retry = 500, stopped = false;
/** Draaiende versie (uit het update-bericht van de server), voor de venstertitel. */
let SL_VERSION = "";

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
function pctLabel(v) { const p = pct16(v); return p === 0 ? "–" : p === 100 ? tx("Vol") : p + "%"; }

function message(text, bad) {
  $("message").textContent = text || "";
  $("message").className = bad ? "bad" : "";
}

/** Het programmavenster meldt waar een bestand staat; een browser laat dat zelf zien. */
window.savedFile = (path) => message(path ? tx`Opgeslagen: ${path}` : tx("Opslaan is niet gelukt."), !path);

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
const TAB_NAMES = { play: tx("Afspelen"), prog: tx("Programmeren"), presets: "Presets", stage: tx("Toneel"), faders: "Faders", patch: "Patch", chan: tx("Kanalen"), out: tx("Uitvoer") };
let screenNo = Number(new URLSearchParams(location.search).get("scherm")) || Number(localStorage.getItem("sterklicht-scherm")) || 1;
let currentTab = null;

function screenDef() {
  const list = (S.show && S.show.screens) || [];
  return list.find((x) => x.id === screenNo) || list[0] || { id: 1, name: tx("Scherm"), tabs: Object.keys(TAB_NAMES) };
}

function setScreen(n) {
  screenNo = n;
  localStorage.setItem("sterklicht-scherm", String(n));
  const url = new URL(location.href);
  url.searchParams.set("scherm", String(n));
  history.replaceState(null, "", url);
  applyScreen();
}

// --- Werkstanden -------------------------------------------------------------
// Scherm 1 heeft drie standen: Opbouwen, Programmeren en Spelen. Elke stand
// toont alleen de tabbladen die je dan nodig hebt (binnen de tabbladen van dit
// scherm). De andere schermen tonen gewoon al hun tabbladen.
const MODES = {
  build: ["patch", "stage", "chan", "out"],
  prog: ["prog", "presets", "stage", "faders", "chan", "out"],
  play: ["play", "faders", "stage"],
};
let mode = localStorage.getItem("sterklicht-stand") || "prog";
if (!MODES[mode]) mode = "prog";

/** Tabbladen die nu zichtbaar zijn: die van het scherm, op scherm 1 gefilterd op de stand. */
function visibleTabs(def) {
  if (screenNo !== 1) return def.tabs;
  const t = def.tabs.filter((x) => MODES[mode].includes(x));
  return t.length ? t : def.tabs;
}

function setMode(m) {
  mode = m;
  localStorage.setItem("sterklicht-stand", m);
  const def = screenDef();
  const tabs = visibleTabs(def);
  const last = localStorage.getItem("sterklicht-tab-stand-" + m);
  currentTab = tabs.includes(last) ? last : tabs[0];
  applyScreen();
}
for (const b of document.querySelectorAll("#modes button")) b.onclick = () => setMode(b.dataset.mode);

function applyScreen() {
  const def = screenDef();
  const shown = visibleTabs(def);
  $("modes").hidden = screenNo !== 1;
  for (const b of document.querySelectorAll("#modes button")) {
    b.classList.toggle("on", b.dataset.mode === mode);
    b.hidden = !def.tabs.some((x) => MODES[b.dataset.mode].includes(x));
  }
  document.body.dataset.mode = screenNo === 1 ? mode : "";
  for (const b of document.querySelectorAll("#tabs button")) b.hidden = !shown.includes(b.dataset.tab);
  $("screenbtn").textContent = def.id + " · " + def.name;
  document.title = "Sterklicht" + (SL_VERSION ? " " + SL_VERSION : "") + " · " + def.name;
  const saved = localStorage.getItem("sterklicht-tab-" + screenNo);
  let tab = currentTab || saved;
  if (tab !== "admin" && !shown.includes(tab)) tab = shown.includes(saved) ? saved : shown[0];
  showTab(tab);
}

function showTab(tab) {
  currentTab = tab;
  localStorage.setItem("sterklicht-tab-" + screenNo, tab);
  if (screenNo === 1 && tab !== "admin") localStorage.setItem("sterklicht-tab-stand-" + mode, tab);
  for (const b of document.querySelectorAll("#tabs button, #adminbtn")) b.classList.toggle("on", b.dataset.tab === tab);
  for (const p of document.querySelectorAll(".page")) p.classList.toggle("active", p.id === "page-" + tab);
  // Op Afspelen staan GO, Back en Pause al groot in beeld; de rest van de onderbalk blijft.
  document.body.classList.toggle("tab-play", tab === "play");
  for (const fn of handlers["tab"] || []) fn(tab);
}
for (const b of document.querySelectorAll("#tabs button, #adminbtn")) b.onclick = () => showTab(b.dataset.tab);

$("screenbtn").onclick = async () => {
  const list = (S.show && S.show.screens) || [];
  const r = await ask(tx("Welk scherm is dit venster?"), [
    { text: tx("Elk scherm toont zijn eigen tabbladen. De indeling pas je aan bij Beheer › Schermen.") },
    { id: "n", label: tx("Scherm"), value: String(screenNo), options: list.map((x) => [String(x.id), x.id + " · " + x.name]) },
  ], tx("Kiezen"));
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
  else document.documentElement.requestFullscreen().catch(() => message(tx("Volledig scherm lukt hier niet; druk op F11."), true));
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
    if (say) message(tx`Weergave ${Math.round(zoom * 100)}% (Ctrl 0 = passend)`);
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

// --- Infostand ----------------------------------------------------------------
// "?" zet de infostand aan: de uitlegteksten verschijnen, en een tik op een
// knop of vak doet dan niets maar toont wat het is. Nog een keer "?" of Esc = uit.
function setHelp(on) {
  document.body.classList.toggle("help-on", on);
  $("helpbtn").classList.toggle("on", on);
  $("helptip").hidden = true;
  if (on) message(tx("Infostand: tik op een knop voor uitleg. Tik op ? of druk Esc om te stoppen."));
  else message("");
}
$("helpbtn").onclick = () => setHelp(!document.body.classList.contains("help-on"));
function helpText(t) {
  const x = t.closest("[title], [aria-label], label, button, h2, th");
  if (!x) return null;
  const head = (x.textContent || "").trim().replace(/\s+/g, " ").slice(0, 60);
  const t1 = x.getAttribute("title") || "";
  const t2 = x.getAttribute("aria-label") || "";
  const body = t1 || (t2 && t2 !== head ? t2 : "");
  return body || head ? { x, head: body ? head : "", body: body || head } : null;
}
document.addEventListener("click", (e) => {
  if (!document.body.classList.contains("help-on")) return;
  if (e.target.closest("#helpbtn, dialog")) return;
  e.preventDefault(); e.stopPropagation();
  const h = helpText(e.target);
  const tip = $("helptip");
  if (!h) { tip.hidden = true; return; }
  tip.replaceChildren(...(h.head ? [el("b", null, h.head)] : []), el("span", null, h.body));
  tip.hidden = false;
  const r = h.x.getBoundingClientRect();
  const w = Math.min(360, innerWidth - 20);
  tip.style.maxWidth = w + "px";
  tip.style.left = Math.max(10, Math.min(innerWidth - w - 10, r.left)) + "px";
  const below = r.bottom + 8, th = tip.offsetHeight;
  tip.style.top = (below + th < innerHeight - 10 ? below : Math.max(10, r.top - th - 8)) + "px";
}, true);
for (const t of ["pointerdown", "input", "change", "wheel"]) {
  document.addEventListener(t, (e) => {
    if (!document.body.classList.contains("help-on") || e.target.closest("#helpbtn, dialog")) return;
    if (t !== "pointerdown") { e.preventDefault(); e.stopPropagation(); return; }
    // Schuiven en encoders niet laten bewegen in de infostand.
    if (e.target.closest("input, .enc, svg, .vslot, .xy")) { e.preventDefault(); e.stopPropagation(); }
  }, { capture: true, passive: false });
}
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && document.body.classList.contains("help-on")) setHelp(false);
});

// --- Vraagvenster ----------------------------------------------------------
/** Toont een venster met velden. `fields`: [{id, label, value, type, options, row}], {text} of {link, label}. Velden met
 * dezelfde `row` staan naast elkaar. Geeft de waarden of null. */
function ask(title, fields, okLabel) {
  return new Promise((resolve) => {
    const dlg = $("askdlg");
    $("asktitle").textContent = title;
    const body = $("askbody"); body.replaceChildren();
    for (const f of fields || []) {
      if (f.text) { body.append(el("p", { class: "muted" }, f.text)); continue; }
      if (f.link) { body.append(el("p", null, el("a", { href: f.link, target: "_blank", rel: "noopener" }, f.label))); continue; }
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
      const lab = el("label", { class: "field" + (f.wide ? " wide" : "") }, f.label, input);
      if (f.row !== undefined) {
        let r = body.querySelector('.fieldrow[data-row="' + f.row + '"]');
        if (!r) { r = el("div", { class: "fieldrow", dataset: { row: f.row } }); body.append(r); }
        r.append(lab);
      } else body.append(lab);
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
  if (!outputs.length) { s.textContent = tx("Geen uitgang actief: er gaat geen DMX naar buiten"); return; }
  // Meerdere Art-Net-nodes samen in één bolletje; een node met een fout staat apart.
  const nodes = outputs.filter((o) => o.name.startsWith("Art-Net ") && (o.ok || o.standby));
  const shown = nodes.length < 2 ? outputs : outputs.filter((o) => !nodes.includes(o) || o === nodes[0]);
  for (const o of shown) {
    if (o === nodes[0] && nodes.length > 1) {
      s.append(el("span", { title: nodes.map((n) => n.name).join("\n") + (o.standby ? tx(" (stuurt nu niet)") : "") },
        el("span", { class: "dot " + (o.standby ? "" : "ok") }), tx`Art-Net: ${nodes.length} nodes`));
      continue;
    }
    // Als reserve stuurt een netwerkuitgang niet: geen groen bolletje.
    const text = o.name + (o.standby ? tx(" (stuurt nu niet)") : o.ok ? "" : ": " + (o.error || tx("fout")));
    s.append(el("span", { title: text }, el("span", { class: "dot " + (o.standby ? "" : o.ok ? "ok" : "bad") }), text));
  }
}
on("status", (m) => renderStatus(m.outputs));
on("surface", (m) => {
  S.panel = m;
  $("paneldot").className = "dot " + (m.name ? (m.foreign ? "warn" : "ok") : "");
  $("panelname").textContent = m.name ? "BCF2000" : tx("Geen BCF2000");
  $("panelname").title = !m.name ? tx("Sluit een BCF2000 aan via USB")
    : m.foreign ? tx("De BCF2000 staat op een andere preset. Zie Beheer > Bediening > BCF2000.") : m.name;
});
// Een foutmelding blijft minstens 4 seconden staan, ook als er intussen licht verandert.
let errorUntil = 0;
on("error", (m) => { errorUntil = performance.now() + 4000; message(m.message, true); });
on("bye", () => {
  stopped = true;
  document.body.replaceChildren(el("div", { class: "bye" },
    el("img", { src: "/logo.png", alt: "Sterklicht" }),
    el("h2", null, tx("Sterklicht is afgesloten")),
    el("p", { class: "muted" }, tx("De show is bewaard. Je kunt dit venster sluiten."))));
});
on("showdata", (m) => { S.show = m; applyScreen(); });
on("masters", (m) => { S.masters = m; });
on("midi", (m) => { S.midi = m; });
on("programmer", (m) => { S.prog = m; });
on("playback", (m) => { S.play = m; });
on("output", (m) => {
  if (!m.preview) { S.live = m.levels; S.livePixels = m.pixels || {}; }
  S.output = S.preview ? S.preview.levels : m.levels;
  S.pixels = (S.preview ? S.preview.pixels : m.pixels) || {};
});

// --- Preview en Blind ----------------------------------------------------------
// Preview: dit scherm toont de stand van een cue in plaats van het toneel
// (tegels, lijst, encoders en Live licht). Alleen op dit scherm.
S.preview = null;
let previewCue = null;
function startPreview(cue) {
  previewCue = cue ? String(cue) : null;
  if (!previewCue) {
    S.preview = null; renderPreviewBadge();
    // Terug naar het toneel zoals het nu is.
    if (S.live) for (const fn of handlers["output"] || []) fn({ type: "output", levels: S.live, pixels: S.livePixels });
    return;
  }
  send({ type: "preview", cue: previewCue });
}
function renderPreviewBadge() {
  const b = $("previewbadge");
  b.hidden = !previewCue;
  b.textContent = previewCue ? "Preview cue " + previewCue + " ✕" : "";
  document.body.classList.toggle("preview-on", !!previewCue);
}
on("preview", (m) => {
  if (m.cue !== previewCue) return;
  S.preview = m; S.output = m.levels; S.pixels = m.pixels || {}; renderPreviewBadge();
  for (const fn of handlers["output"] || []) fn({ type: "output", levels: m.levels, pixels: m.pixels, preview: true });
});
$("previewbadge").onclick = () => startPreview(null);
// Een cue of de programmer verandert: de preview opnieuw ophalen.
let previewTimer = null;
function refreshPreview() {
  if (!previewCue || previewTimer) return;
  previewTimer = setTimeout(() => { previewTimer = null; if (previewCue) send({ type: "preview", cue: previewCue }); }, 150);
}
on("showdata", (m) => { if (previewCue && !m.cues.some((c) => c.number === previewCue)) startPreview(null); else refreshPreview(); });
on("programmer", (m) => {
  $("blindbadge").hidden = !m.blind;
  document.body.classList.toggle("blind-on", !!m.blind);
  if (m.blind) refreshPreview();
});
$("blindbadge").onclick = () => cmd("blind", { on: false });

function connect() {
  ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
  ws.onopen = () => { retry = 500; message(""); };
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.type !== "error" && m.type !== "status" && m.type !== "output" && m.type !== "playback" && m.type !== "macros" && $("message").className === "bad" && performance.now() > errorUntil && !netWarn()) message("");
    for (const fn of handlers[m.type] || []) fn(m);
  };
  ws.onclose = () => {
    if (stopped) return;
    if (S.tablet !== undefined && S.tablet !== null) {
      // Een tablet: is de koppeling ingetrokken? Dan terug naar Koppelen.
      fetch("/", { cache: "no-store" }).then((r) => { if (r.redirected && /\/koppelen/.test(r.url)) location.replace("/koppelen?terug=" + encodeURIComponent(location.pathname + location.search)); }).catch(() => {});
    }
    message(tx("Verbinding met Sterklicht verbroken. Opnieuw verbinden…"), true);
    $("status").textContent = tx("Niet verbonden");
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
  sel.replaceChildren(new Option(tx("Automatisch (het systeem kiest)"), ""));
  for (const i of netInfo.interfaces) sel.append(new Option(i.name + " · " + i.ip, i.ip));
  if (s.interface && !netInfo.interfaces.some((i) => i.ip === s.interface)) {
    sel.append(new Option(tx`Niet gevonden: ${s.interface}`, s.interface));
  }
  sel.value = s.interface || "";
  const count = $("universecount"); count.replaceChildren();
  for (let n = 1; n <= Math.max(16, s.universes); n++) count.append(new Option(String(n)));
  count.value = String(s.universes);
  $("artnet").checked = s.artnet;
  document.querySelector('[name=artmode][value=' + (s.artnet_nodes.length ? "node" : "broadcast") + ']').checked = true;
  artRows = s.artnet_nodes.map((n) => ({ ip: n.ip, universes: listText(n.universes) }));
  artFinding = false;
  $("artfind").disabled = false;
  $("artinfo").textContent = "";
  renderArt();
  $("sacn").checked = s.sacn;
  document.querySelector('[name=sacnmode][value=' + (s.sacn_target ? "node" : "multicast") + ']').checked = true;
  $("sacntarget").value = s.sacn_target || "";
  usbRows = (s.usb || []).map((u) => ({ ...u }));
  renderUsb();
  $("neterr").textContent = "";
  netDirty = false;
}

// --- Art-Net rechtstreeks naar nodes -----------------------------------------------
let artRows = [], artFinding = false;

/// [1, 3, 4, 5] wordt "1, 3-5".
function listText(list) {
  const out = [], s = [...list].sort((a, b) => a - b);
  for (let i = 0; i < s.length; i++) {
    const from = s[i];
    while (s[i + 1] === s[i] + 1) i++;
    out.push(s[i] > from ? from + "-" + s[i] : String(from));
  }
  return out.join(", ");
}
/// "1, 3-5" wordt [1, 3, 4, 5]; null als het niet te lezen is.
function readList(text) {
  const out = new Set();
  for (const part of text.split(/[,;]/).map((p) => p.trim()).filter(Boolean)) {
    const m = /^(\d+)(?:\s*[-–]\s*(\d+))?$/.exec(part);
    if (!m) return null;
    const a = Number(m[1]), b = Number(m[2] || a);
    if (a < 1 || b < a || b > 999) return null;
    for (let u = a; u <= b; u++) out.add(u);
  }
  return [...out].sort((a, b) => a - b);
}
function artMode() { return document.querySelector("[name=artmode]:checked").value; }

function renderArt() {
  const box = $("artlist"); box.replaceChildren();
  $("artbox").hidden = artMode() !== "node";
  if (!artRows.length) artRows.push({ ip: "", universes: "" });
  for (const r of artRows) {
    const ip = el("input", { type: "text", inputmode: "decimal", placeholder: "2.0.0.10", value: r.ip, "aria-label": tx("IP-adres Art-Net-node") });
    const uni = el("input", { type: "text", value: r.universes, placeholder: tx("alle universes"), "aria-label": tx("Universes voor deze node") });
    ip.oninput = () => { r.ip = ip.value; };
    uni.oninput = () => { r.universes = uni.value; };
    box.append(el("div", { class: "artrow" }, ip, uni,
      el("button", { type: "button", class: "small", title: tx("Node weghalen"), onclick: () => { artRows = artRows.filter((x) => x !== r); netDirty = true; renderArt(); } }, tx("Weg"))));
  }
}
$("artadd").onclick = () => {
  artRows.push({ ip: "", universes: "" }); netDirty = true; renderArt();
  $("artlist").lastElementChild.querySelector("input").focus();
};
$("artfind").onclick = () => { artFinding = true; send({ type: "artnet_discover" }); };
on("artnet_nodes", (m) => {
  if (!artFinding || !$("netdlg").open) return;
  $("artfind").disabled = m.searching;
  if (m.searching) { $("artinfo").textContent = tx("Zoeken…", "bezig"); return; }
  artFinding = false;
  if (m.error) { $("artinfo").textContent = m.error; return; }
  // Een node met meer dan 4 poorten meldt zich een paar keer met hetzelfde adres.
  const found = [...new Set(m.nodes.filter((n) => n.ports.some((p) => p.output)).map((n) => n.ip))];
  const added = found.filter((ip) => !artRows.some((r) => r.ip.trim() === ip));
  if (added.length) {
    artRows = artRows.filter((r) => r.ip.trim()).concat(added.map((ip) => ({ ip, universes: "" })));
    netDirty = true;
    renderArt();
  }
  $("artinfo").textContent = !found.length ? tx("Geen nodes gevonden. Vul het IP-adres zelf in.")
    : added.length ? tx`Toegevoegd: ${added.join(", ")}` : tx("Alle gevonden nodes staan al in de lijst.");
});

function readArtNodes() {
  const rows = artRows.filter((r) => r.ip.trim() || r.universes.trim());
  if (!rows.length) throw new Error(tx("Vul bij Art-Net minstens één node in, of kies Broadcast."));
  const seen = new Set();
  return rows.map((r) => {
    const ip = r.ip.trim(), universes = readList(r.universes);
    if (!IP.test(ip)) throw new Error(tx`Vul bij ${"Art-Net"} een geldig IP-adres in, bijvoorbeeld 2.0.0.10.`);
    if (seen.has(ip)) throw new Error(tx`Node ${ip} staat er twee keer in.`);
    if (!universes) throw new Error(tx`Universes bij node ${ip}: vul nummers in zoals 1, 3-5, of laat het leeg voor alles.`);
    seen.add(ip);
    return { ip, universes };
  });
}

/// Universes met lampen die met deze instellingen nergens heen gaan.
function missedUniverses(s) {
  if (!s.artnet || s.sacn || !s.artnet_nodes.length || s.artnet_nodes.some((n) => !n.universes.length)) return [];
  const sent = new Set([...s.artnet_nodes.flatMap((n) => n.universes), ...(s.usb || []).map((u) => u.universe)]);
  return [...new Set((S.show ? S.show.fixtures : []).map((f) => f.universe))].filter((u) => !sent.has(u)).sort((a, b) => a - b);
}

// --- USB-DMX-adapters ------------------------------------------------------------
const USB_KINDS = [["udmx", "uDMX"], ["pro", "DMX USB Pro"], ["open", "Open DMX / FTDI"], ["mdmx", "NX-DMX / M-DMX"], ["umx2", "SandBox UMX2"]];
let usbRows = [];

function usbPorts() { return netInfo ? netInfo.usb_ports || [] : []; }

function renderUsb() {
  const box = $("usblist"), ports = usbPorts();
  box.replaceChildren();
  usbRows.forEach((r, i) => {
    const port = el("select", { "aria-label": "Adapter" });
    for (const p of ports) port.append(new Option(p.description + " (" + p.port + ")", p.port));
    if (!ports.some((p) => p.port === r.port)) port.append(new Option(tx`${r.port.startsWith("udmx") ? "uDMX" : r.port.startsWith("mdmx") ? "NX-DMX " + r.port.replace(/^mdmx(#\d+)?:/, "DMX ") : r.port.startsWith("umx2") ? "UMX2 " + r.port.replace(/^umx2(#\d+)?:/, "DMX ") : r.port} (niet aangesloten)`, r.port));
    port.value = r.port;
    const kind = el("select", { "aria-label": tx("Soort adapter") });
    for (const [k, label] of USB_KINDS) kind.append(new Option(label, k));
    kind.value = r.kind;
    const uni = el("input", { type: "number", min: 1, max: 999, value: r.universe, "aria-label": "Universe", title: tx("Universe die uit deze adapter komt") });
    port.onchange = () => {
      r.port = port.value;
      const found = ports.find((p) => p.port === r.port);
      if (found && found.guess) { r.kind = found.guess; kind.value = r.kind; }
      renderUsb();
    };
    kind.onchange = () => { r.kind = kind.value; };
    uni.oninput = () => { r.universe = parseInt(uni.value, 10) || 0; };
    const row = el("div", { class: "usbrow" }, port, kind,
      el("label", { class: "row small" }, "U ", uni),
      el("button", { type: "button", class: "small", title: tx("Adapter weghalen"), onclick: () => { usbRows.splice(i, 1); netDirty = true; renderUsb(); } }, tx("Weg")));
    const found = ports.find((p) => p.port === r.port);
    if (found && found.problem) row.append(el("p", { class: "warn" }, found.problem));
    box.append(row);
  });
  const free = ports.filter((p) => !usbRows.some((r) => r.port === p.port));
  $("usbnone").textContent = ports.length === 0
    ? tx("Geen USB-DMX-adapter gevonden. Sluit hem aan en klik op Opnieuw zoeken.")
    : usbRows.length === 0 ? tx`Gevonden: ${ports.map((p) => p.description).join(", ")}. Klik op Adapter toevoegen.` : "";
  $("umx2-fw").hidden = !ports.some((p) => p.guess === "umx2") && !usbRows.some((r) => r.kind === "umx2");
  $("usbadd").disabled = ports.length > 0 && free.length === 0;
}

$("usbadd").onclick = () => {
  const p = usbPorts().find((p) => !usbRows.some((r) => r.port === p.port));
  const used = usbRows.map((r) => r.universe);
  let universe = 1;
  while (used.includes(universe)) universe++;
  usbRows.push({ port: p ? p.port : "udmx", kind: (p && p.guess) || "udmx", universe });
  netDirty = true;
  renderUsb();
};
$("usbfind").onclick = () => { usbFinding = true; send({ type: "getnetwork" }); };
let usbFinding = false;
// Firmware voor de UMX2: Sterklicht bewaart het bestand en laadt het zelf in het kastje.
$("umx2-file").onchange = async (e) => {
  const f = e.target.files[0]; e.target.value = "";
  if (!f) return;
  const status = $("umx2-status");
  try {
    if (f.size > 65536) throw new Error(tx("dit lijkt niet op sbumx2.bix uit de SandNet-installatie"));
    usbFinding = true;
    const r = await fetch("/umx2-firmware", { method: "POST", body: f });
    if (!r.ok) throw new Error(await r.text());
    status.className = "small"; status.textContent = tx("Firmware bewaard. De UMX2 start nu vanzelf.");
  } catch (err) { status.className = "warn"; status.textContent = tx`Firmware niet bewaard: ${err.message}`; }
};

function readNetwork() {
  const node = (mode, input, label) => {
    if (document.querySelector("[name=" + mode + "]:checked").value !== "node") return null;
    const v = $(input).value.trim();
    if (!IP.test(v)) throw new Error(tx`Vul bij ${label} een geldig IP-adres in, bijvoorbeeld 2.0.0.10.`);
    return v;
  };
  const universes = Number($("universecount").value);
  const highest = Math.max(0, ...(S.show ? S.show.fixtures : []).map((f) => f.universe));
  if (universes < highest) throw new Error(tx`Er zitten lampen op universe ${highest}. Haal die eerst weg of geef ze een ander adres.`);
  return {
    universes,
    interface: $("iface").value || null,
    artnet: $("artnet").checked,
    artnet_nodes: $("artnet").checked && artMode() === "node" ? readArtNodes() : [],
    sacn: $("sacn").checked,
    sacn_target: $("sacn").checked ? node("sacnmode", "sacntarget", "sACN") : null,
    usb: usbRows.map((r) => {
      if (!(r.universe >= 1 && r.universe <= 999)) throw new Error(tx("Vul bij elke USB-DMX-adapter een universe in (1 of hoger)."));
      return { port: r.port, kind: r.kind, universe: r.universe };
    }),
  };
}

on("network", (m) => {
  netInfo = m; showWarnings();
  if (!$("netdlg").open) return;
  if (!netDirty) fillNetwork();
  else if (usbFinding) renderUsb();
  usbFinding = false;
});
$("netform").addEventListener("input", () => { netDirty = true; });
for (const r of document.querySelectorAll("[name=artmode]")) r.addEventListener("change", renderArt);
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

// --- Bovenbalk passend houden --------------------------------------------------
// Er komen soms knoppen bij (programmer, rook, Blind). Past het dan niet meer,
// dan wordt de balk krapper, en als het moet twee regels hoog.
{
  const bar = document.querySelector("header");
  const fit = () => {
    for (let step = 0; step <= 3; step++) {
      bar.dataset.fit = step;
      if (bar.scrollWidth <= bar.clientWidth) return;
    }
  };
  const watch = new ResizeObserver(fit);
  watch.observe(bar);
  for (const e of bar.children) watch.observe(e);
}
