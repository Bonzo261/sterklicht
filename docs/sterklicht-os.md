# Sterklicht OS

[English version](sterklicht-os.en.md)

Sterklicht OS maakt van een x86 mini-pc een lichttafel. De computer start met
het Sterklicht-logo en gaat dan meteen schermvullend Sterklicht in. Er is geen
bureaublad, geen inlogscherm en er draaien geen andere programma's.

Het is een uitgeklede Ubuntu 24.04 LTS, gebouwd met
[mkosi](https://github.com/systemd/mkosi). Alles staat in de map `os/`.

## Wat je nodig hebt

- Een x86 mini-pc (64-bit, UEFI) met minstens 4 GB geheugen en 16 GB opslag.
  Een Intel- of AMD-chip met ingebouwde grafische kaart werkt het best (zie
  de [systeemeisen](systeemeisen.md)).
- Een scherm, bij voorkeur met aanraakbediening, en anders een muis.
- Een USB-stick van minstens 8 GB om het image op te zetten.
- Bedraad netwerk voor Art-Net/sACN. Wifi kan erbij, voor internet (zie
  [Internet via wifi](#internet-via-wifi)).

## Installeren

1. Download `Sterklicht-OS_<versie>_met_<sterklicht-versie>_amd64.img.xz` bij
   een [release](https://github.com/Bonzo261/sterklicht/releases).
2. Zet het met [balenaEtcher](https://etcher.balena.io) of
   [Rufus](https://rufus.ie) (modus "DD-image") op een USB-stick, of direct op
   de SSD van de mini-pc als je die in een USB-behuizing kunt stoppen.
   Uitpakken is niet nodig.
3. Start de mini-pc van de stick of SSD. Kies in het opstartmenu van de
   computer (vaak F7, F11 of F12) het juiste apparaat. Zet "Secure Boot" in het
   BIOS uit.
4. Bij de eerste start maakt het systeem de rest van de schijf klaar (een
   tweede systeemkopie en ruimte voor je shows). Daarna verschijnt Sterklicht.

Draait hij vanaf de stick, dan werkt alles ook. Voor vast gebruik is de
interne SSD beter: zet het image dan op die schijf (stap 2). Haal daarna de
stick eruit: staat Sterklicht OS op allebei, dan kan de computer ze door elkaar
halen.

## Gebruik

- **Uitzetten:** Beheer › Programma › **Uitzetten…**. De show wordt bewaard en
  de computer gaat uit. Ook de aan-uitknop van de mini-pc zet hem netjes uit.
- **Opnieuw opstarten:** Beheer › Programma › **Opnieuw opstarten…**.
- **Stroom eraf:** shows en instellingen worden bij het opslaan direct naar de
  schijf geschreven. Stroom eraf kost daardoor hooguit de laatste wijziging.
- **IP-adres:** Beheer › Netwerk › **IP-adres van deze lichttafel**. Zie
  hieronder.
- **Wifi:** Beheer › Netwerk › **Internet via wifi**. Zie hieronder.
- **Bijwerken:** Beheer › Programma. Zie hieronder.

### IP-adres instellen

Per netwerkpoort kies je **Automatisch** of **Vast adres**.

- **Automatisch:** het adres komt van de router (DHCP). Zonder router krijgt de
  poort een adres in 169.254.x.x.
- **Vast adres:** vul het IP-adres en het subnetmasker in (`255.0.0.0`, of het
  aantal bits: `8`). Het masker staat er alvast; pas het aan als dat nodig is. Router en DNS mogen leeg blijven; die zijn alleen nodig
  voor internet. Op een aanraakscherm typ je met de cijfertoetsen eronder.

Een wijziging werkt meteen. Stond de DMX-uitgang op het oude adres van die
poort, dan verhuist hij vanzelf mee. Een vast adres blijft ook staan als de
kabel los is of de switch later aangaat, en blijft bewaard na een update. Heeft
de lichttafel twee poorten, geef dan elke poort een eigen netwerk, bijv.
`2.0.0.1` / `255.0.0.0` voor de nodes en automatisch voor internet.

Instellen kan alleen op de lichttafel zelf, niet vanaf een tablet.

### Internet via wifi

Met wifi heeft de lichttafel internet voor updates en de armatuurbibliotheek,
terwijl het netwerk van je nodes gesloten blijft:

1. Geef de netwerkpoort een vast adres, bijv. `2.0.0.1` / `255.0.0.0`, en laat
   Router en DNS leeg.
2. Druk bij **Internet via wifi** op **Zoeken**, kies je netwerk en vul het
   wachtwoord in. Zonder toetsenbord typ je met de toetsen eronder. Staat je
   netwerk er niet bij omdat de naam verborgen is, kies dan **Ander netwerk…**.

De lichttafel onthoudt het netwerk en verbindt voortaan vanzelf, ook na een
herstart of een update. **Vergeten** haalt een netwerk weer weg.

- **Het licht gaat nooit vanzelf via de wifi.** Art-Net-broadcast en sACN gaan
  altijd via een netwerkpoort, ook als daar de kabel uit is. Alleen als je bij
  **Uitgangen instellen…** zelf de wifi als netwerkkaart kiest, gaat het licht via
  de wifi. Dat raden we niet aan.
- **Internet gaat altijd via de wifi** zolang die verbonden is, ook als er aan de
  netwerkpoort een router hangt.
- De wifi en de netwerkpoort moeten elk een eigen netwerk hebben. Zitten ze in
  hetzelfde netwerk, dan staat er een waarschuwing.
- Het werkt met WPA2, WPA3 en open netwerken. Een netwerk met een gebruikersnaam
  (zoals op veel scholen) of met een inlogpagina in de browser werkt niet.

#### Welke wifi-stick?

Heeft de mini-pc zelf wifi van Intel, MediaTek of Realtek, dan werkt die
waarschijnlijk meteen. Anders steek je er een wifi-stick in. Zitten ze er allebei
in, dan gebruikt Beheer de stick.

Let op de chip in de stick; het merk zegt weinig. Deze chips zitten in het
Linux-systeem van Sterklicht OS. We hebben ze nog niet zelf getest.

| Chip | Bijvoorbeeld | |
| --- | --- | --- |
| MediaTek MT7921AU | Netgear A8000, TP-Link TXE50UH, Alfa AWUS036AXML | Wifi 6E, de beste keuze |
| MediaTek MT7612U | Alfa AWUS036ACM | Wifi 5, al jaren goed ondersteund |
| MediaTek MT7610U | Alfa AWUS036ACHM | Wifi 5, langzamer |

Koop liever geen stick met een Realtek-chip: veel daarvan werken niet of haperen.
Let op de TP-Link **TX50UH**: die lijkt op de TXE50UH, maar heeft een Realtek-chip.

### Bijwerken

Er staan twee kopieën van het hele systeem op de schijf (Linux én
Sterklicht). Een update komt op de kopie die niet draait.

1. Kies **Zoeken naar updates** en dan **Nu bijwerken** (internet nodig), of
   **Bijwerken vanaf USB-stick…**. Voor de stick download je bij de
   [release](https://github.com/Bonzo261/sterklicht/releases) het bestand dat op
   `.update` eindigt en zet je het in de hoofdmap.
2. Het licht blijft intussen gewoon aan. De update wordt gecontroleerd, op de
   schijf gezet en daarna nog eens teruggelezen.
3. Staat hij klaar, kies dan zelf een moment voor **Opnieuw opstarten…**.

Start de nieuwe versie niet goed, dan probeert de lichttafel het nog één keer en
start daarna vanzelf weer de vorige versie. Beheer › Programma meldt dat dan.
Dat kan bij elkaar een minuut of vijf duren, dus werk niet bij vlak voor een
voorstelling.
"Goed" betekent: Sterklicht antwoordt en blijft 20 seconden zonder herstart
draaien. Hangt de computer helemaal, zet hem dan uit en weer aan; ook dat telt
als poging.

Bevalt een nieuwe versie niet, kies dan **Terug naar vorige versie…**. Shows en
instellingen staan op een eigen deel van de schijf en blijven bij dit alles
staan. Let op: een show die je in een nieuwere versie hebt bewaard, kan
onderdelen bevatten die een oudere versie niet kent.

## Wat er (nog) niet in zit

- Een digitale handtekening op updates. De lichttafel controleert of een
  update heel is, niet wie hem gemaakt heeft. Gebruik dus alleen bestanden van
  de releasepagina.
- De bootloader (systemd-boot) gaat niet mee met een update, juist omdat beide
  systeemkopieën die delen.
- Meer schermen tegelijk. Nu toont de kiosk Sterklicht op het eerste scherm.
- Bluetooth.

## Hoe het werkt

| Onderdeel | Bestand in `os/` |
| --- | --- |
| Pakketten en instellingen | `mkosi.conf` |
| Schijfindeling (EFI, systeem A en B, data) | `mkosi.repart/`, `mkosi.extra/usr/lib/repart.d/` |
| Opstartlogo (Plymouth) | `mkosi.extra/usr/share/plymouth/themes/sterklicht/` |
| Kiosk (cage + Sterklicht) | `mkosi.extra/usr/lib/systemd/system/sterklicht.service`, `…/sterklicht-os/kiosk` |
| Bijwerken en teruggaan | `…/sterklicht-os/systeem`, `sterklicht-bijwerken*.service`, `sterklicht-terug.service` |
| Controle na een update | `…/sterklicht-os/gezond`, `sterklicht-gezond.service`, `initrd-pakket/` |
| Rechten (uitzetten, bijwerken, IP-adres, wifi) | `mkosi.extra/etc/polkit-1/rules.d/50-sterklicht.rules` |
| Netwerk | `mkosi.extra/etc/systemd/network/80-bedraad.network`, `…/sterklicht-os/netwerk`, `sterklicht-netwerk.service` |
| Wifi (wpa_supplicant) | `…/sterklicht-os/wifi`, `sterklicht-wifi*.service`, `mkosi.extra/etc/systemd/network/82-wifi.network` |
| Gebruiker en versie | `mkosi.postinst.chroot`, `VERSIE` |

Sterklicht draait als gebruiker `sterklicht`, zonder wachtwoord en zonder
shell. Sterklicht weet dat het op Sterklicht OS draait door
`/etc/sterklicht-os-release`. Dan toont Beheer **Uitzetten** in plaats van
**Sterklicht afsluiten**, de kaart met het IP-adres en de systeemupdates.

### Schijf en updates

| Partitie | Inhoud |
| --- | --- |
| `esp` (512 MB) | systemd-boot en per versie één opstartbestand (kernel) |
| systeem A en B (elk 2 GB) | squashfs, alleen-lezen; het label draagt de versie |
| `sterklicht-data` (de rest) | `/var`: shows, instellingen, back-ups, logboeken |

Een versie heet `<os>-<sterklicht>`, bijv. `2026.1-0.8.0`
(testbuild `0.8.0+412`: `2026.1-0.8.0.412`). Het opstartbestand
zoekt het systeem met hetzelfde label. Een nieuw opstartbestand krijgt `+2` in de
naam: systemd-boot telt dat bij elke start af en slaat een versie over als hij op
0 staat. Slaagt `sterklicht-gezond.service`, dan haalt systemd de teller weg.

Een `.update` is een tar-bestand met `inhoud` (versie en SHA-256-controlegetallen),
`systeem.efi` en `systeem.squashfs`.

Crasht de kiosk direct bij het starten (bijvoorbeeld in een virtuele pc
zonder 3D), dan start hij voortaan met softwaretekening. Dat is langzamer,
maar werkt altijd.

## Zelf bouwen

De CI bouwt het image bij elke versie-tag en zet het bij de release. Bij een
pull request staat het 7 dagen bij de CI-run (onderdeel "sterklicht-os").

Zelf bouwen kan op Ubuntu 24.04:

```sh
sudo apt-get install bubblewrap systemd-ukify systemd-boot systemd-boot-efi \
    reprepro cpio mtools dosfstools e2fsprogs squashfs-tools
git clone --depth 1 -b v25.3 https://github.com/systemd/mkosi /tmp/mkosi
cp Sterklicht_<versie>_amd64.deb os/pakketten/
sudo MKOSI=/tmp/mkosi/bin/mkosi os/bouwen.sh
```

Het image en het updatebestand staan dan in `os/uit/`. Proberen in een virtuele
pc (de schijf moet groter zijn dan het image):

```sh
cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/vars.fd
cp os/uit/*.img /tmp/schijf.img && truncate -s 16G /tmp/schijf.img
qemu-system-x86_64 -machine q35 -m 3072 -smp 4 -accel kvm \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=/tmp/vars.fd \
  -drive file=/tmp/schijf.img,format=raw,if=virtio \
  -device virtio-vga -nic user,model=virtio-net-pci
```

Verhoog `os/VERSIE` (jaar.volgnummer) als je iets aan het OS verandert.
