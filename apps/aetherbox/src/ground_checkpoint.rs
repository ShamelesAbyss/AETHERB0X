//! Ground-only internal checkpoint for the app's default-field ENTROPY and
//! observer-free, regionless CHRONOS clocks. Not a World save. Stock ENT1
//! omits custom field settings and pending queues; CHR1 omits observers.
//! Do not bind a foreign surface with customized field settings or an
//! observer-driven clock here (the stock APIs do not expose getters).
use eidolith::{
    chronos::{ChronosConfig, ChronosWorld},
    entropy::{EdgePolicy, EntropyGeometry, EntropyWorld, ENTROPY_MAX_CELLS},
    nexus::crc32_ieee,
};

const MAGIC: &[u8; 4] = b"AGC1";
const HEADER: usize = 30;
const CRC: usize = 4;
// Pinned stock ENT1: 124 header/ledger bytes, 56 per tile, 4 CRC.
const ENT_FIXED: usize = 128;
const ENT_CELL: usize = 56;
// Standard CHR1 header, no regions/irreversible log, and CRC.
const CHR_CLOCK_ONLY: usize = 67;
pub const MAX_CHECKPOINT_BYTES: usize =
    HEADER + ENT_FIXED + ENT_CELL * ENTROPY_MAX_CELLS + CHR_CLOCK_ONLY + CRC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroundError {
    Envelope,
    Checksum,
    Bounds,
    SourcePolicy,
    TerrainRange,
    Tick,
    Entropy,
    Chronos,
    NonCanonical,
}

impl std::fmt::Display for GroundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for GroundError {}

pub struct GroundCheckpoint {
    pub surface: EntropyWorld,
    pub clock: ChronosWorld,
}

impl GroundCheckpoint {
    pub fn tick(&self) -> u64 {
        self.clock.world_tick()
    }
}

fn ent_len(side: u16) -> Result<usize, GroundError> {
    if !(16..=128).contains(&side) && side != 256 {
        return Err(GroundError::Bounds);
    }
    let n = usize::from(side)
        .checked_pow(2)
        .ok_or(GroundError::Bounds)?;
    if n > ENTROPY_MAX_CELLS {
        return Err(GroundError::Bounds);
    }
    n.checked_mul(ENT_CELL)
        .and_then(|x| x.checked_add(ENT_FIXED))
        .ok_or(GroundError::Bounds)
}

fn validate_native(
    side: u16,
    seed: u64,
    surface: &EntropyWorld,
    clock: &ChronosWorld,
) -> Result<(), GroundError> {
    let dim = i32::from(side);
    if surface.dimensions() != (dim, dim)
        || surface.geometry() != EntropyGeometry::TopDownPlanar
        || surface.edge_policy() != EdgePolicy::ClosedReflective
        || surface.pending_cascade_len() != 0
        || surface.ledger.pending_edge_flux_h2o != 0
        || clock.config() != ChronosConfig::standard(seed)
        || clock.region_count() != 0
        || !clock.irreversible_log().is_empty()
        || clock.named_identity_count() != 0
    {
        return Err(GroundError::SourcePolicy);
    }
    if clock.world_tick() != surface.tick() || surface.tick() == u64::MAX {
        return Err(GroundError::Tick);
    }
    // Finite-game numeric envelope and conservative one-step transfer
    // bounds; do not pass oversized or conduit-heavy foreign scenes into
    // the pinned serial native step. No mutation or normalization.
    let mut total_water = 0u64;
    let mut total_sediment = 0u64;
    for y in 0..dim {
        for x in 0..dim {
            let c = surface.get_cell(x, y).ok_or(GroundError::TerrainRange)?;
            if !(-100_000..=100_000).contains(&c.elevation_cm)
                || !(-8_000..=8_000).contains(&c.temp_d10)
                || c.water_mu > 1_000_000
                || c.ice_mu > 1_000_000
                || c.lava_mu > 1_000_000
                || c.conduit_group != 0
            {
                return Err(GroundError::TerrainRange);
            }
            total_water += u64::from(c.water_mu) + u64::from(c.ice_mu);
            total_sediment += c.total_sediment();
        }
    }
    // All native transfer additions and next-step i32 pressure inputs
    // remain in range even under concentrated water/sediment flow.
    if total_water > 100_000_000 || total_sediment > u64::from(u32::MAX) {
        return Err(GroundError::TerrainRange);
    }
    Ok(())
}

