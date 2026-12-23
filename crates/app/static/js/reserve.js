"use strict";
// Reservecomputer: rol kiezen, koppelen, en wie het licht heeft.

S.reserve = null;
const rsv = { list: false };

async function reserveTake() {
  const r = S.reserve, naar = r.peer || "de andere computer";
  const text = r.linked
    ? "Het licht gaat over van " + naar + " naar deze computer, zonder sprong. Daarna bedien je hier."
    : "Er is geen verbinding met " + naar + ". Stuurt die nog wel licht, dan sturen ze allebei. Doe dit alleen als " + naar + " uit staat of vastzit.";
  if (await ask("Licht hierheen halen?", [{ text }], "Licht hierheen halen")) send({ type: "reserve", order: { do: "take" } });
}
async function reserveGive() {
  const r = S.reserve;
  if (await ask("Licht naar " + r.peer + "?", [{ text: "Het licht gaat zonder sprong over naar " + r.peer + ". Deze computer loopt daarna mee." }], "Overgeven")) send({ type: "reserve", order: { do: "give" } });
}

/** De balk onder de kop: alleen als er iets bijzonders is. */
function reserveBar(r) {
  const peer = r.peer || "de andere computer";
  if (r.duty === "waiting") return ["Even kijken of " + peer + " het licht heeft…", "info"];
  if (r.duty === "following") {
    if (r.linked && r.synced) return ["Deze computer loopt mee met " + peer + ". Het licht bedien je daar.", "info", "take"];
    if (r.linked) return ["Deze computer haalt de show op van " + peer + "…", "info"];
    if (r.closed) return [(r.paired ? peer + " is afgesloten." : "De koppeling is gestopt.") + " Deze computer stuurt geen licht.", "warn", "take"];
    if (r.synced_once && !r.auto) return [peer + " is uitgevallen. Vanzelf overnemen staat uit.", "bad", "take"];
    return ["Deze computer is de reserve en stuurt geen licht. " + (r.paired ? "Wachten op " + peer + "…" : "Hij is nog niet gekoppeld."), "warn", "take"];
  }
  if (r.role === "backup" && r.paired) {
    const t = (r.took_over ? peer + " viel uit. " : "") + "Deze reservecomputer heeft nu het licht.";
    return [t + (r.linked && r.synced ? " " + peer + " is er weer en loopt mee." : ""), "warn", r.linked && r.synced ? "give" : null];
  }
  return null;
}

function reserveText(r) {
  const peer = r.peer || "de andere computer";
  if (r.role === "off") return "Een tweede computer met Sterklicht loopt mee met de show. Valt deze computer uit, dan neemt de tweede het licht over op hetzelfde punt.";
  if (r.role === "main") {
    if (!r.paired) return "Kies nu op de andere computer hier “Dit is de reserve”. Daarna verschijnt hier de vraag om te koppelen.";
    if (r.duty === "following") return peer + " heeft het licht. Deze computer loopt mee" + (r.linked ? " en kan het licht zo terughalen." : ".");
    if (r.linked) return peer + " (" + r.address + ") loopt mee" + (r.synced ? " en kan het licht overnemen." : "; de show wordt verstuurd…");
    return peer + (r.closed ? " is afgesloten." : " is niet verbonden.") + " Er is nu geen reserve.";
  }
  if (r.code) return "Staat deze code ook op de hoofdcomputer? Kies daar dan Toestaan.";
  if (!r.paired) return r.address ? "Verbinden met " + r.address + "…" : "Kies de hoofdcomputer. Beide computers moeten in hetzelfde netwerk zitten.";
  if (r.duty === "light") return "Deze computer heeft het licht." + (r.linked ? " " + peer + " loopt mee." : " " + peer + " is niet verbonden.");
  if (r.linked) return "Loopt mee met " + peer + " (" + r.address + ")" + (r.synced ? " en kan het licht overnemen." : "; de show wordt opgehaald…");
  return r.closed ? peer + " is afgesloten." : "Geen verbinding met " + peer + " (" + r.address + ").";
}

