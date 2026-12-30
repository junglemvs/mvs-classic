//! The port's own Banana Guard perk buff: `Buff_BananaGuard_BananasRage_C` (Bananas Rage). Not in the build.
//!
//! The perk's passive buff. A hit by an enemy that leaves its owner over `DamageRequiredToActivate` (its class
//! defaults; 100 when absent; strictly, as One Last Zoinks) spawns `RageBuff` (its class defaults; a data buff the
//! character defines, `Buff_BananaGuard_Rage_C` when absent) on the owner for `RageDuration` seconds (15 when absent),
//! once a life: being defeated arms it again. Its state is the [`BuffExt::DyingRage`] pair: `bound` is whether it is
//! armed, `activated` whether it went off this life. While the boost lasts the owner shows the rage look its
//! Comp_Pawn_Rage names (RedEyes, RedAura: [`rage_vfx`]), switched off when the boost is gone or the owner is defeated.

use crate::actors::ActorRef;
use crate::combat::buffs::{BuffExt, spawn_buff};
use crate::combat::defense::rage_vfx;
use crate::combat::{BuffClass, BuffRef};
use crate::fighter::FighterId;
use crate::fighter::common::buff_def;
use crate::registry::entries::BuffHooks;
use crate::registry::props::{buff, buff_mut, name, num, text};
use crate::registry::signals::{BuffSignal, BuffSignalArg};
use crate::registry::{BuffEntry, Registry, RegistryError};
use crate::world::World;

/// The perk buff's class name.
pub const BANANAS_RAGE: &str = "Buff_BananaGuard_BananasRage_C";
/// The boost it gives when its class defaults name none.
const RAGE_BUFF: &str = "Buff_BananaGuard_Rage_C";
/// The damage it needs when its class defaults give none.
const NEED: crate::Real = 100.0;
/// The boost's seconds when its class defaults give none.
const DURATION: crate::Real = 15.0;

fn set(w: &mut World, b: BuffRef, activated: bool) {
    if let Some(e) = buff_mut(w, b) {
        e.ext = BuffExt::DyingRage { bound: true, activated };
    }
}

/// The class of the boost it gives (its class defaults' `RageBuff`).
fn boost_class(w: &World, f: FighterId, b: BuffRef) -> Option<crate::names::Name> {
    let e = buff(w, b)?;
    let d = buff_def(w, ActorRef::Fighter(f), e.cls);
    let cls = d.and_then(|d| text(d, "RageBuff")).unwrap_or(RAGE_BUFF);
    Some(name(w, cls))
}

/// The rage look off once the boost has gone.
fn rage_tick(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    if !w.fighter(f).rage.rage_fx || w.fighter(f).rage.rage_enabled {
        return false;
    }
    let Some(cls) = boost_class(w, f, b) else { return false };
    let on = w.fighter(f).buffs.buffs.iter().any(|x| x.cls == cls && x.frames > 0.0);
    if !on {
        rage_vfx(w, f, false);
    }
    false
}

fn rage_begin(w: &mut World, _f: FighterId, b: BuffRef, _from: Option<FighterId>, _d: Option<crate::Real>) {
    set(w, b, false);
}

fn rage_on(w: &mut World, f: FighterId, b: BuffRef, s: BuffSignal, _a: &BuffSignalArg) -> bool {
    let Some(e) = buff(w, b) else { return false };
    let BuffExt::DyingRage { activated, .. } = e.ext else { return false };
    match s {
        // A new life: armed again.
        BuffSignal::BfDefeated | BuffSignal::PlayerKnockedOut => {
            if activated {
                set(w, b, false);
                if w.fighter(f).rage.rage_fx && !w.fighter(f).rage.rage_enabled {
                    rage_vfx(w, f, false);
                }
            }
            false
        }
        BuffSignal::HitByEnemy if !activated => {
            let d = buff_def(w, ActorRef::Fighter(f), e.cls);
            let need = d.and_then(|d| num(d, "DamageRequiredToActivate")).unwrap_or(NEED);
            let secs = d.and_then(|d| num(d, "RageDuration")).unwrap_or(DURATION);
            let cls = d.and_then(|d| text(d, "RageBuff")).unwrap_or(RAGE_BUFF).to_owned();
            if w.fighter(f).stats.damage <= need {
                return false;
            }
            set(w, b, true);
            let cls = name(w, &cls);
            if spawn_buff(w, f, cls, secs, Some(1), Some(f), false, Some(f)).is_some() {
                rage_vfx(w, f, true);
            }
            false
        }
        _ => false,
    }
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    let hooks = BuffHooks { begin: Some(rage_begin), tick: Some(rage_tick), on: Some(rage_on), ..BuffHooks::default() };
    r.buffs.enter(BANANAS_RAGE, BuffEntry::new(BuffClass::BuffBananaGuardBananasRage, hooks))?;
    Ok(())
}
