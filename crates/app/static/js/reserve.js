"use strict";
// Reservecomputer: rol kiezen, koppelen, en wie het licht heeft.

S.reserve = null;
const rsv = { list: false };

async function reserveTake() {
  const r = S.reserve, naar = r.peer || tx("de andere computer");
  const text = r.linked
    ? tx`Het licht gaat over van ${naar} naar deze computer, zonder sprong. Daarna bedien je hier.`
    : tx`Er is geen verbinding met ${naar}. Stuurt die nog wel licht, dan sturen ze allebei. Doe dit alleen als ${naar} uit staat of vastzit.`;
  if (await ask(tx("Licht hierheen halen?"), [{ text }], tx("Licht hierheen halen"))) send({ type: "reserve", order: { do: "take" } });
}
async function reserveGive() {
  const r = S.reserve;
  if (await ask(tx`Licht naar ${r.peer}?`, [{ text: tx`Het licht gaat zonder sprong over naar ${r.peer}. Deze computer loopt daarna mee.` }], tx("Overgeven"))) send({ type: "reserve", order: { do: "give" } });
}

/** De balk onder de kop: alleen als er iets bijzonders is. */
function reserveBar(r) {
  const peer = r.peer || tx("de andere computer");
  if (r.duty === "waiting") return [tx`Even kijken of ${peer} het licht heeft…`, "info"];
  if (r.duty === "following") {
    if (r.linked && r.synced) return [tx`Deze computer loopt mee met ${peer}. Het licht bedien je daar.`, "info", "take"];
    if (r.linked) return [tx`Deze computer haalt de show op van ${peer}…`, "info"];
    if (r.closed) return [(r.paired ? tx`${peer} is afgesloten.` : tx("De koppeling is gestopt.")) + tx(" Deze computer stuurt geen licht."), "warn", "take"];
    if (r.synced_once && !r.auto) return [tx`${peer} is uitgevallen. Vanzelf overnemen staat uit.`, "bad", "take"];
    return [tx("Deze computer is de reserve en stuurt geen licht. ") + (r.paired ? tx`Wachten op ${peer}…` : tx("Hij is nog niet gekoppeld.")), "warn", "take"];
  }
  if (r.role === "backup" && r.paired) {
    const t = (r.took_over ? tx`${peer} viel uit.` + " " : "") + tx("Deze reservecomputer heeft nu het licht.");
    return [t + (r.linked && r.synced ? " " + tx`${peer} is er weer en loopt mee.` : ""), "warn", r.linked && r.synced ? "give" : null];
  }
  return null;
}

function reserveText(r) {
  const peer = r.peer || tx("de andere computer");
  if (r.role === "off") return tx("Een tweede computer met Sterklicht loopt mee met de show. Valt deze computer uit, dan neemt de tweede het licht over op hetzelfde punt.");
  if (r.role === "main") {
    if (!r.paired) return tx("Kies nu op de andere computer hier “Dit is de reserve”. Daarna verschijnt hier de vraag om te koppelen.");
    if (r.duty === "following") return (r.linked ? tx`${peer} heeft het licht. Deze computer loopt mee en kan het licht zo terughalen.` : tx`${peer} heeft het licht. Deze computer loopt mee.`);
    if (r.linked) return (r.synced ? tx`${peer} (${r.address}) loopt mee en kan het licht overnemen.` : tx`${peer} (${r.address}) loopt mee; de show wordt verstuurd…`);
    return (r.closed ? tx`${peer} is afgesloten.` : tx`${peer} is niet verbonden.`) + tx(" Er is nu geen reserve.");
  }
  if (r.code) return tx("Staat deze code ook op de hoofdcomputer? Kies daar dan Toestaan.");
  if (!r.paired) return r.address ? tx`Verbinden met ${r.address}…` : tx("Kies de hoofdcomputer. Beide computers moeten in hetzelfde netwerk zitten.");
  if (r.duty === "light") return tx("Deze computer heeft het licht.") + " " + (r.linked ? tx`${peer} loopt mee.` : tx`${peer} is niet verbonden.`);
  if (r.linked) return (r.synced ? tx`Loopt mee met ${peer} (${r.address}) en kan het licht overnemen.` : tx`Loopt mee met ${peer} (${r.address}); de show wordt opgehaald…`);
  return r.closed ? tx`${peer} is afgesloten.` : tx`Geen verbinding met ${peer} (${r.address}).`;
}

async function reserveRole(role) {
  const r = S.reserve;
  if (role === "off" && r.role !== "off") {
    const text = r.role === "main" ? tx("De koppeling met de reservecomputer stopt. Deze computer houdt het licht.")
      : tx("De koppeling stopt en deze computer gaat weer zelf licht sturen. Staat de hoofdcomputer nog aan in hetzelfde netwerk, dan sturen ze allebei.");
    if (!(await ask(tx("Stoppen met de reservecomputer?"), [{ text }], tx("Stoppen")))) return;
  }
  if (role === "backup") {
    rsv.list = true;
    send({ type: "reserve", order: { do: "find" } });
    renderReserve();
    return;
  }
  rsv.list = false;
  send({ type: "reserve", order: { do: "role", role } });
}
async function reserveConnect(address, name) {
  const ok = await ask(tx`Reserve worden van ${name || address}?`, [{ text: tx("Na het koppelen krijgt deze computer de show van de hoofdcomputer, en stuurt hij zelf geen licht meer tot hij het overneemt. Van de show die hier nu open is, wordt eerst een back-up gemaakt.") }], tx("Koppelen"));
  if (!ok) return;
  rsv.list = false;
  send({ type: "reserve", order: { do: "role", role: "backup", address } });
}

