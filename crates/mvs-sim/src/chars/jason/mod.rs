//! Jason (C035), a character added by the mod package `jason` (made by Dispat). His data ships its own anim notify
//! classes, buffs and conditions (AnimNotify_Jason*, Buff_Jason_*, Jason*Condition); this module is their code,
//! written for this fork from the classes' parameters and the official move texts (C035Moves) and buff numbers of the
//! Unreal 5 build. Nothing here runs for a match without Jason: every entry is a Jason class, and the state is his.
//!
//! - AnimNotify_JasonWalk {Speed, Stop}: while on, he moves along his facing at Speed (units a second); Stop: the
//!   horizontal speed is 0 at the end.
//! - AnimNotify_JasonClamp {X, Y, MaxX, MaxY}: the velocity clamped to +-MaxX / +-MaxY on the axes asked for, once
//!   (an instant) or every frame while on.
//! - AnimNotify_JasonGravity {Falling, Scale, Sink, Still}: while on, gravity x Scale; Sink >= 0 caps the fall
//!   speed; Falling off holds the height (no vertical speed); Still stops him at the start. The gravity he had is
//!   given back at the end.
//! - AnimNotify_JasonNoHitPause: while on, his own hits give him no hit pause.
//! - AnimNotify_JasonRage: the attack's rage window; an Unstoppable Rage (Buff_Jason_UndyingRage_C, its
//!   DealtDamageMods x1.2 damage, x1.375 knockback) is spent at its end: "his next attack does more damage and
//!   knockback".
//! - AnimNotify_JasonSelfDamage {PerSecond}: while the neutral special charges he takes PerSecond damage a second.
//! - AnimNotify_JasonUndying: the neutral special's release: Buff_Jason_Undying_C (its armor: no knockback, no
//!   hitstun) and gray health GrayHealthMin..GrayHealthMax by the part of the charge he held, the rage buff, and every
//!   ally within AllyRange gets Buff_Jason_UndyingAlly_C and its GrayHealth. The Undying buff ends when its gray
//!   health is gone ("Jason cannot take knockback while he has gray health").
//! - JasonHasUndyingCondition / JasonNoUndyingCondition: an Unstoppable Rage is on (the neutral special is the
//!   scream).
//! - AnimNotify_JasonScream: the scream spends the rage (the rage scream's stun is its Hitframe's own on-hit buff).
//! - AnimNotify_JasonLandSlash {Montage}: landing while on plays Montage.
//! - AnimNotify_JasonHeldHit {Hit, Release}: a hit on the fighters he holds (Buff_Jason_Held / HeldAxe / Bagged,
//!   holds of `combat::holds`); Release lets them go first.
//! - JasonBagHoldingCondition: he holds a fighter in the sleeping bag.
//! - AnimNotify_JasonBehindYou: with the Monstrous Sidestep perk (Buff_Jason_MonstrousSidestep_C {Reach, Height,
//!   MaxTravel, Gap}) the mist step ends behind the nearest enemy ahead of him, facing them.
//! - The sleeping bag's drag loop (Ground_Special_D / SB_Swing's Drag section loops on itself) ends once he holds
//!   no one in the bag.
//! - A thrown bag (SB_Throw's releasing JasonHeldHit on a Bagged fighter): for 1 s while the thrown fighter is in
//!   hitstun, each other enemy within BagFlightRadius of it takes Bagged's FlightHit, once.
//! - Resurrectionist (Buff_Jason_Resurrectionist_C, the perk): the first time Jason or an ally would be rung out, he
//!   or she is pulled to the stage's centre instead (ResurrectionistActivated PullTime) and given
//!   Buff_Jason_ResurrectionistActivated_C (4 s); at its end, the ring-out (`world::blast::check_blast`).
// Deviation: Buff_Jason_Body_C is given by nothing in the data.

use crate::Real;
use crate::State;
use crate::actors::ActorRef;
use crate::chars::CharState;
use crate::combat::buffs::{buff_of, remove_buff, spawn_buff};
use crate::combat::defense::{add_temp_health_pack, remove_temp_health_pack};
use crate::combat::holds::{HoldHit, end_hold_buff};
use crate::events::NotifyRef;
use crate::fighter::anim::notify_data;
use crate::fighter::common::{allies, buff_def, peers};
use crate::fighter::{FighterId, actor_y, facing, grounded, set_facing};
use crate::math::{max, min};
use crate::name;
use crate::names::Name;
use crate::registry::entries::Condition;
use crate::registry::props::{flag, num_or, obj, text};
use crate::registry::{CharHooks, NotifyHandler, Registry, RegistryError};
use crate::world::World;

