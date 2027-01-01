use super::*;
use crate::civilizations::freezer::{fields, variants};

variants!(CampaignPhase {0=>Muster, 1=>March, 2=>Hold, 3=>Return});
fields!(Campaign {
    origin,
    target,
    ruler,
    objective,
    cause,
    ordered,
    phase,
    roster,
    food,
    first_contact,
    mustered,
    route,
    cursor,
    stalled
});
fields!(Councils {
    totals,
    peaceful,
    contacts,
    claims,
    armies,
    roles,
    cooldown,
    orders,
    finishes
});

impl Councils {
    pub(in crate::civilizations) fn validate_checkpoint(&self, c: &Civilizations) -> Option<()> {
        let town = |id: u32| id > 0 && id as usize <= c.towns.len();
        let worker = |id: u32| id > 0 && id < c.next_id;
        if self
            .contacts
            .iter()
            .chain(self.claims.keys())
            .chain(self.cooldown.keys())
            .any(|&(a, b)| a >= b || !town(a) || !town(b))
            || self
                .roles
                .iter()
                .any(|(&id, &(target, _))| !worker(id) || !town(target))
            || self.finishes > self.orders
        {
            return None;
        }
        // A casualty can remain on the muster list until the next march.
        // Keep the recorded identifiers instead of pruning the roster.
        for a in &self.armies {
            if !town(a.origin)
                || !town(a.target)
                || a.target == a.origin
                || !worker(a.ruler)
                || a.cursor >= a.route.len()
                || a.ordered > c.tick
                || a.first_contact.is_some_and(|tick| tick > c.tick)
                || a.roster.iter().any(|&id| !worker(id))
                || a.roster.len() > a.mustered
                || a.mustered > usize::from(u8::MAX)
                || a.route.iter().any(|&(x, y)| x >= c.side || y >= c.side)
                || a.objective.0 >= c.side
                || a.objective.1 >= c.side
            {
                return None;
            }
        }
        Some(())
    }
}
