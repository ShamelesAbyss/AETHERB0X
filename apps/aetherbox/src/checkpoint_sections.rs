//! Borrowed TLV staging envelope for the AETHERB0X checkpoint research path.
//! Reading the envelope does not validate owner semantics, authorize external
//! import, or replace ABJ. Decode each owner separately before any activation.
use eidolith::nexus::crc32_ieee;

const MAGIC: &[u8; 4] = b"ACS1";
const HEADER: usize = 24;
const SECTION_HEADER: usize = 5;
const CRC: usize = 4;
pub const MAX_ENVELOPE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    pub side: u16,
    pub seed: u64,
    pub tick: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SectionTag {
    GroundCivicAge = 1,
    BiomeSubstrate = 2,
    AtlasOverrides = 3,
    Bestiary = 4,
    Population = 5,
    Exotics = 6,
    Field = 7,
    Skyfront = 8,
    Crop = 9,
    Settler = 10,
    Mire = 11,
    Rune = 12,
    Industry = 13,
    /// Reserved for an opt-in native transcript format. Its structural
    /// acceptance is not validation and must not activate a calamity.
    CalamityTranscript = 14,
    EraHistory = 15,
    NexusCursor = 16,
    RealmHistory = 17,
    CivicFlight = 18,
    Identity = 19,
    PresentationCursor = 20,
    PopulationReport = 21,
    Tornado = 22,
    Footbridge = 23,
    Ruleset = 24,
}

impl SectionTag {
    pub const ALL: [Self; 24] = [
        Self::GroundCivicAge,
        Self::BiomeSubstrate,
        Self::AtlasOverrides,
        Self::Bestiary,
        Self::Population,
        Self::Exotics,
        Self::Field,
        Self::Skyfront,
        Self::Crop,
        Self::Settler,
        Self::Mire,
        Self::Rune,
        Self::Industry,
        Self::CalamityTranscript,
        Self::EraHistory,
        Self::NexusCursor,
        Self::RealmHistory,
        Self::CivicFlight,
        Self::Identity,
        Self::PresentationCursor,
        Self::PopulationReport,
        Self::Tornado,
        Self::Footbridge,
        Self::Ruleset,
    ];
    pub const REQUIRED: [Self; 3] = [
        Self::GroundCivicAge,
        Self::BiomeSubstrate,
        Self::AtlasOverrides,
    ];

    pub fn from_byte(tag: u8) -> Option<Self> {
        Self::ALL.get(usize::from(tag.checked_sub(1)?)).copied()
    }

    fn index(self) -> usize {
        self as usize - 1
    }

    fn check_len(self, binding: Binding, len: usize) -> bool {
        // ACS1 freezes first-generation owner bounds. Nested CRCs, format
        // rules and cross-owner references are NOT checked in this layer.
        let tiles = usize::from(binding.side).pow(2);
        let (min, max) = match self {
            Self::GroundCivicAge => (56 * tiles + 298, 56 * tiles + 393_488),
            Self::BiomeSubstrate => (1024, 1024),
            Self::AtlasOverrides => (28, 28 + 6 * tiles),
            Self::Bestiary => (24, 25_592),
            Self::Population => {
                let regions = ((usize::from(binding.side) + 15) / 16).pow(2).max(64);
                (29, 26 + 3 * regions + 13 * 12_000)
            }
            Self::Exotics => (28, 28 + 242 * 24),
            Self::Field => (28, 28 + 246 * 16),
            Self::Skyfront => (52, 52 + 12 * 8),
            Self::Crop => (23, 23 + 26 * 24),
            Self::Settler => (23, 23 + 8 * (19 + 4 * 17)),
            Self::Mire => (20, 20 + 96 * 6),
            Self::Rune => (28, 28 + 24 * 4),
            Self::Industry => (12, 12 + 12 * 3 * 24),
            Self::CalamityTranscript => (4, 256 * 1024),
            Self::EraHistory => (36, 36 + 32 * 10),
            Self::NexusCursor => (
                crate::nexus_cursor::CURSOR_BYTES,
                crate::nexus_cursor::CURSOR_BYTES,
            ),
            Self::RealmHistory => (30, crate::staged_realm_history::MAX_BYTES),
            Self::CivicFlight => (36, crate::civilizations::MAX_CIVIC_HISTORY_BYTES),
            Self::Identity => (28, crate::staged_realm_identity::MAX_BYTES),
            Self::PresentationCursor => (28, crate::staged_presentation_cursors::MAX_BYTES),
            Self::Footbridge => (
                crate::footbridges::CHECKPOINT_MIN_BYTES,
                crate::footbridges::CHECKPOINT_MAX_BYTES,
            ),
            Self::Tornado => (
                crate::tornadoes::MIN_SNAPSHOT_BYTES,
                crate::tornadoes::MAX_SNAPSHOT_BYTES,
            ),
            Self::PopulationReport => (
                crate::staged_population_report::REPORT_BYTES,
                crate::staged_population_report::REPORT_BYTES,
            ),
            Self::Ruleset => (1, 1),
        };
        (min..=max).contains(&len)
            && match self {
                Self::AtlasOverrides => (len - min) % 6 == 0,
                Self::EraHistory => (len - min) % 10 == 0,
                _ => true,
            }
    }

