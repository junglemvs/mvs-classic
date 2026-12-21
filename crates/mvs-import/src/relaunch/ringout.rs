//! (mods) The rerelease's ring-outs, converted for a mod: particle systems, their sprite-sheet materials and textures,
//! sounds, the menu's picture and the table's asset.

use std::path::Path;

use indexmap::IndexMap;
use serde_json::{Value, json};

use mvs_data::tables::{RingOutAsset, RingOutEntry};
use mvs_iostore::assets::material::read_material_instance;
use mvs_iostore::assets::texture::read_texture;
use mvs_iostore::props::{PropContext, UeValue, read_export_object_partial};
use mvs_iostore::{InspectOptions, RelaunchMount, ZenPackageHeader, open_relaunch_mount};
use mvs_store::Pack;

use super::audio::convert_audio;
use super::encode_texture::encode_ue_texture;
use super::reparent_material::{TextureInfo, reparent_ue_material};

/// The beta's own instance of the sprite-sheet material nearly every ring-out draws with.
const DONOR: &str = "/Game/Panda_Main/VFX_Ringouts/Fireworks/Firework_6x6_MAT_Inst.Firework_6x6_MAT_Inst";

type Props = IndexMap<String, UeValue>;

struct Package {
    raw: Vec<u8>,
    header: ZenPackageHeader,
    id: u64,
}

fn open(mount: &RelaunchMount, path: &str) -> Result<Package, String> {
    let package = path.split('.').next().unwrap_or(path);
    let (container, index) =
        mount.set.locate_path(&format!("{package}.uasset")).ok_or_else(|| format!("missing {package}"))?;
    let raw = container.read_entry(index).map_err(|e| e.to_string())?;
    let id = container.toc.chunk_ids[index].id;
    let mut header = ZenPackageHeader::parse(&raw).map_err(|e| e.to_string())?;
    header.populate_imported_packages(id, &mount.set);
    Ok(Package { raw, header, id })
}

/// Each export of the package as (index, class, properties).
fn exports(mount: &RelaunchMount, path: &str) -> Result<Vec<(usize, String, Props)>, String> {
    let p = open(mount, path)?;
    let cx = PropContext::ue5(&p.header, mount.global_script.as_ref(), mount.usmap.as_ref());
    let mut out = Vec::new();
    for (n, exp) in p.header.resolved_exports(cx.global).into_iter().enumerate() {
        let (props, _) = read_export_object_partial(&p.raw, exp.index, &cx).map_err(|e| e.to_string())?;
        out.push((n, exp.class_path.clone(), props));
    }
    Ok(out)
}

fn number(v: Option<&UeValue>) -> f64 {
    match v {
        Some(UeValue::Float(x)) => f64::from(*x),
        Some(UeValue::Double(x)) => *x,
        _ => 0.0,
    }
}

fn flag(v: Option<&UeValue>) -> bool {
    matches!(v, Some(UeValue::Bool(true)))
}

fn text(v: Option<&UeValue>) -> String {
    match v {
        Some(UeValue::Str(s) | UeValue::Text(s) | UeValue::Enum(s)) => s.clone(),
        _ => String::new(),
    }
}

fn vector(v: Option<&UeValue>) -> Vec<f64> {
    let s = v.and_then(UeValue::as_struct);
    ["X", "Y", "Z"].iter().map(|k| number(s.and_then(|s| s.get(*k)))).collect()
}

fn object(v: Option<&UeValue>) -> String {
    v.and_then(UeValue::as_object_path).map(|p| p.to_string()).unwrap_or_default()
}

fn event_name(path: &str) -> String {
    path.rsplit('.').next().unwrap_or(path).to_ascii_lowercase()
}

/// A texture's `.mvtx` bytes, its info and its size.
fn texture(mount: &RelaunchMount, path: &str) -> Result<(Vec<u8>, String, Value, u32, u32), String> {
    let p = open(mount, path)?;
    let global = mount.global_script.as_ref();
    let cx = PropContext::ue5(&p.header, global, mount.usmap.as_ref());
    let export = p
        .header
        .resolved_exports(global)
        .into_iter()
        .find(|e| e.is_top_level && e.class_path.ends_with("Texture2D"))
        .ok_or("no texture in the package")?;
    let tex = read_texture(&p.raw, export.index, &cx, p.id, Some(&mount.set)).map_err(|e| e.to_string())?;
    let bytes = encode_ue_texture(&tex)?;
    let meta = json!({ "w": tex.width, "h": tex.height, "mips": tex.mips.len(), "srgb": tex.srgb });
    Ok((bytes, tex.path, meta, tex.width, tex.height))
}

