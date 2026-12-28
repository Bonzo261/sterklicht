# Testen

Testlijsten per onderdeel, om een nieuwe versie op echte apparatuur na te lopen.
Terug naar de [README](../README.md).

## Test voor fase 1

Fase 1 is klaar als een lamp of DMX-tester reageert via een Art-Net- of sACN-node:

1. Sluit de node aan op het netwerk van de computer en zet hem op Art-Net, universe 0 (of sACN, universe 1).
2. Start Sterklicht en kies onder **Netwerk** de netwerkkaart naar de node. Werkt broadcast niet, kies dan "Rechtstreeks naar deze nodes" met het IP van de node.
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

## Test voor Follow, Wait en tijden per soort

1. Maak drie cues. Tik op Afspelen cue 2 aan en zet bij **Start** "Volgt". Zet bij cue 3 "Na … s" met 2 seconden.
2. Ga naar de beginstand en druk GO: cue 1 fadet, cue 2 start vanzelf als cue 1 klaar is, en 2 seconden na het begin van cue 2 start cue 3.
3. Bij **Volgende** staat "volgt vanzelf" of "vanzelf over … s".
4. Druk tijdens het wachten op Pause: de teller staat stil. Nog eens Pause of GO: hij loopt verder.
5. Druk Back: er start niets vanzelf.
6. Geef cue 2 met **Tijden…** een kleurtijd van 6 s met 1 s delay. GO naar cue 2: de intensiteit volgt In, de kleur begint na 1 s en is na 7 s klaar.
7. Kies cue 2 en **Delen…**: deel 1 = `groep 1`, delay 2 s. GO naar cue 2: de lampen van groep 1 beginnen 2 s later dan de rest. Deel leegmaken en bewaren haalt het weer weg.
8. Op Programmeren › Effecten heeft elke effectknop een klein symbool (golf, blokgolf, bliksem, cirkel, …).

## Test voor highlight, volgende/vorige en fan

1. Selecteer 4 lampen en druk in de encoderbalk op **Lamp ▶**: de eerste lamp krijgt een geel kader en er staat "Lamp 1 (1 van 4)".
2. Draai aan Intensiteit: alleen die lamp verandert. **Lamp ▶** en **◀ Lamp** gaan rond; **Alle lampen** werkt weer met allemaal.
3. Druk **Highlight**: de lamp waar je aan werkt brandt vol in wit. Neem een cue op: daar staat de highlight niet in. Nog eens Highlight = uit.
4. Zet alle 4 op 50%, zet **Fan** aan en sleep de Intensiteit-encoder omhoog: de eerste lamp gaat omlaag, de laatste omhoog, en de encoder toont bijv. `25–75%`.

## Test voor de testshow

1. Kies op het welkomstscherm **Testshow**: de show heet Testshow en heeft 23 lampen en 6 cues.
2. Ga naar Toneel, zet **Live licht** aan en druk een paar keer GO: de washes worden amber, de spots wit, bij cue 4 wordt alles rood.
3. Na cue 4 start cue 5 (Feest) na 4 s vanzelf: de pars lopen door de regenboog en de spots draaien rondjes.
4. In Beheer staat er een back-up van de show van vóór de testshow.

## Test voor de demoshow

1. Kies op het welkomstscherm **Demoshow** (of Beheer › Showbestand › **Demoshow laden**): 59 lampen, 19 cues, 3 universes.
2. Open **Toneel** met **Live licht**. Druk GO: over de ledwand schuift een zonsondergang. Bij cue 5 zie je vuur.
3. Kies **3D** en loop door cue 3 t/m 9. In cue 3 wijzen de spots aan de trek naar de drummer en waaieren de spots op de vloer omhoog; in cue 5 loopt het licht door de ring; in cue 8 wijzen twee spots naar de zanger.
4. Druk bij cue 6 op GO: na anderhalve seconde wordt het vanzelf donker (cue 7).
5. Ga naar **Afspelen**, druk op **Tijdcode** en **Start**: cue 10 t/m 17 starten elke 8 seconden, en eindigen in het donker.
6. Druk op de macro **Blinder**: washes, pars en blinders gaan kort vol aan.
7. Trek fader 2 (Ledwand) omlaag: de ledwand dimt in elke cue.

## Test voor Move in Black

1. Laad de testshow. Kies op Afspelen **Move in Black**, vink het aan en bewaar: de knop wordt geel.
2. Ga naar cue 2 (Opkomst). Als de cue klaar is, staat bij Volgende "Move in Black: 4 lampen in het donker klaar voor cue 3".
3. Kijk op Uitvoer: de spots 1–4 staan nog op intensiteit 0, maar hun gobo staat al zoals in cue 3.
4. Druk GO: de spots gaan aan zonder te bewegen.
5. Zet Move in Black weer uit: lampen blijven staan tot de cue waarin ze aangaan.

## Test voor Art-Net-nodes

