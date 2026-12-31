//! Entirely fictional liquid for the sandbox. Its charge is not native
//! water, lava, sediment, heat or a real substance. ENTROPY owns terrain;
//! the app stores a small independent overlay and plans durability edits.
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    nexus::crc32_ieee,
};
use std::collections::BTreeMap;

pub type Tile = (u16, u16);
pub const MAX_CELLS: usize = 96;
pub const MAX_CHARGE: u16 = 96;
pub const WET_LIMIT: u32 = 120;
const MAX_TRANSFER: u16 = 12;
const HEADER: usize = 16;
const RECORD: usize = 6;
const CRC: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_CELLS * RECORD + CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MireError {
    Bounds,
    Charge,
    UnsafeSite,
    Capacity,
    Saturated,
    MissingCell,
    NonconsecutiveTick,
    Encoding,
    Checksum,
}

impl std::fmt::Display for MireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Aethermire: {self:?}")
    }
}
impl std::error::Error for MireError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aethermire {
    side: u16,
    tick: u64,
    charge: BTreeMap<Tile, u16>,
}

#[derive(Debug)]
pub struct MireStep {
    pub next: Aethermire,
    pub edits: Vec<(Tile, EntropyCell)>,
    /// Charge consumed by dissipation, dry erosion, or wet neutralization.
    pub spent: u32,
    /// Transferred charge (never counted as spent).
    pub moved: u32,
}

impl Aethermire {
    pub fn new(side: u16) -> Result<Self, MireError> {
        if !(16..=128).contains(&side) && side != 256 {
            return Err(MireError::Bounds);
        }
        Ok(Self {
            side,
            tick: 0,
            charge: BTreeMap::new(),
        })
    }

    pub fn cells(&self) -> impl ExactSizeIterator<Item = (Tile, u16)> + '_ {
        self.charge.iter().map(|(&tile, &q)| (tile, q))
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The caller supplies the authoritative cell. All failed deposits are
    /// nonmutating, including attempts to cast into unsafe or full tiles.
    /// Accepts a partial top-up only when the cell has some remaining room.
    pub fn deposit(
        &mut self,
        x: u16,
        y: u16,
        charge: u16,
        cell: EntropyCell,
    ) -> Result<u16, MireError> {
        if x >= self.side || y >= self.side {
            return Err(MireError::Bounds);
        }
        if !(1..=MAX_CHARGE).contains(&charge) {
            return Err(MireError::Charge);
        }
        if !dry_ground(cell) {
            return Err(MireError::UnsafeSite);
        }
        let tile = (x, y);
        let before = self.charge.get(&tile).copied();
        if before.is_none() && self.charge.len() == MAX_CELLS {
            return Err(MireError::Capacity);
        }
        let before = before.unwrap_or(0);
        let accepted = charge.min(MAX_CHARGE - before);
        if accepted == 0 {
            return Err(MireError::Saturated);
        }
        self.charge.insert(tile, before + accepted);
        Ok(accepted)
    }

