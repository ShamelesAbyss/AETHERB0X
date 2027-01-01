//! Internal staged checkpoint: native ground + bounded civic owner + age.
//! Does not include the rest of World, app receipts or ABJ command history.
use crate::{
    civilizations::{CivicCheckpointError, Civilizations},
    ground_checkpoint::{self, GroundCheckpoint, GroundError},
    powers::PowerState,
    Ruleset,
};
use eidolith::{chronos::ChronosWorld, entropy::EntropyWorld, nexus::crc32_ieee};

const MAGIC: &[u8; 4] = b"ARC1";
const HEADER: usize = 30;
const AGE_BYTES: usize = 9;
const CRC_BYTES: usize = 4;
const MAX_CIVIC: usize = 384 * 1024;
pub const MAX_CAPSULE_BYTES: usize =
    HEADER + AGE_BYTES + ground_checkpoint::MAX_CHECKPOINT_BYTES + MAX_CIVIC + CRC_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsuleError {
    Bounds,
    Envelope,
    Checksum,
    Age,
    Ground(GroundError),
    Civic(CivicCheckpointError),
    NonCanonical,
}

impl std::fmt::Display for CapsuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for CapsuleError {}

pub struct RealmCapsule {
    pub ground: GroundCheckpoint,
    pub civic: Civilizations,
    pub age: PowerState,
}

impl RealmCapsule {
    pub fn tick(&self) -> u64 {
        self.ground.tick()
    }
}

fn check_side(side: u16) -> Result<(), CapsuleError> {
    // No portable ABJ or public world size is authorized by this internal envelope.
    if !crate::checkpoint_sections::supports_stage_side(side) {
        return Err(CapsuleError::Bounds);
    }
    Ok(())
}

fn civic_header_matches(civic: &[u8], side: u16, seed: u64, tick: u64, ruleset: Ruleset) -> bool {
    (26..=MAX_CIVIC).contains(&civic.len())
        && match ruleset {
            Ruleset::V010 => matches!(&civic[..4], b"CIV1" | b"CIV2"),
            #[cfg(any(test, feature = "private-durable-preview"))]
            Ruleset::V020 => matches!(&civic[..4], b"CVB3" | b"CVB4"),
            #[cfg(not(any(test, feature = "private-durable-preview")))]
            Ruleset::V020 => false,
        }
        && civic[4..12] == seed.to_le_bytes()
        && civic[12..14] == side.to_le_bytes()
        && civic[14..22] == tick.to_le_bytes()
}

fn encode_civic(civic: &Civilizations, ruleset: Ruleset) -> Result<Vec<u8>, CapsuleError> {
    match ruleset {
        Ruleset::V010 => civic.encode_civic_checkpoint().map_err(CapsuleError::Civic),
        #[cfg(any(test, feature = "private-durable-preview"))]
        Ruleset::V020 => civic
            .encode_modern_siege_for_test()
            .map_err(CapsuleError::Civic),
        #[cfg(not(any(test, feature = "private-durable-preview")))]
        Ruleset::V020 => Err(CapsuleError::Envelope),
    }
}

pub fn encode_realm_capsule(
    side: u16,
    seed: u64,
    surface: &EntropyWorld,
    clock: &ChronosWorld,
    civic: &Civilizations,
    age: PowerState,
) -> Result<Vec<u8>, CapsuleError> {
    encode_realm_capsule_profile(side, seed, surface, clock, civic, age, Ruleset::V010)
}

pub(crate) fn encode_realm_capsule_profile(
    side: u16,
    seed: u64,
    surface: &EntropyWorld,
    clock: &ChronosWorld,
    civic: &Civilizations,
    age: PowerState,
    ruleset: Ruleset,
) -> Result<Vec<u8>, CapsuleError> {
    check_side(side)?;
    let tick = clock.world_tick();
    let age = age.encode();
    PowerState::decode(&age, tick).ok_or(CapsuleError::Age)?;
    let civic = encode_civic(civic, ruleset)?;
    if !civic_header_matches(&civic, side, seed, tick, ruleset) {
        return Err(CapsuleError::Envelope);
    }
    let ground = ground_checkpoint::encode_ground(side, seed, surface, clock)
        .map_err(CapsuleError::Ground)?;
    let mut out = Vec::with_capacity(HEADER + AGE_BYTES + ground.len() + civic.len() + CRC_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&side.to_le_bytes());
    out.extend_from_slice(&seed.to_le_bytes());
    out.extend_from_slice(&tick.to_le_bytes());
    out.extend_from_slice(&(ground.len() as u32).to_le_bytes());
    out.extend_from_slice(&(civic.len() as u32).to_le_bytes());
    out.extend_from_slice(&age);
    out.extend_from_slice(&ground);
    out.extend_from_slice(&civic);
    out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
    Ok(out)
}

