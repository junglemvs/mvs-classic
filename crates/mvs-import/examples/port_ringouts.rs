//! port_ringouts <relaunch dir> <material pack> <init bank entry> <list file> <out dir>
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let init = std::fs::read(&a[2]).map_err(|e| e.to_string())?;
    let list = std::fs::read_to_string(&a[3]).map_err(|e| e.to_string())?;
    let packages: Vec<String> = list.lines().map(str::to_owned).collect();
    mvs_import::relaunch::export_ringouts(a[0].as_ref(), a[1].as_ref(), &init, &packages, a[4].as_ref())
}
