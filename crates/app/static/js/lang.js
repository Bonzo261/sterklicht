"use strict";
// Vertaling van de schermen. De Nederlandse tekst is zelf de sleutel; de
// Engelse staat in en.js. LANG (nl of en) komt van de server (/js/taal.js).
//
//   tx("Opnemen")                 vaste tekst
//   tx`Cue ${n} verwijderen?`     tekst met waarden, in en.js als "Cue {0} verwijderen?"
//   tx("uit", "commando")         zelfde woord, andere betekenis: "uit|commando"
//
// Teksten in de HTML-pagina's worden bij het laden vertaald door translatePage().

const LOCALE = LANG === "en" ? "en-GB" : "nl-NL";
/** Teken voor decimalen op het scherm. Invoer mag altijd met punt of komma. */
const DEC = LANG === "en" ? "." : ",";

const tKey = (s) => s.replace(/\s+/g, " ").trim();

/** Vertaling, met behoud van spaties aan het begin en eind. */
function tLookup(nl, context) {
  if (LANG !== "en") return nl;
  const key = tKey(nl);
  const en = (context && EN[key + "|" + context]) ?? EN[key];
  if (en === undefined) return nl;
  return nl.match(/^\s*/)[0] + en + (key ? nl.match(/\s*$/)[0] : "");
}

function tx(s, ...rest) {
  if (typeof s === "string") return tLookup(s, rest[0]);
  const nl = s.reduce((a, x, i) => a + "{" + (i - 1) + "}" + x);
  return tLookup(nl).replace(/\{(\d+)\}/g, (_, i) => rest[i]);
}

/** Naam van een modus. "4-kanaals" staat zo in de show en blijft daar zo. */
const txMode = (name) => (LANG === "en" ? String(name).replace(/^(\d+)-kanaals$/, "$1-channel") : name);

/** Vertaalt de vaste tekst van de pagina zelf, voordat de scripts hem vullen. */
function translatePage(root = document.documentElement) {
  if (LANG !== "en") return;
  document.documentElement.lang = "en";
  const inline = /^(B|I|EM|STRONG|CODE|BR|A)$/;
  const visit = (e) => {
    for (const a of ["title", "aria-label", "placeholder"]) {
      if (e.getAttribute(a)) e.setAttribute(a, tLookup(e.getAttribute(a)));
    }
    if (/^(SCRIPT|STYLE|PRE)$/.test(e.tagName)) return;
    // Een zin met alleen opmaak erin (<b>, <code>) wordt in zijn geheel vertaald.
    const kids = [...e.querySelectorAll("*")];
    const own = [...e.childNodes].some((n) => n.nodeType === 3 && tKey(n.data));
    if (own && kids.length && kids.every((k) => inline.test(k.tagName) && !k.id)) {
      e.innerHTML = tLookup(e.innerHTML);
      return;
    }
    for (const n of [...e.childNodes]) {
      if (n.nodeType === 3) { if (tKey(n.data)) n.data = tLookup(n.data); }
      else if (n.nodeType === 1) visit(n);
    }
  };
  visit(root);
}
translatePage();

/** De lichttafel staat op een andere taal dan deze pagina: opnieuw laden. */
function langCheck(lang) { if (lang && lang !== LANG) location.reload(); }
