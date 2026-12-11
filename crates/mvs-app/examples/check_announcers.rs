//! (mods) Prints the announcers the game reads from a store, and whether each one's events are all known.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).ok_or("usage: check_announcers <store>")?;
    let store = mvs_store::Store::open(std::path::Path::new(&dir))?;
    let menu = mvs_ui::bundle::Bundle::load(&store, "menu")?.menu.ok_or("no menu data")?;
    let init = mvs_data::sound::load_init(&store)?;
    println!("{} announcers in the menu", menu.cosmetics.announcer.len());
    for item in &menu.cosmetics.announcer {
        let pack = mvs_data::stored_announcer_pack(&store, &item.path)?;
        let missing = pack.rows.iter().filter(|row| !init.events.contains_key(&row.3)).count();
        println!("{} -> {} ({} lines, {missing} missing)", item.name, pack.name, pack.rows.len());
    }
    Ok(())
}
