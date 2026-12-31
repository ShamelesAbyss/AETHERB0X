//! Internal codec for the World-owned historical receipt rings. Current
//! population, town and terrain lookups cannot prove historic actor identity;
//! these are bounded historical records, not live state or new actions.
use crate::{
    checkpoint_sections::Binding,
    civilizations::Culture,
    crop_plots::{CropEvent, CropReceipt},
    settlers::{Receipt as SettlerReceipt, ReceiptKind},
    skyfronts::{FrontKind, FrontReceipt, MAX_HALF_WIDTH, RAIN_MU, SNOW_CHILL_D10},
    World,
};
use eidolith::nexus::crc32_ieee;

pub const MAX_CROP_HISTORY: usize = 48;
pub const MAX_SETTLER_HISTORY: usize = 48;
pub const MAX_SKYFRONT_HISTORY: usize = 32;
const MAGIC: &[u8; 4] = b"ARH1";
const HEADER: usize = 26;
const CRC: usize = 4;
const CROP_ROW: usize = 27;
const SETTLER_ROW: usize = 26;
const SKY_ROW: usize = 27;
const MAX_TOWN_ID: u32 = 12;
pub const MAX_BYTES: usize = HEADER
    + CRC
    + CROP_ROW * MAX_CROP_HISTORY
    + SETTLER_ROW * MAX_SETTLER_HISTORY
    + SKY_ROW * MAX_SKYFRONT_HISTORY;

const CROP_EVENTS: [CropEvent; 4] = [
    CropEvent::Matured,
    CropEvent::Abandoned,
    CropEvent::Failed,
    CropEvent::Harvested,
];
const SETTLER_EVENTS: [ReceiptKind; 8] = [
    ReceiptKind::Moved,
    ReceiptKind::Proposed,
    ReceiptKind::Stranded,
    ReceiptKind::Hazard,
    ReceiptKind::TravelLimit,
    ReceiptKind::Cancelled,
    ReceiptKind::Registered,
    ReceiptKind::RejectedByCiv,
];
const DEPARTING_CULTURES: [Culture; 4] = [
    Culture::Dawnfolk,
    Culture::Stonekin,
    Culture::Verdant,
    Culture::Emberborn,
];
const FRONT_KINDS: [FrontKind; 2] = [FrontKind::Rain, FrontKind::Snow];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryError {
    Binding,
    Envelope,
    Checksum,
    Crop,
    Settler,
    Skyfront,
}
impl std::fmt::Display for HistoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for HistoryError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RealmHistory {
    binding: Binding,
    crop: Vec<CropReceipt>,
    settler: Vec<(SettlerReceipt, Option<u32>)>,
    skyfront: Vec<(u64, FrontReceipt)>,
}

impl RealmHistory {
    pub fn capture(world: &World) -> Result<Self, HistoryError> {
        let binding = Binding {
            side: world.side(),
            seed: world.seed(),
            tick: world.tick(),
        };
        let value = Self {
            binding,
            crop: world
                .crop_receipts()
                .copied()
                .take(MAX_CROP_HISTORY + 1)
                .collect(),
            settler: world
                .settler_receipts()
                .copied()
                .take(MAX_SETTLER_HISTORY + 1)
                .collect(),
            skyfront: world
                .skyfront_receipts()
                .copied()
                .take(MAX_SKYFRONT_HISTORY + 1)
                .collect(),
        };
        value.validate()?;
        Ok(value)
    }

    pub fn binding(&self) -> Binding {
        self.binding
    }
    pub fn crops(&self) -> &[CropReceipt] {
        &self.crop
    }
    pub fn settlers(&self) -> &[(SettlerReceipt, Option<u32>)] {
        &self.settler
    }
    pub fn skyfronts(&self) -> &[(u64, FrontReceipt)] {
        &self.skyfront
    }