/// Jason's data key.
pub const KEY: &str = "jason";

const UNDYING: Name = name!("Buff_Jason_Undying_C");
const RAGE: Name = name!("Buff_Jason_UndyingRage_C");
const ALLY: Name = name!("Buff_Jason_UndyingAlly_C");
const SIDESTEP: Name = name!("Buff_Jason_MonstrousSidestep_C");
const BAGGED: Name = name!("Buff_Jason_Bagged_C");
const RESURRECT: Name = name!("Buff_Jason_Resurrectionist_C");
const RESURRECTED: Name = name!("Buff_Jason_ResurrectionistActivated_C");
/// The bag's drag loop and its montages.
const BAG_MONTAGES: [&str; 2] = ["Mvs_Jason_Ground_Special_D_Montage", "Mvs_Jason_Ground_Special_SB_Swing_Montage"];
/// A thrown bag's flight, in frames.
const BAG_FLIGHT: i32 = 60;
/// The gray health packs' kinds (Comp_Armor TempHealthType).
const GRAY: Name = name!("JasonUndying");
const GRAY_ALLY: Name = name!("JasonUndyingAlly");

/// Jason's own state.
#[derive(State, Debug, Default)]
pub struct JasonState {
    /// JasonWalk: the speed (units a second) and Stop, while on.
    pub walk: Option<(Real, bool)>,
    /// JasonClamp while on: X, Y, MaxX, MaxY.
    pub clamp_on: bool,
    pub clamp_x: bool,
    pub clamp_y: bool,
    pub clamp_max_x: Real,
    pub clamp_max_y: Real,
    /// JasonGravity while on: the scale, the sink cap (< 0 none), Falling; and the gravity scale it found.
    pub gravity: Option<(Real, Real, bool)>,
    pub gravity_was: Real,
    /// JasonNoHitPause windows on.
    pub no_hit_pause: i32,
    /// JasonRage windows on with a rage to spend.
    pub rage_armed: i32,
    /// JasonSelfDamage: the damage a frame while on; what he took and what the whole window would give.
    pub self_rate: Real,
    pub self_taken: Real,
    pub self_full: Real,
    /// JasonLandSlash while on: the montage.
    pub land_slash: Option<Name>,
    /// A thrown bag: the fighter in it, the frames left, who it already hit.
    pub bag_flight: Option<FighterId>,
    pub bag_flight_left: i32,
    pub bag_hit: Vec<FighterId>,
    /// Resurrectionist: used, and the fighter saved (rung out at its buff's end).
    pub resurrect_used: bool,
    pub resurrected: Option<FighterId>,
}

fn new_state(_w: &World, _f: FighterId) -> CharState {
    CharState::Jason(JasonState::default())
}

/// Jason's state, `None` for another fighter.
pub fn jason_of(w: &World, f: FighterId) -> Option<&JasonState> {
    match &w.fighter(f).cs {
        CharState::Jason(s) => Some(s),
        _ => None,
    }
}

fn jason_mut(w: &mut World, f: FighterId) -> Option<&mut JasonState> {
    match &mut w.fighter_mut(f).cs {
        CharState::Jason(s) => Some(s),
        _ => None,
    }
}

/// A JasonNoHitPause window is on: his own hits give him no hit pause (`combat::hit::dealt_hit_pause`).
pub fn no_hit_pause(w: &World, f: FighterId) -> bool {
    jason_of(w, f).is_some_and(|s| s.no_hit_pause > 0)
}

fn props(w: &World, f: FighterId, n: NotifyRef) -> mvs_data::value::Props {
    crate::fighter::match_side::notify_props(w, f, n).clone()
}

fn notify_secs(w: &World, f: FighterId, n: NotifyRef) -> Real {
    let data = w.data.clone();
    crate::math::narrow(notify_data(w, &data, f, n).dur)
}

/// A number of a buff class's defaults.
fn def_num(w: &World, f: FighterId, cls: Name, k: &str, d: Real) -> Real {
    buff_def(w, ActorRef::Fighter(f), cls).map_or(d, |p| num_or(p, k, d))
}

fn give(w: &mut World, f: FighterId, cls: Name, by: FighterId) {
    let dur = def_num(w, f, cls, "BuffDuration", 0.0);
    spawn_buff(w, f, cls, dur, None, Some(by), false, Some(by));
}

