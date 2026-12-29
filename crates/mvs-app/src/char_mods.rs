//! (the port's own) Custom character files a player drops in: a `.mvschar` bundle (`--pack-char-mod`) in the mods
//! folder (`<data>/mods`, beside the store) is installed into the store's chars layer when the game opens the store,
//! and again only when the file changes; a file dragged onto the launcher or the game (`.mvschar`, or a
//! `<key>.tune.json` live tune) is copied into that folder first. No Relaunch install is read: the bundle carries the
//! character as it was imported.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The mods folder of a store: `<store>/../mods` (`<data>/mods`).
pub fn mods_dir_of_store(store_dir: &Path) -> PathBuf {
    store_dir.parent().unwrap_or(store_dir).join("mods")
}

/// The file the last install of each bundle is noted in, in the mods folder: one line per bundle, its file name,
/// size and modified time.
const STAMPS: &str = "mvschar-installed.txt";
/// The install log a player can read (the game has no console on Windows).
const LOG: &str = "mvschar-install.log";
/// (the fork's own) The stamps file's line for the characters' switches: the keys switched off, sorted.
const OFF_STAMP: &str = "*off";

/// A file the player can drop: a character bundle, a live tune, a single-file skin mod or a perk pack.
pub fn is_droppable(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    p.is_file() && [".mvschar", ".tune.json", ".mvsskins", ".mvsperks"].iter().any(|ext| name.ends_with(ext))
}

/// Takes the dropped files out of a program's arguments (a file dragged onto an exe arrives as its only argument):
/// the rest stays for the program.
pub fn take_dropped(args: Vec<String>) -> (Vec<PathBuf>, Vec<String>) {
    let (dropped, rest): (Vec<String>, Vec<String>) = args.into_iter().partition(|a| is_droppable(Path::new(a)));
    (dropped.into_iter().map(PathBuf::from).collect(), rest)
}

/// Copies dropped files into `<data>/mods`, each under its own name (a tune's name is its character key). Returns
/// one line per file for the log.
pub fn copy_dropped(data_dir: &Path, files: &[PathBuf]) -> Vec<String> {
    let dir = data_dir.join("mods");
    let mut notes = Vec::new();
    if files.is_empty() {
        return notes;
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        notes.push(format!("{}: {e}", dir.display()));
        return notes;
    }
    let managed = crate::mods_host::official_bridge().is_some();
    for f in files {
        let Some(name) = f.file_name() else { continue };
        let to = dir.join(name);
        if std::path::absolute(f).ok() != std::path::absolute(&to).ok() {
            match std::fs::copy(f, &to) {
                Ok(_) => notes.push(format!("copied {} to {}", f.display(), to.display())),
                Err(e) => {
                    notes.push(format!("copy {} to {}: {e}", f.display(), to.display()));
                    continue;
                }
            }
        }
        if managed && let Some(key) = dropped_gameplay_key(&to) {
            let marker = dir.join(format!("{key}.off"));
            match std::fs::remove_file(&marker) {
                Ok(()) => notes.push(format!("enabled {key} for the playtest")),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    notes.push(format!("enable {key}: {e}"));
                }
                Err(_) => {}
            }
        }
    }
    append_log(&dir, &notes);
    notes
}

/// An explicit drop can re-enable a gameplay bundle previously turned off in this playtest.
fn dropped_gameplay_key(path: &Path) -> Option<String> {
    if path.file_name()?.to_str()?.eq_ignore_ascii_case("Arya-Extra-Perks.mvsperks") {
        return Some(mvs_store::ARYA_PERKS_KEY.into());
    }
    if !path.extension()?.eq_ignore_ascii_case("mvschar") {
        return None;
    }
    let manifest = mvs_release::zip::entries(path).ok()?.into_iter().find(|entry| entry.name == "charmod.json")?;
    let mut bytes = Vec::new();
    mvs_release::zip::extract_entry(path, manifest.index, 64 * 1024, &mut bytes).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let key = json.get("key")?.as_str()?;
    mvs_import::custom_chars::validate_key(key).ok()?;
    Some(key.into())
}

