# Wijzigingen

Alle noemenswaardige wijzigingen in Sterklicht. Nieuwste bovenaan.
De indeling volgt [Keep a Changelog](https://keepachangelog.com/nl/1.1.0/) en
de versienummers [Semantic Versioning](https://semver.org/lang/nl/).

## [Nog niet uitgebracht]

### Nieuw

- **Solo**: alleen de lampen waar je aan werkt branden, de rest gaat tijdelijk
  uit. Solo gaat mee als je een andere lamp kiest.
- **Parkeren**: zet lampen vast op hun stand van dat moment. Cues, faders,
  grandmaster en blackout veranderen ze niet meer tot je ze losmaakt. Dat blijft
  ook na een herstart zo; bovenin zie je hoeveel lampen er vaststaan.
- Het installatieprogramma voor Windows is er nu ook in het Engels. Het volgt de
  taal van Windows: Nederlands op een Nederlandse Windows, Engels op elke andere.
  Verwijderen gaat in dezelfde taal.

### Opgelost

- Op het tabblad **Uitvoer** vielen waarden half buiten hun vakje, en stond het
  nummer van een armatuur er soms overheen. Alles is nu goed te lezen.
- Op een laptop viel op Programmeren de balk met **Opnemen**, **Preview…** en
  **Clear** half achter de encoderbalk, als er meer dan één rij groepen of
  presets was. De balk is nu altijd helemaal te zien of naartoe te scrollen.
- In de Android-app viel op een telefoon de rechterkant van het scherm **Cues**
  buiten beeld, als er een rookmachine of hazer in de show zat. De kop past nu
  op elk scherm, ook met de noodstop voor rook erbij.

## [0.10.0] - 2026-12-28

Gebruik je al een OSC-apparaat? Keur het na het bijwerken één keer goed op de
lichttafel; tot die tijd doet het niets.

### Nieuw

- **Tabblad Presets**: groepen, kleur, positie en beam naast elkaar in rasters
  met vaste plekken. Tik op een lege plek om op te slaan, sleep tegels naar een
  andere plek en zie op de tegel de kleur, de positie op het toneel of de vorm
  van de bundel. Ook voor intensiteit en macro's, en op een tweede scherm.
- **Paneel op de tablet**: grote faders, draaiwielen en toetsen die het hele
  scherm vullen, met de standen Faders, Programmeren en Samen. Plak er **tape**
  op en schrijf met je vinger je eigen namen bij de faders; de tape wordt
  bewaard in je show. Een tablet die alleen mag afspelen krijgt de faders ook.
- **Scèneknoppen**: grote knoppen op een tablet of in de Android-app waarmee
  iemand zonder lichtkennis scènes aan en uit zet, bijvoorbeeld op een school.
  Het licht loopt rustig in en uit. Met **Eén tegelijk** vervangt een scène de
  vorige, met **Samen** staan ze over elkaar heen. Kies de knoppen op de pc bij
  Faders › Scèneknoppen; een tablet kan het recht **Alleen scènes** krijgen.
- **Android-app** (proefversie): een show afspelen vanaf je telefoon, zonder pc.
  Open een showbestand of haal de show van de pc met dezelfde koppeling als een
  tablet, kies je Art-Net-nodes en speel af met het scherm Cues. Afspelen loopt
  door als je naar een andere app gaat. Je vindt de app bij de downloads.
- **OSC-apps lopen mee**: bedien Sterklicht met je eigen layout in TouchOSC, Open
  Stage Control of een andere OSC-app. Faders en knoppen in de app volgen de
  lichttafel, en tekstvakken tonen cues en namen. Uitleg staat in de handleiding
  bij OSC-apps op een tablet, en op de site staat een layout voor TouchOSC.
- **Internet via wifi in Sterklicht OS**: kies je netwerk en vul het wachtwoord
  in bij Beheer › Netwerk. Zo haalt de lichttafel updates op terwijl het netwerk
  van je nodes gesloten blijft; het licht gaat gewoon via de kabel. Zit er geen
  wifi in de mini-pc, dan werkt een wifi-stick.

### Veranderd

- **OSC koppelen met een code**: een nieuw OSC-apparaat keur je eerst goed op de
  lichttafel, net als een tablet. Een programma op de lichttafel zelf hoeft dat
  niet.

### Opgelost

- Wisselde het netwerk net terwijl je uitgangen instelde, dan konden de oude
  instellingen terugkomen.
- Tablet, scherm Toetsen: de regel "Selectie" bleef op de vorige selectie staan.
- Beheer › Tijdcode en triggers: bij OSC stond soms "deze computer" in plaats van
  het IP-adres.

## [0.9.0] - 2026-12-25

### Nieuw

- **GDTF**: lees de lampprofielen in die fabrikanten zelf uitgeven (Robe, Clay
  Paky, GLP, Elation en vele andere), met modi, wielen, gobo's en pixels. Op
  Patch, bij Profielen.
- **Lichtplan inlezen (MVR)**: een compleet plan uit bijvoorbeeld Vectorworks,
  Capture of grandMA3 in één keer in je show: lampen met profiel, nummer en
  adres, op hun plek op het toneel en aan hun ophangpunt. Je ziet eerst wat er
  gaat gebeuren, en een nieuwe versie van het plan werkt de bestaande lampen bij.
- **Opslaan als GDTF en MVR**: geef een eigen lampprofiel door aan anderen, of
  je lichtplan aan een tekenprogramma. Op Patch, bij Profielen. In het
  programmavenster zie je onderin waar een bestand is opgeslagen, ook bij het
  downloaden van je show.
- **Profielen delen**: met **Delen…** bij Profielen op Patch stuur je een
  zelfgemaakt lampprofiel in voor de website. Daar kan iedereen het downloaden en
  in Sterklicht inlezen.
- **Aantal universes** instellen in Beheer › Netwerk, tot 16. Een show of
  lichtplan met meer universes zet ze er zelf bij.
- **Art-Net rechtstreeks naar meerdere nodes** (unicast), per node met alle of
  alleen gekozen universes. Betrouwbaarder dan broadcast, vooral via wifi. Je
  nodes laat je zoeken of vul je zelf in, bij Uitgangen instellen in Beheer ›
  Netwerk. Broadcast blijft gewoon een keuze.
- **Engels**: kies onder Beheer › Programma of op het welkomstscherm tussen
  Nederlands en English. Alle schermen, tablets en meldingen gaan meteen mee,
  zonder dat het licht verandert.
- **Effecten op muziek**: Sterklicht luistert mee via een lijningang of
  microfoon, vindt het tempo en laat effecten op de maat lopen. Per effect kies
  je hoeveel tellen een rondje duurt. Meetikken kan ook, op het scherm of met een
  knop op je paneel. Instellen in Beheer › Muziek.
- Nieuw effect **Klap**: fel op de tel en dan uitdoven.
- **Pixels**: bij ledstrips, ledbars, pixelbuizen en pixelparren heeft elke
  pixel een eigen kleur en intensiteit. Kies ze op Programmeren met tikken of
  slepen. Regenboog, looplicht en andere effecten op kleur en intensiteit
  lopen over de pixels, en op het Toneel zie je elke pixel op zijn plek.
- **Foto's en GIF's** over je lampen: elke lamp of pixel krijgt de kleur van het
  beeld op zijn plek. Stil of schuivend, over de lampen of het hele toneel, en
  gewoon mee in cues en op faders. Op Programmeren, bij Effecten.
- **Ledstrip maken…** op Patch: aantal pixels, lengte en kleurvolgorde.
- **3D-weergave**: knop **3D** op Toneel laat het toneel in de ruimte zien, met
  ophangpunten, lampen, bundels, gobo's en lichtvlekken, live mee met cues en
  effecten.
- **Decor** op Toneel: blokken, wanden, zuilen en poppetjes, die in 3D licht
  vangen en schaduw geven.
- **Richten** in 3D: tik een plek op het toneel aan en de gekozen moving heads
  draaien erheen.
- **Reservecomputer**: een tweede computer loopt mee met de show en neemt het
  licht over als de eerste uitvalt, op hetzelfde punt in de cue, met faders,
  programmer, effecten en macro's. Koppelen doe je in Beheer ›
  Reservecomputer. Met een knop geef je het licht zonder sprong over.
- **Demoshow**: een concertpodium dat laat zien wat Sterklicht kan, met een
  ledwand, spots op de vloer, een ring van ledpars, decor in 3D, effecten op de
  maat, een lichtshow op tijdcode en macro's. Naast de testshow, op het
  welkomstscherm en in Beheer › Showbestand.
- 3D en Live licht gebruiken de pan-, tilt- en bundelhoek uit het profiel als
  die erin staat.
- **Kanteling** per gewone lamp op Toneel: ook horizontaal of omhoog. Live licht
  gebruikt hem ook.
- Vier **Lee-filterkleuren** erbij op Programmeren: L134 Golden Amber, L154 Pale
  Rose, L180 Dark Lavender en L195 Zenith Blue.
- Het **logo als SVG**, voor drukwerk en stickers, in de map
  [huisstijl](huisstijl/README.md).

### Verbeterd

- **Lichter voor je computer**: Sterklicht rekent ongeveer twee tot drie keer zo
  zuinig aan effecten en ledstrips, en het scherm Programmeren kost met heel
  veel lampen minder dan de helft. In 3D kosten stilstaande lampen veel
  minder.
- Alleen universes met lampen, of met een open los kanaal, gaan nog het netwerk
  op. USB-DMX-adapters krijgen hun universe altijd.
- Bars en buizen met pixels uit de armatuurbibliotheek: tot nu toe kreeg
  alleen de eerste pixel de kleur die je koos. Voeg het profiel opnieuw toe om
  dit in een bestaande show te krijgen.

### Opgelost

- Programmavenster: links naar een website, ook **Downloadpagina openen** bij
  Updates, openen nu in je gewone browser.
- Sterklicht OS: bij een vast IP-adres leek **Bewaren** niets te doen. Het grijze
  voorbeeld in het vak Subnetmasker leek al ingevuld, en de foutmelding stond
  helemaal onderin. Het masker staat er nu echt, en een melding komt boven de knop.
- De knop Beheer viel rechts buiten beeld als er iets in de programmer stond.
  De bovenbalk maakt zich nu smaller, en op een klein scherm twee regels hoog.
- Testshow: de positiepresets Publiek en Achterdoek waren omgewisseld,
  en de washes stonden smal en op strobe in plaats van breed en open.

## [0.8.0] - 2026-12-23

### Nieuw

- **Cues op tijdcode**: zet de Start van een cue op Tijdcode en hij start
  vanzelf als de tijd voorbijkomt. De tijd komt van de eigen klok van
  Sterklicht, van MIDI-tijdcode (MTC), van Art-Net-tijdcode of als geluid
  (LTC) via een geluidsingang. Spoel je, dan gaat de cuelijst mee. Met
  **Tijden opnemen** druk je één keer mee op GO en staan alle tijden erin.
- **Cues op een tijdstip**: een cue start elke dag op bijvoorbeeld 19:45.
- **Triggers van buitenaf**: andere programma's en apparaten starten cues via
  **OSC** (netwerk) of **MIDI Show Control**. Staat standaard uit; aanzetten in
  Beheer › Tijdcode en triggers.
- Nieuwe functies voor elk paneel: **GO naar cue**, **Tijdcode start/stop** en
  **Tijdcode naar begin**. MIDI **Program Change** kun je nu ook leren.
- **Macro's**: meerdere handelingen onder één knop, met wachttijden ertussen.
  Een macro kan cues starten, submasters en de grandmaster in een aantal
  seconden naar een stand laten lopen, groepen, presets en commando's
  uitvoeren, en blackout, effecten en rook bedienen. Maken doe je op
  Programmeren (tabje Macro's), starten ook op Afspelen, op de tablet en met
  een knop op de Stream Deck, MIDIcon, BCF2000 of een ander MIDI-apparaat. Nog
  een keer drukken stopt een macro die loopt.
- **Sterklicht OS**: een image voor een x86 mini-pc. De computer start met het
  Sterklicht-logo en gaat direct schermvullend Sterklicht in, zonder
  bureaublad. Het image staat bij elke release. Zie
  [docs/sterklicht-os.md](docs/sterklicht-os.md).
- Op Sterklicht OS: **Uitzetten** en **Opnieuw opstarten** in Beheer ›
  Programma.
- Sterklicht OS: **IP-adres instellen** in Beheer › Netwerk, per netwerkpoort
  automatisch of vast. De DMX-uitgang verhuist vanzelf mee.
- Sterklicht OS: **veilige updates**. Een update van het hele systeem komt naast
  de huidige versie te staan terwijl het licht aan blijft. Start de nieuwe versie
  niet goed, dan komt de vorige vanzelf terug. Bijwerken kan via internet of
  vanaf een **USB-stick**, en je kunt zelf **terug naar de vorige versie**.
- **SandBox UMX2** (Sand Network Systems) als USB-DMX-adapter: twee universes
  uit één kastje (aansluiting DMX 1 en DMX 2). Kies in Beheer › Netwerk ›
  Uitgangen instellen… één keer de firmware `sbumx2.bix` uit de
  SandNet-installatie; Sterklicht laadt die daarna zelf in het kastje.

### Verbeterd

- Een foutmelding blijft minstens 4 seconden in beeld, ook als er intussen
  licht verandert.
- Shows en instellingen staan na het opslaan direct op de schijf (fsync).
  Stroom eraf vlak na het opslaan kost niets meer.
- Linux: Sterklicht bewaart de show ook als het systeem het programma stopt
  (bijvoorbeeld bij uitzetten).
- Krijgt de gekozen netwerkkaart pas later een adres (kabel er later in, router
  start traag), dan gaat de DMX er vanzelf weer via.
- Het programmavenster is meteen donker in plaats van eerst wit.
- Het versienummer staat in de titel van het programmavenster, zodat je na een
  update meteen ziet welke versie draait.
- Testbuilds hebben een eigen versienummer, bijvoorbeeld `0.8.0+412`. Je
  installeert ze gewoon over de laatste release heen, en een volgende release
  gewoon over de testbuild. Beheer › Programma laat zien dat het een testbuild
  is.

### Opgelost

- Het programmavenster en de browser op een tablet bewaren geen oude schermen
  meer in hun cache. Na een update zie je dus altijd de nieuwe versie.
- Tablet: op een telefoon vielen op het scherm Toetsen de knoppen Thru, @ en
  Enter buiten beeld als de show veel groepen had. De rij groepen schuift nu
  binnen zijn eigen vak.

## [0.7.2] - 2026-12-17

### Nieuw

- **Elation MIDIcon**: Sterklicht herkent de (eerste) MIDIcon via USB en
  gebruikt de vaste MIDI-indeling uit de handleiding. Standaard: faders =
  submasters (per pagina 8), master = grandmaster, blackout = blackout,
  knop a = submaster aan/uit, knop c = flash, knoppen 1–32 = groepen en
  presets, S1–S4 = GO/Back/Pause/wissen, pads = rook en effecten, wiel 1 =
  effectsnelheid. De lampjes en paginadisplays doen mee. In Beheer ›
  Bediening staat een tekening waarop je elk element een andere functie geeft.
- **Kaarten inklappen**: met het vinkje **In gebruik** klap je de kaart van de
  BCF2000, MIDIcon of Stream Deck in als je dat paneel niet gebruikt.
- Nieuwe functie **Submaster aan/uit** (bij een cuelijst-fader: GO), voor
  knoppen op elk paneel.
- **BCF2000 instellen vanuit Sterklicht**: staat het paneel op een andere
  preset (of is preset 1 ooit veranderd), dan wordt het bolletje bovenin geel
  en zegt Beheer › Bediening › BCF2000 wat er aan de hand is. Met
  **Indeling naar de BCF2000 sturen** zet Sterklicht preset 1 van het paneel
  zelf goed. Knoppen worden daarbij gewone drukknoppen, zodat ze niet meer om
  de keer werken.
- **Eigen MIDI-indeling voor de BCF2000**: stuurt jouw BCF2000 andere
  CC-nummers of een ander kanaal en wil je dat zo houden, vul dan in Beheer ›
  Bediening › BCF2000 › MIDI-indeling in wat hij stuurt.

### Verbeterd

- BCF2000: de keuzelijst in Beheer › Bediening laat zien wat de
  standaardfunctie van een knop, fader of draaiknop is, bijvoorbeeld
  "Standaard (Back)".

## [0.7.1] - 2026-12-14

### Nieuw

- **RDM**: in Beheer › RDM-lampen zoek je de lampen op afstand. Je ziet per
  lamp het type, het DMX-adres, de modus en of hij klopt met de patch. Met
  **Identify** laat je een lamp zich zien; met **Instellen…** geef je hem een
  andere naam, een ander adres (ook: het adres uit de patch) of een andere
  modus. Werkt via Art-Net-nodes die RDM kunnen en via een Enttec DMX USB Pro
  met RDM. Op Patch toont een kolom RDM welke lamp er op elk adres zit.
- **Obsidian NX-DMX en Martin M-DMX** als USB-DMX-adapter: twee universes uit
  één kastje (aansluiting DMX 1 en DMX 2). Op Windows werkt de driver van Onyx;
  Onyx zelf moet dicht zijn.

## [0.7.0] - 2026-12-13

Deze versie bevat ook alles uit 0.4.0 tot en met 0.6.1.

### Nieuw

- **Tabletrechten**: in Beheer › Tablet kies je per tablet **Alles**,
  **Alleen afspelen** of **Meekijken**. De lichttafel controleert dat zelf.
- **Armatuur wisselen**: met **Wisselen…** op Patch krijgt een lamp een ander
  type of een andere modus. Cues, presets en submasters gaan mee: RGB en CMY
  worden omgerekend, wit gaat op in de kleur en gobo's en kleurvakken gaan
  naar het vak met dezelfde naam.
- **Scènekoppen en cuenotities**: met **Notitie…** zet je een scènekop boven
  een cue en een notitie voor de operator, die je ziet bij Huidige cue en
  Volgende.
- **Groepsmasters**: een fader die een groep dimt, bovenop cues, submasters en
  programmer. Hij staat vol tot je hem verschuift.
- **Omkeren en grenzen**: op Patch zet je per lamp pan of tilt omgekeerd,
  pan en tilt gewisseld of een hoogste intensiteit. Dat geldt alleen voor de
  DMX-uitvoer, dus cues en presets blijven kloppen.
- **Trackingoverzicht**: op Afspelen toont **Tracking** alle cues tegen alle
  lampen, per soort (intensiteit, kleur, positie, beam). Je ziet in één
  oogopslag waar een waarde verandert, gelijk blijft (blok) of doorloopt.
- **Cuelijst-faders**: een fader kan een eigen cuelijst spelen, los van de
  hoofdcuelijst, met eigen GO en Back. Fader omhoog start cue 1, fader dicht
  laat de lijst los. Opnemen met **Op fader…** op Programmeren; ook op de
  speelbalk, de BCF2000 (stand Masters) en de Stream Deck.
- **Elgato Stream Deck**: Sterklicht bedient de Stream Deck zelf via USB,
  zonder de Elgato-software, op Windows en Linux. Pagina's met GO, Back,
  Pause, blackout, submasters (flash), groepen, presets, effecten en rook.
  Elke knop toont live wat er gebeurt: GO de volgende cue, wat aan staat licht
  geel op, blackout knippert rood. Zelf indelen (functie, tekst, kleur,
  pagina's) en helderheid in Beheer > Bediening. Het .deb-pakket zet de
  udev-regel voor Linux klaar.
- **Groep selecteren, preset toepassen en programmer wissen** kun je nu ook op
  de BCF2000 en andere MIDI-apparaten leggen.
- **Live licht is veel lichter**: het wordt via de grafische chip getekend
  (WebGL; zonder chip op een gewoon canvas), alleen als er iets verandert en
  hooguit 30 keer per seconde. Nieuwe **kwaliteitskeuze** naast de knop:
  Laag (vlekken, 6 keer per seconde), Normaal en Hoog. Bij 8 universes met
  effecten kost Toneel met Live licht nu ongeveer een kwart van wat het was.
  Ook de lampen op Toneel worden alleen nog bijgewerkt als ze veranderen.
- **Systeemeisen** in de README: minimum (tot 2 universes), aanbevolen (tot
  4) en groot (tot 8), gemeten met een meetshow van 156 lampen per universe
  met effecten. Het meetverslag en hoe je de meting herhaalt staan in
  `docs/systeemeisen.md`.
- **USB-DMX-adapters**: DMX rechtstreeks uit de computer, zonder node. Onder
  Beheer > Netwerk > Uitgangen instellen… voeg je een adapter toe en kies je
  welke universe eruit komt. Werkt met uDMX (Anyma en klonen), Enttec DMX USB
  Pro (en compatibel, zoals DMXking ultraDMX) en Open DMX / FTDI-kabels, naast
  of in plaats van Art-Net en sACN. Een losgetrokken adapter doet het weer
  zodra hij terug is; de rest van de uitvoer hapert daar niet door.

- **Webinterface van een node openen**: bij elke Art-Net-node staat een knop
  die de eigen webpagina van de node opent in de browser, voor instellingen
  die via Art-Net niet kunnen (failsafe, merge, netwerk).
- **Move in Black**: lampen die uit staan en in de volgende cue aangaan,
  krijgen in het donker alvast hun kleur, positie en beam. Aan te zetten met
  de knop boven de cuelijst.
- **BCF2000-indeling op het scherm**: onder Beheer > Bediening staat een
  tekening van de BCF2000 met bij elke knop, fader en draaiknop wat hij doet,
  per stand (Kanalen of Masters). Tik op een element om er een andere functie
  op te leggen (bijv. blackout, een submaster, rook) of om hem uit te zetten.
  Eigen keuzes zijn geel en blijven bewaard in de instellingen.
- **Art-Net-nodes vinden en instellen**: onder Beheer › Netwerk zoek je de
  nodes in het netwerk. Je ziet per node de naam, het IP- en MAC-adres en de
  universe per uitgang, en met Instellen… geef je een node een andere naam of
  andere universes.
- **Blind en Preview**: met Blind werk je in de programmer zonder dat het
  toneel verandert, en neem je cues op in het donker. Met Preview zie je op
  één scherm hoe een cue eruitziet, zonder dat de lampen meedoen.

### Opgelost

- In Beheer › Show en back-ups viel op Linux de bovenkant van de kaarten
  onder de header als er veel back-ups waren. De lijst scrolt nu in zijn
  eigen kaart en Beheer begint altijd bovenaan.
- In de handleiding stond een zin over Kopiëren midden in de uitleg over
  delen.

## [0.3.0] - 2026-12-12

### Nieuw

- **Follow en Wait**: een cue kan vanzelf starten, direct na de vorige cue
  (Volgt) of een aantal seconden na het begin ervan (Na … s). Afspelen en de
  onderbalk tonen wanneer de volgende cue vanzelf komt. Pause houdt de teller
  vast. (#23)
- **Tijden per soort**: met de knop **Tijden…** geef je kleur, positie en beam
  een eigen fadetijd en delay. Intensiteit volgt de tijden van de cue. (#23)
- **Part cues**: met de knop **Delen…** geef je binnen één cue tot vier
  groepen lampen hun eigen In, Uit en Delay. (#23)
- **Lamp voor lamp**: met **Lamp ▶** en **◀ Lamp** in de encoderbalk werk je
  aan één lamp uit de selectie tegelijk. **Alle lampen** gaat terug naar de
  hele selectie. (#23)
- **Highlight**: zet de lampen waar je aan werkt vol in open wit. Dit komt
  nooit in een cue. (#23)
- **Fan**: een encoder spreidt een waarde over de lampen. De eerste lamp gaat
  omlaag, de laatste omhoog. (#23)
- **Symbolen op de effectknoppen**: elk effect toont een klein plaatje van
  zijn vorm. (#23)
- **Testshow**: een klaar theater met spots, washes, LED-pars, front en een
  hazer, met groepen, presets, cues en effecten. Je kiest hem op het
  welkomstscherm of in Beheer › Showbestand. (#24)

### Opgelost

- De knop **Beheer** werd een grijs bolletje als er een nieuwe versie klaar
  stond. Nu is het weer een gewone knop met een geel stipje. (#23)

## [0.2.0] - 2026-12-12

De eerste uitgave. Alles hieronder zit erin.

### DMX en bediening

- DMX naar buiten via Art-Net en sACN, 1 tot 4 universes. (#1)
- Behringer BCF2000 met motorfaders: kanalen, submasters, GO, Back en Pause.
  De draaiknoppen volgen de encoderbalk. (#2, #4, #21)
- Andere MIDI-apparaten koppelen met MIDI leren, ook voor effecten en rook.
  (#17)

### Show maken

- Patch met ingebouwde profielen en de doorzoekbare Open Fixture Library,
  plus een eigen armatuur maken. (#3, #8)
- Programmer met commandoregel (`1 thru 4 @ 50`), groepen en presets voor
  intensiteit, kleur, positie en beam. Cues gebruiken presets by reference.
  (#3)
- Cuelijst met tracking, GO, Back, Pause en Ga naar. (#3)
- Programmer met tabjes per soort, "Alleen gewijzigd" en een palet met
  filterkleuren. (#20)
- Toneel in bovenaanzicht met ophangpunten (trekken, bruggen, torens),
  selecteren op het toneel, groepen en Live licht. (#5, #7)
- Patchlijst afdrukken met adressen, DIP-switches en plattegrond. (#5)

### Effecten en rook

- Effectgenerator: intensiteit, kleur, positie en beam, plus stappen-chases.
  Effecten werken in cues en op faders. (#12, #13, #14, #15)
- Rook en haze als aparte laag, met noodstop. Grandmaster, blackout en Stellen
  raken de rook niet. (#16)

### Schermen en tablet

- Meerdere schermen, elk met een eigen indeling. Submasters, grandmaster,
  blackout en een uitvoerscherm. (#4)
- Nieuwe indeling naar voorbeeld van grote tafels: speelbalk onderaan, keypad,
  encoderbalk, pools als tegels, werkstanden Opbouwen, Programmeren en
  Spelen, infostand (?), opgeslagen weergaven en cues bewerken in de lijst.
  (#21)
- Tablet koppelen met goedkeuring op de lichttafel, met schermen voor
  Toetsen, Stellen en Cues. Bereikbaar als `sterklicht.local`. (#9, #10, #11)
- Ongedaan maken (**Oops**) en opnieuw doen, ook met Ctrl+Z en Ctrl+Y. (#22)

### Programma

- Eigen programmavenster met installer voor Windows en een AppImage en .deb
  voor Linux. (#6)
- Beheer, ingedeeld in onderdelen: netwerk, showbestand, back-ups, MIDI,
  tablet, schermen en de updateknop. (#4, #18, #19)
- Automatische back-ups en het showbestand openen, bewaren en downloaden. (#4)
- Licentie GPL-3.0-or-later, een nieuwe README en een handleiding in `docs/`.
  (#22)

[Nog niet uitgebracht]: https://github.com/Bonzo261/sterklicht/compare/v0.10.0...main
[0.10.0]: https://github.com/Bonzo261/sterklicht/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/Bonzo261/sterklicht/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/Bonzo261/sterklicht/compare/v0.7.2...v0.8.0
[0.7.2]: https://github.com/Bonzo261/sterklicht/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/Bonzo261/sterklicht/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/Bonzo261/sterklicht/compare/v0.3.0...v0.7.0
[0.3.0]: https://github.com/Bonzo261/sterklicht/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Bonzo261/sterklicht/releases/tag/v0.2.0