fn write(out: &Path, entries: &mut Vec<Value>, kind: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let file = format!("{kind}-{hash:016x}.bin");
    std::fs::write(out.join(&file), bytes).map_err(|e| e.to_string())?;
    entries.push(json!({ "kind": kind, "name": name, "file": file }));
    Ok(())
}

/// Converts each ring-out package into `out/<name>.json` and the entry files it lists. `init` is the store's InitBank.
pub fn export_ringouts(
    relaunch_dir: &Path,
    materials_pack: &Path,
    init: &[u8],
    packages: &[String],
    out: &Path,
) -> Result<(), String> {
    let mount = open_relaunch_mount(relaunch_dir, &InspectOptions::default(), true).map_err(|e| e.to_string())?;
    let base = Pack::open("material", materials_pack).map_err(|e| e.to_string())?;
    let donor = base.bytes(DONOR).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for package in packages {
        match export_one(&mount, &base, &donor, init, package, out) {
            Ok(line) => println!("{line}"),
            Err(e) => println!("{package}: {e}"),
        }
    }
    Ok(())
}

fn export_one(
    mount: &RelaunchMount,
    base: &Pack,
    donor: &[u8],
    init: &[u8],
    package: &str,
    out: &Path,
) -> Result<String, String> {
    let short = package.rsplit('/').next().unwrap_or(package).trim_end_matches(".uasset").to_owned();
    let found = exports(mount, package)?;
    let (_, _, props) =
        found.into_iter().find(|(_, class, _)| class.ends_with("RingOutVfxData")).ok_or("no RingOutVfxData")?;
    let list: Vec<&Props> = props
        .get("ParticleEffectData")
        .and_then(UeValue::as_array)
        .into_iter()
        .flatten()
        .filter_map(UeValue::as_struct)
        .collect();
    let mut entries = Vec::new();
    let mut table = Vec::new();
    let mut materials: IndexMap<String, Vec<u8>> = IndexMap::new();
    let mut events: IndexMap<String, String> = IndexMap::new();
    let (mut drawn, mut total, mut warnings) = (0, 0, Vec::new());
    for e in &list {
        let system = object(e.get("ParticleEffect"));
        let parts = exports(mount, &system)?;
        total += parts.iter().filter(|(_, class, _)| class.ends_with("ParticleSpriteEmitter")).count();
        for (_, class, p) in &parts {
            if !class.ends_with("ParticleModuleRequired") {
                continue;
            }
            let material = object(p.get("Material"));
            if material.is_empty() || base.has(&material) || materials.contains_key(&material) {
                continue;
            }
            match flipbook(mount, donor, &material, out, &mut entries) {
                Ok(bytes) => {
                    write(out, &mut entries, "material", &material, &bytes)?;
                    materials.insert(material, bytes);
                }
                Err(e) => warnings.push(format!("{material}: {e}")),
            }
        }
        let (bytes, count) = match super::particles::convert_system(mount, &system, base, &materials) {
            Ok(found) => found,
            Err(e) => {
                warnings.push(e);
                continue;
            }
        };
        drawn += count;
        write(out, &mut entries, "particles", &crate::game::particles_path(&system), &bytes)?;
        let (ally, enemy) = (object(e.get("AllyAudioEvent")), object(e.get("EnemyAudioEvent")));
        for path in [&ally, &enemy] {
            if !path.is_empty() {
                events.insert(event_name(path), path.clone());
            }
        }
        table.push(RingOutEntry {
            ps: system,
            off: vector(e.get("LocationOffset")),
            ceil: flag(e.get("bCeilingZOffsetEnabled")).then(|| number(e.get("CeilingZOffset"))),
            // (a value the asset leaves unset takes what nearly all the beta's entries hold)
            lerp: e.get("LocationLerpAlpha").map_or(1.0, |v| number(Some(v))),
            scale: if e.contains_key("Scale") { vector(e.get("Scale")) } else { vec![1.0; 3] },
            rot: vector(e.get("RotationOffset")),
            rotate: e.get("Rotate").is_none_or(|v| flag(Some(v))),
            perp: e.get("PerpendicularAlphaValue").map_or(1.0, |v| number(Some(v))),
            flip_l: flag(e.get("bLeftBoundaryFlip")).then_some(1.0),
            flip_r: flag(e.get("bRightBoundaryFlip")).then_some(1.0),
            ally: if ally.is_empty() { String::new() } else { event_name(&ally) },
            enemy: if enemy.is_empty() { String::new() } else { event_name(&enemy) },
        });
    }
    if table.is_empty() {
        return Err(format!("nothing draws | {}", warnings.join(" | ")));
    }
    // sounds
    let mut added = serde_json::Map::new();
    let codes: indexmap::IndexSet<String> = events
        .keys()
        .map(|n| n.trim_start_matches("sfx_blastbox_").trim_end_matches("_ally").trim_end_matches("_enemy").to_owned())
        .collect();
    for code in &codes {
        let wanted: IndexMap<String, String> =
            events.iter().filter(|(n, _)| !added.contains_key(*n)).map(|(n, p)| (n.clone(), p.clone())).collect();
        if wanted.is_empty() {
            break;
        }
        let audio = match convert_audio(mount, code, &wanted, init, &mut warnings) {
            Ok(audio) => audio,
            Err(e) => {
                warnings.push(e);
                continue;
            }
        };
        for (name, bytes) in &audio.media {
            write(out, &mut entries, "sound", name, bytes)?;
        }
        for (name, bytes) in &audio.banks {
            if name == mvs_data::sound::INIT_BANK {
                let n = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| "short InitBank")?) as usize;
                let bank: Value = serde_json::from_slice(&bytes[8..8 + n]).map_err(|e| e.to_string())?;
                for event in &audio.events {
                    added.insert(event.clone(), bank["events"][event].clone());
                }
                continue;
            }
            write(out, &mut entries, "soundbank", name, bytes)?;
        }
    }
    let thumb = object(props.get("RewardThumbnail"));
    let icon = match texture(mount, &thumb) {
        Ok((bytes, path, meta, ..)) => {
            write(out, &mut entries, "texture", &path, &bytes)?;
            json!({ "path": path, "meta": meta })
        }
        Err(e) => {
            warnings.push(format!("thumbnail: {e}"));
            Value::Null
        }
    };
    let asset = RingOutAsset {
        hold: number(list.first().and_then(|e| e.get("CameraHoldTime"))),
        random: flag(props.get("RandomPlayOrder")).then_some(1.0),
        entries: table,
    };
    let record = json!({
        "asset": asset,
        "name": text(props.get("DisplayName")),
        "rarity": text(props.get("Rarity")).rsplit(':').next().unwrap_or("None"),
        "icon": icon,
        "events": added,
        "entries": entries,
        "warnings": warnings,
    });
    std::fs::write(out.join(format!("{short}.json")), record.to_string()).map_err(|e| e.to_string())?;
    Ok(format!(
        "{short}: {drawn} of {total} emitters, {} of {} sounds, {} warnings",
        added.len(),
        events.len(),
        warnings.len()
    ))
}

