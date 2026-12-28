"use strict";
// Beginscherm van de telefoon-app: show openen, licht aanzetten en nodes kiezen.
// Afspelen zelf gaat op de schermen Cues en Scènes van de tablet (/tablet).

const $ = (id) => document.getElementById(id);
const P = { ws: null, retry: 500, show: null, phone: null, net: null, status: [], found: [] };

function el(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v) e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...kids);
  return e;
}

let toastTimer = null;
function toast(text, bad) {
  const t = $("toast");
  t.textContent = text; t.className = "toast" + (bad ? " bad" : ""); t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, bad ? 5000 : 2500);
}

function send(obj) {
  if (P.ws && P.ws.readyState === 1) P.ws.send(JSON.stringify(obj));
}

function connect() {
  P.ws = new WebSocket("ws://" + location.host + "/ws");
  P.ws.onopen = () => { P.retry = 500; $("dot").classList.add("ok"); };
  P.ws.onmessage = (e) => { const m = JSON.parse(e.data); if (HANDLERS[m.type]) HANDLERS[m.type](m); };
  P.ws.onclose = () => {
    $("dot").classList.remove("ok");
    setTimeout(connect, P.retry);
    P.retry = Math.min(P.retry * 2, 5000);
  };
}

const HANDLERS = {
  hello: (m) => langCheck(m.lang),
  language: (m) => langCheck(m.lang),
  showdata: (m) => { P.show = m; renderShow(); },
  phone: (m) => { P.phone = m; renderLight(); renderPc(); renderSchool(); },
  network: (m) => { P.net = m; renderNodes(); renderLight(); },
  status: (m) => { P.status = m.outputs; renderLight(); },
  artnet_nodes: (m) => {
    $("n-find").disabled = m.searching;
    $("n-info").textContent = m.searching ? tx("Zoeken…", "bezig") : m.error || (m.nodes.length ? "" : tx("Geen nodes gevonden. Staan ze aan, en zit de telefoon op hetzelfde netwerk?"));
    if (!m.searching) { P.found = m.nodes; renderNodes(); }
  },
  error: (m) => { if (document.body.classList.contains("locked")) lockError(m.message); else toast(m.message, true); },
};

// ---------------- Show ----------------
function renderShow() {
  const s = P.show;
  $("s-name").textContent = s.name || "Show";
  const cues = s.cues.length, lamps = s.fixtures.length, scenes = s.scenes.buttons.length;
  $("s-info").textContent = scenes ? tx`${lamps} lampen, ${cues} cues, ${scenes} scèneknoppen` : cues || lamps ? tx`${lamps} lampen, ${cues} cues` : tx("Deze show is nog leeg. Open een bestand of haal je show van de pc.");
  $("play").disabled = !cues && !scenes;
}

/** Een andere show terwijl het licht aan staat: dan verspringt het toneel. */
function mayReplace() {
  return !(P.phone && P.phone.sending) || confirm(tx("Deze telefoon stuurt nu je lampen aan. Een andere show openen verandert meteen het licht. Doorgaan?"));
}

$("s-file").onclick = () => { if (mayReplace()) $("file").click(); };
$("file").onchange = async () => {
  const f = $("file").files[0];
  $("file").value = "";
  if (!f) return;
  try { send({ type: "show", cmd: { op: "open_show", text: await f.text() } }); }
  catch (e) { toast(tx("Dit bestand kan niet worden gelezen."), true); }
};

// ---------------- Van de pc ----------------
let polling = null;

