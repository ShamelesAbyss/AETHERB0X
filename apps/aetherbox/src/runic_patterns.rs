//! Opt-in mathematical rune stamps. Grid bits are not agents or biology;
//! authoritative terrain eligibility always comes from the live ENTROPY grid.
use eidolith::{
    entropy::{EntropyCell, EntropyError, EntropyMaterial, EntropyWorld},
    nexus::crc32_ieee,
    worldforge::cosmogenesis::descriptor::hash_domain,
};

pub const MAX_SIDE: u8 = 24;
const MAX_ROWS: usize = MAX_SIDE as usize;
const MAX_INFLUENCE_BIRTHS: u16 = 32;
const HEADER: usize = 24;
const MAGIC: &[u8; 4] = b"RUNE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rule {
    /// Conway's finite B3/S23 mathematical neighborhood.
    Life = 1,
    /// XOR of the four cardinals, excluding the center and with no wrap.
    Parity = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    Blinker,
    Block,
    Cross,
    Scatter { seed: u64, density_permille: u16 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PatternReport {
    pub generation: u64,
    pub born: u16,
    pub survived: u16,
    pub removed: u16,
    /// Actual, accepted channel-2 increases, not all rune births.
    pub emitted: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RunicError {
    Bounds,
    InvalidStamp,
    Checkpoint,
    GenerationLimit,
    Entropy(EntropyError),
}
impl std::fmt::Display for RunicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Runic pattern: {self:?}")
    }
}
impl std::error::Error for RunicError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Patch {
    realm: [u16; 2],
    origin: [u16; 2],
    size: [u8; 2],
    rule: Rule,
    generation: u64,
    rows: [u32; MAX_ROWS],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunicPatterns {
    patch: Option<Patch>,
}

impl RunicPatterns {
    /// Replace only the local rune window. Seed reads terrain and does not
    /// emit influence, clear historical fields, or write to other windows.
    pub fn seed(
        &mut self,
        world: &EntropyWorld,
        origin: [u16; 2],
        size: [u8; 2],
        rule: Rule,
        stamp: Stamp,
    ) -> Result<u16, RunicError> {
        let realm = realm_dimensions(world)?;
        check_window(realm, origin, size)?;
        if matches!(stamp,Stamp::Scatter {density_permille,..} if density_permille>1000) {
            return Err(RunicError::InvalidStamp);
        }
        let mut patch = Patch {
            realm,
            origin,
            size,
            rule,
            generation: 0,
            rows: [0; MAX_ROWS],
        };
        let [cx, cy] = if stamp == Stamp::Block {
            size.map(|n| i32::from(n.saturating_sub(2)) / 2)
        } else {
            size.map(|n| i32::from(n) / 2)
        };
        for y in 0..i32::from(size[1]) {
            for x in 0..i32::from(size[0]) {
                let (dx, dy) = (x - cx, y - cy);
                let [wx, wy] = patch.world(x, y);
                let marked = match stamp {
                    Stamp::Blinker => dy == 0 && dx.abs() <= 1,
                    Stamp::Block => (0..=1).contains(&dx) && (0..=1).contains(&dy),
                    Stamp::Cross => dx.abs() + dy.abs() <= 1,
                    Stamp::Scatter {
                        seed,
                        density_permille,
                    } => {
                        hash_domain(seed, 0x5255_4e45, u64::from(rule as u8), wx, wy, 0) % 1000
                            < u64::from(density_permille)
                    }
                };
                if marked && world.get_cell(wx, wy).is_some_and(eligible) {
                    patch.rows[y as usize] |= 1u32 << x;
                }
            }
        }
        let count = patch.rows.iter().map(|r| r.count_ones()).sum::<u32>() as u16;
        self.patch = Some(patch);
        Ok(count)
    }

    /// Clears the mathematical window; it intentionally does not subtract
    /// shared influence that may since have diffused or acquired other authors.
    pub fn clear(&mut self) -> bool {
        self.patch.take().is_some()
    }

    pub fn bounds(&self) -> Option<([u16; 2], [u8; 2])> {
        self.patch.map(|p| (p.origin, p.size))
    }

    pub fn is_active(&self, x: u16, y: u16) -> bool {
        self.patch.is_some_and(|p| {
            let dx = i32::from(x) - i32::from(p.origin[0]);
            let dy = i32::from(y) - i32::from(p.origin[1]);
            p.bit(&p.rows, dx, dy)
        })
    }

