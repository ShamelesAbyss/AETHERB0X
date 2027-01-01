//! Isolated Wardglint prototype. Requires an explicit new action; never
//! call from baseline fort ticks. Native EIDOLITH owns swept resolution.
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    kinetics_v2::{TerrainQuery2D, TileSurface2D},
    projectiles::{
        ProjectileEvent, ProjectileKind, ProjectileSpec, ProjectileTarget2D, ProjectileWorld2D,
    },
};
pub type Tile = (u16, u16);
pub const RANGE: u16 = 4;
pub const CHARGE_COST: u16 = 1;
const DT: f32 = 0.05;
const DAMAGE: u16 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unit {
    pub id: u32,
    pub town: u32,
    pub tile: Tile,
    pub hp: u16,
    pub away: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fort {
    pub town: u32,
    pub tile: Tile,
    pub fortified: bool,
    pub charge: u16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub town: u32,
    pub defender: u32,
    pub hostile: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Hit { victim: u32, amount: u16 },
    Obstructed { tile: (i32, i32) },
    Miss,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reject {
    Bounds,
    DormantFort,
    MissingDefender,
    NotHostile,
    OutOfRange,
    NoCharge,
    NativeUnavailable,
    NoHit(Outcome),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Plan {
    pub request: Request,
    pub cost: u16,
    pub outcome: Outcome,
}

/// Read-only snapshot plan. The caller must commit a single atomic debit and
/// revalidate authority before applying any hit. Explicit target only: neutral
/// actors cannot be selected and no other unit can become collateral damage.
pub fn plan(
    req: Request,
    side: u16,
    fort: Fort,
    unit: impl Fn(u32) -> Option<Unit>,
    at_war: impl Fn(u32, u32) -> bool,
    terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<Plan, Reject> {
    let (emitter, target) = validate(req, side, fort, &unit, &at_war, &terrain)?;
    let start = emitter.tile;
    let end = target.tile;
    let mut spec = ProjectileSpec::preset(
        ProjectileKind::MagicBolt,
        emitter.id,
        fort.town as u8,
        f32::from(start.0) + 0.5,
        f32::from(start.1) + 0.5,
        (f32::from(end.0) - f32::from(start.0)) / DT,
        (f32::from(end.1) - f32::from(start.1)) / DT,
    );
    spec.flags = 0;
    spec.ax = 0.0;
    spec.ay = 0.0;
    spec.radius = 0.10;
    spec.damage = f32::from(DAMAGE);
    spec.poise_damage = 0.0;
    spec.knockback = 0.0;
    spec.life_ticks = 2;
    spec.pierce_remaining = 0;
    spec.bounces_remaining = 0;
    spec.homing_range = 0.0;
    spec.homing_turn_rate = 0.0;
    spec.aoe_radius = 0.0;
    spec.status_apply = None;
    let mut native = ProjectileWorld2D::new(1);
    let id = native.spawn(spec).ok_or(Reject::NativeUnavailable)?;
    let targets = [ProjectileTarget2D {
        id: target.id,
        faction: target.town as u8,
        x: f32::from(end.0) + 0.5,
        y: f32::from(end.1) + 0.5,
        half_w: 0.22,
        half_h: 0.22,
        shield_active: false,
        parry_active: false,
        shield_dir_x: 0.0,
        shield_dir_y: 0.0,
        shield_half_arc_cos: 0.0,
        melee_deflect_active: false,
        alive: true,
    }];
    native.step(
        DT,
        &Realm {
            side,
            terrain: &terrain,
        },
        &targets,
    );
    let outcome = native
        .events
        .iter()
        .find_map(|e| match *e {
            ProjectileEvent::HitTarget {
                handle,
                target_id,
                owner_id,
                damage,
                ..
            } if handle == id
                && target_id == target.id
                && owner_id == emitter.id
                && damage.is_finite() =>
            {
                Some(Outcome::Hit {
                    victim: target_id,
                    amount: (damage.clamp(0.0, f32::from(DAMAGE)) as u16).min(target.hp),
                })
            }
            ProjectileEvent::HitTerrain {
                handle,
                tile_x,
                tile_y,
                ..
            } if handle == id => Some(Outcome::Obstructed {
                tile: (tile_x, tile_y),
            }),
            _ => None,
        })
        .unwrap_or(Outcome::Miss);
    Ok(Plan {
        request: req,
        cost: CHARGE_COST,
        outcome,
    })
}

/// Safe narrow commit seam: plan on the latest authoritative snapshot at the
/// invocation point, then atomically apply one cost / optional hp change in
/// the owner. If previewed first, compare this fresh result before committing.
fn validate(
    req: Request,
    side: u16,
    fort: Fort,
    unit: &impl Fn(u32) -> Option<Unit>,
    at_war: &impl Fn(u32, u32) -> bool,
    read: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<(Unit, Unit), Reject> {
    let defender = emitter(req.town, side, fort, unit(req.defender), read)?;
    if defender.id != req.defender {
        return Err(Reject::MissingDefender);
    }
    let valid_tile = |p: Tile| p.0 < side && p.1 < side;
    let target = unit(req.hostile)
        .filter(|u| {
            u.id == req.hostile
                && u.id > 0
                && u.town != req.town
                && (1..=12).contains(&u.town)
                && u.hp > 0
                && !u.away
                && valid_tile(u.tile)
                && at_war(req.town, u.town)
        })
        .ok_or(Reject::NotHostile)?;
    if !(2..=RANGE).contains(&distance(defender.tile, target.tile))
        || distance(fort.tile, target.tile) > RANGE
    {
        return Err(Reject::OutOfRange);
    }
    if fort.charge < CHARGE_COST {
        return Err(Reject::NoCharge);
    }
    Ok((defender, target))
}
/// The same paid, on-site emitter eligibility used by the native cast.
pub(crate) fn emitter(
    town: u32,
    side: u16,
    fort: Fort,
    defender: Option<Unit>,
    read: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<Unit, Reject> {
    let valid_tile = |p: Tile| p.0 < side && p.1 < side;
    let ground = |p: Tile| {
        read(p.0, p.1).is_some_and(|c| {
            c.material.is_solid()
                && c.water_mu <= 32
                && c.lava_mu == 0
                && c.ice_mu == 0
                && !c.burning
                && !wall(c)
        })
    };
    if (!(16..=128).contains(&side) && side != 256) || !valid_tile(fort.tile) {
        return Err(Reject::Bounds);
    }
    if town != fort.town || !(1..=12).contains(&town) || !fort.fortified || !ground(fort.tile) {
        return Err(Reject::DormantFort);
    }
    defender
        .filter(|u| {
            u.id > 0
                && u.town == town
                && u.hp > 0
                && !u.away
                && valid_tile(u.tile)
                && distance(u.tile, fort.tile) <= 1
                && ground(u.tile)
        })
        .ok_or(Reject::MissingDefender)
}

fn distance(a: Tile, b: Tile) -> u16 {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}
fn wall(c: EntropyCell) -> bool {
    matches!(
        c.material,
        EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone
    ) || (c.material == EntropyMaterial::Stone && c.elevation_cm >= 2200)
}
struct Realm<'a, F> {
    side: u16,
    terrain: &'a F,
}
impl<F: Fn(u16, u16) -> Option<EntropyCell>> TerrainQuery2D for Realm<'_, F> {
    fn surface(&self, x: i32, y: i32) -> TileSurface2D {
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            return TileSurface2D::Solid;
        };
        if x >= self.side || y >= self.side || (self.terrain)(x, y).map_or(true, wall) {
            TileSurface2D::Solid
        } else {
            TileSurface2D::Empty
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(id: u32) -> Option<Unit> {
        match id {
            10 => Some(Unit {
                id,
                town: 1,
                tile: (5, 6),
                hp: 60,
                away: false,
            }),
            11 => Some(Unit {
                id,
                town: 2,
                tile: (8, 6),
                hp: 22,
                away: false,
            }),
            _ => None,
        }
    }
    fn cells(x: u16, y: u16, blocked: bool) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: if blocked && (x, y) == (7, 6) {
                EntropyMaterial::FirebreakStone
            } else {
                EntropyMaterial::Soil
            },
            ..Default::default()
        })
    }
    const FORT: Fort = Fort {
        town: 1,
        tile: (5, 6),
        fortified: true,
        charge: 1,
    };
    const CALL: Request = Request {
        town: 1,
        defender: 10,
        hostile: 11,
    };

    #[test]
    fn stock_sweep_hits_only_in_open_terrain() {
        let open = || {
            plan(
                CALL,
                16,
                FORT,
                entry,
                |a, b| (a, b) == (1, 2),
                |x, y| cells(x, y, false),
            )
            .unwrap()
        };
        let hit = open();
        assert_eq!(hit, open());
        assert_eq!(
            hit.outcome,
            Outcome::Hit {
                victim: 11,
                amount: 8
            }
        );
        assert_eq!(hit.cost, CHARGE_COST);
        let wall = plan(CALL, 16, FORT, entry, |_, _| true, |x, y| cells(x, y, true)).unwrap();
        assert_eq!(wall.outcome, Outcome::Obstructed { tile: (7, 6) });
    }

    #[test]
    fn actual_gates_are_fail_closed_and_rechecked() {
        let terrain = |x, y| cells(x, y, false);
        assert_eq!(
            plan(CALL, 16, FORT, entry, |_, _| false, terrain),
            Err(Reject::NotHostile)
        );
        assert_eq!(
            plan(
                CALL,
                16,
                FORT,
                |id| entry(id).map(|mut u| {
                    u.away = id == 10;
                    u
                }),
                |_, _| true,
                terrain
            ),
            Err(Reject::MissingDefender)
        );
        assert_eq!(
            plan(
                CALL,
                16,
                Fort { charge: 0, ..FORT },
                entry,
                |_, _| true,
                terrain
            ),
            Err(Reject::NoCharge)
        );
        assert_eq!(
            plan(
                CALL,
                16,
                Fort {
                    fortified: false,
                    ..FORT
                },
                entry,
                |_, _| true,
                terrain
            ),
            Err(Reject::DormantFort)
        );
    }
}