    fn check_payload(self, binding: Binding, bytes: &[u8]) -> bool {
        self.check_len(binding, bytes.len())
            && (self != Self::AtlasOverrides
                || u32::from_le_bytes(bytes[16..20].try_into().expect("validated ABAP header"))
                    as usize
                    == (bytes.len() - 28) / 6)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SectionError {
    Bounds,
    Envelope,
    Binding,
    Checksum,
    Unknown,
    OutOfOrder,
    SectionSize(SectionTag),
    MissingRequired(SectionTag),
}

impl std::fmt::Display for SectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SectionError {}

#[derive(Clone, Copy, Debug)]
pub struct Sections<'a> {
    binding: Binding,
    entries: [Option<&'a [u8]>; SectionTag::ALL.len()],
}

impl<'a> Sections<'a> {
    pub fn binding(&self) -> Binding {
        self.binding
    }

    pub fn get(&self, tag: SectionTag) -> Option<&'a [u8]> {
        self.entries[tag.index()]
    }

    pub fn iter(&self) -> impl Iterator<Item = (SectionTag, &'a [u8])> + '_ {
        SectionTag::ALL
            .into_iter()
            .filter_map(|tag| self.get(tag).map(|b| (tag, b)))
    }
}

pub(crate) fn supports_stage_side(side: u16) -> bool {
    (16..=128).contains(&side) || side == 256
}

fn validate_binding(binding: Binding) -> Result<(), SectionError> {
    if !supports_stage_side(binding.side) || binding.tick == u64::MAX {
        return Err(SectionError::Bounds);
    }
    Ok(())
}

pub fn encode_sections(
    binding: Binding,
    sections: &[(SectionTag, &[u8])],
) -> Result<Vec<u8>, SectionError> {
    validate_binding(binding)?;
    if sections.len() > SectionTag::ALL.len() {
        return Err(SectionError::Envelope);
    }
    let mut size = HEADER + CRC;
    let mut seen = [false; SectionTag::ALL.len()];
    let mut last = 0;
    for &(tag, payload) in sections {
        if tag as u8 <= last {
            return Err(SectionError::OutOfOrder);
        }
        if !tag.check_payload(binding, payload) {
            return Err(SectionError::SectionSize(tag));
        }
        seen[tag.index()] = true;
        last = tag as u8;
        size = size
            .checked_add(SECTION_HEADER)
            .and_then(|n| n.checked_add(payload.len()))
            .filter(|&n| n <= MAX_ENVELOPE_BYTES)
            .ok_or(SectionError::Envelope)?;
    }
    for tag in SectionTag::REQUIRED {
        if !seen[tag.index()] {
            return Err(SectionError::MissingRequired(tag));
        }
    }

    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&binding.side.to_le_bytes());
    out.extend_from_slice(&binding.seed.to_le_bytes());
    out.extend_from_slice(&binding.tick.to_le_bytes());
    out.extend_from_slice(&(sections.len() as u16).to_le_bytes());
    for &(tag, payload) in sections {
        out.push(tag as u8);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
    }
    out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
    Ok(out)
}

pub fn decode_sections(bytes: &[u8], expected: Binding) -> Result<Sections<'_>, SectionError> {
    validate_binding(expected)?;
    if !(HEADER + CRC..=MAX_ENVELOPE_BYTES).contains(&bytes.len()) || &bytes[..4] != MAGIC {
        return Err(SectionError::Envelope);
    }
    if bytes[4..6] != expected.side.to_le_bytes()
        || bytes[6..14] != expected.seed.to_le_bytes()
        || bytes[14..22] != expected.tick.to_le_bytes()
    {
        return Err(SectionError::Binding);
    }
    let count = usize::from(u16::from_le_bytes([bytes[22], bytes[23]]));
    if count > SectionTag::ALL.len() {
        return Err(SectionError::Envelope);
    }
    let end = bytes.len() - CRC;
    let actual_crc = u32::from_le_bytes(
        bytes[end..]
            .try_into()
            .map_err(|_| SectionError::Envelope)?,
    );
    if actual_crc != crc32_ieee(&bytes[..end]) {
        return Err(SectionError::Checksum);
    }

