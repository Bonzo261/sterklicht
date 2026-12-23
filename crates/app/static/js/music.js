"use strict";
// Effecten op de maat: de balk met tellen en BPM, en Beheer › Muziek.

/** Hoe het met de maat gaat, met of er iets mis is. */
function musicState(m) {
  if (!m.settings.on) return [tx("luistert niet mee"), false];
  if (m.error) return [m.error, true];
  if (m.found) return [tx("maat gevonden"), false];
  if (!m.level) return [tx("geen geluid op de ingang"), true];
  return [tx("zoekt de maat…"), false];
}

/** Een balk: vier tellen, het tempo, meeluisteren en meetikken. */
function beatBar(box) {
  const dots = [0, 1, 2, 3].map(() => el("i"));
  const bpm = el("b"), state = el("span", { class: "small" });
  const listen = el("button", { type: "button", title: tx("Luister mee via de geluidsingang (kies hem in Beheer › Muziek)"),
    onclick: () => send({ type: "music_listen", on: !S.music.settings.on }) }, tx("Meeluisteren"));
  // Bij het indrukken al, want loslaten komt te laat.
  const tap = el("button", { type: "button", title: tx("Tik mee op de maat. De eerste tik is de 1; vanaf vier tikken geldt ook het tempo.") }, tx("Tik mee"));
  tap.addEventListener("pointerdown", (e) => { if (e.button === 0) cmd("beat_tap"); });
  tap.addEventListener("keydown", (e) => { if ((e.key === " " || e.key === "Enter") && !e.repeat) { e.preventDefault(); cmd("beat_tap"); } });
  box.append(el("span", { class: "tellen", "aria-hidden": "true" }, dots), bpm, state, el("span", { class: "spacer" }), listen, tap);
  return (m) => {
    dots.forEach((d, i) => { d.className = m.beat === i ? "on" : ""; });
    bpm.textContent = m.bpm + " BPM";
    const [text, bad] = musicState(m);
    state.textContent = text;
    state.className = "small " + (bad ? "warn" : "muted");
    listen.classList.toggle("on", m.settings.on);
    listen.setAttribute("aria-pressed", m.settings.on ? "true" : "false");
  };
}
const beatBars = [beatBar($("fx-music")), beatBar($("pl-music").firstElementChild)];

on("music", (m) => {
  S.music = m;
  beatBars.forEach((show) => show(m));
  $("pl-music").hidden = !(m.settings.on || m.used);
  renderMusicAdmin(m);
});

// --- Beheer ----------------------------------------------------------------------
function renderMusicAdmin(m) {
  const s = m.settings;
  fillInputs($("mu-input"), m.inputs, s.input);
  $("mu-on").checked = s.on;
  const ch = $("mu-channel"), v = String(s.channel);
  if (![...ch.options].some((o) => o.value === v)) ch.append(new Option(v, v));
  if (document.activeElement !== ch) ch.value = v;
  if (document.activeElement !== $("mu-early")) $("mu-early").value = s.early_ms;
  $("mu-level").style.width = m.level * 10 + "%";
  const [text, bad] = musicState(m);
  $("mu-state").textContent = tx("Nu: ") + text + (m.found ? ", " + m.bpm + " BPM" : "") + ".";
  $("mu-state").classList.toggle("warn", bad);
}
function saveMusic() {
  const early = Math.round(Number($("mu-early").value) || 0);
  send({ type: "music_settings", settings: {
    on: $("mu-on").checked,
    input: $("mu-input").value,
    channel: Number($("mu-channel").value),
    early_ms: Math.max(-500, Math.min(500, early)),
  } });
}
for (const id of ["mu-on", "mu-input", "mu-channel", "mu-early"]) $(id).onchange = saveMusic;
$("mu-scan").onclick = () => send({ type: "music_inputs" });
