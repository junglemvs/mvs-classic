# Classic Mod Installer

An independent Windows launcher add-on for MVS Classic. It opens the
official game or a separate profile for testing mods.

[Download Classic Mod Installer](https://github.com/sycaustik/classic-mod-installer/releases)

## Set up

1. Install [official MVS Classic](https://github.com/Toxcious/mvs-classic/releases/latest)
   and finish its import using your own copy of the open beta.
2. Extract the add-on beside `MVSC Launcher.exe` and keep `mod-runtime`
   beside `Play Online or Drop Mod.exe`.
3. Drop a mod file onto `Play Online or Drop Mod.exe`. The first drop
   prepares a separate Mod Playtest profile from your existing import.

### Play mods from the folder

Close Mod Playtest and put your files in `Mod Playtest\data\mods`, beside
the installer. You can create that folder before the first launch.

- **Characters.** Copy `.mvschar` bundles into the folder.
- **Cosmetics.** Extract downloaded ZIPs first, then copy the
  `.mvsskins` files into the same folder.

Double-click **Play Installed Mods.exe** to start the playtest. On the
first launch it prepares the separate profile from your official install.


Double-click the add-on for official play. Disabling the last gameplay mod
from Mod Playtest opens the official build. Drop the gameplay mod file again
to re-enable it in the playtest.

## Updates

The add-on checks this repository's releases each time you start it, installs a newer one by itself and keeps
an installed Marceline bundle current. Offline, it starts what you have. After MVS Classic updates, update the
official game in its launcher first.

Installs older than the auto updater need one last manual step: extract the newest add-on over the old files.

## Find mods

- [Marceline and Marshall Lee](https://github.com/sycaustik/mvs-classic-marceline)
- [Roster Skins, Taunts, and Ringouts](https://github.com/sycaustik/mvs-classic-cosmetics)

## Compatibility tested

Disabling the last gameplay mod returned the playtest to official v0.2.2,
where it loaded a Quick Play 1v1 with a vanilla client. The
[cosmetics repo](https://github.com/sycaustik/mvs-classic-cosmetics#mixed-client-play)
has the mixed-client results for skins, taunts, and ringouts. All tests used
a private relay.

## Source and credits

[Fork this repo](https://github.com/sycaustik/classic-mod-installer/fork) to build
your own version of the launcher or mod runtime. The source uses the MIT license.

- [Launcher source](tools/drop-addon/Launch.cs)
- [Installed-mods shortcut source](tools/drop-addon/PlayInstalledMods.cs)
- [Custom character guide](docs/custom-characters.md)
- [Development guide](docs/development.md)
- [Upstream project and credits](UPSTREAM.md)
- [MIT license](LICENSE)
