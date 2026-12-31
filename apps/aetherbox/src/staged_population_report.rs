//! Last completed mass-scheduler counters alongside a verified ABP1 owner.
//! This is bounded telemetry, not an authority that can advance the world.
use crate::{
    checkpoint_sections::Binding,
    population::{
        Population, PopulationReport, MAX_ADVANCED_PER_TICK, MAX_POPULATION, MAX_PROBES_PER_TICK,
    },
    World,
};
use eidolith::nexus::crc32_ieee;

const MAGIC: &[u8; 4] = b"APR1";
pub const REPORT_BYTES: usize = 48;
const CHECKSUM_AT: usize = 44;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportPhase {
    Bootstrap,
    CompletedTick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    NoPopulation,
    Binding,
    Envelope,
    Checksum,
    OwnerMismatch,
    Counters,
}
impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ReportError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StagedPopulationReport {
    binding: Binding,
    phase: ReportPhase,
    assigned: u16,
    live: u16,
    owner_crc: u32,
    report: PopulationReport,
}

impl StagedPopulationReport {
    pub fn capture(world: &World) -> Result<Self, ReportError> {
        let owner = world.population().ok_or(ReportError::NoPopulation)?;
        Self::from_owner(
            Binding {
                side: world.side(),
                seed: world.seed(),
                tick: world.tick(),
            },
            owner,
            world.population_report(),
        )
    }

    fn from_owner(
        binding: Binding,
        owner: &Population,
        report: PopulationReport,
    ) -> Result<Self, ReportError> {
        let (assigned, live, owner_crc) = fingerprint(binding, owner)?;
        let phase = if binding.tick == 0 {
            ReportPhase::Bootstrap
        } else {
            ReportPhase::CompletedTick
        };
        validate_counts(phase, assigned, live, report)?;
        Ok(Self {
            binding,
            phase,
            assigned,
            live,
            owner_crc,
            report,
        })
    }

    pub fn report(self) -> PopulationReport {
        self.report
    }
    pub fn phase(self) -> ReportPhase {
        self.phase
    }
    pub fn binding(self) -> Binding {
        self.binding
    }

    pub fn encode(self) -> [u8; REPORT_BYTES] {
        let mut out = [0; REPORT_BYTES];
        out[..4].copy_from_slice(MAGIC);
        out[4..6].copy_from_slice(&self.binding.side.to_le_bytes());
        out[6..14].copy_from_slice(&self.binding.seed.to_le_bytes());
        out[14..22].copy_from_slice(&self.binding.tick.to_le_bytes());
        out[22] = match self.phase {
            ReportPhase::Bootstrap => 0,
            ReportPhase::CompletedTick => 1,
        };
        out[24..26].copy_from_slice(&self.assigned.to_le_bytes());
        out[26..28].copy_from_slice(&self.live.to_le_bytes());
        out[28..32].copy_from_slice(&self.owner_crc.to_le_bytes());
        let p = self.report;
        for (i, value) in [p.probed, p.advanced, p.moved, p.fed, p.hunted, p.died]
            .into_iter()
            .enumerate()
        {
            out[32 + i * 2..34 + i * 2].copy_from_slice(&(value as u16).to_le_bytes());
        }
        let crc = crc32_ieee(&out[..CHECKSUM_AT]);
        out[CHECKSUM_AT..].copy_from_slice(&crc.to_le_bytes());
        out
    }