fn stamp_of(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{} {t}", m.len()))
}

fn append_log(dir: &Path, lines: &[String]) {
    use std::io::Write as _;
    if lines.is_empty() {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(LOG)) {
        for l in lines {
            let _ = writeln!(f, "{l}");
        }
    }
}

/// (the port's own) The folder beside the game's exe (`game\mods` in a release) holding the character bundles the
/// release ships: an update of the program brings their new versions, and [`copy_shipped`] hands each to the
/// player's mods folder, where [`install_dropped`] takes it.
pub const SHIPPED_DIR: &str = "mods";
/// The file in the player's mods folder the last copy of each shipped bundle is noted in: its name and the shipped
/// file's size and modified time.
const SHIPPED_STAMPS: &str = "mvschar-shipped.txt";
/// (the fork's own) A fighter package the game ships (`game/mods/<id>.mvsfighter`, a zip): installed into the
/// fighters folder by [`copy_shipped`].
pub const SHIPPED_FIGHTER_EXT: &str = "mvsfighter";

/// Copies each `.mvschar` (and single-file `.mvsskins`) the release ships beside this exe into the store's mods folder when it changed in the
/// release since its last copy, or is missing there. Run before [`install_dropped`].
pub fn copy_shipped(store_dir: &Path) -> Vec<String> {
    let Some(from) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(SHIPPED_DIR))) else {
        return Vec::new();
    };
    copy_shipped_from(&from, &mods_dir_of_store(store_dir))
}

/// [`copy_shipped`] from the folder `from` into the mods folder `to`. A bundle is copied under a temporary name
/// and then renamed, so a copy cut short is never installed.
fn copy_shipped_from(from: &Path, to: &Path) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(from) else { return Vec::new() };
    let mut bundles: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        // (the fork's own) single-file skin mods too: the store reads them from the mods folder as they lie
        .filter(|p| {
            p.is_file()
                && p.extension().is_some_and(|x| {
                    x.eq_ignore_ascii_case("mvschar")
                        || x.eq_ignore_ascii_case("mvsskins")
                        || x.eq_ignore_ascii_case(SHIPPED_FIGHTER_EXT)
                })
        })
        .collect();
    if bundles.is_empty() || std::path::absolute(from).ok() == std::path::absolute(to).ok() {
        return Vec::new();
    }
    bundles.sort();
    let mut notes = Vec::new();
    if let Err(e) = std::fs::create_dir_all(to) {
        notes.push(format!("{}: {e}", to.display()));
        return notes;
    }
    let stamps_path = to.join(SHIPPED_STAMPS);
    let old = std::fs::read_to_string(&stamps_path).unwrap_or_default();
    let mut stamps: Vec<(String, String)> =
        old.lines().filter_map(|l| l.split_once('\t')).map(|(n, s)| (n.to_owned(), s.to_owned())).collect();
    // (the fork's own) a file an earlier release shipped and this one does not (0.4.x's jason.mvschar, now a fighter
    // package) leaves the mods folder: it was the game's, not the player's
    let shipping: Vec<String> =
        bundles.iter().filter_map(|b| b.file_name().and_then(|n| n.to_str()).map(str::to_owned)).collect();
    stamps.retain(|(n, _)| {
        if shipping.contains(n) || n.contains(['/', '\\', ':']) {
            return true;
        }
        let gone = to.join(n);
        if gone.is_file() {
            match std::fs::remove_file(&gone) {
                Ok(()) => notes.push(format!("removed {n}: this release no longer ships it")),
                Err(e) => {
                    notes.push(format!("remove {}: {e}", gone.display()));
                    return true;
                }
            }
        }
        false
    });
    for b in &bundles {
        let name = b.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
        let Some(now) = stamp_of(b) else { continue };
        // (the fork's own) a fighter package (a zip of `<id>/fighter.toml`...) goes to the fighters folder, turned on
        // the first time it comes
        if b.extension().is_some_and(|x| x.eq_ignore_ascii_case(SHIPPED_FIGHTER_EXT)) {
            let known = stamps.iter().find(|(n, _)| *n == name).map(|(_, s)| s.clone());
            if known.as_deref() == Some(now.as_str()) {
                continue;
            }
            let data = to.parent().unwrap_or(to);
            match crate::packages::install::install_shipped(data, b, known.is_none()) {
                Ok(line) => {
                    notes.push(line);
                    stamps.retain(|(n, _)| *n != name);
                    stamps.push((name, now));
                }
                Err(e) => notes.push(format!("install {}: {e}", b.display())),
            }
            continue;
        }
        let dest = to.join(&name);
        if dest.is_file() && stamps.iter().any(|(n, s)| *n == name && *s == now) {
            continue;
        }
        let part = to.join(format!("{name}.part"));
        let copied = std::fs::copy(b, &part).and_then(|_| std::fs::rename(&part, &dest));
        match copied {
            Ok(()) => {
                notes.push(format!("copied {name} from the game's folder"));
                stamps.retain(|(n, _)| *n != name);
                stamps.push((name, now));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                notes.push(format!("copy {} to {}: {e}", b.display(), dest.display()));
            }
        }
    }
    let mut text = String::new();
    for (n, s) in &stamps {
        text.push_str(n);
        text.push('\t');
        text.push_str(s);
        text.push('\n');
    }
    if text != old
        && let Err(e) = std::fs::write(&stamps_path, text)
    {
        notes.push(format!("{}: {e}", stamps_path.display()));
    }
    append_log(to, &notes);
    notes
}

