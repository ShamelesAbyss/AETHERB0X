//! Detached terminal-only proof. This is not a save format or active lease
//! loader. No escrow, stock, worker, or town is restored from these bytes.
use super::{Civilizations, MigrationCustody, Outcome};
use crate::{
    checkpoint_sections::{supports_stage_side, Binding},
    journal::{Command, Journal, Receipt},
    migrant_test_support::fixture,
    Tool, World,
};

const BYTES: usize = 47;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Error {
    Binding,
    Shape,
    Unsupported,
    Diverged,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Terminal {
    next: u32,
    id: u32,
    finished_at: u64,
    kind: u8,
    town: u32,
    worker: u32,
}

fn bound(w: &World) -> Binding {
    Binding {
        seed: w.seed(),
        side: w.side(),
        tick: w.tick(),
    }
}
impl Terminal {
    fn live(c: &Civilizations) -> Result<Self, Error> {
        let m = &c.migration;
        let Some((id, finished_at, outcome)) = m.last_terminal else {
            return Err(Error::Unsupported);
        };
        if m.active().is_some() {
            return Err(Error::Unsupported);
        }
        let (kind, town, worker) = match outcome {
            Outcome::Founded { town, worker } => (1, town, worker),
            Outcome::Refunded { town, worker } => (2, town, worker),
            _ => return Err(Error::Shape),
        };
        Ok(Self {
            next: m.next,
            id,
            finished_at,
            kind,
            town,
            worker,
        })
    }
    fn encode(self, b: Binding) -> Vec<u8> {
        let mut v = b"MTQ1".to_vec();
        v.extend(b.side.to_le_bytes());
        v.extend(b.seed.to_le_bytes());
        v.extend(b.tick.to_le_bytes());
        v.extend(self.next.to_le_bytes());
        v.extend(self.id.to_le_bytes());
        v.extend(self.finished_at.to_le_bytes());
        v.push(self.kind);
        v.extend(self.town.to_le_bytes());
        v.extend(self.worker.to_le_bytes());
        v
    }
    fn decode(bytes: &[u8], b: Binding, c: &Civilizations) -> Result<Self, Error> {
        if bytes.len() != BYTES || &bytes[..4] != b"MTQ1" {
            return Err(Error::Shape);
        }
        if !supports_stage_side(b.side)
            || b.tick == u64::MAX
            || bytes[4..6] != b.side.to_le_bytes()
            || bytes[6..14] != b.seed.to_le_bytes()
            || bytes[14..22] != b.tick.to_le_bytes()
        {
            return Err(Error::Binding);
        }
        let u = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().expect("bounded row"));
        let t = Self {
            next: u(22),
            id: u(26),
            finished_at: u64::from_le_bytes(bytes[30..38].try_into().expect("bounded row")),
            kind: bytes[38],
            town: u(39),
            worker: u(43),
        };
        if !(1..=2).contains(&t.kind)
            || t.id == 0
            || t.id.checked_add(1) != Some(t.next)
            || t.finished_at == 0
            || t.finished_at > b.tick
            || t.town == 0
            || t.worker == 0
            || !c.towns().iter().any(|a| a.id == t.town)
            || t.encode(b) != bytes
        {
            return Err(Error::Shape);
        }
        // Historical workers need not still be alive or members of this
        // town. Independent live evidence, not occupancy, verifies identity.
        Ok(t)
    }
    fn detached(self) -> MigrationCustody {
        let Self {
            next,
            id,
            finished_at,
            kind,
            town,
            worker,
        } = self;
        let event = if kind == 1 {
            Outcome::Founded { town, worker }
        } else {
            Outcome::Refunded { town, worker }
        };
        MigrationCustody {
            additional: Vec::new(),
            next,
            active: None,
            last_terminal: Some((id, finished_at, event)),
        }
    }
}

