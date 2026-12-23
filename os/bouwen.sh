#!/bin/sh
# Bouwt Sterklicht OS: een image voor de eerste installatie en een
# updatebestand. Zet eerst het Sterklicht-pakket (.deb) in os/pakketten/.
# Gebruik (als root): os/bouwen.sh [sterklicht-versie]
set -eu
cd "$(dirname "$0")"
OS=$(cat VERSIE)
SW=${1:-$(for d in pakketten/*.deb; do
    [ "$(dpkg-deb -f "$d" Package)" != sterklicht ] || dpkg-deb -f "$d" Version
done | tail -n1)}
[ -n "$SW" ] || { echo "Geen Sterklicht-pakket in os/pakketten/" >&2; exit 1; }
# Testbuild 0.7.2+412 heet hier 0.7.2.412: systemd-boot leest een + in de
# bestandsnaam als het aantal startpogingen.
V="$OS-$(echo "$SW" | tr + .)"
NAAM="Sterklicht-OS_${OS}_met_${SW}_amd64"

dpkg-deb --root-owner-group -b initrd-pakket pakketten/sterklicht-os-initrd_1_all.deb
"${MKOSI:-mkosi}" --force --image-version="$V" build

# Updatebestand: een tar met een inhoudsopgave, het opstartbestand en het systeem.
B=uit/bundel
rm -rf "$B"
mkdir -p "$B"
ln "uit/sterklicht-os_$V.efi" "$B/systeem.efi"
ln "uit/sterklicht-os_$V.root.raw" "$B/systeem.squashfs"
# De partitie is 2 GB; alleen het gebruikte deel meesturen.
GROOTTE=$(unsquashfs -s "$B/systeem.squashfs" | sed -n 's/^Filesystem size \([0-9]*\) bytes.*/\1/p')
GROOTTE=$(((GROOTTE + 4095) / 4096 * 4096))
truncate -s "$GROOTTE" "$B/systeem.squashfs"
cat >"$B/inhoud" <<EOT
versie=$V
root_grootte=$GROOTTE
root_sha256=$(sha256sum "$B/systeem.squashfs" | cut -d' ' -f1)
efi_sha256=$(sha256sum "$B/systeem.efi" | cut -d' ' -f1)
EOT
tar --owner=0 --group=0 -C "$B" -cf "uit/$NAAM.update" inhoud systeem.efi systeem.squashfs
rm -rf "$B"
mv "uit/sterklicht-os_$V.raw" "uit/$NAAM.img"
ls -la uit
