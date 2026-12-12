"use strict";
// Beheer: netwerk, showbestand, back-ups, MIDI-apparaten, tablet en schermen.

let admin = null;

// Beheer is verdeeld in onderdelen; links kies je welk onderdeel je ziet.
function adminGroup(key) {
  const keys = [...document.querySelectorAll("#adminnav button")].map((b) => b.dataset.group);
  if (!keys.includes(key)) key = keys[0];
  localStorage.setItem("sterklicht-beheer", key);
  for (const b of document.querySelectorAll("#adminnav button")) b.classList.toggle("on", b.dataset.group === key);
  for (const g of document.querySelectorAll(".admgroup")) g.hidden = g.dataset.group !== key;
}
for (const b of document.querySelectorAll("#adminnav button")) b.onclick = () => adminGroup(b.dataset.group);
adminGroup(localStorage.getItem("sterklicht-beheer"));

on("tab", (tab) => {
  if (tab !== "admin") return;
  send({ type: "get_admin" });
  send({ type: "getbackups" });
  renderScreens();
  renderNetSummary();
});

// --- Netwerk -------------------------------------------------------------------
function renderNetSummary() {
  if (!netInfo) return;
  const s = netInfo.settings, parts = [];
  if (s.artnet) parts.push("Art-Net " + (s.artnet_target ? "naar " + s.artnet_target : "broadcast"));
  if (s.sacn) parts.push("sACN " + (s.sacn_target ? "naar " + s.sacn_target : "multicast"));
  const iface = s.interface ? "netwerkkaart " + s.interface : "netwerkkaart automatisch";
  $("adm-net").textContent = (parts.length ? parts.join(" · ") : "Geen uitgang aan") + " · " + iface;
}
on("network", renderNetSummary);

// --- Back-ups ------------------------------------------------------------------
function backupLabel(name) {
  // 2026-12-06_20-15-03_automatisch.json → 6-12-2026 20:15 (automatisch); tijd in UTC.
  const m = /^(\d{4})-(\d\d)-(\d\d)_(\d\d)-(\d\d)-(\d\d)[-_]?(.*)\.json$/.exec(name);
  if (!m) return name;
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]));
  return d.toLocaleString("nl-NL", { dateStyle: "medium", timeStyle: "short" }) + (m[7] ? " · " + m[7].replace(/-/g, " ") : "");
}
on("backups", (m) => {
  const body = $("backups"); body.replaceChildren();
  if (!m.list.length) body.append(el("tr", null, el("td", { class: "muted" }, "Nog geen back-ups.")));
  for (const b of m.list) {
    body.append(el("tr", null,
      el("td", null, backupLabel(b.name)),
      el("td", { class: "muted small" }, Math.max(1, Math.round(b.size / 1024)) + " kB"),
      el("td", { class: "act" }, el("button", { type: "button", onclick: async () => {
        if (await ask("Back-up terugzetten?", [{ text: "De show gaat terug naar " + backupLabel(b.name) + ". Van de huidige show wordt eerst zelf een back-up gemaakt." }], "Terugzetten")) {
          cmd("restore_backup", { name: b.name });
          setTimeout(() => send({ type: "getbackups" }), 300);
        }
      } }, "Terugzetten"))));
  }
});
$("bk-refresh").onclick = () => send({ type: "getbackups" });

// --- MIDI ----------------------------------------------------------------------
const MIDI_FNS = [["go", "GO"], ["back", "Back"], ["pause", "Pause"], ["blackout", "Blackout"], ["grandmaster", "Grandmaster (fader)"], ["sub", "Submaster (fader)"],
  ["fxstop", "Effecten stoppen"], ["fxspeed", "Snelheid alle effecten (fader/draaiknop)"], ["subspeed", "Snelheid effecten submaster (fader/draaiknop)"],
  ["smokestop", "Rook uit (noodstop)"], ["smokeburst", "Rookstoot"], ["smokehold", "Rook (vasthouden)"], ["hazetimer", "Haze-timer aan/uit"]];
