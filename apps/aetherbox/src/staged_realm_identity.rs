//! Private staging of origin and retained town-charter relationships.
//! This codec neither constructs a World nor establishes a current ancestry.
use crate::{
    checkpoint_sections::Binding,
    civilizations::{Civilizations, Culture},
    terrain::Preset,
    World,
};
use eidolith::nexus::crc32_ieee;
use std::collections::{BTreeMap, BTreeSet};

const MAGIC: &[u8; 4] = b"ARI1";
const HEADER: usize = 24;
const ROW: usize = 12;
const CRC: usize = 4;
const MAX_CHARTERS: usize = 12;
pub const MAX_BYTES: usize = HEADER + ROW * MAX_CHARTERS + CRC;
const PRESETS: [Preset; 14] = [
    Preset::Continents,
    Preset::Archipelago,
    Preset::Ring,
    Preset::BoxWorld,
    Preset::Wasteland,
    Preset::Custom,
    Preset::Watershed,
    // Worldforge v1. The recipe ID is part of the durable generator identity.
    Preset::ShatteredSeas,
    Preset::DrownedCrown,
    Preset::WanderingContinents,
    Preset::RiverKingdoms,
    Preset::RiftCoast,
    Preset::Emberlands,
    Preset::BlankCanvas,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityError {
    Envelope,
    Binding,
    Preset,
    Checksum,
    Charter,
    Town,
}
impl std::fmt::Display for IdentityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "staged realm identity: {self:?}")
    }
}
impl std::error::Error for IdentityError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RealmIdentity {
    binding: Binding,
    preset: Preset,
    charters: BTreeMap<u64, u32>,
}

impl RealmIdentity {
    pub fn capture(world: &World) -> Result<Self, IdentityError> {
        let binding = Binding {
            side: world.side(),
            seed: world.seed(),
            tick: world.tick(),
        };
        let mut towns = BTreeSet::new();
        if world.charters.len() > MAX_CHARTERS {
            return Err(IdentityError::Charter);
        }
        for (&lineage, &town) in &world.charters {
            validate_row(lineage, town, world.civilizations(), &mut towns)?;
        }
        Ok(Self {
            binding,
            preset: world.preset,
            charters: world.charters.clone(),
        })
    }

    pub fn binding(&self) -> Binding {
        self.binding
    }

    pub fn preset(&self) -> Preset {
        self.preset
    }

    pub fn charters(&self) -> &BTreeMap<u64, u32> {
        &self.charters
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + ROW * self.charters.len() + CRC);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.binding.side.to_le_bytes());
        out.push(
            PRESETS
                .iter()
                .position(|&p| p == self.preset)
                .expect("known preset") as u8,
        );
        out.push(self.charters.len() as u8);
        out.extend_from_slice(&self.binding.seed.to_le_bytes());
        out.extend_from_slice(&self.binding.tick.to_le_bytes());
        for (&lineage, &town) in &self.charters {
            out.extend_from_slice(&lineage.to_le_bytes());
            out.extend_from_slice(&town.to_le_bytes());
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    /// Only decode against the caller's already-qualified civic owner.
    /// A charter survives founder extinction and a retained uninhabited town.
    pub fn decode(
        bytes: &[u8],
        expected: Binding,
        expected_preset: Preset,
        civ: &Civilizations,
    ) -> Result<Self, IdentityError> {
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != MAGIC {
            return Err(IdentityError::Envelope);
        }
        let count = usize::from(bytes[7]);
        if count > MAX_CHARTERS || bytes.len() != HEADER + ROW * count + CRC {
            return Err(IdentityError::Envelope);
        }
        let (body, trailer) = bytes.split_at(bytes.len() - CRC);
        if crc32_ieee(body) != u32::from_le_bytes(trailer.try_into().unwrap()) {
            return Err(IdentityError::Checksum);
        }
        let binding = Binding {
            side: u16::from_le_bytes(body[4..6].try_into().unwrap()),
            seed: u64::from_le_bytes(body[8..16].try_into().unwrap()),
            tick: u64::from_le_bytes(body[16..24].try_into().unwrap()),
        };
        if !crate::checkpoint_sections::supports_stage_side(binding.side) || binding != expected {
            return Err(IdentityError::Binding);
        }
        let preset = PRESETS
            .get(usize::from(body[6]))
            .copied()
            .ok_or(IdentityError::Preset)?;
        if preset != expected_preset {
            return Err(IdentityError::Preset);
        }
        let mut charters = BTreeMap::new();
        let mut towns = BTreeSet::new();
        let mut previous_lineage = 0;
        for row in body[HEADER..].chunks_exact(ROW) {
            let lineage = u64::from_le_bytes(row[..8].try_into().unwrap());
            let town = u32::from_le_bytes(row[8..].try_into().unwrap());
            if lineage <= previous_lineage {
                return Err(IdentityError::Charter);
            }
            validate_row(lineage, town, civ, &mut towns)?;
            charters.insert(lineage, town);
            previous_lineage = lineage;
        }
        Ok(Self {
            binding,
            preset,
            charters,
        })
    }
}