async function reserveRole(role) {
  const r = S.reserve;
  if (role === "off" && r.role !== "off") {
    const text = r.role === "main" ? "De koppeling met de reservecomputer stopt. Deze computer houdt het licht."
      : "De koppeling stopt en deze computer gaat weer zelf licht sturen. Staat de hoofdcomputer nog aan in hetzelfde netwerk, dan sturen ze allebei.";
    if (!(await ask("Stoppen met de reservecomputer?", [{ text }], "Stoppen"))) return;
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
  const ok = await ask("Reserve worden van " + (name || address) + "?", [{ text: "Na het koppelen krijgt deze computer de show van de hoofdcomputer, en stuurt hij zelf geen licht meer tot hij het overneemt. Van de show die hier nu open is, wordt eerst een back-up gemaakt." }], "Koppelen");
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
    if (bar[2] && !tablet) b.append(el("button", { type: "button", onclick: bar[2] === "take" ? reserveTake : reserveGive }, bar[2] === "take" ? "Licht hierheen halen" : "Licht teruggeven"));
  }
  // In de kop van de hoofdcomputer: is er een reserve?
  const badge = $("reservebadge"), main = r.role === "main" && r.paired && r.duty === "light";
  badge.hidden = !main;
  document.body.classList.toggle("has-reserve", main);
  if (main) {
    const ok = r.linked && r.synced && !r.warnings.length;
    badge.replaceChildren(el("span", { class: "dot " + (ok ? "ok" : r.linked ? "warn" : "bad") }), "Reserve");
    badge.title = reserveText(r) + (r.warnings.length ? " " + r.warnings.join(" ") : "");
  }
  // Kaart in Beheer.
  for (const x of document.querySelectorAll("#rsv-role button")) {
    const role = rsv.list ? "backup" : r.role;
    x.setAttribute("aria-pressed", String(x.dataset.role === role));
    x.disabled = tablet;
  }
  $("rsv-text").textContent = rsv.list ? "Kies de hoofdcomputer. Zet daar eerst “Dit is de hoofdcomputer” aan." : reserveText(r);
  $("rsv-code").hidden = !r.code || rsv.list;
  $("rsv-code").textContent = r.code || "";
  $("rsv-note").hidden = !r.note;
  $("rsv-note").textContent = r.note || "";
  $("rsv-warn").replaceChildren(...r.warnings.map((w) => el("li", null, w)));
  const choose = rsv.list || (r.role === "backup" && !r.paired && !r.address);
  $("rsv-choose").hidden = !choose || tablet;
  if (choose) {
    $("rsv-find").disabled = r.searching;
    $("rsv-find").textContent = r.searching ? "Zoeken…" : "Opnieuw zoeken";
    $("rsv-found").replaceChildren(...(r.found.length
      ? r.found.map((f) => el("li", null, el("div", { class: "grow" }, el("b", null, f.name), el("span", { class: "muted small" }, " " + f.address)),
          el("button", { type: "button", class: "primary", onclick: () => reserveConnect(f.address, f.name) }, "Koppelen")))
      : [el("li", { class: "muted small" }, r.searching ? "Even zoeken in het netwerk…" : "Geen hoofdcomputer gevonden. Je kunt ook zelf het IP-adres invullen.")]));
  }
  $("rsv-autorow").hidden = r.role !== "backup" || !r.paired || rsv.list;
  $("rsv-auto").checked = r.auto;
  $("rsv-auto").disabled = tablet;
  $("rsv-take").hidden = tablet || r.role === "off" || r.duty !== "following";
  $("rsv-give").hidden = tablet || !(r.duty === "light" && r.linked && r.synced);
  $("rsv-give").textContent = "Licht naar " + (r.peer || "de andere computer");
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
  if (!/^\d{1,3}(\.\d{1,3}){3}(:\d+)?$/.test(a)) { message("Vul het IP-adres van de hoofdcomputer in, bijv. 192.168.1.20.", true); return; }
  reserveConnect(a);
};
$("rsv-auto").onchange = () => send({ type: "reserve", order: { do: "auto", on: $("rsv-auto").checked } });
$("rsv-take").onclick = reserveTake;
$("rsv-give").onclick = reserveGive;
$("rsq-yes").onclick = () => send({ type: "reserve", order: { do: "answer", ok: true } });
$("rsq-no").onclick = () => send({ type: "reserve", order: { do: "answer", ok: false } });
$("reservedlg").addEventListener("cancel", (e) => e.preventDefault());
$("reservebadge").onclick = () => { $("adminbtn").click(); adminGroup("reserve"); };
