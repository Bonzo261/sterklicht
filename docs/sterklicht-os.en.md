# Sterklicht OS

This is the English version of the [Dutch page](sterklicht-os.md). Back to the
[README](../README.en.md).

Sterklicht OS turns an x86 mini PC into a lighting desk. The computer starts with
the Sterklicht logo and then goes straight into Sterklicht, full screen. There is
no desktop, no login screen and no other programs are running.

It is a stripped-down Ubuntu 24.04 LTS, built with
[mkosi](https://github.com/systemd/mkosi). Everything is in the `os/` folder.

## What you need

- An x86 mini PC (64-bit, UEFI) with at least 4 GB of memory and 16 GB of storage.
  An Intel or AMD chip with integrated graphics works best (see the
  [system requirements](../README.en.md#system-requirements)).
- A screen, preferably a touchscreen, otherwise a mouse as well.
- A USB stick of at least 8 GB to put the image on.
- A wired network for Art-Net/sACN. You can add Wi-Fi for internet (see
  [Internet via Wi-Fi](#internet-via-wi-fi)).

## Installing

1. Download `Sterklicht-OS_<version>_met_<sterklicht-version>_amd64.img.xz` from a
   [release](https://github.com/Bonzo261/sterklicht/releases) ("met" is Dutch for
   "with").
2. Use [balenaEtcher](https://etcher.balena.io) or [Rufus](https://rufus.ie)
   ("DD image" mode) to write it to a USB stick, or directly to the mini PC's SSD
   if you can put that in a USB enclosure. You don't need to unpack it.
3. Start the mini PC from the stick or SSD. Choose the right device in the
   computer's boot menu (often F7, F11 or F12). Turn "Secure Boot" off in the BIOS.
4. On the first start, the system prepares the rest of the disk (a second copy of
   the system and space for your shows). Sterklicht then appears.

Everything also works when running from the stick. For permanent use the internal
SSD is better: write the image to that disk (step 2). Remove the stick
afterwards: if Sterklicht OS is on both, the computer may mix them up.

## Use

The names below are those of the English version. If the desk is still in Dutch,
switch it under **Beheer › Programma** (Settings › Program), or on the welcome
screen.

- **Switching off:** Settings › Program › **Switch off…**. The show is saved and
  the computer turns off. The power button of the mini PC also shuts it down
  properly.
- **Rebooting:** Settings › Program › **Reboot…**.
- **Power cut:** shows and settings are written to the disk as soon as they are
  saved. A power cut therefore costs you the last change at most.
- **IP address:** Settings › Network › **IP address of this desk**. See below.
- **Wi-Fi:** Settings › Network › **Internet via Wi-Fi**. See below.
- **Updating:** Settings › Program. See below.

### Setting the IP address

For each network port you choose **Automatic** or **Fixed address**.

- **Automatic:** the address comes from the router (DHCP). Without a router, the
  port gets an address in 169.254.x.x.
- **Fixed address:** enter the IP address and the subnet mask (`255.0.0.0`, or the
  number of bits: `8`). The mask is already filled in; change it if needed. Router and DNS can stay empty; they are only needed for
  internet. On a touchscreen, use the number keys below the fields.

A change takes effect immediately. If the DMX output was on the old address of
that port, it moves along automatically. A fixed address also stays in place if
the cable is unplugged or the switch is turned on later, and is kept after an
update. If the desk has two ports, give each port its own network, e.g.
`2.0.0.1` / `255.0.0.0` for the nodes and automatic for internet.

You can only set this on the desk itself, not from a tablet.

### Internet via Wi-Fi

With Wi-Fi the desk has internet for updates and the fixture library, while the
network of your nodes stays closed:

1. Give the network port a fixed address, e.g. `2.0.0.1` / `255.0.0.0`, and leave
   Router and DNS empty.
2. Under **Internet via Wi-Fi**, press **Search**, choose your network and enter
   the password. Without a keyboard, use the keys below the field. If your network
   is not listed because its name is hidden, choose **Other network…**.

The desk remembers the network and connects by itself from then on, also after a
reboot or an update. **Forget** removes a network again.

- **The light never uses Wi-Fi by itself.** Art-Net broadcast and sACN always go
  through a network port, even if its cable is unplugged. Only if you choose the
  Wi-Fi as the network card under **Set up outputs…** does the light use it. We
  don't recommend that.
- **Internet always uses the Wi-Fi** while it is connected, even if there is a
  router on the network port.
- The Wi-Fi and the network port each need their own network. If they are on the
  same network, a warning appears.
- It works with WPA2, WPA3 and open networks. A network with a user name (as in
  many schools) or a login page in the browser does not work.

#### Which Wi-Fi stick?

If the mini PC has built-in Wi-Fi from Intel, MediaTek or Realtek, it will
probably work straight away. Otherwise, plug in a Wi-Fi stick. If there are both,
Settings uses the stick.

Look at the chip inside the stick; the brand says little. The Linux system in
Sterklicht OS supports these chips. We have not tested them ourselves yet.

| Chip | For example | |
| --- | --- | --- |
| MediaTek MT7921AU | Netgear A8000, TP-Link TXE50UH, Alfa AWUS036AXML | Wi-Fi 6E, the best choice |
| MediaTek MT7612U | Alfa AWUS036ACM | Wi-Fi 5, well supported for years |
| MediaTek MT7610U | Alfa AWUS036ACHM | Wi-Fi 5, slower |

Avoid sticks with a Realtek chip: many of them don't work or stutter. Watch out
for the TP-Link **TX50UH**: it looks like the TXE50UH but has a Realtek chip.

### Updating

There are two copies of the whole system on the disk (both Linux and Sterklicht).
An update goes to the copy that is not running.

1. Choose **Check for updates** and then **Update now** (needs internet), or
   **Update from USB stick…**. For the stick, download the file ending in
   `.update` from the [release](https://github.com/Bonzo261/sterklicht/releases)
   and put it in the top-level folder.
2. The light simply stays on in the meantime. The update is checked, written to
   the disk and then read back once more.
3. When it is ready, choose your own moment for **Reboot…**.

If the new version does not start properly, the desk tries once more and then
goes back to the previous version by itself. Settings › Program will tell you so.
This can take about five minutes in total, so don't update just before a
performance.
"Properly" means that Sterklicht responds and keeps running for 20 seconds without
restarting. If the computer freezes completely, turn it off and on again; that
counts as an attempt too.

If you don't like a new version, choose **Back to previous version…**. Shows and
settings are on their own part of the disk and are kept throughout. Note that a
show saved in a newer version may contain things an older version does not know.

## What is not included (yet)

- A digital signature on updates. The desk checks whether an update is intact, not
  who made it. So only use files from the releases page.
- The boot loader (systemd-boot) is not updated along with the rest, precisely
  because both copies of the system share it.
- Several screens at once. For now, the kiosk shows Sterklicht on the first screen.
- Bluetooth.

## How it works

| Part | File in `os/` |
| --- | --- |
| Packages and settings | `mkosi.conf` |
| Disk layout (EFI, system A and B, data) | `mkosi.repart/`, `mkosi.extra/usr/lib/repart.d/` |
| Boot logo (Plymouth) | `mkosi.extra/usr/share/plymouth/themes/sterklicht/` |
| Kiosk (cage + Sterklicht) | `mkosi.extra/usr/lib/systemd/system/sterklicht.service`, `…/sterklicht-os/kiosk` |
| Updating and going back | `…/sterklicht-os/systeem`, `sterklicht-bijwerken*.service`, `sterklicht-terug.service` |
| Check after an update | `…/sterklicht-os/gezond`, `sterklicht-gezond.service`, `initrd-pakket/` |
| Permissions (switching off, updating, IP address, Wi-Fi) | `mkosi.extra/etc/polkit-1/rules.d/50-sterklicht.rules` |
| Network | `mkosi.extra/etc/systemd/network/80-bedraad.network`, `…/sterklicht-os/netwerk`, `sterklicht-netwerk.service` |
| Wi-Fi (wpa_supplicant) | `…/sterklicht-os/wifi`, `sterklicht-wifi*.service`, `mkosi.extra/etc/systemd/network/82-wifi.network` |
| User and version | `mkosi.postinst.chroot`, `VERSIE` |

Sterklicht runs as the user `sterklicht`, without a password and without a shell.
It knows that it is running on Sterklicht OS from `/etc/sterklicht-os-release`.
Settings then shows **Switch off** instead of **Quit Sterklicht**, the card with
the IP address, and the system updates.

### Disk and updates

| Partition | Contents |
| --- | --- |
| `esp` (512 MB) | systemd-boot and one boot file (kernel) per version |
| system A and B (2 GB each) | squashfs, read-only; the label holds the version |
| `sterklicht-data` (the rest) | `/var`: shows, settings, backups, logs |

A version is called `<os>-<sterklicht>`, e.g. `2026.1-0.8.0`
(test build `0.8.0+412`: `2026.1-0.8.0.412`). The boot file looks for the system
with the same label. A new boot file gets `+2` in its name: systemd-boot counts
that down at every start and skips a version once it reaches 0. If
`sterklicht-gezond.service` succeeds, systemd removes the counter.

An `.update` is a tar file with `inhoud` (version and SHA-256 checksums),
`systeem.efi` and `systeem.squashfs`.

If the kiosk crashes right at the start (for example in a virtual machine without
3D), it uses software rendering from then on. That is slower, but always works.

## Building it yourself

The CI builds the image for every version tag and adds it to the release. For a
pull request it is available with the CI run for 7 days (artifact
"sterklicht-os").

You can build it yourself on Ubuntu 24.04:

```sh
sudo apt-get install bubblewrap systemd-ukify systemd-boot systemd-boot-efi \
    reprepro cpio mtools dosfstools e2fsprogs squashfs-tools
git clone --depth 1 -b v25.3 https://github.com/systemd/mkosi /tmp/mkosi
cp Sterklicht_<version>_amd64.deb os/pakketten/
sudo MKOSI=/tmp/mkosi/bin/mkosi os/bouwen.sh
```

The image and the update file are then in `os/uit/`. To try it in a virtual
machine (the disk must be larger than the image):

```sh
cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/vars.fd
cp os/uit/*.img /tmp/schijf.img && truncate -s 16G /tmp/schijf.img
qemu-system-x86_64 -machine q35 -m 3072 -smp 4 -accel kvm \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=/tmp/vars.fd \
  -drive file=/tmp/schijf.img,format=raw,if=virtio \
  -device virtio-vga -nic user,model=virtio-net-pci
```

Increase `os/VERSIE` (year.sequence number) whenever you change something in the OS.
