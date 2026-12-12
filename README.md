<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/wordmark-dark.png">
    <img src="docs/img/wordmark-original.png" alt="Sterklicht" width="380">
  </picture>
</p>

<p align="center">
  <b>Lichttafel-software voor kleine theaterproducties.</b><br>
  Voor Windows en Linux, met touchscreens, een tablet en een Behringer BCF2000.
</p>

![Sterklicht: het scherm Programmeren](docs/img/programmeren.png)

Sterklicht is gemaakt voor een voorstelling met één operator en 1 tot 4
universes. Het programma draait op een gewone pc of laptop en stuurt DMX via
Art-Net of sACN naar je nodes, of rechtstreeks via een USB-DMX-adapter. Het werkt zoals een grote lichttafel
(commandoregel, programmer, cuelijst met tracking), maar zonder dikke
handleiding: alles is Nederlands en met de **?**-knop zie je op elk scherm
wat een knop doet.

## Wat het kan

**Opbouwen**
- Patch met de ingebouwde [Open Fixture Library](https://open-fixture-library.org): honderden armaturen, ook moving heads, doorzoekbaar op merk, naam, soort en aantal kanalen. Eigen armaturen maak je zelf.
- Toneel in bovenaanzicht met trekken, bruggen en torens, en **Live licht**: zie waar het licht valt, in kleur.
- Patchlijst afdrukken met adressen, DIP-switches en plattegrond.

**Programmeren**
- Commandoregel (`1 thru 4 @ 70`), keypad, tegels of lijst met kleurcode, en een encoderbalk.
- Groepen en presets als tegels; presets by reference: pas je een preset aan, dan veranderen alle cues mee.
- Kleurenwiel, Lee-filterkleuren, pan/tilt-vlak.
- Effecten: golven (sinus, zaagtand, …) en stappen-chases, in cues en op submasters.
- **Oops**: tot 50 stappen ongedaan maken.

**Spelen**
- Cuelijst met tracking, fade in/uit en delay, GO / Back / Pause, cues bewerken in de lijst.
- Submasters, grandmaster en blackout, ook op de speelbalk onderaan elk scherm.
- Rook en haze als aparte laag, met noodstop.

**Bediening**
- 1 tot 3 (touch)schermen, elk met eigen tabbladen; werkstanden Opbouwen / Programmeren / Spelen en opgeslagen weergaven.
- Behringer BCF2000 met motorfaders (kanalen, of submasters en grandmaster).
- Andere MIDI-apparaten: knoppen en faders leren voor GO, masters, effecten en rook.
- Tablet of telefoon als afstandsbediening (koppelen met een code), via `http://sterklicht.local:8080`.

**Veilig**
- De show wordt na elke wijziging bewaard, met automatische back-ups.
- Na een herstart gaat Sterklicht verder bij de cue waar hij was.
- Bijwerken naar een nieuwe versie vanuit het programma zelf.

| Afspelen | Toneel met Live licht |
| --- | --- |
| ![Afspelen](docs/img/afspelen.png) | ![Toneel](docs/img/toneel.png) |

## Snel beginnen

1. Download de nieuwste versie bij [Releases](https://github.com/Bonzo261/sterklicht/releases/latest):
   `…_x64-setup.exe` voor Windows, `.AppImage` of `.deb` voor Linux.
2. Start **Sterklicht** en kies **Nieuwe show**.
3. Kies rechtsboven bij **Beheer** › **Netwerk** › **Uitgangen instellen…** de netwerkkaart naar je node en Art-Net of sACN, of voeg je USB-DMX-adapter toe.
4. **Patch** je lampen (zoek ze op in de bibliotheek).
5. Ga naar **Programmeren**, tik lampen aan, zet ze klaar en druk op **Opnemen**.
6. Ga naar **Spelen** en druk op **GO** (of de spatiebalk).

Uitgebreide uitleg staat in de [handleiding](docs/handleiding.md).

## Wat je nodig hebt

- Een pc of laptop met Windows 10/11 of Linux (bijv. Ubuntu, Mint of Zorin OS), 64-bit.
- Een Art-Net- of sACN-node (of lampen met netwerk), via een netwerkkabel, óf
  een USB-DMX-adapter: uDMX (Anyma en klonen), Enttec DMX USB Pro (en
  compatibel, zoals DMXking ultraDMX) of Open DMX / FTDI-kabel. Een uDMX heeft
  op Windows eenmalig de WinUSB-driver nodig (met Zadig); de uitleg staat in
  het programma.
- Liefst één of meer Full HD-schermen (1920×1080); kleinere schermen werken ook, Sterklicht schaalt mee.
- Optioneel: een Behringer BCF2000, andere MIDI-bediening, een tablet.

## Status

Sterklicht is nog in ontwikkeling en wordt getest in een klein theater. Wat er
nog komt staat in het plan: onder andere cues die vanzelf lopen (follow en
wait), tijden per soort, Move in Black, Blind, meerdere cuelijsten, een
Stream Deck en een 3D-weergave. Vind je een fout of mis je iets, maak dan een
[issue](https://github.com/Bonzo261/sterklicht/issues) aan.

## Documentatie

| | |
| --- | --- |
| [Handleiding](docs/handleiding.md) | Installeren, starten, netwerk, alle schermen, BCF2000, tablet |
| [Testen](docs/testen.md) | Testlijsten per onderdeel, voor op echte apparatuur |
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
uit de Open Fixture Library vallen onder hun eigen MIT-licentie.
