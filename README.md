# Sterklicht

Lichttafel-software voor kleinschalige theaterproducties, voor Windows en Linux.

> **Status: fase 3 van 6.** Sterklicht heeft nu een patch (ook moving heads via
> de Open Fixture Library), een programmer met commandoregel, groepen en presets,
> en een cuelijst met tracking, GO/Back en fades. Werkt met een Behringer
> BCF2000 en stuurt DMX via Art-Net en sACN. Meerdere schermen volgen in fase 4.
> Zie het [plan](https://claude.ai/artifact/86H2grXuGLisb7xdzhwUP5).

## Downloaden

Bij elke wijziging bouwt GitHub automatisch een versie voor Windows en Linux:

1. Open het tabblad **Actions** van deze repository.
2. Klik op de bovenste groene run.
3. Download onderaan bij **Artifacts** `sterklicht-windows` of `sterklicht-linux`.
4. Pak het zip-bestand uit.

## Starten

**Windows:** dubbelklik op `sterklicht.exe`. Er opent een zwart venster met
meldingen, en de bedienpagina opent in je browser. Sluit het zwarte venster
(of druk daar op Ctrl+C) om te stoppen.

**Linux:** open een terminal in de map en start `./sterklicht`. De eerste keer
moet het bestand misschien uitvoerbaar worden gemaakt: `chmod +x sterklicht`.

Opent de browser niet vanzelf, ga dan naar <http://localhost:8080>.

### Netwerk kiezen

Klik rechtsboven op **Netwerk**. Daar kies je:

- de **netwerkkaart** die naar de nodes gaat, bijvoorbeeld de kabel naar je node en niet de wifi;
- **Art-Net**: aan of uit, en broadcast op die kaart of naar één node (IP-adres);
- **sACN**: aan of uit, en multicast of naar één node.

Je keuze werkt direct, zonder dat het licht uitvalt, en wordt bewaard voor de
volgende keer in `%APPDATA%\Sterklicht\instellingen.json` (Windows) of
`~/.config/Sterklicht/instellingen.json` (Linux). Is de gekozen kaart er bij het
opstarten niet (kabel los), dan kiest Sterklicht er zelf een en meldt dat.

Standaard staat Art-Net aan, als broadcast, met 2 universes.

### Opties

Bij het starten kun je ook opties meegeven, bijvoorbeeld
`sterklicht.exe --artnet 2.0.0.10 --universes 4`. Netwerkopties gelden dan
alleen voor die keer en gaan voor de bewaarde keuze.

| Optie | Wat het doet |
| --- | --- |
| `--artnet <IP>` | Art-Net naar dit adres: het IP van je node, of een broadcast-adres zoals `2.255.255.255` |
| `--no-artnet` | Geen Art-Net versturen |
| `--sacn` | Ook sACN versturen, via multicast |
| `--sacn-unicast <IP>` | sACN direct naar één node |
| `--interface <IP>` | IP-adres van de netwerkkaart die naar de nodes gaat |
| `--universes <N>` | Aantal universes (standaard 2) |
| `--port <N>` | Poort van de bedienpagina (standaard 8080) |
| `--network` | Bedienpagina ook bereikbaar maken voor andere apparaten (bijv. een tablet) |
| `--no-browser` | Browser niet automatisch openen |
| `--no-bcf2000` | Niet zoeken naar een BCF2000 |

`sterklicht --help` toont alle opties.

### Nummering

Universes en kanalen tellen vanaf 1, zoals op een lichttafel.

| Sterklicht | Art-Net | sACN |
| --- | --- | --- |
| Universe 1 | Net 0, subnet 0, universe 0 | Universe 1 |
| Universe 2 | Net 0, subnet 0, universe 1 | Universe 2 |

## Werken met Sterklicht

De bedienpagina heeft vier tabbladen.

### Patch

Kies rechts een type, modus, aantal, nummer en adres, en druk op
**Toevoegen**. Nummer en adres vult Sterklicht zelf in met de eerste vrije.
Ingebouwd zijn een dimmer, LED RGB, LED RGBW en LED dimmer + RGB.

Voor andere armaturen (zoals moving heads): zoek de armatuur op
[open-fixture-library.org](https://open-fixture-library.org), kies
**Download** › **Open Fixture Library JSON**, en lees dat bestand in met
**OFL-profiel inlezen…**. Het profiel wordt in de show bewaard.

### Programmeren

Tik armaturen aan, of typ op de commandoregel (ook met het toetsenbord):

| Invoer | Betekenis |
| --- | --- |
| `1 thru 10 @ 70` | armatuur 1 t/m 10 op 70% |
| `1 + 3 + 5 @ vol` | 1, 3 en 5 vol |
| `1 thru 10 - 4 @ 30` | 1 t/m 10 behalve 4 op 30% |
| `groep 2 @ 50` | groep 2 op 50% |
| `@ uit` | de selectie uit |
| `1 thru 4 preset 3` | preset 3 op armatuur 1 t/m 4 |
| `5 home` | moving head 5 naar de beginstand |
| `clear` | programmer leeg |

Op het toetsenbord: `t` = thru, `f` = vol, `o` = uit, `g` = groep, `p` =
preset, `h` = home, Enter = uitvoeren, Esc = regel wissen.

Rechts staan intensiteit, kleur (met snelle kleuren), positie (een vlak voor
pan/tilt) en beam (gobo, shutter, …) van de selectie. Wat in de programmer staat
gaat voor de cuelijst; tegels met een gele rand hebben waarden in de programmer.

- **Groepen**: selecteer armaturen en druk op *Selectie als groep opslaan*.
- **Presets**: zet kleur, positie, beam of intensiteit klaar en druk bij dat
  onderdeel op *Preset opslaan*. Cues onthouden welke preset ze gebruiken: pas
  je de preset later aan, dan veranderen al die cues mee.
- Groepen en presets verwijder je door er lang op te drukken (of rechts te klikken).

**Opnemen** maakt een nieuwe cue (nummer leeg = automatisch, of typ bijv.
`2.5`). **Bijwerken** voegt de programmer toe aan de huidige (of getypte) cue.
Na opnemen is de programmer leeg en staat de cuelijst op die cue, dus het
toneel blijft gelijk. Een cue bewaart alleen wat hij verandert; de rest loopt
door uit eerdere cues (tracking). Met **Alleen deze cue** geldt een wijziging
alleen in die ene cue.

### Afspelen

**GO** (of de spatiebalk) start de volgende cue, **Back** gaat terug,
**Pause** zet een fade stil (GO of nog eens Pause gaat verder). Tik een cue aan
om label, nummer of tijden te wijzigen, of om er direct naartoe te gaan.

### Kanalen

De losse DMX-kanalen van fase 1, en de bank van de BCF2000. Losse kanalen gaan
boven op de armaturen: de hoogste waarde wint.

### De show bewaren

Sterklicht bewaart de show na elke wijziging vanzelf, met de vorige versie als
back-up, en gaat na een herstart verder bij de cue waar hij was:

- Windows: `%APPDATA%\Sterklicht\show.json`
- Linux: `~/.config/Sterklicht/show.json`

Onder **Patch** › **Show** kun je de show downloaden (bijv. voor een andere
computer), een show openen of een nieuwe beginnen.

## Behringer BCF2000

Sluit de BCF2000 met USB aan (zet hem in de USB-stand, preset 1 zoals af
fabriek). Sterklicht vindt hem vanzelf, ook als je hem later aansluit of even
lostrekt. Bovenin de pagina staat dan een groen bolletje bij **BCF2000**.

De 8 faders bedienen 8 kanalen tegelijk, een "bank". Op het scherm zijn die
kanalen blauw. Met ◀ ▶ bovenin, of **Hierheen** (naar de kanalen op het
scherm), verplaats je de bank.

| Op de BCF2000 | Wat het doet |
| --- | --- |
| Fader 1–8 | Kanaal van de bank |
| Bovenste knoppenrij 1–8 | Kanaal vol aan, of weer uit. Het lampje brandt als het kanaal aan staat |
| Onderste knoppenrij 5 en 6 | Vorige / volgende universe |
| Onderste knoppenrij 7 en 8 | Vorige / volgende 8 kanalen |

Verandert een kanaal op een scherm, dan schuiven de motorfaders mee.

**Linux:** werkt de BCF2000 niet, controleer dan dat je gebruiker in de groep
`audio` zit.

## Test voor fase 1

Fase 1 is klaar als een lamp of DMX-tester reageert via een Art-Net- of sACN-node:

1. Sluit de node aan op het netwerk van de computer en zet hem op Art-Net, universe 0 (of sACN, universe 1).
2. Start Sterklicht en kies onder **Netwerk** de netwerkkaart naar de node. Werkt broadcast niet, kies dan "Naar één node" met het IP van de node.
3. Controleer bovenin de pagina dat de uitgang een groen bolletje heeft.
4. Schuif de fader van het DMX-adres van een lamp omhoog. De lamp moet meegaan, zonder haperen.
5. Open de pagina in een tweede browservenster: de faders bewegen in beide vensters mee.
6. Druk op **Alles uit**: alles moet uitgaan.

## Test voor fase 3

Fase 3 is klaar als een testshow van 20 cues met dimmers en een moving head
foutloos doorloopt, ook na herstarten:

1. Lees onder **Patch** het OFL-profiel van je moving head in en patch hem, plus een paar dimmers (of LED-pars), op de adressen van je lampen.
2. Maak op **Programmeren** een groep van de dimmers en een kleur- en positiepreset voor de moving head.
3. Maak 20 cues: wissel intensiteit, kleur (ook via de preset), positie en gobo. Geef een paar cues andere fade-tijden.
4. Speel de show af met **GO** op **Afspelen**: alle cues kloppen, fades lopen soepel en Back werkt.
5. Pas de kleurpreset aan (*Preset opslaan* › bijwerken): de cues die hem gebruiken, veranderen mee.
6. Sluit Sterklicht midden in de show af en start opnieuw: hij gaat verder bij dezelfde cue en de show is compleet.

## Test voor fase 2

Fase 2 is klaar als de BCF2000 en het scherm elkaar volgen:

1. Start Sterklicht met de BCF2000 aangesloten. Bij **BCF2000** staat een groen bolletje; kanalen 1–8 zijn blauw.
2. Schuif fader 1 van de BCF2000: fader 1 op het scherm (en de lamp) gaat mee.
3. Schuif fader 2 op het scherm: de motorfader 2 van de BCF2000 beweegt mee.
4. Druk op **Alles uit**: alle motorfaders gaan naar beneden.
5. Druk op de bovenste knop 3: kanaal 3 gaat vol aan en het lampje brandt. Nog eens drukken: uit.
6. Druk op de onderste knop 8: de bank gaat naar 9–16 en de motorfaders springen naar die kanalen.
7. Trek de USB-kabel los en sluit hem weer aan: binnen een paar seconden is het bolletje weer groen.

Werkt een knop maar om de keer, dan staat die knop op de BCF2000 als
schakelaar ingesteld; laat het me weten, dan pas ik dat aan.

## Opbouw

| Map | Inhoud |
| --- | --- |
| `crates/core` | DMX-universes en de uitvoerlus (44 keer per seconde, in een eigen thread), met een haakje voor de show |
| `crates/output` | Art-Net- en sACN-pakketten |
| `crates/control` | Bedieningspanelen: de abstractielaag en de BCF2000-driver |
| `crates/show` | Armaturen, OFL-import, patch, groepen, presets, programmer, cuelijst en afspelen |
| `crates/app` | Het programma: opties, webserver en bedienpagina |

Voor ontwikkelaars: op Linux is `libasound2-dev` nodig om te bouwen. `cargo test` draait alle tests, `cargo run -p sterklicht` start het programma.
