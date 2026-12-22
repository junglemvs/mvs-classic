//! (the fork's own) A teammate's ride on Joker's let-go balloon: Unreal 5's `Buff_C028AttachedBalloon_C`.
//!
//! The balloon (an item whose data names `AllyRideBuff`, `world::items::ally_ride`) gives the grabbing teammate of
//! its spawner this buff and stays with them as the ride. Its values are Unreal 5's class defaults, read from the
//! data (Joker's game data carries the class): the speed clamped to `StartingVelocityClampMin` / `Max` at the grab,
//! the gravity at `GravityWhileAttachedScale`, no fast fall, the rider in its own anim set's carried pose
//! (BPI_SetBeingCarried), then after `DelayBeforeMove` a move command of `Move Vector` for `MoveDuration` with the
//! stick's influence (`YStickInfluencePositive` / `Negative`), until `BuffDuration` runs out.
//! Deviations: the Unreal 5 graph is read from its names and defaults only (its bytecode is not ported); the ride
//! also ends at the rider's own attack, special, jump or dodge press after `RideFreeTime` (the press goes on to do
//! its move) and at a knockback (`DestroyOnOwnerInterrupt`); the balloon is destroyed with the ride's end. No base
//! game data names the class, so no other match changes.

use crate::Real;
use crate::State;
use crate::actors::ItemId;
use crate::combat::buffs::{BuffExt, buff, buff_mut, inst_def_of};
use crate::combat::{BuffClass, BuffRef};
use crate::consts::GRAVITY_SCALE;
use crate::fighter::FighterId;
use crate::fighter::anim::grouped::stop_grouped;
use crate::fighter::anim::montages::{stop_dash_montage, stop_montage};
use crate::fighter::anim::set_being_carried;
use crate::fighter::common::latent_frames;
use crate::fighter::match_side::sfx;
use crate::fighter::moves::net_impulse;
use crate::fighter::moves::{
    MoveCtl, MoveEnd, V2, add_move_cmd, adjust_stick_influence, clamp_vel, complete_remove_move,
};
use crate::registry::entries::BuffHooks;
use crate::registry::props::{flag, num, obj, text};
use crate::registry::signals::{BuffSignal, BuffSignalArg};
use crate::registry::{BuffEntry, Registry, RegistryError};
use crate::world::World;
use mvs_data::value::Props;

/// The class name.
pub const RIDE_BUFF: &str = "Buff_C028AttachedBalloon_C";

/// The move command's index (no notify's: notify indices are 0 and up, RetainVelocity's -1).
const MOVE_IDX: i32 = -28;

/// The buff's own state (`BuffExt::AllyRide`).
#[derive(State, Debug, Default)]
pub struct RideExt {
    /// The balloon it rides (the item pinned over the rider).
    pub item: Option<ItemId>,
    /// Frames since the begin.
    pub age: Real,
    /// Frames left of DelayBeforeMove (0: the move has been given).
    pub move_in: Real,
    /// The carried pose's IsAbove.
    pub above: bool,
    /// The gravity change is the buff's (taken back at its end).
    pub gravity: bool,
}

/// The values of the class this ride reads.
struct RideVals {
    gravity: Real,
    clamp_min: V2,
    clamp_max: V2,
    delay: Real,
    above: bool,
    sfx_begin: Option<String>,
}

fn v2(p: &Props, k: &str) -> V2 {
    let o = obj(p, k);
    V2 { x: o.and_then(|o| num(o, "X")).unwrap_or(0.0), y: o.and_then(|o| num(o, "Y")).unwrap_or(0.0) }
}

fn vals(w: &World, b: BuffRef) -> Option<RideVals> {
    let d = inst_def_of(w, b)?;
    let p: &Props = &d;
    Some(RideVals {
        gravity: num(p, "GravityWhileAttachedScale").unwrap_or(0.01),
        clamp_min: v2(p, "StartingVelocityClampMin"),
        clamp_max: v2(p, "StartingVelocityClampMax"),
        delay: num(p, "DelayBeforeMove").unwrap_or(0.25),
        above: flag(p, "RideCarriedAbove"),
        sfx_begin: text(p, "RideSfxBegin").map(str::to_owned),
    })
}

