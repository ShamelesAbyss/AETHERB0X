//! Private FCE1 extension to an authenticated Frontier frame. Every event in
//! the boss queue is drained into the scene before a world can be paused.
//! Projectile events and terrain effects remain observable until the next
//! step. Restoring them must never apply damage or ignite the terrain again.
use super::*;
use crate::civilizations::freezer::{fields, variants, Reader, Wire};
use eidolith::{
    boss_engine::{AdaptiveDirector, SegmentedChainState},
    combat::StatusKind,
    projectiles::{
        ProjectileHandle, ProjectilePoolState, ProjectileSlotState, TerrainReactionKind,
    },
};

// At most two encounters, 48 slots and 96 receipts. Leave room for every
// swept explosion to produce a hit per target in the engine's spatial hash.
pub(crate) const MAX_SCENE_BYTES: usize = 2 * 1024 * 1024;
const MAGIC: &[u8; 4] = b"FCE1";

variants!(CalamityKind { 0 => Cindercoil, 1 => Flintskitter });
variants!(DriveResult { 0 => Held, 1 => Advanced, 2 => Blocked });
fields!(DriveIntent { dx, dy });
fields!(Encounter {
    kind,
    boss,
    last_ward,
    last_burst,
    drive,
    drive_result
});
fields!(Receipt { tick, boss, kind });
variants!(ReceiptKind {
    0 => Summoned, 1 => Telegraph { attack, ticks }, 2 => Pattern { count },
    3 => Opening { ticks }, 4 => Phase { phase }, 5 => PartBroken { part, disabled_mask },
    6 => Ward { part, damage_tenths }, 7 => TerrainContact { projectile, x, y },
    8 => DefenderHit { worker_id, damage_tenths }, 9 => Defeated
});

variants!(Element {
    0 => Physical, 1 => Fire, 2 => Ice, 3 => Lightning, 4 => Venom, 5 => Void, 6 => Arcane
});
variants!(StatusKind {
    0 => Burn, 1 => Chill, 2 => Freeze, 3 => Shock, 4 => Bleed, 5 => Venom, 6 => Sunder,
    7 => Wet, 8 => Oiled
});
variants!(ProjectileKind {
    0 => Arrow, 1 => CrossbowBolt, 2 => ThrownWeapon, 3 => MagicBolt, 4 => Fireball,
    5 => IceProjectile, 6 => LightningBolt, 7 => EnemyProjectile, 8 => BossPatternOrb,
    9 => GrapplingHookHead, 10 => ExplosiveProjectile, 11 => FallingDebris,
    12 => EnvironmentalHazard
});
variants!(ProjectileFormation {
    0 => RadialBurst { count, speed, phase_rad },
    1 => AimedFan { count, spread_rad, speed, aim_rad },
    2 => SpiralStream { arms, tick, spin_rate_rad, speed },
    3 => ConvergingSalvo { count, ring_radius, target_x, target_y, speed },
    4 => DebrisRain { count, min_x, max_x, spawn_y, fall_speed }
});
variants!(TerrainReactionKind {
    0 => Ignite, 1 => Freeze, 2 => ScorchBlast, 3 => WetSplash, 4 => Fracture
});
fields!(TerrainReactionRequest {
    tile_x,
    tile_y,
    radius,
    kind
});
fields!(ProjectileHandle { index, generation });
fields!(ProjectileSpec {
    kind,
    element,
    owner_id,
    faction,
    x,
    y,
    vx,
    vy,
    ax,
    ay,
    radius,
    damage,
    poise_damage,
    knockback,
    life_ticks,
    pierce_remaining,
    bounces_remaining,
    ricochet_damp,
    homing_range,
    homing_turn_rate,
    aoe_radius,
    status_apply,
    flags
});
fields!(ProjectileSlotState {
    index,
    spec,
    stuck,
    hit_ring,
    hit_ring_pos
});
fields!(ProjectilePoolState {
    generations,
    free_list,
    live,
    events,
    terrain_reactions
});
variants!(ProjectileEvent {
    0 => HitTarget { handle, kind, element, owner_id, target_id, damage, poise_damage,
        knockback_x, knockback_y, x, y, status_apply },
    1 => HitTerrain { handle, kind, tile_x, tile_y, x, y, normal_x, normal_y, stuck },
    2 => Ricocheted { handle, x, y, bounces_left },
    3 => ShieldBlocked { handle, target_id, x, y },
    4 => ParryReflected { handle, new_owner_id, target_id, x, y },
    5 => MeleeDeflected { handle, target_id, x, y },
    6 => Exploded { handle, element, x, y, radius, targets_hit },
    7 => GrappleAnchored { handle, owner_id, anchor_x, anchor_y },
    8 => Expired { handle, kind }
});