    /// The ABP1 witness prevents pairing unrelated staged owner bytes by
    /// mistake; a CRC or structurally valid report is not provenance proof.
    pub fn decode(
        bytes: &[u8],
        expected: Binding,
        owner: &Population,
    ) -> Result<Self, ReportError> {
        validate_binding(expected)?;
        let bytes: &[u8; REPORT_BYTES] = bytes.try_into().map_err(|_| ReportError::Envelope)?;
        if &bytes[..4] != MAGIC || bytes[23] != 0 {
            return Err(ReportError::Envelope);
        }
        if bytes[4..6] != expected.side.to_le_bytes()
            || bytes[6..14] != expected.seed.to_le_bytes()
            || bytes[14..22] != expected.tick.to_le_bytes()
        {
            return Err(ReportError::Binding);
        }
        if bytes[CHECKSUM_AT..] != crc32_ieee(&bytes[..CHECKSUM_AT]).to_le_bytes() {
            return Err(ReportError::Checksum);
        }
        let phase = match bytes[22] {
            0 if expected.tick == 0 => ReportPhase::Bootstrap,
            1 if expected.tick > 0 => ReportPhase::CompletedTick,
            _ => return Err(ReportError::Counters),
        };
        let read = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let (assigned, live) = (read(24), read(26));
        let owner_crc = u32::from_le_bytes(
            bytes[28..32]
                .try_into()
                .map_err(|_| ReportError::Envelope)?,
        );
        let (a, l, witness) = fingerprint(expected, owner)?;
        if (assigned, live, owner_crc) != (a, l, witness) {
            return Err(ReportError::OwnerMismatch);
        }
        let [probed, advanced, moved, fed, hunted, died] =
            [32, 34, 36, 38, 40, 42].map(|at| usize::from(read(at)));
        let report = PopulationReport {
            probed,
            advanced,
            moved,
            fed,
            hunted,
            died,
        };
        validate_counts(phase, assigned, live, report)?;
        Ok(Self {
            binding: expected,
            phase,
            assigned,
            live,
            owner_crc,
            report,
        })
    }
}

fn validate_binding(b: Binding) -> Result<(), ReportError> {
    if (!(16..=128).contains(&b.side) && b.side != 256) || b.tick == u64::MAX {
        return Err(ReportError::Binding);
    }
    Ok(())
}

fn fingerprint(binding: Binding, owner: &Population) -> Result<(u16, u16, u32), ReportError> {
    validate_binding(binding)?;
    let assigned = owner.assigned_rows();
    let live = owner.len();
    if assigned == 0 || assigned > MAX_POPULATION || live > assigned {
        return Err(ReportError::OwnerMismatch);
    }
    // Only implementation-exposed canonical owner metadata is consulted.
    // Current post-tick LOD preferences do not validate historical visits
    // (a player can change a LOD before capturing the completed tick).
    let bytes = owner.encode();
    if bytes.len() < 26
        || &bytes[..4] != b"ABP1"
        || bytes[4..12] != binding.seed.to_le_bytes()
        || bytes[12..14] != binding.side.to_le_bytes()
        || bytes[14..22] != binding.tick.to_le_bytes()
    {
        return Err(ReportError::OwnerMismatch);
    }
    Ok((assigned as u16, live as u16, crc32_ieee(&bytes)))
}

