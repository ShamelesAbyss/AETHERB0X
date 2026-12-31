//! Original game weather fronts: finite moving strips of authoritative
//! ENTROPY edits. This module does not simulate real weather.
use crate::powers::Direction;
use eidolith::{entropy::EntropyCell, nexus::crc32_ieee};
use std::collections::{BTreeMap, BTreeSet};

pub type Tile = (u16, u16);
pub const MAX_FRONTS: usize = 8;
pub const MAX_HALF_WIDTH: u8 = 3;
pub const MAX_STEPS: u8 = 12;
pub const RAIN_MU: u32 = 180;
pub const SNOW_CHILL_D10: i16 = 96;
const WATER_CAP: u32 = 32_000;
const FLOOR_D10: i16 = -800;
const MAX_SAMPLES: usize = MAX_FRONTS * (2 * MAX_HALF_WIDTH as usize + 1);
const HEADER: usize = 48;
const RECORD: usize = 12;
const CRC: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_FRONTS * RECORD + CRC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum FrontKind {
    Rain,
    Snow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontSpec {
    pub x: u16,
    pub y: u16,
    pub direction: Direction,
    pub kind: FrontKind,
    pub half_width: u8,
    /// Number of cross-strips including the anchor; first pulse is next tick.
    pub steps: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Front {
    pub id: u32,
    pub center: Tile,
    pub direction: Direction,
    pub kind: FrontKind,
    pub half_width: u8,
    pub remaining: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontReceipt {
    pub id: u32,
    pub kind: FrontKind,
    pub center: Tile,
    pub changed_cells: u8,
    pub rain_mu: u32,
    pub chilled_d10: u32,
    pub finished: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrontTotals {
    pub changed_cells: u64,
    pub rain_mu: u64,
    pub chilled_d10: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Skyfronts {
    side: u16,
    tick: u64,
    next_id: u32,
    fronts: Vec<Front>,
    totals: FrontTotals,
}

#[derive(Debug)]
pub struct FrontStep {
    pub next: Skyfronts,
    pub edits: Vec<(Tile, EntropyCell)>,
    pub receipts: Vec<FrontReceipt>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontError {
    Bounds,
    Spec,
    Capacity,
    Duplicate,
    Tick,
    MissingCell,
    Overflow,
    Encoding,
    Checksum,
}
impl std::fmt::Display for FrontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "skyfront: {self:?}")
    }
}
impl std::error::Error for FrontError {}

impl Skyfronts {
    pub fn new(side: u16) -> Result<Self, FrontError> {
        Self::new_at(side, 0)
    }
    pub fn new_at(side: u16, tick: u64) -> Result<Self, FrontError> {
        if (!(16..=128).contains(&side) && side != 256) || tick == u64::MAX {
            return Err(FrontError::Bounds);
        }
        Ok(Self {
            side,
            tick,
            next_id: 1,
            fronts: Vec::new(),
            totals: FrontTotals::default(),
        })
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn fronts(&self) -> &[Front] {
        &self.fronts
    }
    pub fn totals(&self) -> FrontTotals {
        self.totals
    }

    pub fn cast(&mut self, spec: FrontSpec) -> Result<u32, FrontError> {
        if spec.x >= self.side || spec.y >= self.side {
            return Err(FrontError::Bounds);
        }
        if !valid_shape(spec.half_width, spec.steps) {
            return Err(FrontError::Spec);
        }
        if self.fronts.len() == MAX_FRONTS {
            return Err(FrontError::Capacity);
        }
        let center = (spec.x, spec.y);
        // Existing exact cast centers cannot stack into two identical clouds.
        if self
            .fronts
            .iter()
            .any(|f| f.center == center && f.direction == spec.direction && f.kind == spec.kind)
        {
            return Err(FrontError::Duplicate);
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(FrontError::Overflow)?;
        self.fronts.push(Front {
            id,
            center,
            direction: spec.direction,
            kind: spec.kind,
            half_width: spec.half_width,
            remaining: spec.steps,
        });
        Ok(id)
    }

    /// Stage one strip per active front, lowest original cast ID first.
    /// A shared tile can edit once per tick, including across rain/snow.
    /// Read comes from one immutable ENTROPY snapshot; no edits are visible
    /// until the host applies the whole plan.
    pub fn plan_step(
        &self,
        tick: u64,
        read: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<FrontStep, FrontError> {
        if self.tick.checked_add(1) != Some(tick) || tick == u64::MAX {
            return Err(FrontError::Tick);
        }
        let mut next = Self {
            side: self.side,
            tick,
            next_id: self.next_id,
            fronts: Vec::new(),
            totals: self.totals,
        };
        let mut old = BTreeMap::new();
        let mut edited = BTreeSet::new();
        let mut edits = Vec::new();
        let mut receipts = Vec::with_capacity(self.fronts.len());
        for &front in &self.fronts {
            let (dx, dy) = vector(front.direction);
            let width = i32::from(front.half_width);
            let mut r = FrontReceipt {
                id: front.id,
                kind: front.kind,
                center: front.center,
                changed_cells: 0,
                rain_mu: 0,
                chilled_d10: 0,
                finished: false,
            };
            for lane in -width..=width {
                let Some(tile) = offset(front.center, (-dy * lane, dx * lane), self.side) else {
                    continue;
                };
                if edited.contains(&tile) {
                    continue;
                }
                // Memoize even rejected tiles so front overlaps never sample
                // different snapshots for the same cell.
                let mut cell = match old.get(&tile) {
                    Some(&known) => known,
                    None => {
                        let c = read(tile.0, tile.1).ok_or(FrontError::MissingCell)?;
                        old.insert(tile, c);
                        c
                    }
                };
                if !cell.material.is_solid() || cell.lava_mu > 0 || cell.burning {
                    continue;
                }
                match front.kind {
                    FrontKind::Rain => {
                        if cell.ice_mu > 0 {
                            continue;
                        }
                        let amount = RAIN_MU.min(WATER_CAP.saturating_sub(cell.water_mu));
                        if amount == 0 {
                            continue;
                        }
                        cell.water_mu += amount;
                        cell.pressure_head = cell
                            .elevation_cm
                            .saturating_mul(10)
                            .saturating_add(cell.water_mu as i32);
                        r.rain_mu += amount;
                    }
                    FrontKind::Snow => {
                        if cell.water_mu == 0 && cell.ice_mu == 0 {
                            continue;
                        }
                        let temp = cell
                            .temp_d10
                            .saturating_sub(SNOW_CHILL_D10)
                            .max(FLOOR_D10)
                            .min(cell.temp_d10);
                        let amount = cell.temp_d10.abs_diff(temp);
                        if amount == 0 {
                            continue;
                        }
                        cell.temp_d10 = temp;
                        r.chilled_d10 += u32::from(amount);
                    }
                }
                edited.insert(tile);
                edits.push((tile, cell));
                r.changed_cells += 1;
            }
            if let Some(center) =
                offset(front.center, (dx, dy), self.side).filter(|_| front.remaining > 1)
            {
                next.fronts.push(Front {
                    center,
                    remaining: front.remaining - 1,
                    ..front
                });
            } else {
                r.finished = true;
            }
            next.totals.changed_cells = next
                .totals
                .changed_cells
                .checked_add(u64::from(r.changed_cells))
                .ok_or(FrontError::Overflow)?;
            next.totals.rain_mu = next
                .totals
                .rain_mu
                .checked_add(u64::from(r.rain_mu))
                .ok_or(FrontError::Overflow)?;
            next.totals.chilled_d10 = next
                .totals
                .chilled_d10
                .checked_add(u64::from(r.chilled_d10))
                .ok_or(FrontError::Overflow)?;
            receipts.push(r);
        }
        debug_assert!(edits.len() <= MAX_SAMPLES);
        Ok(FrontStep {
            next,
            edits,
            receipts,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.fronts.len() * RECORD + CRC);
        out.extend_from_slice(b"SKF1");
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&(self.fronts.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&self.totals.changed_cells.to_le_bytes());
        out.extend_from_slice(&self.totals.rain_mu.to_le_bytes());
        out.extend_from_slice(&self.totals.chilled_d10.to_le_bytes());
        for f in &self.fronts {
            out.extend_from_slice(&f.id.to_le_bytes());
            out.extend_from_slice(&f.center.0.to_le_bytes());
            out.extend_from_slice(&f.center.1.to_le_bytes());
            out.extend_from_slice(&[
                dir_byte(f.direction),
                f.kind as u8,
                f.half_width,
                f.remaining,
            ]);
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FrontError> {
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != b"SKF1" {
            return Err(FrontError::Encoding);
        }
        let end = bytes.len() - CRC;
        let u16_at = |n| u16::from_le_bytes(bytes[n..n + 2].try_into().unwrap());
        let u32_at = |n| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap());
        let u64_at = |n| u64::from_le_bytes(bytes[n..n + 8].try_into().unwrap());
        let count = usize::from(u16_at(6));
        if count > MAX_FRONTS || end != HEADER + count * RECORD || u32_at(20) != 0 {
            return Err(FrontError::Encoding);
        }
        if crc32_ieee(&bytes[..end]) != u32_at(end) {
            return Err(FrontError::Checksum);
        }
        let mut out = Self::new_at(u16_at(4), u64_at(8))?;
        out.next_id = u32_at(16);
        out.totals = FrontTotals {
            changed_cells: u64_at(24),
            rain_mu: u64_at(32),
            chilled_d10: u64_at(40),
        };
        let t = out.totals;
        let samples = t.changed_cells;
        if out.next_id == 0
            || samples > out.tick.saturating_mul(MAX_SAMPLES as u64)
            || samples
                > u64::from(out.next_id - 1)
                    * u64::from(MAX_STEPS)
                    * (u64::from(MAX_HALF_WIDTH) * 2 + 1)
            || t.rain_mu > samples.saturating_mul(u64::from(RAIN_MU))
            || t.chilled_d10 > samples.saturating_mul(SNOW_CHILL_D10 as u64)
            || t.rain_mu / u64::from(RAIN_MU)
                + u64::from(t.rain_mu % u64::from(RAIN_MU) != 0)
                + t.chilled_d10 / SNOW_CHILL_D10 as u64
                + u64::from(t.chilled_d10 % SNOW_CHILL_D10 as u64 != 0)
                > samples
            || t.rain_mu.saturating_add(t.chilled_d10) < samples
        {
            return Err(FrontError::Encoding);
        }
        let mut prior = 0;
        for i in (HEADER..end).step_by(RECORD) {
            let id = u32_at(i);
            let center = (u16_at(i + 4), u16_at(i + 6));
            let direction = match bytes[i + 8] {
                0 => Direction::North,
                1 => Direction::East,
                2 => Direction::South,
                3 => Direction::West,
                _ => return Err(FrontError::Encoding),
            };
            let kind = match bytes[i + 9] {
                0 => FrontKind::Rain,
                1 => FrontKind::Snow,
                _ => return Err(FrontError::Encoding),
            };
            let (half_width, remaining) = (bytes[i + 10], bytes[i + 11]);
            if id <= prior
                || id >= out.next_id
                || center.0 >= out.side
                || center.1 >= out.side
                || !valid_shape(half_width, remaining)
            {
                return Err(FrontError::Encoding);
            }
            prior = id;
            out.fronts.push(Front {
                id,
                center,
                direction,
                kind,
                half_width,
                remaining,
            });
        }
        Ok(out)
    }
}

fn valid_shape(width: u8, steps: u8) -> bool {
    width <= MAX_HALF_WIDTH && (1..=MAX_STEPS).contains(&steps)
}
fn dir_byte(dir: Direction) -> u8 {
    match dir {
        Direction::North => 0,
        Direction::East => 1,
        Direction::South => 2,
        Direction::West => 3,
    }
}
fn vector(dir: Direction) -> (i32, i32) {
    match dir {
        Direction::North => (0, -1),
        Direction::East => (1, 0),
        Direction::South => (0, 1),
        Direction::West => (-1, 0),
    }
}
fn offset((x, y): Tile, (dx, dy): (i32, i32), side: u16) -> Option<Tile> {
    let (x, y) = (i32::from(x) + dx, i32::from(y) + dy);
    let n = i32::from(side);
    ((0..n).contains(&x) && (0..n).contains(&y)).then_some((x as u16, y as u16))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyMaterial, EntropyWorld};

    fn ground(water_mu: u32, temp_d10: i16) -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            water_mu,
            temp_d10,
            ..EntropyCell::default()
        }
    }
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
                w.set_cell(x, y, ground(0, 170)).unwrap();
            }
        }
        w
    }
    fn plan(state: &Skyfronts, w: &EntropyWorld, tick: u64) -> FrontStep {
        state
            .plan_step(tick, |x, y| w.get_cell(i32::from(x), i32::from(y)))
            .unwrap()
    }
    fn apply(step: FrontStep, w: &mut EntropyWorld) -> Skyfronts {
        for ((x, y), c) in step.edits {
            w.set_cell(i32::from(x), i32::from(y), c).unwrap();
        }
        step.next
    }
    fn spec(kind: FrontKind) -> FrontSpec {
        FrontSpec {
            x: 5,
            y: 0,
            direction: Direction::East,
            kind,
            half_width: 1,
            steps: 3,
        }
    }

    #[test]
    fn stock_square_far_corner_clips_and_replays_a_naturally_finished_front() {
        for side in [129, 255, 257] {
            assert!(matches!(Skyfronts::new(side), Err(FrontError::Bounds)));
        }
        let mut terrain = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for tile in [(254, 254), (254, 255), (255, 254), (255, 255)] {
            terrain.set_cell(tile.0, tile.1, ground(0, 200)).unwrap();
        }
        let mut sky = Skyfronts::new(256).unwrap();
        let edge = FrontSpec {
            x: 254,
            y: 255,
            direction: Direction::East,
            kind: FrontKind::Rain,
            half_width: 1,
            steps: 3,
        };
        assert_eq!(
            sky.cast(FrontSpec { x: 256, ..edge }),
            Err(FrontError::Bounds)
        );
        sky.cast(edge).unwrap();
        let first = plan(&sky, &terrain, 1);
        assert!(!first.receipts[0].finished);
        assert_eq!(first.receipts[0].rain_mu, 2 * RAIN_MU);
        let warm = apply(first, &mut terrain);
        let bytes = warm.encode();
        let mut cold_terrain = EntropyWorld::decode_ent1(&terrain.encode_ent1().unwrap()).unwrap();
        let cold = Skyfronts::decode(&bytes).unwrap();
        assert_eq!(cold.encode(), bytes);
        let a = plan(&warm, &terrain, 2);
        let b = plan(&cold, &cold_terrain, 2);
        assert_eq!(a.receipts, b.receipts);
        assert!(a.receipts[0].finished);
        assert_eq!(a.receipts[0].rain_mu, 2 * RAIN_MU);
        assert_eq!(a.edits, b.edits);
        let warm = apply(a, &mut terrain);
        let cold = apply(b, &mut cold_terrain);
        assert!(warm.fronts().is_empty());
        assert_eq!(warm.encode(), cold.encode());
        assert_eq!(terrain.get_cell(255, 255).unwrap().water_mu, RAIN_MU);
        assert_eq!(
            terrain.encode_ent1().unwrap(),
            cold_terrain.encode_ent1().unwrap()
        );
    }

    #[test]
    fn real_rain_advances_one_strip_and_accounts_exact_water_once() {
        let mut w = world();
        let mut state = Skyfronts::new(16).unwrap();
        assert_eq!(state.cast(spec(FrontKind::Rain)), Ok(1));
        assert_eq!(
            state.cast(spec(FrontKind::Rain)),
            Err(FrontError::Duplicate)
        );
        assert_eq!(
            state.cast(FrontSpec {
                x: 6,
                y: 0,
                direction: Direction::West,
                ..spec(FrontKind::Rain)
            }),
            Ok(2)
        );
        let before = w.total_h2o_mu();
        let first = plan(&state, &w, 1);
        assert_eq!(first.edits.len(), 4);
        assert_eq!(first.receipts[0].rain_mu, 360);
        assert_eq!(first.next.fronts()[0].center, (6, 0));
        assert_eq!(state.fronts()[0].center, (5, 0));
        state = apply(first, &mut w);
        assert_eq!(w.total_h2o_mu() - before, 720);
        assert_eq!(w.get_cell(7, 0).unwrap().water_mu, 0);
        state = apply(plan(&state, &w, 2), &mut w);
        assert_eq!(w.get_cell(7, 0).unwrap().water_mu, 0);
        state = apply(plan(&state, &w, 3), &mut w);
        assert!(state.fronts().is_empty());
        assert_eq!(w.total_h2o_mu() - before, state.totals().rain_mu);
        assert_eq!(state.totals().changed_cells, 12);
        assert_eq!(w.get_cell(7, 0).unwrap().water_mu, 180);
        assert_eq!(w.get_cell(7, 2).unwrap().water_mu, 0);

        let mut overlap = Skyfronts::new(16).unwrap();
        overlap.cast(spec(FrontKind::Rain)).unwrap();
        overlap
            .cast(FrontSpec {
                direction: Direction::North,
                ..spec(FrontKind::Rain)
            })
            .unwrap();
        let same = plan(&overlap, &w, 1);
        assert_eq!(same.receipts.iter().map(|r| r.rain_mu).sum::<u32>(), 720);
        assert_eq!(same.receipts[1].rain_mu, 360);
        assert!(same.receipts[1].finished);
    }

    #[test]
    fn snow_chills_only_eligible_native_water_and_entropy_owns_freezing() {
        let mut w = world();
        w.set_cell(5, 0, ground(400, 35)).unwrap();
        w.set_cell(
            5,
            1,
            EntropyCell {
                lava_mu: 1,
                ..ground(500, 35)
            },
        )
        .unwrap();
        let mut state = Skyfronts::new(16).unwrap();
        state.cast(spec(FrontKind::Snow)).unwrap();
        let before = w.total_h2o_mu();
        let step = plan(&state, &w, 1);
        assert_eq!(step.receipts[0].chilled_d10, 96);
        assert_eq!(
            step.next.totals(),
            FrontTotals {
                changed_cells: 1,
                rain_mu: 0,
                chilled_d10: 96
            }
        );
        apply(step, &mut w);
        let cold = w.get_cell(5, 0).unwrap();
        assert_eq!((cold.water_mu, cold.ice_mu, cold.temp_d10), (400, 0, -61));
        assert_eq!(w.get_cell(5, 1).unwrap().temp_d10, 35);
        assert_eq!(before, w.total_h2o_mu());
        w.step_tick(None).unwrap();
        assert!(w.get_cell(5, 0).unwrap().ice_mu > 0);
    }

    #[test]
    fn encodes_midflight_replays_and_rejects_bad_envelopes_without_mutation() {
        let mut w = world();
        let mut state = Skyfronts::new(16).unwrap();
        for x in 0..MAX_FRONTS as u16 {
            state
                .cast(FrontSpec {
                    x,
                    y: 10,
                    ..spec(FrontKind::Rain)
                })
                .unwrap();
        }
        let untouched = state.encode();
        assert_eq!(state.cast(spec(FrontKind::Rain)), Err(FrontError::Capacity));
        assert_eq!(
            state.plan_step(2, |_, _| None).unwrap_err(),
            FrontError::Tick
        );
        assert_eq!(
            state.plan_step(1, |_, _| None).unwrap_err(),
            FrontError::MissingCell
        );
        assert_eq!(state.encode(), untouched);
        state = apply(plan(&state, &w, 1), &mut w);
        let encoded = state.encode();
        assert_eq!(encoded.len(), MAX_BYTES);
        let resumed = Skyfronts::decode(&encoded).unwrap();
        assert_eq!(resumed.encode(), encoded);
        let a = plan(&state, &w, 2);
        let b = plan(&resumed, &w, 2);
        assert_eq!(a.edits, b.edits);
        assert_eq!(a.receipts, b.receipts);
        assert_eq!(a.next.encode(), b.next.encode());
        let mut altered = encoded;
        altered[HEADER + 9] = 5;
        assert_eq!(Skyfronts::decode(&altered), Err(FrontError::Checksum));
        let end = altered.len() - CRC;
        let repaired = crc32_ieee(&altered[..end]).to_le_bytes();
        altered[end..].copy_from_slice(&repaired);
        assert_eq!(Skyfronts::decode(&altered), Err(FrontError::Encoding));
    }
}