1. Sluit een Art-Net-node aan en zet Art-Net aan in Netwerk.
2. Ga naar Beheer › Netwerk › Art-Net-nodes en druk **Zoeken**: na een paar seconden staat de node in de lijst met naam, IP-adres en de universe per uitgang.
3. Laat een cue spelen met lampen op die node: achter de uitgang verschijnt een ●.
4. Kies **Instellen…**, verander de korte naam en zet de uitgangen op bijv. 17, 18, 19 en 20. Na het versturen toont de lijst de nieuwe naam en universes (als de node instellen op afstand toestaat).
5. Probeer uitgang A op 1 en B op 17: je krijgt de melding dat ze in hetzelfde blok van 16 moeten liggen.
6. Kies **Webinterface openen**: de browser opent de pagina van de node op zijn IP-adres, ook vanuit het Sterklicht-venster.

## Test voor de Stream Deck

1. Sluit de Elgato-app af, start Sterklicht en sluit de Stream Deck aan: binnen een paar seconden staat de standaardindeling erop, en Beheer › Bediening zegt "Verbonden: Stream Deck Original (MK1) (15 knoppen)".
2. Laad de testshow. **GO** toont de volgende cue; druk GO: de cue start en de knop toont de cue daarna.
3. Druk **Blackout**: het licht gaat uit en de knop knippert rood. Nog eens: licht terug.
4. Houd **Sub 1** ingedrukt: de submaster gaat vol en de knop is geel; loslaten = weer uit.
5. Druk **Groep 1**: de groep is geselecteerd in de programmer en de knop is geel. **Wissen** maakt de programmer leeg.
6. Druk **Pagina ›**: pagina 2 staat erop (1 / 2 wordt 2 / 2). Nog eens: terug naar pagina 1.
7. Ga naar Beheer › Bediening › Stream Deck, druk op de Stream Deck een knop in: die knop is in Beheer geselecteerd. Geef hem een andere functie, een eigen tekst en kleur, en **Toepassen**: je ziet het meteen op de Stream Deck.
8. Zet de helderheid op 20%: de Stream Deck wordt donkerder. Herstart Sterklicht: indeling en helderheid zijn bewaard.
9. Trek de Stream Deck los en steek hem terug: hij doet het weer zonder herstart.
10. Linux (AppImage): zonder udev-regel meldt Beheer dat de Stream Deck niet open kan; met de opdracht uit "Stream Deck wordt niet gevonden?" en opnieuw insteken werkt hij.

## Test voor Blind en Preview

1. Laad de testshow en ga naar cue 1 (Vooraf). Zet **Blind** aan: bovenin staat BLIND.
2. Zet armatuur 31 thru 36 op vol: de tegels tonen het, maar op Uitvoer en in de zaal blijft het front uit.
3. Neem op met nummer `1.5`: de melding zegt "blind opgeslagen", de cuelijst blijft op cue 1.
4. Kies **Preview…** en cue 3: bovenin staat Preview cue 3, de tegels en Live licht tonen cue 3, de lampen zelf veranderen niet.
5. Tik op ✕: het scherm toont weer wat er echt speelt. Zet Blind uit.
6. Open een tweede scherm (`?scherm=2`) tijdens een preview: dat scherm toont gewoon de live uitvoer.

## Test voor cuelijst-faders

1. Laad de testshow. Zet op Programmeren `21 thru 28 @ vol` en kies **Op fader…** met "Nieuwe cuelijst-fader" en label `Rood`.
2. Zet `21 thru 24 @ 30` en neem weer op met **Op fader…** (dezelfde fader): op Faders staan cue 1 en 2 onder de nieuwe fader.
3. Schuif de fader omhoog: cue 1 speelt (blauw), de pars gaan aan, ook als de hoofdcuelijst niets doet.
4. Druk **GO** onder de fader: cue 2 fadet in; Back gaat terug naar cue 1.
5. Schuif de fader dicht: de pars gaan uit. Weer omhoog begint bij cue 1.
6. BCF2000 in stand Masters: de bovenste knop boven deze fader is zijn GO.
7. Herstart Sterklicht: de fader en zijn cues zijn bewaard.

## Test voor het trackingoverzicht

1. Laad de testshow en ga naar Afspelen. Kies **Tracking** boven de cuelijst.
2. Bij Intensiteit: in cue 2 staan de washes 11–14 licht (70%), in cue 3 zijn ze grijs-getrackt of veranderd naar 40%; cue 6 is rood (alles uit).
3. Kies **Kleur**: cue 4 Rood staat licht bij alle lampen, cue 5 en 6 grijs (getrackt).
4. Druk GO: de gele rand schuift mee naar de volgende cue.
5. Kies weer **Lijst**: de gewone cuelijst staat terug. Na een herstart onthoudt het scherm welke weergave je had.

## Test voor omkeren en grenzen

1. Laad de testshow. Kies op Patch armatuur 1 en 2 (spots) en druk **Omkeren en grenzen…**. Vink **Pan omkeren** aan en zet de hoogste intensiteit op 80%.
2. In de kolom Opties staat "P omgekeerd · max 80%".
3. Zet `1 thru 4 @ vol` en draai pan naar links: spot 3 en 4 draaien links, spot 1 en 2 in het echt rechts (op Uitvoer is hun pan-kanaal gespiegeld).
4. Op Uitvoer staat de dimmer van spot 1 en 2 op 80% (204), die van 3 en 4 op 100%.
5. Kies **Pan en tilt wisselen** bij één spot: pan op de encoder beweegt nu het tilt-kanaal.
6. Wijzig daarna het adres van spot 1 met **Wijzigen**: de opties blijven staan.