/// Encode only trusted app-owned native state with default field configs
/// and no CHRONOS observers. Closed pending queues are checked at runtime.
pub fn encode_ground(
    side: u16,
    seed: u64,
    surface: &EntropyWorld,
    clock: &ChronosWorld,
) -> Result<Vec<u8>, GroundError> {
    let expected_ent = ent_len(side)?;
    validate_native(side, seed, surface, clock)?;
    let ent = surface.encode_ent1().map_err(|_| GroundError::Entropy)?;
    let chr = clock.encode_chr1().map_err(|_| GroundError::Chronos)?;
    if ent.len() != expected_ent || chr.len() != CHR_CLOCK_ONLY {
        return Err(GroundError::Envelope);
    }
    validate_ent_header(&ent, side, surface.tick())?;
    let mut out = Vec::with_capacity(HEADER + ent.len() + chr.len() + CRC);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&side.to_le_bytes());
    out.extend_from_slice(&seed.to_le_bytes());
    out.extend_from_slice(&surface.tick().to_le_bytes());
    out.extend_from_slice(&(ent.len() as u32).to_le_bytes());
    out.extend_from_slice(&(chr.len() as u32).to_le_bytes());
    out.extend_from_slice(&ent);
    out.extend_from_slice(&chr);
    out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
    Ok(out)
}

fn validate_ent_header(ent: &[u8], side: u16, tick: u64) -> Result<(), GroundError> {
    let side_bytes = i32::from(side).to_le_bytes();
    if &ent[..4] != b"ENT1"
        || ent[6..10] != side_bytes
        || ent[10..14] != side_bytes
        || ent[14..16] != [0, 0]
        || ent[16..24] != tick.to_le_bytes()
    {
        return Err(GroundError::SourcePolicy);
    }
    let cascade = u32::from_le_bytes(ent[24..28].try_into().map_err(|_| GroundError::Envelope)?);
    if !(1..=1024).contains(&cascade) {
        return Err(GroundError::SourcePolicy);
    }
    Ok(())
}

