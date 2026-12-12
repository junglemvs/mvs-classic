# MVS Classic Mods

An independent Windows mod playtest for MVS Classic v0.2.2. It adds a
drag-and-drop launcher, an isolated mod profile, and support for optional
character and cosmetic packs.

[Download the launcher add-on](https://github.com/sycaustik/mvs-classic-mods/releases/tag/addon-0.2.2-preview.1)

## Set up

1. Set up the [official MVS Classic v0.2.2 release](https://github.com/Toxcious/mvs-classic/releases/tag/v0.2.2)
   and finish its import using your own copy of the open beta.
2. Extract the add-on beside the official `MVSC Launcher.exe` and keep
   `mod-runtime` next to `Play Online or Drop Mod.exe`.
3. Drop your mod files onto `Play Online or Drop Mod.exe`. The first drop
   prepares a separate Mod Playtest profile from your existing import.

Double-click the add-on for official online play. From Mod Playtest,
disabling the last gameplay mod opens the official build. Drop its mod
file again to re-enable it in the playtest.

The release contains the launcher and mod runtime. Bring your own game
data. Optional mod downloads are listed below. [Custom character guide](docs/custom-characters.md)

## Mods

- [Marceline and Marshall Lee](#marceline-and-marshall-lee)
- [Roster Skins](#roster-skins)
- [Taunts and Ringouts](#taunts-and-ringouts)
- [Arya Extra Perks](#arya-extra-perks)

### Marceline and Marshall Lee

Marceline joins the roster with three signature perks. Marshall Lee is
a selectable Marceline skin. Drop the single character bundle onto the launcher.
[Download Marceline with Marshall Lee](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Marceline-with-Marshall-Lee.mvschar)

### Roster Skins

A standalone collection of 270 variants across 23 fighters. Vanilla
clients use the fighter's default skin if a variant is missing.

Download [part 1](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Roster-Skins.mvsskins.part01),
[part 2](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Roster-Skins.mvsskins.part02), and
[part 3](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Roster-Skins.mvsskins.part03). Save all three beside the
[join helper](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Join-Roster-Skins.cmd), then run the helper. Drop the
verified `Roster-Skins.mvsskins` file onto the launcher.

### Taunts and Ringouts

A standalone collection of 28 taunts and 56 ringouts that also includes
the announcer packs. In the tested mixed match, both players saw the
default ringout. See the Sunglasses taunt note below.
[Download Taunts and Ringouts ZIP](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Taunts-and-Ringouts.zip) (116 MB). Extract it and drop the enclosed mod file onto the launcher.

### Arya Extra Perks

An optional gameplay pack. **Quick Draw** lets Arya cancel normals
and up special into dagger throw. **Falling Facade** lets her fast-fall
during her aerial face stun. Use it in Mod Playtest.
[Download the perk toggle](https://github.com/sycaustik/mvs-classic-mods/releases/download/addon-0.2.2-preview.1/Arya-Extra-Perks.mvsperks)

## Compatibility tested

| Test against official v0.2.2 | Result |
| --- | --- |
| Disable the last gameplay mod | Returned to the official build and loaded a Quick Play 1v1 |
| Roster Skins only, with Unicorndog equipped | Mixed clients stayed in sync for about 100 seconds |
| Taunts and Ringouts only, with Sunglasses and Firewor-K.O. equipped | Mixed clients stayed in sync through the taunt and KO; the vanilla client used the default effects |

These were Quick Play tests on a private relay. The Sunglasses entry
currently falls back on the modded client too because its asset name
doesn't resolve. The cosmetic test ran with audio disabled.

## Source and credits

- [Launcher source](tools/drop-addon/Launch.cs)
- [Development guide](docs/development.md)
- [Upstream project and credits](UPSTREAM.md)
- [MIT license](LICENSE)
