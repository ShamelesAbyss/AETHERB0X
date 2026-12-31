//! CVC1 is a typed, trusted-local caravan extension, not an import format.
//! Installing consumes an independent proof captured from live authority;
//! CRCs are corruption checks, not payment or runtime authorization.
use super::super::{distance, CivicCheckpointError};
use super::{
    Caravan, CaravanEvent, CaravanEventKind, Cargo, Civilizations, Job, LandCaravans, Tile,
    BLOCK_BEFORE_RETURN, MAX_ACTIVE, MAX_EVENTS, MAX_ROUTE, PARCEL, PROVISIONS,
};
use eidolith::nexus::crc32_ieee;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt,
};

const MAGIC: &[u8; 4] = b"CVC1";
const MAX_BYTES: usize = 4096;
const EVENTS: [CaravanEventKind; 7] = [
    CaravanEventKind::Launched,
    CaravanEventKind::Blocked,
    CaravanEventKind::TurningBack,
    CaravanEventKind::Exchanged,
    CaravanEventKind::Refunded,
    CaravanEventKind::Returned,
    CaravanEventKind::CrewUnavailable,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CaravanCheckpointError {
    Binding,
    Shape,
    Untrusted,
    MissingCrew,
    MissingHistory,
    Civic(CivicCheckpointError),
}
use CaravanCheckpointError::{Binding, Civic, MissingCrew, MissingHistory, Shape, Untrusted};
type Result<T> = std::result::Result<T, CaravanCheckpointError>;

impl fmt::Display for CaravanCheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "caravan checkpoint: {self:?}")
    }
}
impl std::error::Error for CaravanCheckpointError {}

/// A one-install proof created only from a live authority, not constructible
/// from an incoming CVC1. It keeps the exact independent CIV substrate and
/// exact independently captured cargo ledger rather than trusting a digest.
pub(crate) struct CaravanProof {
    base: Vec<u8>,
    payload: Vec<u8>,
}
impl CaravanProof {
    pub(crate) fn capture(civ: &Civilizations) -> Result<Self> {
        if !civ.land_caravans.has_history() {
            return Err(MissingHistory);
        }
        let base = civ.encode_civic_substrate().map_err(Civic)?;
        let payload = encode(civ, &civ.land_caravans, crc32_ieee(&base))?;
        // Capture verifies that current live paid state is representable.
        let _ = decode(civ, &payload, crc32_ieee(&base))?;
        Ok(Self { base, payload })
    }
    pub(crate) fn substrate(&self) -> &[u8] {
        &self.base
    }
    pub(crate) fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// Accept only pristine, independently staged civic substrate. No worker,
    /// town account, voyage or app command is run during installation.
    pub(crate) fn install(self, staged: &mut Civilizations, payload: &[u8]) -> Result<()> {
        if staged.land_caravans.has_history()
            || staged.encode_civic_checkpoint().map_err(Civic)? != self.base
        {
            return Err(Binding);
        }
        if payload != self.payload {
            return Err(Untrusted);
        }
        let owner = decode(staged, payload, crc32_ieee(&self.base))?;
        staged.land_caravans = owner;
        Ok(())
    }
}

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }
    fn tile(&mut self, p: Tile) {
        self.u16(p.0);
        self.u16(p.1);
    }
    fn cargo(&mut self, c: Cargo) {
        self.u8(match c {
            Cargo::Timber => 0,
            Cargo::Stone => 1,
        })
    }
}
struct R<'a>(&'a [u8]);
impl<'a> R<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let head = self.0.get(..len).ok_or(Shape)?;
        self.0 = &self.0[len..];
        Ok(head)
    }
    fn n<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Shape)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.n::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.n()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.n()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.n()?))
    }
    fn tile(&mut self, side: u16) -> Result<Tile> {
        let p = (self.u16()?, self.u16()?);
        if p.0 >= side || p.1 >= side {
            return Err(Shape);
        }
        Ok(p)
    }
    fn count(&mut self, cap: usize) -> Result<usize> {
        let n = usize::from(self.u8()?);
        if n > cap {
            return Err(Shape);
        }
        Ok(n)
    }
    fn cargo(&mut self) -> Result<Cargo> {
        match self.u8()? {
            0 => Ok(Cargo::Timber),
            1 => Ok(Cargo::Stone),
            _ => Err(Shape),
        }
    }
    fn flag(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Shape),
        }
    }
}
fn encode(civ: &Civilizations, caravans: &LandCaravans, base_crc: u32) -> Result<Vec<u8>> {
    if caravans.active.len() > MAX_ACTIVE || caravans.events.len() > MAX_EVENTS {
        return Err(Shape);
    }
    let mut w = W(MAGIC.to_vec());
    w.u64(civ.seed);
    w.u16(civ.side);
    w.u64(civ.tick);
    w.u32(base_crc);
    w.u64(caravans.tick);
    w.u32(caravans.next);
    w.u16(PROVISIONS);
    w.u16(PARCEL);
    w.u8(caravans.active.len() as u8);
    w.u8(caravans.events.len() as u8);
    for a in &caravans.active {
        if !(2..=MAX_ROUTE + 1).contains(&a.route.len()) || a.cursor >= a.route.len() {
            return Err(Shape);
        }
        for value in [a.id, a.origin, a.destination, a.crew] {
            w.u32(value);
        }
        w.tile(a.position);
        w.cargo(a.cargo);
        w.u8(u8::from(a.returning));
        w.u8(a.cursor as u8);
        w.u8(a.blocked);
        w.u8(u8::from(a.unavailable));
        w.u8(a.route.len() as u8);
        for &p in &a.route {
            w.tile(p);
        }
    }
    for e in &caravans.events {
        for value in [e.id, e.origin, e.destination, e.crew] {
            w.u32(value);
        }
        w.u64(e.tick);
        w.tile(e.position);
        w.u8(EVENTS.iter().position(|k| *k == e.kind).ok_or(Shape)? as u8);
        w.cargo(e.cargo);
        w.u16(e.units);
    }
    w.u32(crc32_ieee(&w.0));
    if w.0.len() > MAX_BYTES {
        return Err(Shape);
    }
    Ok(w.0)
}

