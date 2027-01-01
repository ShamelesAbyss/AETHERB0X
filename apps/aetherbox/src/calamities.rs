//! Optional fictional boss encounters driven by EIDOLITH's native bosses,
//! segmented rigs and swept projectile contacts against current realm terrain.
use eidolith::{
    boss_engine::{
        BossActionState, BossActor2D, BossAttackSpec, BossEvent, BossPart, BossPartKind,
        BossRigKind, PhaseSpec, SegmentedChainRig,
    },
    combat::Element,
    entropy::{EntropyCell, EntropyMaterial},
    kinetics_v2::{TerrainQuery2D, TileSurface2D},
    projectiles::{
        spawn_formation, ProjectileEvent, ProjectileFormation, ProjectileKind, ProjectileSnapshot,
        ProjectileSpec, ProjectileWorld2D, TerrainReactionRequest,
    },
};
use std::collections::VecDeque;

mod private_checkpoint;
pub(crate) use private_checkpoint::MAX_SCENE_BYTES;

const MAX_ENCOUNTERS: usize = 2;
const MAX_SHOTS: usize = 48;
const MAX_RECEIPTS: usize = 96;
const FIXED_DT: f32 = 1.0 / 30.0;
const AXIS_MARGIN: u16 = 13;
const WARD_DAMAGE: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalamityKind {
    Cindercoil,
    Flintskitter,
}

impl CalamityKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cindercoil => "Cindercoil",
            Self::Flintskitter => "Flintskitter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalamityError {
    Bounds,
    UnsafeAnchor,
    Full,
    Missing,
    InvalidPart,
    Cooldown,
    InvalidDrive,
    NotDriveable,
}

/// Signed unit intents are replay-stable, rather than device joystick floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriveIntent {
    pub dx: i8,
    pub dy: i8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveResult {
    Held,
    Advanced,
    Blocked,
}

const BURST_COOLDOWN_TICKS: u64 = 6;

pub struct Encounter {
    pub kind: CalamityKind,
    pub boss: BossActor2D,
    last_ward: Option<u64>,
    last_burst: Option<u64>,
    drive: Option<DriveIntent>,
    drive_result: Option<DriveResult>,
}