fn ext(w: &World, b: BuffRef) -> Option<&RideExt> {
    match buff(w, b).map(|x| &x.ext) {
        Some(BuffExt::AllyRide(e)) => Some(e),
        _ => None,
    }
}

fn ext_mut(w: &mut World, b: BuffRef) -> Option<&mut RideExt> {
    match buff_mut(w, b).map(|x| &mut x.ext) {
        Some(BuffExt::AllyRide(e)) => Some(e),
        _ => None,
    }
}

/// A sound named by the data, when the match knows the name.
fn data_sfx(w: &mut World, f: FighterId, ev: Option<&str>) {
    let Some(ev) = ev.filter(|s| !s.is_empty() && *s != "None") else { return };
    let ev = w.names.get(ev);
    sfx(w, f, ev);
}

/// `world::items::ally_ride`'s link of the ride to its balloon.
pub fn bind(w: &mut World, b: BuffRef, it: ItemId) {
    if let Some(e) = ext_mut(w, b) {
        e.item = Some(it);
    }
}

/// ReceiveBeginPlay: the speed clamp, the gravity, the carried pose; the move after DelayBeforeMove.
fn begin(w: &mut World, f: FighterId, b: BuffRef, _from: Option<FighterId>, _dur: Option<Real>) {
    let Some(v) = vals(w, b) else { return };
    if let Some(x) = buff_mut(w, b) {
        x.ext = BuffExt::AllyRide(RideExt::default());
    }
    let (vx, vy) = clamp_vel(w, f, v.clamp_min, v.clamp_max, 1.0);
    net_impulse(w, f, vx, vy, true, true, 0.0, false, 0.0);
    let m = &mut w.fighter_mut(f).moves;
    m.net_gravity = Some(GRAVITY_SCALE * v.gravity);
    m.gravity_mod_count += 1;
    // (the port's own: a rider whose anim set lacks the carried clip asked for takes its other one, Taz's CarriedAbove;
    // with neither it keeps its air machine playing, where the carried pose would hold the layer's last pose)
    let above = [v.above, !v.above].into_iter().find(|&a| has_carried_clip(w, f, a));
    if let Some(a) = above {
        set_being_carried(w, f, true, a);
    }
    data_sfx(w, f, v.sfx_begin.as_deref());
    if let Some(e) = ext_mut(w, b) {
        e.move_in = crate::math::max(latent_frames(v.delay), 1.0);
        e.above = above.unwrap_or(v.above);
        e.gravity = true;
    }
}

/// Whether fighter `f`'s anim set names the carried clip (CarriedAbove / CarriedBelow).
fn has_carried_clip(w: &World, f: FighterId, above: bool) -> bool {
    let key = if above { "CarriedAbove" } else { "CarriedBelow" };
    crate::fighter::anim::montages::char_data(&w.data, &w.names, w.fighter(f).ch)
        .and_then(|c| c.fighter.anim_set.get(key))
        .is_some_and(|v| v.as_str().is_some_and(|s| !s.is_empty()))
}

