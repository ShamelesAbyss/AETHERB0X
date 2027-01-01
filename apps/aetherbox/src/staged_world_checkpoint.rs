//! Internal producer and partial core reader for bounded live owners.
//! This stages data only, not an ABJ replacement or World restore.
//! Host state and histories not claimed by individual codecs are excluded.
//! Calamities restore from observed CAL1 authority, never current terrain
//! replayed as if it were historical terrain.
use crate::{
    atlas_projection::{AtlasProjection, ProjectionError},
    biome_creep::BiomeCreep,
    calamity_tape::{CalamityTape, TapeError},
    checkpoint_sections::{
        decode_sections, encode_sections, Binding, SectionError, SectionTag, Sections,
    },
    civilizations::CivicHistoryError,
    era_checkpoint::{EraCheckpoint, EraCheckpointError},
    footbridges::{BridgeError, Footbridges},
    industry::{CraftReceipt, Industry, IndustryCheckpointError},
    nexus_cursor::{CursorError, NexusCursor},
    realm_capsule::{
        decode_realm_capsule_profile, encode_realm_capsule_profile, CapsuleError, RealmCapsule,
    },
    staged_population_report::{ReportError, StagedPopulationReport},
    staged_presentation_cursors::{CursorError as PresentationCursorError, PresentationCursors},
    staged_realm_history::{HistoryError, RealmHistory},
    staged_realm_identity::{IdentityError, RealmIdentity},
    tornadoes::{StormError, StormReceipt, Tornadoes},
    Ruleset, World,
};
use eidolith::{atlas::AtlasStreamer, nexus::NexusEngine};
use std::fmt;

// ACS1 reserves 256 KiB for this section. The standalone CAL1 diagnostic
// allows larger tapes, but those cannot be placed in this world envelope.
const MAX_STAGED_CALAMITY_BYTES: usize = 256 * 1024;

#[derive(Debug)]
pub enum StagedWorldError {
    UnsupportedModernWorld,
    Calamity(TapeError),
    CalamityTooLarge,
    CalamityClock,
    UnsupportedFarmhandHistory,
    Tornado(StormError),
    MigrationRequiresJournal,
    CivicExpansionRequiresJournal,
    Footbridge(BridgeError),
    FootbridgeSponsor,
    GroundCivic(CapsuleError),
    Atlas(ProjectionError),
    Era(EraCheckpointError),
    Envelope(SectionError),
    Biome,
    EraPowerMismatch,
    TickMismatch,
    Industry(IndustryCheckpointError),
    IndustryTownMismatch,
    NeedDebitVerifier,
    Nexus(CursorError),
    History(HistoryError),
    CivicFlight(CivicHistoryError),
    Identity(IdentityError),
    Presentation(PresentationCursorError),
    PopulationReport(ReportError),
}
impl fmt::Display for StagedWorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "staged world checkpoint: {self:?}")
    }
}
impl std::error::Error for StagedWorldError {}

/// Capture authoritative owned values without changing the live world or
/// paying any receipt again. Derived caches are intentionally omitted.
pub fn capture_staged_world(world: &World) -> Result<Vec<u8>, StagedWorldError> {
    capture_profile(world, Ruleset::V010)
}

#[cfg(any(test, feature = "private-durable-preview"))]
pub(crate) fn capture_modern_world_for_test(world: &World) -> Result<Vec<u8>, StagedWorldError> {
    if world.ruleset() != Ruleset::V020
        || world.trails.is_some()
        || world.bridges.is_some()
        || !world.bridged_caravans.is_empty()
    {
        return Err(StagedWorldError::UnsupportedModernWorld);
    }
    capture_profile(world, Ruleset::V020)
}