## Test voor groepsmasters

1. Laad de testshow en ga naar Faders. Kies **Nieuwe groepsmaster…** met groep 4 (Front).
2. De nieuwe fader staat op Vol en heeft het opschrift Groepsmaster.
3. Ga naar cue 3 (het front staat aan). Schuif de groepsmaster naar de helft: alleen het front gaat naar de helft, de rest blijft.
4. Zet op Programmeren `31 @ vol`: ook dat wordt door de groepsmaster gedimd.
5. Herstart Sterklicht: de groepsmaster staat weer op Vol.

## Test voor scènekoppen en cuenotities

1. Laad de testshow. Kies op Afspelen cue 3 en druk **Notitie…**. Vul als scènekop `Scène 2` in en als notitie `GO als de deur dichtgaat`.
2. Boven cue 3 staat een geel tussenkopje SCÈNE 2; onder het label de notitie.
3. Ga naar cue 2: bij Volgende staat "Volgende: GO als de deur dichtgaat". Druk GO: de notitie staat groot bij Huidige cue.
4. Maak beide velden leeg en bewaar: kop en notitie zijn weg.

## Test voor armatuur wisselen

1. Laad de testshow en ga naar cue 2 (de pars staan in kleur). Noteer de kleur van par 21 op Live licht.
2. Kies op Patch par 21 t/m 28 en druk **Wisselen…**. Kies **LED dimmer + RGB**, modus 4-kanaals, en druk **Wisselen**.
3. Je ziet een melding met hoeveel waarden zijn omgezet. Het type in de lijst is nu LED dimmer + RGB en de adressen zijn gelijk gebleven.
4. Ga naar cue 2: de pars hebben dezelfde kleur (wit is opgeteld bij rood, groen en blauw).
5. Druk Oops: de pars zijn weer RGBW.
6. Wissel spot 1 naar **Dimmer** (1 kanaal). De melding zegt dat een aantal waarden niets meer doet. Wissel hem terug naar de spot (11-channel): pan, tilt en gobo in de cues werken weer.
7. Wissel spot 1 t/m 4 naar 5-channel met **Adressen opnieuw**: ze liggen dan op 1.1, 1.6, 1.11 en 1.16. Wissel ze terug naar 11-channel zonder **Adressen opnieuw**: je krijgt een melding dat het adres overlapt, en er verandert niets. Met **Adressen opnieuw** lukt het wel.

## Test voor tabletrechten

1. Koppel een tablet (of telefoon). Zet in Beheer › Tablet bij die tablet **Alleen afspelen**.
2. De tablet springt naar Cues; de tabbladen Toetsen en Stellen en de knop Volledig zijn weg. Rechtsboven staat "Alleen afspelen".
3. GO, Back, Pause en naar een cue springen werken. Open op de tablet het gewone adres met `/?scherm=1`: je komt weer op de tabletschermen uit.
4. Zet de rechten op **Meekijken**: de knoppen op Cues zijn grijs en doen niets; je ziet wel welke cue loopt.
5. Zet de rechten terug op **Alles**: Toetsen en Stellen zijn er meteen weer.

## Test voor RDM

Zonder RDM-lampen (proefopstelling, alleen Linux, voor wie de broncode heeft):
start `cargo run -p sterklicht-output --example nep_rdm_node`, zet in Netwerk
Art-Net aan met bestemming `127.0.0.2` en laad de testshow. Er zijn dan vier
nep-lampen op universe 1 en een hazer op universe 2.

1. Ga naar Beheer › RDM-lampen en druk **Zoeken**. Je ziet "Lampen zoeken…", daarna "Lamp 1 van 5 uitlezen…" enzovoort, en dan de lijst.
2. Per lamp staan naam, fabrikant, type, UID, via welke node, adres en modus. Onder Zoeken staat per uitgang hoeveel lampen er zijn.
3. Spot links (1.1) en de NanoSpot op 1.12 krijgen ✓ met hun armatuurnummer. De NanoSpot op 1.30 krijgt ⚠ botst met … (hij overlapt met spot 3). De hazer op 2.200 is niet gepatcht.
4. Druk **Identify** bij een lamp: de rij wordt geel en de knop heet Identify uit. Bij een echte lamp knippert of beweegt die. **Identify alles uit** zet hem weer uit.
5. Kies **Instellen…** bij de lamp op 1.30 en kies bij **of: adres van armatuur uit de patch** armatuur 3. Na Versturen staat hij op 1.23 met ✓ 3.
6. Kies **Instellen…**, zet als naam `Achter links` en kies de andere modus: de naam en het aantal kanalen veranderen in de lijst; in de patch-kolom staat nu ⚠ kanalen verschillen.
7. Vul als adres `600` in: je krijgt een melding dat het adres van 1 tot 512 gaat.
8. Ga naar Patch: de kolom **RDM** toont per armatuur de gevonden lamp.
9. Druk bij een lamp die niet gepatcht is op **Patchen…**: Patch opent met universe en adres ingevuld.

Met de eigen hardware:

