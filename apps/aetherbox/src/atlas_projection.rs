//! Canonical checkpoint of the app's explicit native palette edits. This is not a
//! world save: live ENTROPY, journals, cache generation/epoch, workers and LRU state
//! are not represented. A fresh ATLAS streamer replays only these palette edits.
//! Exactly 256 is also admitted by this internal owner codec for wide staging;
//! this does not widen World creation, ACS, ABJ, or any host interface.
use crate::World;
use eidolith::{
    atlas::{AtlasError, AtlasStreamer, MemoryAtlasBackend},
    entropy::EntropyMaterial,
    nexus::crc32_ieee,
};
use std::{collections::BTreeMap, fmt, sync::Arc};

const MAGIC: [u8; 4] = *b"ABAP";
const VERSION: u16 = 1;
const HEADER: usize = 24;
const ENTRY: usize = 6;
const TRAILER: usize = 4;
const ATLAS_CONFIG_VERSION: u32 = 1;
const MIN_SIDE: u16 = 16;
const MAX_LEGACY_SIDE: u16 = 128;
const WIDE_STAGE_SIDE: u16 = 256;
const LEGACY_CHECKPOINT_BYTES: usize =
    HEADER + MAX_LEGACY_SIDE as usize * MAX_LEGACY_SIDE as usize * ENTRY + TRAILER;
pub const MAX_CHECKPOINT_BYTES: usize =
    HEADER + WIDE_STAGE_SIDE as usize * WIDE_STAGE_SIDE as usize * ENTRY + TRAILER;

type Coordinate = (u16, u16);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AtlasProjection {
    seed: u64,
    side: u16,
    edits: BTreeMap<Coordinate, u16>,
}

#[derive(Debug)]
pub enum ProjectionError {
    Side,
    Identity,
    Material,
    Bounds,
    Format,
    Count,
    Order,
    Checksum,
    Atlas(AtlasError),
    Verification,
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "atlas projection: {self:?}")
    }
}
impl std::error::Error for ProjectionError {}

fn legal_material(id: u16) -> bool {
    use EntropyMaterial::{FirebreakStone, Rubble, Sand, Soil, Stone, Timber};
    // The first four are also native Paint tools; Rubble and FirebreakStone may
    // be stored by a biome brush. No generated, time-evolved or sentinel IDs.
    [Soil, Timber, Sand, Stone, Rubble, FirebreakStone]
        .iter()
        .any(|material| *material as u16 == id)
}

fn validate_side(side: u16) -> Result<(), ProjectionError> {
    if !(MIN_SIDE..=MAX_LEGACY_SIDE).contains(&side) && side != WIDE_STAGE_SIDE {
        return Err(ProjectionError::Side);
    }
    Ok(())
}

fn validate_edit(side: u16, (x, y): Coordinate, id: u16) -> Result<(), ProjectionError> {
    if x >= side || y >= side {
        return Err(ProjectionError::Bounds);
    }
    if !legal_material(id) {
        return Err(ProjectionError::Material);
    }
    Ok(())
}

impl AtlasProjection {
    pub fn capture(world: &World) -> Result<Self, ProjectionError> {
        Self::from_overrides(world.seed(), world.side(), &world.paint_overrides)
    }

    pub fn from_overrides(
        seed: u64,
        side: u16,
        overrides: &BTreeMap<Coordinate, u16>,
    ) -> Result<Self, ProjectionError> {
        validate_side(side)?;
        if overrides.len() > usize::from(side).pow(2) {
            return Err(ProjectionError::Count);
        }
        for (&point, &id) in overrides {
            validate_edit(side, point, id)?;
        }
        Ok(Self {
            seed,
            side,
            edits: overrides.clone(),
        })
    }

    pub fn overrides(&self) -> &BTreeMap<Coordinate, u16> {
        &self.edits
    }