    /// Run a single mathematical generation. The optional output is bounded
    /// native ENTROPY influence on actual new births, never carried material.
    pub fn tick(
        &mut self,
        world: &mut EntropyWorld,
        emit_influence: bool,
    ) -> Result<PatternReport, RunicError> {
        let Some(mut patch) = self.patch else {
            return Ok(PatternReport::default());
        };
        if realm_dimensions(world)? != patch.realm {
            return Err(RunicError::Bounds);
        }
        patch.generation = patch
            .generation
            .checked_add(1)
            .ok_or(RunicError::GenerationLimit)?;
        let [w, h] = patch.size.map(i32::from);
        let mut safe = [0u32; MAX_ROWS];
        for y in 0..h {
            for x in 0..w {
                let [wx, wy] = patch.world(x, y);
                if world.get_cell(wx, wy).is_some_and(eligible) {
                    safe[y as usize] |= 1u32 << x;
                }
            }
        }
        let previous = std::array::from_fn(|y| patch.rows[y] & safe[y]);
        let mut next = [0u32; MAX_ROWS];
        let mut report = PatternReport {
            generation: patch.generation,
            ..PatternReport::default()
        };
        for y in 0..h {
            for x in 0..w {
                let row = y as usize;
                let bit = 1u32 << x;
                if safe[row] & bit == 0 {
                    continue;
                }
                let live = previous[row] & bit != 0;
                let on = match patch.rule {
                    Rule::Life => {
                        let mut adjacent = 0;
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                if (dx != 0 || dy != 0) && patch.bit(&previous, x + dx, y + dy) {
                                    adjacent += 1;
                                }
                            }
                        }
                        adjacent == 3 || (live && adjacent == 2)
                    }
                    Rule::Parity => [(0, -1), (1, 0), (0, 1), (-1, 0)]
                        .into_iter()
                        .fold(false, |parity, (dx, dy)| {
                            parity ^ patch.bit(&previous, x + dx, y + dy)
                        }),
                };
                if !on {
                    continue;
                }
                next[row] |= bit;
                if live {
                    report.survived += 1;
                } else {
                    report.born += 1;
                    if emit_influence && report.emitted < MAX_INFLUENCE_BIRTHS {
                        let [wx, wy] = patch.world(x, y);
                        if world
                            .get_cell(wx, wy)
                            .is_some_and(|c| c.influence_fields[2] < 1000)
                        {
                            world
                                .inject_field(wx, wy, 2, 75)
                                .map_err(RunicError::Entropy)?;
                            report.emitted += 1;
                        }
                    }
                }
            }
        }
        let old_count = patch.rows.iter().map(|r| r.count_ones()).sum::<u32>() as u16;
        report.removed = old_count - report.survived;
        patch.rows = next;
        self.patch = Some(patch);
        Ok(report)
    }

    /// Independently checksummed, canonical pattern bytes. Shared ENTROPY
    /// state belongs to its own checkpoint; this payload never duplicates it.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + MAX_ROWS * 4 + 4);
        out.extend_from_slice(MAGIC);
        out.push(1);
        if let Some(p) = self.patch {
            out.push(p.rule as u8);
            for n in p.realm.into_iter().chain(p.origin) {
                out.extend_from_slice(&n.to_le_bytes());
            }
            out.extend_from_slice(&p.size);
            out.extend_from_slice(&p.generation.to_le_bytes());
            for row in p.rows.into_iter().take(usize::from(p.size[1])) {
                out.extend_from_slice(&row.to_le_bytes());
            }
        } else {
            out.resize(HEADER, 0);
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8], world: &EntropyWorld) -> Result<Self, RunicError> {
        if !(HEADER + 4..=HEADER + MAX_ROWS * 4 + 4).contains(&bytes.len())
            || bytes.get(..4) != Some(MAGIC)
            || bytes[4] != 1
        {
            return Err(RunicError::Checkpoint);
        }
        let tail = bytes.len() - 4;
        if crc32_ieee(&bytes[..tail])
            != u32::from_le_bytes(
                bytes[tail..]
                    .try_into()
                    .map_err(|_| RunicError::Checkpoint)?,
            )
        {
            return Err(RunicError::Checkpoint);
        }
        let rule = match bytes[5] {
            0 if tail == HEADER && bytes[6..tail].iter().all(|&b| b == 0) => {
                return Ok(Self::default())
            }
            1 => Rule::Life,
            2 => Rule::Parity,
            _ => return Err(RunicError::Checkpoint),
        };
        let u16at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let realm = [u16at(6), u16at(8)];
        let origin = [u16at(10), u16at(12)];
        let size = [bytes[14], bytes[15]];
        let generation = u64::from_le_bytes(
            bytes[16..24]
                .try_into()
                .map_err(|_| RunicError::Checkpoint)?,
        );
        check_window(realm, origin, size)?;
        if realm != realm_dimensions(world)? || tail != HEADER + usize::from(size[1]) * 4 {
            return Err(RunicError::Checkpoint);
        }
        let mut rows = [0u32; MAX_ROWS];
        for (i, row) in bytes[HEADER..tail].chunks_exact(4).enumerate() {
            let bits = u32::from_le_bytes(row.try_into().map_err(|_| RunicError::Checkpoint)?);
            if bits >> size[0] != 0 {
                return Err(RunicError::Checkpoint);
            }
            rows[i] = bits;
        }
        Ok(Self {
            patch: Some(Patch {
                realm,
                origin,
                size,
                rule,
                generation,
                rows,
            }),
        })
    }
}

