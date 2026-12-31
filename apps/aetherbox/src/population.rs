//! Optional large-population authority. A World selecting this backend must not
//! also step the small Bestiary. Every row is an actual independently keyed
//! creature; LOD never aggregates or destroys identities.
use crate::bestiary::Kind;
use eidolith::entropy::{EntropyCell, EntropyMaterial};
use eidolith_ethelia::{
    blueprint::{
        CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism,
        RegionalEnvironment,
    },
    taxonomy::{mix64, EtheliaSeedKey},
};
use std::collections::BTreeSet;

pub const MAX_POPULATION: usize = 12_000;
pub const MAX_ADVANCED_PER_TICK: usize = 192;
pub const MAX_PROBES_PER_TICK: usize = MAX_ADVANCED_PER_TICK * 3;
const NEAR_SHARE: usize = 144;
const TILE_CAPACITY: usize = 3;
const EMPTY: u16 = u16::MAX;
const REGION_SIDE: u16 = 16;
const WIDE_OWNER_SIDE: u16 = 256;
const RECORD: usize = 13;
const MAX_AGE: u16 = 960;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Lod {
    Dormant = 0,
    Broad = 1,
    Local = 2,
    Detail = 3,
}

impl Lod {
    fn from_byte(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Dormant),
            1 => Some(Self::Broad),
            2 => Some(Self::Local),
            3 => Some(Self::Detail),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopulationError {
    Bounds,
    Capacity,
    UnsafeHabitat,
    Occupied,
    InvalidSnapshot,
}
impl std::fmt::Display for PopulationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for PopulationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorView {
    pub id: u32,
    pub kind: Kind,
    pub x: u16,
    pub y: u16,
    pub age_ticks: u16,
    pub energy: u16,
    pub health: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PopulationReport {
    pub probed: usize,
    pub advanced: usize,
    pub moved: usize,
    pub fed: usize,
    pub hunted: usize,
    pub died: usize,
}

struct RowInit {
    kind: Kind,
    position: (u16, u16),
    birth_region: u8,
    age: u16,
    energy: u16,
    health: u8,
    adult: bool,
}

pub struct Population {
    seed: u64,
    side: u16,
    regions_wide: usize,
    tick: u64,
    live: usize,
    // These rows are authoritative, never shuffled, compacted or reused.
    kind: Vec<Kind>,
    origin_region: Vec<u8>,
    x: Vec<u16>,
    y: Vec<u16>,
    age: Vec<u16>,
    energy: Vec<u16>,
    health: Vec<u8>,
    adult: Vec<bool>,
    gait: Vec<u8>,
    thermal: Vec<i16>,
    // Occupancy and membership are canonical stable-ID indexes derived from
    // live rows. Per-region scheduling cursors are persisted, not derived.
    tiles: Vec<[u16; TILE_CAPACITY]>,
    regions: Vec<BTreeSet<u16>>,
    next_rows: Vec<u16>,
    lod: Vec<Lod>,
    ring: [usize; 2],
}

impl Population {
    pub fn new(seed: u64, side: u16) -> Result<Self, PopulationError> {
        if !(16..=128).contains(&side) && side != WIDE_OWNER_SIDE {
            return Err(PopulationError::Bounds);
        }
        let wide = (usize::from(side) + usize::from(REGION_SIDE) - 1) / usize::from(REGION_SIDE);
        let count = wide * wide;
        // ABP1 stores immutable origin regions and ring positions in u8.
        // 256 bins are permitted (last index 255); no wrap on encode.
        if count > usize::from(u8::MAX) + 1 {
            return Err(PopulationError::Bounds);
        }
        Ok(Self {
            seed,
            side,
            regions_wide: wide,
            tick: 0,
            live: 0,
            kind: vec![],
            origin_region: vec![],
            x: vec![],
            y: vec![],
            age: vec![],
            energy: vec![],
            health: vec![],
            adult: vec![],
            gait: vec![],
            thermal: vec![],
            tiles: vec![[EMPTY; TILE_CAPACITY]; usize::from(side).pow(2)],
            regions: (0..count).map(|_| BTreeSet::new()).collect(),
            next_rows: vec![0; count],
            lod: vec![Lod::Broad; count],
            ring: [0, 0],
        })
    }

    pub fn len(&self) -> usize {
        self.live
    }
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }
    pub fn assigned_rows(&self) -> usize {
        self.kind.len()
    }

