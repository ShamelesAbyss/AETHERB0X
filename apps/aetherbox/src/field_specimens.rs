//! Optional, bounded live registry for selected fictional Studio specimens.
//! Terrain and cross-registry occupancy are supplied by the authoritative host.
//! No flight/tunnel volume, breeding, automatic stage promotion or device proof.
use crate::{
    bestiary::BiomeProfile,
    specimen_studio::CatalogEntry,
    trait_cards::{TraitCard, CARD_BYTES},
};
use eidolith::{entropy::EntropyCell, mnemosyne::crc32_ieee};
use eidolith_ethelia::{
    blueprint::{DevelopmentalStage, ExpressedOrganism},
    locomotion::{evaluate_creature_pose, CreatureClip, PosedCreature},
    taxonomy::{mix64, BodyPlan, KingdomId, LocomotionMode},
};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_FIELD_SPECIMENS: usize = 16;
pub const MAX_AGE_TICKS: u16 = 2400;
const FIRST_ID: u64 = 0x4653_0000_0000_0001;
const HEALTH: u8 = 100;
const HEADER: usize = 24;
const ROW: usize = 18 + CARD_BYTES;
pub const MAX_SNAPSHOT_BYTES: usize = HEADER + ROW * MAX_FIELD_SPECIMENS + 4;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    Bounds,
    Capacity,
    Occupied,
    Card,
    CardMismatch,
    Unsupported,
    Habitat,
    InvalidSnapshot,
    SnapshotMismatch,
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldMotion {
    Ground,
    Water,
    Rooted,
}

#[derive(Clone, Copy)]
struct Policy {
    habitat: BiomeProfile,
    motion: FieldMotion,
    cadence: u64,
}

fn admit(entry: CatalogEntry, org: &ExpressedOrganism) -> Result<Policy, FieldError> {
    if org.blueprint.kingdom != entry.kingdom || org.blueprint.plan != entry.plan {
        return Err(FieldError::CardMismatch);
    }
    if !entry.is_preferred() || !org.is_valid || org.locomotion != entry.plan.primary_locomotion() {
        return Err(FieldError::Unsupported);
    }
    policy(entry, org.blueprint.stage, org.locomotion)
}

pub fn supported_motion(entry: CatalogEntry, stage: DevelopmentalStage) -> Option<FieldMotion> {
    if !entry.is_preferred() {
        return None;
    }
    policy(entry, stage, entry.plan.primary_locomotion())
        .ok()
        .map(|model| model.motion)
}