fn capture_profile(world: &World, ruleset: Ruleset) -> Result<Vec<u8>, StagedWorldError> {
    // The private snapshot has no farmhand section or replay witness yet.
    // Fail closed even after clearing an order: it may have changed prior work.
    // An enabled historical policy could launch on any accepted tick;
    // do not silently omit it from the existing staged/fast snapshot.
    if world.civic_expansion_history {
        return Err(StagedWorldError::CivicExpansionRequiresJournal);
    }
    if world.civilizations().has_migration_history() {
        return Err(StagedWorldError::MigrationRequiresJournal);
    }
    if world.farmhand_history {
        return Err(StagedWorldError::UnsupportedFarmhandHistory);
    }
    let binding = Binding {
        side: world.side(),
        seed: world.seed(),
        tick: world.tick(),
    };
    let tape = world.staged_calamities();
    if tape.tick() != binding.tick {
        return Err(StagedWorldError::CalamityClock);
    }
    let calamities = match ruleset {
        Ruleset::V010 => tape.encode(),
        #[cfg(any(test, feature = "private-durable-preview"))]
        Ruleset::V020 => tape.encode_v020_proof(),
        #[cfg(not(any(test, feature = "private-durable-preview")))]
        Ruleset::V020 => return Err(StagedWorldError::UnsupportedModernWorld),
    }
    .map_err(StagedWorldError::Calamity)?;
    if calamities.len() > MAX_STAGED_CALAMITY_BYTES {
        return Err(StagedWorldError::CalamityTooLarge);
    }
    let base = encode_realm_capsule_profile(
        binding.side,
        binding.seed,
        &world.surface,
        &world.clock,
        world.civilizations(),
        world.age,
        ruleset,
    )
    .map_err(StagedWorldError::GroundCivic)?;
    let atlas = AtlasProjection::capture(world).map_err(StagedWorldError::Atlas)?;
    let era = EraCheckpoint::capture(
        binding.tick,
        world.age,
        world.age_cycle(),
        world.age_changes().copied(),
    )
    .map_err(StagedWorldError::Era)?;
    let mut sections = vec![
        (SectionTag::GroundCivicAge, base),
        (
            SectionTag::BiomeSubstrate,
            world.biome_creep.checkpoint_substrate().to_vec(),
        ),
        (SectionTag::AtlasOverrides, atlas.encode()),
        (SectionTag::Bestiary, world.bestiary().encode()),
    ];
    if let Some(p) = world.population() {
        sections.push((SectionTag::Population, p.encode()));
    }
    if let Some(p) = world.exotics() {
        sections.push((SectionTag::Exotics, p.encode()));
    }
    if let Some(p) = world.field() {
        sections.push((SectionTag::Field, p.encode()));
    }
    if let Some(p) = world.skyfronts() {
        sections.push((SectionTag::Skyfront, p.encode()));
    }
    if let Some(p) = world.crops() {
        sections.push((SectionTag::Crop, p.encode()));
    }
    if let Some(p) = world.settlers() {
        sections.push((SectionTag::Settler, p.encode()));
    }
    sections.push((SectionTag::Mire, world.mire().encode()));
    sections.push((SectionTag::Rune, world.runes().encode()));
    sections.push((SectionTag::Industry, world.industry().encode_checkpoint()));
    sections.push((SectionTag::CalamityTranscript, calamities));
    sections.push((SectionTag::EraHistory, era.encode()));
    let cursor = world
        .staged_nexus_cursor()
        .map_err(StagedWorldError::Nexus)?;
    sections.push((SectionTag::NexusCursor, cursor.encode().to_vec()));
    let history = RealmHistory::capture(world).map_err(StagedWorldError::History)?;
    sections.push((SectionTag::RealmHistory, history.encode()));
    let civic_flight = world
        .civilizations()
        .encode_civic_flight_history()
        .map_err(StagedWorldError::CivicFlight)?;
    sections.push((SectionTag::CivicFlight, civic_flight));
    let identity = RealmIdentity::capture(world).map_err(StagedWorldError::Identity)?;
    sections.push((SectionTag::Identity, identity.encode()));
    let presentation =
        PresentationCursors::capture(world).map_err(StagedWorldError::Presentation)?;
    sections.push((SectionTag::PresentationCursor, presentation.encode()));
    if world.population().is_some() {
        let report =
            StagedPopulationReport::capture(world).map_err(StagedWorldError::PopulationReport)?;
        sections.push((SectionTag::PopulationReport, report.encode().to_vec()));
    }
    if let Some(storms) = world.tornadoes() {
        let snapshot = storms
            .checkpoint(world.tornado_receipts().copied())
            .map_err(StagedWorldError::Tornado)?;
        sections.push((SectionTag::Tornado, snapshot));
    }
    if let Some(bridges) = world.footbridges() {
        sections.push((SectionTag::Footbridge, bridges.encode()));
    }
    let borrowed: Vec<_> = sections
        .iter()
        .map(|(tag, v)| (*tag, v.as_slice()))
        .collect();
    encode_sections(binding, &borrowed).map_err(StagedWorldError::Envelope)
}