fn decode(civ: &Civilizations, payload: &[u8], base_crc: u32) -> Result<LandCaravans> {
    if !(4 + 4..=MAX_BYTES).contains(&payload.len()) {
        return Err(Shape);
    }
    let (body, crc) = payload.split_at(payload.len() - 4);
    if crc32_ieee(body).to_le_bytes() != crc {
        return Err(Shape);
    }
    let mut r = R(body);
    if r.take(4)? != MAGIC {
        return Err(Shape);
    }
    if r.u64()? != civ.seed || r.u16()? != civ.side || r.u64()? != civ.tick || r.u32()? != base_crc
    {
        return Err(Binding);
    }
    let tick = r.u64()?;
    let next = r.u32()?;
    if (tick != 0 && tick != civ.tick)
        || next <= 1
        || u64::from(next - 1) > civ.tick.saturating_add(1).saturating_mul(MAX_ACTIVE as u64)
        || r.u16()? != PROVISIONS
        || r.u16()? != PARCEL
    {
        return Err(Shape);
    }
    let active_count = r.count(MAX_ACTIVE)?;
    let event_count = r.count(MAX_EVENTS)?;
    if event_count == 0 {
        return Err(MissingHistory);
    }
    let mut active = Vec::with_capacity(active_count);
    let mut event_rows = VecDeque::with_capacity(event_count);
    let mut ports = BTreeSet::new();
    let mut crews = BTreeSet::new();
    let mut previous = 0;
    for _ in 0..active_count {
        let [id, origin, destination, crew] = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
        let position = r.tile(civ.side)?;
        let cargo = r.cargo()?;
        let returning = r.flag()?;
        let cursor = usize::from(r.u8()?);
        let blocked = r.u8()?;
        let unavailable = r.flag()?;
        let len = r.count(MAX_ROUTE + 1)?;
        let route = (0..len)
            .map(|_| r.tile(civ.side))
            .collect::<Result<Vec<_>>>()?;
        let a = civ.index(origin).ok_or(Shape)?;
        let b = civ.index(destination).ok_or(Shape)?;
        let from = &civ.towns[a];
        let to = &civ.towns[b];
        if id <= previous
            || id >= next
            || !ports.insert(origin)
            || !ports.insert(destination)
            || !crews.insert(crew)
            || len < 2
            || route.get(cursor) != Some(&position)
            || route.first() != Some(&(from.x, from.y))
            || route.last() != Some(&(to.x, to.y))
            || route.windows(2).any(|p| distance(p[0], p[1]) != 1)
            || route.iter().copied().collect::<BTreeSet<_>>().len() != len
            || (cargo == Cargo::Stone && !returning)
            || (cargo == Cargo::Timber && cursor >= len - 1)
            || (!returning && blocked >= BLOCK_BEFORE_RETURN)
            || civ.voyages.iter().any(|v| {
                [origin, destination].contains(&v.origin)
                    || [origin, destination].contains(&v.destination)
                    || v.passenger == crew
            })
        {
            return Err(Shape);
        }
        if unavailable
            || !civ.workers.iter().any(|w| {
                w.id == crew
                    && w.hp > 0
                    && w.town == origin
                    && (w.x, w.y) == position
                    && w.job == Job::Rest
                    && civ.cortex.stable_id(w.brain) == Ok(u64::from(crew))
            })
        {
            return Err(MissingCrew);
        }
        active.push(Caravan {
            id,
            origin,
            destination,
            crew,
            position,
            cargo,
            returning,
            route,
            cursor,
            blocked,
            unavailable,
        });
        previous = id;
    }

    let mut last_event_tick = None;
    let mut followed = BTreeMap::<u32, Journey>::new();
    for _ in 0..event_count {
        let [id, origin, destination, crew] = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
        let when = r.u64()?;
        let position = r.tile(civ.side)?;
        let kind = *EVENTS.get(usize::from(r.u8()?)).ok_or(Shape)?;
        let cargo = r.cargo()?;
        let units = r.u16()?;
        let a = civ.index(origin).ok_or(Shape)?;
        let b = civ.index(destination).ok_or(Shape)?;
        let from = &civ.towns[a];
        let to = &civ.towns[b];
        if id == 0
            || id >= next
            || origin == destination
            || crew == 0
            || crew >= civ.next_id
            || when > civ.tick
            || last_event_tick.is_some_and(|previous| previous > when)
        {
            return Err(Shape);
        }
        let typed = match kind {
            CaravanEventKind::Launched | CaravanEventKind::Refunded => {
                cargo == Cargo::Timber && units == PARCEL && position == (from.x, from.y)
            }
            CaravanEventKind::Exchanged => {
                cargo == Cargo::Stone && units == PARCEL && position == (to.x, to.y)
            }
            CaravanEventKind::Returned => units == PARCEL && position == (from.x, from.y),
            CaravanEventKind::Blocked => units == 0,
            CaravanEventKind::TurningBack => cargo == Cargo::Timber && units == PARCEL,
            CaravanEventKind::CrewUnavailable => units == PARCEL,
        };
        if !typed {
            return Err(Shape);
        }
        let row = CaravanEvent {
            id,
            tick: when,
            origin,
            destination,
            crew,
            position,
            kind,
            cargo,
            units,
        };
        let j = followed.entry(id).or_insert_with(|| Journey::new(&row));
        j.observe(&row)?;
        event_rows.push_back(row);
        last_event_tick = Some(when);
    }
    if !r.0.is_empty() {
        return Err(Shape);
    }
    for a in &active {
        if let Some(j) = followed.get(&a.id) {
            if j.terminal
                || j.refunded
                || j.crew != a.crew
                || j.origin != a.origin
                || j.destination != a.destination
                || j.last_cargo != Some(a.cargo)
                || (j.turned && !a.returning)
            {
                return Err(Shape);
            }
        }
    }
    if tick == 0
        && (civ.tick > 0
            && (active.is_empty()
                || active
                    .iter()
                    .any(|a| a.cursor != 0 || a.blocked != 0 || a.cargo != Cargo::Timber)
                || event_rows.iter().any(|e| {
                    e.tick != civ.tick
                        || !matches!(
                            e.kind,
                            CaravanEventKind::Launched | CaravanEventKind::TurningBack
                        )
                })))
    {
        return Err(Shape);
    }
    let owner = LandCaravans {
        next,
        tick,
        active,
        events: event_rows,
    };
    if encode(civ, &owner, base_crc)? != payload {
        return Err(Shape);
    }
    Ok(owner)
}