    pub fn actor(&self, id: u32) -> Option<ActorView> {
        let row = usize::try_from(id.checked_sub(1)?).ok()?;
        let health = *self.health.get(row)?;
        Some(ActorView {
            id,
            kind: self.kind[row],
            x: self.x[row],
            y: self.y[row],
            age_ticks: self.age[row],
            energy: self.energy[row],
            health,
        })
    }

    pub fn expressed(&self, id: u32) -> Option<ExpressedOrganism> {
        let row = usize::try_from(id.checked_sub(1)?).ok()?;
        Some(express(
            self.seed,
            self.regions_wide,
            *self.origin_region.get(row)?,
            *self.kind.get(row)?,
            row,
            *self.adult.get(row)?,
        ))
    }

    /// Indexed visible actors; cost is proportional to regions/rows queried.
    pub fn region_actors(&self, rx: u8, ry: u8) -> Option<impl Iterator<Item = ActorView> + '_> {
        let i = self.region_index(rx, ry)?;
        Some(
            self.regions[i]
                .iter()
                .filter_map(|&row| self.actor(u32::from(row) + 1)),
        )
    }

    pub fn set_region_lod(&mut self, rx: u8, ry: u8, lod: Lod) -> Result<(), PopulationError> {
        let i = self.region_index(rx, ry).ok_or(PopulationError::Bounds)?;
        self.lod[i] = lod;
        Ok(())
    }

    fn region_index(&self, rx: u8, ry: u8) -> Option<usize> {
        (usize::from(rx) < self.regions_wide && usize::from(ry) < self.regions_wide)
            .then_some(usize::from(ry) * self.regions_wide + usize::from(rx))
    }

    fn region_at(&self, x: u16, y: u16) -> usize {
        usize::from(y / REGION_SIDE) * self.regions_wide + usize::from(x / REGION_SIDE)
    }