impl Encounter {
    pub fn drive_intent(&self) -> Option<DriveIntent> {
        self.drive
    }
    pub fn drive_result(&self) -> Option<DriveResult> {
        self.drive_result
    }
    pub fn last_burst(&self) -> Option<u64> {
        self.last_burst
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptKind {
    Summoned,
    Telegraph {
        attack: u8,
        ticks: u16,
    },
    Pattern {
        count: u16,
    },
    Opening {
        ticks: u16,
    },
    Phase {
        phase: u8,
    },
    PartBroken {
        part: u32,
        disabled_mask: u32,
    },
    Ward {
        part: u32,
        damage_tenths: u16,
    },
    TerrainContact {
        projectile: ProjectileKind,
        x: i32,
        y: i32,
    },
    DefenderHit {
        worker_id: u32,
        damage_tenths: u16,
    },
    Defeated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefenderHit {
    pub boss_id: u32,
    pub worker_id: u32,
    pub damage: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefenderTarget {
    pub worker_id: u32,
    pub town: u32,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub tick: u64,
    /// Terrain contacts have no owner ID in the engine receipt; zero means
    /// scene-wide contact, not an attributed boss hit.
    pub boss: u32,
    pub kind: ReceiptKind,
}

pub struct Calamities {
    side: u16,
    ruleset: crate::Ruleset,
    tick: u64,
    next_id: u32,
    encounters: Vec<Encounter>,
    shot_pool: ProjectileWorld2D,
    receipts: VecDeque<Receipt>,
}

struct RealmTerrain<'a, F> {
    side: u16,
    source: &'a F,
}

impl<F: Fn(u16, u16) -> Option<EntropyCell>> TerrainQuery2D for RealmTerrain<'_, F> {
    fn surface(&self, tx: i32, ty: i32) -> TileSurface2D {
        let (Ok(x), Ok(y)) = (u16::try_from(tx), u16::try_from(ty)) else {
            return TileSurface2D::Solid;
        };
        if x >= self.side || y >= self.side {
            return TileSurface2D::Solid;
        }
        let Some(c) = (self.source)(x, y) else {
            return TileSurface2D::Solid;
        };
        // Walkable ground in a top-down map isn't a sideways projectile
        // wall. Only hard occluders from the actual realm are projected as
        // collidable columns; there is no synthetic arena wall.
        if matches!(
            c.material,
            EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone
        ) || (c.material == EntropyMaterial::Stone && c.elevation_cm >= 2200)
        {
            TileSurface2D::Solid
        } else {
            TileSurface2D::Empty
        }
    }
}
const DRIVE_SPEED: f32 = 3.6;
const DRIVE_RADIUS: f32 = 0.17;
const MAX_SWEEP_SUBSTEPS: usize = 8;
impl<F: Fn(u16, u16) -> Option<EntropyCell>> RealmTerrain<'_, F> {
    fn skitter_ground(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        if tx < 0
            || ty < 0
            || tx >= i32::from(self.side)
            || ty >= i32::from(self.side)
            || self.surface(tx, ty) != TileSurface2D::Empty
        {
            return false;
        }
        (self.source)(tx as u16, ty as u16).is_some_and(|c| {
            c.material.is_solid()
                && !c.burning
                && c.water_mu <= 32
                && c.lava_mu == 0
                && c.ice_mu < 64
        })
    }
    fn clear_sweep(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        let delta = (b.0 - a.0).abs().max((b.1 - a.1).abs());
        let count = (delta / 0.19).ceil().max(1.0) as usize;
        if count > MAX_SWEEP_SUBSTEPS {
            return false;
        }
        (0..=count).all(|i| {
            let f = i as f32 / count as f32;
            let x = a.0 + (b.0 - a.0) * f;
            let y = a.1 + (b.1 - a.1) * f;
            [-DRIVE_RADIUS, DRIVE_RADIUS].into_iter().all(|ox| {
                [-DRIVE_RADIUS, DRIVE_RADIUS]
                    .into_iter()
                    .all(|oy| self.skitter_ground(x + ox, y + oy))
            })
        })
    }
}
/// The pinned native spline has no direct velocity override: it seeks a
/// sinusoidally offset target X and anchor Y. Pick inputs giving at most
/// the desired legal stride and let the stock boss step move its chain and
/// parts. No direct writes to actor position, segment coordinates or hitboxes.
fn drive_spline<F: Fn(u16, u16) -> Option<EntropyCell>>(
    actor: &mut BossActor2D,
    intent: DriveIntent,
    terrain: &RealmTerrain<'_, F>,
) -> DriveResult {
    debug_assert_eq!(actor.rig, BossRigKind::SubterraneanSpline);
    let stride = if intent.dx != 0 && intent.dy != 0 {
        DRIVE_SPEED * FIXED_DT * std::f32::consts::FRAC_1_SQRT_2
    } else {
        DRIVE_SPEED * FIXED_DT
    };
    let mut delta = (f32::from(intent.dx) * stride, f32::from(intent.dy) * stride);
    let mut result = DriveResult::Held;
    if delta != (0.0, 0.0) {
        let (x, y) = (actor.x, actor.y);
        let target = (x + delta.0, y + delta.1);
        let chain_ok = actor.chain.as_ref().is_some_and(|chain| {
            let mut next = chain.clone();
            next.update_head(target.0, target.1);
            chain
                .seg_x
                .iter()
                .zip(&chain.seg_y)
                .zip(next.seg_x.iter().zip(&next.seg_y))
                .all(|((&px, &py), (&nx, &ny))| terrain.clear_sweep((px, py), (nx, ny)))
        });
        if chain_ok && terrain.clear_sweep((x, y), target) {
            result = DriveResult::Advanced;
        } else {
            result = DriveResult::Blocked;
            delta = (0.0, 0.0);
        }
    }
    let speed = actor
        .phases
        .iter()
        .find(|p| p.phase_index == actor.current_phase)
        .map_or(1.0, |p| p.speed_mult);
    let time = actor.time_acc + FIXED_DT * speed;
    let gain = 3.0 * speed * FIXED_DT;
    let target_x = actor.x + delta.0 / gain - (time * 1.1).cos() * 12.0;
    let original_anchor_y = actor.anchor_y;
    actor.anchor_y = actor.y + delta.1 / gain - (time * 1.6).sin() * 8.0;
    actor.step(FIXED_DT, target_x, original_anchor_y, false);
    actor.anchor_y = original_anchor_y;
    result
}

fn drive_flight<F: Fn(u16, u16) -> Option<EntropyCell>>(
    actor: &mut BossActor2D,
    intent: DriveIntent,
    terrain: &RealmTerrain<'_, F>,
) -> DriveResult {
    debug_assert_eq!(actor.rig, BossRigKind::FlightManeuver);
    let stride = if intent.dx != 0 && intent.dy != 0 {
        DRIVE_SPEED * FIXED_DT * std::f32::consts::FRAC_1_SQRT_2
    } else {
        DRIVE_SPEED * FIXED_DT
    };
    let mut delta = (f32::from(intent.dx) * stride, f32::from(intent.dy) * stride);
    let mut result = DriveResult::Held;
    if delta != (0.0, 0.0) {
        let min_pos = 1.5f32;
        let max_pos = (f32::from(terrain.side) - 1.5).max(min_pos);
        let nx = actor.x + delta.0;
        let ny = actor.y + delta.1;
        let in_bounds = (min_pos..=max_pos).contains(&nx) && (min_pos..=max_pos).contains(&ny);
        let clear = in_bounds
            && terrain.surface(nx.floor() as i32, ny.floor() as i32) != TileSurface2D::Solid;
        if clear {
            result = DriveResult::Advanced;
        } else {
            result = DriveResult::Blocked;
            delta = (0.0, 0.0);
        }
    }
    let speed = actor
        .phases
        .iter()
        .find(|p| p.phase_index == actor.current_phase)
        .map_or(1.0, |p| p.speed_mult);
    let time = actor.time_acc + FIXED_DT * speed;
    let gain = 2.4 * speed * FIXED_DT;
    let target_x = actor.x + delta.0 / gain - (time * 0.9).sin() * 10.0;
    let target_y = actor.y + delta.1 / gain + 6.5 - (time * 1.8).sin() * 2.5;
    actor.step(FIXED_DT, target_x, target_y, false);
    result
}

fn make_actor(id: u32, kind: CalamityKind, x: f32, y: f32) -> BossActor2D {
    let phases = [
        PhaseSpec {
            phase_index: 0,
            hp_ratio_threshold: 1.0,
            speed_mult: 1.0,
            cooldown_mult: 1.0,
            enraged: false,
            attack_mask: 3,
        },
        PhaseSpec {
            phase_index: 1,
            hp_ratio_threshold: 0.50,
            speed_mult: 1.2,
            cooldown_mult: 0.80,
            enraged: true,
            attack_mask: 3,
        },
    ];
    let (rig, hp, projectile, element, a, b) = match kind {
        CalamityKind::Cindercoil => (
            BossRigKind::FlightManeuver,
            145.0,
            ProjectileKind::Fireball,
            Element::Fire,
            ProjectileFormation::AimedFan {
                count: 3,
                spread_rad: 0.52,
                speed: 10.5,
                aim_rad: 0.0,
            },
            ProjectileFormation::RadialBurst {
                count: 5,
                speed: 8.0,
                phase_rad: 0.2,
            },
        ),
        CalamityKind::Flintskitter => (
            BossRigKind::SubterraneanSpline,
            195.0,
            ProjectileKind::BossPatternOrb,
            Element::Physical,
            ProjectileFormation::RadialBurst {
                count: 6,
                speed: 7.5,
                phase_rad: 0.4,
            },
            ProjectileFormation::AimedFan {
                count: 3,
                spread_rad: 0.35,
                speed: 12.0,
                aim_rad: 0.0,
            },
        ),
    };
    let attack = |id, formation, ticks| BossAttackSpec {
        id,
        min_range: 0.0,
        max_range: 22.0,
        telegraph_ticks: ticks,
        active_ticks: 3,
        recovery_opening_ticks: 35,
        projectile_kind: projectile,
        element,
        formation,
        summons_count: 0,
        arena_hazard_code: 0,
    };
    let mut actor = BossActor2D::new(
        id,
        rig,
        x,
        y,
        hp,
        vec![phases[0], phases[1]],
        vec![attack(0, a, 24), attack(1, b, 34)],
    );
    if kind == CalamityKind::Flintskitter {
        actor.chain = Some(SegmentedChainRig::new(7, 0.82, x, y));
    }
    let part = |id, kind, dx, dy, hp, armor, guard, attack_mask, seg| BossPart {
        id,
        kind,
        offset_x: dx,
        offset_y: dy,
        world_x: x + dx,
        world_y: y + dy,
        half_w: 0.48,
        half_h: 0.48,
        hp,
        max_hp: hp,
        armor_flat: armor,
        damage_mult: 1.0,
        parent_guard_part: guard,
        disables_attack_mask: attack_mask,
        segment_index: seg,
        broken: false,
    };
    actor.add_part(part(
        1,
        BossPartKind::CoreWeakPoint,
        0.0,
        0.0,
        hp,
        0.0,
        Some(2),
        0,
        None,
    ));
    match kind {
        CalamityKind::Cindercoil => {
            actor.add_part(part(
                2,
                BossPartKind::ShieldWing,
                -1.4,
                0.35,
                28.0,
                2.0,
                None,
                2,
                None,
            ));
            actor.add_part(part(
                3,
                BossPartKind::ShieldWing,
                1.4,
                0.35,
                28.0,
                2.0,
                None,
                0,
                None,
            ));
            actor.add_part(part(
                4,
                BossPartKind::AppendageWeapon,
                0.0,
                1.45,
                24.0,
                1.0,
                None,
                1,
                None,
            ));
        }
        CalamityKind::Flintskitter => {
            actor.add_part(part(
                2,
                BossPartKind::ArmorPlate,
                0.0,
                0.0,
                36.0,
                6.0,
                None,
                0,
                Some(2),
            ));
            actor.add_part(part(
                3,
                BossPartKind::AppendageWeapon,
                -0.75,
                0.72,
                28.0,
                3.0,
                None,
                1,
                Some(0),
            ));
            actor.add_part(part(
                4,
                BossPartKind::AppendageWeapon,
                0.75,
                0.72,
                28.0,
                3.0,
                None,
                2,
                Some(0),
            ));
            for index in 3..7 {
                actor.add_part(part(
                    index as u32 + 2,
                    BossPartKind::BodySegment,
                    0.0,
                    0.0,
                    30.0,
                    3.0,
                    None,
                    0,
                    Some(index),
                ));
            }
        }
    }
    actor
}

impl Calamities {
    pub fn new(side: u16) -> Self {
        Self::new_with_ruleset(side, crate::Ruleset::V010)
    }