async function ask(url, body) {
  const r = await fetch(url, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

function pcError(e) {
  $("pc-error").hidden = !e;
  $("pc-error").textContent = e ? e.message : "";
}

function pcShow(part) {
  for (const p of ["ask", "wait", "linked"]) $("pc-" + p).hidden = p !== part;
}

function renderPc() {
  if (polling) return;
  const pc = P.phone && P.phone.pc;
  if (pc) { $("pc-name").textContent = tx`Gekoppeld met ${pc}`; pcShow("linked"); }
  else pcShow("ask");
}

$("s-pc").onclick = () => {
  const open = $("pc").hidden;
  $("pc").hidden = !open;
  if (!open) return;
  pcError(null);
  renderPc();
  $("pc").scrollIntoView({ behavior: "smooth", block: "nearest" });
  if (!P.phone || !P.phone.pc) searchPc();
};

async function searchPc() {
  $("pc-search").textContent = tx("Zoeken naar de pc…");
  $("pc-found").replaceChildren();
  let list = [];
  try { list = await ask("/telefoon/zoeken"); } catch (e) { /* dan met de hand */ }
  $("pc-search").textContent = list.length ? "" : tx("Geen pc gevonden. Vul het adres in dat op de pc bij Beheer › Tablet staat.");
  $("pc-found").replaceChildren(...list.map((a) => el("button", { type: "button", onclick: () => pair(a) }, el("span", null, "Sterklicht"), el("span", null, a))));
}

/** Het model van de telefoon staat in wat de browser over zichzelf zegt. */
function phoneName() {
  const m = /Android [^;)]*; ([^;)]+?)(?: Build|\)|;)/.exec(navigator.userAgent);
  return m && m[1].length > 1 ? m[1] : tx("Telefoon");
}

async function pair(address) {
  pcError(null);
  $("pc-go").disabled = true;
  try {
    const r = await ask("/telefoon/koppelen", { address, name: phoneName() });
    $("pc-code").textContent = r.code;
    pcShow("wait");
    polling = r.id;
    poll(r.address, r.id);
  } catch (e) { pcError(e); }
  finally { $("pc-go").disabled = false; }
}

async function poll(address, id) {
  if (polling !== id) return;
  let state = "waiting";
  try { state = (await ask(`/telefoon/koppelen?address=${encodeURIComponent(address)}&id=${encodeURIComponent(id)}`)).state; }
  catch (e) { /* even geen verbinding: blijf proberen */ }
  if (state === "waiting") { setTimeout(() => poll(address, id), 1500); return; }
  polling = null;
  renderPc();
  if (state === "approved") fetchShow();
  else pcError(new Error(state === "denied" ? tx("De pc heeft deze telefoon geweigerd.") : tx("Het verzoek is verlopen.")));
}

async function fetchShow() {
  if (!mayReplace()) return;
  pcError(null);
  $("pc-fetch").disabled = true;
  try {
    const r = await ask("/telefoon/ophalen", {});
    toast(tx`"${r.name}" staat nu op de telefoon.`);
    $("pc").hidden = true;
  } catch (e) { pcError(e); }
  finally { $("pc-fetch").disabled = false; }
}

$("pc-go").onclick = () => pair($("pc-address").value);
$("pc-fetch").onclick = fetchShow;
$("pc-other").onclick = () => { pcError(null); pcShow("ask"); searchPc(); };

// ---------------- Licht ----------------
function renderLight() {
  if (!P.phone) return;
  const on = P.phone.sending;
  $("light").textContent = on ? tx("Stuurt je lampen aan · stoppen") : tx("Lampen aansturen");
  $("light").classList.toggle("on", on);
  $("light-info").textContent = on ? tx("Stop je, dan blijven veel nodes de laatste stand vasthouden. Wil je donker, speel dan eerst een cue met alles uit.") : tx("Deze telefoon stuurt nog niets. Zet eerst op de pc Sterklicht uit: samen sturen geeft geflikker.");
  const bad = on ? P.status.filter((s) => !s.ok) : [];
  const text = [...bad.map((s) => s.name + ": " + (s.error || tx("geen verbinding"))), ...((P.net && P.net.warnings) || [])].join("\n");
  $("light-error").hidden = !text;
  $("light-error").textContent = text;
}
$("light").onclick = () => send({ type: "phone_light", on: !P.phone.sending });

// ---------------- Nodes ----------------
/** Bewaart de nodes; de rest van de netwerkinstellingen blijft. */
function setNodes(list) {
  send({ type: "network", settings: Object.assign({}, P.net.settings, { artnet_nodes: list }) });
}

