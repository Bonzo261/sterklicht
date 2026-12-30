// Verdeelt docs/handleiding.md over de pagina's van de website.
//
// `koppen` zijn de koppen (## of ###) uit de handleiding die samen één pagina
// vormen; de eerste bepaalt de plek, `titel` is de naam op de site. Een nieuwe
// kop die hier niet staat, komt vanzelf als eigen pagina onder "Meer".
//
// `film`: een filmpje bovenaan de pagina: video/les-<slug>.mp4 met een beeld
// (.webp) van dezelfde naam, Engels in video/en/. `duur` is de lengte in seconden.
//
// `na`: deze functie kwam na die versie. Zolang dat de nieuwste release is,
// staat er "vanaf de volgende versie" bij.
module.exports = [
  { groep: "Beginnen", lijst: [
    { slug: "installeren", titel: "Installeren", film: { naam: "Sterklicht installeren", duur: 96 }, koppen: ["Installeren"] },
    { slug: "starten", titel: "Starten en stoppen", film: { naam: "Starten en de testshow", duur: 92 }, koppen: ["Starten", "Werken met Sterklicht"], beeld: "welkom", alt: "Het welkomstscherm: verder met de vorige show, nieuwe show, testshow of show openen" },
    { slug: "testshow", titel: "De testshow", koppen: ["Testshow"], beeld: "toneel-3", alt: "De testshow op het tabblad Toneel, met Live licht aan" },
    { slug: "demoshow", titel: "De demoshow", film: { naam: "De demoshow", duur: 108 }, koppen: ["Demoshow"], na: "0.8.0" },
    { slug: "scherm", titel: "Het scherm", film: { naam: "Het scherm", duur: 86 }, koppen: ["De indeling van het scherm"] },
  ] },
  { groep: "DMX aansluiten", lijst: [
    { slug: "netwerk", titel: "Art-Net en sACN", film: { naam: "DMX aansluiten", duur: 62 }, koppen: ["Netwerk kiezen", "Nummering"], beeld: "es-net", smal: true, alt: "Het venster DMX-uitgangen, met Art-Net, sACN en USB-DMX-adapters" },
    { slug: "usb-dmx", titel: "USB-DMX-adapter", film: { naam: "USB-DMX-adapter", duur: 102 }, koppen: ["USB-DMX-adapter (zonder node)"] },
    { slug: "nodes", titel: "Art-Net-nodes instellen", film: { naam: "Art-Net-nodes instellen", duur: 98 }, koppen: ["Art-Net-nodes vinden en instellen"] },
    { slug: "rdm", titel: "RDM", film: { naam: "RDM", duur: 102 }, koppen: ["RDM: lampen op afstand vinden en instellen"] },
  ] },
  { groep: "Show maken", lijst: [
    { slug: "patch", titel: "Patch", film: { naam: "Lampen patchen", duur: 86 }, koppen: ["Patch"], beeld: "patch", alt: "Het tabblad Patch met de lampen van de testshow" },
    { slug: "gdtf-mvr", titel: "GDTF en MVR", film: { naam: "GDTF en MVR", duur: 102 }, koppen: ["GDTF en MVR"], na: "0.8.0" },
    { slug: "toneel", titel: "Toneel en Live licht", film: { naam: "Toneel en Live licht", duur: 78 }, koppen: ["Toneel"], beeld: "toneel", alt: "Het tabblad Toneel: bovenaanzicht met de bundels van de lampen" },
    { slug: "programmeren", titel: "Programmeren", film: { naam: "Programmeren", duur: 88 }, koppen: ["Programmeren"], beeld: "programmeren", alt: "Het tabblad Programmeren met vier washes geselecteerd en het kleurenwiel" },
    { slug: "effecten", titel: "Effecten", film: { naam: "Effecten", duur: 74 }, koppen: ["Effecten"], beeld: "effecten", smal: true, alt: "De knoppen voor effecten op intensiteit, kleur, positie en beam" },
    { slug: "muziek", titel: "Effecten op muziek", film: { naam: "Effecten op muziek", duur: 82 }, koppen: ["Effecten op muziek"], na: "0.8.0" },
    { slug: "pixels", titel: "Ledstrips en ledbars", film: { naam: "Ledstrips en ledbars", duur: 96 }, koppen: ["Pixels: ledstrips en ledbars"], na: "0.8.0" },
    { slug: "beelden", titel: "Foto's en GIF's", film: { naam: "Foto's en GIF's", duur: 90 }, koppen: ["Foto's en GIF's"], na: "0.8.0" },
    { slug: "rook", titel: "Rook en haze", film: { naam: "Rook en haze", duur: 88 }, koppen: ["Rook en haze"] },
  ] },
  { groep: "Spelen", lijst: [
    { slug: "afspelen", titel: "Afspelen en cues", film: { naam: "Show draaien", duur: 78 }, koppen: ["Afspelen"], beeld: "afspelen", alt: "Het tabblad Afspelen met de cuelijst en de knop GO" },
    { slug: "tijdcode", titel: "Tijdcode en tijdstip", film: { naam: "Tijdcode en tijdstip", duur: 106 }, koppen: ["Tijdcode en tijdstip"], na: "0.7.2" },
    { slug: "macros", titel: "Macro's", film: { naam: "Macro's", duur: 92 }, koppen: ["Macro's"], beeld: "macro-maken", alt: "Een macro met drie stappen", na: "0.7.2" },
    { slug: "faders", titel: "Faders en submasters", film: { naam: "Faders en submasters", duur: 104 }, koppen: ["Faders"], beeld: "faders", alt: "Het tabblad Faders met submasters en de grandmaster" },
    { slug: "uitvoer", titel: "Uitvoer en kanalen", film: { naam: "Uitvoer en kanalen", duur: 86 }, koppen: ["Uitvoer", "Kanalen"], beeld: "uitvoer", alt: "Het tabblad Uitvoer met alle DMX-kanalen" },
  ] },
  { groep: "Panelen en tablet", lijst: [
    { slug: "bcf2000", titel: "Behringer BCF2000", film: { naam: "Behringer BCF2000", duur: 102 }, koppen: ["Behringer BCF2000"], beeld: "bcf2000", alt: "De tekening van de BCF2000 in Beheer, met de functie bij elk element" },
    { slug: "midicon", titel: "Elation MIDIcon", film: { naam: "Elation MIDIcon", duur: 102 }, koppen: ["Elation MIDIcon"], beeld: "midicon", alt: "De tekening van de MIDIcon in Beheer, met de functie bij elk element" },
    { slug: "stream-deck", titel: "Elgato Stream Deck", film: { naam: "Stream Deck", duur: 74 }, koppen: ["Elgato Stream Deck"], beeld: "streamdeck", smal: true, alt: "De knoppen van de Stream Deck zoals je ze in Beheer indeelt" },
    { slug: "midi", titel: "Andere MIDI-apparaten", film: { naam: "Andere MIDI-apparaten", duur: 82 }, koppen: ["Andere MIDI-apparaten"] },
    { slug: "triggers", titel: "OSC en MIDI Show Control", film: { naam: "OSC en MIDI Show Control", duur: 104 }, koppen: ["Tijdcode en triggers", "OSC-apps op een tablet"], na: "0.7.2" },
    { slug: "tablet", titel: "Tablet of telefoon", film: { naam: "Tablet koppelen", duur: 78 }, koppen: ["Tablet of telefoon"], beeld: "tablet-cues", smal: true, alt: "Het scherm Cues op een telefoon, met een grote knop GO" },
    { slug: "android", titel: "Android-app", film: { naam: "De Android-app", duur: 92 }, koppen: ["Android-app"], beeld: "android", smal: true, alt: "Het beginscherm van de Android-app: show kiezen, lampen aansturen en nodes kiezen", na: "0.9.0" },
  ] },
  { groep: "Beheer", lijst: [
    { slug: "bewaren", titel: "Show bewaren en back-ups", film: { naam: "Show bewaren", duur: 80 }, koppen: ["De show bewaren"] },
    { slug: "schermen", titel: "Meerdere schermen", film: { naam: "Meerdere schermen", duur: 78 }, koppen: ["Meerdere schermen"] },
    { slug: "reservecomputer", titel: "Reservecomputer", film: { naam: "Reservecomputer", duur: 126 }, koppen: ["Reservecomputer"], na: "0.8.0" },
    { slug: "updates", titel: "Beheer en updates", film: { naam: "Beheer en updates", duur: 78 }, koppen: ["Beheer", "Updates"] },
    { slug: "opties", titel: "Opties bij het starten", film: { naam: "Opties bij het starten", duur: 80 }, koppen: ["Opties"] },
  ] },
];
