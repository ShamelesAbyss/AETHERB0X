//! A small AETHERB0X canopy-regrowth seam using native CHROMA and ENTROPY.
//! This is not a second world, an all-biome simulator, or live Gray–Scott.
use eidolith::entropy::{EntropyCell, EntropyError, EntropyMaterial, EntropyWorld};
use eidolith_prometheus::chroma::GrayScottField;
use std::collections::BTreeMap;

const SIDE: usize = 32;
const SCAN_CAP: usize = 2048;
const MOVE_CAP: usize = 64;
const STAGE7_GROWTH_GATE: u16 = 250;
const MIN_RECEIVER_MOISTURE: u16 = 185;
const ESTABLISHED_VEGETATION: u16 = 18;
const DIRECTIONS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

type Coord = (i32, i32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BiomeCreep {
    substrate: [u8; SIDE * SIDE],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreepReport {
    /// Number of eligible recipient cells that crossed ENTROPY's growth gate.
    /// This is not a count of trees or proof the next native step grew them.
    pub colonized: u16,
    pub moisture_moved: u32,
}

impl BiomeCreep {
    /// Bake once, then discard all float scratch state. On a pinned machine
    /// seed→bytes is repeatable. Treat those bytes as an external checkpoint
    /// dependency if bit-exact cross-architecture replay ever becomes required.
    pub fn new(seed: u64) -> Self {
        let baked =
            GrayScottField::simulate(SIDE, SIDE, 0.036, 0.062, 136, seed ^ 0x4142_5843_5245_4550);
        Self {
            substrate: std::array::from_fn(|i| (baked.v[i].clamp(0.0, 0.5) * 510.0).round() as u8),
        }
    }

    /// Capture the quantized native bake rather than rerunning floating-point
    /// authoring during a future cross-platform checkpoint restore.
    pub fn checkpoint_substrate(&self) -> &[u8; SIDE * SIDE] {
        &self.substrate
    }

    /// Every byte is already quantized. Format version and seed binding are
    /// the enclosing trusted checkpoint producer's responsibility.
    pub fn decode_substrate(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            substrate: bytes.try_into().ok()?,
        })
    }

    pub fn substrate_hash(&self) -> u64 {
        self.substrate.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
    }

    fn suitability(&self, (x, y): Coord) -> u8 {
        self.substrate
            [y.rem_euclid(SIDE as i32) as usize * SIDE + x.rem_euclid(SIDE as i32) as usize]
    }

    /// Schedule immediately before the native ENTROPY step. Movement is soil
    /// moisture, not surface water: debits and grants balance exactly. Stage 7
    /// can then grow actual vegetation; independent native Stage 8 handles
    /// dispersal/competition for the channel-2 canopy influence.
    pub fn step(&self, surface: &mut EntropyWorld) -> Result<CreepReport, EntropyError> {
        let (w, h) = surface.dimensions();
        let tick = surface.tick();
        if w <= 0 || h <= 0 || tick % 4 != 0 {
            return Ok(CreepReport::default());
        }
        let count = usize::try_from(i64::from(w) * i64::from(h))
            .ok()
            .unwrap_or(0);
        if count == 0 {
            return Ok(CreepReport::default());
        }
        let start = (tick.wrapping_mul(263) % count as u64) as usize;
        let mut donors = BTreeMap::<Coord, u16>::new();
        let mut grants = Vec::with_capacity(MOVE_CAP);

        let read = |p: Coord| surface.get_cell(p.0, p.1);
        for n in 0..count.min(SCAN_CAP) {
            let i = (start + n) % count;
            let target = ((i % w as usize) as i32, (i / w as usize) as i32);
            let Some(cell) = read(target).filter(|&c| receptive(c)) else {
                continue;
            };
            let substrate = u16::from(self.suitability(target));
            let max_delivery = 36 + substrate / 5;
            let min_delivery = STAGE7_GROWTH_GATE - cell.soil_moisture_mu;
            let rotation =
                ((u64::from(target.0 as u32) ^ u64::from(target.1 as u32) ^ tick) & 3) as usize;
            let choice = DIRECTIONS
                .iter()
                .cycle()
                .skip(rotation)
                .take(4)
                .find_map(|&(dx, dy)| {
                    let p = (target.0 + dx, target.1 + dy);
                    let c = read(p)?;
                    if !safe(c) || c.vegetation_mu < ESTABLISHED_VEGETATION {
                        return None;
                    }
                    let after_reserving = c
                        .soil_moisture_mu
                        .saturating_sub(*donors.get(&p).unwrap_or(&0));
                    let available = after_reserving.saturating_sub(STAGE7_GROWTH_GATE);
                    let moved = available.min(max_delivery);
                    (moved >= min_delivery).then_some((p, moved))
                });
            let Some((source, moved)) = choice else {
                continue;
            };
            *donors.entry(source).or_default() += moved;
            grants.push((target, moved, 100 + substrate / 2));
            if grants.len() == MOVE_CAP {
                break;
            }
        }

        // Sources and destinations cannot alias: donors must have excess
        // moisture, receivers started below the growth gate. A new edge
        // therefore cannot become its own growth source in this same pass.
        let mut report = CreepReport::default();
        for ((x, y), debit) in donors {
            let mut cell = surface.get_cell(x, y).ok_or(EntropyError::OutOfBounds)?;
            cell.soil_moisture_mu -= debit;
            surface.set_cell(x, y, cell)?;
        }
        for ((x, y), moved, influence) in grants {
            let mut cell = surface.get_cell(x, y).ok_or(EntropyError::OutOfBounds)?;
            cell.soil_moisture_mu += moved;
            surface.set_cell(x, y, cell)?;
            surface.inject_field(x, y, 2, influence)?;
            report.colonized += 1;
            report.moisture_moved += u32::from(moved);
        }
        Ok(report)
    }
}

