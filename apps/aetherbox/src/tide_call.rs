//! Tide Call only moves water already on the ENTROPY plane. Unlike
//! Guiding Stream, it does not spawn water in its trail.
use crate::powers::{Direction, Intensity};
use eidolith::entropy::{EntropyCell, EntropyMaterial};

pub type Tile = (u16, u16);
pub const MAX_HALF_WIDTH: u8 = 3;
pub const MAX_REACH: u8 = 6;
pub const MAX_EDITS: usize = (MAX_HALF_WIDTH as usize * 2 + 1) * (MAX_REACH as usize + 1);
const MAX_RECEIVER_WATER: u32 = 32_000;
const MAX_UPHILL_CM: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TideSpec {
    pub x: u16,
    pub y: u16,
    pub direction: Direction,
    pub half_width: u8,
    /// Count of adjacent edges ahead of the initial brush cross-section.
    pub reach: u8,
    pub intensity: Intensity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TideReceipt {
    /// Gross one-edge flow from snapshot donors (not net at each cell).
    pub moved_mu: u32,
    pub changed_tiles: u16,
    /// Includes world edges, hard barriers, excessive climbs, and hazardous tiles.
    pub blocked_lanes: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TidePlan {
    pub edits: Vec<(Tile, EntropyCell)>,
    pub receipt: TideReceipt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TideError {
    Bounds,
    Brush,
    MissingCell,
    Arithmetic,
}

impl std::fmt::Display for TideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tide Call: {self:?}")
    }
}
impl std::error::Error for TideError {}

/// Validate and plan against a single immutable world snapshot. Donors may
/// send at most the water they originally had, so new water cannot move again
/// in this same cast. A blocked edge terminates that lane rather than treating
/// wet cells behind a wall as a second cast. Caller owns applying all edits.
pub fn plan(
    spec: TideSpec,
    side: u16,
    read: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<TidePlan, TideError> {
    if !crate::checkpoint_sections::supports_stage_side(side) || spec.x >= side || spec.y >= side {
        return Err(TideError::Bounds);
    }
    if spec.half_width > MAX_HALF_WIDTH || !(1..=MAX_REACH).contains(&spec.reach) {
        return Err(TideError::Brush);
    }
    let (dx, dy) = match spec.direction {
        Direction::North => (0, -1),
        Direction::East => (1, 0),
        Direction::South => (0, 1),
        Direction::West => (-1, 0),
    };
    let tile = |offset: i32, index: i32| -> Option<Tile> {
        let x = i32::from(spec.x) + dx * index - dy * offset;
        let y = i32::from(spec.y) + dy * index + dx * offset;
        let n = i32::from(side);
        if (0..n).contains(&x) && (0..n).contains(&y) {
            Some((x as u16, y as u16))
        } else {
            None
        }
    };
    let per_edge = match spec.intensity {
        Intensity::Gentle => 120,
        Intensity::Steady => 240,
        Intensity::Grand => 360,
    };

    let mut plan = TidePlan {
        edits: Vec::with_capacity(MAX_EDITS),
        receipt: TideReceipt::default(),
    };
    let width = i32::from(spec.half_width);
    let mut before_sum = 0;
    let mut after_sum = 0;
    for offset in -width..=width {
        let Some(first) = tile(offset, 0) else {
            plan.receipt.blocked_lanes += 1;
            continue;
        };
        let first_cell = read(first.0, first.1).ok_or(TideError::MissingCell)?;
        if !passable(first_cell) {
            plan.receipt.blocked_lanes += 1;
            continue;
        }
        // One compact strip of distinct cells enables exact incoming/outgoing
        // accounting with no map allocations or source-order feedback.
        let mut lane = Vec::with_capacity(usize::from(spec.reach) + 1);
        lane.push((first, first_cell, 0_i32));
        for index in 1..=i32::from(spec.reach) {
            let Some(next) = tile(offset, index) else {
                plan.receipt.blocked_lanes += 1;
                break;
            };
            let receiving = read(next.0, next.1).ok_or(TideError::MissingCell)?;
            let (_, sending, ref mut delta) = *lane.last_mut().expect("strip begins with anchor");
            if !passable(receiving)
                || receiving.elevation_cm > sending.elevation_cm.saturating_add(MAX_UPHILL_CM)
            {
                plan.receipt.blocked_lanes += 1;
                break;
            }
            let amount = sending
                .water_mu
                .min(MAX_RECEIVER_WATER.saturating_sub(receiving.water_mu))
                .min(per_edge);
            *delta -= amount as i32;
            lane.push((next, receiving, amount as i32));
            plan.receipt.moved_mu += amount;
        }
        for (position, mut cell, delta) in lane {
            before_sum += u64::from(cell.water_mu);
            cell.water_mu = cell
                .water_mu
                .checked_add_signed(delta)
                .ok_or(TideError::Arithmetic)?;
            after_sum += u64::from(cell.water_mu);
            if delta != 0 {
                cell.pressure_head = cell
                    .elevation_cm
                    .saturating_mul(10)
                    .saturating_add(cell.water_mu.min(i32::MAX as u32) as i32);
                plan.edits.push((position, cell));
            }
        }
    }
    if before_sum != after_sum {
        return Err(TideError::Arithmetic);
    }
    plan.receipt.changed_tiles = plan.edits.len() as u16;
    Ok(plan)
}

fn passable(c: EntropyCell) -> bool {
    c.material.is_solid()
        && c.ice_mu == 0
        && c.lava_mu == 0
        && !c.burning
        && !(c.water_mu == 0
            && (c.is_pillar
                || matches!(
                    c.material,
                    EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone
                )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};

    fn world() -> EntropyWorld {
        let mut w = EntropyWorld::new(
            16,
            16,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            0,
        )
        .unwrap();
        for y in 0..16 {
            for x in 0..16 {
                w.set_cell(x, y, ground(100, 0)).unwrap();
            }
        }
        w
    }
    fn ground(elevation_cm: i32, water_mu: u32) -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm,
            water_mu,
            pressure_head: elevation_cm * 10 + water_mu as i32,
            ..EntropyCell::default()
        }
    }
    fn test_plan(w: &EntropyWorld, direction: Direction, half_width: u8) -> TidePlan {
        plan(
            TideSpec {
                x: 3,
                y: 5,
                direction,
                half_width,
                reach: 6,
                intensity: Intensity::Steady,
            },
            16,
            |x, y| w.get_cell(i32::from(x), i32::from(y)),
        )
        .unwrap()
    }

    #[test]
    fn closed_water_budget_and_no_same_cast_chain_or_wall_bypass() {
        let mut w = world();
        w.set_cell(3, 5, ground(100, 500)).unwrap();
        w.set_cell(4, 5, ground(105, 200)).unwrap();
        w.set_cell(5, 5, ground(300, 0)).unwrap();
        w.set_cell(6, 5, ground(5, 240)).unwrap();
        w.set_cell(3, 6, ground(100, 400)).unwrap();
        let first = test_plan(&w, Direction::East, 1);
        assert_eq!(test_plan(&w, Direction::East, 1), first);
        assert_eq!(
            first.receipt,
            TideReceipt {
                moved_mu: 480,
                changed_tiles: 4,
                blocked_lanes: 1
            }
        );
        let untouched = w.get_cell(6, 5);
        let original = w.total_h2o_mu();
        assert!(!first
            .edits
            .iter()
            .any(|(t, _)| *t == (5, 5) || *t == (6, 5) || *t == (5, 6)));
        for ((x, y), c) in first.edits {
            w.set_cell(i32::from(x), i32::from(y), c).unwrap();
        }
        assert_eq!(w.total_h2o_mu(), original);
        assert_eq!(w.get_cell(4, 5), Some(ground(105, 440)));
        assert_eq!(w.get_cell(4, 6), Some(ground(100, 240)));
        assert_eq!(w.get_cell(5, 6), Some(ground(100, 0)));
        assert_eq!(w.get_cell(6, 5), untouched);
    }

    #[test]
    fn saturated_receiver_and_native_ice_lava_exclusions() {
        let mut w = world();
        w.set_cell(3, 5, ground(150, 110)).unwrap();
        w.set_cell(4, 5, ground(150, 31_980)).unwrap();
        w.set_cell(
            5,
            5,
            EntropyCell {
                ice_mu: 1,
                ..ground(140, 0)
            },
        )
        .unwrap();
        w.set_cell(
            3,
            4,
            EntropyCell {
                lava_mu: 2,
                ..ground(140, 400)
            },
        )
        .unwrap();
        let r = test_plan(&w, Direction::East, 1);
        assert_eq!(
            r.receipt,
            TideReceipt {
                moved_mu: 20,
                changed_tiles: 2,
                blocked_lanes: 2
            }
        );
        assert_eq!(r.edits[0], ((3, 5), ground(150, 90)));
        assert_eq!(r.edits[1], ((4, 5), ground(150, 32_000)));
    }

    #[test]
    fn invalid_brush_or_incomplete_snapshot_produces_no_plan() {
        let original = TideSpec {
            x: 2,
            y: 2,
            direction: Direction::South,
            half_width: 1,
            reach: 2,
            intensity: Intensity::Grand,
        };
        for invalid in [
            TideSpec {
                half_width: MAX_HALF_WIDTH + 1,
                ..original
            },
            TideSpec {
                reach: 0,
                ..original
            },
            TideSpec {
                reach: MAX_REACH + 1,
                ..original
            },
        ] {
            assert_eq!(
                plan(invalid, 16, |_, _| panic!("read after invalid brush")),
                Err(TideError::Brush)
            );
        }
        assert_eq!(
            plan(original, 16, |x, y| (x != 2 || y != 4)
                .then_some(ground(0, 50))),
            Err(TideError::MissingCell)
        );
        assert_eq!(
            plan(TideSpec { x: 16, ..original }, 16, |_, _| panic!(
                "read after invalid anchor"
            )),
            Err(TideError::Bounds)
        );
    }

    #[test]
    fn cardinal_transforms_and_world_edge_keep_the_same_aperture_rules() {
        for (dir, (dx, dy)) in [
            (Direction::North, (0_i32, -1_i32)),
            (Direction::East, (1, 0)),
            (Direction::South, (0, 1)),
            (Direction::West, (-1, 0)),
        ] {
            let along = |i: i32| ((7 + i * dx) as u16, (7 + i * dy) as u16);
            let r = plan(
                TideSpec {
                    x: 7,
                    y: 7,
                    direction: dir,
                    half_width: 0,
                    reach: 3,
                    intensity: Intensity::Gentle,
                },
                16,
                |x, y| {
                    Some(if (x, y) == along(0) || (x, y) == along(3) {
                        ground(100, 130)
                    } else if (x, y) == along(2) {
                        EntropyCell {
                            material: EntropyMaterial::Bedrock,
                            ..ground(100, 0)
                        }
                    } else {
                        ground(100, 0)
                    })
                },
            )
            .unwrap();
            assert_eq!(
                r.receipt,
                TideReceipt {
                    moved_mu: 120,
                    changed_tiles: 2,
                    blocked_lanes: 1
                }
            );
            assert_eq!(
                r.edits,
                [(along(0), ground(100, 10)), (along(1), ground(100, 120))]
            );
        }
        assert_eq!(
            plan(
                TideSpec {
                    x: 0,
                    y: 0,
                    direction: Direction::North,
                    half_width: 0,
                    reach: 2,
                    intensity: Intensity::Gentle
                },
                16,
                |_, _| Some(ground(0, 120)),
            )
            .unwrap()
            .receipt,
            TideReceipt {
                moved_mu: 0,
                changed_tiles: 0,
                blocked_lanes: 1
            }
        );
    }
    #[test]
    fn tide_256_moves_actual_far_edge_water_without_wrap_or_creation() {
        let mut w = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            256,
        )
        .unwrap();
        w.set_cell(254, 255, ground(115, 300)).unwrap();
        w.set_cell(255, 255, ground(105, 0)).unwrap();
        let original = w.total_h2o_mu();
        let proof = plan(
            TideSpec {
                x: 254,
                y: 255,
                direction: Direction::East,
                half_width: 0,
                reach: 6,
                intensity: Intensity::Steady,
            },
            256,
            |x, y| w.get_cell(i32::from(x), i32::from(y)),
        )
        .unwrap();
        assert_eq!(
            proof.receipt,
            TideReceipt {
                moved_mu: 240,
                changed_tiles: 2,
                blocked_lanes: 1
            }
        );
        for ((x, y), cell) in proof.edits {
            assert_eq!(y, 255);
            assert!(x >= 254);
            w.set_cell(i32::from(x), i32::from(y), cell).unwrap();
        }
        assert_eq!(w.total_h2o_mu(), original);
        assert_eq!(w.get_cell(255, 255).unwrap().water_mu, 240);
    }
}
