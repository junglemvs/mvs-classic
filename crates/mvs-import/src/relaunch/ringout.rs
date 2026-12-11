//! (mods) Which of the rerelease's ring-out effects draw with the beta's materials.

use std::path::Path;

use indexmap::IndexMap;
use mvs_iostore::props::{PropContext, read_export_object_partial};
use mvs_iostore::{InspectOptions, RelaunchMount, ZenPackageHeader, open_relaunch_mount};
use mvs_store::Pack;

/// Each export of `package` (a `.uasset` path) as (class, debug text of its properties).
fn exports(mount: &RelaunchMount, package: &str) -> Result<Vec<(String, String)>, String> {
    let (container, index) = mount.set.locate_path(package).ok_or_else(|| format!("missing {package}"))?;
    let raw = container.read_entry(index).map_err(|e| e.to_string())?;
    let mut header = ZenPackageHeader::parse(&raw).map_err(|e| e.to_string())?;
    header.populate_imported_packages(container.toc.chunk_ids[index].id, &mount.set);
    let cx = PropContext::ue5(&header, mount.global_script.as_ref(), mount.usmap.as_ref());
    let mut out = Vec::new();
    for exp in header.resolved_exports(cx.global) {
        let (props, _) = read_export_object_partial(&raw, exp.index, &cx).map_err(|e| e.to_string())?;
        let mut refs = Vec::new();
        for (key, value) in &props {
            if key == "ParticleEffectData" {
                for entry in value.as_array().into_iter().flatten().filter_map(|v| v.as_struct()) {
                    refs.extend(entry.get("ParticleEffect").and_then(|v| v.as_object_path()));
                }
            }
        }
        out.push((exp.class_path.clone(), refs.join("|")));
    }
    Ok(out)
}

/// Prints, per ring-out package, how many of its systems' emitters the beta can draw.
pub fn probe_ringouts(relaunch_dir: &Path, materials_pack: &Path, packages: &[String]) -> Result<(), String> {
    let mount = open_relaunch_mount(relaunch_dir, &InspectOptions::default(), true).map_err(|e| e.to_string())?;
    let base = Pack::open("material", materials_pack).map_err(|e| e.to_string())?;
    let none = IndexMap::new();
    for package in packages {
        let found = match exports(&mount, package) {
            Ok(found) => found,
            Err(e) => {
                println!("{package}: {e}");
                continue;
            }
        };
        let systems: Vec<String> = found
            .iter()
            .flat_map(|(_, refs)| refs.split('|'))
            .filter(|r| !r.is_empty())
            .map(str::to_owned)
            .collect();
        let (mut drawn, mut total, mut errors) = (0, 0, Vec::new());
        for system in &systems {
            let name = system.split('.').next().unwrap_or(system);
            if let Ok(parts) = exports(&mount, &format!("{name}.uasset")) {
                total += parts.iter().filter(|(class, _)| class.ends_with("ParticleSpriteEmitter")).count();
            }
            match super::particles::convert_system(&mount, system, &base, &none) {
                Ok((_, count)) => drawn += count,
                Err(e) => errors.push(e),
            }
        }
        let name = package.rsplit('/').next().unwrap_or(package);
        println!("{name}: {} systems, {drawn} of {total} emitters{}", systems.len(), match errors.first() {
            Some(e) => format!(" | {e}"),
            None => String::new(),
        });
    }
    Ok(())
}