/// Validate outer and both inner envelopes before returning newly owned
/// ground/clock state. No change to any running realm on rejection.
pub fn decode_ground(bytes: &[u8], side: u16, seed: u64) -> Result<GroundCheckpoint, GroundError> {
    let expected_ent = ent_len(side)?;
    if bytes.len() > MAX_CHECKPOINT_BYTES
        || bytes.len() != HEADER + expected_ent + CHR_CLOCK_ONLY + CRC
        || &bytes[..4] != MAGIC
        || bytes[4..6] != side.to_le_bytes()
        || bytes[6..14] != seed.to_le_bytes()
    {
        return Err(GroundError::Envelope);
    }
    let read_u32 =
        |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("bounded fixed offset"));
    let tick = u64::from_le_bytes(
        bytes[14..22]
            .try_into()
            .map_err(|_| GroundError::Envelope)?,
    );
    if read_u32(22) as usize != expected_ent || read_u32(26) as usize != CHR_CLOCK_ONLY {
        return Err(GroundError::Envelope);
    }
    let limit = bytes.len() - CRC;
    if read_u32(limit) != crc32_ieee(&bytes[..limit]) {
        return Err(GroundError::Checksum);
    }
    let (ent, chr) = bytes[HEADER..limit].split_at(expected_ent);
    validate_ent_header(ent, side, tick)?;
    let surface = EntropyWorld::decode_ent1(ent).map_err(|_| GroundError::Entropy)?;
    let clock = ChronosWorld::decode_chr1(chr).map_err(|_| GroundError::Chronos)?;
    validate_native(side, seed, &surface, &clock)?;
    if clock.world_tick() != tick {
        return Err(GroundError::Tick);
    }
    if surface.encode_ent1().map_err(|_| GroundError::Entropy)? != ent
        || clock.encode_chr1().map_err(|_| GroundError::Chronos)? != chr
    {
        return Err(GroundError::NonCanonical);
    }
    Ok(GroundCheckpoint { surface, clock })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn fixture(side: u16, seed: u64) -> GroundCheckpoint {
        let dim = i32::from(side);
        let mut surface = EntropyWorld::new(
            dim,
            dim,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            256,
        )
        .unwrap();
        surface
            .set_cell(
                5,
                5,
                EntropyCell {
                    material: EntropyMaterial::Soil,
                    elevation_cm: 100,
                    water_mu: 1400,
                    erodible_mass_mu: 340,
                    soil_moisture_mu: 800,
                    influence_fields: [250, 55, 310, 20],
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        let clock = ChronosWorld::new(ChronosConfig::standard(seed)).unwrap();
        GroundCheckpoint { surface, clock }
    }

    fn step(core: &mut GroundCheckpoint) {
        core.surface.step_tick(None).unwrap();
        core.clock.step_tick(None).unwrap();
    }

    fn wrap(side: u16, seed: u64, g: &GroundCheckpoint) -> Vec<u8> {
        encode_ground(side, seed, &g.surface, &g.clock).unwrap()
    }

    fn fix_outer(bytes: &mut [u8]) {
        let last = bytes.len() - CRC;
        let crc = crc32_ieee(&bytes[..last]);
        bytes[last..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn paired_wet_native_continuation_is_byte_exact() {
        let mut warm = fixture(32, 4507);
        for _ in 0..5 {
            step(&mut warm);
        }
        let saved = wrap(32, 4507, &warm);
        let mut cold = decode_ground(&saved, 32, 4507).unwrap();
        assert_eq!(cold.tick(), 5);
        assert_eq!(wrap(32, 4507, &cold), saved);
        assert!(warm.surface.get_cell(6, 5).unwrap().water_mu > 0);
        for _ in 0..12 {
            step(&mut warm);
            step(&mut cold);
            assert_eq!(warm.surface.state_hash(), cold.surface.state_hash());
            assert_eq!(warm.clock.state_hash(), cold.clock.state_hash());
            assert_eq!(wrap(32, 4507, &warm), wrap(32, 4507, &cold));
        }
    }

    #[test]
    fn outer_inner_and_cross_realm_failures_are_independent() {
        let origin = fixture(16, 83);
        let canonical = wrap(16, 83, &origin);
        assert!(matches!(
            decode_ground(&canonical[..canonical.len() - 1], 16, 83),
            Err(GroundError::Envelope)
        ));
        assert!(matches!(
            decode_ground(&canonical, 17, 83),
            Err(GroundError::Envelope)
        ));
        assert!(matches!(
            decode_ground(&canonical, 16, 84),
            Err(GroundError::Envelope)
        ));
        let mut corrupted = canonical.clone();
        corrupted[HEADER + 50] ^= 1;
        assert!(matches!(
            decode_ground(&corrupted, 16, 83),
            Err(GroundError::Checksum)
        ));
        fix_outer(&mut corrupted);
        assert!(matches!(
            decode_ground(&corrupted, 16, 83),
            Err(GroundError::Entropy)
        ));
        let at = HEADER + ent_len(16).unwrap();
        let mut bad_clock = canonical.clone();
        bad_clock[at + 14] ^= 1;
        fix_outer(&mut bad_clock);
        assert!(matches!(
            decode_ground(&bad_clock, 16, 83),
            Err(GroundError::Chronos)
        ));
        let wrong = fixture(16, 84).clock.encode_chr1().unwrap();
        let mut mismatched = canonical.clone();
        mismatched[at..at + CHR_CLOCK_ONLY].copy_from_slice(&wrong);
        fix_outer(&mut mismatched);
        assert!(matches!(
            decode_ground(&mismatched, 16, 83),
            Err(GroundError::SourcePolicy)
        ));
        let mut later = fixture(16, 83);
        later.clock.step_tick(None).unwrap();
        assert!(matches!(
            encode_ground(16, 83, &later.surface, &later.clock),
            Err(GroundError::Tick)
        ));
        let wrong_tick = later.clock.encode_chr1().unwrap();
        mismatched[at..at + CHR_CLOCK_ONLY].copy_from_slice(&wrong_tick);
        fix_outer(&mut mismatched);
        assert!(matches!(
            decode_ground(&mismatched, 16, 83),
            Err(GroundError::Tick)
        ));
        assert_eq!(wrap(16, 83, &origin), canonical);
    }

    #[test]
    fn stock_max_square_is_a_bounded_codec_only_fixture() {
        let mut stock = fixture(256, 18);
        stock
            .surface
            .set_cell(
                255,
                255,
                EntropyCell {
                    lava_mu: 250,
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        let bytes = wrap(256, 18, &stock);
        assert_eq!(bytes.len(), MAX_CHECKPOINT_BYTES);
        let prior = decode_ground(&bytes, 256, 18).unwrap();
        assert_eq!(
            prior.surface.get_cell(255, 255),
            stock.surface.get_cell(255, 255)
        );
        assert!(matches!(
            decode_ground(&bytes, 257, 18),
            Err(GroundError::Bounds)
        ));
        assert_eq!(wrap(256, 18, &prior), bytes);
        stock.surface.queue_edge_flux(255, 255, 1);
        assert!(matches!(
            encode_ground(256, 18, &stock.surface, &stock.clock),
            Err(GroundError::SourcePolicy)
        ));
        let mut queued = fixture(16, 18);
        queued.surface.damage_cell(5, 5, 1000);
        assert!(queued.surface.pending_cascade_len() > 0);
        assert!(matches!(
            encode_ground(16, 18, &queued.surface, &queued.clock),
            Err(GroundError::SourcePolicy)
        ));
    }
}