variants!(BossPartKind {
    0 => CoreWeakPoint, 1 => ArmorPlate, 2 => AppendageWeapon, 3 => BodySegment, 4 => ShieldWing
});
variants!(BossRigKind { 0 => FlightManeuver, 1 => GuardianStance, 2 => SubterraneanSpline });
variants!(BossActionState {
    0 => Idle, 1 => Telegraph, 2 => Executing, 3 => RecoveryOpening, 4 => Staggered, 5 => Defeated
});
fields!(AdaptiveDirector {
    melee_pressure,
    ranged_pressure,
    parry_pressure,
    last_attacks,
    history_pos
});
fields!(PhaseSpec {
    phase_index,
    hp_ratio_threshold,
    speed_mult,
    cooldown_mult,
    enraged,
    attack_mask
});
fields!(BossAttackSpec {
    id,
    min_range,
    max_range,
    telegraph_ticks,
    active_ticks,
    recovery_opening_ticks,
    element,
    formation,
    projectile_kind,
    summons_count,
    arena_hazard_code
});
fields!(BossPart {
    id,
    kind,
    offset_x,
    offset_y,
    world_x,
    world_y,
    half_w,
    half_h,
    hp,
    max_hp,
    armor_flat,
    damage_mult,
    parent_guard_part,
    disables_attack_mask,
    segment_index,
    broken
});
fields!(SegmentedChainState {
    segment_count,
    spacing,
    seg_x,
    seg_y,
    trail_x,
    trail_y,
    trail_head,
    trail_len
});
impl Wire for SegmentedChainRig {
    fn put(&self, out: &mut Vec<u8>) {
        self.checkpoint().put(out);
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Self::from_checkpoint(SegmentedChainState::get(r)?)
    }
}
variants!(BossEvent {
    0 => PhaseChanged { boss_id, phase, enraged },
    1 => PartBroken { boss_id, part_id, kind, disabled_attack_mask },
    2 => TelegraphStarted { boss_id, attack_id, telegraph_ticks },
    3 => ProjectilePattern { boss_id, origin_x, origin_y, kind, element, formation },
    4 => SummonMinions { boss_id, count, origin_x, origin_y },
    5 => ArenaManipulation { boss_id, hazard_code, x, y },
    6 => OpeningWindow { boss_id, recovery_ticks }, 7 => Defeated { boss_id }
});
fields!(BossActor2D {
    id,
    rig,
    x,
    y,
    vx,
    vy,
    hp,
    max_hp,
    current_phase,
    enraged,
    min_readable_telegraph_ticks,
    guaranteed_recovery_opening_ticks,
    phases,
    attacks,
    parts,
    chain,
    director,
    action_state,
    active_attack_idx,
    state_ticks,
    disabled_attack_mask,
    time_acc,
    anchor_x,
    anchor_y,
    events
});