const MIDI_WITH_ID = ["sub", "subspeed"];
for (const [v, l] of MIDI_FNS) $("midi-fn").append(new Option(l, v));
const syncSub = () => { $("midi-sub").hidden = !MIDI_WITH_ID.includes($("midi-fn").value); };
$("midi-fn").onchange = syncSub; syncSub();
$("midi-learn").onclick = () => {
  const f = $("midi-fn").value;
  const action = MIDI_WITH_ID.includes(f) ? { fn: f, id: Math.max(1, Math.min(99, Number($("midi-sub").value) || 1)) } : { fn: f };
  send({ type: "midi_learn", action });
};
$("midi-cancel").onclick = () => send({ type: "midi_learn", action: null });

on("midi", (m) => {
  $("midi-ports").textContent = m.ports.length
    ? "Aangesloten: " + m.ports.join(", ")
    : "Geen andere MIDI-apparaten gevonden. Sluit er een aan via USB; Sterklicht ziet hem binnen een paar seconden.";
  $("midi-learning").hidden = !m.learning;
  $("midi-last").textContent = m.last ? "Laatst ontvangen: " + m.last : "";
  const body = $("midi-maps"); body.replaceChildren();
  m.mappings.forEach((x, i) => {
    body.append(el("tr", null,
      el("td", null, el("b", null, x.label)),
      el("td", { class: "muted small" }, x.key),
      el("td", { class: "act" }, el("button", { type: "button", class: "danger", onclick: () => send({ type: "midi_delete", index: i }) }, "Weg"))));
  });
  if (!m.mappings.length) body.append(el("tr", null, el("td", { class: "muted" }, "Nog geen koppelingen. Kies een functie, druk op Leren en beweeg de knop of fader.")));
});

// --- Tablet en bestanden ---------------------------------------------------------
on("admin", (m) => {
  admin = m;
  $("remote").checked = m.remote_saved;
  let info;
  if (m.remote_active) info = "Aan. Open op de tablet of telefoon (zelfde netwerk) een van deze adressen; de eerste (sterklicht.local) blijft altijd hetzelfde. Werkt die niet, neem dan een IP-adres. Je krijgt dan de tabletschermen (Toetsen, Stellen, Cues); met Volledig de gewone bediening.";
  else if (m.remote_saved) info = "Staat aan, maar werkt pas na opnieuw starten van Sterklicht.";
  else info = "Uit: alleen deze computer kan de bedienpagina openen.";
  if (m.remote_active && !m.remote_saved) info = "Nu aan (gestart met --network). Adressen voor de tablet:";
  $("remote-info").textContent = info;
  const ul = $("remote-addr"); ul.replaceChildren();
  if (m.remote_active) for (const a of m.addresses) ul.append(el("li", null, el("code", null, a)));
  const dl = $("paths"); dl.replaceChildren();
  for (const [k, v] of [["Show", m.show_file], ["Back-ups", m.backup_dir], ["Instellingen", m.settings_file]]) {
    dl.append(el("dt", null, k), el("dd", null, el("code", null, v || "–")));
  }
});
$("remote").onchange = () => send({ type: "remote", on: $("remote").checked });

