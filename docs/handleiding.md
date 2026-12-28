# Handleiding

Hoe je Sterklicht installeert, start en gebruikt. Terug naar de [README](../README.md).

## Installeren

De nieuwste versie staat bij [Releases](https://github.com/Bonzo261/sterklicht/releases/latest).
Kies het bestand voor jouw computer (zie de tabel hieronder). Heb je Sterklicht
al, dan kan het ook via **Beheer** › **Updates**.

Nog geen release, of wil je de allerlaatste testversie? Bij elke wijziging
bouwt GitHub automatisch een versie voor Windows en Linux:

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
| `Sterklicht_…_android.apk` | Android 8 of nieuwer: shows afspelen zonder pc (zie [Android-app](#android-app)); als testversie een eigen download, `sterklicht-android` |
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

Ga naar **Beheer** › **Netwerk** en klik op **Uitgangen instellen…**. Daar kies je:

- de **netwerkkaart** die naar de nodes gaat, bijvoorbeeld de kabel naar je node en niet de wifi;
- **Art-Net**: aan of uit, en broadcast op die kaart of rechtstreeks naar een of meer nodes (IP-adressen);
- **sACN**: aan of uit, en multicast of naar één node.

Je keuze werkt direct, zonder dat het licht uitvalt, en wordt bewaard voor de
volgende keer in `%APPDATA%\Sterklicht\instellingen.json` (Windows) of
`~/.config/Sterklicht/instellingen.json` (Linux). Is de gekozen kaart er bij het
opstarten niet (kabel los), dan kiest Sterklicht er zelf een en meldt dat.

Standaard staat Art-Net aan, als broadcast, met 2 universes.

**Rechtstreeks naar nodes** (unicast) werkt via wifi meestal betrouwbaarder dan
broadcast. Kies bij Art-Net **Rechtstreeks naar deze nodes** en vul van elke node
het IP-adres in, of klik op **Nodes zoeken en toevoegen**. Achter het adres kies
je welke universes die node krijgt, bijvoorbeeld `1, 3-5`; leeg is alles. Een
node die uit staat, stoort de andere niet. Zitten er lampen op een universe die
geen enkele node krijgt, dan staat dat op **Beheer** › **Netwerk**.

**Aantal universes** (1 t/m 16) kies je in hetzelfde venster. Alleen universes
met lampen erop gaan het netwerk op, en universes waarvan je op **Kanalen** een
los kanaal open zet. Een lege show stuurt dus niets. Haal je de laatste lamp van
een universe weg, dan gaat die nog twee seconden op 0 mee, zodat er geen licht
blijft staan. Een USB-DMX-adapter krijgt zijn universe altijd. Open je een show
die meer universes gebruikt, dan komen die er vanzelf bij.

Heb je nog geen node, dan kun je er zelf een maken van een Raspberry Pi en een
USB-DMX-adapter, met de [Sterklicht-node](https://bonzo261.github.io/sterklicht/node.html).

Wil je zien of het signaal aankomt? De Android-app
[Art-Net Sniffer](https://bonzo261.github.io/sterklicht/sniffer.html) toont welke
Art-Net en sACN er op je netwerk binnenkomt.

### USB-DMX-adapter (zonder node)

Heb je geen node, dan kan DMX ook rechtstreeks uit de computer via een
USB-DMX-adapter. Onder **Beheer** › **Netwerk** › **Uitgangen instellen…**
staat **USB-DMX-adapters**. Sluit de adapter aan, klik op **Opnieuw zoeken**
en daarna op **Adapter toevoegen**. Kies per adapter de soort en welke
universe eruit komt. Dit kan naast Art-Net en sACN (bijv. universe 1 via USB
en universe 2 via een node), of in plaats daarvan (zet Art-Net dan uit).

| Soort | Voorbeelden | Let op |
|---|---|---|
| **uDMX** | Anyma uDMX en de vele klonen | Windows: eenmalig de **WinUSB**-driver erop zetten met [Zadig](https://zadig.akeo.ie) (kies "uDMX", driver WinUSB, Install Driver). Linux: met het .deb-pakket geregeld; met de AppImage eenmalig een udev-regel (staat in het programma). |
| **DMX USB Pro** | Enttec DMX USB Pro, DMXking ultraDMX Pro/Micro, Eurolite USB-DMX512 Pro | Verschijnt als COM-poort (Windows) of `/dev/ttyUSB…` (Linux). Geen COM-poort? Zet in Apparaatbeheer onder Geavanceerd "Load VCP" aan. |
| **Open DMX / FTDI** | Enttec Open DMX USB, goedkope "USB naar DMX"-kabels | Sterklicht maakt het DMX-signaal zelf, zo'n 40 keer per seconde. |
| **SandBox UMX2** | Sand Network Systems UMX2 | Twee aansluitingen (DMX 1 en DMX 2), dus twee universes. Kies één keer de firmware `sbumx2.bix` uit de SandNet-installatie met **Firmware voor UMX2 kiezen…**; dat bestand is van Sand en zit niet in Sterklicht. Windows: WinUSB via Zadig. Linux: met het .deb-pakket geregeld; met de AppImage eenmalig een udev-regel (staat in het programma). |

Op Linux heb je voor Pro en Open DMX toegang tot de seriële poort nodig:
`sudo usermod -aG dialout $USER` en opnieuw inloggen.

Wordt de adapter losgetrokken, dan zie je dat onderaan bij de uitgangen; zodra
hij terug is, gaat het licht vanzelf verder. Een adapter kan maar door één
programma tegelijk gebruikt worden: sluit QLC+ of ander lichtprogramma af.

### Art-Net-nodes vinden en instellen

Onder **Beheer** › **Netwerk** › **Art-Net-nodes** druk je op **Zoeken**.
Sterklicht vraagt dan alle Art-Net-nodes in het netwerk zich te melden
(ArtPoll) en toont na een paar seconden per node de naam, het IP-adres, het
MAC-adres, welke universe op elke uitgang zit (A, B, C, D) en de melding van
de node zelf. Een ● achter een uitgang betekent dat er op dat moment DMX
overheen gaat.

Met **Instellen…** geef je een node een andere korte of lange naam en kies je
de universe per uitgang (ArtAddress). Alle uitgangen van één node liggen in
hetzelfde blok van 16 universes (1–16, 17–32, …): dat is een regel van
Art-Net. Na het versturen vraagt Sterklicht de node opnieuw, zodat je ziet of
het gelukt is. Niet elke node laat zich op afstand instellen; dan blijft de
oude stand staan en stel je hem in met de eigen software of knoppen van de
node.

Andere instellingen, zoals failsafe, merge of het netwerkadres, kun je via
Art-Net niet doorgeven. Daarvoor opent **Webinterface openen** de eigen
webpagina van de node (`http://<IP-adres>`) in de browser van deze computer.
Niet elke node heeft een webinterface.

Vindt Sterklicht niets, controleer dan of de node aan staat, of de kabel goed
zit en of de computer in hetzelfde netwerk zit als de node (bijv. allebei een
adres in 2.x.x.x of 10.x.x.x). Gebruikt een ander programma op de computer al
Art-Net, dan werkt zoeken meestal gewoon; sommige nodes antwoorden dan alleen
niet.

### RDM: lampen op afstand vinden en instellen

Met RDM praat Sterklicht over dezelfde DMX-kabel terug met de lampen. Onder
**Beheer** › **RDM-lampen** druk je op **Zoeken**. Na een paar seconden zie je
per lamp:

- de naam, de fabrikant en het type (zoals de lamp het zelf vertelt);
- het UID (het unieke nummer van de lamp) en de soort (armatuur, dimmer, rook…);
- via welke node of adapter hij bereikbaar is, en de universe;
- het DMX-adres en de modus (met het aantal kanalen);
- **In de patch**: ✓ met het armatuurnummer als er in de patch een armatuur op
  precies dat adres staat. ⚠ betekent dat het aantal kanalen niet klopt met de
  patch, of dat de lamp kanalen gebruikt die in de patch bij een ander armatuur
  horen. "niet gepatcht" = er staat niets op dat adres.

Per lamp:

- **Identify** laat de lamp zich zien (knipperen, bewegen of een lampje; dat
  verschilt per lamp). Druk nog eens (**Identify uit**) om te stoppen, of
  **Identify alles uit** bovenaan.
- **Instellen…** stuurt een nieuwe naam, een nieuw DMX-adres en/of een andere
  modus naar de lamp zelf. Bij **of: adres van armatuur uit de patch** kies je
  een armatuur uit de patch: de lamp krijgt dan dat adres, en zo nodig de modus
  met hetzelfde aantal kanalen. Zo zet je de lampen in één keer goed volgens de
  patch, zonder de ladder op. Het adres kan alleen binnen de universe waar de
  lamp aan hangt.
- **Patchen…** opent Patch met universe, adres en naam al ingevuld (en het
  type, als Sterklicht een profiel met dezelfde naam heeft). Je kiest zelf nog
  het type en drukt **Toevoegen**.
- **↻** leest de lamp opnieuw uit.

Zodra je hebt gezocht, staat op **Patch** ook een kolom **RDM**: per armatuur
welke lamp er op dat adres is gevonden.

Zoeken verandert niets aan de lampen; er gaat pas iets naar een lamp als je op
**Versturen** of **Identify** drukt.

**Wat kan RDM?** Niet elke uitgang kan terugpraten met de lampen:

| Uitgang | RDM |
|---|---|
| Art-Net-node met RDM | Ja. De node zoekt zelf de lampen; Sterklicht vraagt zijn lijst op (ArtTodRequest) en stuurt de vragen via de node (ArtRdm). Niet elke node kan RDM, en bij sommige moet je het in de node zelf aanzetten. |
| Enttec DMX USB Pro (met RDM) en compatibel | Ja, rechtstreeks via USB. Sterklicht zoekt zelf de lampen, tussen de DMX door. Oudere Pro's en sommige klonen kunnen geen RDM: dan worden er geen lampen gevonden. |
| uDMX | Nee: een uDMX kan alleen zenden. |
| Open DMX / FTDI-kabel | Nee. |
| sACN | Nee: sACN kent geen RDM (zet Art-Net aan voor RDM, sACN mag daarnaast blijven). |

Onder de knop **Zoeken** staat na het zoeken per uitgang wat er gevonden is,
of waarom daar niet gezocht kon worden. Ook de lampen moeten RDM kunnen; oudere
en goedkope lampen kunnen het vaak niet en zie je dan niet in de lijst (ze
blijven gewoon werken).

Een RDM-lamp moet aan een RDM-geschikte splitter hangen, of direct aan de node.
Een gewone DMX-splitter laat alleen signaal de lijn op, niet terug.

### Opties

Bij het starten kun je ook opties meegeven, bijvoorbeeld
`sterklicht.exe --artnet 2.0.0.10 --universes 4` (dat werkt ook bij het
programma, via een snelkoppeling). Netwerkopties gelden dan
alleen voor die keer en gaan voor de bewaarde keuze.

| Optie | Wat het doet |
| --- | --- |
| `--artnet <IP>` | Art-Net naar dit adres: het IP van je node, of een broadcast-adres zoals `2.255.255.255`. Meerdere nodes: `--artnet 2.0.0.10,2.0.0.11` |
| `--no-artnet` | Geen Art-Net versturen |
| `--sacn` | Ook sACN versturen, via multicast |
| `--sacn-unicast <IP>` | sACN direct naar één node |
| `--interface <IP>` | IP-adres van de netwerkkaart die naar de nodes gaat |
| `--universes <N>` | Aantal universes, 1 t/m 64 (anders de keuze in Beheer › Netwerk) |
| `--port <N>` | Poort van de bedienpagina (standaard 8080) |
| `--reserve-port <N>` | Poort tussen hoofdcomputer en reservecomputer (standaard 8088, op allebei gelijk) |
| `--network` | Bedienpagina ook bereikbaar maken voor andere apparaten (bijv. een tablet) |
| `--no-browser` | Browser niet automatisch openen |
| `--no-bcf2000` | Niet zoeken naar een BCF2000 |
| `--no-streamdeck` | Niet zoeken naar een Stream Deck |

`sterklicht --help` toont alle opties.

### Nummering

Universes en kanalen tellen vanaf 1, zoals op een lichttafel.

| Sterklicht | Art-Net | sACN |
| --- | --- | --- |
| Universe 1 | Net 0, subnet 0, universe 0 | Universe 1 |
| Universe 2 | Net 0, subnet 0, universe 1 | Universe 2 |

## De indeling van het scherm

![Programmeren](img/programmeren.png)

**Bovenbalk.** Links staan de drie **werkstanden** (alleen op scherm 1):

| Stand | Tabbladen |
| --- | --- |
| Opbouwen | Patch, Toneel, Kanalen, Uitvoer |
| Programmeren | Programmeren, Toneel, Faders, Kanalen, Uitvoer |
| Spelen | Afspelen, Faders, Toneel |

Een stand toont alleen de tabbladen die je dan nodig hebt (en die bij dit
scherm horen), en onthoudt het tabblad waar je was. Rechts staan de status van
het netwerk en de BCF2000, de **programmer-badge** ("Programmer · 4", zolang er
iets in de programmer staat, met **Clear** ernaast), **Weergaven**, **?**,
het schermnummer, volledig scherm en **Beheer**.

**Onderbalk** (op elk scherm):

- de **commandoregel**, met daaronder de laatste melding, **Oops** en **↷**
  (zie hieronder) en **Keypad**. Keypad opent een zwevend toetsenblok dat je
  aan de kop kunt verslepen (dubbelklik op de kop = terug op zijn plek). Met
  **Vastzetten** blijft het open als je van tabblad wisselt;
- de **huidige cue** met voortgang en de volgende cue;
- de **speelbalk**: 7 submasters en de grandmaster, dezelfde 8 faders als de
  BCF2000 in de stand Masters. ▲ en ▼ wisselen de pagina;
- **Blackout**, **Pause**, **Back** en **GO**. Op Afspelen staan Pause, Back
  en GO al groot in beeld; daar zijn ze in de onderbalk weg.

**Oops (ongedaan maken).** Oops draait de laatste wijziging aan de show of de
programmer terug, tot 50 stappen terug; **↷** doet hem opnieuw. Met de muis
erop zie je wat er teruggedraaid wordt. Op het toetsenbord: **Ctrl+Z** en
**Ctrl+Y** (of Ctrl+Shift+Z). Slepen aan een schuif telt als één stap. GO,
Back, de masters, Stellen en rook tellen niet mee. Na een herstart begint de
geschiedenis leeg (de back-ups blijven).

**Infostand (?).** De uitlegteksten zijn verborgen zodat het scherm rustig
blijft. Tik op **?**: de uitleg verschijnt, en een tik op een knop of vak doet
dan niets, maar toont wat het is. Nog een keer **?** of **Esc** zet de
infostand uit.

**Weergaven.** Met **Weergaven** bewaar je hoe een scherm erbij staat:
werkstand, tabblad, de gekozen tabjes, tegels of lijst, het keypad en de stand
van Toneel. Tik een weergave aan om terug te gaan, of druk **Alt+1** tot
**Alt+9**. Rechts klikken of lang drukken = hernoemen, overschrijven of
verwijderen. Weergaven worden per scherm op deze computer bewaard, niet in het
showbestand.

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
profiel in je show en staat het klaar bij Armaturen toevoegen. Kanalen
die van functie wisselen worden ook gelezen, en bij LED-bars, pixelbuizen en
pixelparren krijgt elke pixel zijn eigen kleur (zie
[Pixels](#pixels-ledstrips-en-ledbars)). Kies daarvoor de modus met de pixels:
de korte modus kleurt de hele bar tegelijk.

De bibliotheek bijwerken doe je bij **Beheer** › **Armatuurbibliotheek**:
**Bijwerken via internet** haalt de nieuwste versie van GitHub. Heeft de
lichtcomputer geen internet, download dan op een andere computer de zip van
[github.com/OpenLightingProject/open-fixture-library](https://github.com/OpenLightingProject/open-fixture-library)
(**Code** › **Download ZIP**) en kies die met **Bijwerken uit zip-bestand…**.
Profielen die al in je show zitten veranderen daardoor niet.

Een los bestand kan ook: kies op open-fixture-library.org **Download** ›
**Open Fixture Library JSON** en lees het in met **Profiel inlezen (GDTF,
OFL)…**. Met dezelfde knop lees je **GDTF**-bestanden: profielen die
fabrikanten zelf uitgeven, zie [GDTF en MVR](#gdtf-en-mvr).

Staat je armatuur er niet tussen, maak hem dan zelf met **Eigen armatuur
maken…**: geef fabrikant en naam, en per kanaal een naam en een functie
(intensiteit, rood, pan, gobo, … of een eigen naam). Een 16-bits functie
(bijv. Pan met Pan fijn) maak je met een tweede kanaal met dezelfde functie en
het vinkje **Fijn**. Bij **Begin** zet je de beginwaarde (kleurkanalen staan
standaard op 255), en bij **Bereiken** kun je vaste standen opgeven, zoals
`Open=0, Strobe=128`; die verschijnen als knoppen bij het programmeren. Een
armatuur kan meerdere modi hebben. Met **Bewerken** pas je later een profiel
aan (ook een ingelezen OFL- of GDTF-profiel), met **Kopie** maak je er een variant van.

**Profielen delen.** Op [de website](https://bonzo261.github.io/sterklicht/profielen.html)
staan profielen die anderen hebben gemaakt. Je leest ze in met **Profiel
inlezen (GDTF, OFL)…**. Heb je zelf een armatuur gemaakt, druk dan bij
**Profielen** op **Delen…**. Sterklicht slaat het profiel op als zip-bestand en
opent in je browser het formulier om het in te sturen. Daarvoor heb je een
gratis account op GitHub nodig. Het profiel komt pas op de website als het is
nagekeken. Wil je het maar aan één iemand geven, sla het dan op met **GDTF** en
stuur dat bestand.

Met **Patchlijst afdrukken** maak je een lijst om mee te nemen op de vloer:
per lamp nummer, naam, type, modus, adres (van t/m) en de stand van de
DIP-switches (schakelaar 1 = 1, 2 = 2, 3 = 4, … 9 = 256). Kies de volgorde op
nummer, op adres (per universe) of op plek op het toneel. Staan er lampen op
het tabblad **Toneel**, dan komt er een tweede blad bij met de plattegrond, met
bij elke lamp het nummer en het adres. Kies in het afdrukvenster van de browser
een printer of **Opslaan als PDF**.

**Omkeren en grenzen.** Kies een of meer armaturen in de lijst en druk op
**Omkeren en grenzen…**. Daar zet je per lamp:

- **Pan omkeren** of **Tilt omkeren**, voor een moving head die andersom
  hangt;
- **Pan en tilt wisselen**, voor een lamp die een kwartslag gedraaid hangt;
- **Hoogste intensiteit**, bijvoorbeeld 80% voor een lamp die te fel is of
  die je wilt sparen. Vol is dan 80%.

Dit geldt pas bij de DMX-uitvoer: cues, presets, Live licht en de tegels
blijven gewoon kloppen, dus een omgekeerde lamp beweegt in een positiepreset
dezelfde kant op als de rest. Eerst wordt gewisseld, dan omgekeerd. In de
kolom **Opties** zie je wat er per lamp is ingesteld.

**Armatuur wisselen.** Hangt er een ander type lamp dan waarmee je de show
hebt gemaakt, kies dan de armaturen in de lijst en druk op **Wisselen…**. Kies
het nieuwe type en de modus. Nummers, namen, plek op het toneel en groepen
blijven. Cues, presets, submasters en de programmer gaan mee:

- een kleur in RGB wordt omgerekend naar CMY als de nieuwe lamp alleen CMY
  heeft, en andersom;
- wit dat de nieuwe lamp niet heeft, gaat op in rood, groen en blauw;
- een gobo, kleurvak of prisma gaat naar het vak met dezelfde naam (of
  dezelfde kleur) op de nieuwe lamp. Is er geen vak met die naam, dan blijft
  de waarde staan en meldt Sterklicht hoeveel dat er zijn;
- waarden voor iets wat de nieuwe lamp niet heeft (bijvoorbeeld pan bij een
  par) blijven bewaard maar doen niets. Wissel je terug, dan werken ze weer.

Heeft de nieuwe modus meer kanalen, vink dan **Adressen opnieuw achter
elkaar** aan: de lampen komen dan na elkaar te liggen, vanaf het adres van de
eerste. Past het niet, dan verandert er niets en zie je waarom. Een profiel
dat nog niet in de show zit, lees je eerst in of haal je uit de bibliotheek.
Ook **Wijzigen** zet de waarden om als je daar het type of de modus verandert.
Wisselen kun je ongedaan maken.

### GDTF en MVR

**GDTF** is het bestandsformaat waarin fabrikanten als Robe, Clay Paky, GLP en
Elation de profielen van hun lampen uitgeven. Je vindt ze (met een gratis
account) op [gdtf-share.com](https://gdtf-share.com) en vaak op de site van de
fabrikant. Kies bij **Profielen** op Patch **Profiel inlezen (GDTF, OFL)…** en
het `.gdtf`-bestand; het profiel staat daarna klaar bij Armaturen toevoegen.
Alle modi, kleurenwielen, gobo's en standen van de shutter komen mee, en bij
bars en pixelparren ook de plek van elke pixel. Zones van een wash en de losse
lampen van een blinder zijn ook pixels. De 3D-modellen uit het bestand
gebruikt Sterklicht niet.

**MVR** is een compleet lichtplan uit een tekenprogramma zoals Vectorworks of
Capture, of uit een andere tafel zoals grandMA3. Zo lees je het in:

1. Kies op Patch **Lichtplan inlezen (MVR)…** en het `.mvr`-bestand. Er
   verandert nog niets: je ziet eerst wat er in het plan zit en wat er niet lukt.
2. Bestaat een nummer al in je show, kies dan of die lampen worden
   **bijgewerkt** (type, adres en plek uit het plan; je cues, namen en
   omkeringen blijven) of dat ze er **bij** komen met een nieuw nummer.
   Bijwerken is handig als je een nieuwe versie van hetzelfde plan krijgt.
3. Kies of de **plek op het toneel** meekomt, en waar het **nulpunt** van het
   plan ligt. Meestal is dat het midden van de voorrand; Sterklicht doet zelf een
   voorstel. Het toneel wordt zo nodig groter.
4. Druk op **Inlezen**. Staat het niet goed, dan draait **Oops** alles in één
   keer terug.

Lampen krijgen het nummer, de naam en het adres uit het plan. Zonder adres
krijgen ze het eerste vrije. Lampen aan dezelfde trek, brug of toren hangen in
Sterklicht ook aan een ophangpunt met die naam. Goed om te weten:

- Een lamp waarvan het profiel niet in het plan zit, wordt overgeslagen. Lees
  eerst het GDTF-bestand in en daarna het plan nog een keer (met bijwerken).
- Plannen uit Capture bevatten soms profielen die niet zeggen wat de kanalen
  doen. De lampen staan dan wel op hun plek en adres, en Sterklicht meldt het.
  Kies ze op Patch en geef ze met **Wisselen…** een profiel uit de bibliotheek.
- Past een lamp niet omdat er op dat adres al een andere staat, dan staat dat in
  het overzicht.
- Gebruikt het plan meer universes dan Sterklicht nu heeft, dan komen die erbij,
  tot en met universe 16. Dat staat in het overzicht.
- Truss, decor en andere 3D-voorwerpen komen niet mee.
- De draaiing van moving heads in 3D is nog niet met echte lampen gecontroleerd.

**Opslaan** kan ook, bij **Profielen** op Patch:

- **GDTF** achter een profiel in je show slaat dat profiel op als
  `.gdtf`-bestand. Zo geef je een zelfgemaakt profiel door aan iemand anders,
  ook als die geen Sterklicht gebruikt. Er zit geen 3D-model in.
- **Lichtplan opslaan (MVR)** slaat alle lampen op met hun profiel, nummer,
  naam, adres, plek en ophangpunt, bijvoorbeeld voor een tekenprogramma. Cues,
  presets, groepen, decor, en omkeringen en grenzen van lampen gaan niet mee.
  Bewaar je show daarom altijd ook gewoon als showbestand.

In het programmavenster komt het bestand in de map Downloads; onderin staat waar.
Het openen in grandMA3, Vectorworks en Capture zelf is nog niet getest.

### Toneel

Een bovenaanzicht van het toneel, met het publiek onderaan. Stel rechts de
breedte en diepte in (meters). Zet lampen op hun plek door ze bij **Nog niet op
het toneel** aan te tikken en daarna op het toneel, of met **Allemaal in een
rij voorop**.

- **Verplaatsen**: sleep een lamp naar zijn plek (stapjes van 25 cm). Rechts
  stel je dan de hoogte, de draaiing (0° = naar het publiek) en de kanteling in
  (0° = recht naar beneden, 90° = horizontaal, 180° = recht omhoog), of haal je
  hem van het toneel. Een moving head kantelt met zijn eigen tilt.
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
Gewone lampen schijnen in hun **draaiing** (0° = naar het publiek,
180° = naar achteren) en **kanteling** (40° als je niets invult), moving heads volgens pan en tilt. De bundel is 30°
(moving head 18°, of volgens de zoom als die er is); hoe hoger de lamp hangt,
hoe langer en breder de driehoek. Het is een benadering om snel te zien wat er
aan staat, geen lichtberekening.

Naast de knop **Live licht** kies je de **kwaliteit**. **Normaal** tekent de
bundels hooguit 30 keer per seconde; zonder grafische chip worden het bij meer
dan 120 brandende lampen vanzelf vlekken. **Laag** tekent altijd vlekken en
ververst 6 keer per seconde: kies dat op een eenvoudige laptop met veel
lampen. **Hoog** tekent altijd bundels, zo vaak als het scherm kan. Sterklicht
tekent Live licht via de grafische chip als die er is, en alleen als er iets
verandert. De keuze geldt per scherm.

Elke lamp toont live zijn kleur en intensiteit. Een moving head (vierkant
kader) toont met een streep ongeveer waar hij heen schijnt.

**3D-weergave**: tik op **3D** en je ziet het toneel in de ruimte, met de
ophangpunten, de lampen, hun bundels en de lichtvlekken op de vloer en het
achterdoek. Alles staat op de plekken en hoogtes van het bovenaanzicht, en
loopt live mee met cues, effecten en de programmer (en met Preview).

- **Rondkijken**: sleep om te draaien, sleep met de rechtermuisknop, Shift of
  twee vingers om te schuiven, en zoom met het wiel of door te knijpen.
  **Zaal**, **Schuin**, **Zijkant** en **Boven** zijn vaste standpunten.
- **Selecteren**: tik een lamp aan; tik ernaast om de selectie leeg te maken.
  Rechts stel je dan hoogte, draaiing en kanteling in en zie je de bundel
  meteen meebewegen. Verplaatsen en ophangpunten tekenen doe je in het
  bovenaanzicht: tik nog eens op **3D**.
- **Richten**: zet **Richten** aan, kies moving heads en tik waar ze heen moeten
  schijnen: de vloer, het achterdoek, decor of een poppetje. Pan en tilt gaan
  per lamp naar de programmer, dus je neemt ze op in een cue of preset zoals
  altijd. Sleep het gele kruis om bij te sturen. Een gele stippellijn toont waar
  elke gekozen lamp heen wijst, ook als hij uit is. Elke lamp kiest de kortste
  draai; kan hij er niet bij, dan blijft hij staan en krijg je een melding.
  **Let op:** richten is nog niet met echte moving heads getest.
  Of het klopt met het echte toneel hangt af van plek, hoogte en draaiing op
  Toneel. Draait een lamp in het echt de andere kant op, zet dan **Pan
  omkeren** of **Tilt omkeren** aan bij Patch.
- **Haze**: hoe goed je de bundels in de lucht ziet. Helemaal links zie je
  alleen de lichtvlekken. Dit is alleen beeld; het bedient de hazer niet.
- **Gobo's**: een gobo zie je in de lichtvlek en als strepen in de bundel, en
  hij draait mee als het profiel weet wanneer hij draait. Het zijn
  standaardvormen (stippen, sterren, lijnen, …), gekozen op de naam in het
  profiel; niet het echte plaatje van jouw lamp.
- **Strobe en shutter**: een lamp met de shutter dicht is donker, en een strobe
  knippert rustig, hoe snel de echte ook staat.
- **Kwaliteit** is dezelfde keuze als bij Live licht. Laag tekent geen bundels.

Een losse moving head lager dan 1,5 m staat in 3D op de vloer en schijnt in het
midden recht omhoog. Hoe ver hij draait en hoe breed de bundel is komt uit het
profiel; staat het er niet in, dan rekent Sterklicht met 540° pan, 270° tilt en
een bundel van 18° (gewone lamp 30°). Lampen die al in je show stonden kennen die
hoeken pas als je hun profiel opnieuw uit de bibliotheek toevoegt. 3D blijft een
benadering: licht weerkaatst niet. Elk scherm onthoudt
zelf of 3D aan staat en waar je kijkt. 3D gebruikt de grafische chip (WebGL);
zonder grafische chip werkt het ook, maar minder scherp en minder vloeiend.

**Decor**: in de stand **Decor** (en altijd in 3D) zet je blokken, wanden,
zuilen en poppetjes op het toneel. In 3D vangen ze licht en geven ze schaduw, zo
zie je of een gezicht belicht is en waar een wand het licht tegenhoudt.

- Voeg rechts een stuk toe en sleep het naar zijn plek (stapjes van 10 cm). In
  3D tik je het eerst aan; daarna kun je het slepen.
- Rechts stel je naam, kleur, maten, draaiing en plek in. Met **Boven de vloer**
  zet je iets hoger, bijvoorbeeld een poppetje op een praktikabel van 0,4 m.
- Decor staat in de show en stuurt niets aan. Maximaal 100 stukken; staan er meer
  dan 24 vormen in één bundel (een poppetje telt voor twee), dan geven alleen
  de dichtstbijzijnde schaduw.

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

Rechts kies je met de tabjes (Intensiteit, Kleur, Positie, Beam, Overig,
Effecten, Alles) wat je ziet. **Alleen gewijzigd** toont alleen wat al in de
programmer staat, **Compact** zet de schuiven in twee kolommen. Bij Kleur staat
ook een palet met **Lee-filterkleuren**.

- **Pools**: bovenaan staan de groepen en presets als tegels, met tabjes
  Groepen, Intensiteit, Kleur, Positie en Beam. Tik op een tegel om hem toe te
  passen. De laatste tegel (**+**) slaat de selectie op als groep, of de
  waarden van de selectie als preset. Lang drukken of rechts klikken =
  verwijderen.
- **Tabblad Presets**: vier rasters naast elkaar, standaard Groepen, Kleur,
  Positie en Beam. Met de keuzelijst boven een raster zet je er iets anders
  neer, zoals Intensiteit of Macro's; elk scherm onthoudt zijn eigen keuze.
  - Tik op een groep en dan op presets om ze toe te passen. Een gele rand =
    staat nu aan. Een vage tegel heeft niets voor de gekozen lampen.
  - Elke tegel heeft een vaste plek: verwijder je er een, dan blijft die plek
    leeg. Tik op een lege plek (**+**) om daar op te slaan. Per bladzijde zijn er
    21 plekken; met ◀ en ▶ blader je.
  - Kleurtegels tonen de kleuren van de lampen, positietegels het toneel van
    boven met een stip waar elke lamp de vloer raakt (zaal onder), en beamtegels
    de vorm van de bundel. Bij veel lampen zie je er een paar.
  - **Verplaatsen**: sleep een tegel, of tik erop en dan op de nieuwe plek. Staat
    daar al iets, dan wisselen ze. Tik weer op Verplaatsen (of Esc) als je klaar
    bent. Het nummer van een preset verandert niet, dus cues, panelen en de
    commandoregel blijven kloppen.
  - **Bijwerken**, **Naam** en **Verwijderen**: tik op de knop en dan op de tegel.
  - Zet het tabblad ook op een tweede scherm bij Beheer › Schermen, of open het
    op een tablet via **Volledig**.
- **Presets** worden by reference bewaard: cues onthouden welke preset ze
  gebruiken. Pas je de preset later aan, dan veranderen al die cues mee.
- **Armaturen** zie je als **tegels** of als **lijst**. De lijst toont per lamp
  intensiteit, kleur, pan, tilt, beam en overig, met een kleur per waarde:
  geel = in de programmer, blauw = de huidige cue verandert hem, wit = de
  huidige cue zet hem (gelijk aan ervoor), grijs = getrackt uit een eerdere cue.
- **Encoderbalk** onderaan: kies een soort, en de eigenschappen van de selectie
  staan op 8 encoders. Slepen (omhoog of naar rechts = meer), scrollen of − en
  +. Bij een kleurenwiel of gobowiel toont de encoder de naam van het vak. Een
  geel kader = de eigenschap staat in de programmer. Dezelfde 8 liggen op de
  draaiknoppen van de BCF2000 (stand Kanalen).
- **Lamp voor lamp** (rechts in de encoderbalk): met **Lamp ▶** en **◀ Lamp**
  werk je aan één lamp uit de selectie tegelijk, in de volgorde waarin je ze
  koos. Die lamp krijgt een geel kader, en encoders, schuiven, presets en Home
  gelden alleen voor hem. **Alle lampen** gaat terug naar de hele selectie.
  **Highlight** zet de lampen waar je aan werkt vol in open wit, zodat je ziet
  welke het is. Een kleur of positie uit de programmer blijft wel staan.
  Highlight komt nooit in een cue.
- **Fan**: zet Fan aan en draai een encoder. De waarde spreidt zich dan over de
  lampen: de eerste gaat omlaag, de laatste omhoog en het midden blijft staan.
  De encoder toont de waarde van de eerste en de laatste lamp, bijv. `25–75%`.
  Handig voor een waaier van pan of een verloop in intensiteit.

**Opnemen** maakt een nieuwe cue (nummer leeg = automatisch, of typ bijv.
`2.5`). **Bijwerken** voegt de programmer toe aan de huidige (of getypte) cue.
Na opnemen is de programmer leeg en staat de cuelijst op die cue, dus het
toneel blijft gelijk. Een cue bewaart alleen wat hij verandert; de rest loopt
door uit eerdere cues (tracking). Met **Alleen deze cue** geldt een wijziging
alleen in die ene cue.

**Blind.** Met **Blind** (naast Opnemen) werk je in de programmer zonder dat
het toneel verandert. Wat je instelt gaat niet naar de lampen; het publiek
blijft de lopende cue zien. Bovenin staat dan een blauw **BLIND**. Neem je op,
dan komt de cue in de lijst, maar de cuelijst blijft staan waar hij stond.
Zet Blind uit om de programmer weer live te zien.

**Preview.** Met **Preview…** kies je een cue (standaard de volgende) en zie je
op dit scherm hoe die eruitziet: tegels, lijst, Toneel en Live licht tonen dan
die cue, met een paarse stippelrand en bovenin **Preview cue 3 ✕**. De
uitvoer naar de lampen verandert niet. In Blind zie je de programmer bovenop
die cue, zodat je een cue in het donker kunt bijwerken. Tik op ✕ om te
stoppen. Bij Afspelen kan het ook met **Preview** onder de cuelijst, voor de
gekozen cue. Preview geldt alleen voor het scherm waarop je hem aanzet.

### Effecten

Op **Programmeren** staat het blok **Effecten**. Kies lampen (of een groep) en
tik op een effect. Het loopt meteen en zwelt in een seconde aan.

- **Intensiteit**: Puls, Looplicht, Knipper, Klap (fel en dan uitdoven),
  Flikker, Bliksem, Zaagtand.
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

- **Beeld**: een foto of GIF over je lampen. Zie [Foto's en GIF's](#fotos-en-gifs).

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
gewoon op.

### Effecten op muziek

Sterklicht kan meeluisteren met de muziek en effecten op de maat laten lopen.

1. Sluit het geluid aan. Een lijnkabel vanaf de mixer naar een lijningang of
   USB-geluidskaart werkt het best. Een microfoon bij een speaker kan ook.
2. Kies in **Beheer › Muziek** de **Geluidsingang** en zet **Meeluisteren** aan.
   De balk laat zien of er geluid binnenkomt. Na een seconde of vijf muziek staat er
   "maat gevonden" met het tempo.
3. Zet op **Programmeren** bij een lopend effect **Op de maat** aan en kies
   hoeveel tellen **Eén rondje** duurt. Bij een looplicht over vier lampen gaat
   met 4 tellen elke tel de volgende lamp aan. Bij een stappen-chase kies je
   hoelang **Eén stap** duurt.

Zo'n effect neem je gewoon op in een cue of zet je op een fader. Klap met 1 tel
en Kleurwissel met 2 of 4 tellen doen het op een paar ledparren al goed.

Bovenaan bij Effecten, en op **Afspelen**, staat een balk met de vier tellen
van de maat, het tempo, **Meeluisteren** en **Tik mee**.

**Tik mee.** Sterklicht hoort de tellen, maar niet welke de 1 is. Tik één keer
op de 1 en alle effecten beginnen daar. Tik vier keer of vaker mee en je geeft
ook het tempo aan. Dat helpt als het licht half of dubbel zo snel gaat als je
wilt, of precies tussen de tellen valt. Het werkt ook zonder geluidsingang. De
functie **Maat tikken** kun je op een knop van je paneel leggen.

**Stopt de muziek**, dan loopt het licht door op het laatste tempo. Een nieuw
nummer pakt Sterklicht na een paar seconden vanzelf op.

**Komt het licht te laat of te vroeg?** Vul bij **Licht eerder** een aantal
milliseconden in, bijvoorbeeld 40.

**Waar het minder goed gaat.** Muziek met een duidelijke drum of bas gaat het
best. Rustige of klassieke muziek, een wisselend tempo en veel stemmen door een
microfoon maken het lastig. Tik dan zelf mee, of gebruik cues.

**Samen met LTC.** Tijdcode en muziek mogen op dezelfde ingang staan, op
verschillende kanalen. Kies dan bij **Kanaal** het kanaal met de muziek. De
snelheidsfaders werken bij effecten op de maat in stappen: half, gewoon of
dubbel zo snel.

### Pixels: ledstrips en ledbars

Van ledstrips, ledbars, pixelbuizen en pixelparren kan elke pixel een eigen
kleur en intensiteit hebben.

**Patchen.** Een bar of buis zoek je op in de armatuurbibliotheek; kies de
modus met de pixels. Voor een ledstrip kies je op Patch, bij Profielen,
**Ledstrip maken…**: vul het aantal pixels, de lengte en de volgorde van de
kleuren in (staat op de strip of in de controller, vaak GRB). De strip staat
daarna klaar bij Armaturen toevoegen. Je hebt een controller nodig die Art-Net,
sACN of DMX begrijpt. In één universe passen 170 pixels RGB of 128 pixels
RGBW; is de strip langer, patch hem dan in stukken.

Had je zo'n bar al in een show van vóór deze versie? Voeg het profiel dan
opnieuw toe uit de bibliotheek, dan komen de pixels erin. Waarden die je toen
per pixel als losse functie had opgenomen, moet je opnieuw maken.

**Kleuren.** Kies je een bar of strip, dan kleur je eerst gewoon de hele lamp.
Op de tabjes Intensiteit en Kleur staan ook zijn **Pixels**: tik of sleep over
de vakjes om er een paar te kiezen, en kleur en intensiteit gaan alleen
daarheen. Met **Fan** loopt een waarde uit over de gekozen pixels. **Hele
lamp** zet de keuze weer uit. Goed om te weten:

- Geef je daarna de hele lamp een kleur, dan vervallen de losse kleuren.
- De intensiteit van een pixel telt binnen die van de lamp: staat de lamp op
  50% en de pixel op 50%, dan brandt de pixel op 25%. Staat de lamp uit, dan
  zie je niets.
- Losse pixels gaan gewoon mee in cues, presets en submasters, en faden mee.

**Effecten.** Effecten op kleur en intensiteit (regenboog, looplicht, vuur)
lopen over de pixels, ook over meer strips heen. Met de volgorde **Links →
rechts** kijkt Sterklicht waar elke pixel op het toneel zit, dus een strip die
andersom hangt loopt vanzelf goed mee. Zet **Per pixel** uit om elke bar als
één lamp te laten meedoen.

**Op het Toneel** staat een strip op ware lengte, met de kleur van elke pixel.
Draai hem met het hendeltje of het vakje Draaiing: bij 0° ligt hij dwars, met
pixel 1 links. In 3D is een strip nog één lamp, met de gemiddelde kleur van zijn
pixels.

### Foto's en GIF's

Leg een foto of GIF over je lampen: elke lamp krijgt de kleur die het beeld op
zijn plek heeft. Bij ledstrips en bars geldt dat per pixel. Het werkt met alle
lampen die kleur mengen: parren, spots, moving heads, bars en strips.

1. Zet de lampen op het **Toneel** op hun plek.
2. Kies ze op **Programmeren** en zet hun intensiteit open. Het beeld stuurt
   alleen de kleur.
3. Tik bij **Effecten** op **Foto of GIF…** en kies een bestand (JPG, PNG, WebP,
   BMP of GIF, hooguit 40 MB). Het beeld loopt meteen en krijgt een eigen knop,
   zodat je het later nog eens kunt gebruiken.

Daarna stel je in:

- **Vlak**: **Lampen** legt het beeld precies om de gekozen lampen, **Toneel**
  over het hele toneel. **Van boven** kijkt op de plattegrond: de bovenkant van
  het beeld is achter op het toneel. **Vanuit de zaal** gebruikt de hoogte van
  de lampen, handig voor lampen boven elkaar.
- **Beweging**: laat het beeld naar links, rechts, omhoog of omlaag schuiven,
  één keer rond per rondje. Zo beweegt ook een gewone foto.
- **Snelheid**: een GIF begint op zijn eigen snelheid.
- **Sterkte**: hoeveel van het beeld over de kleur van de lampen heen komt.

Een beeld gaat net als elk effect mee in cues en op faders. Goed om te weten:

- Weinig lampen betekent een grof beeld: met vier parren zie je vier
  kleurvlakken. Kies dan beelden met grote, heldere kleuren.
- Zwart in het beeld is uit.
- Bij moving heads telt waar ze hangen, niet waar ze heen schijnen.
- Sterklicht maakt het beeld klein (64 punten breed of hoog, hooguit 150
  beelden) en bewaart het in de show. Met **×** haal je het eruit, zolang geen
  cue of fader het gebruikt.
- Video's kun je nog niet inlezen. Maak er een GIF van, liefst korter dan een
  halve minuut.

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
**Pause** zet een fade stil (GO of nog eens Pause gaat verder).

Cues bewerk je **in de lijst zelf**: tik een cue aan, en tik dan op het
nummer, het label of een tijd om dat te wijzigen. **Enter** bewaart, **Tab**
gaat naar het volgende vak, **Esc** gaat terug. Onder de lijst staan dan de
knoppen voor de gekozen cue: **Effecten uit**, **Ga naar**, **Kopiëren…**,
**Rook…** en **Verwijderen**. Met **Kopiëren** maak je een nieuwe cue. De kopie krijgt precies hetzelfde beeld,
label en tijden; de cues erna blijven zoals ze waren. Een nummer tussen twee
cues (bijv. `2.5`) kan ook.

**Scènes en notities.** Met **Notitie…** onder de lijst geef je de gekozen
cue een **scènekop** en een **notitie**. De scènekop staat als geel
tussenkopje boven de cue, zodat je de lijst per scène ziet. De notitie staat
klein onder het label, en groot bij **Huidige cue** zolang die cue speelt. Bij
**Volgende** zie je de notitie van de volgende cue, bijvoorbeeld "GO als de
deur dichtgaat".

**Cues die vanzelf starten.** In de kolom **Start** staat hoe een cue begint:

| Start | Wat er gebeurt |
| --- | --- |
| GO | Gewoon: de cue wacht op GO |
| Volgt | Start vanzelf zodra de vorige cue helemaal klaar is (fade en delay) |
| Na … s | Start vanzelf dat aantal seconden nadat de vorige cue begon |
| Tijdcode | Start als de tijdcode dit punt passeert (zie [Tijdcode en tijdstip](#tijdcode-en-tijdstip)) |
| Tijdstip | Start elke dag op deze tijd, bijvoorbeeld 19:45 |

Tik op het vakje Start van de gekozen cue om het te wijzigen. Zo maak je een
reeks die met één GO loopt, bijvoorbeeld een bliksem of een zonsopkomst in
stappen. Een reeks loopt alleen vanzelf na GO, niet na Back of Ga naar. Pause
houdt hem ook vast. Bij **Volgende** (op Afspelen en in de onderbalk) zie je
"volgt vanzelf" of "vanzelf over 2,5 s".

**Tijden per soort.** Met **Tijden…** geef je kleur, positie en beam een eigen
fadetijd en delay. Intensiteit volgt altijd In, Uit en Delay van de cue. Zo
kan een kleur in 6 seconden verlopen terwijl het licht in 2 seconden aangaat,
of een moving head pas na 1 seconde gaan bewegen. Een cue met eigen tijden
krijgt het labeltje **tijden** in de lijst.

**Delen (part cues).** Met **Delen…** geef je groepjes lampen binnen één cue
hun eigen fade in, fade uit en delay. Typ de lampen als `1-4, 7` of
`groep 2`; de huidige selectie staat al ingevuld bij een nieuw deel. Lampen die
niet in een deel staan, volgen de tijden van de cue. Zo gaat bijvoorbeeld het
front in 3 seconden aan en komt het tegenlicht pas na 2 seconden, in 6
seconden. Eigen tijden voor kleur, positie en beam gelden ook voor de delen.
Een cue met delen krijgt het labeltje **2 delen** (met de muis erop zie je
welke).

**Trackingoverzicht.** Met **Tracking** (naast Lijst, boven de cuelijst) zie
je alle cues onder elkaar en alle lampen naast elkaar. Kies erboven de soort:
Intensiteit, Kleur, Positie, Beam of Overig. Per vakje zie je wat de cue met
die lamp doet:

| Vakje | Betekenis |
| --- | --- |
| licht, vet | de cue verandert de waarde |
| met een rand | blok: de cue zet dezelfde waarde nog eens (de lamp verandert niet, maar latere wijzigingen in eerdere cues lopen hier niet meer door) |
| grijs | getrackt: de waarde loopt door uit een eerdere cue |
| rood | de lamp gaat uit in deze cue |
| leeg | de lamp is nog niet gebruikt |

Bij intensiteit en positie staat de waarde in het vakje, bij kleur en beam de
naam van de preset (of een stip). Met de muis op een vakje zie je alle
waarden. De cue die speelt heeft een gele rand; tik op een cue om hem te
kiezen, net als in de lijst.

**Move in Black.** Met de knop **Move in Black** boven de cuelijst zet je dit
aan. Lampen die uit staan en in de volgende cue aangaan, krijgen dan in het
donker alvast hun kleur, positie en beam uit die cue. Bij GO gaan ze direct
goed aan, zonder dat je ze ziet draaien of van kleur wisselen. Het klaarzetten
begint als de cue klaar is, na een korte wachttijd (standaard 1 s) en duurt
standaard 2 s; beide stel je in met dezelfde knop. Bij **Volgende** zie je
hoeveel lampen er klaarstaan. Rook en intensiteit worden nooit klaargezet.

### Tijdcode en tijdstip

Met tijdcode loopt het licht precies gelijk met muziek of video. Een tijd is
uren:minuten:seconden:beelden, bijvoorbeeld `00:01:30:12`; `1:30` mag ook.

Kies in **Beheer › Tijdcode en triggers** waar de tijd vandaan komt:

| Bron | Wanneer |
| --- | --- |
| Eigen klok van Sterklicht | Je start de klok zelf, tegelijk met de muziek |
| MIDI-tijdcode (MTC) | Een audioprogramma of recorder stuurt MTC via een MIDI-aansluiting |
| Art-Net-tijdcode | Een mediaserver of ander programma stuurt ArtTimeCode via het netwerk |
| LTC (geluidssignaal) | De tijdcode staat als geluid op een spoor van een recorder, speler of audioprogramma |

MTC via de aansluiting van de BCF2000 of MIDIcon werkt niet: die zijn van hun
eigen paneel.

**LTC aansluiten.** Verbind het tijdcodespoor met een lijningang van de computer
of van een USB-geluidskaart en kies die bij **Geluidsingang**. Zie je de ingang
niet, druk dan op **Ingangen opnieuw zoeken**. Links, rechts of een ander kanaal
maakt niet uit, en de beeldsnelheid herkent Sterklicht zelf. Eronder staat of er
geluid binnenkomt en of daar tijdcode in zit. Lukt het niet: zet de ingang
harder of zachter, en zet ruisonderdrukking uit. LTC die achteruit loopt, wordt
niet gelezen. Stuur LTC nooit naar de zaalspeakers: het klinkt als een harde,
rauwe pieptoon.

Op **Afspelen** toont de knop **Tijdcode** (boven de cuelijst) een vak met de
tijd. Staan er cues op tijd in de show, dan staat het er vanzelf.

- **Start**, **Naar begin** en **Naar tijd…** bedienen de eigen klok.
- **Cues volgen** aan: tijdcode en klok starten cues. Uit: alleen jij.
- **Tijden opnemen**: laat de tijd lopen en druk op GO op de goede momenten.
  Elke cue krijgt de tijd waarop je drukte. Cues op Volgt, Na … s of Tijdstip
  blijven zoals ze waren. Tijdens het opnemen start de tijdcode zelf niets.

**Spoelen.** Springt de tijd, dan gaat de cuelijst naar de cue die daar hoort.
Spoel je terug tot vóór de eerste tijd, dan blijft de cue staan. Valt de
tijdcode weg, dan blijft het licht staan en kun je gewoon met GO verder. Komt
de tijd terug, dan pakt de lijst het weer op.

**Tijdstip** gebruikt de klok van de computer en werkt los van de tijdcode.
Start je Sterklicht pas na dat tijdstip, dan wordt de cue niet ingehaald. Alles
geldt voor de hoofdcuelijst, niet voor de cuelijst-faders.

### Macro's

Een **macro** zet meerdere handelingen onder één knop, bijvoorbeeld "ga naar
cue 6, wacht 3 seconden, ga naar cue 1 en breng het front in 5 seconden naar
50%". Macro's horen bij de show en worden erin bewaard.

**Maken.** Kies op **Programmeren** bovenaan het tabje **Macro's** en tik op
**Nieuwe macro**. Geef hem een naam en voeg met **+ Stap** handelingen toe:

| Soort | Handelingen |
| --- | --- |
| Cuelijst | GO, Back, Pause, Ga naar cue |
| Faders | Submaster of grandmaster naar een stand (met fadetijd), blackout aan/uit/omzetten, GO, Back en Ga naar cue op een cuelijst-fader |
| Programmer | Groep selecteren, preset toepassen, een commando zoals `1 thru 4 @ 50`, programmer wissen |
| Effecten | Effecten stoppen, snelheid van alle effecten |
| Rook | Rookstoot, haze-timer aan/uit, rook-noodstop aan/uit |

Bij **Eerst wachten** vul je in hoeveel seconden een stap wacht, gerekend vanaf
het begin van de vorige stap. Bij 0 gaat hij tegelijk met de vorige. Een stap
wacht niet tot een fade klaar is: laat je een submaster in 5 seconden lopen en
moet daarna pas iets gebeuren, geef de volgende stap dan 5 seconden wachttijd.

**Gebruiken.** Tik op de macro, op Programmeren of in de balk **Macro's** onder
de cuelijst op **Afspelen**. Zolang hij loopt licht de knop op en zie je bij
welke stap hij is. **Nog een keer tikken stopt hem**: de stappen die nog komen
vervallen, en een fader blijft staan waar hij is. **Stoppen** rechts in de balk
stopt alle macro's. Beweeg je zelf een fader die een macro laat lopen, dan neem
jij hem over; de rest van de macro gaat door.

**Wijzigen.** Rechts klikken of lang drukken op de macro opent hem weer. Daar
kun je hem ook kopiëren of verwijderen.

Lukt een stap niet (bijvoorbeeld omdat een preset is verwijderd), dan zie je
een melding met de naam en de stap, en gaan de andere stappen gewoon door.
Krijgt een cue een ander nummer, dan gaat "Ga naar cue" mee. Wat een macro in de
programmer doet, maak je met Oops ongedaan; cues, faders, blackout en rook niet.

**Op een paneel.** In **Beheer** › **Bediening** leg je **Macro
starten/stoppen** met het macronummer op een knop van de Stream Deck, de
MIDIcon, de BCF2000 of een ander MIDI-apparaat. Het lampje of de knop is aan
zolang de macro loopt; op de Stream Deck zie je ook de naam en de stap. **Alle
macro's stoppen** kan ook op een knop. Op de tablet staan de macro's bij
**Cues**, ook op een tablet die alleen mag afspelen.

### Faders

Submasters, grandmaster en blackout. Zet op **Programmeren** iets klaar en druk
hier op **Programmer opslaan op submaster**. Met de fader zet je die armaturen
erbij (de hoogste intensiteit wint; kleur en positie neemt de submaster over
zodra hij boven 0 staat). De **grandmaster** dimt alles, **Blackout** zet alles
op zwart (de knop knippert rood zolang blackout aan staat).

De eerste 7 submasters en de grandmaster staan ook in de onderbalk van elk
scherm (de speelbalk).

**Groepsmasters.** Met **Nieuwe groepsmaster…** maak je een fader die alle
lampen van een groep dimt, bovenop de cues, submasters en de programmer. Een
groepsmaster staat vol als je hem maakt (en na het openen van een show); schuif
hem omlaag om de groep zachter te zetten, of dicht om hem uit te zetten. Zo
houd je bijvoorbeeld het front tijdens een scène iets lager zonder cues aan te
passen. Kleur en positie raakt hij niet, en Stellen en Highlight ook niet.

**Cuelijst-faders.** Een fader kan ook een eigen cuelijst spelen, los van de
hoofdcuelijst: bijvoorbeeld een kleurenreeks voor een band, of een scène die je
er tijdens de voorstelling bij haalt. Maak er een met **Nieuwe cuelijst-fader…**
of neem direct op vanuit Programmeren met **Op fader…** (kies daar ook
"Nieuwe cuelijst-fader"). Op de fader zelf voegt **+ Cue opnemen** de
programmer toe als volgende cue.

- **Fader omhoog** start de eerste cue; de fader is de sterkte van de lijst.
  Intensiteit telt op met de hoofdlijst (de hoogste wint), kleur en positie
  neemt de fader over.
- **GO** en **Back** onder de fader gaan naar de volgende of vorige cue, met de
  tijden van die cue. GO op een dichte fader zet hem meteen open.
- Tik op een cue om er direct naartoe te gaan; met ✎ wijzig je label en
  tijden of verwijder je de cue. De cue die speelt is blauw, de volgende heeft
  een stippelrand.
- **Fader dicht** laat de lijst los: de volgende keer begint hij weer bij cue 1.
- Effecten die je meeneemt bij opnemen lopen mee, met de fader als sterkte.

In de speelbalk staat onder een cuelijst-fader **GO** met de cue die speelt.
Op de BCF2000 (stand Masters) is de bovenste knop boven zo'n fader zijn GO, en
op de Stream Deck kun je **GO cuelijst-fader** op een knop leggen.

**Scèneknoppen.** Voor wie het licht bedient zonder faders, zoals een leerkracht
met een tablet, maak je van submasters grote knoppen. Druk op
**Scèneknoppen…** en vink aan welke submasters een knop krijgen. Per knop kies je:

- de **kleur** van de knop op het scherm (die verandert niets aan het licht);
- **In en uit**: in hoeveel seconden het licht in- en uitloopt;
- **Altijd los**: deze knop gaat niet uit als je een andere scène kiest.
  Handig voor zaallicht.

Met de pijltjes zet je de knoppen op volgorde. Bovenaan kies je of het scherm
begint met **Eén tegelijk** of **Samen**. Een cuelijst-fader mag ook een knop
zijn: aanzetten start zijn eerste cue. Een groepsmaster kan geen knop zijn.
Hoe je de knoppen gebruikt, staat bij [Tablet of telefoon](#tablet-of-telefoon).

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

### Testshow

Wil je Sterklicht proberen zonder eigen lampen, kies dan **Testshow** op het
welkomstscherm of **Beheer** › **Showbestand** › **Testshow laden**. De
huidige show gaat eerst in een back-up. De testshow is een klein theater van
12 x 8 m met:

- 4 spots met kleurenwiel en gobo (1–4) op Trek 2, 4 LED-washes (11–14) op
  Trek 1, 8 LED-pars RGBW (21–28) op de vloer achterin, 6 frontlampen (31–36)
  op de zaalbrug en een hazer (41);
- groepen Spots, Washes, Pars, Front, Moving heads en Pars even;
- kleurpresets (Wit, Rood, Amber, Blauw, Groen, Paars), positiepresets
  (Midden, Publiek, Achterdoek) en een beampreset;
- zes cues: Vooraf, Opkomst, Dialoog (spots komen 1 s later, een part cue),
  Rood, Feest (start vanzelf 4 s na Rood, met effecten) en Einde;
- vier submasters, waarvan één met een kleurgolf over de pars;
- twee macro's: Pauze en Applaus.

Zet op **Toneel** **Live licht** aan en druk GO: je ziet de kleuren en bundels
meteen op de tekening.

### Demoshow

De **demoshow** laat zien wat Sterklicht allemaal kan. Kies **Demoshow** op het
welkomstscherm of **Beheer** › **Showbestand** › **Demoshow laden**; de huidige
show gaat eerst in een back-up. Je ziet een concertpodium van 14 x 9 m met een
band en 59 lampen: spots en washes aan de trekken, spots op de vloer die omhoog
waaieren, een ring van ledpars boven de band, pars aan twee torens, blinders, een
hazer en een ledwand van 8 strips met elk 32 pixels. Hij gebruikt 3 universes;
staat Sterklicht op minder, dan komen die er vanzelf bij.

Open **Toneel**, zet **Live licht** aan of kies **3D**, en druk GO:

| Cues | Wat je ziet |
| --- | --- |
| 1–2 Inloop | Een foto schuift over de ledwand; de haze-timer loopt |
| 3–7 Op de maat | Effecten op de tel, een GIF met vuur, een rookstoot en een cue die vanzelf volgt |
| 8–9 Ballade | Twee spots op de zanger, in het donker al gedraaid met Move in Black |
| 10–17 Lichtshow | Elke 8 seconden een cue, op tijdcode |
| 18–19 Slot | Applaus en einde |

- **Lichtshow op tijdcode:** druk op **Afspelen** op **Tijdcode** en dan op
  **Start**. Cue 10 t/m 17 gaan vanzelf, in een kleine minuut. Met GO kan ook.
- **Op de maat:** zonder muziek lopen de effecten op 120 tellen per minuut. Zet
  **Meeluisteren** aan in **Beheer** › **Muziek**, of tik de maat mee.
- **Faders:** een gewone submaster (Front), een groepsmaster (Ledwand), een
  cuelijst-fader (Sfeer) en faders met een beeld of effect erop.
- **Macro's:** Blinder, Rook en zwaaien, Halve snelheid en Pauze.
- **Lichtplan:** sla het plan op Patch op met **Lichtplan opslaan (MVR)** om te
  zien hoe het in je tekenprogramma aankomt.
- **Richten:** kies in 3D de groep Spots, zet **Richten** aan en tik op iemand
  van de band.

De ledwand zie je op de plattegrond per pixel. In 3D heeft elke strip één kleur,
het gemiddelde van zijn pixels.

> Heb je lampen aangesloten? Zet dan eerst de uitgangen uit of de grandmaster
> laag. De demoshow heeft een eigen patch en stuurt ook rook, felle flitsen en
> snelle bewegingen.

### Meerdere schermen

Elk browservenster is een **scherm** met zijn eigen tabbladen. Standaard:

| Scherm | Tabbladen |
| --- | --- |
| 1 · Afspelen | alles |
| 2 · Programmeren | Programmeren, Patch, Kanalen, Uitvoer |
| 3 · Faders | Faders, Kanalen, Uitvoer |

Rechtsboven zie (en wissel) je welk scherm een venster is. Alleen scherm 1
heeft de werkstanden; de andere schermen tonen al hun tabbladen. Onder **Beheer** ›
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
**RDM-lampen** (lampen op afstand instellen),
**Showbestand**, **Back-ups**, **MIDI-apparaten**, **Tablet**, **Schermen** en
waar de bestanden staan.

**Taal.** Sterklicht kan in het Nederlands en in het Engels. Kies de taal onder
**Beheer › Programma**, of op het welkomstscherm bij het starten. Alle schermen
en tablets schakelen meteen om; het licht en je show veranderen niet. Namen die
je zelf gaf, blijven zoals ze zijn. De testshow krijgt namen in de taal die aan
staat als je hem laadt. Het logboek en de opties voor de opdrachtregel zijn
altijd Nederlands.

### Reservecomputer

Een tweede computer met Sterklicht loopt mee met de show. Valt de eerste uit,
dan neemt de tweede het licht over: zelfde cue, zelfde punt in de fade, en
dezelfde stand van faders, programmer, effecten, macro's en rook.

**Nodig**

- Twee computers met dezelfde versie van Sterklicht, op dezelfde switch als de
  nodes. Liefst met een kabel; wifi kan haperen.
- Op allebei de goede uitgangen in **Beheer › Netwerk** en evenveel universes.
  Klopt er iets niet, dan staat dat in Beheer › Reservecomputer.

**Koppelen**

1. Op de computer waar je bedient: **Beheer › Reservecomputer › Dit is de
   hoofdcomputer**.
2. Op de andere: **Dit is de reserve**, en dan **Koppelen** achter de naam van de
   hoofdcomputer. Staat hij er niet bij, vul dan zijn IP-adres in.
3. Op beide schermen staat dezelfde code. Kies op de hoofdcomputer
   **Toestaan**.

De reserve krijgt nu de show van de hoofdcomputer (van zijn eigen show wordt
eerst een back-up gemaakt) en stuurt zelf niets meer het netwerk op. Bedienen
kan er dan niet. Op de hoofdcomputer zie je bovenin **Reserve** met een groen
bolletje zolang de reserve klaarstaat.

**Als de hoofdcomputer uitvalt**

- Na 1,5 seconde stilte neemt de reserve het licht over. De nodes houden tot die
  tijd het laatste beeld vast. Wil je zelf beslissen, zet dan **Vanzelf
  overnemen** uit; je drukt dan op **Licht hierheen halen**.
- Komt de hoofdcomputer terug, dan loopt hij eerst mee met de reserve. Het licht
  gaat pas terug als jij op **Licht teruggeven** (op de reserve) of **Licht
  hierheen halen** (op de hoofdcomputer) drukt. Dat gaat zonder sprong.
- Sluit je de hoofdcomputer gewoon af, dan neemt de reserve niets over. Zo gaat
  het licht na de voorstelling niet ineens weer aan. Zet daarom altijd eerst het
  licht over als je de hoofdcomputer tijdens een voorstelling wilt herstarten.
- Was alleen de kabel los en staan ze allebei nog aan, dan houdt straks de
  computer het licht waar je het laatst iets hebt bediend.

**Goed om te weten**

- **Art-Net**: sommige nodes mengen het beeld van twee computers tot 10 seconden
  na het laatste pakket (de hoogste waarde wint). Lampen die in die tijd omlaag
  moeten, volgen dan iets later. Bij sACN speelt dit niet: de reserve stuurt met
  prioriteit 101 en de hoofdcomputer met 100.
- **USB-DMX** hangt aan één computer. Heb je één adapter, stel hem dan op allebei in
  en steek hem na het overnemen over. Heeft de reserve een eigen adapter, dan
  stuurt die steeds dezelfde stand mee; zet er een DMX-merger of omschakelaar
  tussen.
- Panelen, MIDI, tijdcode-instellingen en tablets stel je op elke computer apart
  in. Komt de tijdcode via MIDI of geluid, dan moet die naar allebei.
- Rook die je met de hand vasthoudt, stopt bij het overnemen.
- Windows kan vragen of Sterklicht het netwerk op mag: sta dat toe. De
  verbinding gebruikt poort 8088 (TCP en UDP).

### Andere MIDI-apparaten

Bij een ander MIDI-apparaat leer je Sterklicht zelf wat elke knop doet (een keyboard, padcontroller of faderbox). Sluit het
apparaat aan, kies bij **MIDI-apparaten** een functie, druk op **Leren** en
beweeg de knop of fader. De koppeling wordt bewaard. Functies: GO, Back,
Pause, Blackout, Grandmaster, een submaster, **Effecten stoppen**, **Snelheid
alle effecten**, **Snelheid effecten submaster N** (fader of draaiknop: midden
= normaal, helemaal links ¼×, rechts 4×), **Rook uit** (noodstop),
**Rookstoot**, **Rook (vasthouden)** (rook zolang de knop ingedrukt is) en
**Haze-timer aan/uit**.

**GO naar cue** (met het cuenummer), **Tijdcode start/stop** en **Tijdcode naar
begin** kunnen ook. Naast noten en CC's kun je een **Program Change** leren.

### Tijdcode en triggers

Hier kies je waar de tijdcode vandaan komt (zie
[Tijdcode en tijdstip](#tijdcode-en-tijdstip)), en of andere programma's cues
mogen starten. Bij **Laatst ontvangen** zie je wat er binnenkwam en of het lukte.

- **OSC**: via het netwerk, bijvoorbeeld vanaf een geluidscomputer, een
  tablet-app of een Raspberry Pi. Zet het aan en stuur naar het adres en de
  poort die er staan (standaard poort 8000, UDP). Vraagt Windows of Sterklicht
  het netwerk op mag, kies dan **Toestaan**. Een nieuw apparaat moet je eerst
  [koppelen](#osc-apps-op-een-tablet).
- **MIDI Show Control**: GO (met of zonder cuenummer), STOP (= Pause), RESUME,
  ALL OFF (= blackout), RESTORE en RESET. Zet hetzelfde apparaatnummer in het
  andere programma.

| OSC-bericht | Wat er gebeurt |
| --- | --- |
| `/sterklicht/go`, `/back`, `/pause` | GO, Back, Pause |
| `/sterklicht/cue/5` | GO naar cue 5 (of `/sterklicht/cue` met waarde 5) |
| `/sterklicht/blackout 1` | Blackout aan; `0` is uit |
| `/sterklicht/grandmaster 0.8` | Grandmaster, 0.0 tot 1.0 |
| `/sterklicht/sub/3 0.5` | Submaster 3, 0.0 tot 1.0 |
| `/sterklicht/subgo/3` | GO op cuelijst-fader 3 |
| `/sterklicht/group/2`, `/preset/4` | Groep selecteren, preset toepassen |
| `/sterklicht/macro/3`, `/macrostop` | Macro 3 starten (of stoppen als hij loopt), alle macro's stoppen |
| `/sterklicht/smokeburst`, `/smokestop` | Rookstoot, rook-noodstop aan/uit |
| `/sterklicht/tijdcode/start`, `/stop`, `/begin` | Eigen tijdcodeklok |
| `/sterklicht/beattap` | Maat tikken, zie [Effecten op muziek](#effecten-op-muziek) |

Elk adres begint met `/sterklicht`. Een knop die bij loslaten nog een 0 stuurt,
werkt gewoon: die 0 telt niet. Alleen `blackout` luistert ook naar de 0.

### OSC-apps op een tablet

Een kant-en-klare layout voor TouchOSC staat op de site, bij
[Koppelingen](https://bonzo261.github.io/sterklicht/koppelingen.html).

Met een app als TouchOSC of Open Stage Control maak je je eigen bedienpaneel op
een tablet. De faders en knoppen in de app lopen mee met Sterklicht, ook als
iemand anders ze op de lichttafel of de BCF2000 verzet.

1. Zet in **Beheer** › **Tijdcode en triggers** het vinkje **OSC ontvangen via
   het netwerk** aan.
2. Vul in de app het IP-adres in dat daar staat. Versturen gaat naar poort 8000,
   ontvangen op poort 9000 (de **poort voor terugmelding**). In TouchOSC staat
   dit bij de verbindingen (Connections), onder OSC, als UDP.
3. Raak in de app een knop of fader aan. Op de lichttafel verschijnt **OSC-app
   wil koppelen**, met een code en het IP-adres. Heeft je layout een tekstvak met
   het adres `/sterklicht/tekst/koppelen`, dan staat daar dezelfde code. Klopt
   het, druk dan op **Toestaan**.

Tot je op Toestaan drukt, doet de app niets, ook die eerste aanraking niet. Kies
je **Weigeren**, dan vraagt dat apparaat niet meer, tot je OSC uit en weer aan
zet of Sterklicht opnieuw start. Bij **Gekoppelde OSC-apps** kun je een koppeling
weer intrekken. Dit geldt voor elk apparaat dat OSC stuurt, dus ook voor een
geluidscomputer. Een programma op de lichttafel zelf hoeft niet te koppelen.

Een gekoppelde app mag alles uit de tabel hierboven. Sterklicht herkent de app aan
zijn IP-adres: krijgt de tablet een ander adres, dan koppel je opnieuw. Dat is
minder streng dan bij een gewone tablet, dus gebruik OSC op een netwerk met een
wachtwoord, niet op de wifi van de zaal.

**Een eigen layout maken.** Geef een fader of knop een adres uit de tabel, met
waarden van 0 tot 1. Sterklicht stuurt de stand terug op hetzelfde adres. Schrijf
de adressen in kleine letters.

- Maak van knoppen een drukknop (Momentary). Hij licht op zolang de functie aan
  staat, bijvoorbeeld bij `pause`, `smokestop`, `subtoggle/3`, `macro/3`,
  `group/2` en `cue/5`.
- Maak van `blackout` een schakelaar (Toggle).
- Een tekstvak krijgt een naam of cue van een van deze adressen:

| Adres voor een tekstvak | Wat er staat |
| --- | --- |
| `/sterklicht/tekst/cue`, `/tekst/volgende` | De huidige en de volgende cue |
| `/sterklicht/tekst/sub/3` | Naam van submaster 3 |
| `/sterklicht/tekst/subgo/3` | De huidige cue van cuelijst-fader 3 |
| `/sterklicht/tekst/group/2`, `/preset/4`, `/macro/3` | Naam van een groep, preset of macro |
| `/sterklicht/tekst/koppelen` | De code, daarna "Gekoppeld" |

Terwijl je zelf een fader schuift, laat Sterklicht hem met rust. Een kwart seconde
nadat je stopt, krijgt de app de echte stand.

### Updates

Sterklicht zoekt kort na het starten of er een nieuwe versie is
(er komt dan een geel bolletje bij **Beheer**). Met **Zoeken naar updates**
kijk je zelf. **Nu bijwerken** downloadt de nieuwe versie: op Windows start de
installer en sluit Sterklicht af (de show blijft bewaard); bij het AppImage op
Linux wordt het bestand vervangen en start je opnieuw. Bij het .deb-pakket
opent de downloadpagina. Werk niet bij tijdens een voorstelling.

### Tablet of telefoon

Zet in **Beheer** › **Tablet** het vinkje aan en start Sterklicht opnieuw. Daarna staan daar
de adressen die je op de tablet opent (zelfde wifi/netwerk).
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
- **Paneel**: een bedieningspaneel dat het scherm vult. Bovenaan kies je de
  stand; met **Sluiten** ga je terug.
  - **Faders**: acht submasters per keer (◀ en ▶ voor de andere), de grandmaster,
    Blackout en GO. Sleep vanaf elke plek op een fader; hij springt niet naar je
    vinger. **Flash** zet een fader vol zolang je drukt. Bij een cuelijst-fader
    staat daar **GO**, bij een groepsmaster **Uit** of **Vol**.
  - **Programmeren**: kies lampen met een groep of de toetsen en rol met je vinger
    aan de draaiwielen; omhoog is meer. Geel = staat in de programmer. Eronder
    staan je presets van dezelfde soort.
  - **Samen**: vier faders naast de draaiwielen en de toetsen. Op een telefoon
    past dat niet.
  - **Tape**: tik op **Tape** en dan op een **+** onder een fader om een stuk te
    plakken, of op een stuk tape om het te wijzigen. Schrijf met je vinger of kies
    **Typen**. Je kiest de kleur van de tape en de stift, en met **Langer** loopt
    het stuk door onder de volgende faders. **Haal terug** haalt de laatste lijn
    weg, **Uitvegen** alles en **Lostrekken** de hele tape. De tape wordt bewaard
    in de show en is op elke tablet te zien. Hij hoort bij de plek van de fader:
    zet je iets anders op die fader, dan blijft de tape zitten.
- **Scènes** (alleen als de show [scèneknoppen](#faders) heeft): grote knoppen om
  scènes aan en uit te zetten. Eén tik is aan, nog een tik is uit; het licht
  loopt rustig in en uit.
  - **Eén tegelijk**: kies je een andere scène, dan loopt de vorige uit terwijl de
    nieuwe inloopt. Een lamp die in beide zit, blijft aan en verandert van kleur.
  - **Samen**: scènes blijven over elkaar heen aan tot je ze uitzet. Delen ze een
    lamp, dan telt de hoogste felheid en de kleur van de laatst gekozen scène.
  - **Alles uit** laat alle scènes uitlopen. **Felheid** is de grandmaster.

Een tablet moet je eerst **koppelen**. Opent hij het adres voor het eerst, dan
vraagt hij om een naam en toont hij een code van vier cijfers. Op de
lichttafel verschijnt dan **Tablet wil koppelen** met de naam en dezelfde code.
Klopt de code, druk dan op **Toestaan**; anders op **Weigeren**. Een
gekoppelde tablet onthoudt dat en kan daarna meteen bedienen. Onder
**Gekoppelde tablets** zie je welke tablets er zijn en of ze nu verbonden zijn;
met **Intrekken** haal je de toegang weer weg (de tablet gaat dan meteen terug
naar het koppelscherm). Alleen de lichttafel zelf kan tablets goedkeuren,
Sterklicht afsluiten en de tablet-toegang aan- of uitzetten.

**Tabletrechten.** Naast elke gekoppelde tablet kies je wat hij mag:

- **Alles**: Toetsen, Stellen, Cues en Paneel (zoals hierboven);
- **Alleen afspelen**: de faders van het Paneel en het scherm Cues, met GO, Back, Pause, naar een
  cue springen, macro's, de rookstoot en de rook-noodstop. Handig voor een
  inspeciënt of een tweede operator;
- **Alleen scènes**: alleen het scherm Scènes, zonder tabbladen of andere knoppen;
- **Meekijken**: alleen zien welke cue loopt en wat de volgende is.

Een beperkte tablet krijgt ook de volledige bediening niet (het adres van de
lichttafel stuurt hem naar de tabletschermen), en de lichttafel controleert
zelf wat er binnenkomt. Verander je de rechten, dan krijgt de tablet ze
meteen; hij hoeft niet opnieuw te koppelen.

### Android-app

Met de Android-app speel je een show af vanaf je telefoon of tablet, zonder pc.
De telefoon stuurt dan zelf Art-Net naar je nodes. Maken en aanpassen doe je op
de pc. Wil je de pc alleen op afstand bedienen, dan heb je deze app niet nodig:
zie [Tablet of telefoon](#tablet-of-telefoon).

De app is een proefversie. Oefen eerst met je eigen lampen voordat je er een
voorstelling mee doet.

**Installeren.** Je hebt Android 8 of nieuwer nodig. Download op je telefoon het
bestand `Sterklicht_…_android.apk` en open het. De app staat niet in de Play
Store, dus Android vraagt of je apps uit deze bron wilt toestaan. Een nieuwe
versie installeer je over de oude heen; je show blijft staan. Had je een
testversie van vóór de eerste release met de app, verwijder die dan eerst.

**Een show op je telefoon zetten** kan op twee manieren:

- **Bestand openen**: kies een showbestand dat op je telefoon staat.
- **Van de pc halen**: zet op de pc in **Beheer** › **Tablet** het vinkje aan,
  zoals voor een tablet, en verbind de telefoon met hetzelfde netwerk. De app
  zoekt de pc; vindt hij niets, vul dan het adres in dat op de pc staat. Keur
  de telefoon op de pc goed als daar dezelfde code staat. De app haalt de show
  meteen op. Pas je hem later op de pc aan, druk dan opnieuw op **Van de pc
  halen** en op **Show ophalen**.

De telefoon heeft een eigen kopie. Wat je daarna op de pc verandert, komt niet
vanzelf mee.

**Nodes kiezen.** Druk op **Nodes zoeken** en tik de nodes aan waar je lampen aan
hangen. Vindt de app er een niet, vul dan het IP-adres in. **Het hele netwerk**
(broadcast) werkt ook, maar hapert op wifi sneller.

**Afspelen.**

1. Sluit Sterklicht op de pc af. Sturen ze allebei, dan gaan de lampen flikkeren.
2. Druk op **Lampen aansturen**. Pas dan stuurt de telefoon iets naar je nodes.
3. Druk op **Afspelen**. Je krijgt het scherm Cues, met **GO**, **Back** en
   **Pause**. Heeft je show [scèneknoppen](#faders), dan opent het scherm
   Scènes; onderaan wissel je naar Cues. **Alles uit** laat hier ook de cue
   uitlopen die nog aan staat.

Het licht loopt door als je naar een andere app gaat of het scherm uitzet. In de
meldingen van Android staat zolang **Sterklicht draait**; met **Stoppen** sluit
je de app helemaal af. Na het stoppen houden veel nodes de laatste stand vast.
Wil je donker eindigen, speel dan eerst een cue met alles uit.

**Hapert het licht?** Dat ligt meestal aan de wifi. Geef de nodes een
netwerkkabel naar de router, zodat alleen de telefoon draadloos is. Hangen de
nodes zelf ook aan wifi, dan krijgt elke node het signaal op een iets ander
moment. Je ziet dat vooral bij snelle, harde wissels: lampen aan verschillende
nodes gaan dan niet precies tegelijk om. Lampen aan dezelfde node wel.

**Schoolstand.** Voor een tablet op een vaste plek, waar iemand zonder
lichtkennis scènes aan en uit zet. Je show heeft daarvoor
[scèneknoppen](#faders) nodig. Kies op het beginscherm van de app onder
**Schoolstand** een pincode, druk op **Aanzetten** en dan op **Naar de knoppen**.

- De tablet toont alleen de knoppen. **Instellingen** vraagt om de pincode, en
  gaat na vijf minuten zonder aanraking vanzelf weer op slot.
- De lampen gaan vanzelf aan. Start de tablet of de app opnieuw, dan komen
  dezelfde scènes terug.
- De cuelijst speelt niet mee, ook geen cues op een tijdstip.
- Raakt twee minuten niemand het scherm aan, dan wordt het donker. De eerste
  aanraking maakt het alleen weer licht en wisselt nog geen scène.
- Met **Openen als de tablet aangaat** wordt Sterklicht het startscherm van de
  tablet. Zonder deze keuze gaat het licht na het opstarten wel verder, maar moet
  je de app zelf openen om de knoppen te zien.

Zet op de tablet de schermvergrendeling van Android uit: anders begint het licht
pas als iemand de tablet ontgrendelt. Laat de tablet aan de lader en geef de
nodes een eigen wifi-router; het netwerk van een school laat apparaten elkaar
vaak niet zien. Wil je dat niemand de app kan verlaten, zet hem dan ook vast met
[App vastzetten](https://support.google.com/android/answer/9455138?hl=nl) van
Android.

Ben je de pincode kwijt, dan moet je de app verwijderen en opnieuw installeren.
De show is dan ook weg, dus bewaar hem op de pc.

Noodverlichting en het gewone licht om veilig binnen te komen horen nooit op deze
tablet. Die moeten altijd zonder tablet werken.

**Wat de app niet doet:** programmeren, sACN, USB-DMX-adapters, MIDI-panelen,
Stream Deck en effecten op live muziek.

## Behringer BCF2000

Sluit de BCF2000 met USB aan (zet hem in de USB-stand, preset 1 zoals af
fabriek). Sterklicht vindt hem vanzelf, ook als je hem later aansluit of even
lostrekt. Bovenin de pagina staat dan een groen bolletje bij **BCF2000**.

Is het bolletje **geel**, dan stuurt het paneel berichten die Sterklicht niet
kent: het staat op een andere preset, of preset 1 is ooit veranderd. Kies op
het paneel preset 1 met de PRESET-knoppen rechtsonder. Helpt dat niet, druk dan
in Beheer › Bediening › BCF2000 op **Indeling naar de BCF2000 sturen**.
Sterklicht zet dan preset 1 van het paneel zelf goed (dat duurt ongeveer 7
seconden). Alle knoppen worden daarbij gewone drukknoppen.

Wil je de preset op het paneel houden zoals hij is, open dan onder die knop
**MIDI-indeling van het paneel** en vul het MIDI-kanaal en per rij het
CC-nummer van het eerste element in (bijvoorbeeld kanaal 10, fader 1 = CC 1,
draaiknop 1 = CC 41, bovenste knop 1 = CC 21, onderste knop 1 = CC 11).
**Fabrieksindeling** zet alles terug.

Zonder Sterklicht kan het ook, op Linux met `amidi -l` (poort opzoeken) en
`amidi -p hw:1,0,0 -i 50 -s sterklicht-bcf2000.syx`. Dat bestand maak je met
`cargo run -p sterklicht-control --example bcf2000_syx`.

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
| Draaiknop 1–8 | De 8 encoders van de encoderbalk op Programmeren (de lichtkrans toont de waarde) |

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

## Elation MIDIcon

Sluit de MIDIcon met USB aan. Sterklicht herkent hem vanzelf en gebruikt de
vaste MIDI-indeling uit de handleiding van Elation; op het paneel zelf hoef je
niets in te stellen. Het gaat om de eerste MIDIcon, met 8 faders, 32 knoppen en
12 pads.

De standaardindeling:

| Op de MIDIcon | Wat het doet |
| --- | --- |
| Fader 1–8 | Submaster 1–8 (per pagina 8 verder) |
| Master | Grandmaster |
| Blackout | Blackout (lampje = blackout) |
| Bovenste knop (a) onder een playback | Submaster aan/uit; bij een cuelijst-fader GO |
| Onderste knop (c) onder een playback | Submaster vol zolang je drukt (flash) |
| Knoppen 1–16 rechts | Groep 1–16 |
| Knoppen 17–32 rechts | Preset 1–16 |
| S1, S2, S3, S4 | GO, Back, Pause, programmer wissen |
| Pads 1–5 | Rookstoot, rook (vasthouden), haze-timer, rook-noodstop, effecten stoppen |
| Wiel 1 | Snelheid van alle effecten |

De paginaknoppen links bladeren door de submasters, die rechts door de groepen
en presets, allebei 16 pagina's. De lampjes en de displays doen mee.

**Zelf indelen** gaat in **Beheer** › **Bediening** › **Elation MIDIcon**. Tik op
de tekening op een element (of druk de knop op het paneel in) en kies een andere
functie. Een eigen keuze staat in geel en geldt op elke pagina.

**Wordt hij niet gevonden?** Sterklicht zoekt een MIDI-poort met "MIDIcon" in de
naam. Op sommige computers heet hij anders, bijvoorbeeld "USB Audio Device".
Vul dan onder **MIDIcon wordt niet gevonden?** een deel van die naam in.

## Elgato Stream Deck

Sterklicht praat zelf met de Stream Deck via USB; de Elgato-software is niet
nodig. Sluit de Stream Deck aan en hij doet het binnen een paar seconden, ook
als je hem later aansluit of even lostrekt. Alle modellen met knopschermpjes
werken (Original/MK1, MK.2, Mini, XL, Neo, +); Sterklicht herkent het model
zelf.

**Sluit de Elgato Stream Deck-app af** (en haal hem uit Opstarten): twee
programma's tegelijk op één Stream Deck gaat niet goed.

De Stream Deck heeft **pagina's**. De standaardindeling (15 knoppen):

| Pagina 1 | | | | |
| --- | --- | --- | --- | --- |
| GO | Back | Pause | Blackout | Pagina › |
| Sub 1 | Sub 2 | Sub 3 | Sub 4 | Sub 5 |
| Groep 1 | Groep 2 | Groep 3 | Groep 4 | Wissen |

| Pagina 2 | | | | |
| --- | --- | --- | --- | --- |
| Sub 6 | Sub 7 | Sub 8 | Sub 9 | Pagina › |
| Preset 1 | Preset 2 | Preset 3 | Preset 4 | Preset 5 |
| Effecten stop | Rookstoot | Haze-timer | | Sub 10 |

Op elke knop staat wat hij doet, met de namen uit je show (groep "Front",
submaster "Voorlicht"). De knoppen laten zien wat er gebeurt:

- **GO** toont de volgende cue (nummer en naam), of "Einde".
- Een **submaster** die aan staat, een **groep** die geselecteerd is, en
  **Pause** lichten geel op. Een submaster gaat vol zolang je de knop
  indrukt (flash).
- **Blackout** knippert rood zolang blackout aan staat.
- **Pagina ›** bladert verder (na de laatste weer de eerste) en toont op welke
  pagina je bent.

**Zelf indelen** gaat in **Beheer** › **Bediening** › **Stream Deck**. Daar
staan de knoppen zoals op het apparaat. Tik op een knop (of druk hem op de
Stream Deck zelf in) en kies een functie, een eigen tekst en een kleur. Met
**+ Pagina** maak je een extra pagina. De indeling en de helderheid worden op
deze computer bewaard en gelden voor elke show. **Alles terug naar
standaard** zet de standaardindeling terug.

**Linux:** met het .deb-pakket is de toegang tot de Stream Deck geregeld
(steek hem na het installeren één keer opnieuw in). Met de AppImage staat de
opdracht voor de udev-regel in Beheer onder "Stream Deck wordt niet
gevonden?".
