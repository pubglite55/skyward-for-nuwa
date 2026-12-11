![Skyward Recovery](assets/hero.jpg)

# Skyward for nuwa

English | [简体中文](README.zh-CN.md)

Skyward is a recovery written in Rust, from scratch.

> This repository carries Skyward to the **Xiaomi 13 Pro** (`nuwa`), on top of
> upstream [kirklin/skyward](https://github.com/kirklin/skyward) 0.5.2. The port
> and its upkeep are by **[xiuxiu391](https://github.com/xiuxiu391)**. Every other
> phone is upstream's; a release here is made from a tag named `nuwa-v*` and holds
> this phone's image alone.

<p align="center">
  <img src="docs/images/nuwa-home.png" width="30%" alt="Home, on the phone">
  <img src="docs/images/nuwa-settings-security.png" width="30%" alt="Settings, its security section">
</p>

These two are this phone's own screen, captured from the recovery as it ran on it:
WLAN joined without being asked after a restart, and the switch that keeps the
screen lock. The feature pictures further down are the project's own slides.

## What this port adds

### The screen lock is kept

**Settings → 安全 → 记住锁屏密码.** With it on, the screen lock that opens the
users' own files is kept at `/metadata/skyward/credential`, owned by root at mode
`0600`, written as a new file and renamed into place. The next start tries it
before the page asks for anything: the data partition opens, and nothing is asked.
A lock the phone no longer accepts is thrown away at once and the page asks for it
again, saying what was kept is of no use. It is off unless turned on, and turning
it off deletes what was kept.

### WLAN comes up and joins by itself

Two switches on the WLAN page. **自动连接** turns the radio on at boot and joins
the network the phone last used. **记住密码** keeps the password of a network it
joined, so the join happens without the keyboard; one the access point refuses is
deleted at once, and leaving a network by hand is remembered as such — it is not
joined again behind the user's back at the next start.

### Memory in place of internal storage

A partition emptied by a factory reset, one no system has built yet, or one that
will not open leaves nowhere to put a package. The recovery shows a piece of the
phone's memory at `/sdcard` — three quarters of what is free, never less than
8 GB, a ceiling rather than an asking — with `Download` and
`Pictures/Screenshots` made in it. Internal storage is writable again, so the
wireless transfer, MTP and the file manager can bring a package in, and it can be
flashed. A restart empties it, and the page says so. A phone whose data is fine
never sees it.

### The rest of the port's own

- **Wireless transfer**: a browser on the same network opens `http://<phone>:8080/`
  to list, download and drop files onto the phone. A code on the download page
  (8081) takes an address typed on another phone, and `link.txt` takes one a
  computer left.
- **The key programs come from the phone's own partitions**: `/vendor`, `/odm`,
  `/system_ext` and `/system/etc/init/*.rc` say which programs the key service is
  made of, and the recovery starts them as init would; what the configuration says
  of the same kind gives way. Another system version, or a ported ROM, still lines
  up.
- **Keys across builds**: the build the keys are measured against is read from the
  installed system's own properties and spoken for, so data written by a newer
  system than the recovery was built under still opens.
- **The touchscreen is woken with the panel**: the panel is put to sleep and woken
  with a black frame, so the touch layer that follows it answers again after the
  recovery service restarts.
- **A partition in use is taken off the tree** instead of stopping an install, and
  the log says `came off the tree at once`.

## What has been seen on this phone

| | State |
| --- | --- |
| Booting, the interface, touch, volume keys, screenshots | verified |
| Opening the data partition, with keys made by Android 17 | verified |
| Key programs started from the partitions' own descriptions | verified (qseecomd / ssgtzd / keymint / hwservicemanager / gatekeeper / boot) |
| adb, fastbootd, MTP | verified |
| WLAN on at boot, joining the network kept, without the keyboard | verified: `joining 902-5G with the password kept`, then `the network on wlan0 reaches the internet` |
| The screen lock kept | the switch, and what it writes at `/metadata/skyward/credential` at mode `0600`, verified; what follows the unlock was not seen on this phone, as its userdata does not mount (see below) |
| Memory in place of internal storage | verified: `tmpfs 8.0G /sdcard`, and `adb push` into `Download/` |
| Installing, backup and restore, dual boot, online updates | inherited from upstream, not exercised on this phone |

This phone's userdata partition is not a filesystem that mounts at the moment —
`F2FS-fs (dm-8): Magic Mismatch` from the kernel, `Structure needs cleaning` from
the mount — so the files behind a screen lock cannot be read on it whatever the
recovery does. The decryption around it is fine: the key service starts, the
hardware-wrapped key is taken, and the partition opens. What follows a kept screen
lock is therefore covered by the tests that drive the page, not by this phone;
`/system/bin/fsck.f2fs` is on the phone for when the partition is to be repaired.

## Features

### Dual boot

![One phone holds two systems](slides/en/out/01-dual-boot.png)

![A switch rewrites only two partitions](slides/en/out/02-dual-boot-partitions.png)

How a second system is packaged and started is in
[How dual boot works](#how-dual-boot-works).

### Decryption

![Decrypt data with the screen lock](slides/en/out/03-decrypt.png)

### Installing

![Four kinds of packages from three places](slides/en/out/04-install.png)

Install scripts get `7za` and `zstd`, which ROMs with a super image compressed by
zstd use to flash it, and an `unzip` whose `-p` streams the image as it reads it.
They also get `avbctl` and `resetprop`, to turn off verified boot's checks and to
read and set properties.

A partition image is told by what it holds. Images of boot, init_boot,
vendor_boot, recovery, dtbo, vbmeta and of a whole super each go to their own
partition. One that holds an erofs, ext4 or f2fs filesystem goes to any logical
partition the running slot has in super, which is first made as large as the
image, as fastbootd makes it. An image that tells nothing of itself goes to the
partition its file is named after, as `modem.img` goes to modem, where the phone
has that partition in both slots or as a logical one in super. An image in the
sparse format is expanded as it is written. While a system update waits to be
merged, super and the logical partitions in it are not flashed.

### Online updates

![Update the system and Skyward online](slides/en/out/05-updates.png)

### Backup and restore

![Back up the system, apps, photos and IMEI](slides/en/out/06-backup.png)

### File manager

![Manage the phone's files in Skyward](slides/en/out/07-files.png)

### Terminal

![Run a root shell right on the phone](slides/en/out/08-terminal.png)

### Connecting a computer

![Move files and flash partitions over USB](slides/en/out/09-computer.png)

### Wiping data

![Every choice says what it wipes](slides/en/out/10-wipe.png)

### Replacing the stock recovery

![Skyward does what the system asks](slides/en/out/11-requests.png)

### Search

![Type a few letters to find a feature](slides/en/out/12-search.png)

### Advanced

![When something breaks, fix it here first](slides/en/out/13-tools.png)

### About phone

![Check battery health and charge cycles](slides/en/out/14-specs.png)

### Other features

- Reboot to system, recovery, fastboot, bootloader or EDL, and switch slots
- Light and dark themes
- 15 languages: 简体中文, 繁體中文, English, Türkçe, Русский, Українська, Español,
  Português (Brasil), Bahasa Indonesia, Tiếng Việt, Deutsch, Français, Italiano,
  Polski and 日本語. Skyward starts in the system's language where it speaks it,
  and in English otherwise

### Without a system

![Skyward starts even without a system](slides/en/out/15-no-system.png)

## Supported devices

| Device | Codename | Tested system version |
| --- | --- | --- |
| Xiaomi 13 Pro | `nuwa` | OS4.0.29.0.XEOCNXM (Android 17); the image is built on the stock recovery of OS3.0.312.0.WMBCNXM |
| Xiaomi 17 Ultra | `nezha` | OS4.0.4.0.XPACNXM (Android 17) |
| Xiaomi 13 Ultra | `ishtar` | OS3.0.308.0.WMACNXM (Android 16) |
| REDMI K60 Pro | `socrates` | OS4.0.0.24.XMKCNXM (Android 17) |
| Xiaomi 15 Pro | `haotian` | OS3.0.309.0.WOBCNXM (Android 16) |

The other phones are built by upstream and are listed in
[its README](https://github.com/kirklin/skyward#supported-devices). The images for
those that upstream has not tried on the phone are in
[upstream's 🚧 table](https://github.com/kirklin/skyward#-under-construction).

## Installing Skyward

Skyward needs an unlocked bootloader. Download the zip from
[Releases](https://github.com/pubglite55/skyward-for-nuwa/releases) — each is
named after the phone and the stock build the recovery is made on, such as
`skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM` — check it against `SHA256SUMS.txt`,
unzip it, and flash the image inside to the recovery partition of **both** slots,
with the phone in fastboot mode:

```sh
unzip skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.zip
fastboot flash recovery_a skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.img
fastboot flash recovery_b skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.img
fastboot reboot recovery
```

Both slots, because a system update switches slots and a stock one rewrites the
recovery partition it starts from.

Afterwards Skyward updates itself over Wi-Fi from its newest release, on the
Skyward update page in Settings; a newer image, unzipped, also installs from its own
Install page. With **Flash Skyward again** on, a system update or zip that writes
over the recovery partitions gets Skyward back in them.

Nothing of the system is touched by flashing recovery, and OTA updates go on
working; flashing the stock recovery back is all it takes to return to it.

adb in Skyward is a root shell that needs no authorization on the phone: anyone
with the phone and a cable can reach its storage while it is in recovery.

## When something goes wrong

**The data partition stays closed.** The key was made by a build of a later
generation than the secure world will renew; the log says `generation N`. The
recovery reads the build the installed system reports and speaks for it, so this
is a sign the system's own properties do not match the data in the partition — as
after flashing a system without wiping data.

**The partition is empty and nothing opens.** The recovery shows memory as
internal storage; install a system first. Once it starts, the system builds data
itself.

**Formatting data stops half-way.** That is by design here: it empties the
partition, throws the old key away and makes the filesystem, and leaves the key to
the system that starts next, because this phone's secure world does not survive
being asked for one from the recovery. Flash a system, start it, and data is built.

**It asks for a password.** The users' own files are behind their screen lock; the
password is the one the phone boots with. The partition itself opens without it,
unless 记住锁屏密码 is on and what was kept is still good.

**Skyward is gone after a system update.** Turn on **Flash Skyward again** in
Settings, or flash the image again to both slots; a stock OTA rewrites the
recovery partition it starts from.

**Nothing boots, but the phone is fine.** Hold power and volume up for recovery,
or power and volume down for fastboot. With no system in super, Skyward still
starts with its screen, keys, adb and fastbootd — enough to install one.

**A package stops because a partition is in use.** It no longer does: the
partitions the recovery's own key, touch and WLAN programs hold are taken off the
tree before the write, and the log says `came off the tree at once`.

## How dual boot works

Skyward installs a second system beside the one in the phone's own partitions,
whether that is HyperOS or a custom ROM, and switches between them from **Dual boot**
on its home page. The second system's root is a file in the data partition that the
filesystem may neither move nor delete, read and written through the partition
itself; the boot images of both systems are kept in another such file. A switch
writes only the boot and init_boot partitions of the slot that starts next, and
keeps each step on /metadata first, so a switch cut off by a loss of power is
finished when Skyward next starts. vendor_boot, dtbo, recovery, vbmeta, the firmware
and super stay as they are, and the second system starts with the installed
system's vendor_boot and dtbo.

Before anything else writes the boot partitions, Skyward puts the installed system's
boot images back: an install, a slot switch, fastboot, a factory reset, and a backup
or restore of the boot partitions. The second system waits while a system update is
still to be merged, and backups of the data partition leave it out.

A second system installs from a zip on the Install page, as any other package does:

| File | What it holds |
| --- | --- |
| `system.toml` | `id`, `name`, `version` and `filesystem`; `init`, the program the root starts with, `/sbin/init` unless given; `minimum`, the least room the root takes, in bytes |
| `boot.img` | The kernel the bootloader starts |
| `rootfs.img` | The root filesystem's image, of the `filesystem` named |
| `init_boot.img` | Only for a system with a first ramdisk of its own |

A system without an init_boot image of its own starts from one Skyward makes. Its
program loads the installed system's first-stage kernel modules the way that
system's first stage loads them, with their soft dependencies and the settings the
kernel command line gives them, finds the root in the data partition, mounts it and
starts `init` there. If anything stops it, it brings Skyward up, as a failed start
of the installed system ends in the recovery: it leaves the reason in misc, unpacks
the ramdisk of the slot's recovery partition over its own, as the kernel unpacks it
when the bootloader starts the recovery, and hands over to Skyward's first program,
so Skyward comes up however the bootloader treats a restart. Skyward shows why, and
the second system still starts next until the user switches on Dual boot. A start
that stops moving restarts into the recovery instead, and a phone restarted before
the hand-over finds the same request in misc at its next start, which brings
Skyward up before anything else. Where Skyward comes up neither way, the phone stays
where it stopped, and never starts the same again and again. A system with a first
ramdisk of its own finds Skyward's program at `/skyward/map`, which lays the root
out as a block device and prints its node. Each switch to the second system writes
its init_boot image with the program of the Skyward that switches, so an updated
Skyward starts it with the new program.

A running system switches by writing `boot-recovery` with
`--switch_system=installed`, or `--switch_system=` and the second system's `id`, to
misc, and restarting into recovery. Where the bootloader starts the slot again, as
the 13 Ultra's can with a USB cable in, Skyward's program finds the request in misc
at the next start and brings Skyward up before anything else.

## Building

Skyward builds with the version of Rust that `rust-toolchain.toml` names, with its
`aarch64-linux-android` target, the Android NDK r29 and
[cargo-ndk](https://github.com/bbqsrc/cargo-ndk). The recovery service is built for
the phone, and the packer for the computer:

```sh
cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
cargo build --release -p skyward-pack
```

The second system's first program runs before any library is there to load, so it
is built as a static program:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo ndk -t arm64-v8a --platform 30 build --release -p skyward-system-init --target-dir target/system-init
```

The packer takes the stock recovery partition out of the build's full update
package on Xiaomi's server, reading only the part of the package the partition is
in, and checks its SHA-256 against the device file:

```sh
target/release/skyward-pack stock --config devices/nuwa.toml --out target/stock/nuwa/recovery.img
```

Then it builds the image on top of it:

```sh
target/release/skyward-pack recovery \
  --stock target/stock/nuwa/recovery.img \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/nuwa.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --out target/skyward-nuwa.img
```

Tests and lints run on the computer; what runs only on the phone is linted for it:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo ndk -t arm64-v8a --platform 30 clippy --workspace --all-targets -- -D warnings
```

The tests whose names start with `on_the_phone` make filesystems, mount them and
set encryption keys, which only a phone does. With a phone in Skyward attached over
adb, its data partition open, `cargo ndk` pushes each test program to the phone and
runs it there, one test at a time:

```sh
cargo ndk -t arm64-v8a --platform 30 test -p skyward -p skyward-block -p skyward-files -p skyward-install -p skyward-mtp -p skyward-vab on_the_phone -- --test-threads=1
```

`skyward-preview` draws the pages on the computer, as PNG files, without a phone:
each page whole, as a long screenshot shows it, in the states it can be in, and the
screen at moments of touches and motion. `--lang` picks the language by a locale
such as `en` or `zh-TW`:

```sh
cargo run --release -p skyward-preview -- target/preview --lang en
```

### Releasing

A tag named `nuwa-v…` on this repository's `main` builds the nuwa image alone and
publishes it, in `.github/workflows/release-nuwa.yml`; the build is the version the
tag names, so Skyward's own update check compares like with like:

```sh
git tag nuwa-v2.1
git push fork nuwa-v2.1
```

### Translations

Each language's texts are one file in `crates/skyward-ui/locales`, named by its
locale: `tr.toml`, `pt-BR.toml`. `en.toml` is the reference, with a comment on
where each text shows. The build reads every file and stops on a text that is
missing, or that names a value in braces the English text does not.

To correct a translation, change its text in the language's file. To check how it
looks, draw the pages in that language with `skyward-preview --lang`. With each
page, it says which texts did not fit their place: `cut short in` for a text that
ends in an ellipsis, `set at 80% in` for a label set smaller to fit its key, button
or slider, `past the edge in` for a text that runs off the screen, and `overlap in`
for two texts that run into each other.

## License

[GPL-3.0-or-later](LICENSE)

Skyward is Copyright (C) 2026 Kirk Lin. The port to the Xiaomi 13 Pro (`nuwa`) and
its upkeep are by [xiuxiu391](https://github.com/xiuxiu391), 2026, under the same
licence.
