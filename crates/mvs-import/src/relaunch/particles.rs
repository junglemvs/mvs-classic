//! Maps cooked Relaunch Cascade assets onto Classic's particle-system binder.

use indexmap::IndexMap;
use mvs_iostore::props::{PropContext, UeValue, read_export_object_partial};
use mvs_iostore::{RelaunchMount, ZenPackageHeader};
use mvs_store::Pack;

use crate::json::{self, Json};
use crate::kind::KindError;
use crate::kinds::particles::system::{BindSystemOpts, ParticleObject, bind_system_source};

fn json_value(value: &UeValue) -> Json {
    match value {
        UeValue::Bool(value) => Json::Bool(*value),
        UeValue::Int(value) => Json::Num(*value as f64),
        UeValue::UInt(value) => Json::Num(*value as f64),
        UeValue::Float(value) => Json::Num(f64::from(*value)),
        UeValue::Double(value) => Json::Num(*value),
        UeValue::Str(value) | UeValue::Name(value) | UeValue::Text(value) | UeValue::Enum(value) => {
            Json::Str(value.clone())
        }
        UeValue::Object(_) | UeValue::SoftObject { .. } => value.as_object_path().map_or(Json::Null, Json::Str),
        UeValue::Array(values) => Json::Arr(values.iter().map(json_value).collect()),
        UeValue::Struct(fields) => {
            Json::Obj(fields.iter().map(|(key, value)| (key.clone(), json_value(value))).collect())
        }
        _ => Json::Null,
    }
}

pub(super) fn convert_system(
    mount: &RelaunchMount,
    path: &str,
    base_materials: &Pack,
    materials: &IndexMap<String, Vec<u8>>,
) -> Result<(Vec<u8>, usize), String> {
    let (package, _) = path.rsplit_once('.').ok_or_else(|| format!("invalid particle object path {path}"))?;
    let package_file = format!("{package}.uasset");
    let (container, index) = mount.set.locate_path(&package_file).ok_or_else(|| format!("missing {package_file}"))?;
    let raw = container.read_entry(index).map_err(|e| e.to_string())?;
    let mut header = ZenPackageHeader::parse(&raw).map_err(|e| e.to_string())?;
    header.populate_imported_packages(container.toc.chunk_ids[index].id, &mount.set);
    let cx = PropContext::ue5(&header, mount.global_script.as_ref(), mount.usmap.as_ref());
    let exports: IndexMap<_, _> = header
        .resolved_exports(cx.global)
        .into_iter()
        .map(|exp| (header.export_object_path(exp.index, cx.global).to_ascii_lowercase(), exp))
        .collect();
    let lookup = |path: &str| {
        let export = exports.get(&path.to_ascii_lowercase()).ok_or_else(|| KindError::NotFound(path.into()))?;
        let (props, _) = read_export_object_partial(&raw, export.index, &cx)
            .map_err(|e| KindError::Failed(format!("{path}: {e}")))?;
        Ok(ParticleObject {
            class: export.class_path.clone(),
            props: props.iter().map(|(key, value)| (key.clone(), json_value(value))).collect(),
        })
    };
    let opts = BindSystemOpts {
        leave_out: Some(&|material| Ok(!base_materials.has(material) && !materials.contains_key(material))),
        ..BindSystemOpts::default()
    };
    // Mesh emitters need their converted loose meshes and material bindings before they can draw.
    let system =
        bind_system_source(&lookup, &|_| Ok(false), &|_| unreachable!(), path, &opts).map_err(|e| e.to_string())?;
    let count = system.system.get("emitters").and_then(Json::as_array).map_or(0, <[Json]>::len);
    if count == 0 {
        return Err(format!("{path}: none of its particle emitters have supported meshes and materials"));
    }
    let encoded = json::to_vec(&system).map_err(|e| e.to_string())?;
    Ok((encoded, count))
}