impl Patch {
    fn world(&self, x: i32, y: i32) -> [i32; 2] {
        [i32::from(self.origin[0]) + x, i32::from(self.origin[1]) + y]
    }
    fn bit(&self, rows: &[u32; MAX_ROWS], x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && x < i32::from(self.size[0])
            && y < i32::from(self.size[1])
            && rows[y as usize] & (1u32 << x) != 0
    }
}

fn realm_dimensions(world: &EntropyWorld) -> Result<[u16; 2], RunicError> {
    let (w, h) = world.dimensions();
    Ok([
        u16::try_from(w).map_err(|_| RunicError::Bounds)?,
        u16::try_from(h).map_err(|_| RunicError::Bounds)?,
    ])
}
fn check_window(realm: [u16; 2], origin: [u16; 2], size: [u8; 2]) -> Result<(), RunicError> {
    if (0..2).all(|a| {
        (1..=MAX_SIDE).contains(&size[a])
            && u32::from(origin[a]) + u32::from(size[a]) <= u32::from(realm[a])
    }) {
        Ok(())
    } else {
        Err(RunicError::Bounds)
    }
}
fn eligible(c: EntropyCell) -> bool {
    matches!(
        c.material,
        EntropyMaterial::Soil | EntropyMaterial::Sand | EntropyMaterial::Timber
    ) && !c.burning
        && c.water_mu == 0
        && c.ice_mu == 0
        && c.lava_mu == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry};

    fn ground(side: i32) -> EntropyWorld {
        let mut world = EntropyWorld::new(
            side,
            side,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for y in 0..side {
            for x in 0..side {
                world
                    .set_cell(
                        x,
                        y,
                        EntropyCell {
                            material: EntropyMaterial::Soil,
                            ..EntropyCell::default()
                        },
                    )
                    .unwrap();
            }
        }
        world
    }

    #[test]
    fn stock_square_rune_reaches_last_tile_without_wrapping_and_replays() {
        let mut world = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let soil = EntropyCell {
            material: EntropyMaterial::Soil,
            ..EntropyCell::default()
        };
        for y in 252..=255 {
            for x in 252..=255 {
                world.set_cell(x, y, soil).unwrap();
            }
        }
        let mut a = RunicPatterns::default();
        assert_eq!(
            a.seed(&world, [253, 253], [4, 4], Rule::Parity, Stamp::Cross),
            Err(RunicError::Bounds)
        );
        assert!(
            a.seed(&world, [252, 252], [4, 4], Rule::Parity, Stamp::Blinker)
                .unwrap()
                > 0
        );
        a.tick(&mut world, true).unwrap();
        assert!(a.is_active(255, 255));
        assert!(!a.is_active(0, 255));
        let saved = a.encode();
        let mut resumed = EntropyWorld::decode_ent1(&world.encode_ent1().unwrap()).unwrap();
        let mut b = RunicPatterns::decode(&saved, &resumed).unwrap();
        assert_eq!(b.encode(), saved);
        for _ in 0..2 {
            assert_eq!(a.tick(&mut world, true), b.tick(&mut resumed, true));
            world.step_tick(None).unwrap();
            resumed.step_tick(None).unwrap();
            assert_eq!(a.encode(), b.encode());
            assert_eq!(world.encode_ent1().unwrap(), resumed.encode_ent1().unwrap());
        }
        assert!(b.clear());
        assert!(!b.is_active(255, 255));
    }

    #[test]
    fn life_blinker_and_block_use_actual_birth_and_survival() {
        let mut world = ground(16);
        let terrain = world.encode_ent1().unwrap();
        let mut a = RunicPatterns::default();
        assert_eq!(
            a.seed(&world, [3, 3], [7, 7], Rule::Life, Stamp::Blinker),
            Ok(3)
        );
        assert!(a.is_active(5, 6) && a.is_active(6, 6) && a.is_active(7, 6));
        let report = a.tick(&mut world, false).unwrap();
        assert_eq!(
            report,
            PatternReport {
                generation: 1,
                born: 2,
                survived: 1,
                removed: 2,
                emitted: 0
            }
        );
        assert!(a.is_active(6, 5) && a.is_active(6, 6) && a.is_active(6, 7));
        assert!(!a.is_active(5, 6));
        a.tick(&mut world, false).unwrap();
        assert!(a.is_active(5, 6) && a.is_active(6, 6) && a.is_active(7, 6));
        assert_eq!(world.encode_ent1().unwrap(), terrain);
        assert_eq!(
            a.seed(&world, [3, 3], [7, 7], Rule::Life, Stamp::Block),
            Ok(4)
        );
        for gen in 1..=12 {
            assert_eq!(
                a.tick(&mut world, true).unwrap(),
                PatternReport {
                    generation: gen,
                    born: 0,
                    survived: 4,
                    removed: 0,
                    emitted: 0
                }
            );
        }
        assert_eq!(
            a.seed(&world, [3, 3], [2, 2], Rule::Life, Stamp::Block),
            Ok(4)
        );
        assert!(a.clear());
        assert!(!a.clear());
        assert_eq!(a.tick(&mut world, true), Ok(PatternReport::default()));
    }

    #[test]
    fn parity_no_wrap_and_water_fire_barriers_never_receive_a_stamp() {
        let mut world = ground(16);
        let mut a = RunicPatterns::default();
        a.seed(&world, [0, 0], [7, 7], Rule::Parity, Stamp::Cross)
            .unwrap();
        let wet = EntropyCell {
            material: EntropyMaterial::Soil,
            water_mu: 300,
            influence_fields: [0, 0, 111, 0],
            ..EntropyCell::default()
        };
        let burning = EntropyCell {
            material: EntropyMaterial::Timber,
            burning: true,
            ..EntropyCell::default()
        };
        world.set_cell(5, 3, wet).unwrap();
        world.set_cell(1, 3, burning).unwrap();
        let report = a.tick(&mut world, true).unwrap();
        assert_eq!(report.born, 2);
        assert_eq!(report.emitted, 2);
        assert!(a.is_active(3, 1) && a.is_active(3, 5));
        assert!(!a.is_active(5, 3) && !a.is_active(1, 3));
        assert_eq!(world.get_cell(5, 3), Some(wet));
        assert_eq!(world.get_cell(1, 3), Some(burning));
        assert_eq!(world.get_cell(3, 5).unwrap().influence_fields[2], 75);

        a.seed(&world, [0, 0], [1, 1], Rule::Parity, Stamp::Cross)
            .unwrap();
        let result = a.tick(&mut world, true).unwrap();
        assert_eq!(result.born, 0);
        assert_eq!(result.removed, 1);
        assert!(!a.is_active(0, 0) && !a.is_active(15, 0));
        assert_eq!(world.get_cell(15, 0).unwrap().influence_fields[2], 0);
    }

    #[test]
    fn seeded_checkpoint_and_native_influence_replay_exactly() {
        let mut world = ground(32);
        let mut a = RunicPatterns::default();
        let pattern = Stamp::Scatter {
            seed: 42,
            density_permille: 470,
        };
        let count = a
            .seed(&world, [4, 4], [MAX_SIDE, MAX_SIDE], Rule::Parity, pattern)
            .unwrap();
        assert!(count > 100);
        let mut b = a;
        assert_eq!(
            b.seed(&world, [4, 4], [MAX_SIDE, MAX_SIDE], Rule::Parity, pattern),
            Ok(count)
        );
        assert_eq!(a.encode(), b.encode());
        let first = a.tick(&mut world, true).unwrap();
        assert!(first.born > MAX_INFLUENCE_BIRTHS);
        assert_eq!(first.emitted, MAX_INFLUENCE_BIRTHS);

        let bytes = a.encode();
        let mut other = EntropyWorld::decode_ent1(&world.encode_ent1().unwrap()).unwrap();
        b = RunicPatterns::decode(&bytes, &other).unwrap();
        assert_eq!(bytes, b.encode());
        for _ in 0..20 {
            assert_eq!(a.tick(&mut world, true), b.tick(&mut other, true));
            world.step_tick(None).unwrap();
            other.step_tick(None).unwrap();
            assert_eq!(world.encode_ent1().unwrap(), other.encode_ent1().unwrap());
            assert_eq!(a.encode(), b.encode());
        }
        assert!(RunicPatterns::decode(&bytes, &ground(31)).is_err());
        assert!(RunicPatterns::decode(&bytes[..bytes.len() - 1], &world).is_err());
        let mut invalid = bytes;
        invalid[HEADER + 3] |= 0x80;
        let n = invalid.len() - 4;
        let checksum = crc32_ieee(&invalid[..n]);
        invalid[n..].copy_from_slice(&checksum.to_le_bytes());
        assert!(RunicPatterns::decode(&invalid, &world).is_err());
        assert_eq!(
            RunicPatterns::decode(&RunicPatterns::default().encode(), &world),
            Ok(RunicPatterns::default())
        );
    }
}