fn gray_left(w: &World, f: FighterId, kind: Name) -> Real {
    w.fighter(f).stats.temp_health.iter().filter(|p| p.kind == kind).map(|p| p.amount).sum()
}

// ---- movement

fn walk_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    let p = props(w, f, n);
    let v = (num_or(&p, "Speed", 0.0), flag(&p, "Stop"));
    if let Some(s) = jason_mut(w, f) {
        s.walk = Some(v);
    }
}

fn walk_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    let Some(s) = jason_mut(w, f) else { return };
    let stop = s.walk.take().is_some_and(|(_, stop)| stop);
    if stop {
        w.fighter_mut(f).body.vx = 0.0;
    }
}

/// A clamp: X, Y, MaxX, MaxY.
type Clamp = ((bool, bool), (Real, Real));

fn clamp_now(w: &mut World, f: FighterId, c: Clamp) {
    let ((cx, cy), (mx, my)) = c;
    let b = &mut w.fighter_mut(f).body;
    if cx {
        b.vx = max(min(b.vx, mx), -mx);
    }
    if cy {
        b.vy = max(min(b.vy, my), -my);
    }
}

fn clamp_of(w: &World, f: FighterId, n: NotifyRef) -> Clamp {
    let p = props(w, f, n);
    ((flag(&p, "X"), flag(&p, "Y")), (num_or(&p, "MaxX", 0.0).abs(), num_or(&p, "MaxY", 0.0).abs()))
}

fn clamp_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    let c = clamp_of(w, f, n);
    clamp_now(w, f, c);
    if notify_secs(w, f, n) > 0.0
        && let Some(s) = jason_mut(w, f)
    {
        let ((cx, cy), (mx, my)) = c;
        (s.clamp_on, s.clamp_x, s.clamp_y, s.clamp_max_x, s.clamp_max_y) = (true, cx, cy, mx, my);
    }
}

fn clamp_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.clamp_on = false;
    }
}

fn clamp_instant(w: &mut World, f: FighterId, n: NotifyRef) {
    let c = clamp_of(w, f, n);
    clamp_now(w, f, c);
}

fn gravity_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    let p = props(w, f, n);
    let g = (num_or(&p, "Scale", 1.0), num_or(&p, "Sink", -1.0), flag(&p, "Falling"));
    let was = w.fighter(f).moves.gravity_scale;
    if flag(&p, "Still") {
        let b = &mut w.fighter_mut(f).body;
        (b.vx, b.vy) = (0.0, 0.0);
    }
    if let Some(s) = jason_mut(w, f) {
        if s.gravity.is_none() {
            s.gravity_was = was;
        }
        s.gravity = Some(g);
    }
}

fn gravity_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    let Some(s) = jason_mut(w, f) else { return };
    if s.gravity.take().is_some() {
        let was = s.gravity_was;
        w.fighter_mut(f).moves.net_gravity = Some(was);
    }
}

fn no_hit_pause_begin(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.no_hit_pause += 1;
    }
}

fn no_hit_pause_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.no_hit_pause = (s.no_hit_pause - 1).max(0);
    }
}

// ---- the rage

fn rage_begin(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    let has = buff_of(w, f, RAGE).is_some();
    if has && let Some(s) = jason_mut(w, f) {
        s.rage_armed += 1;
    }
}

fn rage_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    let Some(s) = jason_mut(w, f) else { return };
    if s.rage_armed > 0 {
        s.rage_armed -= 1;
        remove_buff(w, f, Some(RAGE), None);
    }
}

fn self_damage_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    let p = props(w, f, n);
    let per = num_or(&p, "PerSecond", 0.0);
    let full = per * notify_secs(w, f, n);
    if let Some(s) = jason_mut(w, f) {
        s.self_rate = per / 60.0;
        s.self_taken = 0.0;
        s.self_full = full;
    }
}

fn self_damage_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.self_rate = 0.0;
    }
}