10. Met alleen de **uDMX** aan: Zoeken meldt "uDMX (universe 1): kan alleen DMX zenden, geen RDM." Het licht gaat ondertussen gewoon door.
11. Met Art-Net naar de **Pi-node**: kan die node RDM, dan verschijnen de RDM-lampen die eraan hangen. Kan hij het niet, dan staat er "Art-Net: geen node gaf een lampenlijst".
12. Met een **Enttec DMX USB Pro met RDM** (ingesteld als DMX USB Pro): Zoeken vindt de RDM-lampen aan die adapter. Een cue die speelt, blijft tijdens het zoeken gewoon aan.

## Test voor BCF2000 instellen

1. Zet de BCF2000 op een andere preset dan 1 (PRESET ▶) en beweeg fader 1. Bovenin wordt het bolletje bij BCF2000 geel; in Beheer › Bediening › BCF2000 staat een gele melding over de preset.
2. Zet hem terug op preset 1. Werkt fader 1 nog steeds niet (preset 1 is ooit veranderd), druk dan **Indeling naar de BCF2000 sturen** en daarna **Versturen**.
3. Er staat "Bezig…", de knop is grijs. Na ongeveer 7 seconden staat er "Klaar: preset 1 op het paneel heet nu Sterklicht." en zet het paneel de faders weer goed.
4. Fader 1 tot 8 bewegen de faders op het scherm; GO, Back en Pause werken bij elke druk (niet om de keer). Het bolletje is groen.
5. Trek de USB-kabel los en steek hem weer in: de melding "Klaar" is weg en alles werkt nog.

## Test voor Sterklicht OS: IP-adres en updates

Voor een mini-pc met Sterklicht OS (zie [sterklicht-os.md](sterklicht-os.md)):

1. Zet het image op de SSD, haal de stick eruit en start de mini-pc. Na het logo verschijnt Sterklicht.
2. Kies bij **Beheer › Netwerk** een vast adres in het netwerk van je node. Druk eerst eens op **Bewaren** zonder IP-adres: boven de knop staat wat er ontbreekt. Vul het dan in. Het adres staat er binnen een paar seconden en de node krijgt DMX.
3. Trek de netwerkkabel los, start opnieuw op en steek de kabel er pas daarna in: het adres klopt nog en de node krijgt weer DMX.
4. Zet een nieuwer `.update`-bestand op een USB-stick en kies **Beheer › Programma › Bijwerken vanaf USB-stick…**. Het licht blijft aan zonder haperen.
5. Kies **Opnieuw opstarten…**. De nieuwe versie draait; show, instellingen en IP-adres staan er nog.
6. Kies **Terug naar vorige versie…**. De oude versie draait weer, met dezelfde show.
7. Trek tijdens een update de stekker eruit. De lichttafel start gewoon met de huidige versie.

## Test voor Sterklicht OS: wifi

1. Geef de netwerkpoort een vast adres zonder router (bijv. 2.0.0.1 / 255.0.0.0). De node krijgt DMX.
2. Ga naar **Beheer › Netwerk › Internet via wifi**. Staat er "Geen wifi gevonden", steek dan een wifi-stick in en druk op **Zoeken**.
3. Kies je netwerk en vul eerst een verkeerd wachtwoord in: na een paar tellen staat er dat het wachtwoord waarschijnlijk niet klopt. Met het goede staat er "Verbonden met …" en een adres.
4. Kies **Beheer › Programma › Zoeken naar updates**: dat werkt nu, en het licht blijft gewoon staan.
5. Trek de stick eruit en steek hem er weer in: hij verbindt vanzelf. Het licht hapert niet.
6. Start opnieuw op: de wifi verbindt vanzelf en de node krijgt DMX.

## Test voor tijdcode en triggers

1. Laad de testshow, ga naar **Spelen › Afspelen** en druk op **Tijdcode** boven de lijst. Er verschijnt een vak met de tijd.
2. Tik cue 1 aan, tik op het vakje **Start**, kies **Tijdcode** en typ `0:05`. Geef cue 2 op dezelfde manier `0:10`.
3. Druk op **Start**. Cue 1 start op 5 seconden, cue 2 op 10. **Naar begin**: na 5 seconden start cue 1 opnieuw.
4. Zet **Cues volgen** uit en druk op **Naar begin**: er start niets meer. Zet het weer aan.
5. **Tijden opnemen**: naar de beginstand, klok naar het begin, **Tijden opnemen** aan, **Start**, en druk een paar keer op GO. Elke cue krijgt een tijd. Stop het opnemen en speel het af.
6. Zet een cue op **Tijdstip**, twee minuten later dan nu. Hij start vanzelf.

Met andere apparaten of programma's:

7. **MTC**: kies in Beheer › Tijdcode en triggers de bron MIDI-tijdcode en laat een audioprogramma MTC sturen. De tijd in Sterklicht loopt gelijk; bij stop staat hij stil.
8. **OSC**: zet OSC aan en stuur vanaf een ander apparaat `/sterklicht/go` naar het adres dat er staat. Keur het apparaat de eerste keer goed en stuur het nog een keer. Bij **Laatst ontvangen** zie je het bericht.
9. **MIDI Show Control**: zet het aan met het juiste apparaatnummer en stuur GO voor een cue.
10. Leer bij Bediening › MIDI-apparaten **GO naar cue** op een knop en druk erop.
11. **LTC**: kies de bron LTC (geluidssignaal) en de goede geluidsingang. Zonder kabel staat er "geen geluid op de ingang"; met muziek erop "er komt geluid binnen, maar geen LTC". Speel een LTC-bestand af vanaf een telefoon of ander apparaat: de tijd loopt gelijk en stopt als je op pauze drukt.
12. Trek de USB-geluidskaart eruit terwijl LTC loopt: er komt een melding en het licht blijft staan. Steek hem er weer in: na een paar tellen loopt de tijd verder.

## Test voor OSC-apps

1. Zet in Beheer › Tijdcode en triggers OSC aan. Open op een tablet TouchOSC (of een andere OSC-app) met een fader op `/sterklicht/sub/1`, een knop op `/sterklicht/go` en een tekstvak op `/sterklicht/tekst/koppelen`. Verstuur naar poort 8000 en ontvang op 9000.
2. Tik op de knop: er start nog geen cue. Op de lichttafel verschijnt **OSC-app wil koppelen** met dezelfde code als in de app. Druk op **Toestaan**: in de app staat "Gekoppeld".
3. Tik nog een keer op de knop: nu start de cue. Schuif de fader: submaster 1 gaat mee, zonder dat de fader in de app terugspringt.
4. Schuif submaster 1 op de lichttafel: de fader in de app loopt mee.
5. Start Sterklicht opnieuw: de app werkt meteen weer, zonder code.
6. Trek de koppeling in en tik in de app: de lichttafel vraagt het opnieuw. Kies **Weigeren** en tik nog een paar keer: de vraag blijft weg.

## Test voor macro's

1. Laad de testshow en ga naar cue 3. Onder de cuelijst op Afspelen staan twee macro's: **Pauze** en **Applaus**.
2. Tik op **Pauze**: cue 6 (Einde) start, na 3 seconden cue 1, en submaster 1 (Front) loopt in 5 seconden naar 50%. De knop licht op en telt af; daarna is hij weer donker.
3. Tik op **Applaus** en na een paar seconden nog een keer: hij stopt, en Front en Pars golf blijven staan waar ze zijn.
4. Start **Pauze** opnieuw en schuif Front met de hand terwijl hij loopt: de fader blijft waar jij hem zet.
5. Kies op Programmeren het tabje **Macro's** en druk **Nieuwe macro**. Noem hem `Rood front`, met de stappen **Commando** `g 3 @ vol`, **Preset toepassen** 2 (Rood) en na 2 seconden **Blackout** aan. Sla op en tik erop: de pars worden rood en na 2 seconden is alles zwart. Zet blackout weer uit en druk Oops: de pars zijn weer uit de programmer.
6. Klik rechts (of druk lang) op de macro: je kunt hem wijzigen, kopiëren en verwijderen.
7. **Stream Deck**: kies in Beheer › Bediening een lege knop, functie **Macro starten/stoppen**, nummer 2. Op de knop staat "Applaus". Druk erop: hij wordt geel en toont de stap; nog een keer drukken stopt hem.
8. **MIDIcon**: leg macro 1 op knop b 1 en druk hem in: de macro start.
9. **BCF2000**: leg macro 1 op een bovenste knop. Het lampje brandt zolang de macro loopt, en de motorfader van Front beweegt mee.
10. Zet een tablet op **Alleen afspelen**: de macro's staan boven GO en werken. Met **GO vergrendelen** aan doen ze niets.

## Test voor de SandBox UMX2

1. Sluit de UMX2 aan en open Beheer › Netwerk › Uitgangen instellen…. Bij USB-DMX-adapters staat "Gevonden: UMX2 · DMX 1, UMX2 · DMX 2".
2. **Adapter toevoegen**: er staat een gele melding dat `sbumx2.bix` nodig is. Kies een willekeurig ander bestand: dat wordt geweigerd.
3. Kies `sbumx2.bix` uit de SandNet-installatie. De gele melding verdwijnt. Kies **Toepassen en bewaren**.
4. Hang een lamp aan aansluiting DMX 1 en zet hem aan: hij reageert. Doe hetzelfde op DMX 2 met een tweede universe.
5. Zet beide universes tegelijk aan het faden: geen geflikker en geen kanalen op de verkeerde aansluiting.
6. Trek de USB-kabel los en steek hem weer in: binnen enkele seconden is het licht terug.
7. Sluit Sterklicht af en start het opnieuw: het licht komt terug zonder het kastje los te halen.

## Test voor pixels

Zonder ledstrip kun je alles behalve stap 7 op het scherm bekijken.

