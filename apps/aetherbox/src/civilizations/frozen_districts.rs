//! Check paid sites, occupancy, worker loads and the road index before these
//! private collections can be used for unchecked gameplay indexing.
use super::*;
use crate::civilizations::freezer::{fields, variants};

variants!(CivicRole {0=>Gather, 1=>Build, 2=>Tend, 3=>Deliver, 4=>Rest});
variants!(CivicSupply {0=>Reserved {store}, 1=>Carried {worker}, 2=>OnSite, 3=>Lost});
variants!(CivicBuildingKind {0=>Hall, 1=>House});
fields!(CivicTask {
    role,
    job,
    target,
    units
});
fields!(CivicFreight {
    collected,
    delivered,
    lost
});
fields!(CivicBuilding {
    town,
    x,
    y,
    kind,
    stage,
    ordinal
});
fields!(HouseholdBed {
    building,
    entered,
    born,
    moved_in
});
fields!(CivicField {
    town,
    x,
    y,
    growth,
    last_harvest
});
fields!(CivicLane {
    town,
    from,
    to,
    passes
});
fields!(District {
    population,
    hall_beds,
    incoming,
    homes,
    farms,
    project,
    supply
});
fields!(Frontier {
    beds,
    occupancy,
    tasks,
    freight,
    buildings,
    fields,
    lanes,
    claimed,
    districts,
    edges
});

impl Frontier {
    pub(in crate::civilizations) fn validate_checkpoint(
        &self,
        c: &Civilizations,
        forged: bool,
    ) -> Option<()> {
        // A founding hall keeps its original beds as people move or die.
        // Only Worldforge admits six- and seven-person founding parties.
        let hall_limit = if forged { 7 } else { 5 };
        let n = c.towns.len();
        let inside = |(x, y): Tile| x < c.side && y < c.side;
        if self.districts.len() != n
            || self.beds.len() != c.workers.len()
            || self.buildings.len() != self.occupancy.len()
            || self.lanes.len() != self.edges.len()
            || self.fields.len() + self.buildings.len() != self.claimed.len()
            || self.claimed.len() > usize::from(c.side).pow(2)
        {
            return None;
        }
        let mut residents = vec![0usize; n];
        let mut occupancy = vec![0u8; self.buildings.len()];
        let mut incoming = vec![[0u16; 3]; n];
        let mut task_count = 0;
        for w in &c.workers {
            let bed = self.beds.get(&w.id)?;
            let building = self.buildings.get(bed.building)?;
            if building.town != w.town
                || building.stage.is_some()
                || bed.entered > bed.moved_in
                || bed.moved_in > c.tick
            {
                return None;
            }
            occupancy[bed.building] = occupancy[bed.building].checked_add(1)?;
            let i = w.town as usize - 1;
            residents[i] += 1;
            if let Some(task) = self.tasks.get(&w.id) {
                task_count += 1;
                if !inside(task.target) {
                    return None;
                }
                if task.units != 0 {
                    if task.role != CivicRole::Deliver {
                        return None;
                    }
                    let bin = incoming[i].get_mut(task.job as usize)?;
                    *bin = bin.checked_add(task.units)?;
                }
            }
        }
        if occupancy != self.occupancy || task_count != self.tasks.len() {
            return None;
        }
        for (i, tally) in self.freight.iter().enumerate() {
            let loads = incoming.iter().map(|v| u64::from(v[i])).sum::<u64>();
            if tally
                .collected
                .checked_sub(tally.delivered)?
                .checked_sub(tally.lost)?
                != loads
            {
                return None;
            }
        }
        let mut seen = vec![false; usize::from(c.side).pow(2)];
        let mut lot = |p: Tile| {
            inside(p)
                && self.claimed.contains(&p)
                && !std::mem::replace(
                    &mut seen[usize::from(p.1) * usize::from(c.side) + usize::from(p.0)],
                    true,
                )
        };
        for (i, d) in self.districts.iter().enumerate() {
            let t = c.towns[i];
            if d.population != residents[i]
                || t.residents != d.population.min(255) as u8
                || d.incoming != incoming[i]
                || d.homes.is_empty()
                || !(4..=hall_limit).contains(&d.hall_beds)
                || d.supply.is_some() != d.project.is_some()
                || d.project.is_some() != c.construction[i].is_some()
            {
                return None;
            }
            for (ordinal, &index) in d.homes.iter().enumerate() {
                let b = self.buildings.get(index)?;
                if b.town != t.id
                    || b.ordinal as usize != ordinal
                    || b.stage.is_some()
                    || !lot((b.x, b.y))
                    || (ordinal == 0
                        && (b.kind != CivicBuildingKind::Hall || (b.x, b.y) != (t.x, t.y)))
                    || (ordinal > 0 && b.kind != CivicBuildingKind::House)
                    || occupancy[index] as usize > if ordinal == 0 { d.hall_beds } else { 4 }
                {
                    return None;
                }
            }
            if let Some(index) = d.project {
                let p = self.buildings.get(index)?;
                if p.town != t.id
                    || p.stage.is_none()
                    || p.kind != CivicBuildingKind::House
                    || !lot((p.x, p.y))
                {
                    return None;
                }
                match d.supply? {
                    CivicSupply::Reserved { store } if !inside(store) => return None,
                    CivicSupply::Carried { worker }
                        if self.buildings.get(self.beds.get(&worker)?.building)?.town != t.id =>
                    {
                        return None
                    }
                    _ => {}
                }
            }
            for &index in &d.farms {
                let field = self.fields.get(index)?;
                if field.town != t.id || field.last_harvest > c.tick || !lot((field.x, field.y)) {
                    return None;
                }
            }
        }
        if seen.into_iter().filter(|&b| b).count() != self.claimed.len() {
            return None;
        }
        for (i, lane) in self.lanes.iter().enumerate() {
            if !inside(lane.from)
                || !inside(lane.to)
                || lane.from >= lane.to
                || lane.town == 0
                || lane.town as usize > n
                || self.edges.get(&(lane.from, lane.to)) != Some(&i)
            {
                return None;
            }
        }
        Some(())
    }
}