fn undying_begin(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    let (taken, full) = jason_of(w, f).map_or((0.0, 0.0), |s| (s.self_taken, s.self_full));
    let part = if full > 0.0 { max(min(taken / full, 1.0), 0.0) } else { 1.0 };
    let lo = def_num(w, f, UNDYING, "GrayHealthMin", 10.0);
    let hi = def_num(w, f, UNDYING, "GrayHealthMax", lo);
    let range = def_num(w, f, UNDYING, "AllyRange", 1200.0);
    give(w, f, UNDYING, f);
    add_temp_health_pack(w, f, GRAY, lo + (hi - lo) * part, true, 0.0);
    give(w, f, RAGE, f);
    let (x, y) = (w.fighter(f).body.x, actor_y(w, f));
    let near: Vec<FighterId> = allies(w, f)
        .filter(|&o| {
            let (dx, dy) = (w.fighter(o).body.x - x, actor_y(w, o) - y);
            dx * dx + dy * dy <= range * range
        })
        .collect();
    for o in near {
        let gray = def_num(w, f, ALLY, "GrayHealth", 0.0);
        give(w, o, ALLY, f);
        if gray > 0.0 {
            add_temp_health_pack(w, o, GRAY_ALLY, gray, true, 0.0);
        }
    }
}

fn scream_begin(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    remove_buff(w, f, Some(RAGE), None);
}

fn has_undying(w: &mut World, f: FighterId) -> bool {
    buff_of(w, f, RAGE).is_some()
}

fn no_undying(w: &mut World, f: FighterId) -> bool {
    !has_undying(w, f)
}

// ---- landing, holds, the mist step

fn land_slash_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    let p = props(w, f, n);
    let m = text(&p, "Montage").and_then(|s| w.names.get(s));
    if let Some(s) = jason_mut(w, f) {
        s.land_slash = m;
    }
}

fn land_slash_end(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.land_slash = None;
    }
}

fn held_hit(w: &mut World, f: FighterId, n: NotifyRef) {
    let p = props(w, f, n);
    let Some(hit) = obj(&p, "Hit").cloned() else { return };
    let release = flag(&p, "Release");
    let victims = w.fighter(f).holds.hold_victims.clone();
    for vic in victims {
        if release {
            if buff_of(w, vic, BAGGED).is_some()
                && let Some(s) = jason_mut(w, f)
            {
                (s.bag_flight, s.bag_flight_left, s.bag_hit) = (Some(vic), BAG_FLIGHT, vec![vic]);
            }
            end_hold_buff(w, vic);
        }
        w.fighter_mut(f).holds.hold_hits.push(HoldHit { vic, p: hit.clone() });
    }
}

fn held_hit_begin(w: &mut World, f: FighterId, n: NotifyRef, _k: i32) {
    held_hit(w, f, n);
}

fn bag_holding(w: &mut World, f: FighterId) -> bool {
    w.fighter(f).holds.hold_victims.iter().any(|&v| buff_of(w, v, BAGGED).is_some())
}

fn behind_you_begin(w: &mut World, f: FighterId, _n: NotifyRef, _k: i32) {
    if buff_of(w, f, SIDESTEP).is_none() {
        return;
    }
    let reach = def_num(w, f, SIDESTEP, "Reach", 3000.0);
    let height = def_num(w, f, SIDESTEP, "Height", 900.0);
    let travel = def_num(w, f, SIDESTEP, "MaxTravel", 2400.0);
    let gap = def_num(w, f, SIDESTEP, "Gap", 60.0);
    let dir = facing(w, f);
    let (x, y) = (w.fighter(f).body.x, actor_y(w, f));
    let team = w.fighter(f).team.team;
    let mut best: Option<(Real, FighterId)> = None;
    for &o in peers(w) {
        let fo = w.fighter(o);
        if o == f || fo.team.team == team || fo.life.dead > 0.0 {
            continue;
        }
        let ahead = (fo.body.x - x) * dir;
        if ahead <= 0.0 || ahead > reach || (actor_y(w, o) - y).abs() > height {
            continue;
        }
        if best.is_none_or(|(d, _)| ahead < d) {
            best = Some((ahead, o));
        }
    }
    let Some((_, o)) = best else { return };
    let r = crate::fighter::cap_radius(w, o) + crate::fighter::cap_radius(w, f) + gap;
    let tx = w.fighter(o).body.x + dir * r;
    let tx = x + max(min(tx - x, travel), -travel);
    let ty = actor_y(w, o);
    crate::fighter::moves::teleport_move(w, f, tx, ty);
    if let Some(s) = jason_mut(w, f) {
        s.walk = None;
    }
    w.fighter_mut(f).body.vx = 0.0;
    set_facing(w, f, -dir);
}

// ---- the bag