/// Installs every `.mvschar` in the store's mods folder that is new or changed since its last install. Run before
/// the store opens. Returns one line per bundle looked at (also appended to the mods folder's log); a bundle that
/// fails is noted and the game goes on without it.
pub fn install_dropped(store_dir: &Path) -> Vec<String> {
    let dir = mods_dir_of_store(store_dir);
    let Ok(read) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut bundles: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mvschar")))
        .collect();
    if bundles.is_empty() {
        return Vec::new();
    }
    bundles.sort();
    let stamps_path = dir.join(STAMPS);
    let old = std::fs::read_to_string(&stamps_path).unwrap_or_default();
    let mut stamps: Vec<(String, String)> =
        old.lines().filter_map(|l| l.split_once('\t')).map(|(n, s)| (n.to_owned(), s.to_owned())).collect();
    let mut notes = Vec::new();
    // (the fork's own) every bundle in one layer, rebuilt whole when one is new or changed or a character's switch
    // (`<key>.off` in the mods folder) changed: the switches are noted as the stamp line OFF_STAMP
    let off = |key: &str| dir.join(format!("{key}.off")).exists();
    let mut want: Vec<(String, String)> = Vec::new();
    for b in &bundles {
        let name = b.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
        let Some(now) = stamp_of(b) else { continue };
        want.push((name, now));
    }
    let mut offs: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".off")).map(str::to_owned))
        .collect();
    offs.sort();
    want.push((OFF_STAMP.to_owned(), offs.join(",")));
    let same = want.iter().all(|w| stamps.contains(w)) && stamps.iter().all(|s| want.contains(s));
    // (the fork's own) the layer is built over the base store's packs: a base store built or rebuilt after the last
    // install (a first start, a game update) leaves it stale, and the store then ignores it (`open_chars`), though no
    // bundle or switch changed. Players saw only Jason until they flipped a switch.
    if !same || !layer_current(store_dir) {
        match mvs_import::relaunch::install_char_mods(&bundles, store_dir, &off) {
            Ok(log) => {
                notes.extend(log.lines().skip(1).map(str::to_owned));
                stamps = want;
            }
            Err(e) => notes.push(format!("character bundles: {e}")),
        }
    }
    let mut text = String::new();
    for (n, s) in &stamps {
        text.push_str(n);
        text.push('\t');
        text.push_str(s);
        text.push('\n');
    }
    if text != old
        && let Err(e) = std::fs::write(&stamps_path, text)
    {
        notes.push(format!("{}: {e}", stamps_path.display()));
    }
    append_log(&dir, &notes);
    notes
}