struct Journey {
    origin: u32,
    destination: u32,
    crew: u32,
    terminal: bool,
    turned: bool,
    refunded: bool,
    exchanged: bool,
    last_cargo: Option<Cargo>,
}
impl Journey {
    fn new(row: &CaravanEvent) -> Self {
        Self {
            origin: row.origin,
            destination: row.destination,
            crew: row.crew,
            terminal: false,
            turned: false,
            refunded: false,
            exchanged: false,
            last_cargo: None,
        }
    }
    fn observe(&mut self, r: &CaravanEvent) -> Result<()> {
        if (self.origin, self.destination, self.crew) != (r.origin, r.destination, r.crew)
            || self.terminal
        {
            return Err(Shape);
        }
        match r.kind {
            CaravanEventKind::Launched if self.last_cargo.is_some() => return Err(Shape),
            CaravanEventKind::TurningBack
                if self.turned || self.exchanged || self.last_cargo == Some(Cargo::Stone) =>
            {
                return Err(Shape)
            }
            CaravanEventKind::TurningBack => self.turned = true,
            CaravanEventKind::Exchanged
                if self.exchanged
                    || self.turned
                    || self.refunded
                    || self.last_cargo == Some(Cargo::Stone) =>
            {
                return Err(Shape)
            }
            CaravanEventKind::Exchanged => self.exchanged = true,
            CaravanEventKind::Refunded
                if self.refunded || self.exchanged || self.last_cargo == Some(Cargo::Stone) =>
            {
                return Err(Shape)
            }
            CaravanEventKind::Refunded => self.refunded = true,
            CaravanEventKind::Returned => self.terminal = true,
            _ => {}
        }
        if self.last_cargo.is_some_and(|prev| prev != r.cargo)
            && r.kind != CaravanEventKind::Exchanged
        {
            return Err(Shape);
        }
        self.last_cargo = Some(r.cargo);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{Culture, Decree};
    use super::*;
    use eidolith::entropy::{
        EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld,
    };
    use std::cell::RefCell;

    fn source() -> (Civilizations, EntropyWorld) {
        let mut world = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        for x in 7..=16 {
            world
                .set_cell(
                    x,
                    12,
                    EntropyCell {
                        material: EntropyMaterial::Soil,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        let mut civ = Civilizations::new(7, 32);
        let tile = |x, y| world.get_cell(i32::from(x), i32::from(y));
        assert_eq!(civ.found(Culture::Verdant, 9, 12, tile), Some(1));
        assert_eq!(civ.found(Culture::Stonekin, 15, 12, tile), Some(2));
        civ.decree(1, 2, Decree::Alliance).unwrap();
        civ.launch_caravan(1, 2, tile).unwrap();
        (civ, world)
    }
    fn advance(civ: &mut Civilizations, terrain: &mut EntropyWorld, tick: u64) {
        let surface = RefCell::new(terrain);
        civ.step_measured(
            tick,
            |x, y| surface.borrow().get_cell(i32::from(x), i32::from(y)),
            |_| Default::default(),
            |x, y, j, wanted| crate::harvest_real(&mut surface.borrow_mut(), x, y, j, wanted),
        );
    }
    fn cold(civ: &Civilizations) -> Civilizations {
        let proof = CaravanProof::capture(civ).unwrap();
        let mut staged =
            Civilizations::decode_civic_checkpoint(proof.substrate(), civ.seed, civ.side, civ.tick)
                .unwrap();
        assert_eq!(staged.towns(), civ.towns());
        let payload = proof.payload().to_vec();
        proof.install(&mut staged, &payload).unwrap();
        assert_eq!(
            staged.towns(),
            civ.towns(),
            "cold restore must not debit again"
        );
        assert_eq!(staged.state_hash(), civ.state_hash());
        assert_eq!(CaravanProof::capture(&staged).unwrap().payload(), payload);
        assert!(staged.caravan_events().eq(civ.caravan_events()));
        staged
    }

    #[test]
    fn paid_native_worker_and_both_escrow_phases_continue_exactly_after_two_cold_opens() {
        let (mut live, mut ground) = source();
        let crew = live.caravans()[0].crew;
        for tick in 1..=2 {
            advance(&mut live, &mut ground, tick);
        }
        assert_eq!(live.caravans()[0].cargo, Cargo::Timber);
        let mut twin = cold(&live);
        let mut copy = EntropyWorld::decode_ent1(&ground.encode_ent1().unwrap()).unwrap();
        for tick in 3..=7 {
            advance(&mut live, &mut ground, tick);
            advance(&mut twin, &mut copy, tick);
            assert_eq!(live.state_hash(), twin.state_hash());
        }
        assert_eq!(twin.caravans()[0].cargo, Cargo::Stone);
        twin = cold(&live);
        for tick in 8..=12 {
            advance(&mut live, &mut ground, tick);
            advance(&mut twin, &mut copy, tick);
            assert_eq!(live.state_hash(), twin.state_hash());
            assert_eq!(
                CaravanProof::capture(&live).unwrap().payload(),
                CaravanProof::capture(&twin).unwrap().payload()
            );
        }
        assert_eq!(twin.towns()[0].stone, 6);
        assert_eq!(twin.towns()[1].wood, 6);
        assert_eq!(
            twin.workers().iter().find(|w| w.id == crew).unwrap().town,
            1
        );
        assert!(twin.caravans().is_empty());
        assert!(twin
            .caravan_events()
            .any(|e| e.kind == CaravanEventKind::Returned));
        let complete = cold(&twin);
        assert!(complete.caravan_events().eq(twin.caravan_events()));
        assert_eq!(
            complete.encode_civic_checkpoint(),
            Err(CivicCheckpointError::UnsupportedHistory)
        );
    }

    #[test]
    fn typed_malformed_duplicate_or_unwitnessed_payload_cannot_change_civic_escrow() {
        let (live, _) = source();
        let proof = CaravanProof::capture(&live).unwrap();
        let crc = crc32_ieee(proof.substrate());
        for n in 0..proof.payload().len() {
            assert!(decode(&live, &proof.payload()[..n], crc).is_err());
        }
        let owner = &live.land_caravans;
        let mut duplicate = LandCaravans {
            next: owner.next,
            tick: owner.tick,
            active: owner.active.clone(),
            events: owner.events.clone(),
        };
        duplicate.active.push(duplicate.active[0].clone());
        assert!(matches!(
            decode(&live, &encode(&live, &duplicate, crc).unwrap(), crc),
            Err(Shape)
        ));
        duplicate.active.pop();
        duplicate.active[0].crew = live.next_id;
        assert!(matches!(
            decode(&live, &encode(&live, &duplicate, crc).unwrap(), crc),
            Err(MissingCrew)
        ));
        duplicate.active[0].crew = owner.active[0].crew;
        duplicate.events[0].units = 0;
        assert!(matches!(
            decode(&live, &encode(&live, &duplicate, crc).unwrap(), crc),
            Err(Shape)
        ));

        let mut staged = Civilizations::decode_civic_checkpoint(
            proof.substrate(),
            live.seed,
            live.side,
            live.tick,
        )
        .unwrap();
        let before = staged.state_hash();
        let forged = encode(&live, &duplicate, crc).unwrap();
        assert_eq!(proof.install(&mut staged, &forged), Err(Untrusted));
        assert_eq!(before, staged.state_hash());
        assert!(staged.caravans().is_empty());
    }
}

#[cfg(test)]
#[path = "local_caravan_stage.rs"]
mod local_caravan_stage;
