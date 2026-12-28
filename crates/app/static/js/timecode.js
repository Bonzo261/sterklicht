"use strict";
// Tijdcode op Afspelen, en Beheer › Tijdcode en triggers.

const pad2 = (n) => String(n).padStart(2, "0");

/** "1:30", "0:01:30" of "00:01:30:12" naar uu:mm:ss:bb; null als het niet klopt. */
function parseTimecode(text) {
  const p = text.trim().split(/[:;.,]/);
  if (p.length < 2 || p.length > 4 || p.some((x) => !/^\d{1,2}$/.test(x))) return null;
  if (p.length === 2) p.unshift("0");
  if (p.length === 3) p.push("0");
  const [h, m, s, f] = p.map(Number);
  return h < 24 && m < 60 && s < 60 && f < 30 ? [h, m, s, f].map(pad2).join(":") : null;
}

/** "19:45" of "19:45:30" naar uu:mm:ss; null als het niet klopt. */
function parseClock(text) {
  const p = text.trim().split(/[:.]/);
  if (p.length < 2 || p.length > 3 || p.some((x) => !/^\d{1,2}$/.test(x))) return null;
  const [h, m, s = 0] = p.map(Number);
  return h < 24 && m < 60 && s < 60 ? [h, m, s].map(pad2).join(":") : null;
}

const TC_SOURCES = { intern: tx("eigen klok"), mtc: tx("MIDI-tijdcode"), artnet: tx("Art-Net-tijdcode"), ltc: "LTC" };
const TC_SHOW_KEY = "sterklicht-tijdcode";

function timedCues() {
  return ((S.show && S.show.cues) || []).filter((c) => c.trigger && ["timecode", "clock"].includes(c.trigger.kind));
}

/** Zichtbaar als je hem aanzet, en vanzelf zodra er cues op tijd in de show staan. */
function tcVisible() {
  const v = localStorage.getItem(TC_SHOW_KEY);
  return v ? v === "1" : timedCues().length > 0;
}

/** Staat van de bron in een paar woorden, met of er iets mis is. */
function tcState(t) {
  const src = t.settings.source;
  if (src === "artnet" && t.artnet_error) return [t.artnet_error, true];
  if (src === "ltc") {
    if (t.ltc.error) return [t.ltc.error, true];
    if (!t.ltc.sound) return [tx`${t.seen ? tx("LTC staat stil") : tx("wacht op LTC")}: geen geluid op de ingang`, false];
    if (!t.seen) return [tx("er komt geluid binnen, maar geen LTC"), true];
  }
  if (!t.seen) return [tx`wacht op ${TC_SOURCES[src]}`, false];
  return [TC_SOURCES[src] + (t.running ? tx(" loopt") : tx(" staat stil")), false];
}

function renderTimecode() {
  const t = S.time; if (!t) return;
  const show = tcVisible() || t.recording;
  $("pl-tc").classList.toggle("on", show);
  $("pl-tc").setAttribute("aria-pressed", show ? "true" : "false");
  $("tc-box").hidden = !show;
  if (!show) return;
  const [state, bad] = tcState(t);
  $("tc-box").classList.toggle("running", t.running);
  $("tc-code").textContent = t.code;
  $("tc-state").textContent = state;
  $("tc-state").className = "small " + (bad ? "warn" : "muted");
  $("tc-own").hidden = t.settings.source !== "intern";
  $("tc-run").textContent = t.running ? "Stop" : "Start";
  $("tc-run").classList.toggle("on", t.running);
  $("tc-follow").classList.toggle("on", t.settings.follow);
  $("tc-follow").textContent = t.settings.follow ? tx("Cues volgen: aan") : tx("Cues volgen: uit");
  $("tc-follow").disabled = t.recording;
  $("tc-record").classList.toggle("on", t.recording);
  $("tc-record").textContent = t.recording ? tx("Opnemen stoppen") : tx("Tijden opnemen");
  const next = timedCues().filter((c) => c.trigger.kind === "timecode" && c.trigger.at > t.code)
    .sort((a, b) => (a.trigger.at < b.trigger.at ? -1 : 1))[0];
  $("tc-note").textContent = t.recording
    ? tx("Laat de tijdcode lopen en druk op GO: elke cue krijgt de tijd van dat moment.")
    : !t.settings.follow ? tx("Cues op tijdcode en op een tijdstip starten nu niet.")
    : next ? tx`Hierna: cue ${next.number} op ${next.trigger.at}`
    : tx("Geen cue meer op tijdcode na deze tijd.");
}
on("time", (m) => { S.time = m; renderTimecode(); renderTimeAdmin(); });
on("showdata", renderTimecode);

