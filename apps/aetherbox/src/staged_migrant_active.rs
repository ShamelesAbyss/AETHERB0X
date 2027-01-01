//! Detached exact active migrant state proof. Parsing a bounded frame cannot
//! authorize worker custody or a refund. Only the separately sealed live +
//! ABJ witness can adopt a reconstructed owner into a disposable replay.
use super::{
    other_transport, Civilizations, Lease, MigrationCustody, Outcome, MIGRATION_FOOD,
    MIGRATION_WOOD,
};
use crate::{
    checkpoint_sections::{supports_stage_side, Binding},
    civilizations::MigrationPhase,
    journal::{Command, Journal, Receipt},
    migrant_route::{restore_fixture_route, Charter, Phase, MAX_EDGES},
    migrant_test_support::fixture::{edit, prepared, HOME, SITE},
    Tool, World,
};

const PREFIX: usize = 22;
const MAX_PAYLOAD: usize = 56 + 4 * (MAX_EDGES + 1) + 22;
#[derive(Debug, Eq, PartialEq)]
enum Error {
    Shape,
    Binding,
    Unsupported,
    Diverged,
}
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let out = self
            .0
            .get(..N)
            .ok_or(Error::Shape)?
            .try_into()
            .map_err(|_| Error::Shape)?;
        self.0 = &self.0[N..];
        Ok(out)
    }
    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.bytes::<1>()?[0])
    }
    fn word(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }
    fn id(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn tick(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    fn flag(&mut self) -> Result<bool, Error> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Shape),
        }
    }
}
fn binding(w: &World) -> Binding {
    Binding {
        side: w.side(),
        seed: w.seed(),
        tick: w.tick(),
    }
}
fn frame(w: &World) -> Result<Vec<u8>, Error> {
    let custody = &w.civilizations().migration;
    if custody.active().is_none() || !custody.additional.is_empty() {
        return Err(Error::Unsupported);
    }
    let b = binding(w);
    let mut bytes = b"MAQ1".to_vec();
    bytes.extend(b.side.to_le_bytes());
    bytes.extend(b.seed.to_le_bytes());
    bytes.extend(b.tick.to_le_bytes());
    bytes.extend(custody.canonical().ok_or(Error::Shape)?);
    let _ = decode(&bytes, b, w.civilizations())?;
    Ok(bytes)
}
fn decode(raw: &[u8], b: Binding, c: &Civilizations) -> Result<MigrationCustody, Error> {
    if !(PREFIX + 65..=PREFIX + MAX_PAYLOAD).contains(&raw.len()) {
        return Err(Error::Shape);
    }
    let mut r = Reader(raw);
    if r.bytes::<4>()? != *b"MAQ1"
        || !supports_stage_side(b.side)
        || r.word()? != b.side
        || r.tick()? != b.seed
        || r.tick()? != b.tick
        || (c.seed, c.side, c.tick) != (b.seed, b.side, b.tick)
    {
        return Err(Error::Binding);
    }
    let start = r.0;
    if r.bytes::<4>()? != *b"MIG0" {
        return Err(Error::Shape);
    }
    let next = r.id()?;
    if !r.flag()? {
        return Err(Error::Unsupported);
    }
    let (id, source, worker) = (r.id()?, r.id()?, r.id()?);
    let (launched_at, last_tick) = (r.tick()?, r.tick()?);
    let (food, wood) = (r.word()?, r.word()?);
    let (cursor, waiting) = (usize::from(r.byte()?), r.byte()?);
    let phase = if r.flag()? {
        Phase::Returning
    } else {
        Phase::Outbound
    };
    let (quarantined, recalled, waiting_or_held) = (r.flag()?, r.flag()?, r.flag()?);
    let count = usize::from(r.byte()?);
    let revision = r.tick()?;
    if quarantined {
        return Err(Error::Unsupported);
    }
    if id == 0
        || id.checked_add(1) != Some(next)
        || launched_at > last_tick
        || last_tick != b.tick
        || revision > last_tick - launched_at
        || !(2..=MAX_EDGES + 1).contains(&count)
        || food != MIGRATION_FOOD
        || wood != MIGRATION_WOOD
    {
        return Err(Error::Shape);
    }
    let path = (0..count)
        .map(|_| Ok((r.word()?, r.word()?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let (origin, destination) = (path[0], path[count - 1]);
    let route = restore_fixture_route(
        b.side,
        Charter {
            source,
            worker,
            origin,
            destination,
        },
        path,
        cursor,
        phase,
        waiting,
        revision,
    )
    .map_err(|_| Error::Shape)?;
    let sponsor = c
        .towns()
        .iter()
        .find(|t| t.id == source && t.residents > 0)
        .ok_or(Error::Binding)?;
    if origin != (sponsor.x, sponsor.y)
        || other_transport(c, source, worker)
        || !c.workers.iter().any(|p| {
            p.hp > 0
                && p.id == worker
                && p.town == source
                && (p.x, p.y) == route.position()
                && c.cortex.stable_id(p.brain) == Ok(u64::from(worker))
        })
    {
        return Err(Error::Binding);
    }
    let last_terminal = if r.flag()? {
        let (prior, tick, kind, town, who) = (r.id()?, r.tick()?, r.byte()?, r.id()?, r.id()?);
        if prior == 0
            || prior.checked_add(1) != Some(id)
            || tick == 0
            || tick > launched_at
            || who == 0
            || !c.towns().iter().any(|t| t.id == town)
        {
            return Err(Error::Shape);
        }
        let done = match kind {
            1 => Outcome::Founded { town, worker: who },
            2 => Outcome::Refunded { town, worker: who },
            _ => return Err(Error::Shape),
        };
        Some((prior, tick, done))
    } else {
        if id != 1 {
            return Err(Error::Shape);
        }
        None
    };
    let owner = MigrationCustody {
        additional: Vec::new(),
        next,
        active: Some(Lease {
            id,
            route,
            launched_at,
            last_tick,
            food,
            wood,
            quarantined,
            recalled,
            waiting_or_held,
        }),
        last_terminal,
    };
    if !r.0.is_empty() || owner.canonical().as_deref() != Some(start) {
        return Err(Error::Shape);
    }
    Ok(owner)
}
struct Proof {
    abj: Vec<u8>,
    frame: Vec<u8>,
    state: Vec<u8>,
}
impl Proof {
    fn capture(live: &World, j: &Journal) -> Result<Self, Error> {
        let abj = j.encode();
        let (_, oracle) = Journal::reopen(&abj).map_err(|_| Error::Diverged)?;
        let state = live.canonical_bytes().map_err(|_| Error::Diverged)?;
        let frame = frame(live)?;
        if oracle.canonical_bytes().map_err(|_| Error::Diverged)? != state
            || super::staged_migrant_active::frame(&oracle)? != frame
        {
            return Err(Error::Diverged);
        }
        Ok(Self { abj, frame, state })
    }
    fn resume(self, abj: &[u8], raw: &[u8]) -> Result<(Journal, World), Error> {
        if abj != self.abj || raw != self.frame {
            return Err(Error::Binding);
        }
        let (j, mut w) = Journal::reopen(abj).map_err(|_| Error::Diverged)?;
        let owner = decode(raw, binding(&w), w.civilizations())?;
        w.civilizations.migration = owner;
        if w.canonical_bytes().map_err(|_| Error::Diverged)? != self.state {
            return Err(Error::Diverged);
        }
        Ok((j, w))
    }
}
#[test]
fn authoritative_held_worker_and_exact_kit_resume_through_real_return() {
    let (mut j, mut live, worker) = prepared();
    let Receipt::MigrantLaunched(id) = j
        .commit(
            &mut live,
            Command::LaunchMigrant {
                source: 1,
                worker,
                x: SITE.0,
                y: SITE.1,
            },
        )
        .unwrap()
    else {
        panic!("no paid lease");
    };
    j.advance(&mut live).unwrap();
    j.commit(&mut live, Command::RecallMigrant(id)).unwrap();
    for _ in 0..3 {
        edit(&mut j, &mut live, HOME.0, HOME.1, Tool::Lower);
    }
    j.advance(&mut live).unwrap();
    j.advance(&mut live).unwrap();
    assert_eq!(live.migration_status().unwrap().phase, MigrationPhase::Held);
    let proof = Proof::capture(&live, &j).unwrap();
    let (bytes, abj) = (proof.frame.clone(), j.encode());
    for (offset, value) in [(41, 255), (37, 99), (44, 1), (47, 255)] {
        let mut malformed = bytes.clone();
        malformed[PREFIX + offset] = value;
        assert!(decode(&malformed, binding(&live), live.civilizations()).is_err());
    }
    let (mut other_j, mut other) = Journal::reopen(&abj).unwrap();
    edit(
        &mut other_j,
        &mut other,
        31,
        31,
        Tool::Paint(eidolith::entropy::EntropyMaterial::Stone),
    );
    assert!(matches!(
        Proof::capture(&live, &other_j),
        Err(Error::Diverged)
    ));
    assert!(matches!(
        Proof::capture(&live, &j)
            .unwrap()
            .resume(&other_j.encode(), &bytes),
        Err(Error::Binding)
    ));
    let (mut r, mut cold) = proof.resume(&abj, &bytes).unwrap();
    assert_eq!(live.migration_status(), cold.migration_status());
    assert_eq!(
        live.civilizations().workers(),
        cold.civilizations().workers()
    );
    assert!(crate::staged_world_checkpoint::capture_staged_world(&cold).is_err());
    for _ in 0..3 {
        edit(&mut j, &mut live, HOME.0, HOME.1, Tool::Raise);
        edit(&mut r, &mut cold, HOME.0, HOME.1, Tool::Raise);
    }
    for _ in 0..8 {
        j.advance(&mut live).unwrap();
        r.advance(&mut cold).unwrap();
        assert!(live.canonical_bytes().unwrap() == cold.canonical_bytes().unwrap());
        assert_eq!(live.civilizations().towns(), cold.civilizations().towns());
        if live.migration_status().is_none() {
            break;
        }
    }
    assert!(live.migration_status().is_none());
    let refund = Some((id, live.tick(), Outcome::Refunded { town: 1, worker }));
    assert_eq!(live.civilizations().migration.last_terminal, refund);
    assert_eq!(cold.civilizations().migration.last_terminal, refund);
    let settled = cold.canonical_bytes().unwrap();
    assert!(r.commit(&mut cold, Command::RecallMigrant(id)).is_err());
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        settled,
        "no repeated return credit"
    );
    assert!(crate::local_checkpoint_payload::capture_local_payload(&cold, &r).is_err());
}