    fn validate(&self) -> Result<(), HistoryError> {
        let b = self.binding;
        validate_binding(b)?;
        if self.crop.len() > MAX_CROP_HISTORY
            || self.settler.len() > MAX_SETTLER_HISTORY
            || self.skyfront.len() > MAX_SKYFRONT_HISTORY
        {
            return Err(HistoryError::Envelope);
        }
        let mut time = 0;
        for r in &self.crop {
            if !historical_id(r.id, 0x4352)
                || r.tick < time
                || r.tick > b.tick
                || !bounds(r.tile, b.side)
                || !(1..=MAX_TOWN_ID).contains(&r.town)
                || match r.event {
                    CropEvent::Harvested => !(2..=8).contains(&r.food),
                    _ => r.food != 0,
                }
            {
                return Err(HistoryError::Crop);
            }
            time = r.tick;
        }
        time = 0;
        for (r, town) in &self.settler {
            if !historical_id(r.id, 0x5345)
                || r.tick < time
                || r.tick > b.tick
                || !bounds(r.tile, b.side)
                || !DEPARTING_CULTURES.contains(&r.culture)
                || ((r.kind == ReceiptKind::Registered) != town.is_some())
                || town.is_some_and(|id| !(1..=MAX_TOWN_ID).contains(&id))
            {
                return Err(HistoryError::Settler);
            }
            time = r.tick;
        }
        let mut previous = (0, 0);
        for (tick, r) in &self.skyfront {
            let amount = match r.kind {
                FrontKind::Rain if r.chilled_d10 == 0 => Some((r.rain_mu, RAIN_MU)),
                FrontKind::Snow if r.rain_mu == 0 => Some((r.chilled_d10, SNOW_CHILL_D10 as u32)),
                _ => None,
            };
            let changed = u32::from(r.changed_cells);
            if r.id == 0
                || r.id == u32::MAX
                || *tick == 0
                || *tick > b.tick
                || (*tick, r.id) <= previous
                || !bounds(r.center, b.side)
                || r.changed_cells > MAX_HALF_WIDTH * 2 + 1
                || !amount.is_some_and(|(total, cap)| (changed..=changed * cap).contains(&total))
            {
                return Err(HistoryError::Skyfront);
            }
            previous = (*tick, r.id);
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        let count = [self.crop.len(), self.settler.len(), self.skyfront.len()];
        let mut out = Vec::with_capacity(wire_size(count));
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.binding.side.to_le_bytes());
        out.extend_from_slice(&self.binding.seed.to_le_bytes());
        out.extend_from_slice(&self.binding.tick.to_le_bytes());
        out.extend(count.map(|n| n as u8));
        out.push(0);
        for r in &self.crop {
            out.extend_from_slice(&r.id.to_le_bytes());
            out.extend_from_slice(&r.tick.to_le_bytes());
            out.extend_from_slice(&r.town.to_le_bytes());
            push_tile(&mut out, r.tile);
            out.push(enum_wire(&CROP_EVENTS, r.event));
            out.extend_from_slice(&r.food.to_le_bytes());
        }
        for (r, town) in &self.settler {
            out.extend_from_slice(&r.id.to_le_bytes());
            out.extend_from_slice(&r.tick.to_le_bytes());
            out.push(enum_wire(&DEPARTING_CULTURES, r.culture));
            push_tile(&mut out, r.tile);
            out.push(enum_wire(&SETTLER_EVENTS, r.kind));
            out.extend_from_slice(&town.unwrap_or(0).to_le_bytes());
        }
        for (tick, r) in &self.skyfront {
            out.extend_from_slice(&tick.to_le_bytes());
            out.extend_from_slice(&r.id.to_le_bytes());
            out.push(enum_wire(&FRONT_KINDS, r.kind));
            push_tile(&mut out, r.center);
            out.push(r.changed_cells);
            out.extend_from_slice(&r.rain_mu.to_le_bytes());
            out.extend_from_slice(&r.chilled_d10.to_le_bytes());
            out.push(u8::from(r.finished));
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8], expected: Binding) -> Result<Self, HistoryError> {
        validate_binding(expected)?;
        let bad = HistoryError::Envelope;
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..4] != MAGIC
            || bytes[25] != 0
        {
            return Err(bad);
        }
        if bytes[4..6] != expected.side.to_le_bytes()
            || bytes[6..14] != expected.seed.to_le_bytes()
            || bytes[14..22] != expected.tick.to_le_bytes()
        {
            return Err(HistoryError::Binding);
        }
        let count: [usize; 3] = [bytes[22], bytes[23], bytes[24]].map(usize::from);
        if count[0] > MAX_CROP_HISTORY
            || count[1] > MAX_SETTLER_HISTORY
            || count[2] > MAX_SKYFRONT_HISTORY
            || bytes.len() != wire_size(count)
        {
            return Err(bad);
        }
        let end = bytes.len() - CRC;
        if bytes[end..] != crc32_ieee(&bytes[..end]).to_le_bytes() {
            return Err(HistoryError::Checksum);
        }
        let crop_end = HEADER + CROP_ROW * count[0];
        let settler_end = crop_end + SETTLER_ROW * count[1];
        let mut value = Self {
            binding: expected,
            crop: Vec::with_capacity(count[0]),
            settler: Vec::with_capacity(count[1]),
            skyfront: Vec::with_capacity(count[2]),
        };
        for row in bytes[HEADER..crop_end].chunks_exact(CROP_ROW) {
            let crop = HistoryError::Crop;
            value.crop.push(CropReceipt {
                id: u64::from_le_bytes(at(row, 0)?),
                tick: u64::from_le_bytes(at(row, 8)?),
                town: u32::from_le_bytes(at(row, 16)?),
                tile: tile_at(row, 20)?,
                event: *CROP_EVENTS.get(usize::from(row[24])).ok_or(crop)?,
                food: u16::from_le_bytes(at(row, 25)?),
            });
        }
        for row in bytes[crop_end..settler_end].chunks_exact(SETTLER_ROW) {
            let err = HistoryError::Settler;
            let town = u32::from_le_bytes(at(row, 22)?);
            value.settler.push((
                SettlerReceipt {
                    id: u64::from_le_bytes(at(row, 0)?),
                    tick: u64::from_le_bytes(at(row, 8)?),
                    culture: *DEPARTING_CULTURES.get(usize::from(row[16])).ok_or(err)?,
                    tile: tile_at(row, 17)?,
                    kind: *SETTLER_EVENTS.get(usize::from(row[21])).ok_or(err)?,
                },
                (town != 0).then_some(town),
            ));
        }
        for row in bytes[settler_end..end].chunks_exact(SKY_ROW) {
            let err = HistoryError::Skyfront;
            value.skyfront.push((
                u64::from_le_bytes(at(row, 0)?),
                FrontReceipt {
                    id: u32::from_le_bytes(at(row, 8)?),
                    kind: *FRONT_KINDS.get(usize::from(row[12])).ok_or(err)?,
                    center: tile_at(row, 13)?,
                    changed_cells: row[17],
                    rain_mu: u32::from_le_bytes(at(row, 18)?),
                    chilled_d10: u32::from_le_bytes(at(row, 22)?),
                    finished: match row[26] {
                        0 => false,
                        1 => true,
                        _ => return Err(err),
                    },
                },
            ));
        }
        value.validate()?;
        Ok(value)
    }
}

