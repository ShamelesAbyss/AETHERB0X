use super::*;
use crate::civilizations::freezer::{fields, Reader, Wire};

fields!(Lease {
    id,
    route,
    launched_at,
    last_tick,
    food,
    wood,
    quarantined,
    recalled,
    waiting_or_held
});
fields!(MigrationCustody {
    next,
    active,
    additional,
    last_terminal
});

impl Wire for Outcome {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Advanced(tile) => {
                out.push(0);
                tile.put(out);
            }
            Self::Waiting => out.push(1),
            Self::Returning => out.push(2),
            Self::Held => out.push(3),
            Self::Founded { town, worker } => {
                out.push(4);
                town.put(out);
                worker.put(out);
            }
            Self::Refunded { town, worker } => {
                out.push(5);
                town.put(out);
                worker.put(out);
            }
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Some(match u8::get(r)? {
            0 => Self::Advanced(Wire::get(r)?),
            1 => Self::Waiting,
            2 => Self::Returning,
            3 => Self::Held,
            4 => Self::Founded {
                town: Wire::get(r)?,
                worker: Wire::get(r)?,
            },
            5 => Self::Refunded {
                town: Wire::get(r)?,
                worker: Wire::get(r)?,
            },
            _ => return None,
        })
    }
}
impl MigrationCustody {
    pub(in crate::civilizations) fn validate_checkpoint(&self, c: &Civilizations) -> Option<()> {
        if self.next == 0 || (self.active.is_none() && !self.additional.is_empty()) {
            return None;
        }
        let mut prior = 0;
        for lease in self.leases() {
            let route = &lease.route;
            let charter = route.charter();
            let (cursor, waiting, revision) = route.state_counters();
            if route.path().len() > crate::migrant_route::MAX_EDGES + 1 {
                return None;
            }
            // Use the same structural binding as the historical migration
            // tests. Live flood and fire may have changed the route terrain.
            crate::migrant_route::restore_route(
                c.side,
                charter,
                route.path().to_vec(),
                cursor,
                route.phase(),
                waiting,
                revision,
            )
            .ok()?;
            if lease.id <= prior
                || lease.id >= self.next
                || lease.launched_at > lease.last_tick
                || lease.last_tick > c.tick
                || charter.source as usize > c.towns.len()
                || charter.worker >= c.next_id
                || lease.food != MIGRATION_FOOD
                || lease.wood != MIGRATION_WOOD
            {
                return None;
            }
            prior = lease.id;
        }
        if let Some((id, at, result)) = self.last_terminal {
            if id == 0
                || id >= self.next
                || at > c.tick
                || !matches!(result, Outcome::Founded { .. } | Outcome::Refunded { .. })
            {
                return None;
            }
        }
        Some(())
    }
}
