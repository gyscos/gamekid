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
| `scummvm-vm/` | The ScummVM VM's guest system (`build`), for `gamekid-scummvm-vm` |
| `steam-patches/` | Fixes for Steam games' bugs, put in place at each launch by `gamekid-steam-patch` |
| `stick-firmware/` | Rust firmware for the RP2350 that reads the analog stick sensor (TLV493D) and sends it over USB HID |
| `splash.py` | Generates the splash image |
| `dump_windows.sh` | Backup of the original Windows install, made before wiping it |

The scripts in `rootfs/usr/local/bin` each start with what they do. The main ones:

- `gamekid-pad`: presents the PinSim's encoder as an Xbox 360 pad with the GameKid's button layout.
  Games that can use it get the analog stick (sensor board: `stick-firmware`, calibrated with
  `gamekid-stick-calibrate`), the others 8 clean directions from the same sensor. A PS1 game counts as
  analog when its RetroArch remap selects a DualShock (`config/remaps/Beetle PSX HW/<ROM name>.rmp`).
  Holding Select + Start for 2 s runs `gamekid-quit-game`, which closes whatever game is running.
  Holding Select + X for 2 s restarts a RetroArch game at its title screen; its in-game saves stay.
  The screen goes to sleep after 30 min without input, or 10 min while the console is locked, unless a
  game runs. A game that is paused behind the lock screen doesn't count.
- To turn the console off, use Start > Quit > Power off system in ES-DE. Cutting the power while a game
  writes its save can lose the save.
- `gamekid-frontend`: runs ES-DE, and restarts it whenever it exits. Before each start,
  `gamekid-link-roms` gives ES-DE the current player's games (see "Games" below).