fn validate_binding(b: Binding) -> Result<(), HistoryError> {
    if !crate::checkpoint_sections::supports_stage_side(b.side) || b.tick == u64::MAX {
        return Err(HistoryError::Binding);
    }
    Ok(())
}
fn wire_size(n: [usize; 3]) -> usize {
    HEADER + CRC + CROP_ROW * n[0] + SETTLER_ROW * n[1] + SKY_ROW * n[2]
}
fn historical_id(id: u64, namespace: u16) -> bool {
    let counter = id & 0x0000_ffff_ffff_ffff;
    id >> 48 == u64::from(namespace) && (1..0x0000_ffff_ffff_ffff).contains(&counter)
}
fn bounds((x, y): (u16, u16), side: u16) -> bool {
    x < side && y < side
}
fn push_tile(out: &mut Vec<u8>, (x, y): (u16, u16)) {
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
}
fn at<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], HistoryError> {
    bytes
        .get(at..at + N)
        .ok_or(HistoryError::Envelope)?
        .try_into()
        .map_err(|_| HistoryError::Envelope)
}
fn tile_at(bytes: &[u8], offset: usize) -> Result<(u16, u16), HistoryError> {
    Ok((
        u16::from_le_bytes(at(bytes, offset)?),
        u16::from_le_bytes(at(bytes, offset + 2)?),
    ))
}
fn enum_wire<T: PartialEq>(table: &[T], value: T) -> u8 {
    table
        .iter()
        .position(|candidate| *candidate == value)
        .expect("validated typed history") as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{powers::Direction, skyfronts::FrontSpec, Input, Preset, Tool};
    use eidolith::entropy::EntropyMaterial;

    fn fixture() -> (World, u64, u64) {
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        for x in 7..25 {
            for y in 7..25 {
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
        let town = world.found(Culture::Dawnfolk, 10, 10).unwrap();
        let plot = world.plant_crop(town, 10, 10).unwrap();
        let departed = world.send_settlers(Culture::Verdant, 21, 20).unwrap();
        world.cancel_settlers(departed).unwrap();
        // Authoritative hazardous regrade makes the original plot fail,
        // so its stable receipt ID already has no live actor at capture.
        world
            .apply(Input {
                tick: 0,
                x: 10,
                y: 10,
                tool: Tool::Paint(EntropyMaterial::Stone),
            })
            .unwrap();
        world
            .cast_skyfront(FrontSpec {
                x: 16,
                y: 16,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 1,
                steps: 2,
            })
            .unwrap();
        for _ in 0..2 {
            world.advance().unwrap();
        }
        (world, plot, departed)
    }

    fn fix_crc(bytes: &mut [u8]) {
        let end = bytes.len() - CRC;
        let crc = crc32_ieee(&bytes[..end]);
        bytes[end..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn actual_expired_crop_settler_and_weather_receipts_round_trip_without_live_ids() {
        let (world, plot, departed) = fixture();
        assert!(world.crops().unwrap().plots().is_empty());
        assert!(world.settlers().unwrap().parties().is_empty());
        assert!(world.skyfronts().unwrap().fronts().is_empty());
        let snapshot = RealmHistory::capture(&world).unwrap();
        assert_eq!(
            (snapshot.crops()[0].id, snapshot.crops()[0].event),
            (plot, CropEvent::Failed)
        );
        assert_eq!(snapshot.settlers()[0].0.id, departed);
        assert_eq!(snapshot.settlers()[0].0.kind, ReceiptKind::Cancelled);
        assert_eq!(snapshot.skyfronts().len(), 2);
        assert!(snapshot.skyfronts()[1].1.finished);
        let encoded = snapshot.encode();
        let cold = RealmHistory::decode(&encoded, snapshot.binding()).unwrap();
        assert_eq!(cold, snapshot);
        assert_eq!(cold.encode(), encoded);
        assert_eq!(
            cold.skyfronts(),
            world.skyfront_receipts().copied().collect::<Vec<_>>()
        );
    }

    #[test]
    fn rejects_independent_binding_counts_ids_enum_amounts_and_detects_corruption() {
        let (world, _, _) = fixture();
        let history = RealmHistory::capture(&world).unwrap();
        let b = history.binding();
        let encoded = history.encode();
        assert_eq!(
            RealmHistory::decode(
                &encoded,
                Binding {
                    tick: b.tick + 1,
                    ..b
                }
            ),
            Err(HistoryError::Binding)
        );
        assert_eq!(
            RealmHistory::decode(&encoded[..encoded.len() - 1], b),
            Err(HistoryError::Envelope)
        );
        let mut invalid = encoded.clone();
        invalid[22] = 49;
        fix_crc(&mut invalid);
        assert_eq!(
            RealmHistory::decode(&invalid, b),
            Err(HistoryError::Envelope)
        );
        let mut invalid = encoded.clone();
        invalid[HEADER] = 0;
        assert_eq!(
            RealmHistory::decode(&invalid, b),
            Err(HistoryError::Checksum)
        );
        let mut invalid = encoded.clone();
        invalid[HEADER + 8..HEADER + 16].copy_from_slice(&(b.tick + 1).to_le_bytes());
        fix_crc(&mut invalid);
        assert_eq!(RealmHistory::decode(&invalid, b), Err(HistoryError::Crop));
        let mut invalid = encoded.clone();
        invalid[HEADER + 24] = 255;
        fix_crc(&mut invalid);
        assert_eq!(RealmHistory::decode(&invalid, b), Err(HistoryError::Crop));
        let mut invalid = encoded.clone();
        let settler = HEADER + CROP_ROW * history.crops().len();
        invalid[settler + 22] = 1; // Cancelled cannot reference a registered town.
        fix_crc(&mut invalid);
        assert_eq!(
            RealmHistory::decode(&invalid, b),
            Err(HistoryError::Settler)
        );
        let mut invalid = encoded.clone();
        let sky = settler + SETTLER_ROW * history.settlers().len();
        invalid[sky + 18..sky + 22].copy_from_slice(&u32::MAX.to_le_bytes());
        fix_crc(&mut invalid);
        assert_eq!(
            RealmHistory::decode(&invalid, b),
            Err(HistoryError::Skyfront)
        );
    }
}