fn safe(c: EntropyCell) -> bool {
    matches!(c.material, EntropyMaterial::Soil | EntropyMaterial::Timber)
        && !c.burning
        && c.water_mu == 0
        && c.lava_mu == 0
        && c.ice_mu == 0
        && (-19..=420).contains(&c.temp_d10)
        && c.influence_fields[3] <= 200
}

fn receptive(c: EntropyCell) -> bool {
    safe(c)
        && c.vegetation_mu < ESTABLISHED_VEGETATION
        && (MIN_RECEIVER_MOISTURE..STAGE7_GROWTH_GATE).contains(&c.soil_moisture_mu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry};

    fn corridor() -> EntropyWorld {
        let mut s = EntropyWorld::new(
            12,
            4,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            32,
        )
        .unwrap();
        for x in 1..=9 {
            s.set_cell(
                x,
                2,
                EntropyCell {
                    material: EntropyMaterial::Soil,
                    soil_moisture_mu: if x == 1 { 720 } else { 246 },
                    vegetation_mu: if x == 1 { 150 } else { 0 },
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        }
        s
    }

    fn moisture(s: &EntropyWorld) -> u32 {
        (1..=9)
            .map(|x| u32::from(s.get_cell(x, 2).unwrap().soil_moisture_mu))
            .sum()
    }

    #[test]
    fn quantized_checkpoint_keeps_the_actual_canopy_pass_without_rebaking() {
        let controls = BiomeCreep::new(902);
        let bytes = controls.checkpoint_substrate();
        let restored = BiomeCreep::decode_substrate(bytes).unwrap();
        assert_eq!(controls.substrate_hash(), restored.substrate_hash());
        assert!(BiomeCreep::decode_substrate(&bytes[..1000]).is_none());
        let mut warm = corridor();
        let mut cold = corridor();
        assert_eq!(
            controls.step(&mut warm).unwrap(),
            restored.step(&mut cold).unwrap()
        );
        assert_eq!(warm.encode_ent1().unwrap(), cold.encode_ent1().unwrap());
    }

    #[test]
    fn gaps_in_dry_and_burning_ground_cannot_be_crossed_or_replaced() {
        let mut w = corridor();
        for (x, dry, burning) in [(2, true, false), (4, false, true)] {
            let mut c = w.get_cell(x, 2).unwrap();
            c.soil_moisture_mu = if dry { 90 } else { 248 };
            c.burning = burning;
            w.set_cell(x, 2, c).unwrap();
        }
        let total = moisture(&w);
        let before = w.encode_ent1().unwrap();
        assert_eq!(
            BiomeCreep::new(10).step(&mut w).unwrap(),
            CreepReport::default()
        );
        assert_eq!(before, w.encode_ent1().unwrap());
        assert_eq!(total, moisture(&w));
        // Independently give the burning break an eligible donor, so that
        // its rejection isn't explained by the separate drought break.
        let mut c = w.get_cell(3, 2).unwrap();
        c.vegetation_mu = 120;
        c.soil_moisture_mu = 500;
        w.set_cell(3, 2, c).unwrap();
        let compare = w.get_cell(4, 2).unwrap();
        BiomeCreep::new(10).step(&mut w).unwrap();
        assert_eq!(compare, w.get_cell(4, 2).unwrap());
    }

    #[test]
    fn live_corridor_advances_only_after_native_growth_and_replays() {
        let creep = BiomeCreep::new(88);
        assert_eq!(creep.substrate_hash(), BiomeCreep::new(88).substrate_hash());
        assert_ne!(creep.substrate_hash(), BiomeCreep::new(89).substrate_hash());
        let mut w = corridor();
        let baseline = w.encode_ent1().unwrap();
        let mut baseline_world = EntropyWorld::decode_ent1(&baseline).unwrap();
        let before = moisture(&w);
        let first = creep.step(&mut w).unwrap();
        assert_eq!(first.colonized, 1);
        assert_eq!(moisture(&w), before);
        assert!(w.get_cell(2, 2).unwrap().influence_fields[2] > 0);
        assert_eq!(w.get_cell(2, 2).unwrap().vegetation_mu, 0);
        assert_eq!(w.get_cell(3, 2).unwrap().soil_moisture_mu, 246);
        for _ in 0..9 {
            w.step_tick(None).unwrap();
            baseline_world.step_tick(None).unwrap();
            let total = moisture(&w);
            creep.step(&mut w).unwrap();
            assert_eq!(moisture(&w), total);
        }
        let checkpoint = w.encode_ent1().unwrap();
        let mut reopened = EntropyWorld::decode_ent1(&checkpoint).unwrap();
        for _ in 0..24 {
            w.step_tick(None).unwrap();
            reopened.step_tick(None).unwrap();
            baseline_world.step_tick(None).unwrap();
            assert_eq!(creep.step(&mut w), creep.step(&mut reopened));
            assert_eq!(w.encode_ent1().unwrap(), reopened.encode_ent1().unwrap());
        }
        assert!(w.get_cell(4, 2).unwrap().vegetation_mu >= ESTABLISHED_VEGETATION);
        assert_eq!(baseline_world.get_cell(4, 2).unwrap().vegetation_mu, 0);
    }
}