fn validate_row(
    lineage: u64,
    town: u32,
    civ: &Civilizations,
    used_towns: &mut BTreeSet<u32>,
) -> Result<(), IdentityError> {
    if lineage == 0 || town == 0 || !used_towns.insert(town) {
        return Err(IdentityError::Charter);
    }
    if !civ
        .towns()
        .iter()
        .any(|t| t.id == town && t.culture == Culture::Mycelial)
    {
        return Err(IdentityError::Town);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bestiary::Kind;
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn fill(world: &mut World, cell: EntropyCell) {
        for y in 0..32 {
            for x in 0..32 {
                world.surface.set_cell(x, y, cell).unwrap();
            }
        }
    }

    #[test]
    fn actual_uplift_round_trips_without_requiring_live_founder() {
        let mut world = World::new(501, Preset::BoxWorld, 32).unwrap();
        let land = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 420,
            soil_moisture_mu: 700,
            ..Default::default()
        };
        fill(&mut world, land);
        let id = world.spawn(Kind::LanternMycelith, 5, 5).unwrap();
        let temperature =
            (world.bestiary.get(id).unwrap().organism().thermal_optimum_c * 10.0).round() as i16;
        fill(
            &mut world,
            EntropyCell {
                temp_d10: temperature,
                ..land
            },
        );
        for _ in 0..24 {
            world.advance().unwrap();
        }
        let founder = world.bestiary.get(id).unwrap();
        let (x, y) = (founder.x, founder.y);
        let lineage = founder.organism().blueprint.genome.lineage_id.0;
        let town = world.uplift(id, x, y).unwrap();
        let identity = RealmIdentity::capture(&world).unwrap();
        assert_eq!(identity.charters().get(&lineage), Some(&town));
        let bytes = identity.encode();
        assert_eq!(
            RealmIdentity::decode(
                &bytes,
                identity.binding(),
                world.preset,
                &world.civilizations
            )
            .unwrap(),
            identity
        );
        let mut without_founder = World::new(world.seed(), world.preset, world.side()).unwrap();
        assert!(without_founder.bestiary.get(id).is_none());
        std::mem::swap(&mut world.bestiary, &mut without_founder.bestiary);
        assert_eq!(RealmIdentity::capture(&world).unwrap().encode(), bytes);
    }

    #[test]
    fn rejects_bad_identity_and_invalid_charter_references() {
        let w = World::new(501, Preset::BoxWorld, 32).unwrap();
        let mut value = RealmIdentity::capture(&w).unwrap();
        let binding = value.binding();
        let civ = w.civilizations();
        let valid = value.encode();
        assert_eq!(
            RealmIdentity::decode(&valid, binding, Preset::Custom, civ),
            Err(IdentityError::Preset)
        );
        assert_eq!(
            RealmIdentity::decode(&valid, Binding { tick: 1, ..binding }, w.preset, civ),
            Err(IdentityError::Binding)
        );
        let mut corrupt = valid;
        corrupt[12] ^= 1;
        assert_eq!(
            RealmIdentity::decode(&corrupt, binding, w.preset, civ),
            Err(IdentityError::Checksum)
        );
        value.charters.insert(0, 1);
        assert_eq!(
            RealmIdentity::decode(&value.encode(), binding, w.preset, civ),
            Err(IdentityError::Charter)
        );
        value.charters.clear();
        value.charters.insert(1, 1);
        assert_eq!(
            RealmIdentity::decode(&value.encode(), binding, w.preset, civ),
            Err(IdentityError::Town)
        );
    }
}
