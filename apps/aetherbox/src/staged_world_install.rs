//! Experimental cold resume for validated local realms.
//! Not an Android slot format. Presentation interpolation and ephemeral FX
//! restart cold; authoritative game clocks, state and queues do not.
use crate::{
    checkpoint_sections::{decode_sections, Binding, SectionError, SectionTag},
    industry::CraftReceipt,
    nexus_cursor::{CursorError, NexusCursor},
    staged_land_owners::{decode_land_owners, LandOwnerError},
    staged_life_owners::{decode_life_owners, LifeOwnerError},
    staged_population_report::{ReportError, StagedPopulationReport},
    staged_presentation_cursors::{CursorError as PresentationError, PresentationCursors},
    staged_realm_identity::{IdentityError, RealmIdentity},
    staged_world_checkpoint::{decode_core_profile, StagedWorldError},
    Preset, Ruleset, World,
};
use eidolith::aegis_governor::{AegisGovernor, AegisProfile, HostHardwareLimits};
use std::{cell::RefCell, collections::BTreeMap, fmt};

#[derive(Debug)]
pub enum InstallError {
    Envelope(SectionError),
    Core(StagedWorldError),
    Land(LandOwnerError),
    Life(LifeOwnerError),
    Identity(IdentityError),
    Presentation(PresentationError),
    Nexus(CursorError),
    Missing(SectionTag),
    Population(ReportError),
    UnexpectedPopulationReport,
    FootbridgeBinding,
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "experimental world resume: {self:?}")
    }
}
impl std::error::Error for InstallError {}

/// Returns a staged private World only after all required inputs validate.
/// `expected_preset` must come from the independently known local realm
/// descriptor, and paid workshop debits require an authoritative witness.
/// No active host is modified, and it is not safe for arbitrary external
/// saves to manufacture a witness from the bytes being loaded.
pub fn reopen_world(
    bytes: &[u8],
    binding: Binding,
    expected_preset: Preset,
    verify_paid: Option<&dyn Fn(&CraftReceipt) -> bool>,
) -> Result<World, InstallError> {
    reopen_world_with_journal(bytes, binding, expected_preset, verify_paid, None)
}

/// Only the existing authenticated host cache passes the bound journal.
pub(crate) fn reopen_world_with_journal(
    bytes: &[u8],
    binding: Binding,
    expected_preset: Preset,
    verify_paid: Option<&dyn Fn(&CraftReceipt) -> bool>,
    journal: Option<&crate::journal::Journal>,
) -> Result<World, InstallError> {
    reopen_profile(
        bytes,
        binding,
        expected_preset,
        verify_paid,
        journal,
        Ruleset::V010,
    )
}

#[cfg(any(test, feature = "private-durable-preview"))]
pub(crate) fn reopen_modern_for_test(
    bytes: &[u8],
    binding: Binding,
    preset: Preset,
) -> Result<World, InstallError> {
    // No paid-workshop witness is synthesized. This narrow world proof
    // rejects paid workshop payloads and bridges at the existing contract.
    reopen_profile(bytes, binding, preset, None, None, Ruleset::V020)
}