    pub fn new_with_ruleset(side: u16, ruleset: crate::Ruleset) -> Self {
        Self {
            side,
            ruleset,
            tick: 0,
            next_id: 1,
            encounters: Vec::new(),
            shot_pool: ProjectileWorld2D::new(MAX_SHOTS),
            receipts: VecDeque::new(),
        }
    }

    pub fn encounters(&self) -> &[Encounter] {
        &self.encounters
    }
    pub fn receipts(&self) -> impl DoubleEndedIterator<Item = &Receipt> {
        self.receipts.iter()
    }
    pub fn terrain_reactions(&self) -> &[TerrainReactionRequest] {
        &self.shot_pool.terrain_reactions
    }
    pub fn projectiles(&self) -> Vec<ProjectileSnapshot> {
        let mut out = Vec::new();
        self.shot_pool.write_snapshots(&mut out, MAX_SHOTS);
        out
    }

    fn remember(&mut self, boss: u32, kind: ReceiptKind) {
        if self.receipts.len() == MAX_RECEIPTS {
            self.receipts.pop_front();
        }
        self.receipts.push_back(Receipt {
            tick: self.tick,
            boss,
            kind,
        });
    }

    pub fn summon(
        &mut self,
        kind: CalamityKind,
        x: u16,
        y: u16,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, CalamityError> {
        if x < AXIS_MARGIN
            || y < AXIS_MARGIN
            || x >= self.side.saturating_sub(AXIS_MARGIN)
            || y >= self.side.saturating_sub(AXIS_MARGIN)
        {
            return Err(CalamityError::Bounds);
        }
        let survey = RealmTerrain {
            side: self.side,
            source: &terrain,
        };
        if survey.surface(i32::from(x), i32::from(y)) != TileSurface2D::Empty
            || !terrain(x, y).is_some_and(|c| {
                c.material.is_solid() && !c.burning && c.lava_mu == 0 && c.water_mu <= 32
            })
        {
            return Err(CalamityError::UnsafeAnchor);
        }
        // Keep defeated encounters available for inspection until a slot is needed.
        if self.encounters.len() >= MAX_ENCOUNTERS {
            let Some(dead) = self
                .encounters
                .iter()
                .position(|e| e.boss.action_state == BossActionState::Defeated)
            else {
                return Err(CalamityError::Full);
            };
            self.encounters.remove(dead);
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(CalamityError::Full)?;
        self.encounters.push(Encounter {
            kind,
            boss: make_actor(id, kind, f32::from(x) + 0.5, f32::from(y) + 0.5),
            last_ward: None,
            last_burst: None,
            drive: None,
            drive_result: None,
        });
        self.remember(id, ReceiptKind::Summoned);
        Ok(id)
    }

    /// Queue a lawful steering intent for Flintskitter (and Cindercoil on v0.2.0).
    /// (0,0) holds possession; latest command wins and no position changes until a new world tick.
    pub fn drive(&mut self, id: u32, dx: i8, dy: i8) -> Result<(), CalamityError> {
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dy) {
            return Err(CalamityError::InvalidDrive);
        }
        let v020 = self.ruleset == crate::Ruleset::V020;
        let e = self
            .encounters
            .iter_mut()
            .find(|e| e.boss.id == id && e.boss.action_state != BossActionState::Defeated)
            .ok_or(CalamityError::Missing)?;
        if !v020 && e.kind != CalamityKind::Flintskitter {
            return Err(CalamityError::NotDriveable);
        }
        e.drive = Some(DriveIntent { dx, dy });
        e.drive_result = None;
        Ok(())
    }
    /// Release possession and resume the ordinary boss director next tick.
    pub fn release(&mut self, id: u32) -> Result<(), CalamityError> {
        let v020 = self.ruleset == crate::Ruleset::V020;
        let e = self
            .encounters
            .iter_mut()
            .find(|e| e.boss.id == id && e.boss.action_state != BossActionState::Defeated)
            .ok_or(CalamityError::Missing)?;
        if !v020 && e.kind != CalamityKind::Flintskitter {
            return Err(CalamityError::NotDriveable);
        }
        e.drive = None;
        e.drive_result = None;
        Ok(())
    }

    /// Fire a cooldown-gated aimed projectile fan from a currently possessed calamity.
    pub fn burst(&mut self, id: u32, dx: i8, dy: i8) -> Result<u16, CalamityError> {
        if self.ruleset != crate::Ruleset::V020 {
            return Err(CalamityError::NotDriveable);
        }
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dy) || (dx == 0 && dy == 0) {
            return Err(CalamityError::InvalidDrive);
        }
        let Some(idx) = self
            .encounters
            .iter()
            .position(|e| e.boss.id == id && e.boss.action_state != BossActionState::Defeated)
        else {
            return Err(CalamityError::Missing);
        };
        if self.encounters[idx].drive.is_none() {
            return Err(CalamityError::NotDriveable);
        }
        if self.encounters[idx]
            .last_burst
            .is_some_and(|t| self.tick.saturating_sub(t) < BURST_COOLDOWN_TICKS)
        {
            return Err(CalamityError::Cooldown);
        }
        let (kind, element) = match self.encounters[idx].kind {
            CalamityKind::Cindercoil => (ProjectileKind::Fireball, Element::Fire),
            CalamityKind::Flintskitter => (ProjectileKind::BossPatternOrb, Element::Physical),
        };
        let (origin_x, origin_y) = (self.encounters[idx].boss.x, self.encounters[idx].boss.y);
        let aim_rad = f32::from(dy).atan2(f32::from(dx));
        let mut spec = ProjectileSpec::preset(kind, id, 1, origin_x, origin_y, 0.0, 0.0);
        spec.element = element;
        spec.ax = 0.0;
        spec.ay = 0.0;
        spec.life_ticks = 54;
        let count = spawn_formation(
            &mut self.shot_pool,
            ProjectileFormation::AimedFan {
                count: 3,
                spread_rad: 0.42,
                speed: 10.5,
                aim_rad,
            },
            spec,
            origin_x,
            origin_y,
        ) as u16;
        self.encounters[idx].last_burst = Some(self.tick);
        self.remember(id, ReceiptKind::Pattern { count });
        Ok(count)
    }

