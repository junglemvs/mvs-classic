//! (mods) Modded cosmetics online: a modded taunt or ring-out (its asset name starts with [`MOD`]) plays only when
//! every game of the match has the same cosmetic packs. The host marks the match's names when they all do; each game
//! drops the unmarked ones, so a host without this rule leaves them off for everyone.

use std::sync::OnceLock;

use crate::setup::MatchSetupWire;

/// This game's cosmetic pack id (letters and digits), set once; unset or '' none.
pub static COSMETIC_ID: OnceLock<String> = OnceLock::new();

pub const MOD: &str = "Mod_";
const OK: &str = "OkMod_";

fn each(setup: &mut MatchSetupWire, f: impl Fn(&mut String)) {
    for p in &mut setup.players {
        p.taunts.iter_mut().flatten().for_each(&f);
        p.ring_out.iter_mut().for_each(&f);
    }
}

/// The host's side: every game of this match has the packs.
pub fn allow(setup: &mut MatchSetupWire) {
    each(setup, |n| {
        if let Some(rest) = n.strip_prefix(MOD) {
            *n = format!("{OK}{rest}");
        }
    });
}

/// A game's side, on match.start: the marked names are the mods', the unmarked modded ones are dropped.
pub fn receive(setup: &mut MatchSetupWire) {
    each(setup, |n| {
        if let Some(rest) = n.strip_prefix(OK) {
            *n = format!("{MOD}{rest}");
        } else if n.starts_with(MOD) {
            n.clear();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modded_names_need_the_hosts_mark() {
        let mut s = MatchSetupWire { players: vec![Default::default()], ..Default::default() };
        s.players[0].taunts = Some(vec!["Mod_Taunt_A".into(), "Taunt_B".into()]);
        let mut unmarked = s.clone();
        receive(&mut unmarked);
        assert_eq!(unmarked.players[0].taunts.as_deref().unwrap(), ["", "Taunt_B"]);
        allow(&mut s);
        receive(&mut s);
        assert_eq!(s.players[0].taunts.as_deref().unwrap(), ["Mod_Taunt_A", "Taunt_B"]);
    }
}
