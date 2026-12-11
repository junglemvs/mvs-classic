//! port_announcers <relaunch dir> <init bank entry> <groups.json> <out dir>
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let init = std::fs::read(&a[1]).map_err(|e| e.to_string())?;
    let groups = serde_json::from_str(&std::fs::read_to_string(&a[2]).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    mvs_import::relaunch::export_announcers(a[0].as_ref(), &init, &groups, a[3].as_ref())
}