$("pl-tc").onclick = () => {
  localStorage.setItem(TC_SHOW_KEY, tcVisible() ? "0" : "1");
  renderTimecode();
};
$("tc-run").onclick = () => cmd("tc_run", { on: !S.time.running });
$("tc-begin").onclick = () => cmd("tc_locate", { at: "00:00:00:00" });
$("tc-locate").onclick = async () => {
  const r = await ask(tx("Tijdcode naar"), [{ id: "at", label: tx("Tijd (uren:minuten:seconden:beelden, of 1:30)"), value: S.time.code }], tx("Zetten"));
  if (!r) return;
  const at = parseTimecode(r.at);
  if (at) cmd("tc_locate", { at });
  else message(tx`Geen geldige tijd: ${r.at} (bijv. 00:01:30:00)`, true);
};
$("tc-follow").onclick = () => send({ type: "time_follow", on: !S.time.settings.follow });
$("tc-record").onclick = () => send({ type: "time_record", on: !S.time.recording });

// --- Beheer ----------------------------------------------------------------------
/** Lijst van geluidsingangen; een gekozen ingang die er niet is, blijft staan. */
function fillInputs(sel, inputs, cur) {
  const list = [{ id: "", name: tx("Standaardingang van de computer") }, ...inputs];
  if (!list.some((i) => i.id === cur)) list.push({ id: cur, name: tx`${cur} (niet gevonden)` });
  const key = JSON.stringify(list);
  if (sel.dataset.key !== key) {
    sel.dataset.key = key;
    sel.replaceChildren(...list.map((i) => new Option(i.name, i.id)));
    sel.value = cur;
  }
  if (document.activeElement !== sel) sel.value = cur;
}
function renderTimeAdmin() {
  const t = S.time; if (!t) return;
  const s = t.settings;
  const set = (id, v) => { if (document.activeElement !== $(id)) $(id).value = v; };
  set("ts-source", s.source);
  set("ts-rate", s.rate);
  set("ts-port", s.osc_port);
  set("ts-reply", s.osc_reply_port);
  set("ts-device", s.msc_device);
  $("ts-follow").checked = s.follow;
  $("ts-osc").checked = s.osc;
  $("ts-msc").checked = s.msc;
  $("ts-ltc-row").hidden = s.source !== "ltc";
  fillInputs($("ts-ltc"), t.ltc.inputs, s.ltc_input);
  $("ts-rate-row").hidden = s.source !== "intern";
  for (const id of ["ts-port-row", "ts-reply-row", "ts-osc-paired"]) $(id).hidden = !s.osc;
  $("ts-device-row").hidden = !s.msc;
  const [state, bad] = tcState(t);
  $("ts-state").textContent = tx`Nu: ${t.code}, ${state}.`;
  $("ts-state").classList.toggle("warn", bad);
  const ips = ((admin && admin.addresses) || []).map((a) => new URL(a).hostname).filter((h) => /^[\d.]+$/.test(h));
  $("ts-osc-info").textContent = !s.osc ? "" : t.osc_error ? t.osc_error
    : tx`Stuur naar ${ips.length ? ips.join(tx(" of ")) : tx("deze computer")}, poort ${s.osc_port}. Een nieuw apparaat moet je hier eerst goedkeuren.`;
  $("ts-osc-info").classList.toggle("warn", !!t.osc_error);
  $("ts-last").textContent = t.last ? tx`Laatst ontvangen: ${t.last}` : s.osc || s.msc ? tx("Nog niets ontvangen.") : "";
}
function saveTime() {
  const num = (id, old) => { const n = Number($(id).value); return Number.isInteger(n) && n >= 0 && n < 65536 && $(id).value !== "" ? n : old; };
  const old = S.time.settings;
  const device = num("ts-device", old.msc_device);
  send({ type: "time_settings", settings: {
    follow: $("ts-follow").checked,
    source: $("ts-source").value,
    rate: $("ts-rate").value,
    ltc_input: $("ts-ltc").value,
    osc: $("ts-osc").checked,
    osc_port: num("ts-port", old.osc_port),
    osc_reply_port: num("ts-reply", old.osc_reply_port),
    msc: $("ts-msc").checked,
    msc_device: device > 255 ? 255 : device,
  } });
  // Keurt de lichttafel iets af, dan weer tonen wat er echt staat.
  setTimeout(renderTimeAdmin, 400);
}
for (const id of ["ts-source", "ts-rate", "ts-ltc", "ts-follow", "ts-osc", "ts-port", "ts-reply", "ts-msc", "ts-device"]) $(id).onchange = saveTime;
$("ts-ltc-scan").onclick = () => send({ type: "time_inputs" });
// Na de andere: admin.js bewaart eerst de nieuwe adressen.
on("admin", () => queueMicrotask(renderTimeAdmin));