    fn tile(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.side) + usize::from(x)
    }

    fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.side && y < self.side
    }

    pub fn spawn(
        &mut self,
        kind: Kind,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<u32, PopulationError> {
        if !self.in_bounds(x, y) {
            return Err(PopulationError::Bounds);
        }
        if self.assigned_rows() >= MAX_POPULATION {
            return Err(PopulationError::Capacity);
        }
        if !kind.suitable(cell) {
            return Err(PopulationError::UnsafeHabitat);
        }
        if self.tiles[self.tile(x, y)][TILE_CAPACITY - 1] != EMPTY {
            return Err(PopulationError::Occupied);
        }
        let row = self.assigned_rows();
        self.push_row(RowInit {
            kind,
            position: (x, y),
            birth_region: self.region_at(x, y) as u8,
            age: 96,
            energy: 640,
            health: 100,
            adult: true,
        });
        Ok(row as u32 + 1)
    }

    /// One bounded explicit bootstrap, before a World's first gameplay tick.
    /// Returns the actually admitted count; sparse maps may be far below target.
    pub fn seed_from_surface(
        &mut self,
        target: usize,
        mut lookup: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> Result<usize, PopulationError> {
        if self.tick != 0 || self.assigned_rows() != 0 || target > MAX_POPULATION {
            return Err(PopulationError::Capacity);
        }
        let size = usize::from(self.side);
        let mut tiles: Vec<_> = (0..size * size).collect();
        tiles.sort_unstable_by_key(|&tile| (mix64(self.seed ^ tile as u64 ^ 0xa038_d8f7), tile));
        let mut cells = Vec::with_capacity(tiles.len());
        for tile in tiles {
            let x = (tile % size) as u16;
            let y = (tile / size) as u16;
            if let Some(cell) = lookup(x, y) {
                cells.push((tile, x, y, cell));
            }
        }
        // Spread over the world before filling second/third occupancy slots.
        for layer in 0..TILE_CAPACITY {
            for &(tile, x, y, cell) in &cells {
                if self.live >= target {
                    return Ok(self.live);
                }
                let start = (mix64(self.seed ^ tile as u64 ^ mix64(layer as u64))
                    % Kind::ALL.len() as u64) as usize;
                if let Some(kind) = (0..Kind::ALL.len())
                    .map(|n| Kind::ALL[(start + n) % Kind::ALL.len()])
                    .find(|&kind| kind.suitable(cell))
                {
                    self.spawn(kind, x, y, cell)?;
                }
            }
        }
        Ok(self.live)
    }

    fn push_row(&mut self, init: RowInit) {
        let RowInit {
            kind,
            position: (x, y),
            birth_region,
            age,
            energy,
            health,
            adult,
        } = init;
        let row = self.assigned_rows();
        let org = express(self.seed, self.regions_wide, birth_region, kind, row, adult);
        self.kind.push(kind);
        self.origin_region.push(birth_region);
        self.x.push(x);
        self.y.push(y);
        self.age.push(age);
        self.energy.push(energy);
        self.health.push(health);
        self.adult.push(adult);
        self.gait
            .push((4.1 - org.stride_freq_hz).ceil().clamp(1.0, 4.0) as u8);
        self.thermal
            .push((org.thermal_optimum_c * 10.0).round() as i16);
        if health > 0 {
            self.index_add(row as u16, x, y);
            self.live += 1;
        }
    }

    fn index_add(&mut self, row: u16, x: u16, y: u16) {
        let i = self.tile(x, y);
        let ids = &mut self.tiles[i];
        let pos = ids
            .iter()
            .position(|&id| id == EMPTY)
            .expect("bounded tile capacity");
        ids[pos] = row;
        ids.sort_unstable();
        let region = self.region_at(x, y);
        self.regions[region].insert(row);
    }

    fn index_remove(&mut self, row: u16, x: u16, y: u16) {
        let i = self.tile(x, y);
        let ids = &mut self.tiles[i];
        let pos = ids
            .iter()
            .position(|&id| id == row)
            .expect("live indexed row");
        ids[pos] = EMPTY;
        ids.sort_unstable();
        let region = self.region_at(x, y);
        self.regions[region].remove(&row);
    }

    fn kill(&mut self, row: usize) {
        self.index_remove(row as u16, self.x[row], self.y[row]);
        self.health[row] = 0;
        self.live -= 1;
    }

    /// Stable region round-robin: local/detail have the preferred share;
    /// Broad always reserves capacity. Dormant records are frozen verbatim.
    /// Candidate probes and actual stepping both have explicit hard caps.
    pub fn step(
        &mut self,
        tick: u64,
        mut lookup: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> PopulationReport {
        let mut report = PopulationReport::default();
        if tick <= self.tick {
            return report;
        }
        self.tick = tick;
        let mut seen = BTreeSet::new();
        let near: Vec<_> = self
            .lod
            .iter()
            .enumerate()
            .filter_map(|(i, lod)| {
                (matches!(lod, Lod::Local | Lod::Detail) && !self.regions[i].is_empty())
                    .then_some(i)
            })
            .collect();
        let broad: Vec<_> = self
            .lod
            .iter()
            .enumerate()
            .filter_map(|(i, lod)| (*lod == Lod::Broad && !self.regions[i].is_empty()).then_some(i))
            .collect();
        let quotas = match (near.is_empty(), broad.is_empty()) {
            (true, true) => [0, 0],
            (true, false) => [0, MAX_ADVANCED_PER_TICK],
            (false, true) => [MAX_ADVANCED_PER_TICK, 0],
            _ => [NEAR_SHARE, MAX_ADVANCED_PER_TICK - NEAR_SHARE],
        };
        for (lane, indices) in [near, broad].into_iter().enumerate() {
            let quota = quotas[lane];
            let mut actual = 0;
            let probes_before = report.probed;
            while actual < quota && report.probed - probes_before < quota * 3 {
                let i = indices[self.ring[lane] % indices.len()];
                self.ring[lane] = (self.ring[lane] + 1) % indices.len();
                report.probed += 1;
                let members = &self.regions[i];
                let Some(row) = members
                    .range(self.next_rows[i]..)
                    .next()
                    .or_else(|| members.first())
                    .copied()
                else {
                    continue;
                };
                self.next_rows[i] = row + 1;
                if !seen.insert(row) {
                    continue;
                }
                actual += 1;
                report.advanced += 1;
                self.advance_row(usize::from(row), tick, &mut lookup, &mut report);
            }
        }
        report
    }

    fn advance_row(
        &mut self,
        row: usize,
        tick: u64,
        lookup: &mut impl FnMut(u16, u16) -> Option<EntropyCell>,
        report: &mut PopulationReport,
    ) {
        self.age[row] = self.age[row].saturating_add(1);
        if self.age[row] >= MAX_AGE {
            self.kill(row);
            report.died += 1;
            return;
        }
        let kind = self.kind[row];
        let pos = (self.x[row], self.y[row]);
        let mut habitat = lookup(pos.0, pos.1);
        let rank = mix64(self.seed ^ 0xd02c_ea11 ^ mix64(row as u64 + 1) ^ mix64(tick));
        if !habitat.is_some_and(|c| traversable(kind, c))
            || mix64(rank ^ 19) % u64::from(self.gait[row]) == 0
        {
            let p = neighbors(pos, self.side)
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(n, (x, y))| {
                    if self.tiles[self.tile(x, y)][TILE_CAPACITY - 1] != EMPTY {
                        return None;
                    }
                    let cell = lookup(x, y)?;
                    if !traversable(kind, cell) {
                        return None;
                    }
                    let favorable = habitat_credit(kind, cell, tick).min(30);
                    let thermal = thermal_score(self.thermal[row], cell);
                    let score =
                        i32::from(favorable) + thermal + (mix64(rank ^ n as u64) % 24) as i32;
                    Some((score, x, y, cell))
                })
                .max_by_key(|(n, x, y, _)| (*n, std::cmp::Reverse((*x, *y))));
            if let Some((_, x, y, cell)) = p {
                self.index_remove(row as u16, pos.0, pos.1);
                self.index_add(row as u16, x, y);
                self.x[row] = x;
                self.y[row] = y;
                habitat = Some(cell);
                report.moved += 1;
            }
        }
        if let Some(cell) = habitat.filter(|c| traversable(kind, *c)) {
            self.energy[row] = self.energy[row].saturating_sub(8);
            let credit = habitat_credit(kind, cell, tick);
            if credit > 0 && thermal_score(self.thermal[row], cell) > 0 && mix64(rank ^ 31) % 3 == 0
            {
                self.energy[row] = (self.energy[row] + credit).min(1000);
                report.fed += 1;
            }
            if kind == Kind::GloomStalker && self.energy[row] < 620 {
                let tile = self.tile(self.x[row], self.y[row]);
                // Same-tile contact only; no across-water predation or deferred kills.
                let prey = self.tiles[tile]
                    .into_iter()
                    .filter(|&id| id != EMPTY)
                    .map(usize::from)
                    .find(|&other| {
                        matches!(self.kind[other], Kind::VerdantStag | Kind::LanternMycelith)
                            && traversable(self.kind[other], cell)
                    });
                if let Some(prey) = prey {
                    self.kill(prey);
                    self.energy[row] = (self.energy[row] + 260).min(1000);
                    report.died += 1;
                    report.hunted += 1;
                }
            }
            if self.energy[row] == 0 {
                self.health[row] = self.health[row].saturating_sub(5);
            }
        } else {
            self.energy[row] = self.energy[row].saturating_sub(34);
            self.health[row] = self.health[row].saturating_sub(9);
        }
        if self.health[row] == 0 {
            self.kill(row);
            report.died += 1;
        }
    }
}

fn neighbors((x, y): (u16, u16), side: u16) -> [Option<(u16, u16)>; 4] {
    [
        x.checked_sub(1).map(|v| (v, y)),
        x.checked_add(1).filter(|&v| v < side).map(|v| (v, y)),
        y.checked_sub(1).map(|v| (x, v)),
        y.checked_add(1).filter(|&v| v < side).map(|v| (x, v)),
    ]
}

fn express(
    seed: u64,
    wide: usize,
    origin: u8,
    kind: Kind,
    row: usize,
    adult: bool,
) -> ExpressedOrganism {
    let (kingdom, plan, _) = kind.template();
    let mut env = RegionalEnvironment::default();
    if kind == Kind::AbyssShoal {
        env.moisture = 0.88;
        env.light_level = 0.38;
    }
    if kind == Kind::CrystalGrazer {
        env.crystal_density = 0.72;
    }
    let key = EtheliaSeedKey::for_species(
        seed,
        (usize::from(origin) % wide) as i32,
        (usize::from(origin) / wide) as i32,
        kind as u32,
    )
    .for_individual(row as u64 + 1);
    ExpressedOrganism::from_blueprint(CreatureBlueprint::generate(
        key,
        kingdom,
        plan,
        if adult {
            DevelopmentalStage::MatureAdult
        } else {
            DevelopmentalStage::Hatchling
        },
        env,
        DiscoveryTuning::default(),
        None,
    ))
}

fn traversable(kind: Kind, c: EntropyCell) -> bool {
    c.material.is_solid()
        && !c.burning
        && c.lava_mu == 0
        && (-650..=700).contains(&c.temp_d10)
        && match kind {
            Kind::AbyssShoal => c.water_mu >= 180 && c.ice_mu < 100,
            Kind::AetherDrift => c.water_mu <= 220,
            _ => c.water_mu <= 80,
        }
}

fn thermal_score(optimum: i16, cell: EntropyCell) -> i32 {
    (230 - (i32::from(optimum) - i32::from(cell.temp_d10)).abs()).max(0) / 4
}

fn habitat_credit(kind: Kind, cell: EntropyCell, tick: u64) -> u16 {
    match kind {
        Kind::VerdantStag if cell.vegetation_mu >= 100 => 42,
        Kind::LanternMycelith
            if cell.soil_moisture_mu >= 350
                && matches!(
                    cell.material,
                    EntropyMaterial::Soil | EntropyMaterial::Timber
                ) =>
        {
            44
        }
        Kind::AbyssShoal if cell.soil_moisture_mu >= 300 || cell.vegetation_mu > 0 => 44,
        Kind::CrystalGrazer if cell.material.is_foundation() && cell.durability >= 300 => 46,
        Kind::AetherDrift if tick % 96 < 56 && cell.water_mu <= 180 => 65,
        _ => 0,
    }
}

impl Population {
    /// ABP1 stores the per-ID rows and scheduler cursors, not lossy aggregate
    /// counts. Derived indexes and phenotype caches are rebuilt upon load.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(26 + 3 * self.lod.len() + RECORD * self.assigned_rows());
        out.extend_from_slice(b"ABP1");
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&(self.assigned_rows() as u16).to_le_bytes());
        out.extend_from_slice(&[self.ring[0] as u8, self.ring[1] as u8]);
        for (&lod, &next) in self.lod.iter().zip(&self.next_rows) {
            out.push(lod as u8);
            out.extend_from_slice(&next.to_le_bytes());
        }
        for row in 0..self.assigned_rows() {
            out.extend_from_slice(&[self.kind[row] as u8, self.origin_region[row]]);
            for value in [self.x[row], self.y[row], self.age[row], self.energy[row]] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&[self.health[row], u8::from(self.adult[row]), 0]);
        }
        out
    }

    pub fn decode(bytes: &[u8], seed: u64, side: u16) -> Result<Self, PopulationError> {
        let invalid = PopulationError::InvalidSnapshot;
        let mut world = Self::new(seed, side)?;
        if bytes.len() < 26
            || &bytes[..4] != b"ABP1"
            || u64::from_le_bytes(bytes[4..12].try_into().map_err(|_| invalid)?) != seed
            || u16::from_le_bytes(bytes[12..14].try_into().map_err(|_| invalid)?) != side
        {
            return Err(invalid);
        }
        world.tick = u64::from_le_bytes(bytes[14..22].try_into().map_err(|_| invalid)?);
        let count = usize::from(u16::from_le_bytes([bytes[22], bytes[23]]));
        let region_count = world.lod.len();
        let at = 26 + 3 * region_count;
        if count > MAX_POPULATION || bytes.len() != at + count * RECORD {
            return Err(invalid);
        }
        world.ring = [usize::from(bytes[24]), usize::from(bytes[25])];
        if world.ring.into_iter().any(|v| v >= region_count) {
            return Err(invalid);
        }
        for (i, data) in bytes[26..at].chunks_exact(3).enumerate() {
            let next = u16::from_le_bytes([data[1], data[2]]);
            if usize::from(next) > count {
                return Err(invalid);
            }
            world.lod[i] = Lod::from_byte(data[0]).ok_or(invalid)?;
            world.next_rows[i] = next;
        }
        for row in bytes[at..].chunks_exact(RECORD) {
            let kind = Kind::from_byte(row[0]).ok_or(invalid)?;
            let birth_region = row[1];
            let get = |i| u16::from_le_bytes([row[i], row[i + 1]]);
            let (x, y, age, energy) = (get(2), get(4), get(6), get(8));
            let health = row[10];
            let adult = match row[11] {
                0 => false,
                1 => true,
                _ => return Err(invalid),
            };
            if usize::from(birth_region) >= region_count
                || !world.in_bounds(x, y)
                || age > MAX_AGE
                || (health > 0 && age == MAX_AGE)
                || energy > 1000
                || health > 100
                || row[12] != 0
                || (health > 0 && world.tiles[world.tile(x, y)][TILE_CAPACITY - 1] != EMPTY)
            {
                return Err(invalid);
            }
            world.push_row(RowInit {
                kind,
                position: (x, y),
                birth_region,
                age,
                energy,
                health,
                adult,
            });
        }
        Ok(world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meadow() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            temp_d10: 185,
            vegetation_mu: 475,
            soil_moisture_mu: 700,
            ..EntropyCell::default()
        }
    }
    fn floor(x: u16, y: u16) -> Option<EntropyCell> {
        let cell = meadow();
        let x = x / 16;
        let y = y / 16;
        Some(match (x + y) % 4 {
            0 => cell,
            1 => EntropyCell {
                water_mu: 480,
                ..cell
            },
            2 => EntropyCell {
                material: EntropyMaterial::Stone,
                ..cell
            },
            _ => EntropyCell {
                elevation_cm: 1200,
                ..cell
            },
        })
    }

    #[test]
    fn ten_thousand_individuals_are_indexed_and_actually_step_inside_budgets() {
        let mut world = Population::new(923, 64).unwrap();
        assert_eq!(world.seed_from_surface(10_000, floor), Ok(10_000));
        assert_eq!(world.assigned_rows(), 10_000);
        let first = world.expressed(1).unwrap().blueprint.to_compact_bytes();
        let last = world
            .expressed(10_000)
            .unwrap()
            .blueprint
            .to_compact_bytes();
        assert_ne!(first, last);
        for y in 0..4 {
            for x in 0..4 {
                world.set_region_lod(x, y, Lod::Local).unwrap();
            }
        }
        let mut moves = 0;
        let mut processing = 0;
        for tick in 1..=84 {
            let mut reads = 0;
            let report = world.step(tick, |x, y| {
                reads += 1;
                floor(x, y)
            });
            assert!(
                report.advanced <= MAX_ADVANCED_PER_TICK && report.probed <= MAX_PROBES_PER_TICK
            );
            assert!(reads <= 5 * report.advanced);
            moves += report.moved;
            processing += report.advanced;
        }
        let touched = (1..=10_000)
            .filter(|&id| world.actor(id).unwrap().age_ticks > 96)
            .count();
        assert_eq!(touched, 10_000);
        assert!(moves > 3000 && processing >= 10_000);
        assert_eq!(
            world.expressed(1).unwrap().blueprint.to_compact_bytes(),
            first
        );
        assert_eq!(
            world
                .expressed(10_000)
                .unwrap()
                .blueprint
                .to_compact_bytes(),
            last
        );
        let bytes = world.encode();
        let reopened = Population::decode(&bytes, 923, 64).unwrap();
        assert_eq!(bytes, reopened.encode());
        assert_eq!(reopened.assigned_rows(), 10_000);
        eprintln!(
            "10k actual rows: processed={processing}, moved={moves}, alive={}, canonical_bytes={}",
            world.len(),
            bytes.len()
        );
    }

    #[test]
    fn ten_thousand_live_after_sustained_safe_schooling() {
        let mut world = Population::new(924, 64).unwrap();
        let water = |_, _| {
            Some(EntropyCell {
                water_mu: 650,
                ..meadow()
            })
        };
        assert_eq!(world.seed_from_surface(10_016, water), Ok(10_016));
        // Broad mode exercises the deterministic background fair-sharing lane;
        // the whole registry is living, but never all individually stepped at once.
        let mut durations = Vec::new();
        let mut moved = 0;
        for tick in 1..=96 {
            let start = std::time::Instant::now();
            let report = world.step(tick, water);
            durations.push(start.elapsed());
            assert!(
                report.advanced <= MAX_ADVANCED_PER_TICK && report.probed <= MAX_PROBES_PER_TICK
            );
            assert_eq!(world.len(), 10_016);
            moved += report.moved;
        }
        assert!((1..=10_016).all(|id| world.actor(id).unwrap().age_ticks > 96));
        assert!(moved > 1000);
        durations.sort_unstable();
        let n = durations.len();
        eprintln!(
            "sustained live={}, moved={}, host debug p95={:.1}us",
            world.len(),
            moved,
            durations[(n - 1) * 95 / 100].as_secs_f64() * 1e6
        );
    }

    #[test]
    fn all_lods_preserve_per_id_state_and_cold_continuation() {
        let mut world = Population::new(29, 32).unwrap();
        world.seed_from_surface(400, floor).unwrap();
        let id = world.region_actors(0, 0).unwrap().next().unwrap().id;
        let original = world.actor(id).unwrap();
        let genome = world.expressed(id).unwrap().blueprint.to_compact_bytes();
        world.set_region_lod(0, 0, Lod::Dormant).unwrap();
        for tick in 1..=5 {
            world.step(tick, floor);
        }
        assert_eq!(world.actor(id).unwrap(), original);
        for lod in [
            Lod::Broad,
            Lod::Local,
            Lod::Detail,
            Lod::Dormant,
            Lod::Detail,
        ] {
            world.set_region_lod(0, 0, lod).unwrap();
            assert_eq!(
                world.expressed(id).unwrap().blueprint.to_compact_bytes(),
                genome
            );
        }
        let mut cold = Population::decode(&world.encode(), 29, 32).unwrap();
        for tick in 6..=15 {
            assert_eq!(world.step(tick, floor), cold.step(tick, floor));
            assert_eq!(world.encode(), cold.encode());
        }
        assert!(world.actor(id).unwrap().age_ticks > 96);
    }

    #[test]
    fn permanent_donor_loss_and_no_false_bootstrap_on_unsuitable_maps() {
        let mut world = Population::new(42, 32).unwrap();
        let fish = EntropyCell {
            water_mu: 420,
            ..meadow()
        };
        let id = world.spawn(Kind::AbyssShoal, 4, 4, fish).unwrap();
        let genome = world.expressed(id).unwrap().blueprint.to_compact_bytes();
        for tick in 1..=16 {
            world.step(tick, |_, _| Some(meadow()));
        }
        assert!(world.is_empty());
        assert_eq!(world.actor(id).unwrap().health, 0);
        let mut restored = Population::decode(&world.encode(), 42, 32).unwrap();
        for tick in 17..=20 {
            assert_eq!(
                restored.step(tick, |_, _| Some(fish)),
                PopulationReport::default()
            );
        }
        assert!(restored.is_empty());
        assert_eq!(
            restored.expressed(id).unwrap().blueprint.to_compact_bytes(),
            genome
        );
        assert_ne!(restored.spawn(Kind::AbyssShoal, 4, 4, fish).unwrap(), id);

        let mut air = Population::new(42, 32).unwrap();
        assert_eq!(
            air.seed_from_surface(300, |_, _| Some(EntropyCell::default())),
            Ok(0)
        );
        assert!(air.is_empty());
    }

    #[test]
    fn population_mode_cold_abj1_replays_ten_thousand_individuals_and_lod_controls() {
        use crate::{
            journal::{Command, Journal, Receipt},
            Preset, World,
        };
        let seed = 4507;
        let side = 64;
        let preset = Preset::BoxWorld;
        let mut session = World::new(seed, preset, side).unwrap();
        assert!(session.population().is_none());
        assert!(session.set_population_lod(0, 0, Lod::Local).is_err());
        let mut journal = Journal::new(seed, preset, side).unwrap();
        assert_eq!(
            journal
                .commit(&mut session, Command::Populate { requested: 10_000 })
                .unwrap(),
            Receipt::Populated(10_000)
        );
        assert_eq!(session.population().unwrap().assigned_rows(), 10_000);
        assert_eq!(session.bestiary().individuals().len(), 0);
        let as_started = journal.encode();
        assert!(journal
            .commit(&mut session, Command::Populate { requested: 10_000 })
            .is_err());
        assert_eq!(journal.encode(), as_started);
        let candidates: Vec<_> = session
            .population()
            .unwrap()
            .region_actors(1, 1)
            .unwrap()
            .collect();
        assert!(!candidates.is_empty());
        assert_eq!(
            journal
                .commit(
                    &mut session,
                    Command::PopulationLod {
                        rx: 1,
                        ry: 1,
                        lod: Lod::Dormant
                    }
                )
                .unwrap(),
            Receipt::LodSet
        );
        for _ in 0..4 {
            journal.advance(&mut session).unwrap();
        }
        let dead_or_dormant = candidates
            .iter()
            .filter(|old| {
                session
                    .population()
                    .unwrap()
                    .actor(old.id)
                    .is_some_and(|now| now.health == 0 || now == **old)
            })
            .count();
        assert_eq!(dead_or_dormant, candidates.len());
        let state_before_activation = session.canonical_bytes().unwrap();
        assert_eq!(
            journal
                .commit(
                    &mut session,
                    Command::PopulationLod {
                        rx: 1,
                        ry: 1,
                        lod: Lod::Detail
                    }
                )
                .unwrap(),
            Receipt::LodSet
        );
        let mut advanced = 0;
        for _ in 0..12 {
            journal.advance(&mut session).unwrap();
            let report = session.population_report();
            assert!(report.advanced <= MAX_ADVANCED_PER_TICK);
            advanced += report.advanced;
        }
        assert!(advanced > 0);
        let living_progress = candidates.iter().any(|old| {
            session
                .population()
                .unwrap()
                .actor(old.id)
                .is_some_and(|now| now.health > 0 && now.age_ticks > old.age_ticks)
        });
        assert!(living_progress);
        assert_ne!(session.canonical_bytes().unwrap(), state_before_activation);
        let bytes = journal.encode();
        let (mut cold_log, mut cold) = Journal::reopen(&bytes).unwrap();
        assert_eq!(cold_log.encode(), bytes);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            session.canonical_bytes().unwrap()
        );
        assert_eq!(cold.population().unwrap().assigned_rows(), 10_000);
        assert_eq!(cold.bestiary().individuals().len(), 0);
        for _ in 0..3 {
            journal.advance(&mut session).unwrap();
            cold_log.advance(&mut cold).unwrap();
            assert_eq!(cold.population_report(), session.population_report());
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                session.canonical_bytes().unwrap()
            );
        }
    }

    #[test]
    fn wide_owner_region_255_keeps_actual_id_and_cold_ring_wrap_is_exact() {
        let seed = 4507;
        let mut warm = Population::new(seed, 256).unwrap();
        for ry in 0..16u16 {
            for rx in 0..16u16 {
                let (x, y) = if (rx, ry) == (15, 15) {
                    (255, 255)
                } else {
                    (rx * 16 + 7, ry * 16 + 7)
                };
                warm.spawn(Kind::VerdantStag, x, y, meadow()).unwrap();
            }
        }
        for side in [129, 255, 257, u16::MAX] {
            assert!(matches!(
                Population::new(seed, side),
                Err(PopulationError::Bounds)
            ));
        }
        assert_eq!(
            warm.spawn(Kind::VerdantStag, 256, 255, meadow()),
            Err(PopulationError::Bounds)
        );
        assert_eq!(
            warm.set_region_lod(16, 15, Lod::Detail),
            Err(PopulationError::Bounds)
        );
        let last = warm.region_actors(15, 15).unwrap().next().unwrap();
        assert_eq!((last.id, last.x, last.y), (256, 255, 255));
        let inherited = warm.expressed(last.id).unwrap().blueprint;
        assert_eq!((inherited.key.region_x, inherited.key.region_y), (15, 15));
        let first = warm.step(1, |_, _| Some(meadow()));
        assert_eq!(first.advanced, MAX_ADVANCED_PER_TICK);
        assert_eq!(warm.ring[1], 192);
        assert_eq!(
            warm.step(2, |_, _| Some(meadow())).advanced,
            MAX_ADVANCED_PER_TICK
        );
        assert_eq!(warm.ring[1], 128, "natural 256-bin ring has wrapped");

        // Boundary fixture for the legal last representable cursor; normal
        // fixed quotas above advance in multiples of 192.
        warm.ring[1] = 255;
        let bytes = warm.encode();
        assert_eq!(bytes[25], u8::MAX);
        assert_eq!(bytes[26 + 3 * 256 + RECORD * 255 + 1], u8::MAX);
        let mut cold = Population::decode(&bytes, seed, 256).unwrap();
        assert_eq!(cold.encode(), bytes);
        assert_eq!(cold.expressed(last.id).unwrap().blueprint, inherited);
        assert_eq!(cold.actor(last.id), warm.actor(last.id));

        for r in [&mut warm, &mut cold] {
            r.set_region_lod(15, 15, Lod::Dormant).unwrap();
        }
        let age_before = warm.actor(last.id).unwrap().age_ticks;
        let report = warm.step(3, |_, _| Some(meadow()));
        assert_eq!(report, cold.step(3, |_, _| Some(meadow())));
        assert_eq!(warm.actor(last.id).unwrap().age_ticks, age_before);
        for r in [&mut warm, &mut cold] {
            r.set_region_lod(15, 15, Lod::Detail).unwrap();
        }
        for tick in 4..=7 {
            let report = warm.step(tick, |_, _| Some(meadow()));
            assert_eq!(report, cold.step(tick, |_, _| Some(meadow())));
            assert!(
                report.advanced <= MAX_ADVANCED_PER_TICK && report.probed <= MAX_PROBES_PER_TICK
            );
            assert_eq!(warm.encode(), cold.encode());
            for id in [1, 128, last.id] {
                assert_eq!(warm.actor(id), cold.actor(id));
            }
        }
        assert!(warm.actor(last.id).unwrap().age_ticks > age_before);
        assert_eq!(warm.expressed(last.id).unwrap().blueprint, inherited);
    }
}
