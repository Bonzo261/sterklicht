# Sterklicht

Lichttafel-software voor kleinschalige theaterproducties, voor Windows en Linux.

> **Status: fase 4 van 6.** Sterklicht heeft een patch (ook moving heads via
> de Open Fixture Library), een programmer met commandoregel, groepen en presets,
> een cuelijst met tracking, GO/Back en fades, submasters, grandmaster en
> blackout. Werkt op meerdere schermen, met een Behringer BCF2000 en met andere
> MIDI-apparaten, en stuurt DMX via Art-Net en sACN. Effecten volgen in fase 5.
> Zie het [plan](https://claude.ai/artifact/86H2grXuGLisb7xdzhwUP5).

## Downloaden

Bij elke wijziging bouwt GitHub automatisch een versie voor Windows en Linux:

1. Open het tabblad **Actions** van deze repository.
2. Klik op de bovenste groene run.
3. Download onderaan bij **Artifacts** `sterklicht-windows` of `sterklicht-linux`.
4. Pak het zip-bestand uit.

Daarin zit:

| Bestand | Wat |
| --- | --- |
| `Sterklicht_…_x64-setup.exe` | Windows: installeert Sterklicht als programma (met snelkoppeling in het Startmenu) |
| `Sterklicht_…_amd64.deb` | Linux (Ubuntu, Debian, Mint): installeren met `sudo apt install ./Sterklicht_…_amd64.deb` |
| `Sterklicht_…_amd64.AppImage` | Linux, zonder installeren: `chmod +x` en dubbelklikken |
| `sterklicht.exe` / `sterklicht` | De **browserversie**: geen eigen venster, de bedienpagina opent in je browser (handig zonder scherm, of om te testen) |

Blijft het venster op Linux leeg (wit of grijs)? Na 10 seconden biedt Sterklicht aan om in de browser verder te werken. Op Zorin OS 18.1 ligt het vaak aan de lettertype-cache: `find ~/.cache/fontconfig -type l -delete && fc-cache -f` en daarna opnieuw opstarten. Ook handig: `STERKLICHT_DEVTOOLS=1 Sterklicht` opent de webinspecteur; het logboek staat in `~/.local/share/Sterklicht/logboek.txt`.

## Starten

**Het programma (aanbevolen).** Start **Sterklicht** vanuit het Startmenu
(Windows) of het programmamenu (Linux). Sterklicht opent in een eigen venster,
zonder zwart consolevenster. Windows kan de eerste keer waarschuwen dat de
installer onbekend is (hij is niet ondertekend): kies **Meer informatie** ›
**Toch uitvoeren**.

- **Stoppen:** sluit het venster (Sterklicht vraagt het eerst), of **Beheer** ›
  **Sterklicht afsluiten**. De show wordt bewaard.
- Start je Sterklicht nog een keer terwijl hij al draait, dan komt het venster
  dat al open is naar voren.
- **F11** (of ⛶) zet een venster op volledig scherm.
- **Weergavegrootte:** de bedienpagina is gemaakt voor 1920×1080. Is het
  venster kleiner, of staat Windows op 125% of 150% schaal, dan zoomt
  Sterklicht vanzelf uit tot alles past. Met **Ctrl +** en **Ctrl −** maak je
  alles groter of kleiner (per scherm onthouden), **Ctrl 0** zet het terug.
- Meldingen staan in een logboek: `%LOCALAPPDATA%\Sterklicht\logboek.txt`
  (Windows) of `~/.local/share/Sterklicht/logboek.txt` (Linux).

**De browserversie.** Dubbelklik op `sterklicht.exe` (Windows) of start
`./sterklicht` in een terminal (Linux; de eerste keer misschien eerst
`chmod +x sterklicht`). Er opent een zwart venster met meldingen, en de
bedienpagina opent in je browser. Opent de browser niet vanzelf, ga dan naar
<http://localhost:8080>. Stoppen: **Beheer** › **Sterklicht afsluiten**, het
zwarte venster sluiten of daar Ctrl+C. Alleen de browser sluiten stopt
Sterklicht niet.

Start het programma en de browserversie niet tegelijk: ze gebruiken dezelfde
poort en dezelfde show.

Een **tablet** gebruikt altijd de browser (zie **Beheer** › **Tablet**), ook
als je op de computer het programma gebruikt.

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
`sterklicht.exe --artnet 2.0.0.10 --universes 4` (dat werkt ook bij het
programma, via een snelkoppeling). Netwerkopties gelden dan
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

Bij het starten vraagt Sterklicht wat je wilt: **verder** met de show van de
vorige keer (bij de cue waar je was), een **nieuwe show** beginnen, of een
**show openen** (een showbestand). Heb je meerdere schermen open, dan sluit het
welkomstscherm op allemaal zodra je op één ervan kiest.

De bedienpagina heeft deze tabbladen.

### Patch

Kies rechts een type, modus, aantal, nummer en adres, en druk op
**Toevoegen**. Nummer en adres vult Sterklicht zelf in met de eerste vrije.
Ingebouwd zijn een dimmer, LED RGB, LED RGBW en LED dimmer + RGB.

Voor andere armaturen (zoals moving heads) zit de **armatuurbibliotheek** in
het programma: een kopie van de [Open Fixture Library](https://open-fixture-library.org)
met honderden armaturen. Druk op **Zoeken…** naast Type (of **Zoeken in de
bibliotheek…** bij Profielen) en typ een merk of naam, bijvoorbeeld `robe`,
`par rgbw` of `b117`. Je kunt ook filteren op soort (Moving Head, Color
Changer, …) en op aantal kanalen: handig voor een lamp zonder merk, waarvan je
alleen de kanaaltabel in de handleiding hebt. Met **Toevoegen** komt het
profiel in je show en staat het klaar bij Armaturen toevoegen. LED-bars met
pixels en kanalen die van functie wisselen worden ook gelezen.

De bibliotheek bijwerken doe je bij **Beheer** › **Armatuurbibliotheek**:
**Bijwerken via internet** haalt de nieuwste versie van GitHub. Heeft de
lichtcomputer geen internet, download dan op een andere computer de zip van
[github.com/OpenLightingProject/open-fixture-library](https://github.com/OpenLightingProject/open-fixture-library)
(**Code** › **Download ZIP**) en kies die met **Bijwerken uit zip-bestand…**.
Profielen die al in je show zitten veranderen daardoor niet.

Een los bestand kan ook: kies op open-fixture-library.org **Download** ›
**Open Fixture Library JSON** en lees het in met **OFL-profiel inlezen…**.

Staat je armatuur er niet tussen, maak hem dan zelf met **Eigen armatuur
maken…**: geef fabrikant en naam, en per kanaal een naam en een functie
(intensiteit, rood, pan, gobo, … of een eigen naam). Een 16-bits functie
(bijv. Pan met Pan fijn) maak je met een tweede kanaal met dezelfde functie en
het vinkje **Fijn**. Bij **Begin** zet je de beginwaarde (kleurkanalen staan
standaard op 255), en bij **Bereiken** kun je vaste standen opgeven, zoals
`Open=0, Strobe=128`; die verschijnen als knoppen bij het programmeren. Een
armatuur kan meerdere modi hebben. Met **Bewerken** pas je later een profiel
aan (ook een ingelezen OFL-profiel), met **Kopie** maak je er een variant van.

Met **Patchlijst afdrukken** maak je een lijst om mee te nemen op de vloer:
per lamp nummer, naam, type, modus, adres (van t/m) en de stand van de
DIP-switches (schakelaar 1 = 1, 2 = 2, 3 = 4, … 9 = 256). Kies de volgorde op
nummer, op adres (per universe) of op plek op het toneel. Staan er lampen op
het tabblad **Toneel**, dan komt er een tweede blad bij met de plattegrond, met
bij elke lamp het nummer en het adres. Kies in het afdrukvenster van de browser
een printer of **Opslaan als PDF**.

### Toneel

Een bovenaanzicht van het toneel, met het publiek onderaan. Stel rechts de
breedte en diepte in (meters). Zet lampen op hun plek door ze bij **Nog niet op
het toneel** aan te tikken en daarna op het toneel, of met **Allemaal in een
rij voorop**.

- **Verplaatsen**: sleep een lamp naar zijn plek (stapjes van 25 cm). Rechts
  stel je dan de hoogte en de draaiing in (0° = naar het publiek), of haal je
  hem van het toneel.
- **Selecteren**: tik lampen aan, of sleep een kader om meerdere tegelijk. De
  selectie is dezelfde als bij Programmeren, dus je kunt meteen een kleur of
  intensiteit geven. Bij **Groepen** tik je een hele groep in één keer aan.
- **Meerdere tegelijk**: selecteer lampen (of een groep) en sleep in de stand
  Verplaatsen een van de geselecteerde lampen: de hele selectie gaat mee.
  Rechts zet je dan de hoogte of draaiing van allemaal tegelijk, en met **Op
  één lijn** en **Gelijk verdelen** lijn je ze netjes uit.
- **Richting draaien**: in de stand Verplaatsen heeft een geselecteerde lamp
  een geel hendeltje. Sleep het rond om de lamp te draaien (stapjes van 5°).
  Hoort de lamp bij een selectie, dan krijgt de hele selectie dezelfde
  richting. Met Live licht aan draait de bundel meteen mee.
- **Selectie plaatsen**: staan de geselecteerde lampen nog niet op het toneel,
  kies dan **Selectie plaatsen** en tik op het toneel. Ze komen naast elkaar,
  een meter uit elkaar.

**Ophangpunten**: in de stand **Ophangpunten** teken je de zaal na. Rond het
toneel staan de coulissen (links en rechts) en de zaal (voor de voorrand); hoe
breed die zijn zet je bij **Toneelmaat**. Voeg toe:

- **Trek**: een stok boven het toneel, dwars.
- **Zaalbrug**: een brug boven het publiek, dwars.
- **Zijbrug**: een brug langs de zijkant (in de coulisse of de zaal).
- **Toren**: een toren in de coulisse; lampen erop houden hun eigen hoogte.

**Standaard indeling toevoegen** zet in één keer een zaalbrug, portaalbrug, twee
trekken en vier torens neer. Sleep een ophangpunt naar zijn plek; tik erop om de
naam, hoogte en de begin- en eindpunten precies in te vullen. Een lamp die je
in de stand Verplaatsen op een ophangpunt sleept (of met Selectie plaatsen erop
zet), klikt eraan vast en krijgt de hoogte van de trek of brug. Verschuif je
daarna het ophangpunt, dan gaan de lampen mee. Lampen op een zaalbrug wijzen
meteen naar het toneel (draaiing 180°). Op de patchlijst staat per lamp aan
welk ophangpunt hij hangt, en **Op ophangpunt / plek** sorteert de lijst zo.

Met **Live licht** zie je per lamp de bundel: een driehoek vanaf de lamp tot
waar het licht de vloer raakt, in zijn kleur en zo fel als de intensiteit.
Gewone lampen schijnen schuin (40°) in hun **draaiing** (0° = naar het publiek,
180° = naar achteren), moving heads volgens pan en tilt. De bundel is 30°
(moving head 18°, of volgens de zoom als die er is); hoe hoger de lamp hangt,
hoe langer en breder de driehoek. Het is een benadering om snel te zien wat er
aan staat, geen lichtberekening.

Elke lamp toont live zijn kleur en intensiteit. Een moving head (vierkant
kader) toont met een streep ongeveer waar hij heen schijnt. Een 3D-weergave
kan later op dezelfde plekken en hoogtes verder bouwen.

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

Rechts staan intensiteit, kleur (een **kleurwiel** en snelle kleuren; in het
wiel bepaal je rondom de kleur en van midden naar rand hoe verzadigd), positie (een vlak voor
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

### Effecten

Op **Programmeren** staat het blok **Effecten**. Kies lampen (of een groep) en
tik op een effect. Het loopt meteen en zwelt in een seconde aan.

- **Intensiteit**: Puls, Looplicht, Knipper, Flikker, Bliksem, Zaagtand.
- **Kleur**: Regenboog, Kleurwissel (springt tussen 2 tot 4 kleuren) en
  Kleurgolf (vloeiend). Tik op een kleurvakje om de kleur te kiezen, met **+**
  en **−** voeg je kleuren toe of haal je ze weg. Werkt op RGB(W)- en
  CMY-lampen; wit en amber gaan omlaag zodat de kleur verzadigd blijft.
- **Positie**: Cirkel, Acht, Zwaai pan, Zwaai tilt, om de positie die de lamp
  nu heeft. Richt dus eerst, en zet daarna het effect erop. Op 100% grootte
  slaat hij hooguit een kwart van het pan/tilt-bereik uit.
- **Beam**: Zoom-puls en Iris-puls, voor lampen met zoom of iris.
- **Stappen-chase**: vaste standen na elkaar, één stap per tel. Zet een stand
  in de programmer en tik op **+ Stap**, of kies een preset bij **+ Preset…**
  (pas je die preset later aan, dan verandert de chase mee). Volgorde: Heen,
  Terug, Heen en terug of Willekeurig; **Eén keer** blijft op de laatste stap
  staan. **Overvloeien** laat de stappen in elkaar overlopen (0% = hard
  springen). Lampen die in een stap geen intensiteit hebben, zijn in die stap
  uit.

Lampen die niet mee kunnen doen (een dimmer bij een kleureffect, een par bij
een cirkel) slaat het effect gewoon over.

**Effecten in cues en op faders.** Druk op **Opnemen** terwijl er een effect
loopt: het effect gaat mee de cue in (ook als de programmer verder leeg is) en
loopt zonder hapering door. Een effect blijft in de volgende cues lopen, tot
een cue met **Effecten uit** (aanvinken bij het bewerken van de cue). Neem je
hetzelfde effect later nog eens op, dan past die cue het effect aan in plaats
van een tweede te starten. In de cuelijst staat "+1 fx" bij een cue met een
effect; bij het bewerken haal je het er met **×** weer uit.
Op **Faders → Programmer opslaan op submaster** gaat een lopend effect mee de
fader op: de fader is dan de sterkte van het effect.

- **Snelheid** in BPM (rondjes per minuut), ook met **Tap**: tik twee of meer
  keer op de maat.
- **Grootte**: hoe ver het uitslaat. Een lamp die al aan staat (uit de cue of
  de programmer) zakt vanaf die waarde; een lamp die uit staat gaat van 0 tot
  de grootte.
- **Spreiding**: 0% = alle lampen tegelijk, 100% = netjes na elkaar.
- **Volgorde**: zoals gekozen, andersom, of op het toneel van links naar
  rechts, of van buiten naar het midden (lampen zonder plek op het toneel
  komen achteraan). **Om de 2/3/4**: lampen om en om samen, bijvoorbeeld voor
  een looplicht in twee groepen.
- **Stop** laat het effect in een seconde wegzakken. **Clear** en **Effecten
  stoppen** (op Afspelen) stoppen alles.

Stellen gaat altijd voor een effect, en grandmaster en blackout werken er
gewoon op. Effecten opnemen in een cue of op een fader komt in een volgende
stap.

### Rook en haze

Patch je rookmachine of hazer zoals een lamp: met een profiel uit de
bibliotheek (soort Smoke of Hazer) of een van de ingebouwde profielen
(**Rookmachine**, **Rookmachine met ventilator**, **Hazer**). Sterklicht
herkent het rookkanaal en de ventilator. Heeft een machine een stuk "uit"
onderin het kanaal (bijv. 0–31 doet niets), dan zet elke waarde boven 0 hem
toch aan. Twee rookkanalen (aan/uit en hoeveelheid) krijgen samen één
schuif.

- **Haze-niveau in een cue**: selecteer de hazer, zet **Rook** (en de
  **Ventilator**) in de programmer en neem op. Dat trackt door zoals elke
  waarde.
- **Afspelen → Rook en haze**: **Stoot** (standaard 80% · 4 s), **Rook**
  zolang je vasthoudt, en de **Haze-timer** (standaard 5 s aan, elke 60 s, op
  40%). De standaarden pas je aan met **Instellingen…**. Stoot en vasthouden
  gaan naar de rookmachines, de timer naar de hazers (heb je alleen één
  soort, dan naar die).
- **Rook in een cue**: bewerk de cue en tik op **Rook…**: een stoot en/of de
  haze-timer starten of stoppen. Dat gebeurt bij GO naar die cue (niet bij
  Back).
- **Rook uit** (rechtsboven, ook op de tablet) is de noodstop: alle rook en
  haze op 0 tot je hem weer loslaat.

Veilig: grandmaster, blackout, Stellen en effecten raken de rook niet. Een
rookmachine (geen hazer) die langer dan de maximale duur (standaard 30 s)
rook krijgt uit een cue, gaat vanzelf uit, met een melding. Na het starten
van Sterklicht doet de rook uit de cuelijst pas mee na de eerste GO.

### Afspelen

**GO** (of de spatiebalk) start de volgende cue, **Back** gaat terug,
**Pause** zet een fade stil (GO of nog eens Pause gaat verder). Tik een cue aan
om label, nummer of tijden te wijzigen, om er direct naartoe te gaan, of om hem
te **kopiëren** naar een nieuwe cue. De kopie krijgt precies hetzelfde beeld,
label en tijden; de cues erna blijven zoals ze waren. Een nummer tussen twee
cues (bijv. `2.5`) kan ook.

### Faders

Submasters, grandmaster en blackout. Zet op **Programmeren** iets klaar en druk
hier op **Programmer opslaan op submaster**. Met de fader zet je die armaturen
erbij (de hoogste intensiteit wint; kleur en positie neemt de submaster over
zodra hij boven 0 staat). De **grandmaster** dimt alles, **Blackout** zet alles
op zwart (de knop knippert rood zolang blackout aan staat).

Onderaan elk scherm (behalve op Afspelen) staan altijd de huidige cue, **GO**,
**Back** en **Blackout**.

### Uitvoer

Wat er nu echt naar buiten gaat, per DMX-kanaal, als percentage of 0–255: alles
samen (cuelijst, programmer, submasters, losse kanalen, grandmaster en
blackout). Een gele streep markeert het begin van elk armatuur; tik een kanaal
aan om te zien bij welk armatuur het hoort.

### Kanalen

De losse DMX-kanalen van fase 1, en de bank van de BCF2000. Losse kanalen gaan
boven op de armaturen: de hoogste waarde wint.

### De show bewaren

Sterklicht bewaart de show na elke wijziging vanzelf, met de vorige versie als
back-up, en gaat na een herstart verder bij de cue waar hij was:

- Windows: `%APPDATA%\Sterklicht\show.json`
- Linux: `~/.config/Sterklicht/show.json`

Onder **Beheer** › **Showbestand** kun je de show downloaden (bijv. voor een
andere computer), een show openen of een nieuwe beginnen.

Daarnaast maakt Sterklicht **automatische back-ups**: bij het starten, elke 10
minuten als er iets is veranderd, en vóór een show wordt geopend of
teruggezet. De nieuwste 50 blijven bewaard (map `back-ups` naast de show).
Onder **Beheer** › **Back-ups** zet je er een terug.

### Meerdere schermen

Elk browservenster is een **scherm** met zijn eigen tabbladen. Standaard:

| Scherm | Tabbladen |
| --- | --- |
| 1 · Afspelen | alles |
| 2 · Programmeren | Programmeren, Patch, Kanalen, Uitvoer |
| 3 · Faders | Faders, Kanalen, Uitvoer |

Rechtsboven zie (en wissel) je welk scherm een venster is. Onder **Beheer** ›
**Schermen** pas je namen en tabbladen aan, en open je een scherm in een eigen
venster. Sleep dat venster naar het juiste beeldscherm en druk op ⛶ (of F11)
voor volledig scherm.

In het **programma** onthoudt Sterklicht per scherm op welk beeldscherm het
stond en of het op volledig scherm stond. Schermen die openstonden toen je
Sterklicht afsloot, gaan de volgende keer vanzelf weer open. Een scherm dat je
zelf dichtdoet, blijft de volgende keer dicht.

In de **browserversie** onthoudt een venster zijn nummer; je kunt ook direct
`http://localhost:8080/?scherm=2` openen.

### Beheer

Alles wat met de opstelling te maken heeft: **Netwerk** (DMX naar de nodes),
**Showbestand**, **Back-ups**, **MIDI-apparaten**, **Tablet**, **Schermen** en
waar de bestanden staan.

**Andere MIDI-apparaten** (een keyboard, padcontroller of faderbox): sluit het
apparaat aan, kies bij **MIDI-apparaten** een functie, druk op **Leren** en
beweeg de knop of fader. De koppeling wordt bewaard. Functies: GO, Back,
Pause, Blackout, Grandmaster, een submaster, **Effecten stoppen**, **Snelheid
alle effecten**, **Snelheid effecten submaster N** (fader of draaiknop: midden
= normaal, helemaal links ¼×, rechts 4×), **Rook uit** (noodstop),
**Rookstoot**, **Rook (vasthouden)** (rook zolang de knop ingedrukt is) en
**Haze-timer aan/uit**.

**Updates**: Sterklicht zoekt kort na het starten of er een nieuwe versie is
(er komt dan een geel bolletje bij **Beheer**). Met **Zoeken naar updates**
kijk je zelf. **Nu bijwerken** downloadt de nieuwe versie: op Windows start de
installer en sluit Sterklicht af (de show blijft bewaard); bij het AppImage op
Linux wordt het bestand vervangen en start je opnieuw. Bij het .deb-pakket
opent de downloadpagina. Werk niet bij tijdens een voorstelling.

**Tablet**: zet het vinkje aan en start Sterklicht opnieuw. Daarna staan onder
**Tablet** de adressen die je op de tablet opent (zelfde wifi/netwerk).
Het makkelijkste is `http://sterklicht.local:8080`: dat blijft hetzelfde, ook
als de computer een ander IP-adres krijgt (iPad, iPhone, Windows, macOS en de
meeste Android-toestellen kennen zulke `.local`-namen). Lukt dat niet, gebruik
dan het IP-adres eronder. Draaien er twee Sterklichten op hetzelfde netwerk,
gebruik dan ook het IP-adres.

Op een tablet of telefoon krijg je eigen schermen die meeschalen, liggend en
staand (met **Volledig** rechtsboven kom je bij de gewone bediening):

- **Toetsen**: het toetsenbord van de programmer (`1 Thru 4 @ 70`, Enter; **Vol**
  en **Uit** voeren meteen uit), een schuif en snelknoppen voor de
  intensiteit van de selectie, je groepen, **Programmer leeg** en **Opnemen**.
- **Stellen**: tik op een lamp en hij gaat vol aan in open wit (moving heads
  naar het midden), met **Andere lampen uit** gaat de rest uit. Met ◀ en ▶
  loop je de lampen één voor één af. De show en de programmer veranderen niet:
  met **Stoppen** is alles weer zoals het was. Op de lichttafel staat zolang
  een gele knop **Stellen** in de kop, waarmee je het daar ook kunt stoppen.
- **Cues**: de huidige en volgende cue, de cuelijst (twee keer tikken = naar
  die cue), en grote knoppen **GO**, **Back** en **Pause**. Met **GO
  vergrendelen** kan een telefoon in je zak niets doordrukken.

Een tablet moet je eerst **koppelen**. Opent hij het adres voor het eerst, dan
vraagt hij om een naam en toont hij een code van vier cijfers. Op de
lichttafel verschijnt dan **Tablet wil koppelen** met de naam en dezelfde code.
Klopt de code, druk dan op **Toestaan**; anders op **Weigeren**. Een
gekoppelde tablet onthoudt dat en kan daarna meteen bedienen. Onder
**Gekoppelde tablets** zie je welke tablets er zijn en of ze nu verbonden zijn;
met **Intrekken** haal je de toegang weer weg (de tablet gaat dan meteen terug
naar het koppelscherm). Alleen de lichttafel zelf kan tablets goedkeuren,
Sterklicht afsluiten en de tablet-toegang aan- of uitzetten.

## Behringer BCF2000

Sluit de BCF2000 met USB aan (zet hem in de USB-stand, preset 1 zoals af
fabriek). Sterklicht vindt hem vanzelf, ook als je hem later aansluit of even
lostrekt. Bovenin de pagina staat dan een groen bolletje bij **BCF2000**.

Het paneel heeft twee standen: **Kanalen** en **Masters**. Wissel door de
**achtste draaiknop in te drukken**, of op het tabblad **Faders**.

In beide standen:

| Op de BCF2000 | Wat het doet |
| --- | --- |
| Onderste knoppenrij 1 | Back |
| Onderste knoppenrij 2 | GO |
| Onderste knoppenrij 3 | Pause (lampje brandt als gepauzeerd) |

**Stand Kanalen**: de 8 faders bedienen 8 DMX-kanalen tegelijk, een "bank". Op
het scherm zijn die kanalen blauw. Met ◀ ▶ op **Kanalen**, of **Hierheen**,
verplaats je de bank.

| Op de BCF2000 | Wat het doet |
| --- | --- |
| Fader 1–8 | Kanaal van de bank |
| Bovenste knoppenrij 1–8 | Kanaal vol aan, of weer uit. Het lampje brandt als het kanaal aan staat |
| Onderste knoppenrij 5 en 6 | Vorige / volgende universe |
| Onderste knoppenrij 7 en 8 | Vorige / volgende 8 kanalen |

**Stand Masters**:

| Op de BCF2000 | Wat het doet |
| --- | --- |
| Fader 1–7 | Submaster 1–7 (of 8–14 enz., zie hieronder) |
| Fader 8 | Grandmaster |
| Bovenste knoppenrij 1–7 | Submaster vol, of weer uit |
| Bovenste knoppenrij 8 | Blackout aan/uit (lampje = blackout) |
| Onderste knoppenrij 5 en 6 | Vorige / volgende 7 submasters |
| Draaiknop 1–7 | Snelheid van de effecten op die submaster (midden = normaal) |
| Draaiknop 8 (draaien) | Snelheid van alle effecten |

De snelheden staan ook op **Faders**: onder een submaster met een effect
("Snelheid 2×", tik = weer normaal) en bij Masters (**Snelheid alle
effecten**, dubbeltik = normaal).

Verandert iets op een scherm, dan schuiven de motorfaders mee.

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

## Test voor fase 4

Fase 4 is klaar als een echte (kleine) voorstelling of generale ermee draait op
twee schermen:

1. Sluit twee schermen aan. Open in het eerste venster **Beheer** › **Schermen** en klik bij scherm 2 op **Openen in nieuw venster**. Zet dat venster op het tweede scherm en druk op ⛶.
2. Maak twee submasters (bijv. "Front" en "Zaal") en test ze op **Faders**, ook samen met een lopende cue.
3. Druk op de BCF2000 de achtste draaiknop in: het paneel gaat naar Masters en de motorfaders springen naar de submasters en de grandmaster (fader 8). Schuif ze en kijk of het scherm meegaat.
4. Druk op de BCF2000 onderste knop 2 (GO) en 1 (Back); de cuelijst gaat mee op beide schermen.
5. Blackout (bovenste knop 8 in Masters, of de knop op het scherm): alles zwart, ook de losse kanalen. Nog eens: alles terug.
6. Optioneel: koppel bij **Beheer** › **MIDI-apparaten** een GO-knop op een ander MIDI-apparaat.
7. Optioneel: zet **Tablet** aan, start opnieuw en open het adres op een tablet.
8. **Duurtest**: laat de show 4 uur aan staan (met af en toe een cue). Het licht mag in die tijd nergens haperen. Kijk daarna bij **Back-ups** of er elke 10 minuten (na een wijziging) een back-up bij is gekomen.
9. Draai een generale of kleine voorstelling.

## Test voor het programmavenster

1. Installeer `Sterklicht_…_x64-setup.exe` (Windows) of het `.deb`-bestand (Linux) en start **Sterklicht** vanuit het menu. Er hoort geen zwart venster te verschijnen.
2. Open bij **Beheer** › **Schermen** scherm 2 in een eigen venster, sleep het naar het tweede beeldscherm en druk op ⛶.
3. Sluit Sterklicht via **Beheer** › **Sterklicht afsluiten** en start opnieuw: scherm 2 moet weer op het tweede beeldscherm openen, op volledig scherm.
4. Start Sterklicht nog een keer terwijl hij al draait: het bestaande venster komt naar voren, er start geen tweede.
5. Sluit het hoofdvenster met het kruisje: Sterklicht vraagt of je wilt afsluiten. Kies **Annuleren**: alles blijft draaien en het licht blijft aan.
6. Zet **Tablet** aan, start opnieuw en open de bedienpagina op een tablet: die werkt nog gewoon via de browser.

## Test voor de tabletschermen

1. Koppel een telefoon en een tablet (zie hieronder) en open het adres: je komt op **Toetsen**.
2. Draai het apparaat: liggend en staand moet alles passen zonder scrollen.
3. **Toetsen**: typ `1 Thru 4 @ 70` en Enter; kijk op de lichttafel of 1 t/m 4 op 70% staan. Probeer de schuif en een groep.
4. **Stellen**: tik op een lamp, loop met ▶ door de lampen, zet **Andere lampen uit** aan en uit, en druk op **Stoppen**. Controleer dat de cue daarna weer precies zo staat als ervoor.
5. **Cues**: druk op GO en Back, en zet **GO vergrendelen** aan.

## Test voor tablet koppelen

1. Zet in **Beheer** › **Tablet** het vinkje aan en start Sterklicht opnieuw.
2. Open op de tablet `http://sterklicht.local:8080` (of een van de andere adressen). De tablet toont **Tablet koppelen**; geef een naam en druk op **Koppelen**.
3. Op de lichttafel verschijnt de vraag met dezelfde code. Druk op **Toestaan**: de tablet opent de bedienpagina en werkt.
4. Herstart Sterklicht en de tablet: de tablet hoeft niet opnieuw te koppelen.
5. Kies in **Beheer** › **Gekoppelde tablets** **Intrekken**: de tablet gaat terug naar het koppelscherm.
6. Probeer opnieuw en druk nu op **Weigeren**: de tablet meldt dat hij is geweigerd.

## Test voor de armatuurbibliotheek

1. Ga naar **Patch**, druk op **Zoeken…** en zoek je eigen lampen op merk en naam. Voor de naamloze RGBW-par (9 LEDs, 4/8 kanalen) kies je **U`King B117 Par Can 4in1 RGBW**: die heeft precies dezelfde kanaaltabel.
2. Druk op **Toevoegen**, patch er een paar op het adres van je lampen en kijk op **Programmeren** of dimmer, kleur en strobe kloppen.
3. Doe hetzelfde met een moving head en controleer pan, tilt, kleurwiel en gobo.
4. Ga naar **Beheer** › **Armatuurbibliotheek** en druk op **Bijwerken via internet**. Na een minuut staat er "bijgewerkt" met de datum van vandaag.

## Test voor het toneel en de patchlijst

1. Patch een paar lampen, ook een moving head als je die hebt.
2. Open **Toneel**, kies **Allemaal in een rij voorop**, en sleep ze in de stand **Verplaatsen** naar waar ze in je zaal hangen. Zet bij een paar de hoogte.
3. Kies **Selecteren**, sleep een kader over een paar lampen en geef ze op **Programmeren** een kleur: op het toneel zie je de kleur meteen.
4. Beweeg een moving head (pan/tilt) en kijk of de streep de goede kant op wijst. Klopt hij niet, zet dan de draaiing van die lamp goed.
5. Kies **Ophangpunten** › **Standaard indeling toevoegen**, schuif de trekken en bruggen naar waar ze in je zaal zitten en sleep een paar lampen erop. Verschuif daarna een trek: de lampen moeten meegaan.
6. Ga naar **Patch** › **Patchlijst afdrukken**, kies **Op adres** en druk af (of sla op als PDF). Controleer bij een paar lampen of de DIP-switches kloppen met het adres.

## Test voor de effecten (stap 1)

1. Patch een rij pars en kies ze op **Programmeren**.
2. Tik op **Puls**: de lampen golven zacht op en neer, na elkaar. Zet
   **Spreiding** op 0: ze gaan samen. Draai **Snelheid** en **Grootte**: het
   effect loopt vloeiend door, zonder sprong.
3. Stop het effect en kies **Looplicht**: precies één lamp tegelijk aan. Kies
   **Om de 2**: twee groepen om en om. Tik een paar keer op **Tap**.
4. Zet de lampen eerst op 60% en start **Puls**: de golf zakt onder 60%.
5. Druk op **Stop**: het effect zakt in een seconde weg. **Effecten stoppen**
   op Afspelen stopt alles.

## Test voor de effecten (stap 2)

1. Kies de RGBW-pars en tik op **Regenboog**: de kleuren lopen door de rij.
   Zet **Spreiding** op 0: alle pars dezelfde kleur.
2. **Kleurwissel**: rood en blauw om en om. Verander een kleur, voeg er een
   toe met **+**, en zet **Vloeiend** aan.
3. Richt een moving head (bijv. op het midden van het toneel) en tik op
   **Cirkel**: hij draait een rondje om dat punt, zonder schokken. Draai
   **Grootte** omhoog: de cirkel wordt groter, maar blijft binnen een kwart
   van het bereik. Probeer **Acht** en **Zwaai pan**.
4. Heeft je moving head zoom of iris: **Zoom-puls**.

## Test voor de effecten (stap 3)

1. Kies drie lampen en tik op **Stappen-chase**.
2. Zet lamp 1 vol in de programmer en tik op **+ Stap**. Zet lamp 1 uit en
   lamp 2 vol: **+ Stap**. Zo ook voor lamp 3. De chase loopt nu 1, 2, 3.
3. Zet **Volgorde** op Heen en terug, en daarna op Willekeurig.
4. Zet **Overvloeien** op 50%: de lampen lopen zacht in elkaar over.
5. Maak een kleurpreset en voeg die als stap toe met **+ Preset…**. Pas de
   preset daarna aan: de chase verandert mee.
6. Haal een stap weg met **×**.

## Test voor de effecten (stap 4)

1. Kies vier lampen, start **Looplicht** en druk op **Opnemen**: cue 1 krijgt
   "+1 fx" en het looplicht loopt gewoon door.
2. Zet iets anders klaar en neem cue 2 op: het looplicht loopt nog.
3. Neem cue 3 op en vink bij het bewerken **Effecten uit** aan, Opslaan. GO
   naar cue 3: het looplicht zakt weg. Back naar cue 2: het komt terug.
4. Start **Knipper** op twee lampen en sla de programmer op een submaster op.
   Schuif die fader omhoog: het knipperen wordt sterker naarmate de fader
   hoger staat. Op 0 stopt het.
5. Sla de show op, open hem opnieuw: de effecten in de cues en op de fader
   zijn er nog.

## Test voor rook en haze

1. Patch een **Rookmachine met ventilator** en een **Hazer** (of jouw
   machines uit de bibliotheek). Rechtsboven verschijnt **Rook uit**, op
   Afspelen de kaart **Rook en haze**.
2. Tik **Stoot**: de rookmachine geeft 4 s rook (zie Uitvoer), de kop toont
   de resterende tijd. Druk tijdens de stoot op **Blackout**: de rook gaat
   gewoon door.
3. Houd **Rook** vast: rook zolang je vasthoudt, loslaten = uit.
4. Zet de **Haze-timer** aan: de hazer gaat 5 s aan, elke 60 s.
5. Tik **Rook uit**: alles op 0, de knoppen gaan uit. Nog eens tikken =
   loslaten.
6. Zet de hazer op 30% in de programmer en neem een cue op. Herstart
   Sterklicht: de hazer blijft uit tot je GO drukt.
7. Bewerk een cue, **Rook…**, zet een stoot aan. GO naar die cue: de stoot
   start.
8. Op de tablet (Cues): **Rookstoot** en de noodstop rechtsboven.

## Test voor MIDI-apparaten (effecten en rook)

1. Leg een looplicht op submaster 1 (zie stap 4 van de effecten) en zet de
   BCF2000 op **Masters**. Schuif fader 1 omhoog en draai draaiknop 1: het
   looplicht gaat sneller of langzamer; op het scherm staat "Snelheid …×".
2. Draai draaiknop 8: alle effecten gaan mee. Midden = normaal.
3. Beheer → MIDI-apparaten: leer **Rook (vasthouden)** op een knop van een
   ander MIDI-apparaat (of de BCF2000 in een andere preset). Houd de knop
   vast: rook (zie Uitvoer); loslaten = uit.
4. Leer **Rook uit (noodstop)** en **Effecten stoppen** en probeer ze.
5. Tablet, Toetsen: start een effect op de lichttafel. Op de tablet staat het
   onder **Effecten**, met **Tap** en **Stop**.

## Een nieuwe versie uitbrengen

Een nieuwe versie maak je op GitHub: **Releases → Draft a new release**, tik
bij **Choose a tag** een nieuw versienummer in zoals `v0.2.0` (altijd hoger
dan de vorige, drie getallen), kies `main` en druk op **Publish release**. De
CI bouwt dan de Windows-installer, het AppImage en het .deb-pakket met dat
versienummer en zet ze bij de release (duurt ongeveer een kwartier). Daarna
vindt **Zoeken naar updates** in Beheer de nieuwe versie.

## Test voor de updateknop

1. Beheer → **Updates**: je ziet je versie. **Zoeken naar updates** zegt
   "er is nog geen versie gepubliceerd" zolang er geen release is.
2. Maak een release `v0.2.0` (zie hierboven) en wacht tot de bestanden erbij
   staan. Installeer eerst de oude versie (0.1.0) en zoek opnieuw: "Versie
   0.2.0 is beschikbaar", en een geel bolletje bij Beheer.
3. **Nu bijwerken**: Windows start de installer; Linux (AppImage) vraagt om
   opnieuw te starten. Daarna staat in Beheer versie 0.2.0.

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
| `crates/control` | Bedieningspanelen: de abstractielaag, de BCF2000-driver en andere MIDI-apparaten |
| `crates/show` | Armaturen, OFL-import en ingebouwde bibliotheek (`ofl/`), patch, groepen, presets, programmer, cuelijst en afspelen |
| `crates/app` | De kern van het programma (opties, webserver en bedienpagina) en de browserversie `sterklicht` |
| `crates/desktop` | Het programmavenster (Tauri 2): start dezelfde kern en toont de bedienpagina in eigen vensters |

Voor ontwikkelaars: op Linux zijn `libasound2-dev` en `libwebkit2gtk-4.1-dev` nodig om te bouwen. `cargo test` draait alle tests, `cargo run -p sterklicht` start de browserversie, `cargo run -p sterklicht-desktop` het programmavenster. De installer bouw je in `crates/desktop` met `npx @tauri-apps/cli build`.
De duurtest (staat standaard uit): `SOAK_SECS=14400 cargo test --release -p sterklicht soak -- --ignored --nocapture`.
