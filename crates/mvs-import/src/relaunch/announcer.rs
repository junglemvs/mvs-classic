//! (mods) The rerelease's announcer voices, converted for a mod: each group's `announcer_<code>.bnk` events.

use std::path::Path;

use indexmap::IndexMap;
use serde_json::json;

use mvs_iostore::assets::texture::read_texture;
use mvs_iostore::props::PropContext;
use mvs_iostore::{InspectOptions, RelaunchMount, ZenPackageHeader, open_relaunch_mount};

use super::audio::convert_audio;
use super::encode_texture::encode_ue_texture;

/// Converts the events of `groups` (bank code -> event object paths) and writes each entry as a file of `out`, listed in
/// `out/<code>.json`. `init` is the store's InitBank entry; the returned InitBank entry holds the new events too.
pub fn export_announcers(
    relaunch_dir: &Path,
    init: &[u8],
    groups: &IndexMap<String, Vec<String>>,
    out: &Path,
) -> Result<(), String> {
    let mount = open_relaunch_mount(relaunch_dir, &InspectOptions::default(), true).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for (code, names) in groups {
        // (the key "_textures": texture packages, converted to the pack's texture entries)
        if code == "_textures" {
            for path in names {
                match texture(&mount, path) {
                    Ok((bytes, w, h, mips, srgb)) => {
                        let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".uasset");
                        std::fs::write(out.join(format!("{name}.mvtx")), bytes).map_err(|e| e.to_string())?;
                        let meta = json!({ "w": w, "h": h, "mips": mips, "srgb": srgb });
                        std::fs::write(out.join(format!("{name}.json")), meta.to_string())
                            .map_err(|e| e.to_string())?;
                    }
                    Err(e) => println!("{path}: {e}"),
                }
            }
            continue;
        }
        // (the key "_assets": package files to write out as they are)
        if code == "_assets" {
            for (n, path) in names.iter().enumerate() {
                let Some((container, index)) = mount.set.locate_path(path) else { continue };
                let raw = container.read_entry(index).map_err(|e| e.to_string())?;
                std::fs::write(out.join(format!("asset-{n}.bin")), raw).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let events: IndexMap<String, String> =
            names.iter().map(|p| (p.rsplit('.').next().unwrap_or(p).to_ascii_lowercase(), p.clone())).collect();
        let mut warnings = Vec::new();
        let audio = match convert_audio(&mount, code, &events, init, &mut warnings) {
            Ok(audio) => audio,
            Err(e) => {
                println!("{code}: {e}");
                continue;
            }
        };
        println!("{code}: {} of {} events, {} warnings", audio.events.len(), names.len(), warnings.len());
        let mut entries = Vec::new();
        let packs = [("sound", &audio.media), ("soundbank", &audio.banks)];
        for (kind, name, bytes) in packs.iter().flat_map(|(k, m)| m.iter().map(move |(n, b)| (*k, n, b))) {
            let file = format!("{code}-{}.bin", entries.len());
            std::fs::write(out.join(&file), bytes).map_err(|e| e.to_string())?;
            entries.push(json!({ "kind": kind, "name": name, "file": file }));
        }
        let list = json!({ "events": audio.events, "entries": entries });
        std::fs::write(out.join(format!("{code}.json")), list.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn texture(mount: &RelaunchMount, path: &str) -> Result<(Vec<u8>, u32, u32, usize, bool), String> {
    let (container, index) = mount.set.locate_path(path).ok_or("not in the release")?;
    let raw = container.read_entry(index).map_err(|e| e.to_string())?;
    let id = container.toc.chunk_ids[index].id;
    let mut header = ZenPackageHeader::parse(&raw).map_err(|e| e.to_string())?;
    header.populate_imported_packages(id, &mount.set);
    let global = mount.global_script.as_ref();
    let cx = PropContext::ue5(&header, global, mount.usmap.as_ref());
    let export = header
        .resolved_exports(global)
        .into_iter()
        .find(|e| e.is_top_level && e.class_path.ends_with("Texture2D"))
        .ok_or("no texture in the package")?;
    let tex = read_texture(&raw, export.index, &cx, id, Some(&mount.set)).map_err(|e| e.to_string())?;
    let bytes = encode_ue_texture(&tex)?;
    Ok((bytes, tex.width, tex.height, tex.mips.len(), tex.srgb))
}