1. Kies op Patch **Ledstrip maken…**: 30 pixels, 2 m, GRB. Voeg er 2 toe en zet ze op het Toneel naast elkaar.
2. Selecteer strip 1 op Programmeren en zet hem vol: alle pixels zijn wit.
3. Sleep op het tabje **Kleur** over pixel 5 t/m 12 en kies rood: alleen die worden rood, ook op het Toneel.
4. Neem dit op als cue 1. Kies **Hele lamp**, maak de strip blauw en neem cue 2 op. Speel ze af: de rode pixels faden mee naar blauw.
5. Selecteer beide strips en start **Regenboog**, volgorde **Links → rechts**: de kleuren lopen van de ene strip door in de andere. Zet **Per pixel** uit: elke strip heeft één kleur.
6. Draai strip 2 naar 180°: de regenboog loopt nog steeds van links naar rechts.
7. Met een echte strip of bar: maak pixel 1 rood, 2 groen en 3 blauw. Kloppen de kleuren niet, kies dan een andere volgorde. Zit pixel 1 aan de goede kant?

## Test voor foto's en GIF's

Dit kan met vier ledparren.

1. Zet de parren op het Toneel naast elkaar, kies ze op Programmeren en zet ze vol.
2. Tik bij Effecten op **Foto of GIF…** en kies een kleurige foto. Elke par krijgt de kleur van zijn stuk van de foto, van links naar rechts zoals je het vanuit de zaal ziet.
3. Zet **Beweging** op **Naar links**: de kleuren schuiven van par naar par. Verander de snelheid.
4. Kies een GIF. Speelt hij op zijn gewone snelheid?
5. Neem het op als cue, druk op Clear en speel de cue af: het beeld komt terug. Tik op **×** bij het beeld: Sterklicht weigert, omdat de cue het gebruikt.
6. Sluit Sterklicht af en start opnieuw: het beeld zit nog in de show.

## Test voor de Engelse vertaling

1. Speel een cue af, ga naar **Beheer › Programma** en kies **English**. Het scherm laadt opnieuw in het Engels en het licht blijft precies zoals het was.
2. Kijk op een gekoppelde tablet en op een tweede scherm: die zijn vanzelf ook Engels.
3. Loop alle tabbladen en onderdelen van Settings langs. Staat er nog ergens Nederlands (behalve namen uit je eigen show), of past een woord niet op een knop, schrijf het op.
4. Typ op het keypad een nummer dat niet bestaat en druk Enter: de melding is Engels.
5. Sluit Sterklicht en start opnieuw: het welkomstscherm is Engels. Kies daar **Nederlands**: alles staat weer in het Nederlands.

## Test voor de 3D-weergave

1. Laad de testshow, ga naar **Toneel** en tik op **3D**. Je ziet het toneel schuin van boven, met een zaalbrug, twee trekken, decor en twee poppetjes.
2. Druk een paar keer GO: de pars kleuren het achterdoek blauw, het front komt op, en bij cue 5 draaien de spots rondjes en lopen de kleuren door.
3. Sleep, zoom en schuif, ook met twee vingers op een touchscreen. Tik op **Zaal**, **Schuin**, **Zijkant** en **Boven**.
4. Tik een frontlamp aan en verander rechts de **Kanteling**: de bundel beweegt mee. Druk Oops: hij staat weer zoals hij stond.
5. Zet **Haze** helemaal naar links: alleen de lichtvlekken blijven over.
6. Zet je eigen lampen op de juiste hoogte en richting en vergelijk met het echte toneel: klopt de kant waar een moving head heen draait?
7. Start Sterklicht opnieuw: het scherm staat weer in 3D, vanuit hetzelfde standpunt.
8. Ga naar cue 3: op de vloer liggen sterren van de spots, en de poppetjes en de zuil geven schaduw.
9. Tik het praktikabel aan en sleep het: de schaduw schuift mee en rechts verandert de plek. Druk Oops.
10. Kies **+ Wand**, maak hem 2 m hoog en zet hem voor een poppetje: het poppetje wordt donker aan de voorkant. Verwijder hem weer.
11. Tik op **3D** om terug te gaan en kies **Decor**: hetzelfde decor staat op het bovenaanzicht en is te slepen.
12. Zet de shutter van een wash op strobe: hij knippert rustig in 3D.

## Test voor richten in 3D

1. Laad de testshow, ga naar cue 3, open **Toneel** in **3D** en zet **Richten** aan. Tik op de vloer: er staat dat je eerst moving heads moet kiezen.
2. Kies de groep **Spots** en tik voor op het toneel: alle vier de bundels komen op die plek samen, met een geel kruis.
3. Sleep het gele kruis: de bundels lopen vloeiend mee. Druk Oops: ze hangen weer zoals ze hingen.
4. Tik op het hoofd van een poppetje: de spots schijnen in het gezicht.
5. **Met een echte moving head**: zet hem op Toneel op de goede plek, hoogte en draaiing. Leg een stuk tape op de vloer, tik in 3D op dezelfde plek en kijk waar de bundel uitkomt. Draait hij de verkeerde kant op, zet dan Pan omkeren of Tilt omkeren aan en probeer opnieuw.

## Test voor de reservecomputer

Nodig: twee computers (bijv. laptop en mini-pc), een node en een paar lampen.
Doe dit niet voor het eerst op de dag van een voorstelling.

1. Koppel ze zoals in de handleiding. Beide schermen tonen dezelfde code; na
   **Toestaan** staat op de reserve dezelfde show en de blauwe balk "loopt mee".
2. Speel op de hoofdcomputer een cue. De reserve toont dezelfde cue; GO op de
   reserve geeft een melding en doet niets.