- `gamekid-timekeeper` (Rust, `timekeeper/`, built by `deploy`): play time limits per player. The
  players and their caps come from the parents' service (`admin/`, URL and token in
  `/etc/gamekid/admin.toml`), which also gets the catalog of the console's games (`gamekid-timekeeper
  catalog` prints it; `/etc/gamekid/systems.toml` says which library folder is which system);
  `/etc/gamekid/players.toml` (from `players.example.toml`) only holds
  the settings until a first configuration arrives. A player's NFC cartridge unlocks the console;
  their caps, or taking the cartridge out, lock it again: the game is saved where possible, frozen,
  and kept for the next player, unless the parents set the game to close or that player does not see
  it ([GAME_ACCESS.md](GAME_ACCESS.md)). `gamekid-timekeeper send insert NAME` / `send remove` stand in for
  the reader when testing.
- `gamekid-game-run`: ES-DE starts every game through it, in a scope the timekeeper can freeze.
- `gamekid-scummvm-run`: starts a ScummVM game: in the ScummVM VM if it is on the VM's game disk,
  otherwise from ScummVM's autosave, if there is one. Deleting `~/saves/scummvm/<target>.s00`
  starts the game from the beginning.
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

`tests/test_game_menu.py` tests the scripts around ES-DE's list together with the timekeeper, in a
sandbox with stand-ins for ES-DE, RetroArch and gamescope.

## Games

The parents enable the games in `gamekid-admin-tui`, for everyone or for some players
([GAME_ACCESS.md](GAME_ACCESS.md)). To add a game, copy its ROM into the library, and enable it there once the
console has sent its catalog again (10 minutes at most). A new library folder needs a line in
`rootfs/etc/gamekid/systems.toml`. A Steam game must be installed first.

| Path on the GameKid | What | Written by |
|---|---|---|
| `/games/library` | Every ROM | by hand |
| `/games/roms/all` | A link or a launcher for each enabled game | `gamekid-timekeeper` |
| `/var/lib/gamekid/menu/enabled.json` | The same games: names, emulators, artwork | `gamekid-timekeeper` |
| `/var/lib/gamekid/menu/wanted` | The files of `all` that the current player sees | `gamekid-timekeeper` |
| `/games/roms/games` | ES-DE's folder: a link to each of those files | `gamekid-link-roms` |
| `/run/user/1000/gamekid-menu/{shown,ready}` | The list that ES-DE started with, and has drawn | `gamekid-link-roms`, `gamekid-frontend` |
| `/run/gamekid/lock-screen-up` | Exists while the lock screen covers ES-DE | `gamekid-timekeeper` |

ES-DE reads its folder only when it starts, so another list means a restart (`gamekid-menu-restart`):
behind the lock screen at a login, or behind the splash at the end of a game.

Until the service says which games are enabled, every player sees the games of
`/etc/gamekid/games.conf`.

## Updates

`gamekid-update` (weekly: its timer ticks 10 min after boot and then daily, and it skips runs
within 7 days of its last check) updates the packages without ever
touching the running system, since the power can be cut at any time: it snapshots the system
subvolume, runs `pacman -Syu` in the copy at idle priority, and swaps the copy in with one atomic
rename, so the next boot starts the updated system. At night (04:00-05:45, every 15 min) it reboots
if an update was staged since the last boot, unless a Steam game is running. The running game is started again after
the reboot: a RetroArch game is quit (which saves it), a game in the ScummVM VM has its whole state
written to disk and restored, and any other ScummVM game is quit, so it loses the progress since
its last autosave. `gamekid-update status`, `discard` (before the reboot) and `rollback`
(after it; the previous system is kept as `@previous`). A snapper snapshot from before each update
is in the Limine recovery menu too.

While an update is staged, `gamekid-rw` (and so `deploy` and manual pacman runs) refuses to change
the running system, whose changes would be lost: reboot first, or `gamekid-update discard`.

## ScummVM VM (Humongous games)

Stock ScummVM can't save the Humongous games on quit, so they run in a small QEMU/KVM VM instead
(`gamekid-scummvm-vm`), whose whole state can be written to disk before an update reboot and
restored after it. The guest is a minimal Arch system with the stock `scummvm` package, which boots
into a session (in the cage compositor) that waits for the game to run, and powers off when ScummVM
exits. It has no network, and it is never updated in place.

A game starts in ~1.3 s (natively ~0.8 s): each start restores a snapshot of the guest waiting for
its game (the boot snapshot, ~760 MB, with ScummVM and Mesa already read into its memory), then
sets the guest's clock and sends it the game, through the QEMU guest agent. The first start after
the guest or the game disk changes boots instead and takes the snapshot (~11 s). `gamekid-frontend`
reads the snapshot into the page cache after boot, so the first start of the day is as fast. The
snapshots are stored with btrfs zstd compression (half the size; set on `/games/vm/scummvm` by
`build`), which halves the time to read them from the disk.

- `scummvm-vm/build WORK_DIR gk2000` builds the guest on an Arch machine (sudo, pacstrap) and copies
  it to `/games/vm/scummvm/`. Rebuilding it drops any saved VM state.
- `gamekid-scummvm-vm prepare` (as `gamekid`) builds the read-only game disk from the HE targets in
  `scummvm.ini`, and seeds the save disk `~/saves/scummvm-vm.img` once with their saves and settings.
  Run it again after adding a Humongous game.
- The pad and the PinSim keys are passed through to the guest. Quitting (Select + Start) stops the
  VM at once: progress since the game's last save is lost, as with ScummVM itself.
- A saved state is restored only into the disks and the machine type that it was taken with;
  otherwise the game boots afresh, with its in-game saves.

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

## Power limit (12 V units on 3 A battery banks)

A unit built with the 12 V barrel jack (`build-b-bom.md`, "Power input options") gets only 36 W from a 3 A bank,
and the N100's default limits (20 W sustained, 25 W bursts) can take the whole unit to ~40 W. To cap it, add
`rootfs/etc/tmpfiles.d/gamekid-power-cap.conf` for that unit (it applies at boot; values in microwatts):

```
w /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw - - - - 15000000
w /sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw - - - - 20000000
```

Not needed for the USB-C units, which draw 20 V (60 W from 3 A).

## Audio

The speakers (through the amp) and the headphone jack share the PC's analog output: a plug in the
jack cuts the speakers. So both get the same volume and EQ.

- Volume: a new output starts at 70 % (`etc/wireplumber/wireplumber.conf.d/60-gamekid-volume.conf`);
  the amp's knob sets the speakers' level on top of it.
- Speaker EQ (`etc/pipewire/pipewire.conf.d/60-gamekid-speaker-eq.conf`): a PipeWire filter-chain
  sink, the default output, which cuts the speakers' two resonances by 10 dB, at 860 Hz and 7.4 kHz.
  Measured at the player's head with a phone (log sweeps, ground-loop isolator in): +14 dB and
  +10 dB over the 500 Hz-4 kHz level. Below ~250 Hz the speakers give nothing; that is not boosted,
  as the amp would only distort.

## Steam game patches

Some Steam games need a fix in their own files. Each `steam-patches/<game>/build HOST WORK_DIR`
patches the game installed on HOST and stores the patched copy there, in
`~gamekid/.local/share/gamekid/steam-patches/<appid>/` (it is the game's code, so it stays out of
git). `gamekid-steam-run` runs `gamekid-steam-patch` before each launch: it puts the patched copy
back after a Steam update or a "verify files" restored the original. When the game itself was
updated, the file matches neither copy: it starts unpatched, with a warning in the journal
(`journalctl -t gamekid-steam-patch`), and the patch's `build` must run again.

- `a-short-hike/`: A Short Hike (1055540) crashes during startup when its saved language is
  French: applying the language refreshes texts that name the Confirm button before the game has
  loaded its button bindings. The title then shows `press {{ConfirmButton}} to start` over its
  menu. The patch makes the button name lookup return `?` instead of crashing; the title then
  reads "appuie sur Ⓐ pour commencer". Needs the .NET SDK (8 or later) where `build` runs.

## Not in this repository

- Secrets: the Wi-Fi passphrase (`/var/lib/iwd`), the backup repository password
  (`/etc/rustic/password`; a copy is on freyja), the SSH host keys, the console's token
  for the parents' service (`/etc/gamekid/admin.toml`, from `admin.example.toml`).
- Game files, BIOS files (`~/.config/retroarch/system`) and saves. Saves are backed up hourly with
  rustic (`backup.timer`), and snapper snapshots `/home` every hour.
- The ES-DE theme (art-book-next, installed with ES-DE's theme downloader) and the artwork that
  `gamekid-fetch-media` downloads. One line of the theme is changed on the console, so that the clock
  shows above the games: in `theme.xml`, in the `gamelist` view, the scope of `clock` is `view` instead
  of `none`. Do it again after the theme is installed again or updated.
  The lock screen shows the same clock in the theme's font, and in its own font if the theme is absent.
- `etc/fstab` and `etc/kernel/cmdline` are here for reference but not deployed: they hold the
  GameKid's disk UUIDs.