/// Independently decoded core subset. This is not sufficient to install a
/// live realm. Optional owner sections are still available as borrowed
/// bytes; they are not activated, semantically checked, or discarded here.
pub struct StagedCore<'a> {
    pub capsule: RealmCapsule,
    pub era: Option<EraCheckpoint>,
    pub biome: BiomeCreep,
    pub atlas_projection: AtlasProjection,
    pub atlas: AtlasStreamer,
    pub industry: Option<Industry>,
    pub nexus: Option<NexusEngine>,
    pub history: Option<RealmHistory>,
    /// Absent only for legacy envelopes from the empty-only producer.
    pub calamity_tape: Option<CalamityTape>,
    pub(crate) bridges: Option<Footbridges>,
    pub(crate) tornado: Option<(Tornadoes, std::collections::VecDeque<StormReceipt>)>,
    sections: Sections<'a>,
}

impl<'a> StagedCore<'a> {
    /// Enumerate exact sections still needing owner-specific restore. This
    /// reader deliberately does not infer missing logs or reset their state.
    pub fn unrestored_sections(&self) -> impl Iterator<Item = (SectionTag, &'a [u8])> + '_ {
        self.sections.iter().filter(|(tag, _)| {
            !matches!(
                tag,
                SectionTag::GroundCivicAge
                    | SectionTag::BiomeSubstrate
                    | SectionTag::AtlasOverrides
                    | SectionTag::Industry
                    | SectionTag::EraHistory
                    | SectionTag::NexusCursor
                    | SectionTag::RealmHistory
                    | SectionTag::CivicFlight
                    | SectionTag::Footbridge
                    | SectionTag::Tornado
                    | SectionTag::CalamityTranscript
            )
        })
    }
}

/// Stage approved checkpoint bytes without touching a running world. A
/// paid workshop requires an authoritative read-only proof per exact debit.
/// No fabricated stock transfer is performed here.
pub fn decode_core<'a>(
    bytes: &'a [u8],
    binding: Binding,
    verify_debit: Option<&dyn Fn(&CraftReceipt) -> bool>,
) -> Result<StagedCore<'a>, StagedWorldError> {
    decode_core_profile(bytes, binding, verify_debit, Ruleset::V010)
}