// --- Schermen ----------------------------------------------------------------------
let screensDirty = false;
function renderScreens() {
  if (!S.show || screensDirty) return;
  const box = $("screens"); box.replaceChildren();
  for (const sc of S.show.screens) {
    const tabs = el("div", { class: "tabchecks" });
    for (const [t, l] of Object.entries(TAB_NAMES)) {
      const c = el("input", { type: "checkbox", dataset: { tab: t } });
      c.checked = sc.tabs.includes(t);
      tabs.append(el("label", { class: "row" }, c, " " + l));
    }
    const open = el("button", { type: "button", onclick: () => openScreen(sc.id) }, DESKTOP ? "Openen in eigen venster" : "Openen in nieuw venster");
    const here = el("button", { type: "button", onclick: () => setScreen(sc.id) }, sc.id === screenNo ? "Dit venster" : "Dit venster wordt " + sc.id);
    here.classList.toggle("on", sc.id === screenNo);
    box.append(el("fieldset", { class: "screen", dataset: { id: sc.id } },
      el("legend", null, "Scherm " + sc.id),
      el("label", null, "Naam", el("input", { type: "text", value: sc.name, class: "scrname" })),
      tabs,
      el("div", { class: "actions wrap" }, here, open)));
  }
}
$("screens").addEventListener("input", () => { screensDirty = true; });
$("scr-save").onclick = () => {
  const screens = [...document.querySelectorAll("#screens .screen")].map((f) => ({
    id: Number(f.dataset.id),
    name: f.querySelector(".scrname").value.trim() || "Scherm " + f.dataset.id,
    tabs: [...f.querySelectorAll("input[data-tab]")].filter((c) => c.checked).map((c) => c.dataset.tab),
  }));
  if (screens.some((x) => !x.tabs.length)) { message("Geef elk scherm minstens één tabblad.", true); return; }
  screensDirty = false;
  cmd("screens", { screens });
};
on("showdata", () => { if (currentTab === "admin") renderScreens(); });

// --- Extra schermen in het programmavenster -------------------------------------
const OPEN_KEY = "sterklicht-open-schermen";
const openList = () => { try { return JSON.parse(localStorage.getItem(OPEN_KEY)) || []; } catch (e) { return []; } };
const setOpenList = (l) => localStorage.setItem(OPEN_KEY, JSON.stringify([...new Set(l)]));

/** Opent scherm `id` als eigen venster. Bekend venster: naar voren halen. De
 *  plek en volledig scherm onthoudt Sterklicht per scherm. */
async function openDesktopScreen(id, quiet) {
  const W = DESKTOP.webviewWindow.WebviewWindow, label = "scherm-" + id;
  const have = await W.getByLabel(label);
  if (have) { await have.unminimize(); await have.setFocus(); return; }
  const opts = { url: location.origin + "/?scherm=" + id, title: "Sterklicht · scherm " + id, width: 1600, height: 900 };
  if (!localStorage.getItem("sterklicht-scherm-geplaatst-" + id)) {
    // De eerste keer: op een ander beeldscherm zetten, als dat er is.
    try {
      const mons = await DESKTOP.window.availableMonitors(), cur = await DESKTOP.window.currentMonitor();
      const others = mons.filter((m) => !cur || m.name !== cur.name);
      const m = others[(id - 2 + others.length) % Math.max(1, others.length)];
      if (m) {
        const f = m.scaleFactor || 1;
        Object.assign(opts, { x: m.position.x / f + 40, y: m.position.y / f + 40, width: m.size.width / f - 80, height: m.size.height / f - 80 });
      }
    } catch (e) { /* dan maar op dit beeldscherm */ }
    localStorage.setItem("sterklicht-scherm-geplaatst-" + id, "1");
  }
  const w = new W(label, opts);
  w.once("tauri://error", (e) => message("Kon scherm " + id + " niet openen: " + JSON.stringify(e.payload), true));
  setOpenList([...openList(), id]);
  if (!quiet) message("Scherm " + id + " is geopend. Zet het venster op het juiste beeldscherm en druk daar op ⛶ (of F11); dat onthoudt Sterklicht.");
}

if (DESKTOP) {
  const me = desktopWindow();
  if (me.label === "main") {
    // Schermen die bij het afsluiten openstonden weer openen.
    if (!sessionStorage.getItem("sterklicht-heropend")) {
      sessionStorage.setItem("sterklicht-heropend", "1");
      for (const id of openList()) openDesktopScreen(id, true);
    }
  } else {
    // Dit scherm met de hand dichtgedaan: de volgende keer niet meer openen.
    // (Bij het afsluiten van Sterklicht krijgen de schermen geen sluitverzoek.)
    me.onCloseRequested(() => {
      const id = Number(me.label.replace("scherm-", ""));
      setOpenList(openList().filter((x) => x !== id));
    });
  }
}

