// Zoeken in de handleiding. De tekst (zoek.json) wordt pas opgehaald als je
// het zoekvak gebruikt.
(() => {
  const vak = document.getElementById("zoek"), uit = document.getElementById("zoekuit"), op = document.getElementById("inhoudsopgave");
  if (matchMedia("(max-width: 900px)").matches && !document.querySelector(".begin")) op.open = false;
  const engels = document.documentElement.lang === "en";
  let data = null;
  const laad = async () => (data ||= await (await fetch("zoek.json")).json());
  const el = (t, tekst, klas) => { const e = document.createElement(t); e.textContent = tekst; if (klas) e.className = klas; return e; };
  async function zoek() {
    const woorden = vak.value.toLowerCase().split(/\s+/).filter((w) => w.length > 1);
    uit.hidden = !woorden.length; op.hidden = !!woorden.length;
    if (!woorden.length) return;
    let lijst;
    try { lijst = await laad(); } catch { uit.replaceChildren(el("p", engels ? "Search isn't working right now. Pick a chapter below." : "Zoeken lukt nu niet. Kies een hoofdstuk hieronder.")); op.hidden = false; return; }
    const punten = (s) => {
      const kop = (s.p + " " + s.k).toLowerCase(), t = s.t.toLowerCase();
      let n = 0;
      for (const w of woorden) { const a = kop.includes(w), b = t.split(w).length - 1; if (!a && !b) return 0; n += (a ? 20 : 0) + Math.min(b, 5); }
      return n;
    };
    const raak = lijst.map((s) => [punten(s), s]).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 12);
    uit.replaceChildren(el("p", raak.length ? "" : `${engels ? "Nothing found for" : "Niets gevonden voor"} "${vak.value}".`), ...raak.map(([, s]) => {
      const a = document.createElement("a"); a.href = s.u;
      const i = Math.max(0, s.t.toLowerCase().indexOf(woorden[0]) - 40);
      a.append(el("strong", s.k ? `${s.p}: ${s.k}` : s.p), el("span", (i ? "…" : "") + s.t.slice(i, i + 110) + "…"));
      return a;
    }));
  }
  vak.addEventListener("input", zoek);
  vak.form.addEventListener("submit", (e) => { e.preventDefault(); const a = uit.querySelector("a"); if (a) a.click(); });
})();
