# Systeemeisen: hoe ze gemeten zijn

[English version](system-requirements.en.md)

De eisen zelf staan in de [README](../README.md#systeemeisen). Hier staat hoe
ze tot stand kwamen, zodat de meting na grote wijzigingen te herhalen is.

## De meetshow

`build_large` in `crates/app/src/testshow.rs` maakt per universe een volle
rig van 468 kanalen: 8 spots (11 kanalen), 8 washes (15), 40 LED-pars (RGBW)
en 100 dimmers, samen 156 lampen per universe. Alle lampen staan op het
toneel. Cue 1 zet alles aan, met op elke lamp een lopend effect (cirkel op
de spots, chase op washes en dimmers, regenboog op de pars). Dat is zwaarder
dan een gewone voorstelling: daar lopen zelden op alle lampen tegelijk
effecten.

Ter vergelijking is ook de gewone testshow gemeten (23 lampen, 1 universe).

## Zo meet je

```sh
cargo build --release -p sterklicht
MEETSHOW_DIR=/tmp/meet cargo test --release -p sterklicht meetshows -- --ignored
node tools/meten.js 8 prog 20   # show (1, 2, 4, 8, 16, demo, pixels), tabblad (play, prog, stage, 3d of -), seconden
STERKLICHT=/pad/naar/oude/sterklicht node tools/meten.js 8 prog 20   # andere versie, om te vergelijken
cargo test --release -p sterklicht rekentijd -- --ignored --nocapture   # alleen het rekenen, per frame
KWALITEIT=laag node tools/meten.js 8 stage 20   # Live licht op Laag
LIVELICHT_GL=1 node tools/meten.js 8 stage 20   # Live licht altijd via WebGL
LIVE=0 node tools/meten.js 8 stage 20           # Toneel zonder Live licht
```

Het script start Sterklicht met de meetshow (Art-Net naar 127.0.0.1, 44
verversingen per seconde), opent de bedienpagina in Chromium op Full HD,
drukt GO en meet na de fade het processorgebruik en het geheugen van
Sterklicht en van de browser. Werkt op Linux, met Playwright.

## Uitkomst (12 december 2026)

Gemeten op een Linux-machine met een Intel Xeon van 2,3 GHz (4 kernen),
Chromium zonder grafische kaart (alles in software getekend, dus de
ongunstigste situatie voor het scherm). Processor: 100% = één kern helemaal
bezig.

| | Lampen | Sterklicht | Sterklicht geheugen | Scherm: Afspelen | Scherm: Programmeren | Scherm: Toneel met Live licht | Geheugen scherm |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Testshow | 23 | 0,6% | 33 MB | – | 2,5% | 2% | 470 MB |
| 2 universes | 312 | 1,9% | 34 MB | 5% | 22% | 100% | 500–560 MB |
| 4 universes | 624 | 3,1% | 37 MB | 6% | 32% | 175–195% | 525–610 MB |
| 8 universes | 1248 | 7% | 40 MB | 10% | 44% | 245% | 530–715 MB |

Wat dit zegt:

- **De lichtberekening en de DMX-uitvoer zijn licht.** Ook bij 8 volle
  universes met effecten gebruikt Sterklicht zelf minder dan een tiende van
  één kern en ongeveer 40 MB. De uitvoer loopt in een eigen thread en hapert
  niet als het scherm het druk heeft.
- **Het scherm bepaalt de eisen.** Het programmavenster (WebView2 op Windows,
  WebKitGTK op Linux) gebruikt ongeveer een halve GB geheugen; elk extra
  scherm is een extra venster en kost meer.
- **Live licht met honderden lampen was zwaar** (de kolom hierboven is de
  oude versie, met een SVG-driehoek per lamp). Zie hieronder hoe het nu is.
- **Netwerk:** 8 universes met 44 verversingen per seconde is ongeveer
  1,5 Mbit/s. Elk bekabeld netwerk kan dat; wifi raden we niet aan voor DMX.

## Live licht, na de verbetering

Live licht staat nu op een canvas onder het toneel: via de grafische chip
(WebGL) als die er is, anders gewoon met de processor. Het wordt alleen
opnieuw getekend als er iets verandert, en hooguit zo vaak als de kwaliteit
toestaat (Laag 6, Normaal 30, Hoog 60 keer per seconde). De uitvoer komt 10
keer per seconde binnen, dus met lopende effecten wordt er in de praktijk 10
keer per seconde getekend (op Laag 6). De lampen zelf (de SVG erboven)
worden alleen nog bijgewerkt als hun kleur, stand of selectie verandert.

Dezelfde machine en meetshow, scherm Toneel:

| | Zonder Live licht | Live licht, oud | Live licht Normaal | Live licht Laag |
| --- | ---: | ---: | ---: | ---: |
| 2 universes | 22% | 100% | 26% | 22% |
| 4 universes | – | 175–195% | 35% | 32% |
| 8 universes | 58% | 245% | 62% | 55% |

Op deze machine is er geen grafische chip: Chromium heeft dan alleen
WebGL in software (SwiftShader), en dat is trager dan het gewone canvas
(8 universes: 90% tegen 62%). Sterklicht herkent zo'n software-WebGL en
gebruikt dan het canvas. Met een echte grafische chip doet die het tekenen
en kost Live licht de processor bijna niets.

Wat overblijft is vooral het bijwerken van de lampen zelf op het toneel
(1248 lampen bij 8 universes). Live licht kost er nu weinig bovenop; op
Laag zelfs niets meetbaars.

## Rekenwerk, na de verbetering van 24 december 2026

`pixels` is 16 universes vol ledstrips (2720 pixels) met een regenboog over
alle pixels. Oud en nieuw zijn na elkaar op dezelfde machine gemeten (Linux, 4
kernen, zonder grafische chip); de getallen zijn niet te vergelijken met de
tabellen hierboven, want dat was een andere machine en een oudere versie.

| | Oud | Nieuw |
| --- | ---: | ---: |
| Sterklicht, 8 universes | 12% | 6% |
| Sterklicht, 16 universes | 34% | 11% |
| Sterklicht, 16 universes ledstrips | 24% | 11% |
| Scherm Programmeren, 8 universes | 50% | 21% |
| Scherm Toneel met Live licht, 8 universes | 72% | 66% |

- Een effect onthoudt welke lampen meedoen en waar ze in de rij staan, tot de
  show of het effect verandert. Eerder werd dat elk frame opnieuw opgezocht.
- De schermen krijgen het frame dat net naar buiten ging in plaats van een
  eigen berekening. Kijkt er niemand mee, dan wordt er niets voor uitgerekend.
- Programmeren werkt alleen bij wat verandert en in beeld is.
- 3D houdt lampen die stilstaan op een eigen lichtkaart. Bewegen er in de
  demoshow 4 lampen, dan kost het licht op vloer, achterdoek en decor 16 ms in
  plaats van 261 ms per beeld (zonder grafische chip). Bewegen alle lampen, dan
  blijft het even zwaar.
