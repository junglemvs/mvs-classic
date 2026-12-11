//! Marceline's signature perks.

use super::{PerkExt, enter, ext, ext_mut, kind, set_ext};
use crate::Real;
use crate::combat::{BuffClass, BuffExt, BuffRef};
use crate::events::{Event, MoveFxKind, PopKind, UiStateOp, UiStateParams};
use crate::fighter::FighterId;
use crate::fighter::common::peers;
use crate::names::Name;
use crate::registry::entries::BuffHooks;
use crate::registry::{Registry, RegistryError};
use crate::world::World;
use mvs_data::value::{Props, Value};

const EMPRESS: Name = crate::name!("Perk_C031_Empress_C");
const BITE_HOLD: Name = crate::name!("Buff_HeldByEnemy_C");
const BITE_MONTAGE: &str = "Marceline_VampireBite_Montage";
const THROW_DELAY: i32 = crate::combat::holds::SLAM_END;
const LIFESTEAL_TICKS: i32 = 300;
const BITE_COOLDOWN: i32 = 480;

fn empress_begin(w: &mut World, _f: FighterId, buff: BuffRef, _instigator: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: -1, ready_at: -1 });
}

/// The release's air-side special attaches its first confirmed target during the lunge.
pub(crate) fn lunge_shot_grab(w: &mut World, pr: crate::actors::ProjectileId, vic: FighterId) {
    let Some(p) = w.actors.projectiles.get(pr) else { return };
    let (Some(f), cls) = (p.owner, p.cls) else { return };
    if p.reflect.is_some() || w.names.str(cls) != "CustomProjectileB_C"
        || (w.fighter(vic).body.x - w.fighter(f).body.x).abs() > GRAB_REACH
    {
        return;
    }
    if let Some(attack) = w.names.get("Shaggy_Charge_Montage") {
        side_special_grab(w, f, vic, attack);
    }
}

/// How near the victim has to be for her shot's hit to count as her catching them.
const GRAB_REACH: Real = 560.0;

pub(crate) fn side_special_grab(w: &mut World, f: FighterId, vic: FighterId, attack: Name) {
    if w.fighter(f).ch != crate::name!("marceline") || crate::fighter::in_hitstun(w, f) {
        return;
    }
    let air = w.names.str(attack) == "Shaggy_Air_Charge_Montage";
    if !air && w.names.str(attack) != "Shaggy_Charge_Montage" { return; }
    let now = w.flow.tick;
    let empress = crate::combat::buffs::buff_of(w, f, EMPRESS).filter(|&buff| {
        matches!(ext(w, buff), Some(PerkExt::Empress { ready_at, .. }) if now >= *ready_at)
    });
    let bite = empress.zip(w.names.get(BITE_MONTAGE));
    if bite.is_none() && !air { return; }
    if w.fighter(vic).holds.hold.is_some() || !w.fighter(f).holds.hold_victims.is_empty()
        || crate::combat::buffs::spawn_buff(w, vic, BITE_HOLD, 0.8, None, Some(f), true, Some(f)).is_none()
    {
        return;
    }
    let socket = air.then(|| w.names.get("BatVacuumFront")).flatten();
    #[allow(clippy::cast_possible_truncation, reason = "a place in whole units")]
    let from = (w.fighter(vic).body.x as i32, crate::fighter::actor_y(w, vic) as i32);
    let target = w.fighter_mut(vic);
    let Some(hold) = target.holds.hold.as_mut().filter(|hold| hold.by == f) else { return; };
    hold.socket = socket;
    hold.offset = Some(crate::combat::DataVec { x: None, y: Some(if socket.is_some() { 0.0 } else { 85.0 }), z: Some(14.0) });
    target.hit.launch = None;
    target.body.vx = 0.0;
    target.body.vy = 0.0;

    let Some((buff, montage)) = bite else {
        hold.own = crate::combat::holds::HoldOwn::MarcelineAirGrab {
            release_at: now.saturating_add(18), since: now, x: from.0, y: from.1,
        };
        return;
    };
    hold.own = crate::combat::holds::HoldOwn::MarcelineBite { since: now, x: from.0, y: from.1 };
    set_ext(w, buff, PerkExt::Empress {
        victim: Some(vic), throw_at: now.saturating_add(THROW_DELAY), lifesteal_until: -1,
        ready_at: now.saturating_add(BITE_COOLDOWN),
    });
    crate::fighter::anim::montages::start_montage(w, f, montage, &mvs_anim::montage::PROXY_ATTACK, None);
    crate::fighter::match_side::sfx(w, f, Some(crate::name!("vo_c031_eff_hiss")));
}

