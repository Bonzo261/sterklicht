<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-original.png" alt="Sterklicht" width="380">
  </picture>
</p>

<p align="center">
  <b>Lichttafel-software voor kleine theaterproducties.</b><br>
  Voor Windows en Linux, met touchscreens, een tablet, een Behringer BCF2000, een Elation MIDIcon en een Elgato Stream Deck.
</p>

<p align="center">
  <b>Nederlands</b> · <a href="README.en.md">English</a>
</p>

![Sterklicht: het scherm Programmeren](docs/img/programmeren.png)

Sterklicht is gemaakt voor een voorstelling met één operator en 1 tot 4
universes (het kan er 16 aan). Het programma draait op een gewone pc of laptop
en stuurt DMX via Art-Net of sACN naar je nodes, of rechtstreeks via een
USB-DMX-adapter. Het werkt zoals een grote lichttafel (commandoregel,
programmer, cuelijst met tracking), maar zonder dikke handleiding: met de
**?**-knop zie je op elk scherm wat een knop doet. Het programma is er in het
Nederlands en het Engels.

## Wat het kan

**Opbouwen**
- Patch met de ingebouwde [Open Fixture Library](https://open-fixture-library.org): honderden armaturen, ook moving heads, doorzoekbaar op merk, naam, soort en aantal kanalen. Eigen armaturen maak je zelf.
- Profielen van fabrikanten (GDTF) en complete lichtplannen (MVR, uit bijvoorbeeld Vectorworks of grandMA3) inlezen en opslaan.
- Toneel in bovenaanzicht met trekken, bruggen en torens, en **Live licht**: zie waar het licht valt, in kleur.
- **3D-weergave** van het toneel met bundels, gobo's, decor en schaduw, live mee met cues en effecten. Moving heads richt je door een plek aan te tikken.
- Patchlijst afdrukken met adressen, DIP-switches en plattegrond.
- **RDM**: lampen op afstand vinden, laten knipperen (identify) en hun adres, modus en naam instellen, via een Art-Net-node of Enttec DMX USB Pro met RDM.

**Programmeren**
- Commandoregel (`1 thru 4 @ 70`), keypad, tegels of lijst met kleurcode, en een encoderbalk.
- Groepen en presets als tegels; presets by reference: pas je een preset aan, dan veranderen alle cues mee.
- Tabblad **Presets**: groepen, kleur, positie en beam in rasters met vaste plekken.
- Kleurenwiel, Lee-filterkleuren, pan/tilt-vlak.
- Ledstrips en ledbars met een eigen kleur per pixel, en effecten die eroverheen lopen.
- Effecten: golven (sinus, zaagtand, …) en stappen-chases, in cues en op submasters, ook op de maat van de muziek.
- Foto's, GIF's en video's over je lampen en ledstrips.
- **Oops**: tot 50 stappen ongedaan maken.

**Spelen**
- Cuelijst met tracking, fade in/uit en delay, GO / Back / Pause, cues bewerken in de lijst.
- Cues op tijdcode (MTC, LTC, Art-Net) of op een tijdstip, en starten via OSC of MIDI Show Control.
- Submasters, grandmaster en blackout, ook op de speelbalk onderaan elk scherm.
- Reservecomputer: een tweede computer loopt mee en neemt het licht over als de eerste uitvalt.
- Macro's: meerdere handelingen met wachttijden onder één knop, ook op de Stream Deck, MIDIcon, BCF2000 en tablet.
- Rook en haze als aparte laag, met noodstop.

**Bediening**
- 1 tot 3 (touch)schermen, elk met eigen tabbladen; werkstanden Opbouwen / Programmeren / Spelen en opgeslagen weergaven.
- Behringer BCF2000 met motorfaders (kanalen, of submasters en grandmaster).
- Elation MIDIcon: faders, knoppen, pads en wielen met een standaardindeling; elk element een eigen functie te geven.
- Elgato Stream Deck zonder de Elgato-software: pagina's met GO, masters, groepen en presets; de knoppen tonen live wat er gebeurt.
- Andere MIDI-apparaten: knoppen en faders leren voor GO, masters, effecten en rook.
- Tablet of telefoon als afstandsbediening (koppelen met een code), via `http://sterklicht.local:8080`, ook met een schermvullend paneel met faders en virtuele tape, of met grote scèneknoppen voor wie geen lichtkennis heeft.
- Je eigen layout in een OSC-app zoals TouchOSC of Open Stage Control, met faders en knoppen die meelopen.
- Android-app (proefversie) die een show afspeelt vanaf je telefoon, zonder pc.

**Veilig**
- De show wordt na elke wijziging bewaard, met automatische back-ups.
- Na een herstart gaat Sterklicht verder bij de cue waar hij was.
- Bijwerken naar een nieuwe versie vanuit het programma zelf.

| Afspelen | Toneel met Live licht |
| --- | --- |
| ![Afspelen](docs/img/afspelen.png) | ![Toneel](docs/img/toneel.png) |

![Het toneel in 3D](docs/img/toneel-3d.png)

## Snel beginnen

1. Download de nieuwste versie bij [Releases](https://github.com/Bonzo261/sterklicht/releases/latest):
   `…_x64-setup.exe` voor Windows, `.AppImage` of `.deb` voor Linux.
2. Start **Sterklicht** en kies **Nieuwe show**, of kijk eerst rond in de **Demoshow**.
3. Kies rechtsboven bij **Beheer** › **Netwerk** › **Uitgangen instellen…** de netwerkkaart naar je node en Art-Net of sACN, of voeg je USB-DMX-adapter toe.
4. **Patch** je lampen (zoek ze op in de bibliotheek).
5. Ga naar **Programmeren**, tik lampen aan, zet ze klaar en druk op **Opnemen**.
6. Ga naar **Spelen** en druk op **GO** (of de spatiebalk).

Uitgebreide uitleg staat in de [handleiding](https://bonzo261.github.io/sterklicht/handleiding/) op de website, of [hier in de repo](docs/handleiding.md).

## Wat je nodig hebt

- Een pc of laptop met Windows 10/11 of Linux, 64-bit (zie de systeemeisen hieronder).
- Een Art-Net- of sACN-node (of lampen met netwerk), via een netwerkkabel, óf
  een USB-DMX-adapter: uDMX (Anyma en klonen), Enttec DMX USB Pro (en
  compatibel, zoals DMXking ultraDMX), Open DMX / FTDI-kabel, Obsidian
  NX-DMX / Martin M-DMX of SandBox UMX2 (twee universes uit één kastje). Een uDMX heeft
  op Windows eenmalig de WinUSB-driver nodig (met Zadig); de uitleg staat in
  het programma.
- Liefst één of meer Full HD-schermen (1920×1080); kleinere schermen werken ook, Sterklicht schaalt mee.
- Optioneel: een Behringer BCF2000, een Elation MIDIcon, een Elgato Stream Deck, andere MIDI-bediening, een tablet.

## Systeemeisen

| | Minimum<br>tot 2 universes | Aanbevolen<br>tot 4 universes | Groot<br>tot 8 universes |
| --- | --- | --- | --- |
| **Processor** | 2 kernen, bijv. Intel Core i3 of Pentium Silver/Gold, AMD Ryzen 3 of Athlon | 4 kernen, vanaf ca. 2016, bijv. Intel Core i5 (6e generatie) of AMD Ryzen 5 | 4 kernen of meer, vanaf ca. 2018, bijv. Intel Core i5 (8e generatie) of AMD Ryzen 5 2600 |
| **Geheugen** | 4 GB | 8 GB | 8 GB, 16 GB bij drie schermen |
| **Grafisch** | Ingebouwde grafische chip | Ingebouwde grafische chip | Ingebouwde grafische chip; Live licht tekent daarmee |
| **Scherm** | 1366×768 | 1920×1080, liefst touch | 1920×1080, liefst twee schermen |
| **Opslag** | 1 GB vrij | SSD, 1 GB vrij | SSD, 1 GB vrij |
| **DMX** | Eén USB-DMX-adapter per universe, of een node | Art-Net- of sACN-node(s) via een netwerkkabel | Nodes via een eigen netwerkkaart voor het lichtnet, met een gigabit-switch; Art-Net naar het IP van de node of sACN, niet via broadcast |

Voor alle drie:

- **Windows** 10 of 11, 64-bit. Het programmavenster gebruikt Microsoft
  Edge WebView2; dat zit in Windows 11 en de installer haalt het op
  Windows 10 zo nodig zelf op (daarvoor is bij de eerste installatie
  internet nodig).
- **Linux** 64-bit (x86-64) met WebKitGTK 4.1: Ubuntu 22.04 of nieuwer,
  Linux Mint 21 of nieuwer, Debian 12 of nieuwer, Zorin OS 17 of nieuwer.
- **macOS** wordt (nog) niet ondersteund: er is geen Mac-versie.
- Een bekabelde netwerkverbinding naar de nodes; wifi is niet betrouwbaar
  genoeg voor DMX. Een tablet als afstandsbediening mag wel via wifi.

Sterklicht zelf is licht: de berekening van het licht en de DMX-uitvoer
kosten ook bij 8 volle universes met effecten minder dan een tiende van één
processorkern. Het scherm bepaalt wat je computer moet kunnen; het zwaarste
is **Toneel** met heel veel lampen. Zet **Live licht** op een eenvoudige
laptop op kwaliteit **Laag**. Hoe dit gemeten is staat
in [Systeemeisen: hoe ze gemeten zijn](docs/systeemeisen.md).

## Status

Sterklicht is nog in ontwikkeling en wordt getest in een klein theater. Wat het
kan, wat het (nog) niet kan en welke apparatuur getest is, staat op de
[website](https://bonzo261.github.io/sterklicht/functies.html). Vind je een
fout of mis je iets, maak dan een
[issue](https://github.com/Bonzo261/sterklicht/issues) aan.

## Documentatie

| | |
| --- | --- |
| [Handleiding](docs/handleiding.md) | Installeren, starten, netwerk, alle schermen, BCF2000, Stream Deck, tablet |
| [Testen](docs/testen.md) | Testlijsten per onderdeel, voor op echte apparatuur |
| [Sterklicht OS](docs/sterklicht-os.md) | Een mini-pc die direct als lichttafel opstart: installeren, bijwerken, zelf bouwen |
| [Systeemeisen](docs/systeemeisen.md) | Hoe de systeemeisen gemeten zijn, en hoe je de meting herhaalt |
| [Ontwikkelen](docs/ontwikkelen.md) | Opbouw van de code, bouwen en een versie uitbrengen |
| [Wijzigingen](CHANGELOG.md) | Wat er per versie nieuw is |

## Gemaakt met

Rust ([axum](https://github.com/tokio-rs/axum), [midir](https://github.com/Boddlnagg/midir)),
[Tauri 2](https://tauri.app) voor het programmavenster, en de
[Open Fixture Library](https://open-fixture-library.org) (MIT) voor de armatuurprofielen.

## Licentie

Sterklicht is vrije software onder de [GNU General Public License versie 3](LICENSE)
(of later). Je mag het gebruiken, delen en aanpassen; wie een aangepaste versie
verspreidt, moet die ook onder de GPL en met broncode delen. De armatuurprofielen
uit de Open Fixture Library vallen onder hun eigen MIT-licentie, het lettertype
Permanent Marker onder de Apache-licentie 2.0.
