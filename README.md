# MVS Classic Mods Add-on

An independent Windows launcher add-on for MVS Classic v0.2.2. It opens the
official game or a separate profile for testing mods.

[Download the drag-and-drop add-on](https://github.com/sycaustik/mvs-classic-mods/releases/tag/addon-0.2.2-preview.1)

## Set up

1. Install [official MVS Classic v0.2.2](https://github.com/Toxcious/mvs-classic/releases/tag/v0.2.2)
   and finish its import using your own copy of the open beta.
2. Extract the add-on beside `MVSC Launcher.exe` and keep `mod-runtime`
   beside `Play Online or Drop Mod.exe`.
3. Drop a mod file onto `Play Online or Drop Mod.exe`. The first drop
   prepares a separate Mod Playtest profile from your existing import.

### Add files to the mods folder

After the first drop, you can put additional mod files directly in
`Mod Playtest\data\mods`, beside the add-on launcher. Close Mod Playtest
before copying the files. To open the installed mods again, run this
from the add-on folder in PowerShell:

```powershell
& '.\Play Online or Drop Mod.exe' --mod-playtest
```

Double-click the add-on for official play. Disabling the last gameplay mod
from Mod Playtest opens the official build. Drop the gameplay mod file again
to re-enable it in the playtest.

## Find mods

- [Marceline and Marshall Lee](https://github.com/sycaustik/mvs-classic-marceline)
- [Roster Skins, Taunts, and Ringouts](https://github.com/sycaustik/mvs-classic-cosmetics)

### Arya Extra Perks

An optional gameplay toggle for **Quick Draw** and **Falling Facade**.
[Download the perk toggle](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Arya-Extra-Perks.mvsperks).

## Compatibility tested

Disabling the last gameplay mod returned the playtest to official v0.2.2,
where it loaded a Quick Play 1v1 with a vanilla client. The
[cosmetics repo](https://github.com/sycaustik/mvs-classic-cosmetics#mixed-client-play)
has the mixed-client results for skins, taunts, and ringouts. All tests used
a private relay.

## Source and credits

- [Launcher source](tools/drop-addon/Launch.cs)
- [Custom character guide](docs/custom-characters.md)
- [Development guide](docs/development.md)
- [Upstream project and credits](UPSTREAM.md)
- [MIT license](LICENSE)
