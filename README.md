# Sterklicht

Lichttafel-software voor kleinschalige theaterproducties, voor Windows en Linux.

> **Status: fase 1 van 6.** Sterklicht kan nu DMX versturen via Art-Net en sACN
> en heeft een testpagina met faders. Cuelijst, patch en programmer volgen in
> fase 3. Zie het [plan](https://claude.ai/artifact/86H2grXuGLisb7xdzhwUP5).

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

### Opties

Standaard verstuurt Sterklicht Art-Net naar het hele netwerk (broadcast) voor
2 universes. Andere instellingen geef je mee bij het starten, bijvoorbeeld
`sterklicht.exe --artnet 2.0.0.10 --universes 4`.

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

`sterklicht --help` toont alle opties.

### Nummering

Universes en kanalen tellen vanaf 1, zoals op een lichttafel.

| Sterklicht | Art-Net | sACN |
| --- | --- | --- |
| Universe 1 | Net 0, subnet 0, universe 0 | Universe 1 |
| Universe 2 | Net 0, subnet 0, universe 1 | Universe 2 |

## Test voor fase 1

Fase 1 is klaar als een lamp of DMX-tester reageert via een Art-Net- of sACN-node:

1. Sluit de node aan op het netwerk van de computer en zet hem op Art-Net, universe 0 (of sACN, universe 1).
2. Start Sterklicht, met `--artnet <IP van de node>` als broadcast niet werkt.
3. Controleer bovenin de pagina dat de uitgang een groen bolletje heeft.
4. Schuif de fader van het DMX-adres van een lamp omhoog. De lamp moet meegaan, zonder haperen.
5. Open de pagina in een tweede browservenster: de faders bewegen in beide vensters mee.
6. Druk op **Alles uit**: alles moet uitgaan.

## Opbouw

| Map | Inhoud |
| --- | --- |
| `crates/core` | DMX-universes en de uitvoerlus (44 keer per seconde, in een eigen thread) |
| `crates/output` | Art-Net- en sACN-pakketten |
| `crates/app` | Het programma: opties, webserver en bedienpagina |

Voor ontwikkelaars: `cargo test` draait alle tests, `cargo run -p sterklicht` start het programma.
