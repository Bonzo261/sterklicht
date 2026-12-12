# Systeemeisen: hoe ze gemeten zijn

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
node tools/meten.js 8 prog 20   # universes, tabblad (play, prog, stage of -), seconden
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
- **Live licht met honderden lampen is zwaar** zonder grafische
  versnelling: bij 2 universes al een volle kern, bij 8 universes haalde het
  scherm maar zo'n 8 beelden per seconde. Met een gewone ingebouwde grafische
  chip gaat het beter, maar Live licht met heel veel lampen blijft het
  zwaarste scherm. Met een kleine rig (zoals de testshow) merk je er niets
  van.
- **Netwerk:** 8 universes met 44 verversingen per seconde is ongeveer
  1,5 Mbit/s. Elk bekabeld netwerk kan dat; wifi raden we niet aan voor DMX.
