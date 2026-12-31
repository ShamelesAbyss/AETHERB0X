//! Finite app tornado clock. This owner emits pulses; it never edits terrain,
//! invents a movement result, or moves an actor. Only the World may supply
//! actual authorized terrain and displacement outcomes to finish a tick.
use crate::{gales::Spin, powers::Direction};

pub type Tile = (u16, u16);
pub const MAX_STORMS: usize = 2;
pub const MAX_STEPS: u8 = 8;
pub const MIN_RADIUS: u8 = 2;
pub const MAX_RADIUS: u8 = 4;
pub const MAX_DAMAGED_CELLS: u8 = 24;
const MAX_ACTOR_OUTCOMES: u16 = crate::gales::MAX_PROCESSED as u16;
const HEADER: usize = 20;
const ROW: usize = 12;
const CRC: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_STORMS * ROW + CRC;

const DIRECTIONS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StormSpec {
    pub center: Tile,
    pub direction: Direction,
    pub spin: Spin,
    pub radius: u8,
    /// Number of pulses including the anchor. First pulse is next tick.
    pub steps: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Storm {
    pub id: u32,
    pub center: Tile,
    pub direction: Direction,
    pub spin: Spin,
    pub radius: u8,
    pub remaining: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndReason {
    Spent,
    Boundary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pulse {
    pub id: u32,
    pub center: Tile,
    pub spin: Spin,
    pub radius: u8,
    pub end: Option<EndReason>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Impact {
    pub id: u32,
    pub moved: u16,
    pub stopped: u16,
    pub damaged_cells: u8,
    pub vegetation_lost: u32,
    pub fuel_lost: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StormReceipt {
    pub tick: u64,
    pub pulse: Pulse,
    pub impact: Impact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StormError {
    Bounds,
    Shape,
    Full,
    Tick,
    Impact,
    Encoding,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tornadoes {
    side: u16,
    tick: u64,
    next: u32,
    active: Vec<Storm>,
}

impl Tornadoes {
    pub fn new_at(side: u16, tick: u64) -> Result<Self, StormError> {
        if (!(16..=128).contains(&side) && side != 256) || tick == u64::MAX {
            return Err(StormError::Bounds);
        }
        Ok(Self {
            side,
            tick,
            next: 1,
            active: Vec::new(),
        })
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn active(&self) -> &[Storm] {
        &self.active
    }
    pub fn has_history(&self) -> bool {
        self.next != 1
    }

    pub fn cast(&mut self, spec: StormSpec) -> Result<u32, StormError> {
        if !self.inside(spec.center) {
            return Err(StormError::Bounds);
        }
        if !(MIN_RADIUS..=MAX_RADIUS).contains(&spec.radius)
            || !(1..=MAX_STEPS).contains(&spec.steps)
        {
            return Err(StormError::Shape);
        }
        if self.active.len() == MAX_STORMS || self.next == u32::MAX {
            return Err(StormError::Full);
        }
        let id = self.next;
        self.next += 1;
        self.active.push(Storm {
            id,
            center: spec.center,
            direction: spec.direction,
            spin: spec.spin,
            radius: spec.radius,
            remaining: spec.steps,
        });
        Ok(id)
    }

    /// Inspect the immutable ID-ordered pulse batch for exactly one next tick.
    /// The final edge or spent pulse still has a real center and is processed.
    pub fn claim(&self, tick: u64) -> Result<Vec<Pulse>, StormError> {
        if self.tick.checked_add(1) != Some(tick) || tick == u64::MAX {
            return Err(StormError::Tick);
        }
        Ok(self
            .active
            .iter()
            .map(|s| Pulse {
                id: s.id,
                center: s.center,
                radius: s.radius,
                spin: s.spin,
                end: if s.remaining == 1 {
                    Some(EndReason::Spent)
                } else if self.drift(*s).is_none() {
                    Some(EndReason::Boundary)
                } else {
                    None
                },
            })
            .collect())
    }

    /// Commit exactly one corresponding measured impact per claimed pulse,
    /// including zero-effect pulses. Wrong IDs/order/count leave owner intact.
    pub fn finish(
        &mut self,
        tick: u64,
        impacts: &[Impact],
    ) -> Result<Vec<StormReceipt>, StormError> {
        let actual = self.claim(tick)?;
        if actual.len() != impacts.len()
            || actual
                .iter()
                .zip(impacts)
                .any(|(p, i)| p.id != i.id || !valid_impact(*i))
        {
            return Err(StormError::Impact);
        }
        let mut next = Vec::with_capacity(self.active.len());
        for (&old, pulse) in self.active.iter().zip(&actual) {
            if pulse.end.is_none() {
                next.push(Storm {
                    center: self.drift(old).ok_or(StormError::Bounds)?,
                    remaining: old.remaining - 1,
                    ..old
                });
            }
        }
        self.active = next;
        self.tick = tick;
        Ok(actual
            .into_iter()
            .zip(impacts)
            .map(|(pulse, &impact)| StormReceipt {
                tick,
                pulse,
                impact,
            })
            .collect())
    }

    fn inside(&self, (x, y): Tile) -> bool {
        x < self.side && y < self.side
    }
    fn drift(&self, s: Storm) -> Option<Tile> {
        let (dx, dy) = match s.direction {
            Direction::North => (0, -1),
            Direction::East => (1, 0),
            Direction::South => (0, 1),
            Direction::West => (-1, 0),
        };
        let next = (
            s.center.0.checked_add_signed(dx)?,
            s.center.1.checked_add_signed(dy)?,
        );
        self.inside(next).then_some(next)
    }

    /// The host owns receipt histories; this stores exact pending authority.
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(MAX_BYTES);
        b.extend(b"AWT1");
        b.extend(self.side.to_le_bytes());
        b.extend([self.active.len() as u8, 0]);
        b.extend(self.tick.to_le_bytes());
        b.extend(self.next.to_le_bytes());
        for s in &self.active {
            b.extend(s.id.to_le_bytes());
            b.extend(s.center.0.to_le_bytes());
            b.extend(s.center.1.to_le_bytes());
            b.extend([
                DIRECTIONS
                    .iter()
                    .position(|d| *d == s.direction)
                    .expect("known cardinal") as u8,
                match s.spin {
                    Spin::Clockwise => 0,
                    Spin::CounterClockwise => 1,
                },
                s.radius,
                s.remaining,
            ]);
        }
        b.extend(checksum(&b).to_le_bytes());
        b
    }
    pub fn decode(bytes: &[u8], side: u16, tick: u64) -> Result<Self, StormError> {
        let invalid = StormError::Encoding;
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"AWT1"
            || bytes[4..6] != side.to_le_bytes()
            || bytes[7] != 0
            || bytes[8..16] != tick.to_le_bytes()
        {
            return Err(invalid);
        }
        let n = usize::from(bytes[6]);
        let end = bytes.len() - CRC;
        if n > MAX_STORMS
            || end != HEADER + n * ROW
            || checksum(&bytes[..end]).to_le_bytes() != bytes[end..]
        {
            return Err(invalid);
        }
        let mut owner = Self::new_at(side, tick)?;
        owner.next = u32::from_le_bytes(bytes[16..20].try_into().map_err(|_| invalid)?);
        if owner.next == 0 {
            return Err(invalid);
        }
        let mut prev = 0;
        for b in bytes[HEADER..end].chunks_exact(ROW) {
            let id = u32::from_le_bytes(b[..4].try_into().map_err(|_| invalid)?);
            let center = (
                u16::from_le_bytes([b[4], b[5]]),
                u16::from_le_bytes([b[6], b[7]]),
            );
            let direction = *DIRECTIONS.get(usize::from(b[8])).ok_or(invalid)?;
            let spin = match b[9] {
                0 => Spin::Clockwise,
                1 => Spin::CounterClockwise,
                _ => return Err(invalid),
            };
            let (radius, remaining) = (b[10], b[11]);
            if id <= prev
                || id >= owner.next
                || !owner.inside(center)
                || !(MIN_RADIUS..=MAX_RADIUS).contains(&radius)
                || !(1..=MAX_STEPS).contains(&remaining)
            {
                return Err(invalid);
            }
            owner.active.push(Storm {
                id,
                center,
                direction,
                spin,
                radius,
                remaining,
            });
            prev = id;
        }
        Ok(owner)
    }
}

/// Current app ENTROPY uses bounded foliage/fuel stock of at most 1000 units
/// per cell. Claims of damage with no stock loss (or reverse) are rejected.
fn valid_impact(i: Impact) -> bool {
    let each_max = u32::from(i.damaged_cells) * 1000;
    i.moved.saturating_add(i.stopped) <= MAX_ACTOR_OUTCOMES
        && i.damaged_cells <= MAX_DAMAGED_CELLS
        && i.vegetation_lost <= each_max
        && i.fuel_lost <= each_max
        && i.vegetation_lost.saturating_add(i.fuel_lost) >= u32::from(i.damaged_cells)
}

fn checksum(bytes: &[u8]) -> u32 {
    // Small owner payload: use standard polynomial, no external dependency.
    eidolith::nexus::crc32_ieee(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(center: Tile, direction: Direction, steps: u8) -> StormSpec {
        StormSpec {
            center,
            direction,
            spin: Spin::Clockwise,
            radius: 3,
            steps,
        }
    }
    fn measure(pulse: Pulse) -> Impact {
        // No simulated scenery here. The owner is checked with typed
        // zero-effect receipts; actual contacts belong to World integration.
        Impact {
            id: pulse.id,
            ..Default::default()
        }
    }

    #[test]
    fn live_256_front_spends_actual_pulses_and_ends_at_the_edge_without_wrap() {
        let mut hot = Tornadoes::new_at(256, 40).unwrap();
        let id = hot.cast(spec((253, 255), Direction::East, 8)).unwrap();
        assert_eq!(hot.claim(40), Err(StormError::Tick));
        let first = hot.claim(41).unwrap();
        assert_eq!(first[0].center, (253, 255));
        assert_eq!(hot.claim(41).unwrap(), first);
        assert_eq!(hot.finish(41, &[measure(first[0])]).unwrap()[0].tick, 41);
        let bytes = hot.encode();
        let mut cold = Tornadoes::decode(&bytes, 256, 41).unwrap();
        assert_eq!(cold.encode(), bytes);
        for (t, x, end) in [(42, 254, None), (43, 255, Some(EndReason::Boundary))] {
            let pulse = hot.claim(t).unwrap()[0];
            assert_eq!((pulse.id, pulse.center, pulse.end), (id, (x, 255), end));
            assert_eq!(cold.claim(t).unwrap(), [pulse]);
            assert_eq!(
                cold.finish(t, &[measure(pulse)]),
                hot.finish(t, &[measure(pulse)])
            );
            assert_eq!(cold.encode(), hot.encode());
        }
        assert!(hot.active().is_empty() && hot.has_history());
        assert_eq!(hot.claim(44).unwrap(), []);
        assert_eq!(hot.finish(44, &[]).unwrap(), []);
        assert_ne!(hot.cast(spec((255, 255), Direction::West, 1)).unwrap(), id);
        assert_eq!(hot.claim(45).unwrap()[0].end, Some(EndReason::Spent));
    }

    #[test]
    fn phase_rejects_unmatched_duplicate_or_inflated_results_atomically() {
        let mut s = Tornadoes::new_at(32, 0).unwrap();
        let a = s.cast(spec((12, 12), Direction::North, 2)).unwrap();
        let b = s.cast(spec((12, 12), Direction::South, 3)).unwrap();
        let before = s.encode();
        assert_eq!(
            s.cast(spec((12, 12), Direction::West, 1)),
            Err(StormError::Full)
        );
        let observed = s.claim(1).unwrap();
        assert_eq!([observed[0].id, observed[1].id], [a, b]);
        let [x, y] = [measure(observed[0]), measure(observed[1])];
        for impacts in [
            [x, x],
            [y, x],
            [Impact { moved: 25, ..x }, y],
            [
                Impact {
                    damaged_cells: 1,
                    ..x
                },
                y,
            ],
            [Impact { fuel_lost: 1, ..x }, y],
        ] {
            assert_eq!(s.finish(1, &impacts), Err(StormError::Impact));
            assert_eq!(s.encode(), before);
        }
        assert_eq!(s.finish(1, &[x]), Err(StormError::Impact));
        assert_eq!(s.finish(1, &[x, y]).unwrap().len(), 2);
        assert_eq!(s.finish(1, &[x, y]), Err(StormError::Tick));
    }

    #[test]
    fn codec_rejects_truncation_wrong_binding_and_recomputed_invalid_coordinates() {
        let mut s = Tornadoes::new_at(256, 7).unwrap();
        s.cast(spec((255, 255), Direction::North, 1)).unwrap();
        let mut b = s.encode();
        assert!(b.len() <= MAX_BYTES);
        for i in 0..b.len() {
            assert!(Tornadoes::decode(&b[..i], 256, 7).is_err());
        }
        assert!(Tornadoes::decode(&b, 128, 7).is_err());
        assert!(Tornadoes::decode(&b, 256, 8).is_err());
        b[HEADER + 4..HEADER + 6].copy_from_slice(&256u16.to_le_bytes());
        let end = b.len() - CRC;
        let crc = checksum(&b[..end]).to_le_bytes();
        b[end..].copy_from_slice(&crc);
        assert_eq!(Tornadoes::decode(&b, 256, 7), Err(StormError::Encoding));
    }
}

#[cfg(test)]
mod world_proofs {
    use super::*;
    use crate::{
        journal::{Command, Journal, Receipt},
        Preset, World,
    };
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn spec(center: Tile) -> StormSpec {
        StormSpec {
            center,
            direction: Direction::East,
            spin: Spin::Clockwise,
            radius: 3,
            steps: 6,
        }
    }

    #[test]
    fn tornado_applies_real_wind_and_foliage_loss_with_overlap_deduplication() {
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let soil = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 550,
            fuel_mu: 200,
            temp_d10: 200,
            ..Default::default()
        };
        for y in 10..=20 {
            for x in 10..=20 {
                world.surface.set_cell(x, y, soil).unwrap();
            }
        }
        let flooded = EntropyCell {
            water_mu: 400,
            ..soil
        };
        world.surface.set_cell(15, 14, flooded).unwrap();
        let id = world
            .spawn(crate::bestiary::Kind::VerdantStag, 16, 15)
            .unwrap();
        world.cast_tornado(spec((15, 15))).unwrap();
        world.cast_tornado(spec((15, 15))).unwrap();
        world.step_tornadoes(1).unwrap();
        let actor = world.bestiary().get(id).unwrap();
        assert_eq!((actor.x, actor.y), (16, 16));
        assert_eq!(world.cell(15, 14), Some(flooded));
        let center = world.cell(15, 15).unwrap();
        assert_eq!((center.vegetation_mu, center.fuel_mu), (514, 188));
        let receipts: Vec<_> = world.tornado_receipts().collect();
        assert_eq!(receipts.len(), 2);
        assert_eq!(receipts[0].impact.moved, 1);
        assert_eq!(receipts[1].impact.moved, 0);
        assert_eq!(
            receipts[0].impact.vegetation_lost,
            u32::from(receipts[0].impact.damaged_cells) * 36
        );
    }

    #[test]
    fn tornado_journal_reopens_midflight_and_repeats_real_terminal_receipts() {
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        assert_eq!(
            journal
                .commit(&mut world, Command::Tornado(spec((15, 15))))
                .unwrap(),
            Receipt::Tornado(1)
        );
        assert_eq!(
            journal
                .commit(&mut world, Command::Tornado(spec((30, 8))))
                .unwrap(),
            Receipt::Tornado(2)
        );
        let before = journal.encode();
        assert!(journal
            .commit(&mut world, Command::Tornado(spec((9, 9))))
            .is_err());
        assert_eq!(journal.encode(), before);
        for _ in 0..2 {
            journal.advance(&mut world).unwrap();
        }
        assert!(matches!(
            crate::staged_world_checkpoint::capture_staged_world(&world),
            Err(crate::staged_world_checkpoint::StagedWorldError::TornadoRequiresJournal)
        ));
        let save = journal.encode();
        let (mut replay, mut cold) = Journal::reopen(&save).unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        assert_eq!(cold.tornadoes().unwrap().active()[0].center, (17, 15));
        assert!(cold
            .tornado_receipts()
            .any(|r| r.pulse.end == Some(EndReason::Boundary)));
        for _ in 0..8 {
            journal.advance(&mut world).unwrap();
            replay.advance(&mut cold).unwrap();
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                world.canonical_bytes().unwrap()
            );
            assert_eq!(
                cold.tornado_receipts().collect::<Vec<_>>(),
                world.tornado_receipts().collect::<Vec<_>>()
            );
        }
        assert_eq!(replay.encode(), journal.encode());
        assert!(cold.tornadoes().unwrap().active().is_empty());
        assert!(cold
            .tornado_receipts()
            .any(|r| r.pulse.end == Some(EndReason::Spent)));
    }
}
