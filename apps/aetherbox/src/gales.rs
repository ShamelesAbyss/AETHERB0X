//! Deterministic fictional gale planner. It proposes one safe cardinal move
//! per existing actor, never edits terrain, and never creates or relocates an
//! actor by itself. The host commits moves through Bestiary::relocate.
use crate::bestiary::Kind;
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    kinetics_v2::sweep_circle_aabb_toi,
};
use std::collections::BTreeSet;

pub const MAX_RADIUS: u8 = 7;
pub const MAX_OBSERVATIONS: usize = 96;
pub const MAX_PROCESSED: usize = 24;
pub const MAX_STRUCK_TILES: usize = 225;
const BODY_RADIUS: f32 = 0.20;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Spin {
    Clockwise,
    CounterClockwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GaleActor {
    pub id: u64,
    pub kind: Kind,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveIntent {
    pub id: u64,
    pub from: Tile,
    pub to: Tile,
    /// Selected unit tile impulse.
    pub impulse: [i8; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactReason {
    Bounds,
    Terrain,
    Habitat,
    Occupied,
    Reserved,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockedContact {
    pub id: u64,
    pub from: Tile,
    /// Actual first intersected tile for terrain, requested tile otherwise.
    /// Out-of-bounds edges always have no in-world tile.
    pub tile: Option<Tile>,
    pub reason: ContactReason,
    /// Quantized KINETICS sweep fraction, absent for logical constraints.
    pub toi_permille: Option<u16>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GalePlan {
    pub moves: Vec<MoveIntent>,
    pub contacts: Vec<BlockedContact>,
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaleError {
    Bounds,
    Radius,
    ObservationLimit,
    InvalidObservation,
    ConflictingIdentity,
}

fn blocked(c: EntropyCell) -> bool {
    c.burning
        || c.lava_mu > 0
        || matches!(
            c.material,
            EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone
        )
        || (c.material == EntropyMaterial::Stone && c.elevation_cm >= 2200)
}

fn first_contact(
    side: u16,
    (x, y): Tile,
    impulse: [i8; 2],
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<(Tile, u16)> {
    let (ox, oy) = (f32::from(x) + 0.5, f32::from(y) + 0.5);
    let [dx, dy] = impulse.map(f32::from);
    let mut first = None::<(f32, Tile)>;
    // A one-cardinal-tile stride with radius 0.20 cannot intersect any
    // in-world cell outside the surrounding 3x3 neighborhood.
    for ty in i32::from(y) - 1..=i32::from(y) + 1 {
        for tx in i32::from(x) - 1..=i32::from(x) + 1 {
            if tx < 0 || ty < 0 || tx >= i32::from(side) || ty >= i32::from(side) {
                continue;
            }
            let tile = (tx as u16, ty as u16);
            // Source occupancy is already authoritative. Allow an actor to
            // escape lava/fire that appeared on its starting cell this tick.
            if tile == (x, y) || !terrain(tile.0, tile.1).map_or(true, blocked) {
                continue;
            }
            let (l, t) = (tx as f32, ty as f32);
            if let Some((toi, _, _)) =
                sweep_circle_aabb_toi(ox, oy, dx, dy, BODY_RADIUS, l, t, l + 1.0, t + 1.0)
            {
                if first.map_or(true, |(prior, other)| {
                    toi.total_cmp(&prior).then(tile.cmp(&other)).is_lt()
                }) {
                    first = Some((toi, tile));
                }
            }
        }
    }
    first.map(|(t, tile)| (tile, (t * 1000.0).round() as u16))
}

fn tangent((x, y): Tile, center: Tile, spin: Spin) -> [i8; 2] {
    let (rx, ry) = (
        i32::from(x) - i32::from(center.0),
        i32::from(y) - i32::from(center.1),
    );
    let flip = if spin == Spin::Clockwise { 1 } else { -1 };
    // +Y is screen-down. For a point east of center, clockwise pushes south.
    let (dx, dy) = (-ry * flip, rx * flip);
    if dx.abs() >= dy.abs() {
        [dx.signum() as i8, 0]
    } else {
        [0, dy.signum() as i8]
    }
}

pub fn plan(
    side: u16,
    center: Tile,
    radius: u8,
    spin: Spin,
    actors: &[GaleActor],
    terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<GalePlan, GaleError> {
    if side == 0 || side > 8192 || center.0 >= side || center.1 >= side {
        return Err(GaleError::Bounds);
    }
    if !(1..=MAX_RADIUS).contains(&radius) {
        return Err(GaleError::Radius);
    }
    let r = i32::from(radius);
    Ok(plan_moves(
        side,
        center,
        checked_actors(side, actors)?,
        |_, d2| d2 > 0 && d2 <= r * r,
        |tile| tangent(tile, center, spin),
        terrain,
    ))
}

/// Optional pulse over actual struck tiles, not a bounding circle. The
/// exact center chooses canonical North (and reports any real blocker).
pub fn plan_scatter(
    side: u16,
    center: Tile,
    struck: &BTreeSet<Tile>,
    actors: &[GaleActor],
    terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<GalePlan, GaleError> {
    if side == 0 || side > 8192 || center.0 >= side || center.1 >= side {
        return Err(GaleError::Bounds);
    }
    if struck.len() > MAX_STRUCK_TILES {
        return Err(GaleError::ObservationLimit);
    }
    if struck.iter().any(|&(x, y)| x >= side || y >= side) {
        return Err(GaleError::InvalidObservation);
    }
    Ok(plan_moves(
        side,
        center,
        checked_actors(side, actors)?,
        |tile, _| struck.contains(&tile),
        |(x, y)| {
            let dx = i32::from(x) - i32::from(center.0);
            let dy = i32::from(y) - i32::from(center.1);
            if dx == 0 && dy == 0 {
                [0, -1]
            } else if dx.abs() >= dy.abs() {
                [dx.signum() as i8, 0]
            } else {
                [0, dy.signum() as i8]
            }
        },
        terrain,
    ))
}

fn checked_actors(side: u16, actors: &[GaleActor]) -> Result<Vec<GaleActor>, GaleError> {
    if actors.len() > MAX_OBSERVATIONS {
        return Err(GaleError::ObservationLimit);
    }
    if actors
        .iter()
        .any(|a| a.id == 0 || a.x >= side || a.y >= side)
    {
        return Err(GaleError::InvalidObservation);
    }
    let mut unique = actors.to_vec();
    unique.sort_unstable_by_key(|a| a.id);
    if unique
        .windows(2)
        .any(|pair| pair[0].id == pair[1].id && pair[0] != pair[1])
    {
        return Err(GaleError::ConflictingIdentity);
    }
    unique.dedup_by_key(|a| a.id);
    Ok(unique)
}

fn plan_moves(
    side: u16,
    center: Tile,
    actors: Vec<GaleActor>,
    eligible: impl Fn(Tile, i32) -> bool,
    impulse_at: impl Fn(Tile) -> [i8; 2],
    terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> GalePlan {
    // Existing occupancy is conservative: no swaps or moving into a tile
    // vacated earlier in the same plan. Preserve unprocessed occupants too.
    let occupied: BTreeSet<_> = actors.iter().map(|a| (a.x, a.y)).collect();
    let mut candidates: Vec<_> = actors
        .into_iter()
        .filter_map(|a| {
            let tile = (a.x, a.y);
            let dx = i32::from(a.x) - i32::from(center.0);
            let dy = i32::from(a.y) - i32::from(center.1);
            let d2 = dx * dx + dy * dy;
            eligible(tile, d2).then_some((d2, a))
        })
        .collect();
    candidates.sort_unstable_by_key(|(d2, a)| (*d2, a.id));
    let mut p = GalePlan {
        truncated: candidates.len() > MAX_PROCESSED,
        ..Default::default()
    };
    candidates.truncate(MAX_PROCESSED);
    // Lowest stable ID gets the destination reservation if two paths meet.
    candidates.sort_unstable_by_key(|(_, a)| a.id);
    let mut reserved = BTreeSet::new();
    for (_, actor) in candidates {
        let from = (actor.x, actor.y);
        let impulse = impulse_at(from);
        let reject = |reason, tile, toi_permille| BlockedContact {
            id: actor.id,
            from,
            tile,
            reason,
            toi_permille,
        };
        let to = actor
            .x
            .checked_add_signed(i16::from(impulse[0]))
            .zip(actor.y.checked_add_signed(i16::from(impulse[1])))
            .filter(|&(x, y)| x < side && y < side);
        let Some(to) = to else {
            p.contacts.push(reject(ContactReason::Bounds, None, None));
            continue;
        };
        if let Some((tile, toi)) = first_contact(side, from, impulse, &terrain) {
            p.contacts
                .push(reject(ContactReason::Terrain, Some(tile), Some(toi)));
        } else if !terrain(to.0, to.1).is_some_and(|c| actor.kind.suitable(c)) {
            p.contacts
                .push(reject(ContactReason::Habitat, Some(to), None));
        } else if occupied.contains(&to) {
            p.contacts
                .push(reject(ContactReason::Occupied, Some(to), None));
        } else if !reserved.insert(to) {
            p.contacts
                .push(reject(ContactReason::Reserved, Some(to), None));
        } else {
            p.moves.push(MoveIntent {
                id: actor.id,
                from,
                to,
                impulse,
            });
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
    fn land() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 160,
            ..Default::default()
        }
    }
    fn actor(id: u64, x: u16, y: u16) -> GaleActor {
        GaleActor {
            id,
            x,
            y,
            kind: Kind::VerdantStag,
        }
    }
    #[test]
    fn scatter_moves_only_actual_struck_and_keeps_unstruck_occupants() {
        let terrain = |x, y| {
            Some(if (x, y) == (16, 15) {
                EntropyCell {
                    material: EntropyMaterial::Bedrock,
                    ..land()
                }
            } else {
                land()
            })
        };
        let struck = BTreeSet::from([(16, 16), (18, 16), (14, 16), (16, 20)]);
        let actors = [
            actor(5, 16, 20),
            actor(9, 17, 16),
            actor(1, 16, 16),
            actor(3, 18, 16),
            actor(2, 14, 16),
            actor(7, 19, 16),
        ];
        let got = plan_scatter(32, (16, 16), &struck, &actors, terrain).unwrap();
        let mut reversed = actors;
        reversed.reverse();
        assert_eq!(
            got,
            plan_scatter(32, (16, 16), &struck, &reversed, terrain).unwrap()
        );
        assert_eq!(
            got.moves.iter().map(|m| (m.id, m.to)).collect::<Vec<_>>(),
            vec![(2, (13, 16)), (5, (16, 21))]
        );
        assert_eq!(
            got.contacts
                .iter()
                .map(|c| (c.id, c.reason))
                .collect::<Vec<_>>(),
            vec![(1, ContactReason::Terrain), (3, ContactReason::Occupied)]
        );
        assert!(got.contacts[0].toi_permille.is_some());
    }

    #[test]
    fn scatter_bounded_admission_and_center_north() {
        let actors: Vec<_> = (1..=30).map(|id| actor(id, 16, 16)).collect();
        let struck = BTreeSet::from([(16, 16)]);
        let got = plan_scatter(32, (16, 16), &struck, &actors, |_, _| Some(land())).unwrap();
        assert!(got.truncated);
        assert_eq!(got.moves.len() + got.contacts.len(), MAX_PROCESSED);
        assert_eq!(got.moves[0].id, 1);
        assert_eq!(got.moves[0].to, (16, 15));
        assert!(got
            .contacts
            .iter()
            .all(|c| c.reason == ContactReason::Reserved));
    }

    fn fixture() -> EntropyWorld {
        let mut map = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for y in 0..32 {
            for x in 0..32 {
                map.set_cell(x, y, land()).unwrap();
            }
        }
        map
    }

    #[test]
    fn real_signed_impulses_flip_with_spin_and_real_barrier_sweeps_only_one_leg() {
        let mut map = fixture();
        let specimen = [actor(20, 16, 12)];
        let read = |x, y| map.get_cell(i32::from(x), i32::from(y));
        let c = plan(32, (12, 12), 5, Spin::Clockwise, &specimen, read).unwrap();
        let w = plan(32, (12, 12), 5, Spin::CounterClockwise, &specimen, read).unwrap();
        assert_eq!(
            c.moves,
            [MoveIntent {
                id: 20,
                from: (16, 12),
                to: (16, 13),
                impulse: [0, 1]
            }]
        );
        assert_eq!(
            w.moves,
            [MoveIntent {
                id: 20,
                from: (16, 12),
                to: (16, 11),
                impulse: [0, -1]
            }]
        );
        let mut barrier = land();
        barrier.material = EntropyMaterial::FirebreakStone;
        map.set_cell(16, 13, barrier).unwrap();
        let read = |x, y| map.get_cell(i32::from(x), i32::from(y));
        let blocked = plan(32, (12, 12), 5, Spin::Clockwise, &specimen, read).unwrap();
        assert!(blocked.moves.is_empty());
        assert_eq!(
            blocked.contacts,
            [BlockedContact {
                id: 20,
                from: (16, 12),
                tile: Some((16, 13)),
                reason: ContactReason::Terrain,
                toi_permille: Some(300)
            }]
        );
        assert_eq!(
            plan(32, (12, 12), 5, Spin::CounterClockwise, &specimen, read).unwrap(),
            w
        );
        assert_eq!(map.get_cell(16, 13).unwrap(), barrier);
    }

    #[test]
    fn order_is_stable_deduplicated_and_never_overwrites_occupancy() {
        let z = actor(8, 16, 12);
        let a = actor(1, 16, 12);
        let others = [z, a, z];
        let args = |actors: &[GaleActor]| {
            plan(
                32,
                (12, 12),
                5,
                Spin::Clockwise,
                actors,
                |_, _| Some(land()),
            )
            .unwrap()
        };
        let p = args(&others);
        assert_eq!(p, args(&[a, z]));
        assert_eq!(p.moves.iter().map(|a| a.id).collect::<Vec<_>>(), [1]);
        assert_eq!(
            (p.contacts[0].id, p.contacts[0].reason),
            (8, ContactReason::Reserved)
        );
        let p = args(&[a, z, actor(9, 16, 13)]);
        assert!(p
            .contacts
            .iter()
            .any(|h| h.id == 1 && h.reason == ContactReason::Occupied));
        assert_eq!(
            plan(
                32,
                (12, 12),
                5,
                Spin::Clockwise,
                &[a, actor(1, 17, 12)],
                |_, _| Some(land())
            ),
            Err(GaleError::ConflictingIdentity)
        );
    }

    #[test]
    fn habitat_radius_edge_and_actor_budgets_are_enforced() {
        let water_actor = GaleActor {
            id: 1,
            x: 16,
            y: 12,
            kind: Kind::AbyssShoal,
        };
        let dry = |_, _| Some(land());
        let plan_dry = plan(32, (12, 12), 5, Spin::Clockwise, &[water_actor], dry).unwrap();
        assert_eq!(plan_dry.contacts[0].reason, ContactReason::Habitat);
        let plan_wet = plan(32, (12, 12), 5, Spin::Clockwise, &[water_actor], |x, y| {
            let mut t = land();
            if (x, y) == (16, 13) {
                t.water_mu = 420;
            }
            Some(t)
        })
        .unwrap();
        assert_eq!(plan_wet.moves[0].to, (16, 13));
        let out = plan(
            32,
            (12, 0),
            3,
            Spin::CounterClockwise,
            &[actor(2, 13, 0)],
            dry,
        )
        .unwrap();
        assert_eq!(
            (out.contacts[0].reason, out.contacts[0].tile),
            (ContactReason::Bounds, None)
        );
        let crowd: Vec<_> = (1..=50).map(|id| actor(id, 16, 12)).collect();
        let p = plan(32, (12, 12), 5, Spin::Clockwise, &crowd, dry).unwrap();
        assert!(p.truncated);
        assert_eq!(p.moves.len() + p.contacts.len(), MAX_PROCESSED);
        assert_eq!(p.moves[0].id, 1);
        assert_eq!(
            plan(32, (12, 12), MAX_RADIUS + 1, Spin::Clockwise, &[], dry),
            Err(GaleError::Radius)
        );
        assert_eq!(
            plan(
                32,
                (12, 12),
                5,
                Spin::Clockwise,
                &[actor(1, 12, 12), actor(2, 31, 31)],
                dry
            ),
            Ok(GalePlan::default())
        );
    }
}