impl Encounter {
    fn valid_at(&self, side: u16, tick: u64) -> bool {
        let a = &self.boss;
        let template = make_actor(a.id, self.kind, a.anchor_x, a.anchor_y);
        let anchor = f32::from(AXIS_MARGIN)..f32::from(side.saturating_sub(AXIS_MARGIN));
        if !anchor.contains(&a.anchor_x)
            || !anchor.contains(&a.anchor_y)
            || a.anchor_x.fract() != 0.5
            || a.anchor_y.fract() != 0.5
            || !(0.0..=f32::from(side)).contains(&a.x)
            || !(0.0..=f32::from(side)).contains(&a.y)
            || self.last_ward.is_some_and(|t| t > tick)
            || self.last_burst.is_some_and(|t| t > tick)
            || self
                .drive
                .is_some_and(|d| !(-1..=1).contains(&d.dx) || !(-1..=1).contains(&d.dy))
            || self.drive.is_none() && self.drive_result.is_some()
            || a.action_state == BossActionState::Defeated && self.drive.is_some()
            || a.rig != template.rig
            || a.max_hp != template.max_hp
            || a.min_readable_telegraph_ticks != template.min_readable_telegraph_ticks
            || a.guaranteed_recovery_opening_ticks != template.guaranteed_recovery_opening_ticks
            || a.phases != template.phases
            || a.attacks != template.attacks
            || a.parts.len() != template.parts.len()
            || !a.events.is_empty()
            || !(0.0..=a.max_hp).contains(&a.hp)
            || (a.hp == 0.0) != (a.action_state == BossActionState::Defeated)
            || a.current_phase != u8::from(a.hp / a.max_hp <= 0.5)
            || a.enraged != (a.current_phase == 1)
            || !(1..=45).contains(&a.state_ticks)
            || a.time_acc < 0.0
            || a.active_attack_idx.is_some_and(|i| i >= a.attacks.len())
            || matches!(
                a.action_state,
                BossActionState::Telegraph
                    | BossActionState::Executing
                    | BossActionState::RecoveryOpening
            ) && a.active_attack_idx.is_none()
            || a.director
                .last_attacks
                .iter()
                .any(|&id| usize::from(id) >= a.attacks.len())
            || ![
                a.director.melee_pressure,
                a.director.ranged_pressure,
                a.director.parry_pressure,
            ]
            .iter()
            .all(|p| (0.0..=10.0).contains(p))
        {
            return false;
        }
        match (&a.chain, &template.chain) {
            (None, None) => (),
            (Some(c), Some(t))
                if c.segment_count == t.segment_count
                    && c.spacing == t.spacing
                    && c.seg_x[0] == a.x
                    && c.seg_y[0] == a.y =>
            {
                ()
            }
            _ => return false,
        }
        let mut disabled = 0;
        for (p, mut profile) in a.parts.iter().zip(template.parts) {
            if !(0.0..=profile.max_hp).contains(&p.hp) || p.broken != (p.hp == 0.0) {
                return false;
            }
            if p.broken {
                disabled |= profile.disables_attack_mask;
            }
            profile.broken = p.broken;
            profile.hp = p.hp;
            // Wings animate independently. A defeated actor retains the last
            // synchronized world box while its display offsets settle.
            if profile.kind == BossPartKind::ShieldWing {
                if p.offset_x.signum() != profile.offset_x.signum()
                    || p.offset_x.abs() > 2.0
                    || p.offset_y.abs() > 1.1
                {
                    return false;
                }
                profile.offset_x = p.offset_x;
                profile.offset_y = p.offset_y;
            }
            profile.world_x = p.world_x;
            profile.world_y = p.world_y;
            if *p != profile {
                return false;
            }
        }
        disabled == a.disabled_attack_mask
    }
}

fn valid_pool(pool: &ProjectilePoolState, next_id: u32, side: u16) -> bool {
    if pool.generations.len() != MAX_SHOTS || pool.terrain_reactions.len() > MAX_SHOTS {
        return false;
    }
    // A projectile may outlive a defeated or replaced actor. Validate its
    // issued ID against the lifetime sequence, not only the two current slots.
    let bounds = -32.0..=f32::from(side) + 32.0;
    for projectile in &pool.live {
        let s = projectile.spec;
        if !(1..next_id).contains(&s.owner_id)
            || !(1..=54).contains(&s.life_ticks)
            || !bounds.contains(&s.x)
            || !bounds.contains(&s.y)
            || s.vx.abs() > 13.0
            || s.vy.abs() > 13.0
            || projectile.stuck
        {
            return false;
        }
        let mut expected = ProjectileSpec::preset(s.kind, s.owner_id, 1, s.x, s.y, s.vx, s.vy);
        expected.element = match s.kind {
            ProjectileKind::Fireball => Element::Fire,
            ProjectileKind::BossPatternOrb => Element::Physical,
            _ => return false,
        };
        expected.ay = 0.0;
        expected.life_ticks = s.life_ticks;
        if s != expected {
            return false;
        }
    }
    pool.events.iter().all(|e| {
        let handle = match e {
            ProjectileEvent::HitTarget { handle, .. }
            | ProjectileEvent::HitTerrain { handle, .. }
            | ProjectileEvent::Ricocheted { handle, .. }
            | ProjectileEvent::ShieldBlocked { handle, .. }
            | ProjectileEvent::ParryReflected { handle, .. }
            | ProjectileEvent::MeleeDeflected { handle, .. }
            | ProjectileEvent::Exploded { handle, .. }
            | ProjectileEvent::GrappleAnchored { handle, .. }
            | ProjectileEvent::Expired { handle, .. } => handle,
        };
        // A burst issued after the last step may have reused the slot.
        (handle.index as usize) < MAX_SHOTS && handle.generation != 0
    })
}