/// A missing sprite-sheet material, remade on the beta's own instance of the same material.
fn flipbook(
    mount: &RelaunchMount,
    donor: &[u8],
    material: &str,
    out: &Path,
    entries: &mut Vec<Value>,
) -> Result<Vec<u8>, String> {
    let p = open(mount, material)?;
    let cx = PropContext::ue5(&p.header, mount.global_script.as_ref(), mount.usmap.as_ref());
    let export = p
        .header
        .resolved_exports(cx.global)
        .into_iter()
        .find(|e| e.class_path.ends_with("MaterialInstanceConstant"))
        .ok_or("not a material instance")?;
    let mut mi = read_material_instance(&p.raw, export.index, &cx).map_err(|e| e.to_string())?;
    if !mi.parent.as_deref().is_some_and(|p| p.ends_with("/SimpleFlipbook_MAT.SimpleFlipbook_MAT")) {
        return Err(format!("its parent {:?} has no stand-in", mi.parent));
    }
    mi.path = material.to_owned();
    let source = mi.textures.get("Texture").cloned().ok_or("no sprite sheet")?;
    let (bytes, path, _, width, height) = texture(mount, &source)?;
    write(out, entries, "texture", &path, &bytes)?;
    let mut info = TextureInfo::default_2d(path, width, height);
    info.filter = "anisotropicPoint";
    info.group = "TEXTUREGROUP_World".into();
    let mut known = IndexMap::new();
    known.insert(source.to_ascii_lowercase(), info);
    reparent_ue_material(donor, &mi, &known)
}
