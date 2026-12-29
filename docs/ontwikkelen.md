# Ontwikkelen

Hoe Sterklicht in elkaar zit, hoe je het bouwt en hoe je een versie uitbrengt.
Terug naar de [README](../README.md).

## Opbouw

| Map | Inhoud |
| --- | --- |
| `crates/lang` | De taal van meldingen uit het programma: `tr("nl", "en")` en `tr!("nl {x}" => "en {x}")` |
| `crates/core` | DMX-universes en de uitvoerlus (44 keer per seconde, in een eigen thread), met een haakje voor de show |
| `crates/output` | Art-Net- en sACN-pakketten, en Art-Net-tijdcode ontvangen |
| `crates/control` | Bedieningspanelen: de abstractielaag, de BCF2000-driver, andere MIDI-apparaten, MTC, LTC en de maat van muziek (geluid, via cpal), MIDI Show Control, OSC lezen en schrijven, en de Stream Deck (USB-HID, knopbeelden met de letter Inter, SIL OFL in `fonts/`) |
| `crates/show` | Armaturen, OFL-import en ingebouwde bibliotheek (`ofl/`), GDTF en MVR inlezen (`gdtf.rs`, `mvr.rs`) en opslaan (`gdtf_write.rs`, `mvr_write.rs`), patch, groepen, presets, programmer, cuelijst, afspelen en cues op tijdcode |
| `crates/app` | De kern van het programma (opties, webserver en bedienpagina) en de browserversie `sterklicht` |
| `crates/desktop` | Het programmavenster (Tauri 2): start dezelfde kern en toont de bedienpagina in eigen vensters |
| `crates/android` | De kern als bibliotheek voor de Android-app; op andere systemen leeg |
| `android` | De Android-app (Kotlin): start de kern in een service en toont de schermen in een WebView |

## Bouwen

Op Linux zijn `libasound2-dev`, `libudev-dev` (Stream Deck) en `libwebkit2gtk-4.1-dev` nodig om te bouwen.

- `cargo test` draait alle tests.
- `cargo run -p sterklicht` start de browserversie, `cargo run -p sterklicht-desktop` het programmavenster.
- De installer bouw je in `crates/desktop` met `npx @tauri-apps/cli build`.
- De duurtest (staat standaard uit): `SOAK_SECS=14400 cargo test --release -p sterklicht soak -- --ignored --nocapture`.
- De meting voor de systeemeisen (meetshows van 2, 4 en 8 universes en `tools/meten.js`): zie [Systeemeisen](systeemeisen.md).

### De Android-app

De app draait dezelfde kern met de optie `--phone`: alleen afspelen, en pas DMX
sturen als je dat aanzet (`crates/app/src/phone.rs`, pagina `/telefoon`). Zonder
telefoon proberen kan dus gewoon: `cargo run -p sterklicht -- --phone --port 8497`
en dan `http://127.0.0.1:8497/telefoon` openen.

`android/bouwen.sh` bouwt de APK. Nodig: JDK 17, Gradle 8.13, de Android-SDK
(platform 36) in `ANDROID_HOME` en de NDK in `ANDROID_NDK_HOME`. MIDI, Stream
Deck, USB-DMX en meeluisteren met muziek doen op Android niet mee.
`android/proef/proef.sh` start de app op een nagebootst toestel en kijkt of de
Art-Net aankomt; de CI doet dat bij elke pull request.

Android neemt een update alleen aan als die met dezelfde sleutel is ondertekend.
De vaste sleutel staat als geheim op GitHub (Settings › Secrets and variables ›
Actions), in twee delen:

- `ANDROID_SLEUTEL`: het sleutelbestand (PKCS12, alias `sterklicht`) als base64;
- `ANDROID_SLEUTEL_WACHTWOORD`: het wachtwoord daarvan.

Bewaar zelf ook een kopie: GitHub laat een geheim nooit meer zien, en zonder deze
sleutel kan niemand de app nog bijwerken zonder hem eerst te verwijderen. Zet de
sleutel nooit in de repository. Ontbreken de geheimen, dan krijgt de APK een
testsleutel en gaat hij niet mee in een release. Zelf met de vaste sleutel bouwen
kan met `STERKLICHT_SLEUTEL` (pad naar het bestand) en
`STERKLICHT_SLEUTEL_WACHTWOORD`; anders krijgt je APK de testsleutel van je
eigen computer.

## Teksten in twee talen

Elke tekst op het scherm bestaat in het Nederlands en in het Engels (Britse
spelling). De tests waarschuwen als er ergens Engels ontbreekt.

- **In de pagina's** (`static/*.html`): schrijf gewoon Nederlands en zet dezelfde
  tekst met het Engels in `static/js/en.js`. Blijft een woord gelijk (Cue, GO),
  zet het dan in `SAME` in `crates/app/src/translations.rs`.
- **In de scripts** (`static/js/*.js`): ``tx("Opnemen")``, of met waarden
  ``tx`Cue ${n} verwijderen?` ``. In `en.js` staat die laatste als
  `"Cue {0} verwijderen?"`. Heeft één woord twee betekenissen, geef er dan een
  bij: `tx("uit", "commando")` staat in `en.js` als `"uit|commando"`.