fn empress_tick(w: &mut World, f: FighterId, buff: BuffRef) -> bool {
    let Some(&PerkExt::Empress { victim, throw_at, lifesteal_until, ready_at }) = ext(w, buff) else { return false };
    let now = w.flow.tick;
    if w.fighter(f).life.dead != 0.0 {
        if victim.is_some() || lifesteal_until > now {
            set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: -1, ready_at });
        }
        return false;
    }
    let Some(vic) = victim else { return false };
    let still_held = w.fighter(vic).life.dead == 0.0
        && w.fighter(vic).holds.hold.as_ref().is_some_and(|hold| hold.by == f);
    if still_held && now < throw_at { return false; }
    let mut until = -1;
    if still_held {
        crate::combat::holds::end_hold_buff(w, vic);
        throw_grabbed(w, f, vic, true);
        until = now.saturating_add(LIFESTEAL_TICKS);
        let id = w.fighter(vic).id;
        let (x, y) = (w.fighter(vic).body.x, crate::fighter::actor_y(w, vic));
        w.events.push(Event::MoveFx { fighter: id, kind: MoveFxKind::MarcelineSlam, x, y });
    }
    set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: until, ready_at });
    false
}

pub(crate) fn throw_grabbed(w: &mut World, f: FighterId, vic: FighterId, bite: bool) {
    let mut packet = Props::new();
    let (damage, base, scaling, x, y) = if bite && crate::fighter::grounded(w, f) {
        (4.0, 1150.0, 16.0, 0.5, 0.87)
    } else if bite {
        (4.0, 1350.0, 16.0, 0.35, -0.94)
    } else {
        (10.0, 1150.0, 20.0, 0.7, 0.3)
    };
    for (key, value) in [
        ("Damage", damage), ("BaseKnockBack", base), ("KnockBackScaling", scaling),
        ("HitStunMult", 1.0), ("KBI_Multiplier", 1.0), ("HitReaction", 2.0), ("HitPauseTime", 0.08),
    ] {
        packet.insert(key.into(), Value::Num(value));
    }
    let direction = Props::from_iter([("X".into(), Value::Num(x)), ("Y".into(), Value::Num(y))]);
    packet.insert("KnockBackDirection".into(), Value::Obj(direction));
    packet.insert("PlayOnHitEffects".into(), Value::Bool(true));
    w.fighter_mut(f).holds.hold_hits.push(crate::combat::holds::HoldHit { vic, p: packet });
}

/// Her life steal is running: the view keeps a red aura on her while it is.
pub fn lifesteal_active(w: &World, f: FighterId) -> bool {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, EMPRESS) else { return false };
    matches!(ext(w, buff), Some(PerkExt::Empress { lifesteal_until, .. }) if w.flow.tick < *lifesteal_until)
        && w.fighter(f).life.dead == 0.0
}

pub(crate) fn lifesteal(w: &mut World, f: FighterId, damage: Real) {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, EMPRESS) else { return };
    let Some(&PerkExt::Empress { lifesteal_until, .. }) = ext(w, buff) else { return };
    if w.flow.tick >= lifesteal_until || damage <= 0.0 || w.fighter(f).stats.damage <= 0.0 { return; }
    crate::combat::buffs::apply_healing(w, f, (damage * 0.25).min(3.0));
    let fighter = w.fighter(f).id;
    w.fighter_mut(f).events.push(Event::PopText { fighter, kind: PopKind::Healing, stacks: 0.0, gain: None, params: None });
}

