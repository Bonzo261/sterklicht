// Het toneel op de voorpagina: de zes cues van de testshow, met GO en Back.
(() => {
  const $ = (id) => document.getElementById(id);
  // Per cue: kleur en sterkte van horizon (pars), washes, spots en front.
  const CUES = [
    { n: "", naam: "Donker", t: 0, h: ["#0a1aff", 0], w: ["#ff8a2a", 0], s: ["#fff", 0], f: 0 },
    { n: 1, naam: "Vooraf", t: 3, h: ["#1c3dff", 0.55], w: ["#ff8a2a", 0], s: ["#fff", 0], f: 0 },
    { n: 2, naam: "Opkomst", t: 4, h: ["#1c3dff", 0.55], w: ["#ff8a2a", 0.7], s: ["#fff", 0], f: 0.8 },
    { n: 3, naam: "Dialoog", t: 3, h: ["#1c3dff", 0.55], w: ["#ff8a2a", 0.35], s: ["#fff6e0", 0.9], f: 0.8 },
    { n: 4, naam: "Rood", t: 2, h: ["#ff1a12", 0.6], w: ["#ff1a12", 0.6], s: ["#ff2a1c", 0.8], f: 0.4 },
    { n: 5, naam: "Feest", t: 1, h: ["#ff1a12", 0.95], w: ["#ff1a12", 0.6], s: ["#ff2a1c", 0.9], f: 0.15, feest: true, na: 4 },
    { n: 6, naam: "Einde", t: 3, h: ["#1c3dff", 0], w: ["#ff8a2a", 0], s: ["#fff", 0], f: 0 },
  ];
  // Op de Engelse site dezelfde show, met Engelse namen.
  const engels = document.documentElement.lang === "en";
  const T = engels ? { volgende: "Next", vanzelf: ", starts by itself", eind: "End of the list" } : { volgende: "Volgende", vanzelf: ", start vanzelf", eind: "Einde van de lijst" };
  if (engels) ["Dark", "Preshow", "Entrance", "Dialogue", "Red", "Party", "End"].forEach((naam, i) => (CUES[i].naam = naam));
  let nu = 3, klok = null;
  const zet = (klas, kleur, sterkte, t) => {
    for (const e of document.querySelectorAll("#toneel ." + klas)) {
      e.style.transitionDuration = t + "s"; e.style.color = kleur; e.style.opacity = sterkte;
    }
  };
  function toon(i, metTijd) {
    clearTimeout(klok);
    nu = i;
    const c = CUES[i], t = metTijd ? c.t : 0;
    zet("horizon", ...c.h, t); zet("wash", ...c.w, t); zet("spot", ...c.s, t); zet("front", "#ffe9c4", c.f, t);
    $("toneel").classList.toggle("feest", !!c.feest);
    $("cuenr").textContent = c.n || "–"; $("cuenaam").textContent = c.naam;
    const v = CUES[i + 1];
    $("cuevolg").textContent = v ? `${T.volgende}: ${v.n} ${v.naam}${v.na && metTijd ? T.vanzelf : ""}` : T.eind;
    const balk = $("cuebalk");
    balk.style.transition = "none"; balk.style.transform = `scaleX(${t ? 0 : 1})`;
    if (t) { balk.getBoundingClientRect(); balk.style.transition = `transform ${t}s linear`; balk.style.transform = "scaleX(1)"; }
    $("back").disabled = i === 0;
    // Zoals in de testshow: Feest start vanzelf, 4 seconden na Rood.
    if (v && v.na && metTijd) klok = setTimeout(() => toon(i + 1, true), v.na * 1000);
  }
  $("go").onclick = () => toon(nu + 1 < CUES.length ? nu + 1 : 1, true);
  $("back").onclick = () => { toon(Math.max(0, nu - 1), true); clearTimeout(klok); };
  toon(3, false);
})();