    let mut entries = [None; SectionTag::ALL.len()];
    let mut start = HEADER;
    let mut last = 0;
    for _ in 0..count {
        let payload_at = start
            .checked_add(SECTION_HEADER)
            .ok_or(SectionError::Envelope)?;
        let header = bytes[..end]
            .get(start..payload_at)
            .ok_or(SectionError::Envelope)?;
        let tag = SectionTag::from_byte(header[0]).ok_or(SectionError::Unknown)?;
        if header[0] <= last {
            return Err(SectionError::OutOfOrder);
        }
        let len = u32::from_le_bytes(header[1..].try_into().map_err(|_| SectionError::Envelope)?)
            as usize;
        if !tag.check_len(expected, len) {
            return Err(SectionError::SectionSize(tag));
        }
        start = payload_at.checked_add(len).ok_or(SectionError::Envelope)?;
        let payload = bytes[..end]
            .get(payload_at..start)
            .ok_or(SectionError::Envelope)?;
        if !tag.check_payload(expected, payload) {
            return Err(SectionError::SectionSize(tag));
        }
        entries[tag.index()] = Some(payload);
        last = header[0];
    }
    if start != end {
        return Err(SectionError::Envelope);
    }
    for tag in SectionTag::REQUIRED {
        if entries[tag.index()].is_none() {
            return Err(SectionError::MissingRequired(tag));
        }
    }
    Ok(Sections {
        binding: expected,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use SectionTag::*;

    const B: Binding = Binding {
        side: 16,
        seed: 4507,
        tick: 17,
    };

    fn fix_crc(bytes: &mut [u8]) {
        let n = bytes.len() - CRC;
        let tag = crc32_ieee(&bytes[..n]);
        bytes[n..].copy_from_slice(&tag.to_le_bytes());
    }

    fn atlas_example(edit_count: u32) -> Vec<u8> {
        let mut atlas = b"ABAP".to_vec();
        atlas.extend_from_slice(&1u16.to_le_bytes());
        atlas.extend_from_slice(&B.side.to_le_bytes());
        atlas.extend_from_slice(&B.seed.to_le_bytes());
        atlas.extend_from_slice(&edit_count.to_le_bytes());
        atlas.extend_from_slice(&1u32.to_le_bytes());
        if edit_count == 1 {
            atlas.extend_from_slice(&[4, 0, 9, 0, 3, 0]);
        }
        atlas.extend_from_slice(&crc32_ieee(&atlas).to_le_bytes());
        atlas
    }

    #[test]
    fn canonical_round_trip_borrows_all_payloads() {
        let ground = vec![0x15; 56 * 256 + 298];
        let biome = [0x20; 1024];
        let atlas = atlas_example(1);
        let sky = [0x41; 52];
        let era = [0; 46];
        let input: [(SectionTag, &[u8]); 5] = [
            (GroundCivicAge, &ground),
            (BiomeSubstrate, &biome),
            (AtlasOverrides, &atlas),
            (Skyfront, &sky),
            (EraHistory, &era),
        ];
        assert_eq!(EraHistory as u8, 15);
        let bytes = encode_sections(B, &input).unwrap();
        let view = decode_sections(&bytes, B).unwrap();
        assert_eq!(view.binding(), B);
        assert!(view.get(Population).is_none());
        assert_eq!(view.iter().collect::<Vec<_>>(), input);
        assert_eq!(
            view.get(GroundCivicAge).unwrap().as_ptr(),
            bytes[HEADER + SECTION_HEADER..].as_ptr()
        );
        assert_eq!(
            bytes,
            encode_sections(B, &view.iter().collect::<Vec<_>>()).unwrap()
        );
    }

    #[test]
    fn rejects_unknown_duplicate_trailing_bad_lengths_and_unbound() {
        let ground = vec![0x15; 56 * 256 + 298];
        let biome = [0x20; 1024];
        let atlas = atlas_example(0);
        let input: [(SectionTag, &[u8]); 3] = [
            (GroundCivicAge, &ground),
            (BiomeSubstrate, &biome),
            (AtlasOverrides, &atlas),
        ];
        let bytes = encode_sections(B, &input).unwrap();
        let err = |bytes: &[u8], e| assert_eq!(decode_sections(bytes, B).unwrap_err(), e);
        assert_eq!(
            decode_sections(&bytes, Binding { seed: 2, ..B }).unwrap_err(),
            SectionError::Binding
        );
        assert_eq!(
            encode_sections(B, &[input[0], input[2]]).unwrap_err(),
            SectionError::MissingRequired(BiomeSubstrate)
        );
        assert_eq!(
            encode_sections(B, &[input[0], input[1], (AtlasOverrides, &[1, 0, 0, 0])]).unwrap_err(),
            SectionError::SectionSize(AtlasOverrides)
        );
        let invalid_count = atlas_example(2);
        assert_eq!(
            encode_sections(B, &[input[0], input[1], (AtlasOverrides, &invalid_count)])
                .unwrap_err(),
            SectionError::SectionSize(AtlasOverrides)
        );
        assert_eq!(
            encode_sections(B, &[input[0], input[1], input[2], (EraHistory, &[0; 37])])
                .unwrap_err(),
            SectionError::SectionSize(EraHistory)
        );
        let mut mutated = bytes.clone();
        mutated[HEADER] = 250;
        err(&mutated, SectionError::Checksum);
        fix_crc(&mut mutated);
        err(&mutated, SectionError::Unknown);
        let last_tag = HEADER + SECTION_HEADER + ground.len() + SECTION_HEADER + biome.len();
        let mut mutated = bytes.clone();
        mutated[last_tag] = BiomeSubstrate as u8;
        fix_crc(&mut mutated);
        err(&mutated, SectionError::OutOfOrder);
        let mut mutated = bytes.clone();
        mutated[last_tag + 1..last_tag + 5].copy_from_slice(&u32::MAX.to_le_bytes());
        fix_crc(&mut mutated);
        err(&mutated, SectionError::SectionSize(AtlasOverrides));
        let mut mutated = bytes.clone();
        mutated.insert(mutated.len() - CRC, 0);
        fix_crc(&mut mutated);
        err(&mutated, SectionError::Envelope);
        let mut mutated = bytes.clone();
        mutated[22] = 0;
        mutated.truncate(HEADER + CRC);
        fix_crc(&mut mutated);
        err(&mutated, SectionError::MissingRequired(GroundCivicAge));
    }
}