pub(crate) fn decode_core_profile<'a>(
    bytes: &'a [u8],
    binding: Binding,
    verify_debit: Option<&dyn Fn(&CraftReceipt) -> bool>,
    ruleset: Ruleset,
) -> Result<StagedCore<'a>, StagedWorldError> {
    let sections = decode_sections(bytes, binding).map_err(StagedWorldError::Envelope)?;
    let needed = |tag| {
        sections
            .get(tag)
            .ok_or(StagedWorldError::Envelope(SectionError::MissingRequired(
                tag,
            )))
    };
    let mut capsule = decode_realm_capsule_profile(
        needed(SectionTag::GroundCivicAge)?,
        binding.side,
        binding.seed,
        ruleset,
    )
    .map_err(StagedWorldError::GroundCivic)?;
    if capsule.tick() != binding.tick {
        return Err(StagedWorldError::TickMismatch);
    }
    let era = sections
        .get(SectionTag::EraHistory)
        .map(|payload| EraCheckpoint::decode(payload, binding.tick))
        .transpose()
        .map_err(StagedWorldError::Era)?;
    if era
        .as_ref()
        .is_some_and(|e| e.power().encode() != capsule.age.encode())
    {
        return Err(StagedWorldError::EraPowerMismatch);
    }
    let biome = BiomeCreep::decode_substrate(needed(SectionTag::BiomeSubstrate)?)
        .ok_or(StagedWorldError::Biome)?;
    let atlas_projection = AtlasProjection::decode(needed(SectionTag::AtlasOverrides)?)
        .map_err(StagedWorldError::Atlas)?;
    let industry = if let Some(payload) = sections.get(SectionTag::Industry) {
        let mut town_mismatch = false;
        let verified = Industry::decode_checkpoint_verified(payload, binding.tick, |receipt| {
            if !capsule
                .civic
                .towns()
                .iter()
                .any(|t| t.id == receipt.town_id && t.culture == receipt.culture)
            {
                town_mismatch = true;
                return false;
            }
            verify_debit.is_some_and(|proof| proof(receipt))
        });
        Some(match verified {
            Ok(state) => state,
            Err(IndustryCheckpointError::DebitUnverified) if town_mismatch => {
                return Err(StagedWorldError::IndustryTownMismatch);
            }
            Err(IndustryCheckpointError::DebitUnverified) if verify_debit.is_none() => {
                return Err(StagedWorldError::NeedDebitVerifier);
            }
            Err(other) => return Err(StagedWorldError::Industry(other)),
        })
    } else {
        None
    };
    let nexus = sections
        .get(SectionTag::NexusCursor)
        .map(|payload| {
            NexusCursor::decode(payload, binding.seed, binding.side, binding.tick)?.reopen()
        })
        .transpose()
        .map_err(StagedWorldError::Nexus)?;
    let history = sections
        .get(SectionTag::RealmHistory)
        .map(|payload| RealmHistory::decode(payload, binding))
        .transpose()
        .map_err(StagedWorldError::History)?;
    if let Some(payload) = sections.get(SectionTag::CivicFlight) {
        #[cfg(any(test, feature = "private-durable-preview"))]
        if ruleset == Ruleset::V020
            && capsule
                .civic
                .encode_civic_flight_history()
                .map_err(StagedWorldError::CivicFlight)?
                != payload
        {
            // The CVB proof already owns this exact tail. Do not let a
            // second, structurally valid section overwrite those receipts.
            return Err(StagedWorldError::UnsupportedModernWorld);
        }
        capsule
            .civic
            .restore_civic_flight_history(payload)
            .map_err(StagedWorldError::CivicFlight)?;
    }
    let calamity_tape = sections
        .get(SectionTag::CalamityTranscript)
        .map(|payload| {
            let tape = match ruleset {
                Ruleset::V010 => CalamityTape::decode(payload, binding.side, binding.tick),
                #[cfg(any(test, feature = "private-durable-preview"))]
                Ruleset::V020 => {
                    CalamityTape::decode_v020_proof(payload, binding.side, binding.tick)
                }
                #[cfg(not(any(test, feature = "private-durable-preview")))]
                Ruleset::V020 => return Err(StagedWorldError::UnsupportedModernWorld),
            }
            .map_err(StagedWorldError::Calamity)?;
            let canonical = match ruleset {
                Ruleset::V010 => tape.encode(),
                #[cfg(any(test, feature = "private-durable-preview"))]
                Ruleset::V020 => tape.encode_v020_proof(),
                #[cfg(not(any(test, feature = "private-durable-preview")))]
                Ruleset::V020 => return Err(StagedWorldError::UnsupportedModernWorld),
            }
            .map_err(StagedWorldError::Calamity)?;
            if canonical != payload {
                return Err(StagedWorldError::Calamity(TapeError::Diverged));
            }
            Ok(tape)
        })
        .transpose()?;
    let tornado = sections
        .get(SectionTag::Tornado)
        .map(|bytes| Tornadoes::restore_checkpoint(bytes, binding.side, binding.tick))
        .transpose()
        .map_err(StagedWorldError::Tornado)?;
    let bridges = sections
        .get(SectionTag::Footbridge)
        .map(|bytes| {
            let decks =
                Footbridges::decode(binding.side, bytes).map_err(StagedWorldError::Footbridge)?;
            for deck in decks.bridges() {
                // A completed deck survives depopulation and changed territory.
                // Sponsor identity is immutable; current traversal is separately checked.
                if !capsule
                    .civic
                    .towns()
                    .iter()
                    .any(|town| town.id == deck.spec.town)
                {
                    return Err(StagedWorldError::FootbridgeSponsor);
                }
            }
            Ok(decks)
        })
        .transpose()?;
    let atlas = atlas_projection
        .restore(binding.seed, binding.side)
        .map_err(StagedWorldError::Atlas)?;
    Ok(StagedCore {
        capsule,
        era,
        biome,
        atlas_projection,
        atlas,
        industry,
        nexus,
        history,
        calamity_tape,
        tornado,
        bridges,
        sections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{civilizations::Culture, Input, Preset, Tool};

    #[test]
    fn actual_world_produces_bound_reopenable_owner_sections_without_mutation() {
        let seed = 4507;
        let mut world = World::new(seed, Preset::BoxWorld, 32).unwrap();
        let (x, y) = (5..27)
            .flat_map(|y| (5..27).map(move |x| (x, y)))
            .find(|&(x, y)| {
                world.cell(x, y).is_some_and(|c| {
                    c.material.is_solid() && c.water_mu == 0 && c.lava_mu == 0 && !c.burning
                })
            })
            .unwrap();
        let town = world.found(Culture::Dawnfolk, x, y).unwrap();
        world
            .apply(Input {
                tick: 0,
                x: x + 1,
                y,
                tool: Tool::Rain,
            })
            .unwrap();
        world.set_age(0, crate::powers::Age::Seedtide).unwrap();
        world.set_age_cycle(true).unwrap();
        for _ in 0..2 {
            world.advance().unwrap();
        }
        let original = world.canonical_bytes().unwrap();
        let mut bytes = capture_staged_world(&world).unwrap();
        let binding = Binding {
            seed,
            side: 32,
            tick: 2,
        };
        let staged = decode_core(&bytes, binding, None).unwrap();
        let tape = staged.calamity_tape.unwrap();
        assert_eq!(tape.tick(), 2);
        assert_eq!(
            tape.encode().unwrap(),
            world.staged_calamities().encode().unwrap()
        );
        assert!(tape.scene().encounters().is_empty());

        let stored = decode_sections(&bytes, binding).unwrap();
        let reopened = crate::realm_capsule::decode_realm_capsule(
            stored.get(SectionTag::GroundCivicAge).unwrap(),
            32,
            seed,
        )
        .unwrap();
        assert_eq!(reopened.tick(), 2);
        assert_eq!(reopened.civic.towns()[0].id, town);
        assert_eq!(
            reopened.civic.state_hash(),
            world.civilizations().state_hash()
        );
        assert_eq!(
            reopened.ground.surface.state_hash(),
            world.surface.state_hash()
        );
        let saved_biome =
            BiomeCreep::decode_substrate(stored.get(SectionTag::BiomeSubstrate).unwrap()).unwrap();
        assert_eq!(
            saved_biome.substrate_hash(),
            world.biome_creep.substrate_hash()
        );
        let era = EraCheckpoint::decode(stored.get(SectionTag::EraHistory).unwrap(), 2).unwrap();
        assert_eq!(era.cycle_due(), Some(96));
        assert_eq!(era.power(), reopened.age);
        assert_eq!(world.canonical_bytes().unwrap(), original);
        bytes[40] ^= 1;
        assert!(decode_sections(&bytes, binding).is_err());
    }

    #[test]
    fn core_stages_exact_native_tick_and_reports_unrestored_owners() {
        use eidolith::entropy::{EntropyCell, EntropyMaterial};
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        for y in 13..=19 {
            for x in 13..=19 {
                world
                    .surface
                    .set_cell(
                        x,
                        y,
                        EntropyCell {
                            material: EntropyMaterial::Timber,
                            vegetation_mu: 960,
                            fuel_mu: 800,
                            soil_moisture_mu: 550,
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
        }
        let town = world.found(Culture::Dawnfolk, 16, 16).unwrap();
        world
            .apply(Input {
                tick: 0,
                x: 3,
                y: 4,
                tool: Tool::Rain,
            })
            .unwrap();
        world
            .apply(Input {
                tick: 0,
                x: 3,
                y: 4,
                tool: Tool::Paint(EntropyMaterial::Soil),
            })
            .unwrap();
        for _ in 0..2 {
            world.advance().unwrap();
        }
        let seed = world.seed();
        let binding = Binding {
            side: 32,
            seed,
            tick: world.tick(),
        };
        let bytes = capture_staged_world(&world).unwrap();
        let mut core = decode_core(&bytes, binding, None).unwrap();
        assert_eq!(core.capsule.civic.towns()[0].id, town);
        assert_eq!(
            core.atlas.sample_authoritative(3, 4).unwrap(),
            EntropyMaterial::Soil as u16
        );
        assert!(core.era.is_some() && core.industry.is_some());
        let tags: Vec<_> = core.unrestored_sections().map(|(k, _)| k).collect();
        assert_eq!(
            tags,
            [
                SectionTag::Bestiary,
                SectionTag::Mire,
                SectionTag::Rune,
                SectionTag::Identity,
                SectionTag::PresentationCursor
            ]
        );

        // Only the selected native owners are replayed here; world FX,
        // schedulers and other registries are not admitted into this proof.
        core.biome.step(&mut core.capsule.ground.surface).unwrap();
        core.capsule.ground.surface.step_tick(None).unwrap();
        core.capsule.ground.clock.step_tick(None).unwrap();
        let tick = core.capsule.tick();
        let ground = std::cell::RefCell::new(&mut core.capsule.ground.surface);
        core.capsule.civic.step_measured(
            tick,
            |x, y| ground.borrow().get_cell(i32::from(x), i32::from(y)),
            |id| core.industry.as_ref().unwrap().equipment(id),
            |x, y, job, amount| crate::harvest_real(&mut ground.borrow_mut(), x, y, job, amount),
        );
        world.advance().unwrap();
        assert_eq!(tick, world.tick());
        assert_eq!(
            core.capsule.civic.state_hash(),
            world.civilizations.state_hash()
        );
        assert_eq!(
            core.capsule.ground.surface.encode_ent1().unwrap(),
            world.surface.encode_ent1().unwrap()
        );
        assert_eq!(
            core.capsule.ground.clock.encode_chr1().unwrap(),
            world.clock.encode_chr1().unwrap()
        );

        let view = decode_sections(&bytes, binding).unwrap();
        let replacing = |target, replacement: &[u8]| {
            let entries = view
                .iter()
                .map(|(tag, payload)| (tag, if tag == target { replacement } else { payload }))
                .collect::<Vec<_>>();
            encode_sections(binding, &entries).unwrap()
        };
        let mut invalid_atlas = view.get(SectionTag::AtlasOverrides).unwrap().to_vec();
        *invalid_atlas.last_mut().unwrap() ^= 1;
        assert!(matches!(
            decode_core(
                &replacing(SectionTag::AtlasOverrides, &invalid_atlas),
                binding,
                None
            ),
            Err(StagedWorldError::Atlas(ProjectionError::Checksum))
        ));
        let mut age_bytes = [0; 9];
        age_bytes[0] = crate::powers::Age::Seedtide as u8;
        let different_era = EraCheckpoint::capture(
            binding.tick,
            crate::powers::PowerState::decode(&age_bytes, binding.tick).unwrap(),
            None,
            [crate::AgeChange {
                tick: 0,
                previous: crate::powers::Age::Stillglass,
                next: crate::powers::Age::Seedtide,
            }],
        )
        .unwrap()
        .encode();
        assert!(matches!(
            decode_core(
                &replacing(SectionTag::EraHistory, &different_era),
                binding,
                None
            ),
            Err(StagedWorldError::EraPowerMismatch)
        ));
        assert!(matches!(
            decode_core(
                &replacing(SectionTag::CalamityTranscript, b"TEST"),
                binding,
                None,
            ),
            Err(StagedWorldError::Calamity(TapeError::Invalid))
        ));
        let legacy = view
            .iter()
            .filter(|(tag, _)| *tag != SectionTag::CalamityTranscript)
            .collect::<Vec<_>>();
        let legacy = encode_sections(binding, &legacy).unwrap();
        assert!(decode_core(&legacy, binding, None)
            .unwrap()
            .calamity_tape
            .is_none());
    }

    #[test]
    fn actual_world_capture_stages_live_calamity_tape_and_keeps_mass_report_borrowed() {
        use crate::{calamities::CalamityKind, staged_life_owners::decode_life_owners};
        use eidolith::entropy::EntropyMaterial;

        let seed = 7;
        let mut world = World::new(seed, Preset::BoxWorld, 48).unwrap();
        let (x, y) = (13..35)
            .flat_map(|y| (13..35).map(move |x| (x, y)))
            .find(|&(x, y)| {
                world.cell(x, y).is_some_and(|c| {
                    c.material.is_solid()
                        && !c.burning
                        && c.lava_mu == 0
                        && c.water_mu <= 32
                        && !matches!(
                            c.material,
                            EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone
                        )
                        && (c.material != EntropyMaterial::Stone || c.elevation_cm < 2_200)
                })
            })
            .expect("real dry interior");
        let id = world.summon(CalamityKind::Cindercoil, x, y).unwrap();
        let fired = |world: &World| {
            world.calamities().receipts().any(
                |r| matches!(r.kind, crate::calamities::ReceiptKind::Pattern { count } if count>0),
            )
        };
        for _ in 0..96 {
            world.advance().unwrap();
            if fired(&world) {
                break;
            }
        }
        assert_eq!(world.calamities().encounters()[0].boss.id, id);
        assert!(fired(&world));
        let binding = Binding {
            seed,
            side: 48,
            tick: world.tick(),
        };
        let bytes = capture_staged_world(&world).unwrap();
        let staged = decode_core(&bytes, binding, None).unwrap();
        let tape = staged.calamity_tape.unwrap();
        assert_eq!(tape.scene().state_hash(), world.calamities().state_hash());
        assert!(tape.scene().receipts().eq(world.calamities().receipts()));
        assert_eq!(tape.scene().projectiles(), world.calamities().projectiles());
        assert_eq!(
            tape.scene().terrain_reactions(),
            world.calamities().terrain_reactions()
        );
        let view = decode_sections(&bytes, binding).unwrap();
        assert!(view.get(SectionTag::PopulationReport).is_none());

        let mut mass = World::new(seed, Preset::BoxWorld, 32).unwrap();
        assert!(mass.populate(100).unwrap() > 0);
        mass.advance().unwrap();
        let binding = Binding {
            seed,
            side: 32,
            tick: mass.tick(),
        };
        let bytes = capture_staged_world(&mass).unwrap();
        let staged = decode_core(&bytes, binding, None).unwrap();
        assert!(staged
            .unrestored_sections()
            .any(|(tag, _)| tag == SectionTag::PopulationReport));
        let owners = decode_life_owners(&staged).unwrap();
        let report = decode_sections(&bytes, binding)
            .unwrap()
            .get(SectionTag::PopulationReport)
            .unwrap();
        assert_eq!(
            report,
            StagedPopulationReport::capture(&mass).unwrap().encode()
        );
        assert_eq!(
            owners.population.unwrap().encode(),
            mass.population().unwrap().encode()
        );
    }

    #[test]
    fn authoritative_world_stages_active_outdoor_owners() {
        use crate::{
            powers::Direction,
            runic_patterns::{Rule, Stamp},
            skyfronts::{FrontKind, FrontSpec},
            staged_land_owners::decode_land_owners,
        };
        use eidolith::entropy::EntropyMaterial;
        let mut world = World::new(7, Preset::BoxWorld, 32).unwrap();
        for y in 8..13 {
            for x in 8..13 {
                world
                    .apply(Input {
                        tick: 0,
                        x,
                        y,
                        tool: Tool::Paint(EntropyMaterial::Soil),
                    })
                    .unwrap();
            }
        }
        world.cast_mire(10, 10).unwrap();
        world
            .seed_runes([8, 8], [5, 5], Rule::Life, Stamp::Block)
            .unwrap();
        world
            .cast_skyfront(FrontSpec {
                x: 10,
                y: 10,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 1,
                steps: 6,
            })
            .unwrap();
        world.advance().unwrap();
        let bytes = capture_staged_world(&world).unwrap();
        let binding = Binding {
            side: 32,
            seed: 7,
            tick: 1,
        };
        let core = decode_core(&bytes, binding, None).unwrap();
        let cold = decode_land_owners(&core).unwrap();
        assert_eq!(
            core.history.as_ref().unwrap().skyfronts(),
            world.skyfront_receipts().copied().collect::<Vec<_>>()
        );
        assert_eq!(
            core.nexus.as_ref().unwrap().capture_snapshot(),
            world.nexus.capture_snapshot()
        );
        assert_eq!(
            core.capsule
                .civic
                .civic_flight_history()
                .collect::<Vec<_>>(),
            world
                .civilizations()
                .civic_flight_history()
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            cold.skyfronts.unwrap().encode(),
            world.skyfronts().unwrap().encode()
        );
        assert_eq!(cold.runes.unwrap().encode(), world.runes().encode());
        assert_eq!(cold.mire.unwrap().encode(), world.mire().encode());
        assert!(cold.crops.is_none() && cold.settlers.is_none());
    }

    #[test]
    fn already_paid_real_workshop_requires_a_read_only_receipt_match() {
        use eidolith::entropy::EntropyMaterial;
        let mut world = World::new(2, Preset::BoxWorld, 32).unwrap();
        let input = |world: &mut World, x, y, tool| {
            world
                .apply(Input {
                    tick: world.tick(),
                    x,
                    y,
                    tool,
                })
                .unwrap();
        };
        let patch = |world: &mut World, material| {
            for y in 13u16..=19 {
                for x in 7u16..=13 {
                    if x.abs_diff(10) + y.abs_diff(16) <= 3 {
                        input(world, x, y, Tool::Paint(material));
                    }
                }
            }
        };
        for _ in 0..3 {
            input(&mut world, 10, 16, Tool::Raise);
        }
        patch(&mut world, EntropyMaterial::Timber);
        let town = world.found(Culture::Stonekin, 10, 16).unwrap();
        let mut current = EntropyMaterial::Timber;
        for _ in 0..48 {
            let t = world.civilizations().towns()[0];
            let next = if t.wood < 12 || t.food < u16::from(t.residents) * 6 + 8 {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Stone
            };
            if next != current || (next == EntropyMaterial::Timber && world.tick() % 2 == 0) {
                current = next;
                patch(&mut world, current);
            }
            world.advance().unwrap();
            if !world.craft_receipts().is_empty() {
                break;
            }
        }
        assert!(
            !world.craft_receipts().is_empty(),
            "no genuine workshop: {:?}",
            world.civilizations().towns()
        );
        let binding = Binding {
            side: 32,
            seed: world.seed(),
            tick: world.tick(),
        };
        let staged = capture_staged_world(&world).unwrap();
        assert!(matches!(
            decode_core(&staged, binding, None),
            Err(StagedWorldError::NeedDebitVerifier)
        ));
        assert!(matches!(
            decode_core(&staged, binding, Some(&|_| false)),
            Err(StagedWorldError::Industry(
                IndustryCheckpointError::DebitUnverified
            ))
        ));
        let good = decode_core(
            &staged,
            binding,
            Some(&|receipt| world.craft_receipts().contains(receipt)),
        )
        .unwrap();
        assert_eq!(
            good.industry.unwrap().tier(town),
            world.industry().tier(town)
        );
        assert_eq!(good.capsule.civic.towns(), world.civilizations().towns());
        use crate::staged_world_install::{reopen_world, InstallError};
        assert!(matches!(
            reopen_world(&staged, binding, Preset::BoxWorld, None),
            Err(InstallError::Core(StagedWorldError::NeedDebitVerifier))
        ));
        let resumed = reopen_world(
            &staged,
            binding,
            Preset::BoxWorld,
            Some(&|receipt| world.craft_receipts().contains(receipt)),
        )
        .unwrap();
        assert_eq!(
            resumed.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        assert_eq!(resumed.craft_receipts(), world.craft_receipts());
    }
}