    /// A player ward strikes one actual, unbroken hitbox intersecting the
    /// chosen tile. Stable nearest-part ordering resolves overlapping parts.
    pub fn strike(&mut self, id: u32, x: u16, y: u16) -> Result<f32, CalamityError> {
        if x >= self.side || y >= self.side {
            return Err(CalamityError::Bounds);
        }
        let e = self
            .encounters
            .iter_mut()
            .find(|e| e.boss.id == id && e.boss.action_state != BossActionState::Defeated)
            .ok_or(CalamityError::Missing)?;
        if e.last_ward == Some(self.tick) {
            return Err(CalamityError::Cooldown);
        }
        let (px, py) = (f32::from(x) + 0.5, f32::from(y) + 0.5);
        let part = e
            .boss
            .parts
            .iter()
            .filter(|p| {
                !p.broken
                    && (p.world_x - px).abs() <= p.half_w + 0.5
                    && (p.world_y - py).abs() <= p.half_h + 0.5
            })
            .min_by(|a, b| {
                let d = |p: &BossPart| (p.world_x - px).powi(2) + (p.world_y - py).powi(2);
                d(a).total_cmp(&d(b)).then(a.id.cmp(&b.id))
            })
            .map(|p| p.id)
            .ok_or(CalamityError::InvalidPart)?;
        e.last_ward = Some(self.tick);
        let hit = e.boss.damage_part(part, WARD_DAMAGE);
        if e.boss.action_state == BossActionState::Defeated {
            e.drive = None;
            e.drive_result = None;
        }
        let events = std::mem::take(&mut e.boss.events);
        self.remember(
            id,
            ReceiptKind::Ward {
                part,
                damage_tenths: (hit * 10.0).round() as u16,
            },
        );
        for event in events {
            self.register_boss_event(event, 0.0, 0.0);
        }
        Ok(hit)
    }

