//! Internal producer proof: collect bounded real owners from one live World.
//! This only emits a staged checkpoint, not an ABJ replacement or World restore.
//! Theatre histories and host state not claimed by individual codecs are
//! deliberately excluded. Active/previous calamities need the opt-in tape
//! recorder before they can be accepted here.
use crate::{
    atlas_projection::{AtlasProjection, ProjectionError},
    checkpoint_sections::{encode_sections, Binding, SectionError, SectionTag},
    era_checkpoint::{EraCheckpoint, EraCheckpointError},
    realm_capsule::{encode_realm_capsule, CapsuleError},
    World,
};
use std::fmt;

#[derive(Debug)]
pub enum StagedWorldError {
    CalamityHistory,
    GroundCivic(CapsuleError),
    Atlas(ProjectionError),
    Era(EraCheckpointError),
    Envelope(SectionError),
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
    if !world.calamities().encounters().is_empty() || world.calamities().receipts().next().is_some()
    {
        return Err(StagedWorldError::CalamityHistory);
    }
    let binding = Binding {
        side: world.side(),
        seed: world.seed(),
        tick: world.tick(),
    };
    let base = encode_realm_capsule(
        binding.side,
        binding.seed,
        &world.surface,
        &world.clock,
        world.civilizations(),
        world.age,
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
    sections.push((SectionTag::EraHistory, era.encode()));
    let borrowed: Vec<_> = sections
        .iter()
        .map(|(tag, v)| (*tag, v.as_slice()))
        .collect();
    encode_sections(binding, &borrowed).map_err(StagedWorldError::Envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biome_creep::BiomeCreep, checkpoint_sections::decode_sections, civilizations::Culture,
        realm_capsule::decode_realm_capsule, Input, Preset, Tool,
    };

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
        let stored = decode_sections(&bytes, binding).unwrap();
        let reopened =
            decode_realm_capsule(stored.get(SectionTag::GroundCivicAge).unwrap(), 32, seed)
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
}
