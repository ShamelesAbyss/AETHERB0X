// SPDX-License-Identifier: Apache-2.0
//! A read-only experiment in the geography of an inherited pattern.
//! A person's first recorded guardian passes on the household's oldest
//! stitch. Neither a shared settlement, a surname nor a similar design makes
//! someone a carrier. This interpretation adds no events to the simulation.

use crate::{
    chronicle::TICKS_PER_YEAR,
    kinship::{FamilyChange, FamilyEvent, Resident},
    World,
};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Includes former carriers. Generations start at one, even when a person
/// was born without a recorded guardian and starts an independent line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Carrier {
    pub person: Resident,
    pub root: u32,
    pub generation: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalTradition {
    /// Current carriers by worker number, including those who arrived later.
    pub living: Vec<u32>,
    /// All recorded adoptions into this line in this town, including people
    /// now elsewhere or lost. Reconstructed even after the event log rolls.
    pub taught: u32,
    /// Living carriers here who were adopted into this line in this town.
    pub local_learners: u32,
    /// Most recent retained departure or loss. Only describes this household.
    pub last_exit: Option<FamilyEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tradition {
    pub root: u32,
    /// Decorative name of the root's loom stitch. Different lines may match.
    pub motif: &'static str,
    /// Zero means the entire line has died out.
    pub deepest_living: u32,
    /// Includes places where the pattern is no longer carried.
    pub towns: BTreeMap<u32, LocalTradition>,
    /// Witnessed adoptions, moves and losses in event order. No office changes.
    pub events: Vec<FamilyEvent>,
}

impl Tradition {
    pub fn living_towns(&self) -> usize {
        self.towns.values().filter(|t| !t.living.is_empty()).count()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedCustoms {
    /// Truncated history can miss intermediate stops and past departures.
    /// Living carriers, origins and guardian links remain complete.
    pub omitted_events: u32,
    pub carriers: BTreeMap<u32, Carrier>,
    /// Keyed by the oldest recorded guardian's worker number.
    pub traditions: BTreeMap<u32, Tradition>,
}

impl World {
    /// Trace family customs without advancing the world or touching the journal.
    pub fn carried_customs(&self) -> Option<CarriedCustoms> {
        let (omitted, history) = self.family_history()?;
        trace(self.families()?, omitted, history.iter().copied())
    }
}

// Match WovenBand's sign, which uses the one-based civic year. Motifs are
// decoration only. Never collapse two households that share a design.
fn motif(p: &Resident) -> &'static str {
    let year = 1 + p.entered / TICKS_PER_YEAR;
    let i = (u64::from(p.id) + 3 * u64::from(p.origin) + 5 * year) % 8;
    [
        "Fir", "Dawn", "Swallow", "Boat", "Flame", "Wheat", "Star", "Moon",
    ][i as usize]
}

fn trace(
    people: Vec<Resident>,
    omitted_events: u32,
    history: impl Iterator<Item = FamilyEvent>,
) -> Option<CarriedCustoms> {
    let mut carriers = BTreeMap::<u32, Carrier>::new();
    let mut traditions = BTreeMap::<u32, Tradition>::new();
    // The register supplies guardians before wards. Cache the root and depth
    // once per person instead of walking each lineage back to its founder.
    for p in people {
        let (root, generation) = if let Some(id) = p.guardian {
            let parent = carriers.get(&id)?;
            (parent.root, parent.generation + 1)
        } else {
            (p.id, 1)
        };
        let line = traditions.entry(root).or_insert_with(|| Tradition {
            root,
            motif: motif(&p),
            deepest_living: 0,
            towns: BTreeMap::new(),
            events: Vec::new(),
        });
        let origin = line.towns.entry(p.origin).or_default();
        if p.guardian.is_some() {
            origin.taught += 1;
        }
        if let Some(home) = p.home {
            line.deepest_living = line.deepest_living.max(generation);
            let town = line.towns.entry(home).or_default();
            town.living.push(p.id);
            if p.guardian.is_some() && home == p.origin {
                town.local_learners += 1;
            }
        }
        carriers.insert(
            p.id,
            Carrier {
                person: p,
                root,
                generation,
            },
        );
    }
    for event in history {
        let (id, exit) = match event.change {
            FamilyChange::Birth {
                resident,
                guardian: Some(_),
            } => (resident, None),
            FamilyChange::Founded { resident, from } | FamilyChange::Landed { resident, from } => {
                (resident, Some(from))
            }
            FamilyChange::Loss { resident } => (resident, Some(event.town)),
            FamilyChange::Leadership { .. } | FamilyChange::Birth { guardian: None, .. } => {
                continue
            }
        };
        let line = traditions.get_mut(&carriers.get(&id)?.root)?;
        line.events.push(event);
        line.towns.entry(event.town).or_default();
        if let Some(town) = exit {
            line.towns.entry(town).or_default().last_exit = Some(event);
        }
    }
    Some(CarriedCustoms {
        carriers,
        traditions,
        omitted_events,
    })
}
