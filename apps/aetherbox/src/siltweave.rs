//! Siltweave: an opt-in, one-shot shoreline power. It settles existing native
//! suspended sediment onto neighboring exposed banks; it does not raise land,
//! change water depth, or create a persistent actor or second material plane.
use crate::{powers::Intensity, World};
use eidolith::entropy::{EntropyCell, EntropyMaterial, EntropyWorld};
use std::{collections::BTreeMap, fmt};

type Tile = (u16, u16);
pub const MAX_RADIUS: u8 = 3;
pub const MAX_TILES: usize = 81;
const MAX_DONORS: usize = 29; // Radius-three lattice disk.
const MAX_WATER: u32 = 300;
const MAX_BANK_RISE_CM: i64 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiltweaveSpec {
    pub x: u16,
    pub y: u16,
    pub radius: u8,
    pub intensity: Intensity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SiltweaveReceipt {
    pub settled_mu: u32,
    pub source_tiles: u16,
    pub bank_tiles: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SiltweavePlan {
    pub edits: Vec<(Tile, EntropyCell)>,
    pub receipt: SiltweaveReceipt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiltweaveError {
    Bounds,
    Brush,
    MissingCell,
    NoTransfer,
    Surface,
}

impl fmt::Display for SiltweaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Siltweave: {self:?}")
    }
}
impl std::error::Error for SiltweaveError {}

pub fn plan(
    spec: SiltweaveSpec,
    side: u16,
    cell: impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Result<SiltweavePlan, SiltweaveError> {
    use SiltweaveError::*;
    if !crate::checkpoint_sections::supports_stage_side(side) || spec.x >= side || spec.y >= side {
        return Err(Bounds);
    }
    if spec.radius > MAX_RADIUS {
        return Err(Brush);
    }
    let r = i32::from(spec.radius);
    let s = i32::from(side);
    let tile = |x: i32, y: i32| {
        ((0..s).contains(&x) && (0..s).contains(&y)).then_some((x as u16, y as u16))
    };
    let per_donor = match spec.intensity {
        Intensity::Gentle => 24,
        Intensity::Steady => 48,
        Intensity::Grand => 96,
    };
    let mut original = BTreeMap::new();
    for dy in -(r + 1)..=r + 1 {
        for dx in -(r + 1)..=r + 1 {
            if let Some((x, y)) = tile(i32::from(spec.x) + dx, i32::from(spec.y) + dy) {
                original.insert((x, y), cell(x, y).ok_or(MissingCell)?);
            }
        }
    }
    debug_assert!(original.len() <= MAX_TILES);
    let mut incoming = BTreeMap::<Tile, u32>::new();
    let mut outgoing = Vec::with_capacity(MAX_DONORS);
    let mut receipt = SiltweaveReceipt::default();
    for (&(x, y), donor) in &original {
        let dx = i32::from(x) - i32::from(spec.x);
        let dy = i32::from(y) - i32::from(spec.y);
        if dx * dx + dy * dy > r * r
            || !matches!(
                donor.material,
                EntropyMaterial::Soil | EntropyMaterial::Sand | EntropyMaterial::Rubble
            )
            || !(1..=MAX_WATER).contains(&donor.water_mu)
            || donor.ice_mu != 0
            || donor.lava_mu != 0
            || donor.burning
            || donor.sediment_suspended_mu == 0
        {
            continue;
        }

        // Stable bank tie-break: least height rise, then lexicographic tile.
        // Receiver capacity includes all earlier reservations in this cast.
        let candidate = [(0, -1), (-1, 0), (1, 0), (0, 1)]
            .into_iter()
            .filter_map(|(dx, dy)| {
                let target = tile(i32::from(x) + dx, i32::from(y) + dy)?;
                let bank = original.get(&target)?;
                let rise = i64::from(bank.elevation_cm) - i64::from(donor.elevation_cm);
                let room = u32::MAX
                    - bank.deposited_sediment_mu
                    - incoming.get(&target).copied().unwrap_or(0);
                (matches!(bank.material, EntropyMaterial::Soil | EntropyMaterial::Sand)
                    && (0..=MAX_BANK_RISE_CM).contains(&rise)
                    && bank.water_mu == 0
                    && bank.ice_mu == 0
                    && bank.lava_mu == 0
                    && !bank.burning
                    && room > 0)
                    .then_some((rise, target, room))
            })
            .min();
        if let Some((_, target, room)) = candidate {
            let moved = donor.sediment_suspended_mu.min(per_donor).min(room);
            *incoming.entry(target).or_default() += moved;
            outgoing.push(((x, y), moved));
            receipt.settled_mu += moved;
        }
    }
    if outgoing.is_empty() {
        return Err(NoTransfer);
    }
    debug_assert!(outgoing.len() <= MAX_DONORS);
    receipt.source_tiles = outgoing.len() as u16;
    receipt.bank_tiles = incoming.len() as u16;
    let mut edits = Vec::with_capacity(outgoing.len() + incoming.len());
    for (tile, amount) in outgoing {
        let mut donor = original[&tile];
        donor.sediment_suspended_mu -= amount;
        edits.push((tile, donor));
    }
    for (tile, amount) in incoming {
        let mut bank = original[&tile];
        bank.deposited_sediment_mu += amount;
        edits.push((tile, bank));
    }
    edits.sort_unstable_by_key(|&(tile, _)| tile);
    Ok(SiltweavePlan { edits, receipt })
}

impl World {
    /// Applies a complete local plan to the live ENTROPY plane. The journal
    /// records successful casts for exact replay; this adds no clock behavior.
    pub(crate) fn cast_siltweave(
        &mut self,
        spec: SiltweaveSpec,
    ) -> Result<SiltweaveReceipt, SiltweaveError> {
        let plan = plan(spec, self.side(), |x, y| self.cell(x, y))?;
        let receipt = apply_native(&mut self.surface, plan)?;
        self.note_sound(spec.x, crate::soundscape::EventKind::SiltSettled);
        Ok(receipt)
    }
}

fn apply_native(
    surface: &mut EntropyWorld,
    plan: SiltweavePlan,
) -> Result<SiltweaveReceipt, SiltweaveError> {
    let (width, height) = surface.dimensions();
    if plan
        .edits
        .iter()
        .any(|&((x, y), _)| i32::from(x) >= width || i32::from(y) >= height)
    {
        return Err(SiltweaveError::Surface);
    }
    // set_cell only rejects out-of-world coordinates (preflight above).
    // Its native ledger subtracts from initial sediment for the donor and
    // adds for the bank with no drain/source events; final accounting is unchanged.
    for ((x, y), cell) in plan.edits {
        surface
            .set_cell(i32::from(x), i32::from(y), cell)
            .map_err(|_| SiltweaveError::Surface)?;
    }
    Ok(plan.receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast() -> SiltweaveSpec {
        SiltweaveSpec {
            x: 8,
            y: 8,
            radius: 1,
            intensity: Intensity::Grand,
        }
    }

    fn soil() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm: 200,
            ..EntropyCell::default()
        }
    }

    #[test]
    fn exact_sediment_conserved_without_moving_water_or_touching_other_fields() {
        let mut scene = BTreeMap::new();
        let don = EntropyCell {
            water_mu: 100,
            sediment_suspended_mu: 200,
            ..soil()
        };
        let bank = EntropyCell {
            deposited_sediment_mu: u32::MAX - 101,
            ..soil()
        };
        for tile in [(7, 8), (8, 7)] {
            scene.insert(tile, don);
        }
        scene.insert((8, 8), bank);
        let read = |x, y| Some(scene.get(&(x, y)).copied().unwrap_or_default());
        let a = plan(cast(), 32, read).unwrap();
        assert_eq!(
            plan(cast(), 32, read),
            Ok(SiltweavePlan {
                edits: a.edits.clone(),
                receipt: a.receipt
            })
        );
        assert_eq!(
            a.receipt,
            SiltweaveReceipt {
                settled_mu: 101,
                source_tiles: 2,
                bank_tiles: 1
            }
        );
        assert_eq!(
            a.edits[0],
            (
                (7, 8),
                EntropyCell {
                    sediment_suspended_mu: 104,
                    ..don
                }
            )
        );
        assert_eq!(
            a.edits[1],
            (
                (8, 7),
                EntropyCell {
                    sediment_suspended_mu: 195,
                    ..don
                }
            )
        );
        assert_eq!(
            a.edits[2],
            (
                (8, 8),
                EntropyCell {
                    deposited_sediment_mu: u32::MAX,
                    ..bank
                }
            )
        );
        assert_eq!(
            a.edits.iter().map(|(_, c)| c.total_sediment()).sum::<u64>(),
            scene.values().map(EntropyCell::total_sediment).sum::<u64>(),
        );
    }

    #[test]
    fn native_plane_and_ledger_stay_exact() {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry};
        let mut native = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            1,
        )
        .unwrap();
        native
            .set_cell(
                8,
                8,
                EntropyCell {
                    water_mu: 100,
                    sediment_suspended_mu: 200,
                    ..soil()
                },
            )
            .unwrap();
        native.set_cell(8, 9, soil()).unwrap();
        let before = (
            native.total_sediment_mu(),
            native.ledger.expected_sediment_mu(),
            native.total_h2o_mu(),
        );
        let p = plan(cast(), 32, |x, y| {
            native.get_cell(i32::from(x), i32::from(y))
        })
        .unwrap();
        assert_eq!(apply_native(&mut native, p).unwrap().settled_mu, 96);
        assert_eq!(native.get_cell(8, 8).unwrap().sediment_suspended_mu, 104);
        assert_eq!(native.get_cell(8, 9).unwrap().deposited_sediment_mu, 96);
        assert_eq!(
            (
                native.total_sediment_mu(),
                native.ledger.expected_sediment_mu(),
                native.total_h2o_mu()
            ),
            before
        );
    }

    #[test]
    fn dead_end_and_dry_world_do_not_create_a_transfer() {
        let mut w = World::new(4507, crate::Preset::BoxWorld, 32).unwrap();
        let before = w.canonical_bytes().unwrap();
        assert_eq!(w.cast_siltweave(cast()), Err(SiltweaveError::NoTransfer));
        assert_eq!(w.canonical_bytes().unwrap(), before);
        let read = |x, y| {
            Some(match (x, y) {
                (8, 8) => EntropyCell {
                    water_mu: 70,
                    sediment_suspended_mu: 180,
                    ..soil()
                },
                (8, 9) => EntropyCell {
                    elevation_cm: 275,
                    ..soil()
                },
                (9, 9) => soil(), // diagonal beyond the obstructed shore
                (9, 8) => EntropyCell {
                    material: EntropyMaterial::FirebreakStone,
                    ..soil()
                },
                (8, 7) => EntropyCell {
                    burning: true,
                    ..soil()
                },
                _ => EntropyCell::default(),
            })
        };
        assert_eq!(plan(cast(), 32, read), Err(SiltweaveError::NoTransfer));
        assert_eq!(
            plan(
                SiltweaveSpec {
                    radius: 4,
                    ..cast()
                },
                32,
                read
            ),
            Err(SiltweaveError::Brush)
        );
    }
}
