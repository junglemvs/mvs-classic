# Classic Mod Installer

An independent Windows launcher add-on for MVS Classic v0.2.2. It opens the
official game or a separate profile for testing mods.

[Download Classic Mod Installer](https://github.com/sycaustik/classic-mod-installer/releases/tag/addon-0.2.2-preview.1)

## Set up

1. Install [official MVS Classic v0.2.2](https://github.com/Toxcious/mvs-classic/releases/tag/v0.2.2)
   and finish its import using your own copy of the open beta.
2. Extract the add-on beside `MVSC Launcher.exe` and keep `mod-runtime`
   beside `Play Online or Drop Mod.exe`.
3. Drop a mod file onto `Play Online or Drop Mod.exe`. The first drop
   prepares a separate Mod Playtest profile from your existing import.

### Add files to the mods folder

After the first drop, close Mod Playtest and copy files directly into
`Mod Playtest\data\mods`, beside the installer.

- **Characters.** Place `.mvschar` bundles in this folder. Characters
  install when Mod Playtest starts.
- **Other mods.** Extract the download if it came as a ZIP, then put the
  supported mod file in the same folder. Skin, taunt, and ringout packs
  use `.mvsskins` files.

Open your installed mods from PowerShell in the installer folder:

```powershell
& '.\Play Online or Drop Mod.exe' --mod-playtest
```


Double-click the add-on for official play. Disabling the last gameplay mod
from Mod Playtest opens the official build. Drop the gameplay mod file again
to re-enable it in the playtest.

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
- [Custom character guide](docs/custom-characters.md)
- [Development guide](docs/development.md)
- [Upstream project and credits](UPSTREAM.md)
- [MIT license](LICENSE)