    pub fn step(&mut self, tick: u64, terrain: impl Fn(u16, u16) -> Option<EntropyCell>) {
        let _ = self.step_with_defenders(tick, terrain, &[]);
    }

    /// Step all active calamities and swept projectiles against real terrain
    /// and live settlement defenders. Returns actual projectile-to-defender hits
    /// resolved by EIDOLITH's swept CCD projectile solver.
    pub fn step_with_defenders(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        defenders: &[DefenderTarget],
    ) -> Vec<DefenderHit> {
        if tick <= self.tick {
            return Vec::new();
        }
        self.tick = tick;
        let mut events = Vec::new();
        for e in &mut self.encounters {
            let a = &mut e.boss;
            if e.kind == CalamityKind::Cindercoil {
                let wave = (a.time_acc * 4.0).sin() * 0.65;
                let phase = a.current_phase as f32 * 0.1;
                for p in a
                    .parts
                    .iter_mut()
                    .filter(|p| p.kind == BossPartKind::ShieldWing)
                {
                    p.offset_y = 0.35 + wave;
                    p.offset_x = p.offset_x.signum() * (1.4 + wave.abs() * 0.18 + phase);
                }
            }
            if let Some(intent) = e.drive {
                let query = RealmTerrain {
                    side: self.side,
                    source: &terrain,
                };
                e.drive_result = Some(match e.kind {
                    CalamityKind::Flintskitter => drive_spline(a, intent, &query),
                    CalamityKind::Cindercoil => drive_flight(a, intent, &query),
                });
                if a.action_state == BossActionState::Defeated {
                    e.drive = None;
                    e.drive_result = None;
                }
            } else {
                a.step(FIXED_DT, a.anchor_x, a.anchor_y, false);
            }
            events.extend(
                a.events
                    .drain(..)
                    .map(|event| (event, a.anchor_x, a.anchor_y)),
            );
        }
        for (event, x, y) in events {
            self.register_boss_event(event, x, y);
        }
        let targets: Vec<eidolith::projectiles::ProjectileTarget2D> = defenders
            .iter()
            .map(|d| eidolith::projectiles::ProjectileTarget2D {
                id: d.worker_id,
                faction: 2,
                x: d.x,
                y: d.y,
                half_w: d.radius,
                half_h: d.radius,
                shield_active: false,
                parry_active: false,
                shield_dir_x: 0.0,
                shield_dir_y: 0.0,
                shield_half_arc_cos: 0.0,
                melee_deflect_active: false,
                alive: true,
            })
            .collect();
        self.shot_pool.step(
            FIXED_DT,
            &RealmTerrain {
                side: self.side,
                source: &terrain,
            },
            &targets,
        );
        let ceiling = i32::from(self.side);
        let mut hits = Vec::new();
        let mut contact_receipts = Vec::new();
        for event in &self.shot_pool.events {
            match *event {
                ProjectileEvent::HitTerrain {
                    kind,
                    tile_x,
                    tile_y,
                    ..
                } if (0..ceiling).contains(&tile_x) && (0..ceiling).contains(&tile_y) => {
                    contact_receipts.push((
                        0,
                        ReceiptKind::TerrainContact {
                            projectile: kind,
                            x: tile_x,
                            y: tile_y,
                        },
                    ));
                }
                ProjectileEvent::HitTarget {
                    owner_id,
                    target_id,
                    damage,
                    ..
                } => {
                    let dealt = damage.max(1.0).round().min(100.0) as u16;
                    hits.push(DefenderHit {
                        boss_id: owner_id,
                        worker_id: target_id,
                        damage: dealt,
                    });
                    contact_receipts.push((
                        owner_id,
                        ReceiptKind::DefenderHit {
                            worker_id: target_id,
                            damage_tenths: dealt.saturating_mul(10),
                        },
                    ));
                }
                _ => {}
            }
        }
        for (boss, hit) in contact_receipts {
            self.remember(boss, hit);
        }
        hits
    }

    /// Resolve a native defender counter-volley against the closest live
    /// calamity part within range. Uses EIDOLITH's BossActor2D::damage_part.
    /// Pick the nearest eligible defender with a live unbroken boss part inside
    /// THAT defender's range. An out-of-range defender never masks a nearer valid one.
    pub fn best_defender_strike(
        &mut self,
        defenders: &[(u32, u16, u16, u16, u32)],
    ) -> Option<(u32, u16, u16, f32)> {
        struct Candidate {
            dist_sq: f32,
            boss_id: u32,
            part_id: u32,
            worker_id: u32,
            encounter_idx: usize,
            wx: u16,
            wy: u16,
            attack: u16,
        }
        let mut best: Option<Candidate> = None;
        for &(worker_id, wx_u, wy_u, attack, range) in defenders {
            let (wx, wy) = (f32::from(wx_u) + 0.5, f32::from(wy_u) + 0.5);
            let range_sq = (range as f32).powi(2);
            for (ei, e) in self.encounters.iter().enumerate() {
                if e.boss.action_state == BossActionState::Defeated || e.last_ward == Some(self.tick)
                {
                    continue;
                }
                for p in e.boss.parts.iter().filter(|p| !p.broken) {
                    let dist_sq = (p.world_x - wx).powi(2) + (p.world_y - wy).powi(2);
                    if dist_sq > range_sq {
                        continue;
                    }
                    let replace = match &best {
                        None => true,
                        Some(prev) => dist_sq
                            .total_cmp(&prev.dist_sq)
                            .then(e.boss.id.cmp(&prev.boss_id))
                            .then(p.id.cmp(&prev.part_id))
                            .then(worker_id.cmp(&prev.worker_id))
                            .is_lt(),
                    };
                    if replace {
                        best = Some(Candidate {
                            dist_sq,
                            boss_id: e.boss.id,
                            part_id: p.id,
                            worker_id,
                            encounter_idx: ei,
                            wx: wx_u,
                            wy: wy_u,
                            attack,
                        });
                    }
                }
            }
        }
        let Candidate {
            boss_id,
            part_id,
            encounter_idx: ei,
            wx: wx_u,
            wy: wy_u,
            attack,
            ..
        } = best?;
        let encounter = &mut self.encounters[ei];
        encounter.last_ward = Some(self.tick);
        let dealt = encounter.boss.damage_part(part_id, f32::from(attack));
        if encounter.boss.action_state == BossActionState::Defeated {
            encounter.drive = None;
            encounter.drive_result = None;
        }
        let events = std::mem::take(&mut encounter.boss.events);
        self.remember(
            boss_id,
            ReceiptKind::Ward {
                part: part_id,
                damage_tenths: (dealt * 10.0).round() as u16,
            },
        );
        for event in events {
            self.register_boss_event(event, 0.0, 0.0);
        }
        Some((boss_id, wx_u, wy_u, dealt))
    }