3. Start een cue met een fade van 10 seconden en trek halverwege de stekker uit
   de hoofdcomputer (of trek zijn netwerkkabel los). Na ongeveer 1,5 seconde gaat
   de fade verder vanaf de reserve.
4. Let op je node: gaan lampen die omlaag moeten meteen mee, of pas na een paar
   seconden? Dat laatste is het mengen van twee bronnen in de node.
5. Start de hoofdcomputer weer. Het licht verandert niet; hij loopt mee. Druk op
   **Licht hierheen halen**: het licht springt niet.
6. Sluit de hoofdcomputer af met **Sterklicht afsluiten**. De reserve neemt niets
   over en laat dat zien.
7. Met USB-DMX: steek de adapter na het overnemen over naar de reserve. De lampen
   gaan binnen een paar seconden mee.

## Test voor effecten op muziek

1. Sluit je telefoon of mixer aan op de lijningang van de laptop, of gebruik de microfoon. Kies in **Beheer › Muziek** de ingang en zet **Meeluisteren** aan. Speel iets met een duidelijke drum: de balk beweegt en na een seconde of vijf staat er "maat gevonden". Klopt het tempo?
2. Kies vier ledparren, geef ze op **Programmeren** een kleur en start **Klap**. Zet **Op de maat** aan en kies 1 tel: de lampen klappen mee.
3. Valt het licht te laat, vul dan bij **Licht eerder** 40 in en kijk opnieuw.
4. Stop Klap en start **Looplicht**, op de maat, 4 tellen. Tik op de 1 van de muziek op **Tik mee**: lamp 1 gaat aan en de rest volgt.
5. Zet de muziek op pauze: het licht loopt door. Start een ander nummer: na een paar seconden loopt het licht daarmee gelijk.
6. Neem het effect op in een cue, druk Clear en GO: het loopt weer op de maat.
7. Zet **Meeluisteren** uit en tik vier keer mee: het tempo verandert mee.
8. Trek de kabel van een USB-geluidskaart los: er komt een melding en het licht loopt door. Steek hem terug: na een paar tellen luistert hij weer.

## Test voor GDTF en MVR

1. Haal op gdtf-share.com (gratis account) het profiel van een lamp die je echt hebt. Lees het in met **Patch › Profiel inlezen (GDTF, OFL)…** en patch de lamp in de modus die erop staat.
2. Zet hem op vol en probeer kleur, gobo en strobe: doet de lamp wat er op het scherm staat? Druk op Clear: hij gaat uit.
3. Bij een moving head: zet hem op **Toneel** en vergelijk 3D met de echte lamp. Gaat hij de andere kant op, noteer dan welke lamp en of het pan of tilt is.
4. Vraag een lichtontwerper om een `.mvr`-export van een plan (uit Vectorworks, Capture of grandMA3). Lees hem in een nieuwe show in met **Lichtplan inlezen (MVR)…**.
5. Klopt het aantal lampen, en staan nummers, adressen en plekken zoals in het plan? Hangen de lampen aan de goede trekken?
6. Lees hetzelfde bestand nog een keer in en kies bijwerken: er komt niets dubbel, en je cues blijven werken.
7. Druk op **Oops**: de show is weer zoals voor het inlezen.
8. Druk bij **Patch › Profielen** achter een profiel op **GDTF**. Onderin (of in de browser) staat waar het bestand staat. Lees het in een nieuwe show weer in: dezelfde modi, en de lamp doet hetzelfde.
9. Druk op **Lichtplan opslaan (MVR)** en lees dat bestand in een nieuwe show in: aantal, nummers, adressen en plekken zijn gelijk.
10. Heb je grandMA3 onPC (gratis), Capture of Vectorworks: open het `.mvr`-bestand daarin. Staan de lampen goed, en herkent het programma de profielen?

## Test voor profielen delen

1. Maak bij **Patch › Profielen** een armatuur met **Eigen armatuur maken…**. Erachter staat **Delen…**; bij een profiel uit de bibliotheek of van een fabrikant niet.
2. Druk op **Delen…** en **Doorgaan**, in het programmavenster. Onderin staat waar het zip-bestand staat, en je gewone browser opent het formulier op GitHub met de naam van de lamp erin.
3. Sleep het zip-bestand in het vak Profiel: GitHub neemt het aan. Je hoeft het niet te versturen.
4. Lees het zip-bestand in een nieuwe show in met **Profiel inlezen (GDTF, OFL)…**: het profiel staat klaar bij Armaturen toevoegen.

## Test voor het aantal universes

1. Zet in **Beheer › Netwerk › Uitgangen instellen…** het aantal universes op 4. Op Kanalen en bij het patchen kun je nu tot universe 4 kiezen.
2. Open de sniffer-app op je telefoon, of kijk op de webpagina van je node. Patch een lamp op universe 1: alleen universe 1 komt binnen.
3. Patch ook een lamp op universe 3 en zet hem op vol. Nu komen 1 en 3 binnen, 2 en 4 niet.
4. Verwijder de lamp op universe 3 terwijl hij aan is: het licht gaat uit, en na twee seconden komt universe 3 niet meer binnen.
5. Zet op **Kanalen** een kanaal van universe 4 open: die komt binnen zolang het kanaal open staat.

