"use strict";
// Rook en haze: noodstop en melding in de kop, knoppen op Afspelen, rook in een cue.

const sec = (t) => String(Math.round(t * 10) / 10).replace(".", DEC) + " s";
const numIn = (v) => Number(String(v).replace(",", "."));

function renderSmoke() {
  const s = S.smoke; if (!s) return;
  const has = s.machines > 0;
  const stop = $("smokestop");
  stop.hidden = !has;
  stop.classList.toggle("active", s.stop);
  stop.textContent = s.stop ? tx("Noodstop rook: loslaten") : tx("Rook uit");
  stop.title = s.stop ? tx("Alle rook en haze staan op 0. Tik om de noodstop los te laten.") : tx("Noodstop: alle rook en haze direct op 0");
  const on = $("smokeon");
  on.hidden = !has || !s.on;
  on.textContent = s.burst_left ? tx`Rook · ${sec(s.burst_left)}` : s.hold ? tx("Rook") : s.timer_on ? tx("Haze-timer") : tx("Rook/haze aan");
  $("smoke-card").hidden = !has;
  if (!has) return;
  const st = s.settings;
  $("sm-burst").textContent = tx`Stoot ${Math.round(st.burst.level)}% · ${sec(st.burst.seconds)}`;
  $("sm-burst").disabled = s.stop;
  $("sm-hold").disabled = s.stop;
  $("sm-hold").classList.toggle("active", s.hold);
  const t = $("sm-timer");
  t.disabled = s.stop && !s.timer;
  t.classList.toggle("active", !!s.timer);
  t.textContent = s.timer
    ? tx`Haze-timer uit (${Math.round(s.timer.level)}%, ${sec(s.timer.on)} / ${sec(s.timer.every)})`
    : tx`Haze-timer aan (${Math.round(st.timer.level)}%, ${sec(st.timer.on)} / ${sec(st.timer.every)})`;
  const notes = [];
  if (s.stop) notes.push(tx("Noodstop staat aan: er gaat geen rook uit."));
  if (s.note) notes.push(s.note);
  notes.push(tx`Grandmaster en blackout raken de rook niet. Rook gaat vanzelf uit na ${Math.round(st.max_on)} s.`);
  $("sm-note").textContent = notes.join(" ");
  $("sm-note").classList.toggle("bad", !!(s.stop || s.note));
}

$("smokestop").onclick = () => cmd("smoke_stop", { on: null });
$("sm-burst").onclick = () => cmd("smoke_burst", {});
$("sm-timer").onclick = () => cmd("smoke_timer", { on: !(S.smoke && S.smoke.timer) });

// Vasthouden: zolang de knop ingedrukt is, elke 400 ms opnieuw melden. Valt de
// verbinding weg, dan stopt de rook vanzelf na ruim een seconde.
let holdTimer = null;
function holdStart(e) {
  e.preventDefault();
  if (holdTimer) return;
  cmd("smoke_hold", { on: true });
  holdTimer = setInterval(() => cmd("smoke_hold", { on: true }), 400);
}
function holdEnd() {
  if (!holdTimer) return;
  clearInterval(holdTimer); holdTimer = null;
  cmd("smoke_hold", { on: false });
}
$("sm-hold").addEventListener("pointerdown", holdStart);
for (const ev of ["pointerup", "pointercancel", "pointerleave"]) $("sm-hold").addEventListener(ev, holdEnd);
window.addEventListener("blur", holdEnd);

$("sm-settings").onclick = async () => {
  const st = S.smoke.settings;
  const r = await ask(tx("Rookinstellingen"), [
    { text: tx("Standaardwaarden voor de knoppen. Rook die langer aan staat dan de maximale duur (zonder stoot of timer) gaat vanzelf uit; hazers mogen lang aan blijven.") },
    { id: "bl", label: tx("Stoot: hoeveel (%)"), value: st.burst.level, type: "number" },
    { id: "bs", label: tx("Stoot: hoe lang (s)"), value: st.burst.seconds, inputmode: "decimal" },
    { id: "tl", label: tx("Haze-timer: hoeveel (%)"), value: st.timer.level, type: "number" },
    { id: "ton", label: tx("Haze-timer: aan (s)"), value: st.timer.on, inputmode: "decimal" },
    { id: "tev", label: tx("Haze-timer: elke (s)"), value: st.timer.every, inputmode: "decimal" },
    { id: "hl", label: tx("Rook vasthouden: hoeveel (%)"), value: st.hold_level, type: "number" },
    { id: "max", label: tx("Maximale duur rook (s)"), value: st.max_on, inputmode: "decimal" },
  ], tx("Opslaan"));
  if (!r) return;
  cmd("smoke_settings", { settings: {
    max_on: numIn(r.max), hold_level: numIn(r.hl),
    burst: { level: numIn(r.bl), seconds: numIn(r.bs) },
    timer: { level: numIn(r.tl), on: numIn(r.ton), every: numIn(r.tev) },
  } });
};

/** Rook bij GO naar een cue: stoot en/of haze-timer. */
async function editCueSmoke(c) {
  const st = (S.smoke && S.smoke.settings) || {};
  const cs = c.smoke || {};
  const b = cs.burst || st.burst, t = cs.timer || st.timer;
  const r = await ask(tx`Rook in cue ${c.number}`, [
    { text: tx("Gebeurt bij GO naar deze cue (niet bij Back). Een haze-niveau dat moet blijven staan zet je gewoon in de programmer en neem je op.") },
    { id: "burst", label: tx("Rookstoot"), type: "checkbox", value: !!cs.burst },
    { id: "bl", label: tx("Stoot: hoeveel (%)"), value: b.level, type: "number" },
    { id: "bs", label: tx("Stoot: hoe lang (s)"), value: b.seconds, inputmode: "decimal" },
    { id: "timer", label: tx("Haze-timer"), value: cs.timer ? "on" : cs.timer_off ? "off" : "", options: [["", tx("Niets veranderen")], ["on", tx("Starten")], ["off", tx("Stoppen")]] },
    { id: "tl", label: tx("Haze-timer: hoeveel (%)"), value: t.level, type: "number" },
    { id: "ton", label: tx("Haze-timer: aan (s)"), value: t.on, inputmode: "decimal" },
    { id: "tev", label: tx("Haze-timer: elke (s)"), value: t.every, inputmode: "decimal" },
  ], tx("Opslaan"));
  if (!r) return;
  const smoke = {
    burst: r.burst ? { level: numIn(r.bl), seconds: numIn(r.bs) } : null,
    timer: r.timer === "on" ? { level: numIn(r.tl), on: numIn(r.ton), every: numIn(r.tev) } : null,
    timer_off: r.timer === "off",
  };
  cmd("cue_smoke", { number: c.number, smoke: smoke.burst || smoke.timer || smoke.timer_off ? smoke : null });
}

/** Korte omschrijving voor de cuelijst. */
function cueSmokeLabel(cs) {
  if (!cs) return "";
  const parts = [];
  if (cs.burst) parts.push(tx`stoot ${Math.round(cs.burst.level)}%`);
  if (cs.timer) parts.push(tx("haze-timer aan"));
  if (cs.timer_off) parts.push(tx("haze-timer uit"));
  return parts.join(", ");
}

on("smoke", (m) => { S.smoke = m; renderSmoke(); });
