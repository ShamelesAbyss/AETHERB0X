// SPDX-License-Identifier: Apache-2.0
//! Deterministic survey of reachable lots. Existing worlds keep the original
//! first-fit street grid. Nothing here commits payment or reserves a lot.
use super::*;
use crate::dominion::Plan;

impl Frontier {
    pub(super) fn next_lot(
        &self,
        t: Town,
        side: u16,
        field: bool,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
        plan: Option<&Plan>,
    ) -> Option<Tile> {
        let Some(plan) = plan else {
            return self.lot(t, side, field, terrain);
        };
        let home = (t.x, t.y);
        let mut seen = BTreeSet::from([home]);
        let mut queue = VecDeque::from([home]);
        let mut best = None;
        while let Some(p) = queue.pop_front() {
            let Some(origin) = terrain(p.0, p.1) else {
                continue;
            };
            for q in neighbors(p, side) {
                let radius = distance(q, home);
                if radius > u32::from(t.radius) + 3 || seen.contains(&q) || !plan.buildable(t.id, q)
                {
                    continue;
                }
                let Some(c) = terrain(q.0, q.1).filter(|c| ground(c, t.culture.traits())) else {
                    continue;
                };
                if c.elevation_cm > 340 || c.elevation_cm.abs_diff(origin.elevation_cm) > 100 {
                    continue;
                }
                seen.insert(q);
                queue.push_back(q);
                // Keep the four approaches to the hall open. A woodland
                // passage can lead to a clearing but is never a house lot.
                if radius < 2
                    || self.claimed.contains(&q)
                    || c.vegetation_mu >= 720
                    || (field && !arable(&c))
                {
                    continue;
                }
                let mut neighbors_built = 0u32;
                let mut traffic = 0;
                let mut relief = 0;
                for n in neighbors(q, side) {
                    neighbors_built += u32::from(self.claimed.contains(&n));
                    if let Some(index) = self.edges.get(&(q.min(n), q.max(n))) {
                        traffic = traffic.max(self.lanes[*index].passes);
                    }
                    if let Some(a) = terrain(n.0, n.1) {
                        relief = relief.max(c.elevation_cm.abs_diff(a.elevation_cm));
                    }
                }
                if neighbors_built >= 3 || relief > 160 {
                    continue;
                }
                let score = if field {
                    // Prefer watered, level sites along the agricultural fringe.
                    // A rocky peninsula can still support a nearer garden.
                    110 * u32::from(radius < 3)
                        + radius.abs_diff(4) * 9
                        + neighbors_built * 16
                        + u32::from(400u16.saturating_sub(c.soil_moisture_mu)) / 12
                        + relief / 4
                } else {
                    // Build near an existing lane, leaving courtyards between
                    // neighborhoods. Preserve the heaviest through routes.
                    radius * 8
                        + neighbors_built.abs_diff(1) * 6
                        + u32::from(traffic == 0) * 8
                        + u32::from(traffic > 12) * 22
                        + relief / 8
                        + u32::from(c.vegetation_mu) / 60
                };
                let variation = (u32::from(q.0) * 31 ^ u32::from(q.1) * 53 ^ t.id) % 13;
                let key = (score + variation, q);
                if best.map_or(true, |prior| key < prior) {
                    best = Some(key);
                }
            }
        }
        best.map(|(_, p)| p)
    }

    pub(super) fn can_grow(
        &self,
        i: usize,
        t: Town,
        tick: u64,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> bool {
        let district = &self.districts[i];
        let n = district.population;
        // More people require a larger reserve between harvests. Stagger
        // births across different halls instead of a synchronized surge.
        let seasons = 2 + (n / 14) as u64;
        if (tick / 8 + u64::from(t.id)) % seasons != 0 || usize::from(t.food) < 3 * n + 8 {
            return false;
        }
        let productive = district
            .farms
            .iter()
            .filter(|&&i| {
                let b = self.fields[i];
                terrain(b.x, b.y).is_some_and(|c| ground(&c, t.culture.traits()) && arable(&c))
            })
            .count();
        // Small foraging camps can mature on gathered food. Each productive
        // outlying field expands the local carrying capacity without a ceiling.
        n < 6 + productive * 10
    }
}