impl Calamities {
    pub(crate) fn freeze_frontier(&self, side: u16, tick: u64) -> Option<Vec<u8>> {
        if self.side != side || self.tick != tick || self.ruleset != crate::Ruleset::V020 {
            return None;
        }
        // There is no actor removal without replacement. An unissued first
        // identity also proves no projectile could ever have been spawned.
        if self.next_id == 1 {
            return (self.encounters.is_empty()
                && self.receipts.is_empty()
                && self.shot_pool.active_count() == 0)
                .then(Vec::new);
        }
        let mut out = MAGIC.to_vec();
        side.put(&mut out);
        tick.put(&mut out);
        self.next_id.put(&mut out);
        self.encounters.put(&mut out);
        self.shot_pool.checkpoint().put(&mut out);
        self.receipts.put(&mut out);
        self.state_hash().put(&mut out);
        // Never rotate out an older usable anchor for a scene we cannot read.
        Self::thaw_frontier(&out, side, tick)?;
        Some(out)
    }

    pub(crate) fn thaw_frontier(bytes: &[u8], side: u16, tick: u64) -> Option<Self> {
        if bytes.len() > MAX_SCENE_BYTES {
            return None;
        }
        let mut r = Reader::with_budget(bytes, 4 * MAX_SCENE_BYTES);
        if r.take(4)? != MAGIC || u16::get(&mut r)? != side || u64::get(&mut r)? != tick {
            return None;
        }
        let next_id = u32::get(&mut r)?;
        let encounters = Vec::<Encounter>::get(&mut r)?;
        if next_id < 2
            || encounters.len() != MAX_ENCOUNTERS.min((next_id - 1) as usize)
            || encounters.last()?.boss.id != next_id - 1
            || encounters.windows(2).any(|e| e[0].boss.id >= e[1].boss.id)
            || encounters
                .iter()
                .any(|e| e.boss.id == 0 || !e.valid_at(side, tick))
        {
            return None;
        }
        let pool = ProjectilePoolState::get(&mut r)?;
        if !valid_pool(&pool, next_id, side) {
            return None;
        }
        let receipts: VecDeque<Receipt> = Wire::get(&mut r)?;
        if receipts.is_empty() || receipts.len() > MAX_RECEIPTS {
            return None;
        }
        let mut prior = 0;
        for receipt in &receipts {
            if receipt.tick < prior || receipt.tick > tick || receipt.boss >= next_id {
                return None;
            }
            prior = receipt.tick;
            match receipt.kind {
                ReceiptKind::TerrainContact { x, y, .. } => {
                    let tiles = 0..i32::from(side);
                    if receipt.boss != 0 || !tiles.contains(&x) || !tiles.contains(&y) {
                        return None;
                    }
                }
                _ if receipt.boss == 0 => return None,
                _ => (),
            }
        }
        let digest = u64::get(&mut r)?;
        if !r.finished() {
            return None;
        }
        let scene = Self {
            side,
            ruleset: crate::Ruleset::V020,
            tick,
            next_id,
            encounters,
            shot_pool: ProjectileWorld2D::from_checkpoint(pool)?,
            receipts,
        };
        (digest == scene.state_hash()).then_some(scene)
    }
}