## Test voor de Android-app

1. Installeer de APK en open de app. Er staat nog geen show, en er gaat nog niets naar de lampen.
2. Zet op de pc **Beheer › Tablet** aan en open je show. Druk op de telefoon op **Van de pc halen**: de pc verschijnt in de lijst. Koppel, vergelijk de code en druk op de pc op **Toestaan**: de show staat op de telefoon.
3. Sluit Sterklicht op de pc. Druk op de telefoon op **Nodes zoeken** en kies je node, en daarna op **Lampen aansturen**.
4. Druk op **Afspelen** en loop de cues langs met **GO**. Kloppen de kleuren?
5. Start een lange fade of een langzaam effect en kijk een paar minuten: hapert het licht?
6. Ga naar een andere app, en zet daarna het scherm uit: het licht loopt door. Hapert het nu meer dan met het scherm aan?
7. Zet wifi uit en weer aan: de node krijgt vanzelf weer DMX.
8. Druk in de melding op **Stoppen**: de app sluit en er gaat geen DMX meer uit. Open hem weer: de show staat er nog.
9. Haal op de pc de koppeling weg met **Intrekken** en druk op de telefoon op **Show ophalen**: hij vraagt om opnieuw te koppelen.

## Paneel op de tablet

1. Open op een gekoppelde tablet **Paneel**. Schuif met twee vingers twee faders tegelijk: ze gaan allebei mee en springen niet.
2. Houd **Flash** ingedrukt en laat los: de fader gaat terug naar waar hij stond. Zet wifi uit terwijl je Flash vasthoudt, laat los en zet wifi weer aan: hij gaat alsnog terug.
3. Tik op **Tape** en op een **+**, maak het stuk langer en schrijf er met je vinger op. Loopt de lijn vlot mee? Tik op **Klaar**.
4. Open de show opnieuw en kijk op een tweede tablet: de tape zit er nog, ook in de stand **Samen**.
5. Kies bij **Programmeren** een groep en rol aan een draaiwiel: de lampen volgen zonder haperen.
6. Draai de tablet een kwartslag en probeer het ook op een telefoon.
7. Zet de tablet op **Alleen afspelen**: Paneel toont alleen de faders, zonder Tape.

## Tabblad Presets

1. Open een show van vóór dit tabblad: **Presets** staat naast Programmeren en je groepen en presets staan erin.
2. Tik op een groep, een kleur en een positie: de lampen gaan mee en de tegels krijgen een gele rand.
3. Sla iets op een lege plek op, sleep het met **Verplaatsen** ergens anders heen en open de show opnieuw: het staat er nog.
4. Verwijder een preset: de andere blijven op hun plek. **Oops** zet hem terug.
5. Doe hetzelfde op een touchscherm en op een tablet via **Volledig**, ook het slepen.
6. Kijk of de stippen op de positietegels ongeveer kloppen met waar je moving heads echt schijnen.

## Scèneknoppen

1. Sla op **Faders** vier scènes op vier submasters op, druk op **Scèneknoppen…** en vink ze aan. Zet er een op **Altijd los**.
2. Open op een gekoppelde tablet **Scènes** en tik een knop aan: het licht loopt rustig in. Nog een tik: het loopt uit.
3. Kies met **Eén tegelijk** een andere scène: de vorige loopt uit, een lamp die in beide zit wordt niet even donker. De losse knop blijft aan.
4. Zet **Samen** aan en kies twee scènes: ze staan allebei aan en de laatste bepaalt de kleur.
5. Tik snel achter elkaar op verschillende knoppen: er blijft niets hangen en **Alles uit** maakt alles donker.
6. Zet de tablet op **Alleen scènes**: er zijn geen tabbladen en geen andere knoppen meer.
7. Haal de show op in de Android-app, zet het licht aan en druk op **Afspelen**: het scherm Scènes opent en stuurt je lampen aan.
8. Zet wifi op de tablet uit: bovenaan staat dat er geen verbinding is. Zet wifi weer aan: de melding verdwijnt en de knoppen werken.

## Schoolstand (Android-app)

1. Open een show met scèneknoppen, kies je nodes en zet onderaan de **Schoolstand** aan met een pincode. Druk op **Naar de knoppen**: de lampen gaan aan zonder dat je op **Lampen aansturen** drukt.
2. Zet twee scènes aan en start de tablet opnieuw op. Het licht komt vanzelf terug met dezelfde scènes. Kijk hoelang dat duurt en wat je node intussen doet.
3. Trek tijdens een scène de stekker uit de router en steek hem weer in: het licht gaat vanzelf verder.
4. Druk op **Instellingen** en geef vijf keer een verkeerde pincode: je moet even wachten. Met de goede code kom je op het beginscherm.
5. Zet **Openen als de tablet aangaat** aan en kies Sterklicht als startscherm. Start opnieuw op: de knoppen staan er vanzelf. Zet je de schoolstand uit, dan komt het gewone startscherm van Android terug.
6. Laat de tablet twee minuten liggen: het scherm wordt donker en het licht blijft. De eerste aanraking wisselt geen scène.
7. Laat de tablet een nacht aan de lader staan met een scène aan: de volgende dag werkt alles nog.