    /// ABAP magic, LE version/side/seed/count/ATLAS base version, strictly
    /// (x,y)-ordered LE u16 triplets, then IEEE CRC32 over header and records.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + self.edits.len() * ENTRY + TRAILER);
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.side.to_le_bytes());
        bytes.extend_from_slice(&self.seed.to_le_bytes());
        bytes.extend_from_slice(&(self.edits.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&ATLAS_CONFIG_VERSION.to_le_bytes());
        for (&(x, y), &id) in &self.edits {
            for v in [x, y, id] {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        let digest = crc32_ieee(&bytes);
        bytes.extend_from_slice(&digest.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProjectionError> {
        if !(HEADER + TRAILER..=MAX_CHECKPOINT_BYTES).contains(&bytes.len()) {
            return Err(ProjectionError::Format);
        }
        let u16_at = |i| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let u32_at = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        // Keep the old error precedence for non-wide inputs that exceed
        // the established legacy byte budget.
        if bytes.len() > LEGACY_CHECKPOINT_BYTES && u16_at(6) != WIDE_STAGE_SIDE {
            return Err(ProjectionError::Format);
        }
        if bytes[..4] != MAGIC || u16_at(4) != VERSION || u32_at(20) != ATLAS_CONFIG_VERSION {
            return Err(ProjectionError::Format);
        }
        let side = u16_at(6);
        validate_side(side)?;
        let count = u32_at(16) as usize;
        if count > usize::from(side).pow(2) {
            return Err(ProjectionError::Count);
        }
        let end = HEADER + count * ENTRY;
        if bytes.len() != end + TRAILER {
            return Err(ProjectionError::Format);
        }
        if u32_at(end) != crc32_ieee(&bytes[..end]) {
            return Err(ProjectionError::Checksum);
        }
        let seed = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let mut edits = BTreeMap::new();
        let mut previous = None;
        for i in (HEADER..end).step_by(ENTRY) {
            let point = (u16_at(i), u16_at(i + 2));
            let id = u16_at(i + 4);
            validate_edit(side, point, id)?;
            if previous.is_some_and(|value| value >= point) {
                return Err(ProjectionError::Order);
            }
            previous = Some(point);
            edits.insert(point, id);
        }
        Ok(Self { seed, side, edits })
    }

    /// Restores a fresh in-memory streamer with the active World config.
    /// Callers must authorize the world identity; no live streamer is modified.
    pub fn restore(
        &self,
        expected_seed: u64,
        expected_side: u16,
    ) -> Result<AtlasStreamer, ProjectionError> {
        if self.seed != expected_seed || self.side != expected_side {
            return Err(ProjectionError::Identity);
        }
        let mut atlas = AtlasStreamer::new(
            self.seed,
            ATLAS_CONFIG_VERSION,
            0,
            1024 * 1024,
            16,
            Arc::new(MemoryAtlasBackend::new()),
        );
        for (&(x, y), &id) in &self.edits {
            atlas
                .apply_edit(i64::from(x), i64::from(y), id)
                .map_err(ProjectionError::Atlas)?;
            if atlas
                .sample_authoritative(i64::from(x), i64::from(y))
                .map_err(ProjectionError::Atlas)?
                != id
            {
                return Err(ProjectionError::Verification);
            }
        }
        Ok(atlas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{biome_brush::Profile, Input, Preset, Tool};

    #[test]
    fn cold_palette_restores_across_region_boundary_and_accepts_following_edit() {
        let edits = [
            ((1, 5), EntropyMaterial::Timber as u16),
            ((96, 33), EntropyMaterial::Rubble as u16),
            ((32, 64), EntropyMaterial::FirebreakStone as u16),
        ]
        .into_iter()
        .collect();
        let p = AtlasProjection::from_overrides(4507, 112, &edits).unwrap();
        let bytes = p.encode();
        let cold = AtlasProjection::decode(&bytes).unwrap();
        assert_eq!(cold.encode(), bytes);
        assert_eq!(cold.overrides(), &edits);
        assert!(matches!(
            cold.restore(1, 112),
            Err(ProjectionError::Identity)
        ));
        assert!(matches!(
            cold.restore(4507, 64),
            Err(ProjectionError::Identity)
        ));
        let mut atlas = cold.restore(4507, 112).unwrap();
        for (&(x, y), &id) in &edits {
            assert_eq!(atlas.sample_authoritative(x.into(), y.into()).unwrap(), id);
        }
        let base = AtlasProjection::from_overrides(4507, 112, &BTreeMap::new())
            .unwrap()
            .restore(4507, 112)
            .unwrap();
        assert_eq!(
            atlas.sample_authoritative(16, 7).unwrap(),
            base.sample_authoritative(16, 7).unwrap()
        );
        let new_id = EntropyMaterial::Sand as u16;
        atlas.apply_edit(96, 33, new_id).unwrap();
        assert_eq!(atlas.sample_authoritative(96, 33).unwrap(), new_id);
        assert_eq!(cold.overrides()[&(96, 33)], EntropyMaterial::Rubble as u16);
    }

    #[test]
    fn capture_real_tool_and_biome_paints_without_reading_unpainted_generated_cells() {
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let safe: Vec<_> = (8..24)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                w.cell(x, y).is_some_and(|c| {
                    matches!(c.material, EntropyMaterial::Soil | EntropyMaterial::Timber)
                        && c.water_mu == 0
                        && c.lava_mu == 0
                        && c.ice_mu == 0
                        && !c.burning
                })
            })
            .take(3)
            .collect();
        assert_eq!(safe.len(), 3);
        let (x, y) = safe[0];
        w.apply(Input {
            tick: 0,
            x,
            y,
            tool: Tool::Paint(EntropyMaterial::Sand),
        })
        .unwrap();
        assert!(w
            .paint_biome(Profile::SlateBastion, safe[1].0, safe[1].1)
            .unwrap());

        let p = AtlasProjection::capture(&w).unwrap();
        assert_eq!(p.overrides().len(), 2);
        assert!(!p.overrides().contains_key(&safe[2]));
        let atlas = AtlasProjection::decode(&p.encode())
            .unwrap()
            .restore(4507, 32)
            .unwrap();
        for (x, y) in safe[..2].iter().copied() {
            assert_eq!(
                atlas.sample_authoritative(x.into(), y.into()).ok(),
                w.painted_material(x, y)
            );
        }
    }

    #[test]
    fn rejects_trailing_truncated_forged_duplicate_unsorted_and_illegal_material() {
        let edits = [
            ((3, 4), EntropyMaterial::Stone as u16),
            ((4, 3), EntropyMaterial::Sand as u16),
        ]
        .into_iter()
        .collect();
        let bytes = AtlasProjection::from_overrides(0, 16, &edits)
            .unwrap()
            .encode();
        assert!(AtlasProjection::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(AtlasProjection::decode(&trailing).is_err());
        let mut corrupt = bytes.clone();
        corrupt[8] ^= 1;
        assert!(matches!(
            AtlasProjection::decode(&corrupt),
            Err(ProjectionError::Checksum)
        ));
        let fix_crc = |b: &mut [u8]| {
            let end = b.len() - TRAILER;
            let crc = crc32_ieee(&b[..end]);
            b[end..].copy_from_slice(&crc.to_le_bytes());
        };
        let mut duplicate = bytes.clone();
        duplicate[HEADER + ENTRY..HEADER + ENTRY + 4].copy_from_slice(&bytes[HEADER..HEADER + 4]);
        fix_crc(&mut duplicate);
        assert!(matches!(
            AtlasProjection::decode(&duplicate),
            Err(ProjectionError::Order)
        ));
        let mut unsorted = bytes.clone();
        unsorted[HEADER..HEADER + ENTRY]
            .copy_from_slice(&bytes[HEADER + ENTRY..HEADER + ENTRY * 2]);
        unsorted[HEADER + ENTRY..HEADER + ENTRY * 2]
            .copy_from_slice(&bytes[HEADER..HEADER + ENTRY]);
        fix_crc(&mut unsorted);
        assert!(matches!(
            AtlasProjection::decode(&unsorted),
            Err(ProjectionError::Order)
        ));
        let mut illegal = bytes.clone();
        illegal[HEADER + 4..HEADER + 6]
            .copy_from_slice(&(EntropyMaterial::Air as u16).to_le_bytes());
        fix_crc(&mut illegal);
        assert!(matches!(
            AtlasProjection::decode(&illegal),
            Err(ProjectionError::Material)
        ));
        let mut count = bytes.clone();
        count[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        fix_crc(&mut count);
        assert!(matches!(
            AtlasProjection::decode(&count),
            Err(ProjectionError::Count)
        ));
    }

    #[test]
    fn wide_stage_far_boundary_replays_actual_native_atlas_paint() {
        let seed = 4507;
        let edits = [
            ((0, 0), EntropyMaterial::Stone as u16),
            ((239, 240), EntropyMaterial::Timber as u16),
            ((240, 239), EntropyMaterial::Sand as u16),
            ((254, 255), EntropyMaterial::Rubble as u16),
            ((255, 254), EntropyMaterial::FirebreakStone as u16),
            ((255, 255), EntropyMaterial::Soil as u16),
        ]
        .into_iter()
        .collect();
        let wide = AtlasProjection::from_overrides(seed, 256, &edits).unwrap();
        let bytes = wide.encode();
        assert_eq!(&bytes[..8], &[b'A', b'B', b'A', b'P', 1, 0, 0, 1]);
        let cold = AtlasProjection::decode(&bytes).unwrap();
        assert_eq!(cold.encode(), bytes);
        assert!(matches!(
            cold.restore(seed, 128),
            Err(ProjectionError::Identity)
        ));
        let mut atlas = cold.restore(seed, 256).unwrap();
        for (&(x, y), &want) in &edits {
            assert_eq!(
                atlas.sample_authoritative(x.into(), y.into()).unwrap(),
                want
            );
        }
        let far = atlas
            .apply_edit(255, 255, EntropyMaterial::Stone as u16)
            .unwrap();
        assert_eq!((far.rx, far.ry), (15, 15));
        assert_eq!(
            atlas.sample_authoritative(255, 255).unwrap(),
            EntropyMaterial::Stone as u16
        );
        assert_eq!(cold.overrides()[&(255, 255)], EntropyMaterial::Soil as u16);

        for side in [129, 255, 257] {
            assert!(matches!(
                AtlasProjection::from_overrides(seed, side, &BTreeMap::new()),
                Err(ProjectionError::Side)
            ));
            let mut wrong = bytes.clone();
            wrong[6..8].copy_from_slice(&side.to_le_bytes());
            let end = wrong.len() - TRAILER;
            let crc = crc32_ieee(&wrong[..end]);
            wrong[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(matches!(
                AtlasProjection::decode(&wrong),
                Err(ProjectionError::Side)
            ));
        }
        let outside = [((256, 255), EntropyMaterial::Stone as u16)]
            .into_iter()
            .collect();
        assert!(matches!(
            AtlasProjection::from_overrides(seed, 256, &outside),
            Err(ProjectionError::Bounds)
        ));
    }

    #[test]
    fn wide_palette_count_is_u32_not_u16_and_envelope_remains_bounded() {
        let edits = (0..256u16)
            .flat_map(|x| (0..256u16).map(move |y| ((x, y), EntropyMaterial::Soil as u16)))
            .collect();
        let bytes = AtlasProjection::from_overrides(1, 256, &edits)
            .unwrap()
            .encode();
        assert_eq!(bytes.len(), MAX_CHECKPOINT_BYTES);
        assert_eq!(&bytes[16..20], &65_536u32.to_le_bytes());
        let cold = AtlasProjection::decode(&bytes).unwrap();
        assert_eq!(cold.overrides().len(), 65_536);
        assert_eq!(cold.encode(), bytes);
        // Do not load all 65,536 cells into a streamer for this codec test.
        let mut oversized = bytes;
        oversized.push(0);
        assert!(matches!(
            AtlasProjection::decode(&oversized),
            Err(ProjectionError::Format)
        ));
    }
}