function renderNodes() {
  if (!P.net) return;
  const used = P.net.settings.artnet_nodes;
  const names = new Map(P.found.map((n) => [n.ip, n.short_name || n.long_name || "Node"]));
  for (const n of used) if (!names.has(n.ip)) names.set(n.ip, "Node");
  const rows = [el("button", { type: "button", class: used.length ? "" : "on", onclick: () => setNodes([]) },
    el("span", null, tx("Het hele netwerk")), el("span", null, "broadcast"))];
  for (const [ip, name] of names) {
    const on = used.some((n) => n.ip === ip);
    rows.push(el("button", { type: "button", class: on ? "on" : "", "data-ip": ip, onclick: () => setNodes(on ? used.filter((n) => n.ip !== ip) : [...used, { ip, universes: [] }]) },
      el("span", null, name), el("span", null, ip)));
  }
  $("nodes").replaceChildren(...rows);
}

$("n-find").onclick = () => send({ type: "artnet_discover" });
$("n-add").onclick = () => {
  const ip = $("n-address").value.trim().replace(/,/g, ".");
  const ok = /^\d{1,3}(\.\d{1,3}){3}$/.test(ip) && ip.split(".").every((x) => Number(x) < 256);
  if (!ok) { toast(tx("Dat is geen IP-adres, zoals 10.0.0.97."), true); return; }
  $("n-address").value = "";
  if (!P.net.settings.artnet_nodes.some((n) => n.ip === ip)) setNodes([...P.net.settings.artnet_nodes, { ip, universes: [] }]);
};

// ---------------- Schoolstand ----------------
let pin = "";
let schoolKey = "";
const inApp = /SterklichtApp/.test(navigator.userAgent);

/** De app zelf laten kijken of de schoolstand veranderd is (`/app/…` vangt hij af). */
function tellApp(what) { if (inApp) location.href = "/app/" + what; }

function renderSchool() {
  const s = P.phone.school;
  document.body.classList.toggle("locked", !!s && s.locked);
  if (s && !s.locked && location.search) history.replaceState(null, "", "/telefoon");
  $("sch-state").hidden = $("sch-more").hidden = !s;
  $("sch-on").textContent = s ? tx("Pincode wijzigen") : tx("Aanzetten");
  $("play").textContent = !s ? tx("Afspelen") : s.locked ? tx("Terug naar de knoppen") : tx("Naar de knoppen");
  $("sch-home").classList.toggle("on", !!s && s.home);
  $("sch-home").lastElementChild.textContent = s && s.home ? tx("Aan", "scène") : tx("Uit", "scène");
  const key = s ? "aan" + s.home : "uit";
  if (schoolKey && key !== schoolKey) tellApp(s && s.home ? "startscherm" : "school");
  schoolKey = key;
}

$("sch-on").onclick = () => {
  const p = $("sch-pin").value.trim();
  if (!/^\d{4,8}$/.test(p)) { toast(tx("Kies een pincode van 4 tot 8 cijfers."), true); return; }
  const change = !!P.phone.school;
  $("sch-pin").value = "";
  send({ type: "school", cmd: { op: "on", pin: p } });
  if (change) toast(tx("De pincode is gewijzigd."));
};
$("sch-off").onclick = () => send({ type: "school", cmd: { op: "off" } });
$("sch-home").onclick = () => send({ type: "school", cmd: { op: "home", on: !P.phone.school.home } });

function lockError(text) { $("lock-error").textContent = text || ""; }
function lockKey(k) {
  lockError("");
  if (k === "ok") { if (pin) send({ type: "school", cmd: { op: "unlock", pin } }); pin = ""; }
  else if (k === "back") pin = pin.slice(0, -1);
  else if (pin.length < 8) pin += k;
  $("lock-dots").textContent = "●".repeat(pin.length);
}
$("lock-pad").append(...["1", "2", "3", "4", "5", "6", "7", "8", "9", "back", "0", "ok"].map((k) =>
  el("button", { type: "button", class: k === "ok" ? "primary" : "", "aria-label": k === "back" ? tx("Wissen", "pincode") : "", onclick: () => lockKey(k) }, k === "back" ? "⌫" : k === "ok" ? "OK" : k)));

// Vergeet iemand terug te gaan, dan gaat dit scherm vanzelf weer op slot.
let idle = null;
function stayOpen() {
  clearTimeout(idle);
  idle = setTimeout(() => { if (P.phone && P.phone.school) location.replace("/tablet"); }, 5 * 60 * 1000);
}
addEventListener("pointerdown", stayOpen);
addEventListener("input", stayOpen);
stayOpen();

$("play").onclick = () => { location.href = "/tablet"; };
connect();