function renderReserve() {
  const r = S.reserve;
  if (!r) return;
  const tablet = !!S.tablet;
  // Balk onder de kop.
  const bar = reserveBar(r), b = $("reservebar");
  b.hidden = !bar;
  if (bar) {
    b.className = "reservebar " + bar[1];
    b.replaceChildren(el("span", null, bar[0]));
    if (bar[2] && !tablet) b.append(el("button", { type: "button", onclick: bar[2] === "take" ? reserveTake : reserveGive }, bar[2] === "take" ? tx("Licht hierheen halen") : tx("Licht teruggeven")));
  }
  // In de kop van de hoofdcomputer: is er een reserve?
  const badge = $("reservebadge"), main = r.role === "main" && r.paired && r.duty === "light";
  badge.hidden = !main;
  document.body.classList.toggle("has-reserve", main);
  if (main) {
    const ok = r.linked && r.synced && !r.warnings.length;
    badge.replaceChildren(el("span", { class: "dot " + (ok ? "ok" : r.linked ? "warn" : "bad") }), tx("Reserve"));
    badge.title = reserveText(r) + (r.warnings.length ? " " + r.warnings.join(" ") : "");
  }
  // Kaart in Beheer.
  for (const x of document.querySelectorAll("#rsv-role button")) {
    const role = rsv.list ? "backup" : r.role;
    x.setAttribute("aria-pressed", String(x.dataset.role === role));
    x.disabled = tablet;
  }
  $("rsv-text").textContent = rsv.list ? tx("Kies de hoofdcomputer. Zet daar eerst “Dit is de hoofdcomputer” aan.") : reserveText(r);
  $("rsv-code").hidden = !r.code || rsv.list;
  $("rsv-code").textContent = r.code || "";
  $("rsv-note").hidden = !r.note;
  $("rsv-note").textContent = r.note || "";
  $("rsv-warn").replaceChildren(...r.warnings.map((w) => el("li", null, w)));
  const choose = rsv.list || (r.role === "backup" && !r.paired && !r.address);
  $("rsv-choose").hidden = !choose || tablet;
  if (choose) {
    $("rsv-find").disabled = r.searching;
    $("rsv-find").textContent = r.searching ? tx("Zoeken…", "bezig") : tx("Opnieuw zoeken");
    $("rsv-found").replaceChildren(...(r.found.length
      ? r.found.map((f) => el("li", null, el("div", { class: "grow" }, el("b", null, f.name), el("span", { class: "muted small" }, " " + f.address)),
          el("button", { type: "button", class: "primary", onclick: () => reserveConnect(f.address, f.name) }, tx("Koppelen"))))
      : [el("li", { class: "muted small" }, r.searching ? tx("Even zoeken in het netwerk…") : tx("Geen hoofdcomputer gevonden. Je kunt ook zelf het IP-adres invullen."))]));
  }
  $("rsv-autorow").hidden = r.role !== "backup" || !r.paired || rsv.list;
  $("rsv-auto").checked = r.auto;
  $("rsv-auto").disabled = tablet;
  $("rsv-take").hidden = tablet || r.role === "off" || r.duty !== "following";
  $("rsv-give").hidden = tablet || !(r.duty === "light" && r.linked && r.synced);
  $("rsv-give").textContent = tx`Licht naar ${r.peer || tx("de andere computer")}`;
  // Verzoek om te koppelen.
  const dlg = $("reservedlg");
  if (r.request && !tablet) {
    $("rsq-name").textContent = r.request.name + " · " + r.request.ip;
    $("rsq-code").textContent = r.request.code;
    if (!dlg.open) dlg.showModal();
  } else if (dlg.open) dlg.close();
}

on("reserve", (m) => {
  // De server vergeet "synced" zodra de verbinding weg is; voor de tekst willen
  // we weten of hij in deze sessie heeft meegelopen.
  const before = S.reserve;
  S.reserve = m;
  m.synced_once = m.synced || !!(before && before.synced_once && m.role === before.role);
  renderReserve();
});
on("you", renderReserve);
for (const x of document.querySelectorAll("#rsv-role button")) x.onclick = () => reserveRole(x.dataset.role);
$("rsv-find").onclick = () => send({ type: "reserve", order: { do: "find" } });
$("rsv-connect").onclick = () => {
  const a = $("rsv-ip").value.trim();
  if (!/^\d{1,3}(\.\d{1,3}){3}(:\d+)?$/.test(a)) { message(tx("Vul het IP-adres van de hoofdcomputer in, bijv. 192.168.1.20."), true); return; }
  reserveConnect(a);
};
$("rsv-auto").onchange = () => send({ type: "reserve", order: { do: "auto", on: $("rsv-auto").checked } });
$("rsv-take").onclick = reserveTake;
$("rsv-give").onclick = reserveGive;
$("rsq-yes").onclick = () => send({ type: "reserve", order: { do: "answer", ok: true } });
$("rsq-no").onclick = () => send({ type: "reserve", order: { do: "answer", ok: false } });
$("reservedlg").addEventListener("cancel", (e) => e.preventDefault());
$("reservebadge").onclick = () => { $("adminbtn").click(); adminGroup("reserve"); };
