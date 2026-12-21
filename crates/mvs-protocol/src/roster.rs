//! The port's playable characters by key: the id list the server picks from (a pre-match's pick,
//! the queue's bots) and every part of the program names its fighters by.

/// The characters by key, in roster order.
pub const CHARACTERS: [&str; 23] = [
    "shaggy",
    "morty",
    "irongiant",
    "wonderwoman",
    "harley",
    "superman",
    "lebron",
    "arya",
    "batman",
    "creature",
    "blackadam",
    "bugs",
    "rick",
    "taz",
    "steven",
    "garnet",
    "finn",
    "jake",
    "tomandjerry",
    "velma",
    "marvin",
    "stripe",
    "gizmo",
];

/// The character a match falls back on.
pub const DEFAULT_CHARACTER: &str = "shaggy";

/// (mods) The custom characters this game has installed, which a host core in this process accepts beside
/// [`CHARACTERS`]. Empty in a relay server.
static MODDED: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// (mods) Sets the installed custom characters' keys.
pub fn set_modded(keys: Vec<String>) {
    *MODDED.write().unwrap_or_else(std::sync::PoisonError::into_inner) = keys;
}

/// (mods) Whether any custom character is installed.
pub fn modded() -> bool {
    !MODDED.read().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
}

/// The playable character named `key`: one of [`CHARACTERS`] or an installed custom one.
pub fn playable(key: &str) -> Option<String> {
    CHARACTERS.iter().find(|&&x| x == key).map(|x| (*x).to_string()).or_else(|| {
        MODDED.read().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|x| *x == key).cloned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_character_is_playable_once_installed() {
        assert_eq!(playable("redx"), None);
        set_modded(vec!["redx".into()]);
        assert_eq!(playable("redx"), Some("redx".into()));
        assert_eq!(playable("shaggy"), Some("shaggy".into()));
        assert_eq!(playable("nobody"), None);
        set_modded(Vec::new());
        assert!(!modded());
    }
}
