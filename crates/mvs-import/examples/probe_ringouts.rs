//! (mods) Prints how much of each of the rerelease's ring-outs the beta can draw.

use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let list = std::fs::read_to_string(&args[3]).map_err(|e| e.to_string())?;
    let packages: Vec<String> = list.lines().map(str::to_owned).collect();
    mvs_import::relaunch::probe_ringouts(Path::new(&args[1]), Path::new(&args[2]), &packages)
}