pub fn decode_realm_capsule(
    bytes: &[u8],
    side: u16,
    seed: u64,
) -> Result<RealmCapsule, CapsuleError> {
    decode_realm_capsule_profile(bytes, side, seed, Ruleset::V010)
}

pub(crate) fn decode_realm_capsule_profile(
    bytes: &[u8],
    side: u16,
    seed: u64,
    ruleset: Ruleset,
) -> Result<RealmCapsule, CapsuleError> {
    check_side(side)?;
    if !(HEADER + AGE_BYTES + CRC_BYTES..=MAX_CAPSULE_BYTES).contains(&bytes.len())
        || &bytes[..4] != MAGIC
        || bytes[4..6] != side.to_le_bytes()
        || bytes[6..14] != seed.to_le_bytes()
    {
        return Err(CapsuleError::Envelope);
    }
    let tick = u64::from_le_bytes(
        bytes[14..22]
            .try_into()
            .map_err(|_| CapsuleError::Envelope)?,
    );
    let read_u32 =
        |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("bounded fixed offset"));
    let ground_len = read_u32(22) as usize;
    let civic_len = read_u32(26) as usize;
    if ground_len > ground_checkpoint::MAX_CHECKPOINT_BYTES || civic_len > MAX_CIVIC {
        return Err(CapsuleError::Envelope);
    }
    let body_end = bytes.len() - CRC_BYTES;
    let ground_at = HEADER + AGE_BYTES;
    let civic_at = ground_at
        .checked_add(ground_len)
        .ok_or(CapsuleError::Envelope)?;
    if civic_at.checked_add(civic_len) != Some(body_end) {
        return Err(CapsuleError::Envelope);
    }
    if read_u32(body_end) != crc32_ieee(&bytes[..body_end]) {
        return Err(CapsuleError::Checksum);
    }
    let age_bytes = &bytes[HEADER..ground_at];
    let age = PowerState::decode(age_bytes, tick).ok_or(CapsuleError::Age)?;
    let civic_bytes = &bytes[civic_at..body_end];
    if !civic_header_matches(civic_bytes, side, seed, tick, ruleset) {
        return Err(CapsuleError::Envelope);
    }
    let ground = ground_checkpoint::decode_ground(&bytes[ground_at..civic_at], side, seed)
        .map_err(CapsuleError::Ground)?;
    if ground.tick() != tick {
        return Err(CapsuleError::Envelope);
    }
    let civic = match ruleset {
        Ruleset::V010 => Civilizations::decode_civic_checkpoint(civic_bytes, seed, side, tick),
        #[cfg(any(test, feature = "private-durable-preview"))]
        Ruleset::V020 => Civilizations::decode_modern_siege_for_test(civic_bytes, seed, side, tick),
        #[cfg(not(any(test, feature = "private-durable-preview")))]
        Ruleset::V020 => return Err(CapsuleError::Envelope),
    }
    .map_err(CapsuleError::Civic)?;
    if encode_civic(&civic, ruleset)? != civic_bytes || age.encode() != age_bytes {
        return Err(CapsuleError::NonCanonical);
    }
    Ok(RealmCapsule { ground, civic, age })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{civilizations::Culture, powers::Age};
    use eidolith::{
        chronos::ChronosConfig,
        entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial},
    };

    const SEED: u64 = 4507;
    const SIDE: u16 = 32;

    fn fixture() -> RealmCapsule {
        let dim = i32::from(SIDE);
        let mut surface = EntropyWorld::new(
            dim,
            dim,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            256,
        )
        .unwrap();
        for y in 19..=24 {
            for x in 19..=24 {
                surface
                    .set_cell(
                        x,
                        y,
                        EntropyCell {
                            material: if (x + y) % 4 == 0 {
                                EntropyMaterial::Stone
                            } else {
                                EntropyMaterial::Timber
                            },
                            vegetation_mu: 620,
                            soil_moisture_mu: 540,
                            ..EntropyCell::default()
                        },
                    )
                    .unwrap();
            }
        }
        surface
            .set_cell(
                4,
                4,
                EntropyCell {
                    water_mu: 1600,
                    elevation_cm: 65,
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        let mut civic = Civilizations::new(SEED, SIDE);
        civic
            .found(Culture::Dawnfolk, 21, 21, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .unwrap();
        RealmCapsule {
            ground: GroundCheckpoint {
                surface,
                clock: ChronosWorld::new(ChronosConfig::standard(SEED)).unwrap(),
            },
            civic,
            age: PowerState::default(),
        }
    }

    fn encode(c: &RealmCapsule) -> Vec<u8> {
        encode_realm_capsule(
            SIDE,
            SEED,
            &c.ground.surface,
            &c.ground.clock,
            &c.civic,
            c.age,
        )
        .unwrap()
    }

    fn step(c: &mut RealmCapsule) {
        c.ground.surface.step_tick(None).unwrap();
        c.ground.clock.step_tick(None).unwrap();
        let tick = c.tick();
        c.civic.step(tick, |x, y| {
            c.ground.surface.get_cell(i32::from(x), i32::from(y))
        });
    }

    #[test]
    fn native_wet_ground_and_working_town_continue_after_same_cold_capsule() {
        let mut warm = fixture();
        let original_food = warm.civic.towns()[0].food;
        for _ in 0..6 {
            step(&mut warm);
        }
        let mut age = [0; AGE_BYTES];
        age[0] = Age::Seedtide as u8;
        age[1..].copy_from_slice(&4u64.to_le_bytes());
        warm.age = PowerState::decode(&age, warm.tick()).unwrap();
        let stored = encode(&warm);
        let mut cold = decode_realm_capsule(&stored, SIDE, SEED).unwrap();
        assert_eq!(cold.age.encode(), age);
        assert_eq!(encode(&cold), stored);
        for _ in 0..8 {
            step(&mut warm);
            step(&mut cold);
            assert_eq!(warm.civic.state_hash(), cold.civic.state_hash());
            assert_eq!(
                warm.ground.surface.state_hash(),
                cold.ground.surface.state_hash()
            );
            assert_eq!(encode(&warm), encode(&cold));
        }
        assert!(cold.ground.surface.get_cell(4, 5).unwrap().water_mu > 0);
        assert_ne!(cold.civic.towns()[0].food, original_food);
        assert_eq!(cold.tick(), 14);
    }

    #[test]
    fn rejects_partial_damage_age_and_cross_component_binding() {
        let mut warm = fixture();
        step(&mut warm);
        let bytes = encode(&warm);
        assert!(matches!(
            decode_realm_capsule(&bytes, 255, SEED),
            Err(CapsuleError::Bounds)
        ));
        assert!(matches!(
            decode_realm_capsule(&bytes, 256, SEED),
            Err(CapsuleError::Envelope)
        ));
        assert!(matches!(
            decode_realm_capsule(&bytes[..bytes.len() - 1], SIDE, SEED),
            Err(CapsuleError::Envelope)
        ));
        let mut bad_age = bytes.clone();
        bad_age[HEADER] = 255;
        assert!(matches!(
            decode_realm_capsule(&bad_age, SIDE, SEED),
            Err(CapsuleError::Checksum)
        ));
        fix_outer(&mut bad_age);
        assert!(matches!(
            decode_realm_capsule(&bad_age, SIDE, SEED),
            Err(CapsuleError::Age)
        ));
        let mut future = bytes.clone();
        future[HEADER + 1..HEADER + AGE_BYTES].copy_from_slice(&3u64.to_le_bytes());
        fix_outer(&mut future);
        assert!(matches!(
            decode_realm_capsule(&future, SIDE, SEED),
            Err(CapsuleError::Age)
        ));

        let mut bad_civic = bytes.clone();
        let ground_len = u32::from_le_bytes(bytes[22..26].try_into().unwrap()) as usize;
        let civic_at = HEADER + AGE_BYTES + ground_len;
        bad_civic[civic_at + 4] ^= 1;
        fix_outer(&mut bad_civic);
        assert!(matches!(
            decode_realm_capsule(&bad_civic, SIDE, SEED),
            Err(CapsuleError::Envelope)
        ));
        let mut damaged_civic = bytes.clone();
        let civic_crc_tail = damaged_civic.len() - CRC_BYTES - 1;
        damaged_civic[civic_crc_tail] ^= 1;
        fix_outer(&mut damaged_civic);
        assert!(matches!(
            decode_realm_capsule(&damaged_civic, SIDE, SEED),
            Err(CapsuleError::Civic(CivicCheckpointError::Invalid))
        ));
        let mut invalid_ground = bytes.clone();
        invalid_ground[HEADER + AGE_BYTES + 50] ^= 1;
        fix_outer(&mut invalid_ground);
        assert!(matches!(
            decode_realm_capsule(&invalid_ground, SIDE, SEED),
            Err(CapsuleError::Ground(GroundError::Checksum))
        ));
        assert_eq!(encode(&warm), bytes);
    }

    fn fix_outer(bytes: &mut [u8]) {
        let end = bytes.len() - 4;
        let crc = crc32_ieee(&bytes[..end]);
        bytes[end..].copy_from_slice(&crc.to_le_bytes());
    }
}
