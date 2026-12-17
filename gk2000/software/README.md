# GameKid 2000 software

Arch Linux kiosk on the Beelink mini-PC: greetd logs `gamekid` straight into gamescope, which runs
ES-DE with the boot splash kept on screen until ES-DE's game list is drawn. Retro games run in
RetroArch, the Humongous games in ScummVM, and a few Steam games through a hidden Steam client.

## Layout

| Path | What |
|---|---|
| `rootfs/` | Every file the GameKid has that differs from a stock Arch install, at its place on disk |
| `deploy` | Installs all of this onto the GameKid; `deploy --check gk2000` lists what differs |
| `packages.txt` | Explicitly installed packages; `repo` ones come from AURCache |
| `plymouth/gamekid/` | Boot splash theme; its `splash.png` also covers ES-DE's start |
| `splash-overlay/` | Shows the splash over gamescope until ES-DE has drawn (`gamekid-splash-cover`) |
| `lockscreen/` | The lock screen and play-time warnings, drawn over the game for `gamekid-timekeeper` |
| `hide-content-type/` | Keeps gamescope from setting the HDMI content type, which would blank the screen |
| `scummvm/` | ScummVM package patched to save on quit and on request (lock), so that the Humongous games resume where they were left |
| `splash.py` | Generates the splash image |
| `dump_windows.sh` | Backup of the original Windows install, made before wiping it |

The scripts in `rootfs/usr/local/bin` each start with what they do. The main ones:

- `gamekid-pad`: presents the PinSim's encoder as an Xbox 360 pad with the GameKid's button layout.
  Holding Select + Start for 2 s runs `gamekid-quit-game`, which closes whatever game is running.
- `gamekid-link-roms`: builds ES-DE's game list from `/etc/gamekid/games.conf`.
- `gamekid-timekeeper`: play time limits per player (`/etc/gamekid/players.toml`, from
  `players.example.toml`; the real copy, with the names, stays out of git). A player's NFC
  cartridge unlocks the console; their caps, or taking the cartridge out, lock it again: the game is
  saved where possible, frozen, and kept for the next player. Not enabled until the reader is in;
  `gamekid-timekeeper send insert NAME` / `send remove` stand in for the reader when testing.
- `gamekid-game-run`: ES-DE starts every game through it, in a scope the timekeeper can freeze.
- `gamekid-scummvm-run`: starts a ScummVM game from its quit save, if there is one. Deleting
  `~/saves/scummvm/<target>.s00` starts the game from the beginning.
- `gamekid-rw COMMAND`: runs a command with the system partition writable (see below).

## Read-only system

The power cable can be pulled at any time, so `/` is mounted read-only. Only `/home` (saves,
settings, Steam) and `/var` (logs, Wi-Fi networks, timers, package cache) are written in normal
use, on btrfs, which survives a cut mid-write. The package database lives in `/usr/lib/pacman`
(`/var/lib/pacman` links to it), so that snapshots and rollbacks keep it in step with the system.
`/efi` is only mounted while something reads or writes it.

Logs: the journal is kept in RAM only and sent to VictoriaLogs on the NAS by
`systemd-journal-upload`, which catches up after network outages.

System changes go through `gamekid-rw`, e.g. `gamekid-rw pacman -Syu`; the deploy scripts use it.
pacman refuses to run without it.

## Changing things

Edit the files here, then `./deploy gk2000` (from freyja, `DEPLOY_BUILD_DIR` can point the build at
scratch space). It copies what changed, applies it (systemd, udev,
`gamekid-pad`, boot image) and says what still needs a reboot. When something was changed on the
GameKid itself (for example a setting in an emulator's menu), `./deploy --check gk2000` shows it:
copy the file back here, or the next deploy reverts it.

Adding a game: add a line to `rootfs/etc/gamekid/games.conf`, deploy, then run `gamekid-link-roms`
on the GameKid (it restarts ES-DE).

## Kernel updates

The GameKid runs `linux-gamekid` (https://github.com/gyscos/linux-gamekid), Arch's kernel with an
Intel graphics driver patch: no screen blackout when the driver takes over at boot. AURCache builds
it from that repository (on freyja, the only worker that takes it) and publishes it in `[repo]`, so
`gamekid-update` installs it like any other package. To follow a new Arch kernel, run `./update` in
a checkout of that repository: it regenerates the PKGBUILD for the release in Arch's `[core]` and
pushes it, and AURCache builds it. Until then, the GameKid stays on the previous kernel. The matching
`linux-gamekid-headers` is built too, but not installed: install it only to build DKMS modules.

The boot files on the ESP are named after it (`vmlinuz-linux-gamekid`,
`initramfs-linux-gamekid.img`, for the Limine recovery menu; the firmware boots
`EFI/Linux/gamekid.efi`), and so are the "Current system" entries of `/efi/limine.conf` (which is
not in this repository).

`scummvm` is held back in `IgnorePkg` too: `scummvm/deploy` builds and installs the patched package.

## Power limit (12 V units on 3 A battery banks)

A unit built with the 12 V barrel jack (`build-b-bom.md`, "Power input options") gets only 36 W from a 3 A bank,
and the N100's default limits (20 W sustained, 25 W bursts) can take the whole unit to ~40 W. To cap it, add
`rootfs/etc/tmpfiles.d/gamekid-power-cap.conf` for that unit (it applies at boot; values in microwatts):

```
w /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw - - - - 15000000
w /sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw - - - - 20000000
```

Not needed for the USB-C units, which draw 20 V (60 W from 3 A).

## Not in this repository

- Secrets: the Wi-Fi passphrase (`/var/lib/iwd`), the backup repository password
  (`/etc/rustic/password`; a copy is on freyja), the SSH host keys, the MQTT login that
  `gamekid-timekeeper` uses for Home Assistant (`/etc/gamekid/mqtt.toml`: host, port, username,
  password).
- Game files, BIOS files (`~/.config/retroarch/system`) and saves. Saves are backed up hourly with
  rustic (`backup.timer`), and snapper snapshots `/home` every hour.
- The ES-DE theme (art-book-next, installed with ES-DE's theme downloader) and the artwork that
  `gamekid-fetch-media` downloads.
- `etc/fstab` and `etc/kernel/cmdline` are here for reference but not deployed: they hold the
  GameKid's disk UUIDs.