    pub fn defender_strike(
        &mut self,
        worker_x: u16,
        worker_y: u16,
        attack: u16,
        range: u32,
    ) -> Option<(u32, f32)> {
        let (wx, wy) = (f32::from(worker_x) + 0.5, f32::from(worker_y) + 0.5);
        let range_sq = (range as f32).powi(2);
        let encounter = self.encounters.iter_mut().find(|e| {
            e.boss.action_state != BossActionState::Defeated
                && e.last_ward != Some(self.tick)
                && (e.boss.x - wx).powi(2) + (e.boss.y - wy).powi(2) <= range_sq
        })?;
        let part_id = encounter
            .boss
            .parts
            .iter()
            .filter(|p| !p.broken)
            .min_by(|a, b| {
                let da = (a.world_x - wx).powi(2) + (a.world_y - wy).powi(2);
                let db = (b.world_x - wx).powi(2) + (b.world_y - wy).powi(2);
                da.total_cmp(&db).then(a.id.cmp(&b.id))
            })?
            .id;
        let boss_id = encounter.boss.id;
        encounter.last_ward = Some(self.tick);
        let dealt = encounter.boss.damage_part(part_id, f32::from(attack));
        if encounter.boss.action_state == BossActionState::Defeated {
            encounter.drive = None;
            encounter.drive_result = None;
        }
        let events = std::mem::take(&mut encounter.boss.events);
        self.remember(
            boss_id,
            ReceiptKind::Ward {
                part: part_id,
                damage_tenths: (dealt * 10.0).round() as u16,
            },
        );
        for event in events {
            self.register_boss_event(event, wx, wy);
        }
        Some((boss_id, dealt))
    }

    fn register_boss_event(&mut self, event: BossEvent, target_x: f32, target_y: f32) {
        match event {
            BossEvent::TelegraphStarted {
                boss_id,
                attack_id,
                telegraph_ticks,
            } => self.remember(
                boss_id,
                ReceiptKind::Telegraph {
                    attack: attack_id,
                    ticks: telegraph_ticks,
                },
            ),
            BossEvent::ProjectilePattern {
                boss_id,
                origin_x,
                origin_y,
                kind,
                element,
                mut formation,
            } => {
                if let ProjectileFormation::AimedFan {
                    ref mut aim_rad, ..
                } = formation
                {
                    *aim_rad = (target_y - origin_y).atan2(target_x - origin_x);
                }
                let mut spec =
                    ProjectileSpec::preset(kind, boss_id, 1, origin_x, origin_y, 0.0, 0.0);
                spec.element = element;
                spec.ax = 0.0;
                spec.ay = 0.0;
                spec.life_ticks = 54;
                let count =
                    spawn_formation(&mut self.shot_pool, formation, spec, origin_x, origin_y);
                self.remember(
                    boss_id,
                    ReceiptKind::Pattern {
                        count: count as u16,
                    },
                );
            }
            BossEvent::OpeningWindow {
                boss_id,
                recovery_ticks,
            } => self.remember(
                boss_id,
                ReceiptKind::Opening {
                    ticks: recovery_ticks,
                },
            ),
            BossEvent::PhaseChanged { boss_id, phase, .. } => {
                self.remember(boss_id, ReceiptKind::Phase { phase })
            }
            BossEvent::PartBroken {
                boss_id,
                part_id,
                disabled_attack_mask,
                ..
            } => self.remember(
                boss_id,
                ReceiptKind::PartBroken {
                    part: part_id,
                    disabled_mask: disabled_attack_mask,
                },
            ),
            BossEvent::Defeated { boss_id } => self.remember(boss_id, ReceiptKind::Defeated),
            BossEvent::SummonMinions { .. } | BossEvent::ArenaManipulation { .. } => {}
        }
    }

