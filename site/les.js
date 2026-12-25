// De proefjes op "Podiumverlichting uitgelegd". Werkt op beide talen; de vaste
// teksten staan in de pagina's, hier alleen wat meeverandert.
(() => {
  const $ = (id) => document.getElementById(id), alle = (s) => [...document.querySelectorAll(s)];
  const engels = document.documentElement.lang === "en";
  const L = (nl, en) => (engels ? en : nl);
  const getal = (n, d = 1) => n.toLocaleString(engels ? "en-GB" : "nl-NL", { maximumFractionDigits: d, useGrouping: false });
  const opsomming = (l) => l.length < 2 ? l.join("") : l.slice(0, -1).join(", ") + L(" en ", " and ") + l[l.length - 1];

  // ---- Waar het licht vandaan komt ----------------------------------------
  const RICHTING = {
    recht: L("Recht van voren: alles is zichtbaar, maar het gezicht wordt plat.", "Straight from the front: everything is visible, but the face goes flat."),
    links: L("Schuin van voren, van één kant: het gezicht krijgt vorm en de andere wang valt weg in de schaduw.", "From the front at an angle, one side only: the face gains shape and the other cheek falls into shadow."),
    rechts: L("Schuin van voren, van één kant: het gezicht krijgt vorm en de andere wang valt weg in de schaduw.", "From the front at an angle, one side only: the face gains shape and the other cheek falls into shadow."),
    zij: L("Zijlicht: maakt lichamen rond en scherp. Veel gebruikt bij dans.", "Side light: gives bodies shape and crisp edges. Much used for dance."),
    tegen: L("Tegenlicht: tekent een rand om hoofd en schouders en maakt de speler los van het decor. Het gezicht blijft donker.", "Back light: draws an edge around head and shoulders and lifts the performer off the set. The face stays dark."),
    boven: L("Toplicht: de ogen verdwijnen in de schaduw. Streng en dramatisch.", "Top light: the eyes disappear into shadow. Stern and dramatic."),
    onder: L("Van onderen: schaduwen vallen omhoog. Dat ziet er onnatuurlijk uit, dus griezelig.", "From below: shadows fall upwards. It looks unnatural, and therefore eerie."),
  };
  function richting() {
    const aan = alle("[data-lamp]").filter((k) => k.getAttribute("aria-pressed") === "true").map((k) => k.dataset.lamp);
    // Hoe meer lampen, hoe verder je oog zich aanpast: zo loopt het beeld niet vol wit.
    const sterkte = 1 / Math.pow(aan.length || 1, .3);
    for (const n in RICHTING) {
      $("l-" + n).style.opacity = aan.includes(n) ? sterkte : 0;
      $("p-" + n).classList.toggle("aan", aan.includes(n));
    }
    const is = (...l) => aan.length === l.length && l.every((n) => aan.includes(n));
    $("richtingtekst").textContent = !aan.length ? L("Alles uit. Zet een lamp aan.", "Everything off. Switch a lamp on.")
      : aan.length === 1 ? RICHTING[aan[0]]
      : is("links", "rechts") ? L("Twee lampen schuin van voren: ze vullen elkaars schaduw op. De basis voor bijna elke voorstelling.", "Two lamps from the front at an angle: each fills the other's shadow. The basis of almost every show.")
      : is("links", "rechts", "tegen") ? L("Twee keer schuin van voren plus tegenlicht: goed zichtbaar, met vorm en los van de achtergrond. Hier kun je mee beginnen.", "Two from the front at an angle plus back light: clearly visible, with shape and lifted off the background. A good place to start.")
      : aan.length > 4 ? L("Van alle kanten licht: je ziet alles, maar de schaduwen en dus de vorm verdwijnen.", "Light from every side: you see everything, but the shadows disappear, and the shape with them.")
      : L("Samen tellen de lampen op. Zet er een uit en kijk wat die deed.", "The lamps add up. Switch one off to see what it was doing.");
  }
  for (const k of alle("[data-lamp]")) k.onclick = () => { k.setAttribute("aria-pressed", k.getAttribute("aria-pressed") !== "true"); richting(); };

  // ---- Kleur mengen -------------------------------------------------------
  const SHIRTS = { wit: [.85, .85, .85], rood: [.75, .03, .03], groen: [.05, .5, .08], blauw: [.03, .08, .7] };
  const NAAM = { rood: L("rode", "red"), groen: L("groene", "green"), blauw: L("blauwe", "blue") };
  const naarLicht = (v) => Math.pow(v / 255, 2.2), naarScherm = (v) => Math.round(255 * Math.pow(Math.min(1, v), 1 / 2.2));
  function kleur() {
    const v = ["r", "g", "b"].map((k) => +$("k-" + k).value);
    ["r", "g", "b"].forEach((k, i) => {
      $("w-" + k).textContent = v[i];
      $("c-" + k).setAttribute("fill", `rgb(${v.map((w, j) => (i === j ? w : 0)).join()})`);
    });
    const donker = [];
    for (const s in SHIRTS) {
      const uit = SHIRTS[s].map((t, i) => t * naarLicht(v[i]));
      $("s-" + s).setAttribute("fill", `rgb(${uit.map(naarScherm).join()})`);
      if (NAAM[s] && Math.max(...uit) < .09) donker.push(NAAM[s]);
    }
    $("kleurtekst").textContent = Math.max(...v) < 40 ? L("Bijna geen licht: alles is donker.", "Hardly any light: everything is dark.")
      : donker.length ? L(`In dit licht ${donker.length > 1 ? "worden" : "wordt"} het ${opsomming(donker)} shirt bijna zwart.`, `In this light the ${opsomming(donker)} shirt${donker.length > 1 ? "s turn" : " turns"} almost black.`)
      : L("In dit licht houden alle shirts iets van hun eigen kleur.", "In this light every shirt keeps some of its own colour.");
  }
  for (const k of ["r", "g", "b"]) $("k-" + k).oninput = kleur;
  for (const k of alle("[data-rgb]")) k.onclick = () => { k.dataset.rgb.split(",").forEach((v, i) => { $("k-" + "rgb"[i]).value = v; }); kleur(); };

  // ---- Bundel -------------------------------------------------------------
  function bundel() {
    const a = +$("afstand").value, h = +$("hoek").value, d = 2 * a * Math.tan((h / 2) * Math.PI / 180);
    const M = 28, x0 = 82, x = x0 + a * M, y = 150, r = (d * M) / 2, vloer = y + 25;
    $("w-afstand").textContent = getal(a) + " m"; $("w-hoek").textContent = h + "°";
    $("b-bundel").setAttribute("d", `M${x0} ${y - 5}L${x} ${y - r}V${y + r}L${x0} ${y + 5}Z`);
    $("b-vlek").setAttribute("cx", x); $("b-vlek").setAttribute("rx", Math.max(3, r * .22)); $("b-vlek").setAttribute("ry", r);
    $("b-mens").setAttribute("transform", `translate(${x} ${vloer})`);
    $("b-afstand").setAttribute("d", `M${x0} 288H${x}M${x0} 282v12M${x} 282v12`);
    $("bundeltekst").textContent = L(`De lichtvlek is ${getal(d)} meter breed.`, `The pool of light is ${getal(d)} metres wide.`);
  }
  $("afstand").oninput = $("hoek").oninput = bundel;

  // ---- DMX-adressen -------------------------------------------------------
  const adres = [1, 8, 13], VAKKEN = 32;
  $("vakken").innerHTML = Array.from({ length: VAKKEN }, (_, i) => `<i><b>${i + 1}</b></i>`).join("");
  function adressen() {
    const n = +$("kanalen").value, dubbel = [], paren = new Set();
    $("w-kanalen").textContent = n;
    adres.forEach((a, i) => { adres[i] = Math.min(a, VAKKEN - n + 1); $("a-" + i).textContent = adres[i]; });
    [...$("vakken").children].forEach((vak, i) => {
      const van = adres.map((a, l) => (i + 1 >= a && i + 1 < a + n ? l : -1)).filter((l) => l >= 0);
      // Precies hetzelfde adres mag: die lampen doen hetzelfde.
      const mis = new Set(van.map((l) => adres[l])).size > 1;
      vak.className = mis ? "dubbel" : van.length ? "lamp" + van[0] : "";
      if (mis) { dubbel.push(i + 1); van.forEach((l) => paren.add(l + 1)); }
    });
    const gelijk = [0, 1, 2].filter((l) => adres.some((a, m) => m !== l && a === adres[l])).map((l) => l + 1);
    const t = $("adrestekst");
    t.classList.toggle("mis", !!dubbel.length);
    t.textContent = dubbel.length
      ? L(`Lamp ${opsomming([...paren].sort())} delen kanaal ${opsomming(dubbel)}. Ze reageren op elkaars waarden.`, `Fixtures ${opsomming([...paren].sort())} share channel${dubbel.length > 1 ? "s" : ""} ${opsomming(dubbel)}. They respond to each other's values.`)
      : gelijk.length ? L(`Lamp ${opsomming(gelijk)} hebben hetzelfde adres. Dat mag: ze doen altijd hetzelfde.`, `Fixtures ${opsomming(gelijk)} have the same address. That is allowed: they always do the same thing.`)
      : L("Goed: elke lamp heeft zijn eigen kanalen.", "Good: every fixture has its own channels.");
  }
  $("kanalen").oninput = adressen;
  for (const k of alle("[data-stap]")) k.onclick = () => { const [l, s] = k.dataset.stap.split(",").map(Number); adres[l] = Math.max(1, adres[l] + s); adressen(); };
  $("netjes").onclick = () => { adres.forEach((_, i) => { adres[i] = 1 + i * +$("kanalen").value; }); adressen(); };

  // ---- Dipswitches --------------------------------------------------------
  $("dips").innerHTML = Array.from({ length: 9 }, (_, i) => `<button type="button" aria-pressed="false" aria-label="${L("Schakelaar", "Switch")} ${i + 1}, ${1 << i}"><i></i><b>${i + 1}</b><small>${1 << i}</small></button>`).join("");
  const dips = [...$("dips").children];
  function dip(a) {
    dips.forEach((k, i) => k.setAttribute("aria-pressed", !!(a & (1 << i))));
    const som = dips.map((_, i) => 1 << i).filter((w) => a & w);
    $("diptekst").textContent = !a ? L("Alles uit is geen geldig adres: DMX begint bij 1.", "All off is not a valid address: DMX starts at 1.")
      : `${som.join(" + ")}${som.length > 1 ? " = " + a : ""}: ${L("adres", "address")} ${a}`;
  }
  $("dipadres").oninput = () => dip(Math.min(511, Math.max(0, Math.round(+$("dipadres").value) || 0)));
  dips.forEach((k, i) => { k.onclick = () => { const a = Math.min(511, Math.max(0, +$("dipadres").value || 0)) ^ (1 << i); $("dipadres").value = a; dip(a); }; });

  // ---- Stroom -------------------------------------------------------------
  const GROEP = 230 * 16;
  function stroom() {
    const w = +document.querySelector("[name=watt]:checked").value, n = +$("aantal").value, p = w * n, past = Math.floor(GROEP / w);
    $("w-aantal").textContent = n;
    $("meter").innerHTML = `<i style="width:${Math.min(100, (p / GROEP) * 100)}%"></i>`;
    $("meter").classList.toggle("vol", p > GROEP);
    const nu = `${getal(p, 0)} W, ${getal(p / 230)} A.`;
    $("stroomtekst").textContent = p > GROEP
      ? nu + L(` Te veel: van deze lampen passen er ${past} op één groep.`, ` Too much: one circuit takes ${past} of these.`)
      : nu + L(` Er is nog ${getal(GROEP - p, 0)} W over, voor alles wat op deze groep zit.`, ` That leaves ${getal(GROEP - p, 0)} W for everything else on this circuit.`);
  }
  $("aantal").oninput = stroom;
  for (const k of alle("[name=watt]")) k.onchange = stroom;

  richting(); kleur(); bundel(); adressen(); dip(+$("dipadres").value); stroom();
})();