/// The drag loop with an empty bag: the montage ends.
fn bag_loop(w: &mut World, f: FighterId) {
    let Some(m) = &w.fighter(f).montages.montage else { return };
    let (name, pos) = (w.names.str(m.montage.name), m.pos);
    if !BAG_MONTAGES.contains(&name) {
        return;
    }
    let drag = crate::fighter::common::data_of(w, f)
        .fighter
        .montages
        .get(name)
        .and_then(|d| d.sections.iter().find(|x| x.name == "Drag").map(|x| x.t));
    if drag.is_some_and(|t| pos >= t) && !bag_holding(w, f) {
        crate::fighter::anim::stop_montage(w, f, Some(0.2), None);
    }
}

fn bag_flight(w: &mut World, f: FighterId) {
    let Some(s) = jason_mut(w, f) else { return };
    let Some(vic) = s.bag_flight else { return };
    s.bag_flight_left -= 1;
    if s.bag_flight_left < 0 || !crate::fighter::in_hitstun(w, vic) || w.fighter(vic).life.dead > 0.0 {
        if let Some(s) = jason_mut(w, f) {
            (s.bag_flight, s.bag_hit) = (None, Vec::new());
        }
        return;
    }
    let def = buff_def(w, ActorRef::Fighter(f), BAGGED);
    let Some(hit) = def.and_then(|d| obj(d, "FlightHit")).cloned() else { return };
    let radius = def_num(w, f, BAGGED, "BagFlightRadius", 157.5);
    let (x, y) = (w.fighter(vic).body.x, actor_y(w, vic));
    let team = w.fighter(f).team.team;
    let hit_already = jason_of(w, f).map(|s| s.bag_hit.clone()).unwrap_or_default();
    let near: Vec<FighterId> = peers(w)
        .iter()
        .copied()
        .filter(|&o| {
            let fo = w.fighter(o);
            let r = radius + crate::fighter::cap_radius(w, o);
            let (dx, dy) = (fo.body.x - x, actor_y(w, o) - y);
            let foe = o != f && fo.team.team != team && fo.life.dead <= 0.0;
            foe && !hit_already.contains(&o) && dx * dx + dy * dy <= r * r
        })
        .collect();
    for o in near {
        w.fighter_mut(f).holds.hold_hits.push(HoldHit { vic: o, p: hit.clone() });
        if let Some(s) = jason_mut(w, f) {
            s.bag_hit.push(o);
        }
    }
}

// ---- Resurrectionist

/// `world::blast::check_blast`, at a ring-out of fighter `v`: true when a Jason of its team (it too) with the perk
/// and his save unused takes it instead (the pull to the stage's centre).
pub fn resurrect(w: &mut World, v: FighterId) -> bool {
    let team = w.fighter(v).team.team;
    let saver = peers(w).iter().copied().find(|&j| {
        let unused = jason_of(w, j).is_some_and(|s| !s.resurrect_used);
        w.fighter(j).team.team == team && unused && buff_of(w, j, RESURRECT).is_some()
    });
    let Some(j) = saver else { return false };
    if let Some(s) = jason_mut(w, j) {
        (s.resurrect_used, s.resurrected) = (true, Some(v));
    }
    let [_, cy, cz] = w.fixed.stage_center.loc;
    let t = def_num(w, j, RESURRECTED, "PullTime", 0.6);
    let fv = w.fighter_mut(v);
    (fv.body.vx, fv.body.vy) = (0.0, 0.0);
    (fv.hit.hitstun, fv.hit.hitpause, fv.hit.launch) = (0.0, 0.0, None);
    crate::combat::holds::pull_start(w, v, -cy, cz, t, RESURRECTED, -1);
    give(w, v, RESURRECTED, j);
    true
}

/// The saved fighter's 4 s are over (its buff ended): the ring-out.
fn resurrect_tick(w: &mut World, f: FighterId) {
    let Some(v) = jason_of(w, f).and_then(|s| s.resurrected) else { return };
    if w.fighter(v).moves.pull.is_some() || buff_of(w, v, RESURRECTED).is_some() {
        return;
    }
    if let Some(s) = jason_mut(w, f) {
        s.resurrected = None;
    }
    if w.fighter(v).life.dead <= 0.0 {
        crate::world::blast::force_ring_out(w, v);
    }
}

// ---- the frame