- **In Rust**: `tr("nl", "en")` voor vaste tekst en `tr!("nl {x}" => "en {x}")`
  met waarden. Regels in het logboek blijven Nederlands.
- Namen van modi zoals "4-kanaals" staan zo in de show en blijven daar
  Nederlands; `txMode()` maakt er op het scherm "4-channel" van.

## De website

De website staat in `site/` en komt op GitHub Pages
(<https://bonzo261.github.io/sterklicht/>) zodra een wijziging op `main` staat.

- `cd site && npm ci && node bouw.js` bouwt hem in `site/uit/` en controleert
  alle links binnen de site. Bekijken: `npx serve uit`.
- De handleiding op de site komt uit [handleiding.md](handleiding.md); pas die
  aan, niet de site. `hoofdstukken.js` verdeelt de koppen over de pagina's. Een
  kop die daar niet in staat, komt vanzelf onder "Meer".
- De andere pagina's staan in `site/paginas/`. Werk bij een nieuwe functie
  `functies.html` bij, en bij apparatuur `apparatuur.html`.
- Zit iets nog niet in de nieuwste release, zet er dan `{{straks 0.7.2}}` bij
  (of `na: "0.7.2"` in `hoofdstukken.js`), met de laatste versie zonder die
  functie. Het label verdwijnt vanzelf na de volgende release.
- **Engels:** de Engelse site staat in `uit/en/`. De pagina's komen uit
  `site/paginas/en/` (met `nl:` als verwijzing naar de Nederlandse pagina), de
  handleiding uit [manual.en.md](manual.en.md) met `hoofdstukken.en.js`. Pas bij
  een wijziging allebei de talen aan; het bouwen waarschuwt als een pagina of
  hoofdstuk nog niet in de andere taal bestaat. Menu, knoppen en voet staan in
  `site/talen.js`. Engelse schermafbeeldingen staan in `site/img/en/`
  met dezelfde naam als de Nederlandse; ontbreekt er een, dan komt de
  Nederlandse in beeld. Gebruik in de Engelse handleiding dezelfde knopnamen als in
  het programma.
- **Engelse documenten:** `README.en.md`, `docs/system-requirements.en.md` en
  `docs/sterklicht-os.en.md` horen bij `README.md`, `docs/systeemeisen.md` en
  `docs/sterklicht-os.md`. Pas ook daar bij een wijziging allebei de talen aan.
- **Filmpjes** staan in `site/video/` en de Engelse in `site/video/en/`, met een
  stilstaand beeld (`.webp`) van dezelfde naam. In een pagina zet je
  `<film naam="promo" alt="Wat er te zien is">`. Houd ze klein (720p, een paar
  MB): alles in deze map blijft voorgoed in de geschiedenis van de repo. Een filmpje
  bij een hoofdstuk van de handleiding heet in beide talen `les-<slug>.mp4`, met
  de Nederlandse slug. Zet naam en duur bij `film` in `hoofdstukken.js` en
  `hoofdstukken.en.js`; het komt dan bovenaan het hoofdstuk en op het begin van
  de handleiding.
- **Ingestuurde profielen** komen binnen als melding op GitHub (formulieren in
  `.github/ISSUE_TEMPLATE/`). Lees de zip in met Sterklicht en kijk de kanalen na
  met de handleiding van de lamp. Zet daarna het `.gdtf`-bestand uit de zip in
  `site/profielen/` en een regel in `site/profielen/lijst.json`:
  `"Merk@Naam.gdtf": { "door": "Naam", "getest": true }` (`door` mag weg). Merk,
  naam en modi leest `profielen.js` uit het bestand. Alleen profielen die met
  Sterklicht zijn gemaakt, want die van fabrikanten mogen we niet verspreiden.
  `cargo test` controleert of ze in te lezen zijn.
- De layouts voor TouchOSC (`site/layouts/`) maakt `tools/touchosc.py`.
- De versie en de downloadknoppen komen van GitHub en worden na elke release
  bijgewerkt.

## Een nieuwe versie uitbrengen

Een nieuwe versie maak je op GitHub: **Releases → Draft a new release**, tik
bij **Choose a tag** een nieuw versienummer in zoals `v0.2.0` (altijd hoger
dan de vorige, drie getallen), kies `main` en druk op **Publish release**. De
CI bouwt dan de Windows-installer, het AppImage en het .deb-pakket met dat
versienummer en zet ze bij de release (duurt ongeveer een kwartier). Daarna
vindt **Zoeken naar updates** in Beheer de nieuwe versie.

Een **testbuild** (van een pull request of van `main`, te downloaden bij
**Actions**) heet naar de laatste release plus het nummer van de build,
bijvoorbeeld `0.7.2+412`. Hij installeert gewoon over 0.7.2 heen, en de
volgende release gewoon weer over de testbuild. In Beheer staat dan "Je hebt
testbuild 412". Bouw je zelf, dan is het nummer `0.1.0`.

Zet vóór het uitbrengen in [CHANGELOG.md](../CHANGELOG.md) de kop
"Nog niet uitgebracht" om naar het nieuwe versienummer met de datum, en begin
een nieuwe lege kop "Nog niet uitgebracht". De tekst van die versie kun je ook
in de beschrijving van de release plakken.
