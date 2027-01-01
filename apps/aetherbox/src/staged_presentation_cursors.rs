//! Opaque staged sound cursor and extinction observation ring. No synthesis,
//! install, playback, or callbacks occur during capture or decode.
use crate::{
    bestiary::Kind,
    exotics::Recipe,
    soundscape::{EventKind, SoundEvent, MAX_EVENTS},
    World,
};
use eidolith::nexus::crc32_ieee;

pub const MAX_EXTINCTIONS: usize = 24;
const HEADER: usize = 24;
const SOUND: usize = 28;
const EXTINCTION: usize = 9;
const CRC: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_EVENTS * SOUND + MAX_EXTINCTIONS * EXTINCTION + CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorError {
    Envelope,
    Checksum,
    Authority,
    Sound,
    Extinction,
}
impl std::fmt::Display for CursorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "presentation cursors: {self:?}")
    }
}
impl std::error::Error for CursorError {}

#[derive(Clone, Debug)]
pub struct PresentationCursors {
    tick: u64,
    side: u16,
    next_sound_id: u64,
    sounds: Vec<SoundEvent>,
    extinctions: Vec<(u64, Kind)>,
}

impl PresentationCursors {
    pub fn capture(w: &World) -> Result<Self, CursorError> {
        if w.sounds.len() > MAX_EVENTS || w.extinctions.len() > MAX_EXTINCTIONS {
            return Err(CursorError::Envelope);
        }
        let out = Self {
            tick: w.tick(),
            side: w.side(),
            next_sound_id: w.next_sound_id,
            sounds: w.sounds.iter().copied().collect(),
            extinctions: w.extinctions.iter().copied().collect(),
        };
        out.validate()?;
        Ok(out)
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn side(&self) -> u16 {
        self.side
    }
    pub fn next_sound_id(&self) -> u64 {
        self.next_sound_id
    }
    pub fn sound_events(&self) -> &[SoundEvent] {
        &self.sounds
    }
    pub fn extinctions(&self) -> &[(u64, Kind)] {
        &self.extinctions
    }

    fn validate(&self) -> Result<(), CursorError> {
        if !crate::checkpoint_sections::supports_stage_side(self.side) {
            return Err(CursorError::Authority);
        }
        if self.next_sound_id == 0
            || self.sounds.len() > MAX_EVENTS
            || self.extinctions.len() > MAX_EXTINCTIONS
        {
            return Err(CursorError::Envelope);
        }
        let first = self
            .next_sound_id
            .checked_sub(self.sounds.len() as u64)
            .ok_or(CursorError::Sound)?;
        if first == 0 {
            return Err(CursorError::Sound);
        }
        for (i, e) in self.sounds.iter().enumerate() {
            // World always starts queued offsets at zero; render/synthesis
            // may reschedule only after they are removed from this queue.
            if e.id != first + i as u64 || e.at_ms != 0 || !valid_pan(e.pan, self.side) {
                return Err(CursorError::Sound);
            }
            if let EventKind::Creature {
                species,
                individual,
            } = e.kind
            {
                if !valid_species(species) || individual == 0 {
                    return Err(CursorError::Sound);
                }
            }
        }
        let mut prior = (0, 0);
        for &(tick, kind) in &self.extinctions {
            let key = (tick, kind as u8);
            if tick == 0 || tick > self.tick || key <= prior {
                return Err(CursorError::Extinction);
            }
            prior = key;
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            HEADER + self.sounds.len() * SOUND + self.extinctions.len() * EXTINCTION + CRC,
        );
        out.extend_from_slice(b"PSC1");
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.next_sound_id.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.push(self.sounds.len() as u8);
        out.push(self.extinctions.len() as u8);
        for e in &self.sounds {
            let (tag, species, individual) = sound_wire(e.kind);
            out.extend_from_slice(&e.id.to_le_bytes());
            out.extend_from_slice(&e.pan.to_bits().to_le_bytes());
            out.extend_from_slice(&species.to_le_bytes());
            out.extend_from_slice(&individual.to_le_bytes());
            out.extend_from_slice(&[tag, 0, 0, 0]);
        }
        for &(tick, kind) in &self.extinctions {
            out.extend_from_slice(&tick.to_le_bytes());
            out.push(kind as u8);
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(
        bytes: &[u8],
        expected_tick: u64,
        expected_side: u16,
    ) -> Result<Self, CursorError> {
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != b"PSC1" {
            return Err(CursorError::Envelope);
        }
        let end = bytes.len() - CRC;
        let n = usize::from(bytes[22]);
        let m = usize::from(bytes[23]);
        if n > MAX_EVENTS || m > MAX_EXTINCTIONS || HEADER + n * SOUND + m * EXTINCTION != end {
            return Err(CursorError::Envelope);
        }
        if word32(bytes, end) != crc32_ieee(&bytes[..end]) {
            return Err(CursorError::Checksum);
        }
        let tick = word64(bytes, 4);
        let next_sound_id = word64(bytes, 12);
        let side = u16::from_le_bytes([bytes[20], bytes[21]]);
        if (tick, side) != (expected_tick, expected_side) {
            return Err(CursorError::Authority);
        }
        let mut out = Self {
            tick,
            side,
            next_sound_id,
            sounds: Vec::with_capacity(n),
            extinctions: Vec::with_capacity(m),
        };
        let split = HEADER + n * SOUND;
        for row in bytes[HEADER..split].chunks_exact(SOUND) {
            if row[25..] != [0; 3] {
                return Err(CursorError::Sound);
            }
            let species = word32(row, 12);
            let individual = word64(row, 16);
            if row[24] != 9 && (species != 0 || individual != 0) {
                return Err(CursorError::Sound);
            }
            let kind = match row[24] {
                0 => EventKind::Terrain,
                1 => EventKind::Water,
                2 => EventKind::Ignite,
                3 => EventKind::Eruption,
                4 => EventKind::Bloom,
                5 => EventKind::Blight,
                6 => EventKind::FoundSettlement,
                7 => EventKind::Trade,
                8 => EventKind::Conflict,
                9 => EventKind::Creature {
                    species,
                    individual,
                },
                10 => EventKind::SiltSettled,
                11 => EventKind::SiegeLaunched,
                12 => EventKind::MagmaOpened,
                13 => EventKind::FlintBurst,
                14 => EventKind::CinderBurst,
                _ => return Err(CursorError::Sound),
            };
            out.sounds.push(SoundEvent {
                id: word64(row, 0),
                pan: f32::from_bits(word32(row, 8)),
                kind,
                at_ms: 0,
            });
        }
        for row in bytes[split..end].chunks_exact(EXTINCTION) {
            out.extinctions.push((
                word64(row, 0),
                Kind::from_byte(row[8]).ok_or(CursorError::Extinction)?,
            ));
        }
        out.validate()?;
        Ok(out)
    }
}

fn sound_wire(kind: EventKind) -> (u8, u32, u64) {
    let tag = match kind {
        EventKind::Terrain => 0,
        EventKind::Water => 1,
        EventKind::Ignite => 2,
        EventKind::Eruption => 3,
        EventKind::Bloom => 4,
        EventKind::Blight => 5,
        EventKind::FoundSettlement => 6,
        EventKind::Trade => 7,
        EventKind::Conflict => 8,
        EventKind::SiltSettled => 10,
        EventKind::SiegeLaunched => 11,
        EventKind::MagmaOpened => 12,
        EventKind::FlintBurst => 13,
        EventKind::CinderBurst => 14,
        EventKind::Creature {
            species,
            individual,
        } => return (9, species, individual),
    };
    (tag, 0, 0)
}
fn valid_species(species: u32) -> bool {
    u8::try_from(species)
        .ok()
        .and_then(Kind::from_byte)
        .is_some()
        || species
            .checked_sub(32)
            .and_then(|n| u8::try_from(n).ok())
            .and_then(Recipe::from_byte)
            .is_some()
}
fn valid_pan(pan: f32, side: u16) -> bool {
    pan.is_finite()
        && (0..side).any(|x| {
            let authoritative = (f32::from(x) + 0.5) / f32::from(side) * 2.0 - 1.0;
            pan.to_bits() == authoritative.to_bits()
        })
}
fn word32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn word64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Preset, Tool};
    fn repair(bytes: &mut [u8]) {
        let end = bytes.len() - CRC;
        let crc = crc32_ieee(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&crc);
    }
    #[test]
    fn captures_actual_queue_cap_without_consuming_sounds_and_preserves_cursor_after_drain() {
        let mut w = World::new(83, Preset::Ring, 16).unwrap();
        for i in 0..29 {
            w.apply(Input {
                tick: 0,
                x: i % 16,
                y: i / 16,
                tool: Tool::Rain,
            })
            .unwrap();
        }
        let prior = w.next_sound_id;
        let captured = PresentationCursors::capture(&w).unwrap();
        assert_eq!(captured.sound_events().len(), MAX_EVENTS);
        assert_eq!(captured.next_sound_id(), 30);
        assert_eq!(captured.sound_events()[0].id, 6);
        let bytes = captured.encode();
        let decoded = PresentationCursors::decode(&bytes, 0, 16).unwrap();
        assert_eq!(decoded.encode(), bytes);
        assert_eq!(w.take_sound_events().len(), MAX_EVENTS);
        assert_eq!(w.next_sound_id, prior);
        let empty = PresentationCursors::capture(&w).unwrap();
        assert!(empty.sound_events().is_empty());
        assert_eq!(empty.next_sound_id(), prior);
        assert_eq!(
            PresentationCursors::decode(&empty.encode(), 0, 16)
                .unwrap()
                .encode(),
            empty.encode()
        );
    }

    #[test]
    fn siege_sound_has_distinct_strict_presentation_wire_tag() {
        let mut w = World::new(83, Preset::Ring, 16).unwrap();
        // Codec fixture only. Actual cue admission is proven by the paid
        // Three Hearths sortie through the journal.
        w.note_sound(5, EventKind::SiegeLaunched);
        let captured = PresentationCursors::capture(&w).unwrap();
        let data = captured.encode();
        assert_eq!(data[HEADER + 24], 11);
        let cold = PresentationCursors::decode(&data, 0, 16).unwrap();
        assert_eq!(cold.sounds[0].kind, EventKind::SiegeLaunched);
        assert_eq!(cold.encode(), data);

        let mut invalid = data;
        invalid[HEADER + 12] = 1;
        repair(&mut invalid);
        assert!(matches!(
            PresentationCursors::decode(&invalid, 0, 16),
            Err(CursorError::Sound)
        ));
    }

    #[test]
    fn malformed_pan_duplicate_ids_future_receipts_and_kind_payloads_fail() {
        let mut w = World::new(83, Preset::Ring, 16).unwrap();
        w.advance().unwrap();
        w.note_sound(0, EventKind::Water);
        w.note_sound(
            10,
            EventKind::Creature {
                species: Kind::AbyssShoal as u32,
                individual: 42,
            },
        );
        // Structural same-tick fixture, not evidence of creature extinction.
        w.extinctions
            .extend([(1, Kind::VerdantStag), (1, Kind::LanternMycelith)]);
        let data = PresentationCursors::capture(&w).unwrap().encode();
        let cold = PresentationCursors::decode(&data, 1, 16).unwrap();
        assert_eq!(
            cold.extinctions(),
            &[(1, Kind::VerdantStag), (1, Kind::LanternMycelith)]
        );
        assert_eq!(cold.encode(), data);
        assert!(matches!(
            PresentationCursors::decode(&data, 1, 32),
            Err(CursorError::Authority)
        ));
        let mut bad = data.clone();
        bad[HEADER + 8..HEADER + 12].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert!(matches!(
            PresentationCursors::decode(&bad, 1, 16),
            Err(CursorError::Checksum)
        ));
        repair(&mut bad);
        assert!(matches!(
            PresentationCursors::decode(&bad, 1, 16),
            Err(CursorError::Sound)
        ));
        for (off, v, error) in [
            (HEADER + SOUND, 1, CursorError::Sound),
            (HEADER + SOUND + 12, 255, CursorError::Sound),
            (HEADER + 2 * SOUND, 2, CursorError::Extinction),
            (
                HEADER + 2 * SOUND + EXTINCTION + 8,
                0,
                CursorError::Extinction,
            ),
        ] {
            let mut bad = data.clone();
            bad[off] = v;
            repair(&mut bad);
            assert!(matches!(PresentationCursors::decode(&bad,1,16),Err(e) if e==error));
        }
    }
}