    /// Deterministic fingerprint of visible encounter state and real receipts.
    /// This is not a portable save of the opaque engine pools or director.
    pub fn state_hash(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        let mut mix = |v: u64| {
            h = (h ^ v).wrapping_mul(0x100000001b3);
        };
        mix(self.tick);
        mix(self.next_id.into());
        mix(self.side.into());
        if self.ruleset != crate::Ruleset::V010 {
            mix(0x52554c45);
            mix(u64::from(self.ruleset as u8));
        }
        for e in &self.encounters {
            let a = &e.boss;
            for v in [
                u64::from(a.id),
                e.kind as u64,
                a.current_phase.into(),
                a.action_state as u64,
                a.state_ticks.into(),
                a.disabled_attack_mask.into(),
                e.last_ward.unwrap_or(u64::MAX),
            ] {
                mix(v);
            }
            if self.ruleset != crate::Ruleset::V010 {
                mix(e.last_burst.unwrap_or(u64::MAX));
            }
            mix(e.drive.map_or(0, |d| {
                1 + u64::from((d.dx + 1) as u8) * 3 + u64::from((d.dy + 1) as u8)
            }));
            mix(e.drive_result.map_or(0, |r| 1 + r as u64));
            for v in [a.x, a.y, a.vx, a.vy, a.hp, a.time_acc] {
                mix(v.to_bits().into());
            }
            for p in &a.parts {
                for v in [
                    p.id.into(),
                    p.world_x.to_bits().into(),
                    p.world_y.to_bits().into(),
                    p.hp.to_bits().into(),
                    u64::from(p.broken),
                ] {
                    mix(v);
                }
            }
            if let Some(chain) = &a.chain {
                for (&x, &y) in chain.seg_x.iter().zip(&chain.seg_y) {
                    mix(x.to_bits().into());
                    mix(y.to_bits().into());
                }
            }
        }
        for p in self.projectiles() {
            for v in [
                p.kind as u64,
                p.element as u64,
                p.x.to_bits().into(),
                p.y.to_bits().into(),
                p.vx.to_bits().into(),
                p.vy.to_bits().into(),
                u64::from(p.stuck),
            ] {
                mix(v);
            }
        }
        for r in &self.receipts {
            mix(r.tick);
            mix(r.boss.into());
            match r.kind {
                ReceiptKind::Summoned => mix(0),
                ReceiptKind::Telegraph { attack, ticks } => {
                    mix(1);
                    mix(attack.into());
                    mix(ticks.into());
                }
                ReceiptKind::Pattern { count } => {
                    mix(2);
                    mix(count.into());
                }
                ReceiptKind::Opening { ticks } => {
                    mix(3);
                    mix(ticks.into());
                }
                ReceiptKind::Phase { phase } => {
                    mix(4);
                    mix(phase.into());
                }
                ReceiptKind::PartBroken {
                    part,
                    disabled_mask,
                } => {
                    mix(5);
                    mix(part.into());
                    mix(disabled_mask.into());
                }
                ReceiptKind::Ward {
                    part,
                    damage_tenths,
                } => {
                    mix(6);
                    mix(part.into());
                    mix(damage_tenths.into());
                }
                ReceiptKind::TerrainContact { projectile, x, y } => {
                    mix(7);
                    mix(projectile as u64);
                    mix(x as u64);
                    mix(y as u64);
                }
                ReceiptKind::DefenderHit {
                    worker_id,
                    damage_tenths,
                } => {
                    mix(9);
                    mix(worker_id.into());
                    mix(damage_tenths.into());
                }
                ReceiptKind::Defeated => mix(8),
            }
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};

    fn terrain(barrier: bool) -> EntropyWorld {
        let mut w = EntropyWorld::new(
            48,
            48,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for y in 0..48 {
            for x in 0..48 {
                let material = if barrier && y == 22 {
                    EntropyMaterial::FirebreakStone
                } else {
                    EntropyMaterial::Soil
                };
                w.set_cell(
                    x,
                    y,
                    EntropyCell {
                        material,
                        ..Default::default()
                    },
                )
                .unwrap();
            }
        }
        w
    }

    #[test]
    fn bounded_possession_advances_native_chain_and_preserves_concurrent_boss_ticks() {
        let run = || {
            let e = terrain(false);
            let cells = |x, y| e.get_cell(i32::from(x), i32::from(y));
            let mut scene = Calamities::new_with_ruleset(48, crate::Ruleset::V020);
            let rider = scene
                .summon(CalamityKind::Flintskitter, 24, 25, cells)
                .unwrap();
            let dragon = scene
                .summon(CalamityKind::Cindercoil, 26, 27, cells)
                .unwrap();
            assert_eq!(scene.burst(dragon, 1, 0), Err(CalamityError::NotDriveable));
            assert_eq!(scene.drive(dragon, 1, 0), Ok(()));
            assert_eq!(scene.release(dragon), Ok(()));
            assert_eq!(
                scene.drive(rider, -128, 0),
                Err(CalamityError::InvalidDrive)
            );
            let pos = |s: &Calamities| {
                let b = &s.encounters[0].boss;
                (b.x, b.y)
            };
            let start = pos(&scene);
            scene.drive(rider, 1, -1).unwrap();
            assert_eq!(pos(&scene), start);
            for t in 1..=5 {
                let was = pos(&scene);
                scene.step(t, cells);
                let now = pos(&scene);
                assert!(
                    (now.0 - was.0 - (DRIVE_SPEED * FIXED_DT * std::f32::consts::FRAC_1_SQRT_2))
                        .abs()
                        < 0.00001
                );
                assert!(now.1 < was.1);
                let a = &scene.encounters[0];
                assert_eq!(a.drive_result(), Some(DriveResult::Advanced));
                let chain = a.boss.chain.as_ref().unwrap();
                for i in 1..chain.segment_count {
                    let d = ((chain.seg_x[i] - chain.seg_x[i - 1]).powi(2)
                        + (chain.seg_y[i] - chain.seg_y[i - 1]).powi(2))
                    .sqrt();
                    assert!((d - chain.spacing).abs() < 0.001);
                }
            }
            assert!(scene.encounters[1].boss.time_acc > 0.15);
            scene.drive(rider, 0, 0).unwrap();
            let held = pos(&scene);
            scene.step(6, cells);
            assert!(
                (pos(&scene).0 - held.0).abs() < 0.00001
                    && (pos(&scene).1 - held.1).abs() < 0.00001
            );
            assert_eq!(scene.encounters[0].drive_result(), Some(DriveResult::Held));
            let same = scene.state_hash();
            scene.step(6, cells);
            assert_eq!(scene.state_hash(), same);
            scene.release(rider).unwrap();
            scene.step(7, cells);
            assert_eq!(scene.encounters[0].drive_intent(), None);
            assert!(pos(&scene).0 > held.0 + 0.2);
            scene.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn live_flood_blocks_motion_then_drain_restores_same_native_path() {
        let mut e = terrain(false);
        let mut scene = Calamities::new(48);
        let actor = scene
            .summon(CalamityKind::Flintskitter, 24, 25, |x, y| {
                e.get_cell(x.into(), y.into())
            })
            .unwrap();
        let dry = e.get_cell(25, 25).unwrap();
        let mut flood = dry;
        flood.water_mu = 480;
        e.set_cell(25, 25, flood).unwrap();
        scene.drive(actor, 1, 0).unwrap();
        for t in 1..=8 {
            scene.step(t, |x, y| e.get_cell(x.into(), y.into()));
        }
        let stopped_x = scene.encounters[0].boss.x;
        let stopped_y = scene.encounters[0].boss.y;
        assert!(stopped_x + DRIVE_RADIUS < 25.0);
        assert_eq!(
            scene.encounters[0].drive_result(),
            Some(DriveResult::Blocked)
        );
        e.set_cell(25, 25, dry).unwrap();
        for t in 9..=14 {
            scene.step(t, |x, y| e.get_cell(x.into(), y.into()));
        }
        let now = &scene.encounters[0];
        assert!(now.boss.x > 25.0 && (now.boss.y - stopped_y).abs() < 0.00001);
        assert_eq!(now.drive_result(), Some(DriveResult::Advanced));
    }

    #[test]
    fn native_patterns_impact_current_stone_band_but_not_a_cleared_map() {
        let run = |barrier| {
            let e = terrain(barrier);
            let cells = |x, y| e.get_cell(i32::from(x), i32::from(y));
            let mut scene = Calamities::new_with_ruleset(48, crate::Ruleset::V020);
            assert_eq!(
                scene.summon(CalamityKind::Flintskitter, 24, 25, cells),
                Ok(1)
            );
            let mut seen_pattern = false;
            let mut hit = 0;
            for tick in 1..=400 {
                scene.step(tick, cells);
                seen_pattern |= scene
                    .receipts()
                    .any(|r| matches!(r.kind, ReceiptKind::Pattern { count: 1.., .. }));
                hit += scene
                    .shot_pool
                    .events
                    .iter()
                    .filter(|e| matches!(e, ProjectileEvent::HitTerrain { tile_y: 22, .. }))
                    .count();
                assert!(scene.projectiles().len() <= MAX_SHOTS);
            }
            assert!(seen_pattern);
            assert_eq!(
                hit > 0,
                scene
                    .receipts()
                    .any(|r| matches!(r.kind, ReceiptKind::TerrainContact { y: 22, .. }))
            );
            (scene.state_hash(), hit)
        };
        let with_rock = run(true);
        assert_eq!(with_rock, run(true));
        assert!(with_rock.1 > 0);
        assert_eq!(run(false).1, 0);
    }

    #[test]
    fn cindercoil_wings_move_and_native_fireball_produces_fire_requests() {
        let e = terrain(false);
        let cells = |x, y| e.get_cell(i32::from(x), i32::from(y));
        let mut scene = Calamities::new(48);
        scene
            .summon(CalamityKind::Cindercoil, 24, 25, cells)
            .unwrap();
        let initial_x = scene.encounters()[0].boss.parts[1].offset_x;
        let mut fired = false;
        let mut fire_requests = 0;
        for tick in 1..=220 {
            scene.step(tick, cells);
            fired |= scene
                .projectiles()
                .iter()
                .any(|p| p.kind == ProjectileKind::Fireball);
            fire_requests += scene
                .terrain_reactions()
                .iter()
                .filter(|r| r.kind == eidolith::projectiles::TerrainReactionKind::Ignite)
                .count();
            if tick == 12 {
                assert_ne!(scene.encounters()[0].boss.parts[1].offset_x, initial_x);
            }
        }
        assert!(fired && fire_requests > 0);
    }

    #[test]
    fn actual_hitboxes_break_armor_and_native_chain_remains_connected() {
        let e = terrain(false);
        let cells = |x, y| e.get_cell(i32::from(x), i32::from(y));
        let mut a = Calamities::new(48);
        let id = a.summon(CalamityKind::Flintskitter, 24, 25, cells).unwrap();
        assert_eq!(a.strike(id, 45, 45), Err(CalamityError::InvalidPart));
        for tick in 1..=4 {
            a.step(tick, cells);
            let actor = &a.encounters()[0].boss;
            let chain = actor.chain.as_ref().unwrap();
            for i in 1..chain.segment_count {
                let d = ((chain.seg_x[i] - chain.seg_x[i - 1]).powi(2)
                    + (chain.seg_y[i] - chain.seg_y[i - 1]).powi(2))
                .sqrt();
                assert!((d - chain.spacing).abs() < 0.001);
            }
            let p = &actor.parts[2];
            let (tx, ty) = (p.world_x.floor() as u16, p.world_y.floor() as u16);
            if !p.broken {
                assert!(a.strike(id, tx, ty).unwrap() > 0.0);
                assert_eq!(a.strike(id, tx, ty), Err(CalamityError::Cooldown));
            }
        }
        assert_ne!(a.encounters()[0].boss.disabled_attack_mask & 1, 0);
        assert!(a
            .receipts()
            .any(|r| matches!(r.kind, ReceiptKind::PartBroken { part: 3, .. })));
        assert!(a
            .receipts()
            .any(|r| matches!(r.kind, ReceiptKind::Opening { ticks: 30.. })));
        let before = a.state_hash();
        a.step(4, cells);
        assert_eq!(a.state_hash(), before);
    }
}