fn policy(
    entry: CatalogEntry,
    stage: DevelopmentalStage,
    locomotion: LocomotionMode,
) -> Result<Policy, FieldError> {
    use BodyPlan::*;
    use KingdomId::*;
    if stage != DevelopmentalStage::MatureAdult
        && !(stage == DevelopmentalStage::Dormant && entry.plan == BotanicalAmbulatory)
    {
        return Err(FieldError::Unsupported);
    }
    let (habitat, motion, cadence) = match (entry.kingdom, entry.plan, locomotion) {
        (VerdantWoodlands, HexapodArthropod, LocomotionMode::HexapodTripod) => {
            (BiomeProfile::TemperateCanopy, FieldMotion::Ground, 2)
        }
        (VerdantWoodlands, BotanicalAmbulatory, LocomotionMode::BipedWalk) => (
            BiomeProfile::TemperateCanopy,
            if stage == DevelopmentalStage::Dormant {
                FieldMotion::Rooted
            } else {
                FieldMotion::Ground
            },
            4,
        ),
        (CrystallineCaverns, OctopodArachnid, LocomotionMode::OctopodWave) => {
            (BiomeProfile::MineralShelf, FieldMotion::Ground, 3)
        }
        (OceanicAbyssal, AquaticPelagic, LocomotionMode::Swim) => {
            (BiomeProfile::OpenWater, FieldMotion::Water, 2)
        }
        (VerdantWoodlands, CervidQuadruped, LocomotionMode::QuadrupedTrot) => {
            (BiomeProfile::TemperateCanopy, FieldMotion::Ground, 2)
        }
        (VerdantWoodlands, ArmoredCarapace, LocomotionMode::QuadrupedTrot) => {
            (BiomeProfile::TemperateCanopy, FieldMotion::Ground, 4)
        }
        (BioluminescentFungal, MyceloidBiped, LocomotionMode::BipedWalk) => {
            (BiomeProfile::DampForestFloor, FieldMotion::Ground, 3)
        }
        (VolcanicExtreme, ArmoredCarapace, LocomotionMode::QuadrupedTrot) => {
            (BiomeProfile::CooledVolcanic, FieldMotion::Ground, 4)
        }
        (BioluminescentFungal, HexapodArthropod, LocomotionMode::HexapodTripod) => {
            (BiomeProfile::DampForestFloor, FieldMotion::Ground, 3)
        }
        (CrystallineCaverns, ArmoredCarapace, LocomotionMode::QuadrupedTrot) => {
            (BiomeProfile::MineralShelf, FieldMotion::Ground, 4)
        }
        (VolcanicExtreme, SerpentineSegmented, LocomotionMode::Slither) => {
            (BiomeProfile::CooledVolcanic, FieldMotion::Ground, 3)
        }
        (MicrofaunaTinyLife, HexapodArthropod, LocomotionMode::HexapodTripod) => {
            (BiomeProfile::DampForestFloor, FieldMotion::Ground, 2)
        }
        (CorruptedAfflicted, MyceloidBiped, LocomotionMode::BipedWalk) => {
            (BiomeProfile::UmbralFloor, FieldMotion::Ground, 3)
        }
        (XenomorphicUnknown, GelatinousAmoeboid, LocomotionMode::HopBounce) => {
            // Native compress/stretch animation, but ordinary planar edges:
            // no simulated aerial trajectory and no skipping hazards.
            (BiomeProfile::UmbralFloor, FieldMotion::Ground, 3)
        }
        _ => return Err(FieldError::Unsupported),
    };
    Ok(Policy {
        habitat,
        motion,
        cadence,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSpecimen {
    id: u64,
    x: u16,
    y: u16,
    age_ticks: u16,
    health: u8,
    moved_last: bool,
    entry: CatalogEntry,
    card: [u8; CARD_BYTES],
    organism: ExpressedOrganism,
}
impl FieldSpecimen {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn tile(&self) -> Tile {
        (self.x, self.y)
    }
    pub fn age_ticks(&self) -> u16 {
        self.age_ticks
    }
    pub fn health(&self) -> u8 {
        self.health
    }
    pub fn card(&self) -> &[u8; CARD_BYTES] {
        &self.card
    }
    pub fn organism(&self) -> &ExpressedOrganism {
        &self.organism
    }
    pub fn entry(&self) -> CatalogEntry {
        self.entry
    }
    pub fn motion(&self) -> FieldMotion {
        admit(self.entry, &self.organism)
            .expect("validated internal specimen")
            .motion
    }
    pub fn moved_last(&self) -> bool {
        self.moved_last
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldMove {
    pub id: u64,
    pub from: Tile,
    pub to: Tile,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldLoss {
    Habitat,
    AgeLimit,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldStep {
    pub moves: Vec<FieldMove>,
    pub losses: Vec<(u64, FieldLoss)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSpecimens {
    side: u16,
    tick: u64,
    next_id: u64,
    entries: BTreeMap<u64, FieldSpecimen>,
}

impl FieldSpecimens {
    pub fn new(side: u16, tick: u64) -> Result<Self, FieldError> {
        if !(16..=128).contains(&side) && side != 256 {
            return Err(FieldError::Bounds);
        }
        if tick == u64::MAX {
            return Err(FieldError::Tick);
        }
        Ok(Self {
            side,
            tick,
            next_id: FIRST_ID,
            entries: BTreeMap::new(),
        })
    }
    pub fn individuals(&self) -> impl ExactSizeIterator<Item = &FieldSpecimen> {
        self.entries.values()
    }
    pub fn get(&self, id: u64) -> Option<&FieldSpecimen> {
        self.entries.get(&id)
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    fn bounds(&self, x: u16, y: u16) -> bool {
        x < self.side && y < self.side
    }

    /// Adopt the exact supplied Studio card only when its declared entry
    /// agrees and the host's live surface and occupancy permit deployment.
    #[allow(clippy::too_many_arguments)]
    pub fn deploy(
        &mut self,
        expected: CatalogEntry,
        eth1: &[u8],
        x: u16,
        y: u16,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        occupied: impl Fn(u16, u16) -> bool,
    ) -> Result<u64, FieldError> {
        if !self.bounds(x, y) {
            return Err(FieldError::Bounds);
        }
        if self.entries.len() >= MAX_FIELD_SPECIMENS || self.next_id == u64::MAX {
            return Err(FieldError::Capacity);
        }
        if occupied(x, y) || self.entries.values().any(|a| a.tile() == (x, y)) {
            return Err(FieldError::Occupied);
        }
        let card = TraitCard::import_eth1(eth1).map_err(|_| FieldError::Card)?;
        let organism = card.express();
        let model = admit(expected, &organism)?;
        if !terrain(x, y).is_some_and(|c| model.habitat.admits(c)) {
            return Err(FieldError::Habitat);
        }
        let id = self.next_id;
        self.entries.insert(
            id,
            FieldSpecimen {
                id,
                x,
                y,
                age_ticks: 0,
                health: HEALTH,
                moved_last: false,
                entry: expected,
                card: card.export_eth1(),
                organism,
            },
        );
        self.next_id += 1;
        Ok(id)
    }

    /// The exact current creature drives ETHELIA pose, not a labelled
    /// stand-in. Movement marks only actual resolved one-cell translations.
    pub fn pose(&self, id: u64) -> Option<PosedCreature> {
        let actor = self.get(id)?;
        let clip = if actor.moved_last {
            CreatureClip::Walk
        } else if actor.motion() == FieldMotion::Rooted {
            CreatureClip::Rest
        } else {
            CreatureClip::Idle
        };
        Some(evaluate_creature_pose(
            &actor.organism,
            clip,
            if actor.motion() == FieldMotion::Rooted {
                0
            } else {
                (self.tick % clip.frame_count() as u64) as usize
            },
        ))
    }

    /// Step every actual realm tick. Reject jumps; exact repeats are no-ops.
    /// Initial occupants reserve their tiles for this whole step, including
    /// slots vacated earlier, so swaps/rejected host moves are not invented.
    pub fn step(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        occupied: impl Fn(u16, u16) -> bool,
    ) -> Result<FieldStep, FieldError> {
        if tick == self.tick {
            return Ok(FieldStep::default());
        }
        if self.tick.checked_add(1) != Some(tick) || tick == u64::MAX {
            return Err(FieldError::Tick);
        }
        self.tick = tick;
        let mut report = FieldStep::default();
        let initial: BTreeSet<_> = self.entries.values().map(FieldSpecimen::tile).collect();
        let mut reserved = BTreeSet::new();
        for actor in self.entries.values_mut() {
            actor.moved_last = false;
            actor.age_ticks += 1;
            if actor.age_ticks >= MAX_AGE_TICKS {
                report.losses.push((actor.id, FieldLoss::AgeLimit));
                continue;
            }
            let model = admit(actor.entry, &actor.organism).expect("validated internal specimen");
            let (x, y) = actor.tile();
            let current = terrain(x, y);
            let mut suitable = current.is_some_and(|s| model.habitat.admits(s));
            if model.motion != FieldMotion::Rooted
                && (!suitable
                    || (tick % model.cadence + actor.id % model.cadence) % model.cadence == 0)
            {
                let start = (mix64(actor.id ^ tick) & 3) as usize;
                const CARDINAL: [(i16, i16); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
                for (dx, dy) in CARDINAL.into_iter().cycle().skip(start).take(4) {
                    let (Some(tx), Some(ty)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    if tx >= self.side
                        || ty >= self.side
                        || initial.contains(&(tx, ty))
                        || reserved.contains(&(tx, ty))
                        || occupied(tx, ty)
                    {
                        continue;
                    }
                    let Some(cell) = terrain(tx, ty).filter(|&c| model.habitat.admits(c)) else {
                        continue;
                    };
                    if model.motion == FieldMotion::Ground
                        && current
                            .is_some_and(|old| old.elevation_cm.abs_diff(cell.elevation_cm) > 140)
                    {
                        continue;
                    }
                    (actor.x, actor.y) = (tx, ty);
                    actor.moved_last = true;
                    suitable = true;
                    reserved.insert((tx, ty));
                    report.moves.push(FieldMove {
                        id: actor.id,
                        from: (x, y),
                        to: (tx, ty),
                    });
                    break;
                }
            }
            actor.health = if suitable {
                actor.health.saturating_add(2).min(HEALTH)
            } else {
                actor.health.saturating_sub(15)
            };
            if actor.health == 0 {
                report.losses.push((actor.id, FieldLoss::Habitat));
            }
        }
        for &(id, _) in &report.losses {
            self.entries.remove(&id);
        }
        Ok(report)
    }

    /// AFS1 is unsigned app state, not an authorization or a whole-world save.
    /// It preserves each exact ETH1 record and independent physiological data.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.entries.len() * ROW + 4);
        out.extend_from_slice(b"AFS1");
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&[self.entries.len() as u8, 0]);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        for actor in self.entries.values() {
            out.extend_from_slice(&actor.id.to_le_bytes());
            for n in [actor.x, actor.y, actor.age_ticks] {
                out.extend_from_slice(&n.to_le_bytes());
            }
            out.extend_from_slice(&[
                actor.health,
                u8::from(actor.moved_last),
                actor.entry.kingdom as u8,
                actor.entry.plan as u8,
            ]);
            out.extend_from_slice(&actor.card);
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(
        bytes: &[u8],
        expected_side: u16,
        expected_tick: u64,
    ) -> Result<Self, FieldError> {
        if bytes.len() < HEADER + 4
            || bytes.len() > MAX_SNAPSHOT_BYTES
            || &bytes[..4] != b"AFS1"
            || bytes[7] != 0
        {
            return Err(FieldError::InvalidSnapshot);
        }
        let invalid = |_: std::array::TryFromSliceError| FieldError::InvalidSnapshot;
        let u16at = |b: &[u8], at: usize| -> Result<u16, FieldError> {
            Ok(u16::from_le_bytes(
                b[at..at + 2].try_into().map_err(invalid)?,
            ))
        };
        let u64at = |b: &[u8], at: usize| -> Result<u64, FieldError> {
            Ok(u64::from_le_bytes(
                b[at..at + 8].try_into().map_err(invalid)?,
            ))
        };
        let count = usize::from(bytes[6]);
        let side = u16at(bytes, 4)?;
        let tick = u64at(bytes, 8)?;
        if side != expected_side || tick != expected_tick {
            return Err(FieldError::SnapshotMismatch);
        }
        if count > MAX_FIELD_SPECIMENS || bytes.len() != HEADER + count * ROW + 4 {
            return Err(FieldError::InvalidSnapshot);
        }
        let end = bytes.len() - 4;
        if crc32_ieee(&bytes[..end])
            != u32::from_le_bytes(bytes[end..].try_into().map_err(invalid)?)
        {
            return Err(FieldError::InvalidSnapshot);
        }
        let mut registry = Self::new(side, tick)?;
        registry.next_id = u64at(bytes, 16)?;
        if registry.next_id < FIRST_ID {
            return Err(FieldError::InvalidSnapshot);
        }
        let mut past = FIRST_ID - 1;
        let mut tiles = BTreeSet::new();
        for row in bytes[HEADER..end].chunks_exact(ROW) {
            let id = u64at(row, 0)?;
            let (x, y, age_ticks) = (u16at(row, 8)?, u16at(row, 10)?, u16at(row, 12)?);
            let health = row[14];
            let moved_last = match row[15] {
                0 => false,
                1 => true,
                _ => return Err(FieldError::InvalidSnapshot),
            };
            if id <= past
                || id >= registry.next_id
                || !registry.bounds(x, y)
                || !tiles.insert((x, y))
                || age_ticks >= MAX_AGE_TICKS
                || u64::from(age_ticks) > tick
                || !(1..=HEALTH).contains(&health)
                || (moved_last && age_ticks == 0)
            {
                return Err(FieldError::InvalidSnapshot);
            }
            let entry =
                CatalogEntry::from_codes(row[16], row[17]).ok_or(FieldError::Unsupported)?;
            let card = TraitCard::import_eth1(&row[18..]).map_err(|_| FieldError::Card)?;
            let organism = card.express();
            if admit(entry, &organism)?.motion == FieldMotion::Rooted && moved_last {
                return Err(FieldError::InvalidSnapshot);
            }
            registry.entries.insert(
                id,
                FieldSpecimen {
                    id,
                    x,
                    y,
                    age_ticks,
                    health,
                    moved_last,
                    entry,
                    card: card.export_eth1(),
                    organism,
                },
            );
            past = id;
        }
        Ok(registry)
    }

    pub fn state_hash(&self) -> u64 {
        self.encode().iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specimen_studio::author;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyMaterial, EntropyWorld};

    fn entry(kingdom: KingdomId, plan: BodyPlan) -> CatalogEntry {
        CatalogEntry { kingdom, plan }
    }
    fn verdict() -> CatalogEntry {
        entry(KingdomId::VerdantWoodlands, BodyPlan::HexapodArthropod)
    }
    fn plant() -> CatalogEntry {
        entry(KingdomId::VerdantWoodlands, BodyPlan::BotanicalAmbulatory)
    }
    fn fish() -> CatalogEntry {
        entry(KingdomId::OceanicAbyssal, BodyPlan::AquaticPelagic)
    }
    fn card(entry: CatalogEntry, stage: DevelopmentalStage) -> [u8; CARD_BYTES] {
        author(313, 3, entry, stage).unwrap().card.export_eth1()
    }
    fn grove() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 360,
            temp_d10: 200,
            ..Default::default()
        }
    }
    fn surface() -> EntropyWorld {
        let mut w = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for y in 0..32 {
            for x in 0..32 {
                w.set_cell(x, y, grove()).unwrap();
            }
        }
        w
    }

    #[test]
    fn stock_square_field_roots_at_far_corner_and_replays_exact_card() {
        let mut world = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        world.set_cell(255, 255, grove()).unwrap();
        let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
        for side in [129, 255, 257] {
            assert!(FieldSpecimens::new(side, 0).is_err());
        }
        let mut a = FieldSpecimens::new(256, 0).unwrap();
        let rooted = card(plant(), DevelopmentalStage::Dormant);
        assert!(a
            .deploy(plant(), &rooted, 256, 255, terrain, |_, _| false)
            .is_err());
        let id = a
            .deploy(plant(), &rooted, 255, 255, terrain, |_, _| false)
            .unwrap();
        assert_eq!(a.get(id).unwrap().tile(), (255, 255));
        a.step(1, terrain, |_, _| false).unwrap();
        let saved = a.encode();
        assert!(FieldSpecimens::decode(&saved, 128, 1).is_err());
        let mut b = FieldSpecimens::decode(&saved, 256, 1).unwrap();
        for tick in 2..=4 {
            a.step(tick, terrain, |_, _| false).unwrap();
            b.step(tick, terrain, |_, _| false).unwrap();
            assert_eq!(a.encode(), b.encode());
        }
        assert_eq!(b.get(id).unwrap().tile(), (255, 255));
        assert_eq!(b.get(id).unwrap().card(), &rooted);
    }

    #[test]
    fn exact_card_moves_one_native_ground_edge_while_dormant_plant_stays_rooted() {
        let world = surface();
        let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
        let mut f = FieldSpecimens::new(32, 0).unwrap();
        let walker = card(verdict(), DevelopmentalStage::MatureAdult);
        let rooted = card(plant(), DevelopmentalStage::Dormant);
        let id = f
            .deploy(verdict(), &walker, 10, 10, terrain, |_, _| false)
            .unwrap();
        let still = f
            .deploy(plant(), &rooted, 14, 14, terrain, |_, _| false)
            .unwrap();
        assert_eq!(
            f.get(id).unwrap().organism().locomotion,
            LocomotionMode::HexapodTripod
        );
        assert_eq!(f.get(still).unwrap().motion(), FieldMotion::Rooted);
        let mut moved = false;
        for tick in 1..=8 {
            let past = f.get(id).unwrap().tile();
            let report = f.step(tick, terrain, |x, y| (x, y) == (10, 9)).unwrap();
            for m in report.moves {
                assert_eq!((m.id, m.from), (id, past));
                assert_eq!(m.from.0.abs_diff(m.to.0) + m.from.1.abs_diff(m.to.1), 1);
                assert_ne!(m.to, (10, 9));
                moved = true;
            }
            assert_eq!(f.get(still).unwrap().tile(), (14, 14));
        }
        assert!(moved);
        assert_eq!(f.get(id).unwrap().card(), &walker);
        assert_eq!(f.get(still).unwrap().card(), &rooted);
        assert!(f.pose(id).is_some() && f.pose(still).is_some());
        let snap = f.encode();
        let mut cold = FieldSpecimens::decode(&snap, 32, 8).unwrap();
        assert_eq!(cold.encode(), snap);
        assert_eq!(
            cold.step(9, terrain, |_, _| false),
            f.step(9, terrain, |_, _| false)
        );
        assert_eq!(cold.state_hash(), f.state_hash());
        assert_eq!(f.step(9, terrain, |_, _| false), Ok(FieldStep::default()));
        assert_eq!(f.step(11, terrain, |_, _| false), Err(FieldError::Tick));
    }

    #[test]
    fn wet_profile_mismatch_and_snapshot_tamper_are_rejected_without_mutation() {
        let mut world = surface();
        for x in 9..=12 {
            world
                .set_cell(
                    x,
                    10,
                    EntropyCell {
                        water_mu: 650,
                        ..grove()
                    },
                )
                .unwrap();
        }
        let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
        let mut f = FieldSpecimens::new(32, 0).unwrap();
        let sw = card(fish(), DevelopmentalStage::MatureAdult);
        assert_eq!(
            f.deploy(verdict(), &sw, 10, 10, terrain, |_, _| false),
            Err(FieldError::CardMismatch)
        );
        assert_eq!(
            f.deploy(fish(), &sw, 8, 10, terrain, |_, _| false),
            Err(FieldError::Habitat)
        );
        assert_eq!(
            f.deploy(fish(), &sw, 10, 10, terrain, |_, _| true),
            Err(FieldError::Occupied)
        );
        let flying = entry(KingdomId::VerdantWoodlands, BodyPlan::AvianWinged);
        assert_eq!(
            f.deploy(
                flying,
                &card(flying, DevelopmentalStage::MatureAdult),
                8,
                10,
                terrain,
                |_, _| false
            ),
            Err(FieldError::Unsupported)
        );
        let id = f
            .deploy(fish(), &sw, 10, 10, terrain, |_, _| false)
            .unwrap();
        for tick in 1..=8 {
            f.step(tick, terrain, |_, _| false).unwrap();
            let actor = f.get(id).unwrap();
            assert_eq!(actor.tile().1, 10);
            assert!((9..=12).contains(&actor.tile().0));
        }
        let snap = f.encode();
        assert_eq!(
            FieldSpecimens::decode(&snap, 31, 8),
            Err(FieldError::SnapshotMismatch)
        );
        assert_eq!(
            FieldSpecimens::decode(&snap, 32, 9),
            Err(FieldError::SnapshotMismatch)
        );
        let mut bad = snap.clone();
        bad[HEADER + 17] = BodyPlan::AerostatMedusa as u8;
        let end = bad.len() - 4;
        let crc = crc32_ieee(&bad[..end]);
        bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            FieldSpecimens::decode(&bad, 32, 8),
            Err(FieldError::CardMismatch)
        );
        let mut corrupt = snap.clone();
        corrupt[HEADER + 18 + 24] ^= 1;
        assert_eq!(
            FieldSpecimens::decode(&corrupt, 32, 8),
            Err(FieldError::InvalidSnapshot)
        );
        assert_eq!(f.encode(), snap);
    }

    #[test]
    fn mineral_octopod_stays_on_actual_surface_rock_and_respects_cliff() {
        let specimen = entry(KingdomId::CrystallineCaverns, BodyPlan::OctopodArachnid);
        let bytes = card(specimen, DevelopmentalStage::MatureAdult);
        let mut rock = grove();
        rock.material = EntropyMaterial::Stone;
        let mut w = surface();
        for x in 6..=9 {
            let mut tile = rock;
            if x == 9 {
                tile.elevation_cm = 400;
            }
            w.set_cell(x, 10, tile).unwrap();
        }
        let terrain = |x, y| w.get_cell(i32::from(x), i32::from(y));
        let mut registry = FieldSpecimens::new(32, 0).unwrap();
        assert_eq!(
            registry.deploy(specimen, &bytes, 8, 8, terrain, |_, _| false),
            Err(FieldError::Habitat)
        );
        let id = registry
            .deploy(specimen, &bytes, 8, 10, terrain, |_, _| false)
            .unwrap();
        let mut moved = false;
        for tick in 1..=12 {
            let r = registry.step(tick, terrain, |_, _| false).unwrap();
            moved |= !r.moves.is_empty();
            let actor = registry.get(id).unwrap();
            assert_eq!(actor.organism().locomotion, LocomotionMode::OctopodWave);
            assert!((6..=8).contains(&actor.tile().0));
            assert_eq!(actor.tile().1, 10);
        }
        assert!(moved);
    }

    #[test]
    fn physiological_bounds_capacity_and_legal_native_habitat_are_enforced() {
        let terrain = |_, _| Some(grove());
        let mut f = FieldSpecimens::new(32, 3000).unwrap();
        let bytes = card(plant(), DevelopmentalStage::Dormant);
        for x in 0..MAX_FIELD_SPECIMENS as u16 {
            f.deploy(plant(), &bytes, x, 1, terrain, |_, _| false)
                .unwrap();
        }
        assert_eq!(f.encode().len(), MAX_SNAPSHOT_BYTES);
        assert_eq!(
            f.deploy(plant(), &bytes, 20, 1, terrain, |_, _| false),
            Err(FieldError::Capacity)
        );
        f.entries.get_mut(&FIRST_ID).unwrap().age_ticks = MAX_AGE_TICKS - 1;
        let age = f.step(3001, terrain, |_, _| false).unwrap();
        assert_eq!(age.losses, [(FIRST_ID, FieldLoss::AgeLimit)]);
        let newer = f
            .deploy(plant(), &bytes, 0, 1, terrain, |_, _| false)
            .unwrap();
        assert_eq!(newer, FIRST_ID + MAX_FIELD_SPECIMENS as u64);
        let mut loss = Vec::new();
        for tick in 3002..=3008 {
            let s = f
                .step(
                    tick,
                    |_, _| {
                        Some(EntropyCell {
                            water_mu: 600,
                            ..grove()
                        })
                    },
                    |_, _| false,
                )
                .unwrap();
            loss.extend(s.losses);
            assert!(s.moves.is_empty());
        }
        assert_eq!(loss.len(), MAX_FIELD_SPECIMENS);
        assert!(loss.iter().all(|&(_, why)| why == FieldLoss::Habitat));
        assert_eq!(f.individuals().len(), 0);
    }

    #[test]
    fn new_preferred_ground_forms_walk_matching_live_terrain_and_replay_exact_cards() {
        let cases = [
            (
                entry(KingdomId::VerdantWoodlands, BodyPlan::ArmoredCarapace),
                LocomotionMode::QuadrupedTrot,
                grove(),
                EntropyCell {
                    water_mu: 81,
                    ..grove()
                },
            ),
            (
                entry(KingdomId::VerdantWoodlands, BodyPlan::CervidQuadruped),
                LocomotionMode::QuadrupedTrot,
                grove(),
                EntropyCell {
                    vegetation_mu: 0,
                    ..grove()
                },
            ),
            (
                entry(KingdomId::BioluminescentFungal, BodyPlan::MyceloidBiped),
                LocomotionMode::BipedWalk,
                EntropyCell {
                    soil_moisture_mu: 660,
                    ..grove()
                },
                EntropyCell {
                    soil_moisture_mu: 549,
                    ..grove()
                },
            ),
            (
                entry(KingdomId::VolcanicExtreme, BodyPlan::ArmoredCarapace),
                LocomotionMode::QuadrupedTrot,
                EntropyCell {
                    temp_d10: 320,
                    material: EntropyMaterial::Stone,
                    ..grove()
                },
                EntropyCell {
                    temp_d10: 320,
                    material: EntropyMaterial::Stone,
                    lava_mu: 1,
                    ..grove()
                },
            ),
        ];
        for (specimen, gait, legal, hostile) in cases {
            assert_eq!(
                supported_motion(specimen, DevelopmentalStage::MatureAdult),
                Some(FieldMotion::Ground)
            );
            assert_eq!(
                supported_motion(specimen, DevelopmentalStage::Dormant),
                None
            );
            let mut world = surface();
            // A three-cell safe line with a cliff on one end and a genuinely
            // unsuitable cell on all other neighbor tiles.
            for y in 8..=12 {
                for x in 6..=12 {
                    world.set_cell(x, y, hostile).unwrap();
                }
            }
            for x in 8..=10 {
                world.set_cell(x, 10, legal).unwrap();
            }
            world
                .set_cell(
                    11,
                    10,
                    EntropyCell {
                        elevation_cm: legal.elevation_cm + 141,
                        ..legal
                    },
                )
                .unwrap();
            let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
            let bytes = card(specimen, DevelopmentalStage::MatureAdult);
            let mut f = FieldSpecimens::new(32, 0).unwrap();
            let original = f.encode();
            assert_eq!(
                f.deploy(specimen, &bytes, 7, 10, terrain, |_, _| false),
                Err(FieldError::Habitat)
            );
            assert_eq!(f.encode(), original);
            let id = f
                .deploy(specimen, &bytes, 8, 10, terrain, |_, _| false)
                .unwrap();
            let mut saw_move = false;
            for tick in 1..=8 {
                let report = f.step(tick, terrain, |_, _| false).unwrap();
                saw_move |= !report.moves.is_empty();
            }
            assert!(saw_move);
            let mut cold = FieldSpecimens::decode(&f.encode(), 32, 8).unwrap();
            for tick in 9..=24 {
                let before = f.get(id).unwrap().tile();
                assert_eq!(
                    f.step(tick, terrain, |_, _| false),
                    cold.step(tick, terrain, |_, _| false)
                );
                assert_eq!(f.encode(), cold.encode());
                let actor = f.get(id).unwrap();
                assert_eq!(actor.card(), &bytes);
                assert_eq!(actor.organism().locomotion, gait);
                let after = actor.tile();
                assert!((8..=10).contains(&after.0));
                assert_eq!(after.1, 10);
                assert!(before.0.abs_diff(after.0) <= 1);
                assert_eq!(actor.health(), HEALTH);
            }
        }
    }

    #[test]
    fn preferred_planar_species_keep_native_plan_after_reopen() {
        use BodyPlan::*;
        use KingdomId::*;
        let stone = EntropyCell {
            material: EntropyMaterial::Stone,
            ..grove()
        };
        let warm_rock = EntropyCell {
            temp_d10: 340,
            ..stone
        };
        let mut umbral = stone;
        umbral.influence_fields[3] = 520;
        let mut depleted = umbral;
        depleted.influence_fields[3] = 199;
        let cases = [
            (
                entry(BioluminescentFungal, HexapodArthropod),
                LocomotionMode::HexapodTripod,
                EntropyCell {
                    soil_moisture_mu: 620,
                    ..grove()
                },
                EntropyCell {
                    soil_moisture_mu: 540,
                    ..grove()
                },
            ),
            (
                entry(CrystallineCaverns, ArmoredCarapace),
                LocomotionMode::QuadrupedTrot,
                stone,
                grove(),
            ),
            (
                entry(VolcanicExtreme, SerpentineSegmented),
                LocomotionMode::Slither,
                warm_rock,
                EntropyCell {
                    lava_mu: 5,
                    ..warm_rock
                },
            ),
            (
                entry(MicrofaunaTinyLife, HexapodArthropod),
                LocomotionMode::HexapodTripod,
                EntropyCell {
                    soil_moisture_mu: 605,
                    ..grove()
                },
                EntropyCell {
                    soil_moisture_mu: 549,
                    ..grove()
                },
            ),
            (
                entry(CorruptedAfflicted, MyceloidBiped),
                LocomotionMode::BipedWalk,
                umbral,
                depleted,
            ),
            (
                entry(XenomorphicUnknown, GelatinousAmoeboid),
                LocomotionMode::HopBounce,
                umbral,
                EntropyCell {
                    water_mu: 100,
                    ..umbral
                },
            ),
        ];
        for (entry, native_mode, valid, blocked) in cases {
            let stage = DevelopmentalStage::MatureAdult;
            let bytes = card(entry, stage);
            assert_eq!(supported_motion(entry, stage), Some(FieldMotion::Ground));
            let mut realm = surface();
            for x in 6..=12 {
                for y in 6..=12 {
                    realm.set_cell(x, y, blocked).unwrap();
                }
            }
            realm.set_cell(8, 8, valid).unwrap();
            realm.set_cell(9, 8, valid).unwrap();
            let terrain = |x, y| realm.get_cell(i32::from(x), i32::from(y));
            let mut f = FieldSpecimens::new(32, 0).unwrap();
            let snapshot = f.encode();
            let forged = card(fish(), stage);
            assert_eq!(
                f.deploy(entry, &forged, 8, 8, terrain, |_, _| false),
                Err(FieldError::CardMismatch)
            );
            let mut damaged = bytes;
            let last = damaged.len() - 1;
            damaged[last] ^= 1;
            assert_eq!(
                f.deploy(entry, &damaged, 8, 8, terrain, |_, _| false),
                Err(FieldError::Card)
            );
            assert_eq!(
                f.deploy(entry, &bytes, 8, 7, terrain, |_, _| false),
                Err(FieldError::Habitat)
            );
            assert_eq!(f.encode(), snapshot);
            let id = f
                .deploy(entry, &bytes, 8, 8, terrain, |_, _| false)
                .unwrap();
            for tick in 1..=4 {
                f.step(tick, terrain, |_, _| false).unwrap();
            }
            let mut cold = FieldSpecimens::decode(&f.encode(), 32, 4).unwrap();
            let mut moved = false;
            for tick in 5..=16 {
                let next = f.step(tick, terrain, |_, _| false).unwrap();
                assert_eq!(cold.step(tick, terrain, |_, _| false).unwrap(), next);
                assert_eq!(cold.encode(), f.encode());
                let actor = cold.get(id).unwrap();
                assert_eq!(actor.card(), &bytes);
                assert_eq!(actor.organism().locomotion, native_mode);
                assert!(matches!(actor.tile(), (8, 8) | (9, 8)));
                assert_eq!(actor.health(), HEALTH);
                if actor.moved_last() {
                    moved = true;
                    let pose = cold.pose(id).unwrap();
                    let clip = CreatureClip::Walk;
                    let native = evaluate_creature_pose(
                        actor.organism(),
                        clip,
                        tick as usize % clip.frame_count(),
                    );
                    assert_eq!(pose.bone_segments, native.bone_segments);
                    assert_eq!(pose.root_world_x.to_bits(), native.root_world_x.to_bits());
                }
            }
            assert!(moved);
        }
    }

    #[test]
    fn native_amoeboid_pulse_changes_sdf_body_proportions_not_just_position() {
        use eidolith_ethelia::{
            anatomy::{build_organism_sdf, PrimKind},
            chroma_bio::generate_bio_palette,
        };
        let specimen = entry(KingdomId::XenomorphicUnknown, BodyPlan::GelatinousAmoeboid);
        let org = author(313, 3, specimen, DevelopmentalStage::MatureAdult)
            .unwrap()
            .organism;
        assert_eq!(org.locomotion, LocomotionMode::HopBounce);
        let palette = generate_bio_palette(
            specimen.kingdom,
            org.hue_primary_deg,
            org.hue_accent_deg,
            org.blueprint.affliction.as_ref(),
        );
        let clip = CreatureClip::Walk;
        let dome = |frame| {
            let pose = evaluate_creature_pose(&org, clip, frame);
            let sdf = build_organism_sdf(&org, &palette, &pose.hints, 0.0, pose.root_world_x);
            let PrimKind::Ellipsoid { r } = sdf.parts[0].kind else {
                panic!("native amoeboid dome is not an ellipsoid");
            };
            (pose.hints.pulse_scale, r)
        };
        let (compressed, wide) = dome(clip.frame_count() / 4);
        let (stretched, narrow) = dome(clip.frame_count() * 3 / 4);
        assert!(compressed > 1.0 && stretched < 1.0);
        assert!(wide.x > narrow.x && wide.y < narrow.y);
    }
}

mod awakening;
pub use awakening::AwakenReject;
pub(crate) use awakening::VEGETATION_COST as AWAKEN_VEGETATION_COST;

pub(crate) fn valid_field_id(id: u64) -> bool {
    (FIRST_ID..u64::MAX).contains(&id)
}
