//! Optional small live roster for curated, nonbaseline ETHELIA taxa.
//! No aggregate lab counts or generated art are represented as live actors.
use crate::bestiary::{generate_procedural_specimen, BiomeProfile};
use eidolith::entropy::EntropyCell;
use eidolith_ethelia::{
    blueprint::{
        CreatureBlueprint, DevelopmentalStage, DietKind, ExpressedOrganism, ETH1_RECORD_BYTES,
    },
    taxonomy::{mix64, BodyPlan, KingdomId},
};
use std::collections::BTreeMap;

pub const MAX_EXOTICS: usize = 24;
const HEADER: usize = 28;
const ROW: usize = 14 + ETH1_RECORD_BYTES;
const MAX_ENERGY: u16 = 1_000;
const MAX_HEALTH: u8 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Recipe {
    CanopySkimmer,
    MireJelly,
    QuartzSerpent,
    AbyssLantern,
    CinderShell,
    Suncrest,
}

impl Recipe {
    pub const ALL: [Self; 6] = [
        Self::CanopySkimmer,
        Self::MireJelly,
        Self::QuartzSerpent,
        Self::AbyssLantern,
        Self::CinderShell,
        Self::Suncrest,
    ];

    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.get(usize::from(byte)).copied()
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::CanopySkimmer => "Canopy Skimmer",
            Self::MireJelly => "Mire Jelly",
            Self::QuartzSerpent => "Quartz Serpent",
            Self::AbyssLantern => "Abyss Lantern",
            Self::CinderShell => "Cinder Shell",
            Self::Suncrest => "Suncrest",
        }
    }

    pub const fn template(self) -> (BiomeProfile, KingdomId, BodyPlan, DietKind) {
        use BiomeProfile::*;
        use BodyPlan::*;
        use KingdomId::*;
        match self {
            Self::CanopySkimmer => (
                TemperateCanopy,
                VerdantWoodlands,
                AvianWinged,
                DietKind::Pollinator,
            ),
            Self::MireJelly => (
                DampForestFloor,
                BioluminescentFungal,
                GelatinousAmoeboid,
                DietKind::MycoCultivator,
            ),
            Self::QuartzSerpent => (
                MineralShelf,
                CrystallineCaverns,
                SerpentineSegmented,
                DietKind::Lithovore,
            ),
            Self::AbyssLantern => (
                OpenWater,
                OceanicAbyssal,
                AerostatMedusa,
                DietKind::Herbivore,
            ),
            Self::CinderShell => (
                CooledVolcanic,
                VolcanicExtreme,
                ArmoredCarapace,
                DietKind::Lithovore,
            ),
            Self::Suncrest => (
                SunlitHighland,
                CelestialFloating,
                AvianWinged,
                DietKind::SolarResonator,
            ),
        }
    }

    pub fn admits(self, cell: EntropyCell) -> bool {
        self.template().0.admits(cell)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtraError {
    Bounds,
    Capacity,
    Occupied,
    Unsuitable,
    Unsupported,
    InvalidSnapshot,
}

impl std::fmt::Display for ExtraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ExtraError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Exotic {
    pub id: u32,
    pub recipe: Recipe,
    pub x: u16,
    pub y: u16,
    pub age_ticks: u16,
    pub energy: u16,
    pub health: u8,
    organism: ExpressedOrganism,
}

impl Exotic {
    pub fn organism(&self) -> &ExpressedOrganism {
        &self.organism
    }

    fn livable(&self, cell: EntropyCell) -> bool {
        let optimum = (self.organism.thermal_optimum_c * 10.0).round() as i32;
        self.recipe.admits(cell) && (i32::from(cell.temp_d10) - optimum).abs() < 230
    }

    fn lifespan(&self) -> u16 {
        650 + (self.organism.blueprint.genome.lineage_id.0 % 180) as u16
    }

    /// Bounded local habitat support, not consumption of world material.
    fn habitat_credit(&self, cell: EntropyCell, tick: u64) -> u16 {
        match self.organism.diet {
            DietKind::Pollinator if cell.vegetation_mu >= 240 => 32,
            DietKind::MycoCultivator if cell.soil_moisture_mu >= 600 => 34,
            DietKind::Lithovore if cell.durability >= 300 => 31,
            DietKind::Herbivore if cell.water_mu >= 200 && cell.vegetation_mu >= 120 => 32,
            DietKind::SolarResonator if tick % 96 < 56 => 36,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExtraStep {
    pub advanced: usize,
    pub moved: usize,
    pub died: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtraFauna {
    seed: u64,
    side: u16,
    next_id: u32,
    last_tick: u64,
    entries: BTreeMap<u32, Exotic>,
}

impl ExtraFauna {
    pub fn new(seed: u64, side: u16) -> Self {
        Self {
            seed,
            side,
            next_id: 1,
            last_tick: 0,
            entries: BTreeMap::new(),
        }
    }

    pub fn individuals(&self) -> impl ExactSizeIterator<Item = &Exotic> {
        self.entries.values()
    }

    pub fn get(&self, id: u32) -> Option<&Exotic> {
        self.entries.get(&id)
    }

    pub fn spawn(
        &mut self,
        recipe: Recipe,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<u32, ExtraError> {
        if x >= self.side || y >= self.side {
            return Err(ExtraError::Bounds);
        }
        if self.entries.len() >= MAX_EXOTICS || self.next_id == u32::MAX {
            return Err(ExtraError::Capacity);
        }
        if self.entries.values().any(|c| (c.x, c.y) == (x, y)) {
            return Err(ExtraError::Occupied);
        }
        if !recipe.admits(cell) {
            return Err(ExtraError::Unsuitable);
        }
        let id = self.next_id;
        let (profile, kingdom, plan, diet) = recipe.template();
        let specimen =
            generate_procedural_specimen(self.seed, [x, y], id - 1, profile, kingdom, plan, cell)
                .map_err(|_| ExtraError::Unsupported)?;
        if specimen.organism.diet != diet {
            return Err(ExtraError::Unsupported);
        }
        let actor = Exotic {
            id,
            recipe,
            x,
            y,
            age_ticks: 96,
            energy: 640,
            health: MAX_HEALTH,
            organism: specimen.organism,
        };
        if !actor.livable(cell) {
            return Err(ExtraError::Unsuitable);
        }
        self.entries.insert(id, actor);
        self.next_id += 1;
        Ok(id)
    }

    /// At most five local tile reads per actor; explicitly single-layer.
    /// Flying and floating locomotion affect cadence, not physical altitude.
    pub fn step(
        &mut self,
        tick: u64,
        cell_at: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> ExtraStep {
        self.step_with_ruleset(tick, crate::Ruleset::V010, cell_at)
    }

    /// V020-gated behavior gives volcanic `CinderShell` thermal-gradient migration
    /// and chill slowdown without changing historical V010 saves.
    pub fn step_with_ruleset(
        &mut self,
        tick: u64,
        ruleset: crate::Ruleset,
        mut cell_at: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> ExtraStep {
        let mut report = ExtraStep::default();
        if tick <= self.last_tick {
            return report;
        }
        self.last_tick = tick;
        let mut occupied: std::collections::BTreeSet<_> =
            self.entries.values().map(|c| (c.x, c.y)).collect();
        self.entries.retain(|_, c| {
            report.advanced += 1;
            c.age_ticks = c.age_ticks.saturating_add(1);
            let old = (c.x, c.y);
            let max_age = c.lifespan();
            if c.age_ticks >= max_age {
                report.died += 1;
                occupied.remove(&old);
                return false;
            }
            let mut cell = cell_at(c.x, c.y);
            let base_cadence = (4.1 - c.organism.stride_freq_hz).ceil().clamp(1.0, 4.0) as u64;
            let v020_cinder = ruleset == crate::Ruleset::V020 && c.recipe == Recipe::CinderShell;
            let chilled = v020_cinder && cell.is_some_and(|t| t.temp_d10 < 140);
            let cooling = v020_cinder && cell.is_some_and(|t| t.temp_d10 < 240);
            let cadence = if chilled {
                base_cadence + 1
            } else {
                base_cadence
            };
            let stream =
                mix64(self.seed ^ mix64(u64::from(c.id)) ^ mix64(tick) ^ 0x5fd3_c07e_b235_18a5);
            let should_move = !cell.is_some_and(|tile| c.livable(tile))
                || cooling
                || stream % cadence == 0;
            if should_move {
                let choices = neighbors(c.x, c.y, self.side);
                if v020_cinder {
                    let best = choices
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter(|(_, pos)| !occupied.contains(pos))
                        .filter_map(|(idx, pos)| {
                            let candidate = cell_at(pos.0, pos.1)?;
                            if !c.livable(candidate) {
                                return None;
                            }
                            let current_temp = cell.map_or(0, |t| i32::from(t.temp_d10));
                            let cand_temp = i32::from(candidate.temp_d10);
                            // Prefer warmer dry volcanic stone when terrain is cooling.
                            let score = if cooling && cand_temp > current_temp {
                                cand_temp * 2 + 200
                            } else {
                                cand_temp
                            } + (mix64(stream ^ idx as u64) % 13) as i32;
                            Some((score, pos, candidate))
                        })
                        .max_by_key(|(score, pos, _)| (*score, std::cmp::Reverse(*pos)));
                    if let Some((_, pos, candidate)) = best {
                        occupied.remove(&old);
                        occupied.insert(pos);
                        (c.x, c.y) = pos;
                        cell = Some(candidate);
                        report.moved += 1;
                    }
                } else {
                    for i in 0..choices.len() {
                        if let Some(pos) = choices[((stream & 3) as usize + i) & 3] {
                            if occupied.contains(&pos) {
                                continue;
                            }
                            let candidate = cell_at(pos.0, pos.1);
                            if candidate.is_some_and(|tile| c.livable(tile)) {
                                occupied.remove(&old);
                                occupied.insert(pos);
                                (c.x, c.y) = pos;
                                cell = candidate;
                                report.moved += 1;
                                break;
                            }
                        }
                    }
                }
            }
            if let Some(tile) = cell.filter(|tile| c.livable(*tile)) {
                c.energy = c
                    .energy
                    .saturating_sub(20)
                    .saturating_add(c.habitat_credit(tile, tick))
                    .min(MAX_ENERGY);
                if c.energy == 0 {
                    c.health = c.health.saturating_sub(4);
                }
            } else {
                c.energy = c.energy.saturating_sub(24);
                c.health = c.health.saturating_sub(9);
            }
            if c.health == 0 {
                occupied.remove(&(c.x, c.y));
                report.died += 1;
                return false;
            }
            if c.age_ticks >= max_age - 120
                && c.organism.blueprint.stage != DevelopmentalStage::Elder
            {
                let mut blueprint = c.organism.blueprint.clone();
                blueprint.stage = DevelopmentalStage::Elder;
                let mature = ExpressedOrganism::from_blueprint(blueprint);
                if mature.is_valid {
                    c.organism = mature;
                }
            }
            true
        });
        report
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + ROW * self.entries.len());
        out.extend_from_slice(b"AXF1");
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&self.last_tick.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        for c in self.entries.values() {
            out.extend_from_slice(&c.id.to_le_bytes());
            out.push(c.recipe as u8);
            out.extend_from_slice(&c.x.to_le_bytes());
            out.extend_from_slice(&c.y.to_le_bytes());
            out.extend_from_slice(&c.age_ticks.to_le_bytes());
            out.extend_from_slice(&c.energy.to_le_bytes());
            out.push(c.health);
            out.extend_from_slice(&c.organism.blueprint.to_compact_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8], seed: u64, side: u16) -> Result<Self, ExtraError> {
        let bad = ExtraError::InvalidSnapshot;
        if bytes.len() < HEADER
            || &bytes[..4] != b"AXF1"
            || u64::from_le_bytes(bytes[4..12].try_into().map_err(|_| bad)?) != seed
            || u16::from_le_bytes(bytes[12..14].try_into().map_err(|_| bad)?) != side
            || (!(16..=128).contains(&side) && side != 256)
        {
            return Err(bad);
        }
        let next_id = u32::from_le_bytes(bytes[14..18].try_into().map_err(|_| bad)?);
        let last_tick = u64::from_le_bytes(bytes[18..26].try_into().map_err(|_| bad)?);
        let count = usize::from(u16::from_le_bytes(
            bytes[26..28].try_into().map_err(|_| bad)?,
        ));
        if count > MAX_EXOTICS || bytes.len() != HEADER + count * ROW || next_id == 0 {
            return Err(bad);
        }
        let mut realm = Self {
            next_id,
            last_tick,
            ..Self::new(seed, side)
        };
        let mut prev = 0;
        let mut occupied = std::collections::BTreeSet::new();
        for row in bytes[HEADER..].chunks_exact(ROW) {
            let id = u32::from_le_bytes(row[..4].try_into().map_err(|_| bad)?);
            let recipe = Recipe::from_byte(row[4]).ok_or(bad)?;
            let x = u16::from_le_bytes([row[5], row[6]]);
            let y = u16::from_le_bytes([row[7], row[8]]);
            let age_ticks = u16::from_le_bytes([row[9], row[10]]);
            let energy = u16::from_le_bytes([row[11], row[12]]);
            let health = row[13];
            let blueprint = CreatureBlueprint::from_compact_bytes(&row[14..]).map_err(|_| bad)?;
            let (_, kingdom, plan, diet) = recipe.template();
            let species = 0x8000_0000 | (u32::from(kingdom as u8) << 4) | u32::from(plan as u8);
            let lifespan = 650 + (blueprint.genome.lineage_id.0 % 180) as u16;
            let expected_stage = if age_ticks >= lifespan - 120 {
                DevelopmentalStage::Elder
            } else {
                DevelopmentalStage::MatureAdult
            };
            if id <= prev
                || id >= next_id
                || x >= side
                || y >= side
                || !occupied.insert((x, y))
                || !(96..lifespan).contains(&age_ticks)
                || energy > MAX_ENERGY
                || !(1..=MAX_HEALTH).contains(&health)
                || blueprint.key.world_seed != seed
                || blueprint.key.species_ordinal != species
                || blueprint.key.individual_ordinal != u64::from(id)
                || blueprint.kingdom != kingdom
                || blueprint.plan != plan
                || blueprint.stage != expected_stage
                || blueprint.to_compact_bytes() != row[14..]
            {
                return Err(bad);
            }
            let organism = ExpressedOrganism::from_blueprint(blueprint);
            if !organism.is_valid
                || organism.diet != diet
                || organism.locomotion != plan.primary_locomotion()
            {
                return Err(bad);
            }
            realm.entries.insert(
                id,
                Exotic {
                    id,
                    recipe,
                    x,
                    y,
                    age_ticks,
                    energy,
                    health,
                    organism,
                },
            );
            prev = id;
        }
        Ok(realm)
    }
}

fn neighbors(x: u16, y: u16, side: u16) -> [Option<(u16, u16)>; 4] {
    [
        x.checked_add(1).filter(|&nx| nx < side).map(|nx| (nx, y)),
        y.checked_add(1).filter(|&ny| ny < side).map(|ny| (x, ny)),
        x.checked_sub(1).map(|nx| (nx, y)),
        y.checked_sub(1).map(|ny| (x, ny)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::EntropyMaterial;

    fn habitat(recipe: Recipe, temp_d10: i16) -> EntropyCell {
        let mut tile = EntropyCell {
            material: EntropyMaterial::Soil,
            temp_d10,
            vegetation_mu: 400,
            soil_moisture_mu: 650,
            durability: 450,
            ..EntropyCell::default()
        };
        match recipe {
            Recipe::QuartzSerpent | Recipe::CinderShell => tile.material = EntropyMaterial::Rubble,
            Recipe::AbyssLantern => tile.water_mu = 300,
            Recipe::Suncrest => tile.elevation_cm = 1_100,
            _ => {}
        }
        tile
    }

    #[test]
    fn stock_square_exotic_far_corner_is_not_truncated_in_axf1() {
        let mut a = ExtraFauna::new(4507, 256);
        let recipe = Recipe::CanopySkimmer;
        let tile = habitat(recipe, 180);
        let ground = |x, y| ((254..=255).contains(&x) && (254..=255).contains(&y)).then_some(tile);
        assert_eq!(a.spawn(recipe, 256, 255, tile), Err(ExtraError::Bounds));
        let id = a.spawn(recipe, 255, 255, tile).unwrap();
        let saved = a.encode();
        assert!(ExtraFauna::decode(&saved, 4507, 128).is_err());
        for side in [129, 255, 257] {
            assert!(ExtraFauna::decode(&ExtraFauna::new(4507, side).encode(), 4507, side).is_err());
        }
        let mut b = ExtraFauna::decode(&saved, 4507, 256).unwrap();
        assert_eq!((b.get(id).unwrap().x, b.get(id).unwrap().y), (255, 255));
        for tick in 1..=4 {
            a.step(tick, ground);
            b.step(tick, ground);
            assert_eq!(a.encode(), b.encode());
        }
        let actor = b.get(id).unwrap();
        assert!((254..=255).contains(&actor.x) && (254..=255).contains(&actor.y));
    }

    #[test]
    fn curated_taxa_really_live_and_express_distinct_niches() {
        let mut bank = ExtraFauna::new(4507, 32);
        for (i, recipe) in Recipe::ALL.into_iter().enumerate() {
            let temp = if recipe == Recipe::CinderShell {
                320
            } else {
                180
            };
            let id = bank
                .spawn(recipe, 3, i as u16 + 2, habitat(recipe, temp))
                .unwrap();
            let c = bank.get(id).unwrap();
            let (_, kingdom, plan, diet) = recipe.template();
            assert_eq!(
                (
                    c.organism().blueprint.kingdom,
                    c.organism().blueprint.plan,
                    c.organism().diet
                ),
                (kingdom, plan, diet)
            );
            assert_eq!(c.organism().locomotion, plan.primary_locomotion());
            assert!(id == i as u32 + 1);
        }
        let encoded = bank.encode();
        assert_eq!(
            ExtraFauna::decode(&encoded, 4507, 32).unwrap().encode(),
            encoded
        );
        assert!(ExtraFauna::decode(&encoded, 4508, 32).is_err());
        let mut forged = encoded.clone();
        forged[HEADER + 4] = Recipe::AbyssLantern as u8;
        assert_eq!(
            ExtraFauna::decode(&forged, 4507, 32),
            Err(ExtraError::InvalidSnapshot)
        );
    }

    #[test]
    fn water_barrier_and_real_movement_replay_then_drain_can_cause_extinction() {
        let sea = habitat(Recipe::AbyssLantern, 180);
        let dry = habitat(Recipe::CanopySkimmer, 180);
        let mut open = ExtraFauna::new(579, 32);
        let id = open.spawn(Recipe::AbyssLantern, 6, 6, sea).unwrap();
        assert_eq!(
            open.spawn(Recipe::AbyssLantern, 7, 6, dry),
            Err(ExtraError::Unsuitable)
        );
        let saved = open.encode();
        let mut closed = ExtraFauna::decode(&saved, 579, 32).unwrap();
        let mut probes = 0;
        let mut moves = 0;
        for tick in 1..=12 {
            let report = open.step(tick, |x, y| {
                probes += 1;
                Some(if y == 6 && (6..=7).contains(&x) {
                    sea
                } else {
                    dry
                })
            });
            moves += report.moved;
            assert_eq!(
                closed
                    .step(tick, |x, y| Some(if (x, y) == (6, 6) { sea } else { dry }))
                    .moved,
                0
            );
        }
        assert!(moves > 0);
        assert!(probes <= 12 * 5);
        assert_eq!(
            (closed.get(id).unwrap().x, closed.get(id).unwrap().y),
            (6, 6)
        );
        let mut cold = ExtraFauna::decode(&open.encode(), 579, 32).unwrap();
        for tick in 13..=30 {
            assert_eq!(
                open.step(tick, |_, _| Some(dry)),
                cold.step(tick, |_, _| Some(dry))
            );
            assert_eq!(open.encode(), cold.encode());
        }
        assert!(cold.get(id).is_none());
        cold.step(31, |_, _| Some(sea));
        assert!(cold.get(id).is_none());
        assert!(cold.spawn(Recipe::AbyssLantern, 6, 6, sea).unwrap() > id);
    }
}