    /// Compute from one immutable ENTROPY snapshot. All writes are staged,
    /// so the host can report a missing cell/failing plan without advancing
    /// charge or publishing half a spread. No incoming charge reacts within
    /// the same step; it can only move one cardinal cell in a later step.
    pub fn plan_step(
        &self,
        tick: u64,
        read: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<MireStep, MireError> {
        if self.tick.checked_add(1) != Some(tick) {
            return Err(MireError::NonconsecutiveTick);
        }
        let mut step = MireStep {
            next: Self {
                side: self.side,
                tick,
                charge: BTreeMap::new(),
            },
            edits: Vec::new(),
            spent: 0,
            moved: 0,
        };
        let mut offers = Vec::new();
        for (tile, q) in self.cells() {
            let mut c = read(tile.0, tile.1).ok_or(MireError::MissingCell)?;
            if !c.material.is_solid() || c.burning || c.lava_mu > 0 {
                step.spent += u32::from(q);
                continue;
            }
            let mut wet = c.water_mu >= WET_LIMIT;
            let mut downhill = None;
            for near in neighbors(tile, self.side) {
                let n = read(near.0, near.1).ok_or(MireError::MissingCell)?;
                wet |= n.water_mu >= WET_LIMIT;
                if dry_ground(n) && n.elevation_cm < c.elevation_cm {
                    let candidate = (n.elevation_cm, near);
                    if downhill.map_or(true, |prior| candidate < prior) {
                        downhill = Some(candidate);
                    }
                }
            }
            let consumed = if wet {
                q.min(if c.water_mu >= WET_LIMIT { 40 } else { 24 })
            } else {
                use EntropyMaterial as M;
                let strength = if c.is_pillar || c.ceiling_connected {
                    0
                } else {
                    match c.material {
                        M::Soil => 8,
                        M::Stone | M::FirebreakStone => 4,
                        _ => 0,
                    }
                };
                let damage = strength.min(q / 12).min(c.durability);
                if damage > 0 {
                    c.durability -= damage;
                    step.edits.push((tile, c));
                }
                q.min(match c.material {
                    M::Bedrock | M::FirebreakStone => 18,
                    M::Stone | M::Rubble => 12,
                    M::Soil => 8,
                    _ => 6,
                })
            };
            step.spent += u32::from(consumed);
            let left = q - consumed;
            if left > 0 {
                step.next.charge.insert(tile, left);
                if let Some((_, to)) = downhill.filter(|_| !wet && left >= 16) {
                    // At least half remains in the source; even a full grid
                    // never needs to evict a charged tile to accept a transfer.
                    offers.push((tile, to, (left / 2).min(MAX_TRANSFER)));
                }
            }
        }
        for (from, to, wanted) in offers {
            let before = step.next.charge.get(&to).copied();
            if before.is_none() && step.next.charge.len() >= MAX_CELLS {
                continue;
            }
            let before = before.unwrap_or(0);
            let amount = wanted.min(MAX_CHARGE - before);
            if amount == 0 {
                continue;
            }
            *step.next.charge.get_mut(&from).expect("reserved source") -= amount;
            step.next.charge.insert(to, before + amount);
            step.moved += u32::from(amount);
        }
        debug_assert_eq!(
            self.cells().map(|(_, q)| u32::from(q)).sum::<u32>(),
            step.spent + step.next.cells().map(|(_, q)| u32::from(q)).sum::<u32>()
        );
        Ok(step)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + RECORD * self.charge.len() + CRC);
        out.extend_from_slice(b"AMR1");
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&(self.charge.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        for ((x, y), q) in self.cells() {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&q.to_le_bytes());
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MireError> {
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != b"AMR1" {
            return Err(MireError::Encoding);
        }
        let end = bytes.len() - CRC;
        let word = |i| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let count = usize::from(word(6));
        if count > MAX_CELLS || end != HEADER + count * RECORD {
            return Err(MireError::Encoding);
        }
        if crc32_ieee(&bytes[..end]).to_le_bytes() != bytes[end..] {
            return Err(MireError::Checksum);
        }
        let mut out = Self::new(word(4))?;
        out.tick = u64::from_le_bytes(bytes[8..16].try_into().map_err(|_| MireError::Encoding)?);
        let mut prior = None;
        for i in (HEADER..end).step_by(RECORD) {
            let t = (word(i), word(i + 2));
            let q = word(i + 4);
            if t.0 >= out.side
                || t.1 >= out.side
                || !(1..=MAX_CHARGE).contains(&q)
                || prior.is_some_and(|p| t <= p)
            {
                return Err(MireError::Encoding);
            }
            prior = Some(t);
            out.charge.insert(t, q);
        }
        Ok(out)
    }
}

fn dry_ground(c: EntropyCell) -> bool {
    c.material.is_solid() && c.water_mu < WET_LIMIT && c.lava_mu == 0 && !c.burning
}
fn neighbors((x, y): Tile, side: u16) -> impl Iterator<Item = Tile> {
    [
        x.checked_sub(1).map(|a| (a, y)),
        (x + 1 < side).then_some((x + 1, y)),
        y.checked_sub(1).map(|b| (x, b)),
        (y + 1 < side).then_some((x, y + 1)),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(material: EntropyMaterial, elevation_cm: i32) -> EntropyCell {
        EntropyCell {
            material,
            elevation_cm,
            durability: 500,
            temp_d10: 240,
            ..EntropyCell::default()
        }
    }

    #[test]
    fn stock_square_far_corner_expires_and_matches_cold_replay() {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
        for side in [129, 255, 257] {
            assert!(matches!(Aethermire::new(side), Err(MireError::Bounds)));
        }
        let mut ground = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let stone = surface(EntropyMaterial::Stone, 300);
        for tile in [(255, 255), (254, 255), (255, 254)] {
            ground.set_cell(tile.0, tile.1, stone).unwrap();
        }
        let mut warm = Aethermire::new(256).unwrap();
        assert_eq!(warm.deposit(255, 255, 48, stone), Ok(48));
        assert_eq!(warm.deposit(256, 255, 1, stone), Err(MireError::Bounds));
        let read = |x, y| ground.get_cell(i32::from(x), i32::from(y));
        let first = warm.plan_step(1, read).unwrap();
        assert_eq!(first.edits.len(), 1);
        assert_eq!(first.edits[0].0, (255, 255));
        assert_eq!(first.moved, 0);
        warm = first.next;
        ground.set_cell(255, 255, first.edits[0].1).unwrap();
        let bytes = warm.encode();
        let mut cold = Aethermire::decode(&bytes).unwrap();
        assert_eq!(cold.encode(), bytes);
        let mut other = EntropyWorld::decode_ent1(&ground.encode_ent1().unwrap()).unwrap();
        for tick in 2..=4 {
            let first = warm
                .plan_step(tick, |x, y| ground.get_cell(i32::from(x), i32::from(y)))
                .unwrap();
            let second = cold
                .plan_step(tick, |x, y| other.get_cell(i32::from(x), i32::from(y)))
                .unwrap();
            assert_eq!(first.edits, second.edits);
            for ((x, y), cell) in first.edits {
                ground.set_cell(i32::from(x), i32::from(y), cell).unwrap();
            }
            for ((x, y), cell) in second.edits {
                other.set_cell(i32::from(x), i32::from(y), cell).unwrap();
            }
            warm = first.next;
            cold = second.next;
            assert_eq!(warm.encode(), cold.encode());
            assert_eq!(ground.encode_ent1().unwrap(), other.encode_ent1().unwrap());
        }
        assert_eq!(warm.cells().len(), 0);
    }

    #[test]
    fn cardinal_diffusion_is_bounded_conservative_and_does_not_chain() {
        let mut mire = Aethermire::new(16).unwrap();
        let source = surface(EntropyMaterial::Soil, 300);
        let read = |x: u16, y: u16| {
            Some(if y == 4 && x >= 4 {
                surface(EntropyMaterial::Soil, 300 - i32::from(x - 4) * 30)
            } else {
                surface(EntropyMaterial::Bedrock, 550)
            })
        };
        assert_eq!(mire.deposit(4, 4, 96, source), Ok(96));
        let result = mire.plan_step(1, read).unwrap();
        assert_eq!(result.spent, 8);
        assert_eq!(result.moved, 12);
        assert_eq!(
            result.next.cells().collect::<Vec<_>>(),
            vec![((4, 4), 76), ((5, 4), 12)]
        );
        assert_eq!(
            result.edits,
            vec![(
                (4, 4),
                EntropyCell {
                    durability: 492,
                    ..source
                }
            )]
        );
        assert_eq!(result.next.plan_step(2, read).unwrap().moved, 12);
        assert_eq!(result.next.tick(), 1);
        assert_eq!(mire.tick(), 0);
        assert_eq!(mire.cells().collect::<Vec<_>>(), vec![((4, 4), 96)]);
    }

    #[test]
    fn water_quiets_spread_and_stone_exhausts_without_altering_heat_or_water() {
        let mut mire = Aethermire::new(16).unwrap();
        let stone = surface(EntropyMaterial::Stone, 300);
        assert_eq!(mire.deposit(7, 8, 48, stone), Ok(48));
        let wet = |x, y| {
            Some(if (x, y) == (8, 8) {
                EntropyCell {
                    water_mu: WET_LIMIT,
                    ..stone
                }
            } else {
                stone
            })
        };
        let dry = |_, _| Some(stone);
        let first = mire.plan_step(1, wet).unwrap();
        assert_eq!((first.spent, first.moved, first.edits.len()), (24, 0, 0));
        let neutralized = first.next.plan_step(2, wet).unwrap();
        assert_eq!(neutralized.next.cells().len(), 0);
        let mut dry_mire = mire;
        for tick in 1..=4 {
            let step = dry_mire.plan_step(tick, dry).unwrap();
            if tick == 1 {
                assert_eq!(
                    step.edits,
                    vec![(
                        (7, 8),
                        EntropyCell {
                            durability: 496,
                            ..stone
                        }
                    )]
                );
            }
            assert_eq!(step.spent, 12);
            dry_mire = step.next;
        }
        assert_eq!(dry_mire.cells().len(), 0);
    }

    #[test]
    fn capacity_invalid_inputs_and_snapshot_corruption_never_change_state() {
        let mut mire = Aethermire::new(16).unwrap();
        let soil = surface(EntropyMaterial::Soil, 100);
        assert_eq!(mire.deposit(0, 0, 0, soil), Err(MireError::Charge));
        assert_eq!(mire.deposit(16, 0, 5, soil), Err(MireError::Bounds));
        assert_eq!(
            mire.deposit(
                1,
                0,
                5,
                EntropyCell {
                    water_mu: 120,
                    ..soil
                }
            ),
            Err(MireError::UnsafeSite)
        );
        assert_eq!(mire.deposit(0, 0, 70, soil), Ok(70));
        assert_eq!(mire.deposit(0, 0, 50, soil), Ok(26));
        assert_eq!(mire.deposit(0, 0, 1, soil), Err(MireError::Saturated));
        for i in 1..MAX_CELLS as u16 {
            mire.deposit(i / 16, i % 16, 12, soil).unwrap();
        }
        let encoded = mire.encode();
        assert_eq!(encoded.len(), MAX_BYTES);
        assert_eq!(mire.deposit(6, 0, 1, soil), Err(MireError::Capacity));
        assert_eq!(
            mire.plan_step(1, |_, _| None).unwrap_err(),
            MireError::MissingCell
        );
        assert_eq!(
            mire.plan_step(2, |_, _| Some(soil)).unwrap_err(),
            MireError::NonconsecutiveTick
        );
        assert_eq!(mire.encode(), encoded);
        assert_eq!(Aethermire::decode(&encoded).unwrap(), mire);
        assert_eq!(
            Aethermire::decode(&encoded[..encoded.len() - 1]),
            Err(MireError::Encoding)
        );
        let mut corrupt = encoded;
        corrupt[HEADER + 4] ^= 1;
        assert_eq!(Aethermire::decode(&corrupt), Err(MireError::Checksum));
        corrupt[HEADER + 4] = 0;
        corrupt[HEADER + 5] = 0;
        let end = corrupt.len() - CRC;
        let crc = crc32_ieee(&corrupt[..end]).to_le_bytes();
        corrupt[end..].copy_from_slice(&crc);
        assert_eq!(Aethermire::decode(&corrupt), Err(MireError::Encoding));
    }
}
