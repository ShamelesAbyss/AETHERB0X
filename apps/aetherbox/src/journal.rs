//! ABJ1 bounded replay saves. Serialization contains world-space accepted
//! commands, not view state, engine pointers, queued audio or widget actions.
use crate::{
    bestiary::{BestiaryError, Kind},
    civilizations::Culture,
    powers::{self, Age, BrushShape, Direction, Intensity, Power, PowerInput, PowerReceipt},
    Input, Preset, Tool, World, WorldError,
};
use eidolith::{entropy::EntropyMaterial, nexus::crc32_ieee};

pub const MAX_COMMANDS: usize = 8192;
pub const MAX_TICK: u64 = 65_536;
pub const MAX_CELL_STEPS: u64 = 67_108_864;
const HEADER: usize = 28;
const RECORD: usize = 32;
const CHECKSUM: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_COMMANDS * RECORD + CHECKSUM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brush {
    pub shape: BrushShape,
    pub radius: u8,
    pub intensity: Intensity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Populate {
        requested: u16,
    },
    PopulationLod {
        rx: u8,
        ry: u8,
        lod: crate::population::Lod,
    },
    Relocate {
        id: u64,
        x: u16,
        y: u16,
    },
    Uplift {
        id: u64,
        x: u16,
        y: u16,
    },
    DriveCalamity {
        id: u32,
        dx: i8,
        dy: i8,
    },
    ReleaseCalamity {
        id: u32,
    },
    Summon {
        kind: crate::calamities::CalamityKind,
        x: u16,
        y: u16,
    },
    Ward {
        id: u32,
        x: u16,
        y: u16,
    },
    Affliction {
        id: u64,
        effect: crate::bestiary::AfflictionEffect,
    },
    Terrain {
        x: u16,
        y: u16,
        tool: Tool,
    },
    Found {
        x: u16,
        y: u16,
        culture: Culture,
    },
    Spawn {
        x: u16,
        y: u16,
        kind: Kind,
    },
    Breed {
        x: u16,
        y: u16,
        parent_a: u64,
        parent_b: u64,
    },
    Age(Age),
    Power {
        x: u16,
        y: u16,
        power: Power,
        direction: Direction,
        brush: Option<Brush>,
    },
    /// Live organism phenotype edit: 0 Body, 1 Glow, 2 Sheen.
    Trait {
        id: u64,
        slot: u8,
        value_permille: u16,
    },
    Voyage {
        origin: u32,
        destination: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receipt {
    Populated(u16),
    LodSet,
    Relocated,
    Chartered(u32),
    Driven,
    Released,
    Summoned(u32),
    Warded(u16),
    Affliction,
    Terrain,
    Found(u32),
    Spawn(u64),
    Breed(u64),
    Age(bool),
    Power(PowerReceipt),
    Trait,
    Voyage,
}

#[derive(Debug)]
pub enum JournalError {
    Envelope,
    Checksum,
    Limit,
    WorldMismatch,
    CommandRejected,
    InvalidRecord,
    World(WorldError),
    Bestiary(BestiaryError),
}

impl std::fmt::Display for JournalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AETHERB0X journal: {self:?}")
    }
}
impl std::error::Error for JournalError {}
impl From<WorldError> for JournalError {
    fn from(value: WorldError) -> Self {
        Self::World(value)
    }
}
impl From<BestiaryError> for JournalError {
    fn from(value: BestiaryError) -> Self {
        Self::Bestiary(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    tick: u64,
    command: Command,
}

#[derive(Debug)]
pub struct Journal {
    seed: u64,
    preset: Preset,
    side: u16,
    tick: u64,
    entries: Vec<Entry>,
}

impl Journal {
    pub fn new(seed: u64, preset: Preset, side: u16) -> Result<Self, JournalError> {
        check_budget(side, 0)?;
        Ok(Self {
            seed,
            preset,
            side,
            tick: 0,
            entries: Vec::new(),
        })
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    fn same_session(&self, world: &World) -> Result<(), JournalError> {
        if (world.seed(), world.preset, world.side(), world.tick())
            != (self.seed, self.preset, self.side, self.tick)
        {
            return Err(JournalError::WorldMismatch);
        }
        Ok(())
    }

    /// Validate recording capacity before applying the authoritative command.
    /// Failed commands are never appended. Run all session mutations through
    /// this API so the journal retains the full history.
    pub fn commit(&mut self, world: &mut World, command: Command) -> Result<Receipt, JournalError> {
        self.same_session(world)?;
        if self.entries.len() == MAX_COMMANDS {
            return Err(JournalError::Limit);
        }
        let e = Entry {
            tick: self.tick,
            command,
        };
        check_command(command, self.side)?;
        self.entries
            .try_reserve(1)
            .map_err(|_| JournalError::Limit)?;
        let result = apply(world, e)?;
        self.entries.push(e);
        Ok(result)
    }

    pub fn advance(&mut self, world: &mut World) -> Result<(), JournalError> {
        self.same_session(world)?;
        check_budget(
            self.side,
            self.tick.checked_add(1).ok_or(JournalError::Limit)?,
        )?;
        world.advance()?;
        self.tick += 1;
        debug_assert_eq!(world.tick(), self.tick);
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.entries.len() * RECORD + CHECKSUM);
        out.extend_from_slice(b"ABJ1");
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.push(encode_enum(&PRESETS, self.preset));
        out.push(0);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for &e in &self.entries {
            out.extend_from_slice(&encode_entry(e));
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    /// Parse first, then replay to a fresh World. An invalid/unsatisfiable
    /// input cannot alter the caller's current World or disk copy.
    pub fn reopen(bytes: &[u8]) -> Result<(Self, World), JournalError> {
        let journal = Self::decode(bytes)?;
        let mut world = World::new(journal.seed, journal.preset, journal.side)?;
        for &e in &journal.entries {
            while world.tick() < e.tick {
                world.advance()?;
            }
            apply(&mut world, e)?;
        }
        while world.tick() < journal.tick {
            world.advance()?;
        }
        world.take_sound_events();
        Ok((journal, world))
    }

    fn decode(bytes: &[u8]) -> Result<Self, JournalError> {
        if !(HEADER + CHECKSUM..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"ABJ1"
            || bytes[15] != 0
        {
            return Err(JournalError::Envelope);
        }
        let end = bytes.len() - CHECKSUM;
        if crc32_ieee(&bytes[..end]) != u32_at(bytes, end) {
            return Err(JournalError::Checksum);
        }
        let seed = u64_at(bytes, 4);
        let side = u16_at(bytes, 12);
        let preset = decode_enum(&PRESETS, bytes[14])?;
        let tick = u64_at(bytes, 16);
        let count = u32_at(bytes, 24) as usize;
        check_budget(side, tick)?;
        if count > MAX_COMMANDS {
            return Err(JournalError::Limit);
        }
        if end != HEADER + count * RECORD {
            return Err(JournalError::Envelope);
        }
        let mut entries = Vec::with_capacity(count);
        let mut prev_tick = 0;
        for chunk in bytes[HEADER..end].chunks_exact(RECORD) {
            let e = decode_entry(chunk)?;
            if e.tick < prev_tick || e.tick > tick {
                return Err(JournalError::InvalidRecord);
            }
            prev_tick = e.tick;
            check_command(e.command, side)?;
            entries.push(e);
        }
        Ok(Self {
            seed,
            preset,
            side,
            tick,
            entries,
        })
    }
}

fn check_budget(side: u16, tick: u64) -> Result<(), JournalError> {
    if !(16..=128).contains(&side)
        || tick > MAX_TICK
        || tick.saturating_mul(u64::from(side).pow(2)) > MAX_CELL_STEPS
    {
        return Err(JournalError::Limit);
    }
    Ok(())
}

fn check_command(c: Command, side: u16) -> Result<(), JournalError> {
    let (x, y) = match c {
        Command::Populate { requested } => {
            return if (1..=crate::population::MAX_POPULATION).contains(&usize::from(requested)) {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::PopulationLod { rx, ry, .. } => {
            let width = (side + 15) / 16;
            return if u16::from(rx) < width && u16::from(ry) < width {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Relocate { id, x, y } | Command::Uplift { id, x, y } => {
            if id == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::DriveCalamity { id, dx, dy } => {
            return if id > 0 && (-1..=1).contains(&dx) && (-1..=1).contains(&dy) {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::ReleaseCalamity { id } => {
            return if id > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Summon { x, y, .. } => (x, y),
        Command::Ward { id, x, y } => {
            if id == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Affliction { id, .. } => {
            return if id > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Age(_) => return Ok(()),
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            return if id > 0 && slot <= 2 && value_permille <= 1000 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Voyage {
            origin,
            destination,
        } => {
            return if origin > 0 && destination > 0 && origin != destination {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Terrain { x, y, tool } => {
            if let Tool::Paint(m) = tool {
                if !PAINT.contains(&m) {
                    return Err(JournalError::InvalidRecord);
                }
            }
            (x, y)
        }
        Command::Found { x, y, .. } | Command::Spawn { x, y, .. } => (x, y),
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => {
            if parent_a == parent_b {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Power { x, y, brush, .. } => {
            if brush.is_some_and(|b| b.radius > 6) {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
    };
    if x >= side || y >= side {
        return Err(JournalError::InvalidRecord);
    }
    Ok(())
}

fn apply(w: &mut World, e: Entry) -> Result<Receipt, JournalError> {
    let tick = e.tick;
    Ok(match e.command {
        Command::Populate { requested } => Receipt::Populated(w.populate(requested)?),
        Command::PopulationLod { rx, ry, lod } => {
            w.set_population_lod(rx, ry, lod)?;
            Receipt::LodSet
        }
        Command::Relocate { id, x, y } => {
            w.relocate(id, x, y)?;
            Receipt::Relocated
        }
        Command::Uplift { id, x, y } => Receipt::Chartered(w.uplift(id, x, y)?),
        Command::DriveCalamity { id, dx, dy } => {
            w.drive_calamity(id, dx, dy)?;
            Receipt::Driven
        }
        Command::ReleaseCalamity { id } => {
            w.release_calamity(id)?;
            Receipt::Released
        }
        Command::Summon { kind, x, y } => Receipt::Summoned(w.summon(kind, x, y)?),
        Command::Ward { id, x, y } => Receipt::Warded(w.ward(id, x, y)?),
        Command::Affliction { id, effect } => {
            w.cast_affliction(id, effect)?;
            Receipt::Affliction
        }
        Command::Terrain { x, y, tool } => {
            w.apply(Input { tick, x, y, tool })?;
            Receipt::Terrain
        }
        Command::Found { x, y, culture } => Receipt::Found(
            w.found(culture, x, y)
                .ok_or(JournalError::CommandRejected)?,
        ),
        Command::Spawn { x, y, kind } => Receipt::Spawn(w.spawn(kind, x, y)?),
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => Receipt::Breed(w.breed(parent_a, parent_b, x, y)?),
        Command::Age(age) => Receipt::Age(w.set_age(tick, age)?),
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            w.edit_trait(id, slot, value_permille)?;
            Receipt::Trait
        }
        Command::Voyage {
            origin,
            destination,
        } => {
            w.launch_voyage(origin, destination)?;
            Receipt::Voyage
        }
        Command::Power {
            x,
            y,
            power,
            direction,
            brush,
        } => {
            let input = PowerInput {
                tick,
                x,
                y,
                power,
                direction,
            };
            Receipt::Power(if let Some(b) = brush {
                powers::apply_shaped(w, input, b.shape, b.radius, b.intensity)?
            } else {
                powers::apply(w, input)?
            })
        }
    })
}

// The arrays below are ABJ1 wire definitions, not engine discriminants.
const PRESETS: [Preset; 6] = [
    Preset::Continents,
    Preset::Archipelago,
    Preset::Ring,
    Preset::BoxWorld,
    Preset::Wasteland,
    Preset::Custom,
];
const TOOLS: [Tool; 8] = [
    Tool::Raise,
    Tool::Lower,
    Tool::Rain,
    Tool::Quench,
    Tool::Ignite,
    Tool::Lava,
    Tool::Bloom,
    Tool::Blight,
];
const PAINT: [EntropyMaterial; 4] = [
    EntropyMaterial::Soil,
    EntropyMaterial::Stone,
    EntropyMaterial::Timber,
    EntropyMaterial::Sand,
];
const CULTURES: [Culture; 4] = [
    Culture::Dawnfolk,
    Culture::Stonekin,
    Culture::Verdant,
    Culture::Emberborn,
];
const KINDS: [Kind; 6] = [
    Kind::VerdantStag,
    Kind::LanternMycelith,
    Kind::AbyssShoal,
    Kind::CrystalGrazer,
    Kind::AetherDrift,
    Kind::GloomStalker,
];
const AGES: [Age; 10] = Age::ALL;
const CALAMITIES: [crate::calamities::CalamityKind; 2] = [
    crate::calamities::CalamityKind::Cindercoil,
    crate::calamities::CalamityKind::Flintskitter,
];
const POWERS: [Power; 14] = [
    Power::RaiseBench,
    Power::LowerBasin,
    Power::RainHalo,
    Power::QuenchHalo,
    Power::SeedBlessing,
    Power::StoneShelter,
    Power::GuidingStream,
    Power::Faultwake,
    Power::StormArc,
    Power::Starfall,
    Power::RimeVeil,
    Power::Dryspell,
    Power::Mendstone,
    Power::Thawtouch,
];
const DIRECTIONS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const SHAPES: [BrushShape; 4] = [
    BrushShape::Point,
    BrushShape::Disk,
    BrushShape::Ring,
    BrushShape::Scatter,
];
const INTENSITIES: [Intensity; 3] = [Intensity::Gentle, Intensity::Steady, Intensity::Grand];

fn encode_enum<T: PartialEq>(table: &[T], value: T) -> u8 {
    table
        .iter()
        .position(|v| *v == value)
        .expect("known ABJ1 value") as u8
}
fn decode_enum<T: Copy>(table: &[T], code: u8) -> Result<T, JournalError> {
    table
        .get(usize::from(code))
        .copied()
        .ok_or(JournalError::InvalidRecord)
}

fn encode_entry(e: Entry) -> [u8; RECORD] {
    let mut out = [0u8; RECORD];
    out[..8].copy_from_slice(&e.tick.to_le_bytes());
    let (kind, x, y) = match e.command {
        Command::Populate { requested } => {
            out[16..18].copy_from_slice(&requested.to_le_bytes());
            (15, 0, 0)
        }
        Command::PopulationLod { rx, ry, lod } => {
            out[13] = rx;
            out[14] = ry;
            out[15] = lod as u8;
            (16, 0, 0)
        }
        Command::Relocate { id, x, y } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (13, x, y)
        }
        Command::Uplift { id, x, y } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (14, x, y)
        }
        Command::DriveCalamity { id, dx, dy } => {
            out[13] = dx as u8;
            out[14] = dy as u8;
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (11, 0, 0)
        }
        Command::ReleaseCalamity { id } => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (12, 0, 0)
        }
        Command::Terrain { x, y, tool } => {
            match tool {
                Tool::Paint(mat) => {
                    out[13] = 8;
                    out[14] = encode_enum(&PAINT, mat);
                }
                _ => {
                    out[13] = encode_enum(&TOOLS, tool);
                }
            }
            (0, x, y)
        }
        Command::Found { x, y, culture } => {
            out[13] = encode_enum(&CULTURES, culture);
            (1, x, y)
        }
        Command::Spawn { x, y, kind } => {
            out[13] = encode_enum(&KINDS, kind);
            (2, x, y)
        }
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => {
            out[16..24].copy_from_slice(&parent_a.to_le_bytes());
            out[24..32].copy_from_slice(&parent_b.to_le_bytes());
            (3, x, y)
        }
        Command::Age(age) => {
            out[13] = encode_enum(&AGES, age);
            (4, 0, 0)
        }
        Command::Power {
            x,
            y,
            power,
            direction,
            brush,
        } => {
            out[13] = encode_enum(&POWERS, power);
            out[14] = encode_enum(&DIRECTIONS, direction);
            if let Some(b) = brush {
                out[15] = 1 + encode_enum(&SHAPES, b.shape);
                out[16] = b.radius;
                out[17] = encode_enum(&INTENSITIES, b.intensity);
            }
            (5, x, y)
        }
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            out[13] = slot;
            out[14..16].copy_from_slice(&value_permille.to_le_bytes());
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (6, 0, 0)
        }
        Command::Voyage {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (7, 0, 0)
        }
        Command::Summon { kind, x, y } => {
            out[13] = encode_enum(&CALAMITIES, kind);
            (8, x, y)
        }
        Command::Ward { id, x, y } => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (9, x, y)
        }
        Command::Affliction { id, effect } => {
            out[13] = effect as u8;
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (10, 0, 0)
        }
    };
    out[8] = kind;
    out[9..11].copy_from_slice(&x.to_le_bytes());
    out[11..13].copy_from_slice(&y.to_le_bytes());
    out
}

fn decode_entry(bytes: &[u8]) -> Result<Entry, JournalError> {
    let (x, y) = (u16_at(bytes, 9), u16_at(bytes, 11));
    let command = match bytes[8] {
        0 => Command::Terrain {
            x,
            y,
            tool: if bytes[13] == 8 {
                Tool::Paint(decode_enum(&PAINT, bytes[14])?)
            } else {
                decode_enum(&TOOLS, bytes[13])?
            },
        },
        1 => Command::Found {
            x,
            y,
            culture: decode_enum(&CULTURES, bytes[13])?,
        },
        2 => Command::Spawn {
            x,
            y,
            kind: decode_enum(&KINDS, bytes[13])?,
        },
        3 => Command::Breed {
            x,
            y,
            parent_a: u64_at(bytes, 16),
            parent_b: u64_at(bytes, 24),
        },
        4 => Command::Age(decode_enum(&AGES, bytes[13])?),
        5 => Command::Power {
            x,
            y,
            power: decode_enum(&POWERS, bytes[13])?,
            direction: decode_enum(&DIRECTIONS, bytes[14])?,
            brush: if bytes[15] == 0 {
                None
            } else {
                Some(Brush {
                    shape: decode_enum(&SHAPES, bytes[15] - 1)?,
                    radius: bytes[16],
                    intensity: decode_enum(&INTENSITIES, bytes[17])?,
                })
            },
        },
        6 => Command::Trait {
            id: u64_at(bytes, 16),
            slot: bytes[13],
            value_permille: u16_at(bytes, 14),
        },
        7 => Command::Voyage {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        8 => Command::Summon {
            kind: decode_enum(&CALAMITIES, bytes[13])?,
            x,
            y,
        },
        9 => Command::Ward {
            id: u32_at(bytes, 16),
            x,
            y,
        },
        10 => Command::Affliction {
            id: u64_at(bytes, 16),
            effect: crate::bestiary::AfflictionEffect::from_byte(bytes[13])
                .ok_or(JournalError::InvalidRecord)?,
        },
        11 => Command::DriveCalamity {
            id: u32_at(bytes, 16),
            dx: bytes[13] as i8,
            dy: bytes[14] as i8,
        },
        12 => Command::ReleaseCalamity {
            id: u32_at(bytes, 16),
        },
        13 => Command::Relocate {
            id: u64_at(bytes, 16),
            x,
            y,
        },
        14 => Command::Uplift {
            id: u64_at(bytes, 16),
            x,
            y,
        },
        15 => Command::Populate {
            requested: u16_at(bytes, 16),
        },
        16 => Command::PopulationLod {
            rx: bytes[13],
            ry: bytes[14],
            lod: match bytes[15] {
                0 => crate::population::Lod::Dormant,
                1 => crate::population::Lod::Broad,
                2 => crate::population::Lod::Local,
                3 => crate::population::Lod::Detail,
                _ => return Err(JournalError::InvalidRecord),
            },
        },
        _ => return Err(JournalError::InvalidRecord),
    };
    let e = Entry {
        tick: u64_at(bytes, 0),
        command,
    };
    if encode_entry(e) != bytes {
        return Err(JournalError::InvalidRecord);
    }
    Ok(e)
}
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().expect("bounded input"))
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("bounded input"))
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().expect("bounded input"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repair_crc(b: &mut [u8]) {
        let end = b.len() - 4;
        let crc = crc32_ieee(&b[..end]);
        b[end..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn mixed_accepted_history_reopens_and_advances_exactly() {
        let (seed, preset, side) = (9181, Preset::Continents, 32);
        let mut j = Journal::new(seed, preset, side).unwrap();
        let mut w = World::new(seed, preset, side).unwrap();
        let (x, y) = (1..side - 1)
            .flat_map(|y| (1..side - 1).map(move |x| (x, y)))
            .find(|&(x, y)| {
                if x / 16 != (x + 1) / 16 || y / 16 != (y + 1) / 16 {
                    return false;
                }
                [(x, y), (x + 1, y), (x, y + 1)].into_iter().all(|(x, y)| {
                    let c = w.cell(x, y).unwrap();
                    Kind::AetherDrift.suitable(c) && c.water_mu <= 32
                })
            })
            .unwrap();
        let a = match j
            .commit(
                &mut w,
                Command::Spawn {
                    x,
                    y,
                    kind: Kind::AetherDrift,
                },
            )
            .unwrap()
        {
            Receipt::Spawn(id) => id,
            _ => panic!("unexpected receipt"),
        };
        let b = match j
            .commit(
                &mut w,
                Command::Spawn {
                    x: x + 1,
                    y,
                    kind: Kind::AetherDrift,
                },
            )
            .unwrap()
        {
            Receipt::Spawn(id) => id,
            _ => panic!("unexpected receipt"),
        };
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Breed {
                    x,
                    y: y + 1,
                    parent_a: a,
                    parent_b: b
                }
            )
            .unwrap(),
            Receipt::Breed(_)
        ));
        assert_eq!(
            j.commit(
                &mut w,
                Command::Trait {
                    id: a,
                    slot: 1,
                    value_permille: 845,
                }
            )
            .unwrap(),
            Receipt::Trait
        );
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
            Receipt::Found(_)
        ));
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Paint(EntropyMaterial::Timber),
            },
        )
        .unwrap();
        for _ in 0..3 {
            j.advance(&mut w).unwrap();
        }
        assert_eq!(
            j.commit(&mut w, Command::Age(Age::Veilrain)).unwrap(),
            Receipt::Age(true)
        );
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Power {
                    x,
                    y,
                    power: Power::Dryspell,
                    direction: Direction::East,
                    brush: Some(Brush {
                        shape: BrushShape::Scatter,
                        radius: 3,
                        intensity: Intensity::Grand
                    })
                }
            )
            .unwrap(),
            Receipt::Power(_)
        ));
        j.commit(
            &mut w,
            Command::Power {
                x,
                y,
                power: Power::RaiseBench,
                direction: Direction::North,
                brush: None,
            },
        )
        .unwrap();
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Rain,
            },
        )
        .unwrap();
        for _ in 0..4 {
            j.advance(&mut w).unwrap();
        }
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Lower,
            },
        )
        .unwrap();
        let before_rejected = j.encode();
        assert!(j
            .commit(
                &mut w,
                Command::Voyage {
                    origin: 1,
                    destination: 2
                }
            )
            .is_err());
        assert_eq!(j.encode(), before_rejected);
        let before = j.encode();
        let (mut resumed_j, mut resumed) = Journal::reopen(&before).unwrap();
        assert_eq!(before, resumed_j.encode());
        assert!(resumed.take_sound_events().is_empty());
        assert_eq!(
            w.canonical_bytes().unwrap(),
            resumed.canonical_bytes().unwrap()
        );
        j.advance(&mut w).unwrap();
        resumed_j.advance(&mut resumed).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            resumed.canonical_bytes().unwrap()
        );
        assert_eq!(j.encode(), resumed_j.encode());
    }

    #[test]
    fn malformed_history_is_rejected_before_install() {
        let mut j = Journal::new(9, Preset::Archipelago, 16).unwrap();
        let mut w = World::new(9, Preset::Archipelago, 16).unwrap();
        j.commit(
            &mut w,
            Command::Terrain {
                x: 1,
                y: 1,
                tool: Tool::Raise,
            },
        )
        .unwrap();
        j.advance(&mut w).unwrap();
        j.commit(&mut w, Command::Age(Age::Frostveil)).unwrap();
        let canonical = j.encode();
        for n in 0..canonical.len() {
            assert!(Journal::reopen(&canonical[..n]).is_err());
        }
        let mut corrupt = canonical.clone();
        corrupt[HEADER + 13] ^= 1;
        assert!(matches!(
            Journal::reopen(&corrupt),
            Err(JournalError::Checksum)
        ));
        for (index, value) in [
            (15, 1),
            (HEADER + 8, 255),
            (HEADER + 31, 1),
            (HEADER + 9, 200),
        ] {
            let mut b = canonical.clone();
            b[index] = value;
            repair_crc(&mut b);
            assert!(Journal::reopen(&b).is_err(), "accepted bad byte {index}");
        }
        let mut b = canonical.clone();
        b[HEADER + RECORD] = 2;
        repair_crc(&mut b);
        assert!(matches!(
            Journal::reopen(&b),
            Err(JournalError::InvalidRecord)
        ));
        let mut b = canonical.clone();
        b[24..28].copy_from_slice(&(u32::MAX).to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(Journal::reopen(&b), Err(JournalError::Limit)));
        let mut b = canonical.clone();
        b[16..24].copy_from_slice(&(u64::MAX).to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(Journal::reopen(&b), Err(JournalError::Limit)));
        let mut b = canonical.clone();
        b[HEADER + 8] = 3;
        b[HEADER + 13] = 0;
        b[HEADER + 16..HEADER + 24].copy_from_slice(&1u64.to_le_bytes());
        b[HEADER + 24..HEADER + 32].copy_from_slice(&2u64.to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(
            Journal::reopen(&b),
            Err(JournalError::Bestiary(_))
        ));
        assert_eq!(j.encode(), canonical);
    }

    #[test]
    fn extended_records_validate_and_keep_old_wire_tags() {
        for (command, opcode) in [
            (
                Command::Trait {
                    id: u64::MAX,
                    slot: 2,
                    value_permille: 1000,
                },
                6,
            ),
            (
                Command::Voyage {
                    origin: 0xABCD_1938,
                    destination: 0x3C02_FFFF,
                },
                7,
            ),
            (Command::Age(Age::Frostveil), 4),
        ] {
            let e = Entry { tick: 88, command };
            let bytes = encode_entry(e);
            assert_eq!(bytes[8], opcode);
            assert_eq!(decode_entry(&bytes).unwrap(), e);
            check_command(e.command, 16).unwrap();
            let mut bad = bytes;
            bad[31] = 1;
            assert!(matches!(
                decode_entry(&bad),
                Err(JournalError::InvalidRecord)
            ));
        }
        for command in [
            Command::Trait {
                id: 0,
                slot: 0,
                value_permille: 0,
            },
            Command::Trait {
                id: 1,
                slot: 3,
                value_permille: 0,
            },
            Command::Trait {
                id: 1,
                slot: 2,
                value_permille: 1001,
            },
            Command::Voyage {
                origin: 0,
                destination: 1,
            },
            Command::Voyage {
                origin: 1,
                destination: 0,
            },
            Command::Voyage {
                origin: 1,
                destination: 1,
            },
        ] {
            assert!(matches!(
                check_command(command, 16),
                Err(JournalError::InvalidRecord)
            ));
        }
    }

    #[test]
    fn failed_commands_do_not_add_records() {
        let mut j = Journal::new(9, Preset::Ring, 16).unwrap();
        let mut w = World::new(9, Preset::Ring, 16).unwrap();
        let before = j.encode();
        for c in [
            Command::Terrain {
                x: 200,
                y: 0,
                tool: Tool::Raise,
            },
            Command::Terrain {
                x: 0,
                y: 0,
                tool: Tool::Paint(EntropyMaterial::Air),
            },
            Command::Breed {
                x: 0,
                y: 0,
                parent_a: 1,
                parent_b: 2,
            },
        ] {
            assert!(j.commit(&mut w, c).is_err());
        }
        assert_eq!(j.encode(), before);
        w.advance().unwrap();
        assert!(matches!(
            j.advance(&mut w),
            Err(JournalError::WorldMismatch)
        ));
    }
}
