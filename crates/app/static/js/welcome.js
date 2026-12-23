"use strict";
// Welkomstscherm bij het starten: verder, nieuwe show of show openen.

function closeWelcome() { if ($("welcome").open) $("welcome").close(); }

on("welcome", (m) => {
  if (!m.pending) { closeWelcome(); return; }
  $("wl-name").textContent = m.show_name || tx("de show");
  const parts = [m.fixtures === 1 ? tx("1 armatuur") : tx`${m.fixtures} armaturen`, m.cues === 1 ? "1 cue" : m.cues + " cues"];
  if (m.cue) parts.push(tx`verder bij cue ${m.cue}`);
  $("wl-info").textContent = parts.join(" · ");
  if (!$("welcome").open) $("welcome").showModal();
});
$("welcome").addEventListener("cancel", (e) => e.preventDefault());
$("wl-continue").onclick = () => send({ type: "welcome", choice: "continue" });
$("wl-new").onclick = () => send({ type: "welcome", choice: "new" });
$("wl-test").onclick = () => { send({ type: "test_show" }); send({ type: "welcome", choice: "continue" }); };
$("wl-demo").onclick = () => { send({ type: "demo_show" }); send({ type: "welcome", choice: "continue" }); };
$("wl-backup").onclick = () => { send({ type: "welcome", choice: "continue" }); showTab("admin"); adminGroup("show"); };
$("wl-file").onchange = async (e) => {
  const f = e.target.files[0]; if (!f) return;
  cmd("open_show", { text: await f.text() });
  send({ type: "welcome", choice: "continue" });
  e.target.value = "";
};