/** Opent een scherm in een nieuw venster, zo mogelijk op een ander beeldscherm. */
async function openScreen(id) {
  if (DESKTOP) return openDesktopScreen(id);
  let features = "popup=yes,width=1920,height=1080";
  try {
    if ("getScreenDetails" in window) {
      const d = await window.getScreenDetails();
      const others = d.screens.filter((x) => x !== d.currentScreen);
      const target = others[(id - 2 + others.length) % Math.max(1, others.length)] || d.currentScreen;
      features = "popup=yes,left=" + target.availLeft + ",top=" + target.availTop + ",width=" + target.availWidth + ",height=" + target.availHeight;
    }
  } catch (e) { /* geen toestemming: gewoon een nieuw venster */ }
  const w = window.open("/?scherm=" + id, "sterklicht-scherm-" + id, features);
  if (!w) message("De browser blokkeerde het nieuwe venster. Sta pop-ups toe voor Sterklicht.", true);
  else message("Scherm " + id + " is geopend. Sleep het venster naar het juiste beeldscherm en druk daar op ⛶ (of F11).");
}

// --- Afsluiten --------------------------------------------------------------------
$("quitbtn").onclick = async () => {
  if (await ask("Sterklicht afsluiten?", [{ text: "De show wordt bewaard. Alle schermen en tablets verliezen de verbinding. DMX-nodes houden meestal het laatste beeld vast." }], "Afsluiten")) {
    send({ type: "quit" });
  }
};

// --- Updates ----------------------------------------------------------------------
let UPD = null;
function renderUpdate() {
  const u = UPD; if (!u) return;
  let text = "Je hebt versie " + u.current + ".";
  if (u.busy) text += " " + u.busy;
  else if (u.error) text += " Zoeken mislukt: " + u.error + ".";
  else if (u.restart) text += " Versie " + u.latest + " staat klaar: start Sterklicht opnieuw om hem te gebruiken.";
  else if (u.newer) text += " Versie " + u.latest + " is beschikbaar.";
  else if (u.latest) text += " Dat is de nieuwste versie.";
  $("up-info").textContent = text;
  $("up-info").classList.toggle("bad", !!u.error);
  const notes = $("up-notes");
  notes.hidden = !(u.newer && u.notes && !u.restart);
  notes.textContent = u.notes ? u.notes.slice(0, 600) : "";
  $("up-check").disabled = !!u.busy;
  const inst = $("up-install");
  inst.hidden = !u.newer || u.restart;
  inst.disabled = !!u.busy;
  inst.textContent = u.how === "page" ? "Downloadpagina openen" : "Nu bijwerken naar " + u.latest;
  $("up-restart").hidden = !u.restart;
  $("adminbtn").classList.toggle("newer", !!u.newer && !u.restart);
  document.querySelector('#adminnav [data-group="app"]').classList.toggle("newer", !!u.newer || !!u.restart);
  $("adminbtn").title = u.newer ? "Er is een nieuwe versie van Sterklicht" : "";
}
on("update", (m) => { UPD = m; renderUpdate(); });
$("up-check").onclick = () => send({ type: "update_check" });
$("up-install").onclick = async () => {
  if (!UPD) return;
  if (UPD.how === "page") { window.open(UPD.page, "_blank"); return; }
  const text = UPD.how === "installer"
    ? "De installer wordt gedownload en gestart. Sterklicht sluit dan af (de show wordt bewaard). Doe dit niet tijdens een voorstelling."
    : "De nieuwe versie wordt gedownload en vervangt deze. Daarna start je Sterklicht opnieuw. Doe dit niet tijdens een voorstelling.";
  if (await ask("Bijwerken naar versie " + UPD.latest + "?", [{ text }], "Bijwerken")) send({ type: "update_install" });
};
$("up-restart").onclick = async () => {
  if (await ask("Sterklicht opnieuw starten?", [{ text: "De show wordt bewaard. Schermen en tablets maken daarna vanzelf weer verbinding." }], "Opnieuw starten")) send({ type: "update_restart" });
};