/// The custom character layer of `store_dir` reads and was built over its base store as that store is now.
fn layer_current(store_dir: &Path) -> bool {
    let Some(base) = std::fs::read_to_string(store_dir.join("store.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<mvs_store::Manifest>(&t).ok())
    else {
        return false;
    };
    matches!(
        mvs_store::chars_layer::read_chars(&mvs_store::chars_layer::chars_dir(store_dir)),
        Ok(Some(m)) if m.current_for(&base)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_droppable_files() {
        let dir = std::env::temp_dir().join(format!("mvs-char-mods-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let bundle = dir.join("marceline.mvschar");
        let tune = dir.join("marceline.tune.json");
        std::fs::write(&bundle, b"x").expect("write");
        std::fs::write(&tune, b"{}").expect("write");
        let args = vec![
            "--play".to_owned(),
            bundle.display().to_string(),
            dir.join("missing.mvschar").display().to_string(),
            tune.display().to_string(),
        ];
        let (dropped, rest) = take_dropped(args);
        assert_eq!(dropped, vec![bundle.clone(), tune.clone()]);
        assert_eq!(rest.len(), 2);

        let data = dir.join("data");
        let notes = copy_dropped(&data, &dropped);
        assert_eq!(notes.len(), 2);
        assert!(data.join("mods").join("marceline.mvschar").is_file());
        assert!(data.join("mods").join("marceline.tune.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shipped_bundle_is_copied_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("mvs-char-mods-shipped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let from = dir.join("game").join(SHIPPED_DIR);
        let to = dir.join("data").join("mods");
        std::fs::create_dir_all(&from).expect("temp dir");
        std::fs::write(from.join("joker.mvschar"), b"one").expect("write");
        std::fs::write(from.join("notes.txt"), b"not a bundle").expect("write");
        assert_eq!(copy_shipped_from(&from, &to), vec!["copied joker.mvschar from the game's folder".to_owned()]);
        assert_eq!(std::fs::read(to.join("joker.mvschar")).expect("read"), b"one");
        assert!(!to.join("notes.txt").exists());
        // the same shipped file: nothing copied again
        assert!(copy_shipped_from(&from, &to).is_empty());
        // the player's copy gone: copied again
        std::fs::remove_file(to.join("joker.mvschar")).expect("remove");
        assert_eq!(copy_shipped_from(&from, &to).len(), 1);
        // a new release's bundle (another size): copied over the old one
        std::fs::write(from.join("joker.mvschar"), b"two, longer").expect("write");
        assert_eq!(copy_shipped_from(&from, &to).len(), 1);
        assert_eq!(std::fs::read(to.join("joker.mvschar")).expect("read"), b"two, longer");
        assert!(!to.join("joker.mvschar.part").exists());
        // a single-file skin mod is shipped the same way
        std::fs::write(from.join("FoxyShaggy.mvsskins"), b"skin").expect("write");
        assert_eq!(copy_shipped_from(&from, &to), vec!["copied FoxyShaggy.mvsskins from the game's folder".to_owned()]);
        assert_eq!(std::fs::read(to.join("FoxyShaggy.mvsskins")).expect("read"), b"skin");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_mods_folder_installs_nothing() {
        let dir = std::env::temp_dir().join(format!("mvs-char-mods-none-{}", std::process::id()));
        assert_eq!(install_dropped(&dir.join("store")), Vec::<String>::new());
    }
}