fn tick(w: &mut World, f: FighterId) {
    let Some(s) = jason_of(w, f) else { return };
    let clamp = s.clamp_on.then_some(((s.clamp_x, s.clamp_y), (s.clamp_max_x, s.clamp_max_y)));
    let (walk, gravity, rate, slash) = (s.walk, s.gravity, s.self_rate, s.land_slash);
    if let Some((speed, _)) = walk {
        let d = facing(w, f);
        w.fighter_mut(f).body.vx = d * speed;
    }
    if let Some(c) = clamp {
        clamp_now(w, f, c);
    }
    if let Some((scale, sink, falling)) = gravity {
        let was = jason_of(w, f).map_or(crate::consts::GRAVITY_SCALE, |s| s.gravity_was);
        w.fighter_mut(f).moves.net_gravity = Some(was * scale);
        let b = &mut w.fighter_mut(f).body;
        if !falling {
            b.vy = 0.0;
        } else if sink >= 0.0 && b.vy < -sink {
            b.vy = -sink;
        }
    }
    if rate > 0.0 {
        w.fighter_mut(f).stats.damage += rate;
        if let Some(s) = jason_mut(w, f) {
            s.self_taken += rate;
        }
    }
    if let Some(m) = slash
        && grounded(w, f)
    {
        if let Some(s) = jason_mut(w, f) {
            s.land_slash = None;
        }
        crate::fighter::anim::start_montage(w, f, m, &mvs_anim::montage::PROXY_NONE, None);
        w.fighter_mut(f).charge.begin_attack = false;
    }
    bag_loop(w, f);
    bag_flight(w, f);
    resurrect_tick(w, f);
    // The Undying buff lasts while its gray health does; its gray health goes with it.
    let undying = buff_of(w, f, UNDYING).is_some();
    let gray = gray_left(w, f, GRAY);
    if undying && gray <= 0.0 {
        remove_buff(w, f, Some(UNDYING), None);
    } else if !undying && gray > 0.0 {
        remove_temp_health_pack(w, f, GRAY);
    }
    // An ally's gray health goes with its buff.
    let mine: Vec<FighterId> =
        allies(w, f).filter(|&o| gray_left(w, o, GRAY_ALLY) > 0.0 && buff_of(w, o, ALLY).is_none()).collect();
    for o in mine {
        remove_temp_health_pack(w, o, GRAY_ALLY);
    }
}

/// Jason's entries.
pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.chars.enter(KEY, CharHooks { state: Some(new_state), tick: Some(tick), ..CharHooks::default() })?;
    let pair = |b, e| NotifyHandler { begin: Some(b), end: Some(e), ..NotifyHandler::default() };
    r.notifies.enter("AnimNotify_JasonWalk_C", pair(walk_begin, walk_end))?;
    r.notifies.enter(
        "AnimNotify_JasonClamp_C",
        NotifyHandler {
            begin: Some(clamp_begin),
            end: Some(clamp_end),
            instant: Some(clamp_instant),
            ..NotifyHandler::default()
        },
    )?;
    r.notifies.enter("AnimNotify_JasonGravity_C", pair(gravity_begin, gravity_end))?;
    r.notifies.enter("AnimNotify_JasonNoHitPause_C", pair(no_hit_pause_begin, no_hit_pause_end))?;
    r.notifies.enter("AnimNotify_JasonRage_C", pair(rage_begin, rage_end))?;
    r.notifies.enter("AnimNotify_JasonSelfDamage_C", pair(self_damage_begin, self_damage_end))?;
    r.notifies
        .enter("AnimNotify_JasonUndying_C", NotifyHandler { begin: Some(undying_begin), ..NotifyHandler::default() })?;
    r.notifies
        .enter("AnimNotify_JasonScream_C", NotifyHandler { begin: Some(scream_begin), ..NotifyHandler::default() })?;
    r.notifies.enter("AnimNotify_JasonLandSlash_C", pair(land_slash_begin, land_slash_end))?;
    r.notifies.enter(
        "AnimNotify_JasonHeldHit_C",
        NotifyHandler { begin: Some(held_hit_begin), instant: Some(held_hit), ..NotifyHandler::default() },
    )?;
    r.notifies.enter(
        "AnimNotify_JasonBehindYou_C",
        NotifyHandler { begin: Some(behind_you_begin), ..NotifyHandler::default() },
    )?;
    r.conditions.enter("JasonHasUndyingCondition_C", Condition::Fn(has_undying))?;
    r.conditions.enter("JasonNoUndyingCondition_C", Condition::Fn(no_undying))?;
    r.conditions.enter("JasonBagHoldingCondition_C", Condition::Fn(bag_holding))?;
    Ok(())
}