const WIND: crate::names::Name = crate::name!("Perk_C031_WindTunnels_C");
const CHARGE_TICKS: i32 = 66;
const ZONE_TICKS: i32 = 480;
const ZONE_RADIUS: Real = 450.0;
const WIND_COOLDOWN: i32 = 300;

fn bard_begin(w: &mut World, _f: FighterId, buff: BuffRef, _instigator: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::Bard { center: [0.0; 2], charged_at: -1, ends_at: -1 });
}

fn playing_bass(w: &World, f: FighterId) -> bool {
    use crate::fighter::anim::montages::montage_is_active;
    w.names.get("Shaggy_RageBuilder_Montage").is_some_and(|name| montage_is_active(w, f, name))
}

const GAUGE: Name = crate::name!("MarcelineBard");

/// The HUD countdown by her, as Garnet's music state: the strum's charge, then the zone's time left.
fn gauge(w: &mut World, f: FighterId, ticks: i32) {
    w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Add(UiStateParams {
        id: GAUGE,
        state_type: 2,
        display_type: 0,
        current_value: -1.0,
        max_value: -1.0,
        timer: ticks as Real / 60.0,
        icon_material: crate::name!("MI_State_Music"),
        active: true,
        pop_text: Name::NONE,
        auto_remove_time: -1.0,
        subicon: None,
    }));
}

/// Holds the strum on its loop while she charges (`end` false), or runs the montage out (`end` true): the bass
/// montage's "Loop" section is played again just before it ends, as Garnet's song stays up while it is held.
fn bass_hold(w: &mut World, f: FighterId, end: bool) {
    use crate::fighter::anim::MontageSlot;
    crate::fighter::control::with_player(w, f, MontageSlot::Main, |p| {
        if p.m.sections.len() < 3 {
            return;
        }
        let idx = p.s.section_index_at(p.m, p.s.pos);
        if end {
            p.jump_to_section("End");
        } else if p.m.sections[idx].name.eq_ignore_ascii_case("Loop") && p.s.pos > p.s.section_end(p.m, idx) - 0.08 {
            p.jump_to_section("Loop");
        }
    });
}

fn bard_tick(w: &mut World, f: FighterId, buff: BuffRef) -> bool {
    let now = w.flow.tick;
    let Some(&PerkExt::Bard { center, mut charged_at, ends_at }) = ext(w, buff) else { return false };
    let pawn = w.fighter(f);
    let alive = pawn.life.dead == 0.0;
    if (charged_at..ends_at).contains(&now) && alive {
        if (now - charged_at) % 18 == 0 {
            w.events.push(Event::MoveFx { fighter: pawn.id, kind: MoveFxKind::MarcelineBardZone, x: center[0], y: center[1] });
        }
        return false;
    }
    if !alive || !pawn.controls.inp.special || !playing_bass(w, f) || crate::fighter::in_hitstun(w, f) {
        if charged_at >= 0 {
            w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Remove(GAUGE));
            bass_hold(w, f, true);
        }
        set_ext(w, buff, PerkExt::Bard { center, charged_at: -1, ends_at: -1 });
        return false;
    }
    // The original Neutral Special montage supplies the strum. Holding through the charge lays the area at her feet.
    if charged_at < 0 || ends_at > 0 {
        charged_at = now.saturating_add(CHARGE_TICKS);
        set_ext(w, buff, PerkExt::Bard { center, charged_at, ends_at: -1 });
        gauge(w, f, CHARGE_TICKS);
    } else if now < charged_at {
        bass_hold(w, f, false);
    } else {
        let center = [pawn.body.x, crate::fighter::actor_y(w, f)];
        let fighter = pawn.id;
        set_ext(w, buff, PerkExt::Bard { center, charged_at: now, ends_at: now.saturating_add(ZONE_TICKS) });
        gauge(w, f, ZONE_TICKS);
        bass_hold(w, f, true);
        crate::fighter::match_side::sfx(w, f, Some(crate::name!("sfx_shared_combat_speed_buff_start")));
        w.events.push(Event::MoveFx { fighter, kind: MoveFxKind::MarcelineBardZone, x: center[0], y: center[1] });
    }
    false
}