struct Proof {
    abj: Vec<u8>,
    frame: Vec<u8>,
    world: Vec<u8>,
}
impl Proof {
    fn capture(live: &World, j: &Journal) -> Result<Self, Error> {
        let observed = Terminal::live(live.civilizations())?;
        let abj = j.encode();
        let (_, oracle) = Journal::reopen(&abj).map_err(|_| Error::Diverged)?;
        let world = live.canonical_bytes().map_err(|_| Error::Diverged)?;
        if oracle.canonical_bytes().map_err(|_| Error::Diverged)? != world
            || Terminal::live(oracle.civilizations())? != observed
        {
            return Err(Error::Diverged);
        }
        Ok(Self {
            abj,
            frame: observed.encode(bound(live)),
            world,
        })
    }
    fn cold(self, abj: &[u8], raw: &[u8]) -> Result<(Journal, World), Error> {
        if abj != self.abj || raw != self.frame {
            return Err(Error::Binding);
        }
        let (j, mut oracle) = Journal::reopen(abj).map_err(|_| Error::Diverged)?;
        let term = Terminal::decode(raw, bound(&oracle), oracle.civilizations())?;
        if Terminal::live(oracle.civilizations())? != term {
            return Err(Error::Diverged);
        }
        // Detached, already verified, disposable oracle. Nothing to do with
        // process startup, durable ownership, or a faster APK load path.
        oracle.civilizations.migration = term.detached();
        if oracle.canonical_bytes().map_err(|_| Error::Diverged)? != self.world {
            return Err(Error::Diverged);
        }
        Ok((j, oracle))
    }
}

#[test]
fn real_paid_cancellation_closes_then_restores_terminal_authority_only() {
    use eidolith::entropy::EntropyMaterial;
    use fixture::{edit, prepared, SITE};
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
        panic!("native paid charter missing");
    };
    assert!(matches!(Proof::capture(&live, &j), Err(Error::Unsupported)));
    j.commit(&mut live, Command::RecallMigrant(id)).unwrap();
    for _ in 0..12 {
        if live.migration_status().is_none() {
            break;
        }
        j.advance(&mut live).unwrap();
    }
    assert!(live.migration_status().is_none());
    let actual = Terminal::live(live.civilizations()).unwrap();
    assert_eq!(
        (actual.id, actual.kind, actual.town, actual.worker),
        (id, 2, 1, worker)
    );
    let p = Proof::capture(&live, &j).unwrap();
    let abj = j.encode();
    let frame = p.frame.clone();
    assert_eq!(
        Terminal::decode(&frame, bound(&live), live.civilizations()),
        Ok(actual)
    );
    let mut wrong = frame.clone();
    wrong[22] ^= 0x80;
    assert_eq!(
        Terminal::decode(&wrong, bound(&live), live.civilizations()),
        Err(Error::Shape)
    );
    assert_eq!(
        Terminal::decode(&frame[..46], bound(&live), live.civilizations()),
        Err(Error::Shape)
    );
    let (mut a, mut b) = Journal::reopen(&abj).unwrap();
    edit(&mut a, &mut b, 31, 31, Tool::Paint(EntropyMaterial::Stone));
    assert_ne!(a.encode(), abj);
    assert!(matches!(Proof::capture(&live, &a), Err(Error::Diverged)));
    assert!(matches!(
        Proof::capture(&live, &j).unwrap().cold(&a.encode(), &frame),
        Err(Error::Binding)
    ));
    assert!(matches!(
        Proof::capture(&live, &j).unwrap().cold(&abj, &wrong),
        Err(Error::Binding)
    ));
    let (mut q, mut cold) = p.cold(&abj, &frame).unwrap();
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        live.canonical_bytes().unwrap()
    );
    assert_eq!(cold.civilizations().towns(), live.civilizations().towns());
    assert_eq!(
        cold.civilizations().workers(),
        live.civilizations().workers()
    );
    assert!(j.commit(&mut live, Command::RecallMigrant(id)).is_err());
    assert!(q.commit(&mut cold, Command::RecallMigrant(id)).is_err());
    j.advance(&mut live).unwrap();
    q.advance(&mut cold).unwrap();
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        live.canonical_bytes().unwrap()
    );
    assert_eq!(cold.civilizations().towns(), live.civilizations().towns());
    assert!(crate::local_checkpoint_payload::capture_local_payload(&cold, &q).is_err());
    assert!(crate::staged_world_checkpoint::capture_staged_world(&cold).is_err());
}
