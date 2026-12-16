# Sterklicht OS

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
- Een USB-stick van minstens 4 GB om het image op te zetten.
- Bedraad netwerk voor Art-Net/sACN en tablets. Wifi zit er niet in.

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
4. Bij de eerste start groeit het systeem mee tot de hele schijf. Daarna
   verschijnt Sterklicht.

Draait hij vanaf de stick, dan werkt alles ook. Voor vast gebruik is de
interne SSD beter: zet het image dan op die schijf (stap 2).

## Gebruik

- **Uitzetten:** Beheer › Programma › **Uitzetten…**. De show wordt bewaard en
  de computer gaat uit. Ook de aan-uitknop van de mini-pc zet hem netjes uit.
- **Opnieuw opstarten:** Beheer › Programma › **Opnieuw opstarten…**.
- **Stroom eraf:** shows en instellingen worden bij het opslaan direct naar de
  schijf geschreven. Stroom eraf kost daardoor hooguit de laatste wijziging.
- **Bijwerken:** Beheer › Programma › **Zoeken naar updates**. Een nieuwe
  versie van Sterklicht wordt gedownload en geïnstalleerd. Sterklicht start
  daarna vanzelf opnieuw. Hiervoor is internet nodig.
- **Netwerk:** de netwerkpoort krijgt een adres via DHCP als er een router is.
  Zonder router krijgt hij een adres in 169.254.x.x.

## Wat er (nog) niet in zit

- Het OS zelf (Linux-kern, bibliotheken) wordt niet bijgewerkt via de knop.
  Daarvoor zet je een nieuw image op de schijf. Exporteer je shows dan eerst.
  Later komt hier een A/B-update voor (zie het plan).
- Een vast IP-adres instellen vanuit Beheer.
- Meer schermen tegelijk. Nu toont de kiosk Sterklicht op het eerste scherm.
- Wifi en Bluetooth.

## Hoe het werkt

| Onderdeel | Bestand in `os/` |
| --- | --- |
| Pakketten en instellingen | `mkosi.conf` |
| Schijfindeling (EFI + systeem, groeit mee) | `mkosi.repart/`, `mkosi.extra/usr/lib/repart.d/` |
| Opstartlogo (Plymouth) | `mkosi.extra/usr/share/plymouth/themes/sterklicht/` |
| Kiosk (cage + Sterklicht) | `mkosi.extra/usr/lib/systemd/system/sterklicht.service`, `…/sterklicht-os/kiosk` |
| Bijwerken | `…/sterklicht-bijwerken.service`, `…/sterklicht-os/bijwerken` |
| Rechten (uitzetten, bijwerken) | `mkosi.extra/etc/polkit-1/rules.d/50-sterklicht.rules` |
| Netwerk | `mkosi.extra/etc/systemd/network/80-bedraad.network` |
| Gebruiker en versie | `mkosi.postinst.chroot`, `VERSIE` |

Sterklicht draait als gebruiker `sterklicht`, zonder wachtwoord en zonder
shell. Sterklicht weet dat het op Sterklicht OS draait door
`/etc/sterklicht-os-release`. Dan toont Beheer **Uitzetten** in plaats van
**Sterklicht afsluiten**, en installeert de Updates-knop het .deb-pakket.

Crasht de kiosk direct bij het starten (bijvoorbeeld in een virtuele pc
zonder 3D), dan start hij voortaan met softwaretekening. Dat is langzamer,
maar werkt altijd.

## Zelf bouwen

De CI bouwt het image bij elke versie-tag en zet het bij de release. Bij een
pull request staat het 7 dagen bij de CI-run (onderdeel "sterklicht-os").

Zelf bouwen kan op Ubuntu 24.04:

```sh
sudo apt-get install bubblewrap systemd-ukify systemd-boot systemd-boot-efi \
    reprepro cpio mtools dosfstools e2fsprogs
git clone --depth 1 -b v25.3 https://github.com/systemd/mkosi /tmp/mkosi
cp Sterklicht_<versie>_amd64.deb os/pakketten/
sudo /tmp/mkosi/bin/mkosi -C os --image-version="$(cat os/VERSIE)" build
```

Het image staat dan in `os/uit/`. Proberen in een virtuele pc:

```sh
cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/vars.fd
qemu-system-x86_64 -machine q35 -m 3072 -smp 4 -accel kvm \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=/tmp/vars.fd \
  -drive file=os/uit/sterklicht-os_2026.1.raw,format=raw,if=virtio \
  -device virtio-vga -nic user,model=virtio-net-pci
```

Verhoog `os/VERSIE` (jaar.volgnummer) als je iets aan het OS verandert.