pub(crate) fn bard_speed(w: &World, f: FighterId) -> Real {
    let pawn = w.fighter(f);
    let y = crate::fighter::actor_y(w, f);
    let now = w.flow.tick;
    let in_zone = peers(w).iter().any(|&ally| {
        let other = w.fighter(ally);
        other.life.dead == 0.0 && (ally == f || (other.team.team == pawn.team.team
            && w.setup.team_style != crate::setup::TeamStyle::FreeForAll))
            && other.buffs.buffs.iter().any(|buff| match buff.ext {
                BuffExt::Perk(PerkExt::Bard { center, charged_at, ends_at }) if (charged_at..ends_at).contains(&now) => {
                    let x = pawn.body.x - center[0];
                    let y = y - center[1];
                    x*x + y*y <= ZONE_RADIUS*ZONE_RADIUS
                }
                _ => false,
            })
    });
    if in_zone { 1.18 } else { 1.0 }
}

fn wind_begin(w: &mut World, _f: FighterId, buff: BuffRef, _from: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::WindCooldown { ready_at: -1 });
}

/// Returns false while the equipped perk's grounded tornado is on cooldown.
pub(crate) fn allow_tornado(w: &mut World, f: FighterId) -> bool {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, WIND) else { return true };
    let now = w.flow.tick;
    let Some(PerkExt::WindCooldown { ready_at }) = ext_mut(w, buff) else { return false };
    if now < *ready_at { return false; }
    *ready_at = now.saturating_add(WIND_COOLDOWN);
    // the meter under her, as other fighters' moves (her data's one ability row)
    if !w.fighter(f).abilities.abilities.is_empty() {
        crate::fighter::control::set_ability_cooldown(w, f, 0, WIND_COOLDOWN as Real / 60.0);
        crate::fighter::control::ability_ui(w, f, 0, true, false);
    }
    true
}

pub(crate) fn tornado_construct(w: &World, projectile: &mut crate::actors::Projectile) {
    let Some(owner) = projectile.owner else { return };
    if w.fighter(owner).ch != crate::name!("marceline") || !crate::combat::buffs::has_buff(w, owner, WIND) { return; }
    let flight = projectile.vx.signum();
    projectile.ext = crate::actors::projectile::ProjectileExt::MarcelineTornado { owner, flight };
    projectile.vx = flight * 1450.0;
    projectile.vy = 0.0;
    projectile.max_speed = 1450.0;
    projectile.scale *= 1.45;
    projectile.spawn_scale = Some(projectile.scale);
    projectile.hit_radius *= 1.45;
    projectile.hit.knock_back_direction = Some(crate::combat::DataVec { x: Some(0.82), y: Some(0.57), z: None });
    projectile.hit.hit_stun_mult = Some(1.3);
    projectile.max_life = Some(3.6);
    crate::actors::projectile::update_max_lifetime(projectile, 3.6, 1);
}

pub(crate) fn tornado_step(w: &mut World, id: crate::actors::ProjectileId) -> bool {
    use crate::actors::projectile::ProjectileExt;
    let Some(p) = w.actors.projectiles.get_mut(id) else { return false };
    let ProjectileExt::MarcelineTornado { owner, flight } = p.ext else { return false };
    if p.owner == Some(owner) && p.reflect.is_none() && p.age >= 54 {
        p.vx += (-flight * 1450.0 - p.vx).clamp(-175.0, 175.0);
        p.vy = 0.0;
    }
    false
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    enter(
        registry,
        &[
            kind(
                BuffClass::MarcelineEmpress,
                BuffHooks { begin: Some(empress_begin), tick: Some(empress_tick), ..BuffHooks::default() },
                None,
            ),
            kind(BuffClass::MarcelineBard, BuffHooks { begin: Some(bard_begin), tick: Some(bard_tick), ..BuffHooks::default() }, None),
            kind(BuffClass::MarcelineWindTunnels, BuffHooks { begin: Some(wind_begin), ..BuffHooks::default() }, None),
        ],
    )
}
