// Speelt android/proef/show.json af op het toestel en luistert hier naar de
// Art-Net. Een nagebootst toestel ziet deze computer als 10.0.2.2.
const { execFileSync } = require("child_process");
const dgram = require("dgram");
const fs = require("fs");

const BASE = "http://127.0.0.1:9497";
const out = process.argv[2] || ".";
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const adb = (...a) => execFileSync("adb", a, { maxBuffer: 1 << 26 });
const shot = (name) => fs.writeFileSync(`${out}/${name}.png`, adb("exec-out", "screencap", "-p"));

let packets = [];
const udp = dgram.createSocket("udp4");
udp.on("message", (m) => {
  if (m.length >= 18 + 13 && m.readUInt16LE(8) === 0x5000 && m.readUInt16LE(14) === 0)
    packets.push({ at: performance.now(), dmx: [...m.subarray(18, 18 + 13)] });
});

/** Pakketten per seconde en het grootste gat, gedurende `ms`. */
async function measure(ms) {
  packets = [];
  await wait(ms);
  const gaps = packets.slice(1).map((p, i) => p.at - packets[i].at);
  return { rate: Math.round((packets.length * 1000) / ms), gap: Math.round(Math.max(0, ...gaps)) };
}

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "goed" : "FOUT"}  ${what}${detail === undefined ? "" : "  " + JSON.stringify(detail)}`);
  if (!ok) failed++;
}

async function main() {
  await new Promise((r) => udp.bind(6454, r));
  let alive = false;
  for (let i = 0; i < 60 && !alive; i++) {
    alive = await fetch(BASE + "/sterklicht").then((r) => r.ok, () => false);
    if (!alive) await wait(1000);
  }
  check("de kern draait", alive);
  if (!alive) return;

  const last = {};
  const ws = new WebSocket(BASE.replace("http", "ws") + "/ws");
  ws.onmessage = (e) => { const m = JSON.parse(e.data); last[m.type] = m; };
  await new Promise((r) => { ws.onopen = r; });
  const send = async (m) => { ws.send(JSON.stringify(m)); await wait(500); };
  const cmd = (op, more) => send({ type: "show", cmd: { op, ...more } });
  await wait(4000);
  shot("1-begin");

  await cmd("open_show", { text: fs.readFileSync(__dirname + "/show.json", "utf8") });
  check("de show is open", last.showdata.cues.length === 13, last.showdata.name);
  await send({ type: "network", settings: { ...last.network.settings, artnet_nodes: [{ ip: "10.0.2.2" }] } });
  if (process.argv[3] === "school") return school(cmd, send, last);
  check("eerst gaat er niets naar buiten", (await measure(1500)).rate === 0);
  await send({ type: "phone_light", on: true });
  await cmd("go");
  let m = await measure(5000);
  check("DMX komt aan", m.rate >= 35, m);
  check("cue 1 is rood op 1 en 9", String(packets.at(-1)?.dmx) === "255,0,0,0,0,0,0,0,255,0,0,0,0");
  await wait(1000);
  shot("2-show");

  adb("shell", "input", "keyevent", "KEYCODE_HOME");
  await wait(2000);
  m = await measure(10000);
  check("loopt door op de achtergrond", m.rate >= 35, m);
  adb("shell", "input", "keyevent", "KEYCODE_SLEEP");
  await wait(2000);
  m = await measure(20000);
  check("loopt door met het scherm uit", m.rate >= 35, m);
  adb("shell", "input", "keyevent", "KEYCODE_WAKEUP");
  adb("shell", "wm", "dismiss-keyguard");
  adb("shell", "am", "start", "-n", "nl.sterklicht.telefoon/.MainActivity");

  adb("shell", "svc", "wifi", "disable");
  await wait(4000);
  adb("shell", "svc", "wifi", "enable");
  await wait(20000);
  m = await measure(5000);
  check("gaat verder als wifi terug is", m.rate >= 35, m);

  // Afspelen openen: de knop staat onderaan.
  const size = /(\d+)x(\d+)/.exec(String(adb("shell", "wm", "size")));
  adb("shell", "input", "tap", String(size[1] / 2), String(Math.round(size[2] * 0.9)));
  await wait(3000);
  shot("3-cues");
  adb("shell", "input", "keyevent", "KEYCODE_BACK");
  await wait(1500);
  adb("shell", "cmd", "statusbar", "expand-notifications");
  await wait(2500);
  shot("4-melding");
}

/** Schoolstand: na een echte herstart van het toestel komt hetzelfde licht vanzelf terug. */
async function school(cmd, send, last) {
  await cmd("reset");
  await cmd("command", { text: "1 thru 2 @ 60" });
  await cmd("store_sub", { id: 90, name: "Welkom", merge: false });
  await cmd("clear");
  await cmd("scenes_store", { scenes: { buttons: [{ sub: 90, fade: 0 }], single: true } });
  await send({ type: "school", cmd: { op: "on", pin: "2468" } });
  await send({ type: "school", cmd: { op: "lock" } });
  await cmd("scene_tap", { sub: 90 });
  await wait(2000);
  const look = String(packets.at(-1)?.dmx);
  check("de scène geeft licht", last.phone.school?.locked && /[1-9]/.test(look), look);

  adb("reboot");
  // Eerst moet het echt stil zijn, anders telt het licht van vóór de herstart.
  let silent = false;
  for (let i = 0; i < 20 && !silent; i++) silent = (await measure(3000)).rate === 0;
  check("het toestel gaat uit", silent);
  adb("wait-for-device");
  // De app wordt hier nergens geopend: het licht moet uit zichzelf komen.
  let back = false;
  for (let i = 0; i < 150 && !back; i++) {
    await wait(1000);
    back = packets.length > 0;
  }
  const m = await measure(5000);
  check("na een herstart komt het licht vanzelf terug", m.rate >= 35, m);
  check("met dezelfde scène", String(packets.at(-1)?.dmx) === look, packets.at(-1)?.dmx);
  adb("shell", "am", "start", "-n", "nl.sterklicht.telefoon/.MainActivity");
  await wait(8000);
  shot("5-school");
}

main().catch((e) => { console.error(e); failed++; }).finally(() => process.exit(failed ? 1 : 0));