/// The move command: `Move Vector` over `MoveDuration`, the stick's influence on it, facing the stick's side.
fn start_move(w: &mut World, f: FighterId, b: BuffRef) {
    let Some(d) = inst_def_of(w, b) else { return };
    let p: &Props = &d;
    let total = num(p, "MoveDuration").unwrap_or(0.25);
    let mut q = Props::default();
    if let Some(mv) = p.get("Move Vector") {
        q.insert("MoveVector".into(), mv.clone());
    }
    for (from, to) in [
        ("XStickMoveInfluence", "XStickMoveInfluence"),
        ("YStickMoveInfluence", "YStickMoveInfluence"),
        ("XStickInfluencePositive", "XStickInfluencePos"),
        ("XStickInfluenceNegative", "XStickInfluenceNeg"),
        ("YStickInfluencePositive", "YStickInfluencePos"),
        ("YStickInfluenceNegative", "YStickInfluenceNeg"),
    ] {
        if let Some(x) = p.get(from) {
            q.insert(to.into(), x.clone());
        }
    }
    let sfx_move = text(p, "RideSfxMove").map(str::to_owned);
    drop(d);
    let sx = w.fighter(f).controls.inp.x;
    if sx.abs() >= 0.3 {
        crate::fighter::set_facing(w, f, if sx > 0.0 { 1.0 } else { -1.0 });
    }
    let mv = adjust_stick_influence(w, f, &q);
    let end = MoveEnd { stop: true, clamp: false, min: V2::default(), max: V2::default() };
    add_move_cmd(w, f, MOVE_IDX, total, mv, true, true, &end, false, false, &MoveCtl::default());
    data_sfx(w, f, sfx_move.as_deref());
}

/// The tick: the montage the grab left playing stops a frame after the begin (Montage_Stop), the move at its delay.
fn tick(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    let Some(e) = ext_mut(w, b) else { return false };
    e.age += 1.0;
    let first = e.age == 1.0;
    let go = if e.move_in > 0.0 {
        e.move_in -= 1.0;
        e.move_in == 0.0
    } else {
        false
    };
    if first {
        stop_montage(w, f, Some(0.0), None);
        stop_dash_montage(w, f, 0.0);
        stop_grouped(w, f, None, 0.0);
    }
    if go {
        start_move(w, f, b);
    }
    false
}

/// The rider's knockback, or (past `RideFreeTime`) its attack, special, jump or dodge press: the ride ends.
fn on(w: &mut World, _f: FighterId, b: BuffRef, s: BuffSignal, a: &BuffSignalArg) -> bool {
    match s {
        BuffSignal::KnockedBack => true,
        BuffSignal::InputPreTriggered => {
            let free = inst_def_of(w, b).and_then(|d| num(&d, "RideFreeTime")).unwrap_or(0.1);
            let age = ext(w, b).map_or(0.0, |e| e.age);
            a.input.is_some_and(|i| (0..=3).contains(&i)) && age >= latent_frames(free)
        }
        _ => false,
    }
}

/// ReceiveEndPlay: the pose, the gravity and the move taken back; the balloon goes with the ride.
fn end(w: &mut World, f: FighterId, b: BuffRef) {
    let (it, above, gravity) = ext(w, b).map_or((None, false, false), |e| (e.item, e.above, e.gravity));
    let sfx_end = inst_def_of(w, b).and_then(|d| text(&d, "RideSfxEnd").map(str::to_owned));
    set_being_carried(w, f, false, above);
    if gravity {
        let m = &mut w.fighter_mut(f).moves;
        if m.gravity_mod_count > 0 {
            m.gravity_mod_count -= 1;
        }
        if m.gravity_mod_count == 0 {
            m.net_gravity = Some(GRAVITY_SCALE);
        }
    }
    if w.fighter(f).moves.move_cmds.iter().any(|c| c.idx == MOVE_IDX) {
        complete_remove_move(w, f, MOVE_IDX);
    }
    if let Some(e) = ext_mut(w, b) {
        e.item = None;
        e.gravity = false;
    }
    if let Some(it) = it {
        crate::world::items::end_ally_ride(w, it, f);
    }
    data_sfx(w, f, sfx_end.as_deref());
}

/// This file's registry entry: the ride buff.
pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.buffs.enter(
        RIDE_BUFF,
        BuffEntry {
            block_fast_fall: true,
            ..BuffEntry::new(
                BuffClass::BuffC028AttachedBalloon,
                BuffHooks {
                    begin: Some(begin),
                    tick: Some(tick),
                    on: Some(on),
                    end: Some(end),
                    ..BuffHooks::default()
                },
            )
        },
    )
}
