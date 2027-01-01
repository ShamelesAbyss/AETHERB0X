//! Detached route/custody proposal only. Future host retains the living
//! worker, account/escrow, cell semantics, founding and journal authority.
//! Observe only a host-committed step using the same simulation tick.

use std::collections::{BTreeMap, VecDeque};

use crate::civilizations::freezer::{fields, variants};

fields!(Charter {source, worker, origin, destination});
variants!(Phase {0=>Outbound, 1=>Returning});
fields!(MigrantRoute {charter, path, cursor, phase, waiting, revision});

pub type Tile = (u16, u16);
pub const MAX_EDGES: usize = 16;
const MAX_VISITED: usize = 384;
const OUTBOUND_WAIT: u8 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Charter {
    pub source: u32,
    pub worker: u32,
    /// Native source location where the worker actually starts and can return.
    pub origin: Tile,
    pub destination: Tile,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkerAt {
    pub worker: u32,
    pub tile: Tile,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Outbound,
    Returning,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Move { from: Tile, to: Tile },
    Wait,
    TurnBack,
    AtDestination,
    AtOrigin,
    Stranded,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RouteError {
    Binding,
    NoRoute,
    Stale,
    RevisionLimit,
}

/// Private decision token. No command acceptance or receipt is implied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Proposal {
    charter: Charter,
    revision: u64,
    position: Tile,
    action: Action,
}
impl Proposal {
    pub fn action(self) -> Action {
        self.action
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrantRoute {
    charter: Charter,
    path: Vec<Tile>,
    cursor: usize,
    phase: Phase,
    waiting: u8,
    revision: u64,
}

impl MigrantRoute {
    pub fn new(
        side: u16,
        charter: Charter,
        actual: WorkerAt,
        edge_ok: impl Fn(Tile, Tile) -> bool,
    ) -> Result<Self, RouteError> {
        let inside = |(x, y)| x < side && y < side;
        if charter.source == 0
            || charter.worker == 0
            || actual.worker != charter.worker
            || actual.tile != charter.origin
            || charter.origin == charter.destination
            || !inside(charter.origin)
            || !inside(charter.destination)
        {
            return Err(RouteError::Binding);
        }
        let path = search(side, charter.origin, charter.destination, edge_ok)
            .ok_or(RouteError::NoRoute)?;
        Ok(Self {
            charter,
            path,
            cursor: 0,
            phase: Phase::Outbound,
            waiting: 0,
            revision: 0,
        })
    }

    pub fn charter(&self) -> Charter {
        self.charter
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn path(&self) -> &[Tile] {
        &self.path
    }
    pub fn position(&self) -> Tile {
        self.path[self.cursor]
    }

    pub(super) fn state_counters(&self) -> (usize, u8, u64) {
        (self.cursor, self.waiting, self.revision)
    }

    /// Validate both ends of the *next* cardinal move via native callback.
    /// Endpoint admission also incorporates host stock / political predicates.
    /// A stationary stranded proposal preserves escrow and can be retried.
    pub fn plan(
        &self,
        worker: WorkerAt,
        destination_admissible: bool,
        origin_admissible: bool,
        recalled: bool,
        edge_ok: impl Fn(Tile, Tile) -> bool,
    ) -> Result<Proposal, RouteError> {
        let from = self.position();
        if worker.worker != self.charter.worker || worker.tile != from {
            return Err(RouteError::Binding);
        }
        let action = match self.phase {
            Phase::Outbound if recalled || !destination_admissible => Action::TurnBack,
            Phase::Outbound if self.cursor + 1 == self.path.len() => Action::AtDestination,
            Phase::Returning if self.cursor == 0 && origin_admissible => Action::AtOrigin,
            Phase::Returning if self.cursor == 0 => Action::Stranded,
            phase => {
                let index = match phase {
                    Phase::Outbound => self.cursor + 1,
                    Phase::Returning => self.cursor - 1,
                };
                let to = self.path[index];
                if edge_ok(from, to) {
                    Action::Move { from, to }
                } else if phase == Phase::Returning {
                    Action::Stranded
                } else if self.waiting >= OUTBOUND_WAIT {
                    Action::TurnBack
                } else {
                    Action::Wait
                }
            }
        };
        Ok(Proposal {
            charter: self.charter,
            revision: self.revision,
            position: from,
            action,
        })
    }

    /// Observe only a committed host movement or deliberate wait/turn. A
    /// proposed arrival is not observed as a transfer; host owns finalization
    /// and removes custody only on successful founding or full real refund.
    pub fn observe(&mut self, proposal: Proposal, actual: WorkerAt) -> Result<(), RouteError> {
        if proposal.revision != self.revision
            || proposal.position != self.position()
            || proposal.charter != self.charter
        {
            return Err(RouteError::Stale);
        }
        let expected = match proposal.action {
            Action::Move { from, to } => {
                let next = match self.phase {
                    Phase::Outbound => self.cursor.checked_add(1),
                    Phase::Returning => self.cursor.checked_sub(1),
                };
                if from != self.position() || next.and_then(|i| self.path.get(i)) != Some(&to) {
                    return Err(RouteError::Stale);
                }
                to
            }
            _ => self.position(),
        };
        if actual.worker != self.charter.worker || actual.tile != expected {
            return Err(RouteError::Binding);
        }
        if matches!(
            proposal.action,
            Action::AtDestination | Action::AtOrigin | Action::Stranded
        ) {
            return Ok(());
        }
        let next = self
            .revision
            .checked_add(1)
            .ok_or(RouteError::RevisionLimit)?;
        match proposal.action {
            Action::Move { .. } => {
                self.cursor = if self.phase == Phase::Outbound {
                    self.cursor + 1
                } else {
                    self.cursor - 1
                };
                self.waiting = 0;
            }
            Action::Wait => self.waiting += 1,
            Action::TurnBack => {
                self.phase = Phase::Returning;
                self.waiting = 0;
            }
            _ => unreachable!("nonmutating decisions handled above"),
        }
        self.revision = next;
        Ok(())
    }
}

fn search(
    side: u16,
    origin: Tile,
    target: Tile,
    edge_ok: impl Fn(Tile, Tile) -> bool,
) -> Option<Vec<Tile>> {
    let distance = u32::from(origin.0.abs_diff(target.0)) + u32::from(origin.1.abs_diff(target.1));
    if distance as usize > MAX_EDGES {
        return None;
    }
    let mut seen = BTreeMap::from([(origin, origin)]);
    let mut queue = VecDeque::from([(origin, 0usize)]);
    while let Some((at, steps)) = queue.pop_front() {
        if at == target {
            let mut p = at;
            let mut path = vec![p];
            while p != origin {
                p = *seen.get(&p)?;
                path.push(p);
            }
            path.reverse();
            return Some(path);
        }
        if steps == MAX_EDGES {
            continue;
        }
        for (dx, dy) in [(0i16, -1i16), (-1, 0), (1, 0), (0, 1)] {
            let Some(to) = at.0.checked_add_signed(dx).zip(at.1.checked_add_signed(dy)) else {
                continue;
            };
            if to.0 >= side
                || to.1 >= side
                || seen.len() == MAX_VISITED
                || seen.contains_key(&to)
                || !edge_ok(at, to)
            {
                continue;
            }
            seen.insert(to, at);
            queue.push_back((to, steps + 1));
        }
    }
    None
}

#[cfg(test)]
pub(crate) use restore_route as restore_fixture_route;

// Validate a path structurally. The next edge may now be flooded.
pub(crate) fn restore_route(
    side: u16,
    charter: Charter,
    path: Vec<Tile>,
    cursor: usize,
    phase: Phase,
    waiting: u8,
    revision: u64,
) -> Result<MigrantRoute, RouteError> {
    use std::collections::BTreeSet;
    if !(2..=MAX_EDGES + 1).contains(&path.len())
        || charter.source == 0
        || charter.worker == 0
        || cursor >= path.len()
        || path.first() != Some(&charter.origin)
        || path.last() != Some(&charter.destination)
        || path.iter().any(|&(x, y)| x >= side || y >= side)
        || path.iter().collect::<BTreeSet<_>>().len() != path.len()
        || path
            .windows(2)
            .any(|p| u32::from(p[0].0.abs_diff(p[1].0)) + u32::from(p[0].1.abs_diff(p[1].1)) != 1)
        || waiting > OUTBOUND_WAIT
        || (phase == Phase::Returning && waiting != 0)
        || revision < (cursor as u64) + u64::from(waiting) + u64::from(phase == Phase::Returning)
    {
        return Err(RouteError::Binding);
    }
    Ok(MigrantRoute {
        charter,
        path,
        cursor,
        phase,
        waiting,
        revision,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const CHARTER: Charter = Charter {
        source: 3,
        worker: 17,
        origin: (251, 255),
        destination: (255, 255),
    };
    fn worker(tile: Tile) -> WorkerAt {
        WorkerAt { worker: 17, tile }
    }
    fn line(a: Tile, b: Tile) -> bool {
        a.1 == 255 && b.1 == 255
    }
    fn planned(route: &MigrantRoute, allow: bool) -> Proposal {
        route
            .plan(worker(route.position()), true, true, false, |_, _| allow)
            .unwrap()
    }

    #[test]
    fn cardinal_far_edge_and_exact_native_actor_confirmation() {
        let mut route = MigrantRoute::new(256, CHARTER, worker(CHARTER.origin), line).unwrap();
        assert_eq!(route.charter(), CHARTER);
        assert_eq!(
            route.path(),
            &[(251, 255), (252, 255), (253, 255), (254, 255), (255, 255)]
        );
        let first = planned(&route, true);
        assert_eq!(
            route.observe(first, worker(CHARTER.origin)),
            Err(RouteError::Binding)
        );
        assert_eq!(route.position(), CHARTER.origin);
        assert_eq!(
            route.observe(
                first,
                WorkerAt {
                    worker: 99,
                    tile: (252, 255)
                }
            ),
            Err(RouteError::Binding)
        );
        route.observe(first, worker((252, 255))).unwrap();
        assert_eq!(
            route.observe(first, worker((252, 255))),
            Err(RouteError::Stale)
        );
        for x in 253..=255 {
            let p = planned(&route, true);
            route.observe(p, worker((x, 255))).unwrap();
        }
        let arrived = planned(&route, true);
        assert_eq!(arrived.action(), Action::AtDestination);
        let before = route.clone();
        route.observe(arrived, worker(CHARTER.destination)).unwrap();
        assert_eq!(route, before);
        assert_eq!(
            route
                .plan(worker(CHARTER.destination), false, true, false, line)
                .unwrap()
                .action(),
            Action::TurnBack
        );
    }

    #[test]
    fn flood_waits_then_returns_and_refund_is_never_reported() {
        let mut route = MigrantRoute::new(256, CHARTER, worker(CHARTER.origin), line).unwrap();
        route
            .observe(planned(&route, true), worker((252, 255)))
            .unwrap();
        for _ in 0..OUTBOUND_WAIT {
            let w = planned(&route, false);
            assert_eq!(w.action(), Action::Wait);
            route.observe(w, worker((252, 255))).unwrap();
        }
        let turn = planned(&route, false);
        assert_eq!(turn.action(), Action::TurnBack);
        route.observe(turn, worker((252, 255))).unwrap();
        assert_eq!(route.phase(), Phase::Returning);
        let blocked = planned(&route, false);
        assert_eq!(blocked.action(), Action::Stranded);
        let before = route.clone();
        route.observe(blocked, worker((252, 255))).unwrap();
        assert_eq!(route, before);
        route
            .observe(planned(&route, true), worker(CHARTER.origin))
            .unwrap();
        assert_eq!(
            route
                .plan(worker(CHARTER.origin), false, false, false, line)
                .unwrap()
                .action(),
            Action::Stranded
        );
        let at_home = planned(&route, true);
        assert_eq!(at_home.action(), Action::AtOrigin);
        route.observe(at_home, worker(CHARTER.origin)).unwrap();
        assert_eq!(route.phase(), Phase::Returning); // never pays/releases
    }

    #[test]
    fn no_route_or_wrong_worker_or_far_endpoint_never_reserves() {
        assert!(matches!(
            MigrantRoute::new(256, CHARTER, worker(CHARTER.origin), |_, _| false),
            Err(RouteError::NoRoute)
        ));
        assert!(matches!(
            MigrantRoute::new(255, CHARTER, worker(CHARTER.origin), line),
            Err(RouteError::Binding)
        ));
        assert!(matches!(
            MigrantRoute::new(
                256,
                CHARTER,
                WorkerAt {
                    worker: 4,
                    ..worker(CHARTER.origin)
                },
                line
            ),
            Err(RouteError::Binding)
        ));
        let far = Charter {
            destination: (200, 255),
            ..CHARTER
        };
        assert!(matches!(
            MigrantRoute::new(256, far, worker(CHARTER.origin), line),
            Err(RouteError::NoRoute)
        ));
    }
}