fn validate_counts(
    phase: ReportPhase,
    assigned: u16,
    live: u16,
    p: PopulationReport,
) -> Result<(), ReportError> {
    let (assigned, live) = (usize::from(assigned), usize::from(live));
    if phase == ReportPhase::Bootstrap && (p != PopulationReport::default() || live != assigned) {
        return Err(ReportError::Counters);
    }
    if p.probed > MAX_PROBES_PER_TICK
        || p.advanced > MAX_ADVANCED_PER_TICK
        || p.advanced > p.probed
        || (p.advanced == 0) != (p.probed == 0)
        || p.moved > p.advanced
        || p.fed > p.advanced
        || p.hunted > p.advanced
        || p.hunted > p.died
        || p.died > assigned - live
        || p.died - p.hunted > p.advanced
        || p.advanced > live + p.died
    {
        return Err(ReportError::Counters);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{population::Lod, Preset};

    fn restamp(bytes: &mut [u8; REPORT_BYTES]) {
        let crc = crc32_ieee(&bytes[..CHECKSUM_AT]);
        bytes[CHECKSUM_AT..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn actual_ten_thousand_owner_roundtrips_bootstrap_and_live_report() {
        let mut world = World::new(4507, Preset::BoxWorld, 64).unwrap();
        assert_eq!(
            StagedPopulationReport::capture(&world),
            Err(ReportError::NoPopulation)
        );
        assert_eq!(world.populate(10_000).unwrap(), 10_000);
        let first = StagedPopulationReport::capture(&world).unwrap();
        assert_eq!(first.phase(), ReportPhase::Bootstrap);
        assert_eq!(first.report(), PopulationReport::default());
        let raw = world.population().unwrap().encode();
        let restored = Population::decode(&raw, 4507, 64).unwrap();
        assert_eq!(
            StagedPopulationReport::decode(&first.encode(), first.binding(), &restored),
            Ok(first)
        );
        world.advance().unwrap();
        // A LOD command may be applied after the report was produced.
        for y in 0..4 {
            for x in 0..4 {
                world.set_population_lod(x, y, Lod::Dormant).unwrap();
            }
        }
        let ran = StagedPopulationReport::capture(&world).unwrap();
        assert_eq!(ran.phase(), ReportPhase::CompletedTick);
        assert!(ran.report().advanced > 0);
        assert_eq!(ran.report(), world.population_report());
        let owner = world.population().unwrap();
        let restored = Population::decode(&owner.encode(), 4507, 64).unwrap();
        assert_eq!(
            StagedPopulationReport::decode(&ran.encode(), ran.binding(), &restored),
            Ok(ran)
        );
        assert_eq!(
            StagedPopulationReport::decode(&ran.encode(), ran.binding(), owner)
                .unwrap()
                .encode(),
            ran.encode()
        );
        world.advance().unwrap();
        let dormant = StagedPopulationReport::capture(&world).unwrap();
        assert_eq!(dormant.report(), PopulationReport::default());
        assert_eq!(dormant.phase(), ReportPhase::CompletedTick);
    }

    #[test]
    fn damaged_and_validly_checksummed_counter_owner_or_phase_mismatch_fail() {
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        assert_eq!(world.populate(128).unwrap(), 128);
        world.advance().unwrap();
        let report = StagedPopulationReport::capture(&world).unwrap();
        let owner = world.population().unwrap();
        let bytes = report.encode();
        assert_eq!(
            StagedPopulationReport::decode(&bytes[..47], report.binding(), owner),
            Err(ReportError::Envelope)
        );
        assert_eq!(
            StagedPopulationReport::decode(
                &bytes,
                Binding {
                    tick: report.binding().tick + 1,
                    ..report.binding()
                },
                owner
            ),
            Err(ReportError::Binding)
        );
        let mut tampered = bytes;
        tampered[32] ^= 1;
        assert_eq!(
            StagedPopulationReport::decode(&tampered, report.binding(), owner),
            Err(ReportError::Checksum)
        );
        let mut tampered = bytes;
        tampered[32..34].copy_from_slice(&u16::MAX.to_le_bytes());
        restamp(&mut tampered);
        assert_eq!(
            StagedPopulationReport::decode(&tampered, report.binding(), owner),
            Err(ReportError::Counters)
        );
        let mut tampered = bytes;
        tampered[22] = 0;
        restamp(&mut tampered);
        assert_eq!(
            StagedPopulationReport::decode(&tampered, report.binding(), owner),
            Err(ReportError::Counters)
        );
        let mut mismatched = Population::decode(&owner.encode(), 4507, 32).unwrap();
        mismatched.set_region_lod(0, 0, Lod::Dormant).unwrap();
        assert_eq!(
            StagedPopulationReport::decode(&bytes, report.binding(), &mismatched),
            Err(ReportError::OwnerMismatch)
        );
    }

    #[test]
    fn apr1_binds_wide_owner_far_region_and_rejects_other_wide_sides() {
        use crate::bestiary::Kind;
        use eidolith::entropy::{EntropyCell, EntropyMaterial};
        let meadow = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 500,
            soil_moisture_mu: 600,
            ..Default::default()
        };
        let mut owner = Population::new(4507, 256).unwrap();
        let id = owner.spawn(Kind::VerdantStag, 255, 255, meadow).unwrap();
        let b = Binding {
            seed: 4507,
            side: 256,
            tick: 1,
        };
        let report = owner.step(1, |_, _| Some(meadow));
        assert!(report.advanced > 0);
        let record = StagedPopulationReport::from_owner(b, &owner, report).unwrap();
        let packet = record.encode();
        assert_eq!(packet.len(), REPORT_BYTES);
        let cold = Population::decode(&owner.encode(), b.seed, b.side).unwrap();
        assert_eq!(owner.actor(id), cold.actor(id));
        assert_eq!(
            StagedPopulationReport::decode(&packet, b, &cold),
            Ok(record)
        );
        for side in [255, 257] {
            assert_eq!(
                StagedPopulationReport::decode(&packet, Binding { side, ..b }, &cold),
                Err(ReportError::Binding)
            );
        }
    }
}
