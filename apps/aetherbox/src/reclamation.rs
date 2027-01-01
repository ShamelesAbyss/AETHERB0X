// SPDX-License-Identifier: Apache-2.0
//! Paid recovery after a local monster's defeat. Only an opted-in host
//! calls this survey. Replays execute the recorded commands directly.
use crate::{
    calamities::{CalamityKind, Encounter, ReceiptKind},
    civilizations::{
        worker_name, Accord, CivicRole, MaritimeKind, Town, VoyagePurpose, SUPPLY_FOOD,
        VOYAGE_FOOD, VOYAGE_WOOD,
    },
    journal::{Command, Journal, Receipt},
    World,
};
use eidolith::{boss_engine::BossActionState, entropy::EntropyMaterial};

#[cfg(test)]
#[path = "reclamation/tests.rs"]
mod tests;

const WINDOW: u64 = 48;
const MEETING: u64 = 8;
const MAX_TOWNS: usize = 6;
const MAX_ROUTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Provision {
        origin: u32,
        passenger: u32,
    },
    Sow {
        plot: u64,
        tile: (u16, u16),
        worker: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub tick: u64,
    pub boss: u32,
    pub kind: CalamityKind,
    pub defeated: u64,
    pub town: u32,
    pub work: Work,
}

impl Recovery {
    /// Dispatch and planting have receipts. No promise of delivery or yield.
    pub fn describe(&self, w: &World) -> String {
        let name = |id| w.town_name(id).unwrap_or_else(|| format!("Town {id}"));
        let resident = |id, town| {
            w.civilizations()
                .towns()
                .iter()
                .find(|t| t.id == town)
                .map(|t| worker_name(id, t.culture))
                .unwrap_or_else(|| format!("Worker {id}"))
        };
        let place = name(self.town);
        let beast = self.kind.label();
        match self.work {
            Work::Provision { origin, passenger } => format!(
                "After {beast} fell, {} sailed from {} with {SUPPLY_FOOD} food for {place}.",
                resident(passenger, origin),
                name(origin)
            ),
            Work::Sow {
                tile: (x, y),
                worker,
                ..
            } => {
                let mut note = format!(
                    "After {beast} fell, {place} spent 2 food on seed for a field at ({x}, {y})."
                );
                if let Some(id) = worker {
                    note.push_str(&format!(" {} will tend it.", resident(id, self.town)));
                }
                note
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Settlement {
    town: Town,
    people: usize,
    boss: u32,
    kind: CalamityKind,
    defeated: u64,
}

fn distance(t: Town, e: &Encounter) -> u16 {
    t.x.abs_diff(e.boss.x.floor() as u16) + t.y.abs_diff(e.boss.y.floor() as u16)
}

fn still_threatened(w: &World, t: Town) -> bool {
    w.calamities().encounters().iter().any(|e| {
        e.boss.action_state != BossActionState::Defeated
            && e.boss.hp > 0.0
            && e.boss.parts.iter().any(|p| {
                !p.broken
                    && t.x.abs_diff(p.world_x.floor() as u16)
                        + t.y.abs_diff(p.world_y.floor() as u16)
                        <= u16::from(t.radius.min(6)) + 6
            })
    })
}

fn affected(w: &World) -> Vec<Settlement> {
    let c = w.civilizations();
    let calamities = w.calamities();
    // Fail closed if the location or its matching history has aged out.
    let defeats: Vec<_> = calamities
        .receipts()
        .rev()
        .filter(|r| {
            r.kind == ReceiptKind::Defeated
                && (1..=WINDOW).contains(&w.tick().saturating_sub(r.tick))
        })
        .filter_map(|r| {
            calamities
                .encounters()
                .iter()
                .find(|e| e.boss.id == r.boss && e.boss.action_state == BossActionState::Defeated)
                .map(|e| (r.tick, e))
        })
        .collect();
    if defeats.is_empty() {
        return vec![];
    }
    let mut towns = Vec::new();
    for &t in c.towns() {
        let Some(&(defeated, beast)) = defeats
            .iter()
            .find(|(_, e)| distance(t, e) <= u16::from(t.radius.min(4)) + 4)
        else {
            continue;
        };
        let people = c.population(t.id);
        // A paid plot in the affected district closes this meeting even
        // after a same-tick restart. Unrelated valley planting elsewhere
        // should not prevent the launch of a relief ship.
        if w.crops().is_some_and(|r| {
            r.plots()
                .iter()
                .any(|p| p.planted_tick() == w.tick() && p.town() == t.id)
        }) {
            return vec![];
        }
        // A new colony cannot claim a predecessor's disaster. At least one
        // surviving resident must have lived here at the time of the defeat.
        if people == 0
            || usize::from(t.food) >= people * 4
            || c.leader(t.id).is_none()
            || still_threatened(w, t)
            || !c.workers().iter().any(|a| {
                a.town == t.id
                    && a.hp > 0
                    && c.address(a.id).is_some_and(|h| h.moved_in <= defeated)
            })
            || w.farmhand(t.id).is_some()
            || w.crops()
                .is_some_and(|r| r.plots().iter().any(|p| p.town() == t.id))
            || w.crop_receipts()
                .any(|r| r.town == t.id && r.tick >= defeated)
            || c.maritime_events().any(|e| {
                e.destination == t.id && e.purpose == VoyagePurpose::Supply && e.tick >= defeated
            })
            || c.voyages()
                .iter()
                .any(|v| v.destination == t.id && v.purpose == VoyagePurpose::Supply)
        {
            continue;
        }
        towns.push(Settlement {
            town: t,
            people,
            boss: beast.boss.id,
            kind: beast.kind,
            defeated,
        });
    }
    towns.sort_unstable_by_key(|s| {
        (
            usize::from(s.town.food) * 100 / s.people,
            s.defeated,
            s.town.id,
        )
    });
    towns.truncate(MAX_TOWNS);
    towns
}

fn ship(w: &World, s: Settlement, checks: &mut usize) -> Option<(u32, u32)> {
    let c = w.civilizations();
    let mut donors: Vec<_> = c
        .towns()
        .iter()
        .filter_map(|&t| {
            let range = s.town.x.abs_diff(t.x) + s.town.y.abs_diff(t.y);
            let n = c.population(t.id);
            (range <= 32
                && n >= 2
                && t.id != s.town.id
                && c.accord(t.id, s.town.id) == Some(Accord::Alliance)
                && t.wood >= VOYAGE_WOOD
                && usize::from(t.food.saturating_sub(VOYAGE_FOOD + SUPPLY_FOOD)) >= n * 4
                && !still_threatened(w, t)
                && c.leader(t.id).is_some())
            .then_some((range, t.id))
        })
        .collect();
    donors.sort_unstable();
    for (_, source) in donors {
        *checks = checks.checked_sub(1)?;
        let plan = w.voyage_preview(source, s.town.id, VoyagePurpose::Supply);
        if let Some(worker) = plan.passenger {
            if !w.farmhand(source).is_some_and(|o| o.worker == worker)
                && !w.civic_rendezvous.is_some_and(|o| o.worker == worker)
            {
                return Some((source, worker));
            }
        }
    }
    None
}

fn garden(w: &World, t: Town) -> Option<(u16, u16)> {
    let c = w.civilizations();
    if w.age().weather().daylight_permille < 190 {
        return None;
    }
    let help: Vec<_> = c
        .workers()
        .iter()
        .filter(|a| {
            a.town == t.id
                && a.hp > 0
                && a.x.abs_diff(t.x) <= 6
                && a.y.abs_diff(t.y) <= 6
                && !c.worker_away(a.id)
        })
        .collect();
    if help.is_empty() {
        return None;
    }
    let mut choices = Vec::new();
    let radius = u16::from(t.radius.min(5));
    for y in t.y.saturating_sub(radius)..=t.y.saturating_add(radius).min(w.side() - 1) {
        for x in t.x.saturating_sub(radius)..=t.x.saturating_add(radius).min(w.side() - 1) {
            let range = t.x.abs_diff(x) + t.y.abs_diff(y);
            if range > radius || c.owner_at(x, y) != Some(t.id) {
                continue;
            }
            let Some(cell) = w.cell(x, y) else {
                continue;
            };
            if cell.material != EntropyMaterial::Soil
                || cell.water_mu >= 32
                || cell.soil_moisture_mu < 120
                || cell.influence_fields[3] > 200
                || cell.burning
                || cell.ice_mu != 0
                || cell.lava_mu != 0
                || !(30..=410).contains(&cell.temp_d10)
                || c.buildings().iter().any(|b| (b.x, b.y) == (x, y))
                || c.fields().iter().any(|b| (b.x, b.y) == (x, y))
                || w.crops()
                    .is_some_and(|r| r.plots().iter().any(|p| p.tile() == (x, y)))
            {
                continue;
            }
            // Mirror the native farmhand tie-break. Never redirect a builder,
            // a hauler with cargo or somebody due at a migration council.
            let (&a, steps) = help
                .iter()
                .map(|a| (*a, a.x.abs_diff(x) + a.y.abs_diff(y)))
                .min_by_key(|(a, d)| (*d, a.id))?;
            if steps > 6
                || a.hp < 50
                || c.is_hauling(a.id)
                || c.task(a.id).is_some_and(|d| d.role == CivicRole::Build)
                || w.civic_rendezvous.is_some_and(|o| o.worker == a.id)
            {
                continue;
            }
            choices.push((cell.soil_moisture_mu < 260, steps, range, x, y));
        }
    }
    choices.into_iter().min().map(|(_, _, _, x, y)| (x, y))
}

/// Invoke inside the host's listening gate. One project per meeting.
/// A failed planting loses its seed. Only an actual returning ship can
/// reclaim undelivered cargo, under the ordinary voyage rules.
pub fn respond(w: &mut World, j: &mut Journal) -> Option<Recovery> {
    let tick = w.tick();
    if !w.is_frontier()
        || w.civilizations().peaceful()
        || tick != j.tick()
        || tick % MEETING != 0
        || w.calamities().encounters().is_empty()
        || w.civilizations().maritime_events().any(|e| {
            e.tick == tick && e.kind == MaritimeKind::Launched && e.purpose == VoyagePurpose::Supply
        })
    {
        return None;
    }
    let mut checks = MAX_ROUTES;
    for s in affected(w) {
        let town = s.town.id;
        let work = if usize::from(s.town.food) < s.people + 6 {
            // Even the seed payment would eat into the town's reserve.
            let Some((origin, passenger)) = ship(w, s, &mut checks) else {
                continue;
            };
            j.commit(
                w,
                Command::Supply {
                    origin,
                    destination: town,
                },
            )
            .ok()?;
            Work::Provision { origin, passenger }
        } else {
            let Some((x, y)) = garden(w, s.town) else {
                continue;
            };
            let Receipt::CropPlanted(plot) = j.commit(w, Command::PlantCrop { town, x, y }).ok()?
            else {
                return None;
            };
            // Planting is a complete command. If a full journal prevents
            // assignment, report just the live, paid plot. No fake farmer.
            let worker = match j.commit(w, Command::AssignFarmhand(plot)) {
                Ok(Receipt::FarmhandAssigned { order, .. }) => Some(order.worker),
                _ => None,
            };
            Work::Sow {
                plot,
                tile: (x, y),
                worker,
            }
        };
        return Some(Recovery {
            tick,
            boss: s.boss,
            kind: s.kind,
            defeated: s.defeated,
            town,
            work,
        });
    }
    None
}
