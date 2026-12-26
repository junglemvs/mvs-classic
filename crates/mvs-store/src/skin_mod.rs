//! Optional cosmetic additions: `.mvsskins` folders, or single `.mvsskins` files.
//!
//! A single file is "MVSKINS1", a u32 length, that much JSON (`{"manifest": ..., "packs": {name: [offset, length]}}`)
//! and the packs, read where they lie.

use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

use crate::Manifest;

pub(crate) const KINDS: &[&str] =
    &["texture", "material", "skeleton", "mesh", "animation", "menuscene", "sound", "soundbank", "particles", "shader"];

/// A new variant's visual records. All four use the same SkinData asset name.
#[derive(Clone, Debug, Deserialize)]
pub struct SkinVariant {
    pub name: String,
    pub look: Value,
    pub meshes: Value,
    pub slots: Value,
    pub menu: Value,
    /// (the fork's own) The skin's podium row (a `PodiumFighter`: placements, Victory / Defeat montages), added to
    /// the Podium's rows of the fighter under the skin's name: the Podium entry is the base's and a mod's
    /// menuscene pack lies under it.
    #[serde(default)]
    pub podium: Option<Value>,
}

/// A fighter's added taunts: montages and taunt table entries for the gamedata, rows for the menu's catalogue.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct TauntPack {
    pub montages: IndexMap<String, Value>,
    pub table: IndexMap<String, Value>,
    pub menu: Vec<Value>,
    /// (the fork's own) Clips added to the fighter's clip list (name: object path in the mod's animation pack): a
    /// skin's own lobby, victory or defeat clips (the game loads clips only from that list).
    #[serde(default)]
    pub clips: IndexMap<String, String>,
}

/// An added announcer: its pack for the gamedata, its row for the menu's catalogue, its events for the InitBank.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Announcer {
    pub pack: Value,
    pub menu: Value,
    pub events: IndexMap<String, Value>,
}

/// An added ring-out: its asset for the gamedata's table, its row for the menu's catalogue, its events for the InitBank.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RingOut {
    pub asset: Value,
    pub menu: Value,
    #[serde(default)]
    pub events: IndexMap<String, Value>,
}

/// A skin mod is cosmetic data and supplemental asset packs.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkinMod {
    format: u32,
    build_id: String,
    pub label: String,
    pub packs: IndexMap<String, String>,
    pub fighters: IndexMap<String, Vec<SkinVariant>>,
    #[serde(default)]
    pub materials: IndexMap<String, String>,
    #[serde(default)]
    pub textures: IndexMap<String, Value>,
    #[serde(default)]
    pub taunts: IndexMap<String, TauntPack>,
    #[serde(default)]
    pub announcers: Vec<Announcer>,
    /// By asset name (a `Mod_` name: online it plays only when every player has the pack).
    #[serde(default)]
    pub ringouts: IndexMap<String, RingOut>,
    /// A single-file mod's packs: where each lies in the file.
    #[serde(skip)]
    parts: Option<IndexMap<String, (u64, u64)>>,
}

const MAGIC: &[u8; 8] = b"MVSKINS1";

#[derive(Deserialize)]
struct Head {
    manifest: SkinMod,
    packs: IndexMap<String, (u64, u64)>,
}

fn read_file(path: &Path) -> Result<SkinMod, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut start = [0u8; 12];
    file.read_exact(&mut start).map_err(|e| e.to_string())?;
    if &start[..8] != MAGIC {
        return Err("not a single-file skin mod".into());
    }
    let length = u32::from_le_bytes([start[8], start[9], start[10], start[11]]);
    let mut json = Vec::new();
    file.take(u64::from(length)).read_to_end(&mut json).map_err(|e| e.to_string())?;
    let head: Head = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    Ok(SkinMod { parts: Some(head.packs), ..head.manifest })
}

impl SkinMod {
    /// The mod's pack of `kind`, if it has one; `at` is the mod's folder or single file.
    pub(crate) fn open_pack(&self, at: &Path, kind: &str) -> Option<crate::Result<crate::Pack>> {
        let name = self.packs.get(kind)?;
        Some(match &self.parts {
            Some(parts) => {
                let &(start, length) = parts.get(name)?;
                crate::Pack::open_part(kind, at, start, Some(length))
            }
            None => crate::Pack::open(kind, at.join(name)),
        })
    }

    fn validate(&self, base: &Manifest) -> bool {
        self.format == 1
            && self.build_id == base.build_id
            && self.packs.iter().all(|(kind, file)| {
                KINDS.contains(&kind.as_str())
                    && Path::new(file).extension().is_some_and(|ext| ext == "pack")
                    && matches!(Path::new(file).components().collect::<Vec<_>>().as_slice(), [Component::Normal(_)])
            })
            && self.fighters.values().all(|variants| {
                variants.iter().all(|variant| {
                    !variant.name.is_empty()
                        && variant.menu.get("name").and_then(Value::as_str) == Some(&variant.name)
                        && variant.look.get("name").and_then(Value::as_str) == Some(&variant.name)
                        && variant.menu.get("isDefault").and_then(Value::as_bool) == Some(false)
                })
            })
    }
}

pub(crate) fn open(dir: &Path, base: &Manifest) -> Vec<(PathBuf, SkinMod)> {
    let Some(parent) = dir.parent() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(parent.join("mods")) else { return Vec::new() };
    let mut dirs: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mvsskins")))
        // (the fork's own) switched off: its own `<name>.off` beside it, or all mods (the launcher's master switch)
        .filter(|path| {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            !crate::gameplay_off(dir, stem)
        })
        .collect();
    dirs.sort();
    dirs.into_iter()
        .filter_map(|path| {
            let result = if path.is_dir() {
                std::fs::read(path.join("skinmod.json"))
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| serde_json::from_slice::<SkinMod>(&bytes).map_err(|e| e.to_string()))
            } else {
                read_file(&path)
            };
            match result {
                Ok(mod_) if mod_.validate(base) && mod_.packs.keys().all(|k| mod_.open_pack(&path, k).is_some()) => {
                    Some((path, mod_))
                }
                Ok(_) => {
                    eprintln!("skin mod {} is incompatible or has missing packs", path.display());
                    None
                }
                Err(error) => {
                    eprintln!("skin mod {}: {error}", path.display());
                    None
                }
            }
        })
        .collect()
}
