//! Experimental cold resume for validated non-calamity, non-mass realms.
//! Not an Android slot format. Presentation interpolation and ephemeral FX
//! restart cold; authoritative game clocks, state and queues do not.
use crate::{
    checkpoint_sections::{decode_sections, Binding, SectionError, SectionTag},
    industry::CraftReceipt,
    nexus_cursor::{CursorError, NexusCursor},
    staged_land_owners::{decode_land_owners, LandOwnerError},
    staged_life_owners::{decode_life_owners, LifeOwnerError},
    staged_presentation_cursors::{CursorError as PresentationError, PresentationCursors},
    staged_realm_identity::{IdentityError, RealmIdentity},
    staged_world_checkpoint::{decode_core, StagedWorldError},
    Preset, World,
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
    MassRealmUnqualified,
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
    let layout = decode_sections(bytes, binding).map_err(InstallError::Envelope)?;
    let need = |tag| layout.get(tag).ok_or(InstallError::Missing(tag));
    if layout.get(SectionTag::Population).is_some() {
        return Err(InstallError::MassRealmUnqualified);
    }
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
    let core = decode_core(
        bytes,
        binding,
        verify_paid.map(|_| &verify as &dyn Fn(&CraftReceipt) -> bool),
    )
    .map_err(InstallError::Core)?;
    let life = decode_life_owners(&core).map_err(InstallError::Life)?;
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
    let mut calm = crate::calamities::Calamities::new(binding.side);
    // No encounters are admitted. Advance just this empty owner's logical
    // clock via its native authority; no terrain reactions are produced.
    calm.step(binding.tick, |_, _| None);
    Ok(World {
        seed: binding.seed,
        preset: identity.preset(),
        side: binding.side,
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
        previous_animals: BTreeMap::new(),
        previous_exotics: BTreeMap::new(),
        previous_boats: BTreeMap::new(),
        calamities: calm,
        extinctions: p.extinctions().iter().copied().collect(),
        charters: identity.charters().clone(),
        industry: core
            .industry
            .ok_or(InstallError::Missing(SectionTag::Industry))?,
        craft_receipts: paid,
        population: None,
        population_report: Default::default(),
        biome_creep: core.biome,
        geology: Default::default(),
        exotics: life.exotics,
        runes: land.runes.ok_or(InstallError::Missing(SectionTag::Rune))?,
        mire: land.mire.ok_or(InstallError::Missing(SectionTag::Mire))?,
        skyfronts: land.skyfronts,
        skyfront_receipts: history.skyfronts().iter().copied().collect(),
        field: life.field,
        field_previous: BTreeMap::new(),
        settlers: land.settlers,
        crops: land.crops,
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
    fn staged_mass_realm_is_not_silently_loaded_as_an_empty_bestiary() {
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        assert_eq!(world.populate(16).unwrap(), 16);
        let bytes = capture_staged_world(&world).unwrap();
        let binding = Binding {
            seed: 4507,
            side: 32,
            tick: 0,
        };
        assert!(matches!(
            reopen_world(&bytes, binding, Preset::BoxWorld, None),
            Err(InstallError::MassRealmUnqualified)
        ));
        assert_eq!(world.population().unwrap().len(), 16);
    }
}