fn reopen_profile(
    bytes: &[u8],
    binding: Binding,
    expected_preset: Preset,
    verify_paid: Option<&dyn Fn(&CraftReceipt) -> bool>,
    journal: Option<&crate::journal::Journal>,
    ruleset: Ruleset,
) -> Result<World, InstallError> {
    let layout = decode_sections(bytes, binding).map_err(InstallError::Envelope)?;
    let need = |tag| layout.get(tag).ok_or(InstallError::Missing(tag));
    need(SectionTag::CivicFlight)?;
    let witness = RefCell::new(Vec::new());
    let verify = |receipt: &CraftReceipt| {
        if verify_paid.is_some_and(|proof| proof(receipt)) {
            witness.borrow_mut().push(*receipt);
            true
        } else {
            false
        }
    };
    let core = decode_core_profile(
        bytes,
        binding,
        verify_paid.map(|_| &verify as &dyn Fn(&CraftReceipt) -> bool),
        ruleset,
    )
    .map_err(InstallError::Core)?;
    match (core.bridges.as_ref(), journal) {
        (Some(decks), Some(journal)) if decks.matches_builds(journal.footbridge_builds()) => {}
        (None, None) => {}
        (None, Some(journal)) if journal.footbridge_builds().next().is_none() => {}
        _ => return Err(InstallError::FootbridgeBinding),
    }
    let life = decode_life_owners(&core).map_err(InstallError::Life)?;
    let population_report = match (
        life.population.as_ref(),
        layout.get(SectionTag::PopulationReport),
    ) {
        (Some(owner), Some(report)) => StagedPopulationReport::decode(report, binding, owner)
            .map_err(InstallError::Population)?
            .report(),
        (Some(_), None) => return Err(InstallError::Missing(SectionTag::PopulationReport)),
        (None, Some(_)) => return Err(InstallError::UnexpectedPopulationReport),
        (None, None) => Default::default(),
    };
    let land = decode_land_owners(&core).map_err(InstallError::Land)?;
    let identity = RealmIdentity::decode(
        need(SectionTag::Identity)?,
        binding,
        expected_preset,
        &core.capsule.civic,
    )
    .map_err(InstallError::Identity)?;
    let p = PresentationCursors::decode(
        need(SectionTag::PresentationCursor)?,
        binding.tick,
        binding.side,
    )
    .map_err(InstallError::Presentation)?;
    let stamp = NexusCursor::decode(
        need(SectionTag::NexusCursor)?,
        binding.seed,
        binding.side,
        binding.tick,
    )
    .map_err(InstallError::Nexus)?;

    let nexus = core
        .nexus
        .ok_or(InstallError::Missing(SectionTag::NexusCursor))?;
    let governor = AegisGovernor::new(
        AegisProfile::Balanced,
        HostHardwareLimits::detect(nexus.settings().max_memory_bytes),
    );
    let era = core
        .era
        .ok_or(InstallError::Missing(SectionTag::EraHistory))?;
    let history = core
        .history
        .ok_or(InstallError::Missing(SectionTag::RealmHistory))?;
    let mut paid = witness.into_inner();
    paid.sort_unstable_by_key(|r| (r.tick, r.town_id, r.tier as u8));
    // A legacy staged core may be inspected, but live installation never
    // guesses whether an absent tape means the source had no calamity.
    let calm = core
        .calamity_tape
        .ok_or(InstallError::Missing(SectionTag::CalamityTranscript))?;
    let (tornadoes, tornado_receipts) = core.tornado.map_or_else(
        || (None, Default::default()),
        |(owner, receipts)| (Some(owner), receipts),
    );
    Ok(World {
        seed: binding.seed,
        preset: identity.preset(),
        side: binding.side,
        ruleset,
        nexus,
        last_nexus_digest: stamp.consumed_digest(),
        clock: core.capsule.ground.clock,
        surface: core.capsule.ground.surface,
        atlas: core.atlas,
        paint_overrides: core.atlas_projection.overrides().clone(),
        governor,
        bestiary: life.bestiary,
        age: era.power(),
        age_changes: era.history().iter().copied().collect(),
        age_cycle: era.cycle_due(),
        sounds: p.sound_events().iter().copied().collect(),
        next_sound_id: p.next_sound_id(),
        civilizations: core.capsule.civic,
        // A private staged checkpoint lacks the prior ABJ command stream.
        // Its narrative can begin only at the observed tick.
        annals: crate::chronicle::Annals::staged(),
        previous_animals: BTreeMap::new(),
        previous_exotics: BTreeMap::new(),
        previous_boats: BTreeMap::new(),
        previous_workers: BTreeMap::new(),
        calamities: calm,
        extinctions: p.extinctions().iter().copied().collect(),
        charters: identity.charters().clone(),
        industry: core
            .industry
            .ok_or(InstallError::Missing(SectionTag::Industry))?,
        craft_receipts: paid,
        population: life.population,
        population_report,
        biome_creep: core.biome,
        geology: Default::default(),
        exotics: life.exotics,
        runes: land.runes.ok_or(InstallError::Missing(SectionTag::Rune))?,
        mire: land.mire.ok_or(InstallError::Missing(SectionTag::Mire))?,
        trails: None,
        bridges: core.bridges,
        bridged_caravans: Default::default(),
        tornadoes,
        tornado_receipts,
        skyfronts: land.skyfronts,
        skyfront_receipts: history.skyfronts().iter().copied().collect(),
        field: life.field,
        field_previous: BTreeMap::new(),
        settlers: land.settlers,
        crops: land.crops,
        farmhands: Default::default(),
        farmhand_history: false,
        civic_expansion: false,
        civic_expansion_history: false,
        realms: Default::default(),
        civic_rendezvous: None,
        crop_receipts: history.crops().iter().copied().collect(),
        settler_receipts: history.settlers().iter().copied().collect(),
        fx: Default::default(),
        fx_serial: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        civilizations::Culture,
        powers::Direction,
        skyfronts::{FrontKind, FrontSpec},
        staged_world_checkpoint::capture_staged_world,
        Input, Tool,
    };
    use eidolith::entropy::EntropyMaterial;

    #[test]
    fn actual_v020_world_cold_continues_with_native_civic_ground_age_and_active_burst() {
        use crate::staged_world_checkpoint::capture_modern_world_for_test;
        use crate::{
            calamities::CalamityKind,
            calamity_tape::CalamityTape,
            journal::{Command, Journal, Receipt},
        };
        let preset = Preset::BoxWorld;
        let mut live = World::new_with_ruleset(7, preset, 32, Ruleset::V020).unwrap();
        live.calamities = CalamityTape::new_v020_proof(32).unwrap();
        let mut j = Journal::new_with_ruleset(7, preset, 32, Ruleset::V020).unwrap();
        for (x, y) in [(10, 10), (16, 16), (17, 16), (16, 17), (17, 17)] {
            for tool in [Tool::Raise, Tool::Raise, Tool::Paint(EntropyMaterial::Soil)] {
                j.commit(&mut live, Command::Terrain { x, y, tool })
                    .unwrap();
            }
        }
        assert_eq!(
            j.commit(
                &mut live,
                Command::Found {
                    x: 10,
                    y: 10,
                    culture: Culture::Verdant
                }
            )
            .unwrap(),
            Receipt::Found(1)
        );
        j.commit(&mut live, Command::Age(crate::powers::Age::Stillglass))
            .unwrap();
        let Receipt::Summoned(actor) = j
            .commit(
                &mut live,
                Command::Summon {
                    kind: CalamityKind::Flintskitter,
                    x: 16,
                    y: 16,
                },
            )
            .unwrap()
        else {
            panic!("calamity must truly summon");
        };
        assert_eq!(
            j.commit(
                &mut live,
                Command::DriveCalamity {
                    id: actor,
                    dx: 1,
                    dy: 0
                }
            )
            .unwrap(),
            Receipt::Driven
        );
        assert_eq!(
            j.commit(
                &mut live,
                Command::CalamityBurst {
                    id: actor,
                    dx: 1,
                    dy: 0
                }
            )
            .unwrap(),
            Receipt::CalamityBurst(3)
        );
        j.advance(&mut live).unwrap();

        let stamp = Binding {
            seed: live.seed(),
            side: live.side(),
            tick: live.tick(),
        };
        let bytes = capture_modern_world_for_test(&live).unwrap();
        assert!(capture_staged_world(&live).is_err());
        assert!(reopen_world(&bytes, stamp, preset, None).is_err());
        assert!(reopen_modern_for_test(&bytes, Binding { seed: 8, ..stamp }, preset).is_err());
        let mut cold = reopen_modern_for_test(&bytes, stamp, preset).unwrap();
        assert_eq!(cold.ruleset(), Ruleset::V020);
        assert_eq!(cold.calamities().encounters()[0].last_burst(), Some(0));
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            live.canonical_bytes().unwrap()
        );
        assert_eq!(capture_modern_world_for_test(&cold).unwrap(), bytes);
        live.release_calamity(actor).unwrap();
        cold.release_calamity(actor).unwrap();
        for _ in 0..5 {
            live.advance().unwrap();
            cold.advance().unwrap();
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                live.canonical_bytes().unwrap()
            );
            assert_eq!(
                capture_modern_world_for_test(&cold).unwrap(),
                capture_modern_world_for_test(&live).unwrap()
            );
        }
    }

    #[test]
    fn actual_cold_realm_preserves_native_authority_and_subsequent_ticks() {
        let mut world = World::new(7, Preset::BoxWorld, 32).unwrap();
        for y in 8..18 {
            for x in 8..18 {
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
        world.found(Culture::Dawnfolk, 16, 16).unwrap();
        world.spawn(Kind::VerdantStag, 11, 11).unwrap();
        world
            .cast_skyfront(FrontSpec {
                x: 12,
                y: 12,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 1,
                steps: 7,
            })
            .unwrap();
        world.set_age_cycle(true).unwrap();
        for _ in 0..4 {
            world.advance().unwrap();
        }
        let binding = Binding {
            seed: 7,
            side: 32,
            tick: 4,
        };
        let bytes = capture_staged_world(&world).unwrap();
        let mut cold = reopen_world(&bytes, binding, Preset::BoxWorld, None).unwrap();
        assert!(matches!(
            reopen_world(&bytes, binding, Preset::Ring, None),
            Err(InstallError::Identity(IdentityError::Preset))
        ));
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        assert_eq!(bytes, capture_staged_world(&cold).unwrap());
        for _ in 0..12 {
            world.advance().unwrap();
            cold.advance().unwrap();
            assert_eq!(
                world.canonical_bytes().unwrap(),
                cold.canonical_bytes().unwrap()
            );
            assert_eq!(
                capture_staged_world(&world).unwrap(),
                capture_staged_world(&cold).unwrap()
            );
        }
    }
    #[test]
    fn internal_256_realm_opens_forecast_and_settlement_with_a_cold_corner_edit() {
        use crate::{
            journal::Journal,
            powers::Direction,
            skyfronts::{FrontKind, FrontSpec},
        };
        let seed = 31;
        assert!(World::new(seed, Preset::BoxWorld, 256).is_err());
        assert!(Journal::new(seed, Preset::BoxWorld, 256).is_err());

        let mut warm = World::new_native_realm(seed, Preset::BoxWorld, 256).unwrap();
        warm.found(Culture::Dawnfolk, 128, 128).unwrap();
        warm.cast_skyfront(FrontSpec {
            x: 254,
            y: 255,
            direction: Direction::East,
            kind: FrontKind::Rain,
            half_width: 1,
            steps: 3,
        })
        .unwrap();
        for _ in 0..2 {
            warm.advance().unwrap();
        }
        warm.apply(Input {
            tick: warm.tick(),
            x: 255,
            y: 255,
            tool: Tool::Paint(EntropyMaterial::Stone),
        })
        .unwrap();

        let b = Binding {
            side: 256,
            seed,
            tick: warm.tick(),
        };
        let saved = capture_staged_world(&warm).unwrap();
        let mut cold = reopen_world(&saved, b, Preset::BoxWorld, None).unwrap();
        assert_eq!(
            cold.atlas.sample_authoritative(255, 255).unwrap(),
            EntropyMaterial::Stone as u16
        );
        assert_eq!(cold.civilizations().towns(), warm.civilizations().towns());
        assert_eq!(capture_staged_world(&cold).unwrap(), saved);
        warm.advance().unwrap();
        cold.advance().unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            warm.canonical_bytes().unwrap()
        );
        assert_eq!(
            cold.skyfront_receipts().copied().collect::<Vec<_>>(),
            warm.skyfront_receipts().copied().collect::<Vec<_>>()
        );
    }

    #[test]
    fn widest_native_realm_reopens_ten_thousand_real_actors_and_scheduler() {
        let seed = 4507;
        let mut warm = World::new_native_realm(seed, Preset::BoxWorld, 256).unwrap();
        assert_eq!(warm.populate(10_000).unwrap(), 10_000);
        warm.advance().unwrap();
        warm.set_population_lod(15, 15, crate::population::Lod::Dormant)
            .unwrap();
        let b = Binding {
            side: 256,
            seed,
            tick: warm.tick(),
        };
        let saved = capture_staged_world(&warm).unwrap();
        let mut cold = reopen_world(&saved, b, Preset::BoxWorld, None).unwrap();
        assert_eq!(cold.population().unwrap().len(), 10_000);
        assert_eq!(cold.population_report(), warm.population_report());
        assert!(cold.population_report().advanced > 0);
        assert_eq!(capture_staged_world(&cold).unwrap(), saved);
        warm.advance().unwrap();
        cold.advance().unwrap();
        assert_eq!(cold.population_report(), warm.population_report());
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            warm.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn ten_thousand_actor_cold_resume_preserves_scheduler_and_late_lod_edit() {
        use crate::population::Lod;
        let mut world = World::new(4507, Preset::BoxWorld, 64).unwrap();
        assert_eq!(world.populate(10_000).unwrap(), 10_000);
        for _ in 0..4 {
            world.advance().unwrap();
        }
        world.set_population_lod(1, 0, Lod::Dormant).unwrap();
        let bytes = capture_staged_world(&world).unwrap();
        let binding = Binding {
            seed: 4507,
            side: 64,
            tick: 4,
        };
        let mut cold = reopen_world(&bytes, binding, Preset::BoxWorld, None).unwrap();
        assert_eq!(cold.population().unwrap().len(), 10_000);
        assert_eq!(cold.population_report(), world.population_report());
        assert_eq!(capture_staged_world(&cold).unwrap(), bytes);
        for _ in 0..6 {
            cold.advance().unwrap();
            world.advance().unwrap();
            assert_eq!(cold.population_report(), world.population_report());
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                world.canonical_bytes().unwrap()
            );
            assert_eq!(
                capture_staged_world(&cold).unwrap(),
                capture_staged_world(&world).unwrap()
            );
        }
        let mut pieces: Vec<_> = decode_sections(&bytes, binding).unwrap().iter().collect();
        pieces.retain(|(t, _)| *t != SectionTag::PopulationReport);
        let missing = crate::checkpoint_sections::encode_sections(binding, &pieces).unwrap();
        assert!(matches!(
            reopen_world(&missing, binding, Preset::BoxWorld, None),
            Err(InstallError::Missing(SectionTag::PopulationReport))
        ));
    }

    #[test]
    fn active_calamity_loops_resume_without_reapplying_terrain_reactions() {
        use crate::calamities::CalamityKind;
        let mut world = World::new(9, Preset::BoxWorld, 64).unwrap();
        for y in 19..32 {
            for x in 18..39 {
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
        let boss = world.summon(CalamityKind::Flintskitter, 24, 25).unwrap();
        world.summon(CalamityKind::Cindercoil, 30, 24).unwrap();
        world.drive_calamity(boss, 1, 0).unwrap();
        for _ in 0..6 {
            world.advance().unwrap();
        }
        world.release_calamity(boss).unwrap();
        let binding = Binding {
            seed: 9,
            side: 64,
            tick: 6,
        };
        let bytes = capture_staged_world(&world).unwrap();
        let mut cold = reopen_world(&bytes, binding, Preset::BoxWorld, None).unwrap();
        assert_eq!(cold.calamities().encounters().len(), 2);
        assert_eq!(
            cold.calamities().state_hash(),
            world.calamities().state_hash()
        );
        assert_eq!(capture_staged_world(&cold).unwrap(), bytes);
        for _ in 0..40 {
            cold.advance().unwrap();
            world.advance().unwrap();
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                world.canonical_bytes().unwrap()
            );
            assert_eq!(
                cold.calamities().terrain_reactions().len(),
                world.calamities().terrain_reactions().len()
            );
        }
    }
}
