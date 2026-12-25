// De proefjes bij "Podiumverlichting uitgelegd". Elk proefje draait alleen op de
// pagina waar het staat. Werkt in beide talen; de vaste
// teksten staan in de pagina's, hier alleen wat meeverandert.
(() => {
  const $ = (id) => document.getElementById(id), alle = (s) => [...document.querySelectorAll(s)];
  const engels = document.documentElement.lang === "en";
  const L = (nl, en) => (engels ? en : nl);
  const getal = (n, d = 1) => n.toLocaleString(engels ? "en-GB" : "nl-NL", { maximumFractionDigits: d, useGrouping: false });
  const opsomming = (l) => l.length < 2 ? l.join("") : l.slice(0, -1).join(", ") + L(" en ", " and ") + l[l.length - 1];

  // Op een telefoon schuift het menu opzij: laat het hoofdstuk van nu zien.
  const nu = document.querySelector(".leslinks [aria-current]");
  if (nu) nu.parentElement.scrollLeft = nu.offsetLeft - 16;

  // ---- Waar het licht vandaan komt ----------------------------------------
  if ($("richtingtekst")) {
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
    richting();
  }

  // ---- Kleur mengen -------------------------------------------------------
  if ($("kleurtekst")) {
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
    kleur();
  }

  // ---- Bundel -------------------------------------------------------------
  if ($("bundeltekst")) {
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
    bundel();
  }

  // ---- DMX-adressen -------------------------------------------------------
  if ($("adrestekst")) {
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
    adressen();
  }

  // ---- Dipswitches --------------------------------------------------------
  if ($("dips")) {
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
    dip(+$("dipadres").value);
  }

  // ---- Stroom -------------------------------------------------------------
  if ($("stroomtekst")) {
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
    stroom();
  }

  // ---- Kleurtemperatuur ----------------------------------------------------
  if ($("kelvin")) {
    // Benadering van de kleur van een gloeiend voorwerp (Tanner Helland), t.o.v. 4500 K.
    const wit = (k) => {
      const t = k / 100, g = (v) => Math.min(255, Math.max(0, v));
      return [t <= 66 ? 255 : g(329.7 * (t - 60) ** -0.1332), g(t <= 66 ? 99.47 * Math.log(t) - 161.12 : 288.12 * (t - 60) ** -0.0755), t >= 66 ? 255 : g(138.52 * Math.log(t - 10) - 305.04)];
    };
    const midden = wit(4500);
    const kelvin = () => {
      const k = +$("kelvin").value, c = wit(k).map((v, i) => v / midden[i]), hoogst = Math.max(...c);
      $("tint").style.background = `rgb(${c.map((v) => Math.round((255 * v) / hoogst)).join()})`;
      $("w-kelvin").textContent = k + " K";
      $("kelvintekst").textContent = k < 2700 ? L("Zoals kaarslicht of een ver gedimde halogeenlamp.", "Like candlelight or a halogen lamp dimmed right down.")
        : k < 3600 ? L("Warm wit, zoals halogeen in het theater. Vriendelijk voor gezichten.", "Warm white, like halogen in the theatre. Kind to faces.")
        : k < 5000 ? L("Neutraal wit, tussen lamplicht en daglicht in.", "Neutral white, between lamplight and daylight.")
        : k < 6300 ? L("Daglicht. Fris, en op toneel al snel koel.", "Daylight. Fresh, and on stage soon rather cool.")
        : L("Koud wit, zoals een bewolkte dag of een tl-buis.", "Cold white, like an overcast day or a fluorescent tube.");
    };
    $("kelvin").oninput = kelvin;
    kelvin();
  }

  // ---- De lichttafel --------------------------------------------------------
  if ($("tafel")) {
    const DEEL = {
      faders: L("Faders: één lamp, een groep of een heel beeld per schuif. De knop eronder flitst hem aan zolang je drukt.", "Faders: one fixture, a group or a whole look on each. The key below flashes it on while you hold it."),
      master: L("Grandmaster: de baas over alles. Staat hij dicht, dan blijft het donker, wat je ook doet.", "Grandmaster: it rules everything. If it is down the stage stays dark, whatever you do."),
      blackout: L("Blackout: alles meteen donker. Knippert deze knop, dan staat hij waarschijnlijk nog aan.", "Blackout: everything dark at once. If this button is flashing, it is probably still on."),
      go: L("GO speelt de volgende cue, Back gaat er een terug. Tijdens de voorstelling heb je bijna alleen deze nodig.", "GO plays the next cue, Back goes one back. During the show you need almost nothing else."),
      scherm: L("Scherm: hier zie je welke lampen aan staan, welke je hebt gekozen en welke cue loopt. Onderin staat vaak wat je hebt getypt.", "Screen: shows which fixtures are on, which you have selected and which cue is running. What you typed is often at the bottom."),
      toetsen: L("Cijfertoetsen: typ de lampnummers, dan @ of At, dan de sterkte. 1 thru 3 @ 70 zet lamp 1 tot en met 3 op 70%.", "Number keys: type the fixture numbers, then @ or At, then the level. 1 thru 3 @ 70 sets fixtures 1 to 3 to 70%."),
    };
    const delen = alle("#tafel .deel");
    const wijs = (deel) => {
      delen.forEach((d) => d.setAttribute("aria-pressed", d === deel));
      $("tafeltekst").textContent = DEEL[deel.dataset.deel];
    };
    for (const d of delen) {
      d.onclick = () => wijs(d);
      d.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); wijs(d); } };
    }
    wijs(delen.find((d) => d.dataset.deel === "master"));
  }

  // ---- Filters per scène ----------------------------------------------------
  if ($("filterscenes")) {
    const knoppen = alle("#filterscenes button"), lagen = alle("#filterkop i");
    const kies = (knop) => {
      knoppen.forEach((k) => k.setAttribute("aria-pressed", k === knop));
      knop.dataset.kleur.split(",").forEach((k, i) => (lagen[i].style.background = k));
      const [a, b, c] = knop.dataset.naam.split(",");
      $("filtertekst").textContent = (a === b ? L(`Front: ${a} van beide kanten.`, `Front: ${a} from both sides.`) : L(`Front: ${a} van links, ${b} van rechts.`, `Front: ${a} from the left, ${b} from the right.`)) + " " + L("Tegenlicht", "Back light") + `: ${c}.`;
    };
    knoppen.forEach((k) => (k.onclick = () => kies(k)));
    kies(knoppen[0]);
  }

  // ---- Lichtplan -----------------------------------------------------------
  if ($("plan")) {
    const X = [110, 240, 370], RIJ = [{ y: 262, lampY: 352, eerste: 1 }, { y: 190, lampY: 228, eerste: 11 }];
    const vakken = [0, 1, 2, 3, 4, 5].map((i) => {
      const r = RIJ[i < 3 ? 0 : 1], k = i % 3, x = X[k];
      return { x, y: r.y, voor: [0, 1].map((n) => ({ nr: r.eerste + k * 2 + n, x: x + (n ? 50 : -50), y: i < 3 ? r.lampY : 300 })), achter: { nr: 21 + k, x, y: 96 } };
    });
    // De achterste vakken krijgen hun front van trek 1, net voor het toneel.
    const lampen = [...vakken.flatMap((v) => v.voor), ...vakken.slice(0, 3).map((v) => v.achter)];
    const naam = [L("links voor", "front left"), L("midden voor", "front centre"), L("rechts voor", "front right"), L("links achter", "back left"), L("midden achter", "back centre"), L("rechts achter", "back right")];
    const buis = (y, t) => `<path d="M34 ${y}H446" stroke="#6b707c" stroke-width="4"/><text x="34" y="${y - 12}" class="klein">${t}</text>`;
    $("plan").setAttribute("aria-label", L("Plattegrond van een toneel met zes vakken en vijftien lampen, het publiek onderaan", "Floor plan of a stage with six areas and fifteen fixtures, audience at the bottom"));
    $("plan").innerHTML = `<rect x="44" y="70" width="392" height="230" fill="#1c1f28"/><path d="M44 72H436" stroke="#4d7dff" stroke-width="5"/><text x="240" y="54" text-anchor="middle" class="klein">${L("achterdoek", "backcloth")}</text>
      ${vakken.map((v, i) => `<g class="vak" data-vak="${i}" role="button" tabindex="0" aria-label="${L("Vak", "Area")} ${i + 1}, ${naam[i]}"><rect x="${v.x - 63}" y="${v.y - 34}" width="126" height="68" rx="4"/><text x="${v.x}" y="${v.y + 8}" text-anchor="middle" class="kopje">${i + 1}</text></g>`).join("")}
      <g id="planbundels"></g>${buis(96, "")}<text x="34" y="122" class="klein">${L("Trek 2", "Bar 2")}</text>${buis(300, "")}${buis(352, "")}<text x="34" y="330" class="klein">${L("Trek 1", "Bar 1")}</text><text x="34" y="383" class="klein">${L("Zaalbrug", "FOH bridge")}</text><text x="240" y="394" text-anchor="middle" class="klein">${L("publiek", "audience")}</text>
      ${lampen.map((l) => `<g class="planlamp" data-nr="${l.nr}"><circle cx="${l.x}" cy="${l.y}" r="13"/><text x="${l.x}" y="${l.y + 5}" text-anchor="middle">${l.nr}</text></g>`).join("")}`;
    const plan = (i) => {
      const v = vakken[i], bij = [...v.voor, v.achter];
      alle(".vak").forEach((g, n) => g.classList.toggle("aan", n === i));
      alle(".planlamp").forEach((g) => g.classList.toggle("aan", bij.some((l) => l.nr === +g.dataset.nr)));
      $("planbundels").innerHTML = bij.map((l) => {
        const dx = v.x - l.x, dy = v.y - l.y, n = Math.hypot(dx, dy) || 1, px = (-dy / n) * 34, py = (dx / n) * 34;
        return `<path d="M${l.x} ${l.y}L${v.x + px} ${v.y + py}L${v.x - px} ${v.y - py}Z" fill="${l === v.achter ? "#8fb0ff" : "#ffed00"}" opacity=".3"/>`;
      }).join("");
      $("plantekst").textContent = L(`Vak ${i + 1}, ${naam[i]}: lamp ${v.voor[0].nr} en ${v.voor[1].nr} schuin van voren, lamp ${v.achter.nr} van achteren.`, `Area ${i + 1}, ${naam[i]}: fixtures ${v.voor[0].nr} and ${v.voor[1].nr} from the front at an angle, fixture ${v.achter.nr} from behind.`);
    };
    alle(".vak").forEach((g, i) => { g.onclick = () => plan(i); g.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); plan(i); } }; });
    plan(1);
  }

  // ---- Gewicht op de trek --------------------------------------------------
  if ($("draagt")) {
    const LAMPEN = { "g-par": 3, "g-spot": 8, "g-mh": 20 }, ERBIJ = 1.5;
    const gewicht = () => {
      let kg = 0;
      for (const i in LAMPEN) { const n = +$(i).value; $("w-" + i).textContent = n; kg += n * (LAMPEN[i] + ERBIJ); }
      const mag = Math.max(1, +$("draagt").value || 1);
      $("gewichtmeter").innerHTML = `<i style="width:${Math.min(100, (kg / mag) * 100)}%"></i>`;
      $("gewichtmeter").classList.toggle("vol", kg > mag);
      $("gewichttekst").textContent = kg > mag
        ? L(`${getal(kg)} kg: ${getal(kg - mag)} kg te zwaar. Haal er lampen af of verdeel ze over een andere trek.`, `${getal(kg)} kg: ${getal(kg - mag)} kg too heavy. Take fixtures off or move some to another bar.`)
        : L(`${getal(kg)} kg van de ${getal(mag)} kg.`, `${getal(kg)} kg out of ${getal(mag)} kg.`);
    };
    for (const i of [...Object.keys(LAMPEN), "draagt"]) $(i).oninput = gewicht;
    gewicht();
  }

  // ---- IP-adressen ---------------------------------------------------------
  if ($("ip-pc")) {
    const lees = (s) => { const d = s.trim().split("."); return d.length === 4 && d.every((x) => /^\d{1,3}$/.test(x) && +x < 256) ? d.map(Number) : null; };
    const ip = () => {
      const pc = lees($("ip-pc").value), node = lees($("ip-node").value), n = +document.querySelector("[name=masker]:checked").value / 8;
      const zelfde = pc && node && pc.slice(0, n).join() === node.slice(0, n).join();
      const goed = zelfde && pc.join() !== node.join();
      $("iptekst").classList.toggle("mis", !goed);
      $("ip-goed").disabled = !!goed || !node;
      $("iptekst").textContent = !pc || !node ? L("Een IP-adres bestaat uit vier getallen van 0 tot en met 255, met punten ertussen.", "An IP address is four numbers from 0 to 255, separated by dots.")
        : goed ? L("Goed: de computer en de node zitten in hetzelfde netwerk.", "Good: the computer and the node are in the same network.")
        : zelfde ? L("Twee keer hetzelfde adres. Geef een van de twee een ander laatste getal.", "The same address twice. Give one of them a different last number.")
        : L(`Ze zien elkaar niet: bij dit masker ${n === 1 ? "moet het eerste getal" : `moeten de eerste ${n} getallen`} gelijk zijn.`, `They cannot see each other: with this mask the first ${n === 1 ? "number" : n + " numbers"} must be the same.`);
    };
    $("ip-pc").oninput = $("ip-node").oninput = ip;
    for (const k of alle("[name=masker]")) k.onchange = ip;
    $("ip-goed").onclick = () => { const d = lees($("ip-node").value); d[3] = d[3] === 10 ? 11 : 10; $("ip-pc").value = d.join("."); ip(); };
    ip();
  }

  // ---- Modus in de patch en op de lamp --------------------------------------
  if ($("modustekst")) {
    const MODI = { 4: ["r", "g", "b", "w"], 6: ["dim", "r", "g", "b", "w", "strobe"] };
    const KANAAL = { dim: L("Dimmer", "Dimmer"), r: L("Rood", "Red"), g: L("Groen", "Green"), b: L("Blauw", "Blue"), w: L("Wit", "White"), strobe: L("Flits", "Strobe") };
    const KLEUR = { "": L("donker", "dark"), r: L("rood", "red"), g: L("groen", "green"), b: L("blauw", "blue"), w: L("wit", "white"), rg: L("geel", "yellow"), rb: L("magenta", "magenta"), gb: L("cyaan", "cyan"), rw: L("roze", "pink"), gw: L("lichtgroen", "pale green"), bw: L("lichtblauw", "pale blue") };
    const keuze = (n) => document.querySelector(`[name=${n}]:checked`).value;
    const modus = () => {
      const wil = keuze("m-kleur"), patch = MODI[keuze("m-patch")], lamp = MODI[keuze("m-lamp")];
      const stuur = patch.map((k) => (k === "dim" || k === wil ? 255 : 0)), krijgt = {};
      lamp.forEach((k, i) => { krijgt[k] = stuur[i] || 0; });
      const aan = lamp.includes("dim") && !krijgt.dim ? "" : ["r", "g", "b", "w"].filter((k) => krijgt[k]).join("");
      const rgb = [..."rgb"].map((k) => (aan.includes(k) || aan === "w" ? 255 : aan.includes("w") ? 150 : 0));
      for (const i of ["m-bundel", "m-vlek"]) $(i).setAttribute("fill", aan ? `rgb(${rgb.map((v) => v || 40).join()})` : "transparent");
      $("m-kanalen").innerHTML = `<b></b><b>${L("Tafel stuurt", "Desk sends")}</b><b>${L("Lamp leest", "Fixture reads")}</b>` + Array.from({ length: Math.max(patch.length, lamp.length) }, (_, i) =>
        `<span>${i + 1}</span><span class="${stuur[i] ? "vol" : ""}">${patch[i] ? `${KANAAL[patch[i]]} ${stuur[i]}` : "–"}</span><span class="${stuur[i] && lamp[i] ? "vol" : ""}">${lamp[i] ? `${KANAAL[lamp[i]]} ${krijgt[lamp[i]]}` : "–"}</span>`).join("");
      const gelijk = patch === lamp, t = $("modustekst");
      t.classList.toggle("mis", !gelijk);
      const krijg = KLEUR[aan] || aan;
      t.textContent = gelijk ? L("Dezelfde modus: de lamp doet wat je vraagt.", "Same mode: the fixture does what you ask.")
        : aan === wil ? L(`De lamp wordt toevallig ${krijg}, maar bij een andere kleur gaat het mis.`, `The fixture happens to turn ${krijg}, but another colour will go wrong.`)
        : aan ? L(`Je vraagt ${KLEUR[wil]}, maar de lamp wordt ${krijg}.`, `You ask for ${KLEUR[wil]}, but the fixture turns ${krijg}.`)
        : L(`Je vraagt ${KLEUR[wil]}, maar de lamp blijft donker.`, `You ask for ${KLEUR[wil]}, but the fixture stays dark.`);
    };
    for (const k of alle("[name=m-kleur], [name=m-patch], [name=m-lamp]")) k.onchange = modus;
    modus();
  }

  // ---- Licht stellen --------------------------------------------------------
  if ($("steltekst")) {
    const HOOFD = [140, 148], MUUR = 78, RAND = 48;
    const stel = () => {
      const [x, y, r, m, z] = ["x", "y", "r", "m", "s"].map((k) => +$("v-" + k).value);
      const snij = x - r + (m / 100) * r * 1.2;
      $("w-v-x").textContent = $("w-v-y").textContent = "";
      $("w-v-r").textContent = $("w-v-s").textContent = "";
      $("w-v-m").textContent = m + "%";
      for (const [k, w] of [["cx", x], ["cy", y], ["r", r]]) $("v-licht").setAttribute(k, w);
      $("v-snij").setAttribute("x", m ? snij : -100); $("v-snij").setAttribute("width", 700);
      $("v-blur").setAttribute("stdDeviation", z);
      if (z) $("v-zacht").setAttribute("filter", "url(#v-vaag)"); else $("v-zacht").removeAttribute("filter");
      const afstand = Math.hypot(x - HOOFD[0], y - HOOFD[1]), afgesneden = m && snij > HOOFD[0] - 14;
      const fout = afgesneden ? L("Het mes snijdt nu het gezicht weg. Trek het wat terug.", "The shutter now cuts off the face. Pull it back a little.")
        : afstand > r - 10 ? L("Het gezicht staat in het donker. Schuif de lichtvlek naar het hoofd.", "The face is in the dark. Move the pool of light to the head.")
        : afstand > r * .45 ? L("Het gezicht zit aan de rand van de bundel. Richt het midden hoger of meer opzij.", "The face is at the edge of the beam. Aim the centre higher or more to the side.")
        : y - r < RAND - 4 ? L("Er valt licht op de rand boven het toneel. Maak de vlek kleiner of richt iets lager.", "Light spills on the border above the stage. Make the pool smaller or aim a little lower.")
        : Math.max(x - r, m ? snij : -100) < MUUR - 3 ? L("Het gezicht is goed, maar er valt licht op de muur. Snijd het weg met het linkermes.", "The face is right, but light spills on the wall. Cut it off with the left shutter.") : "";
      $("steltekst").classList.toggle("mis", !!fout);
      $("steltekst").textContent = fout || (z < 3 ? L("Precies goed gericht. Maak de rand nu nog wat zachter.", "Aimed exactly right. Now soften the edge a little.") : L("Goed gesteld: gezicht in het midden, muur donker en een zachte rand.", "Well focused: face in the centre, wall dark and a soft edge."));
    };
    for (const k of ["x", "y", "r", "m", "s"]) $("v-" + k).oninput = stel;
    stel();
  }
})();
