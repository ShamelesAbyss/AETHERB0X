// SPDX-License-Identifier: Apache-2.0
//! Adoptive households for modern Watershed settlements. The social link is
//! chosen once at the paid birth, before that tick's combat or departures.
//! Neither shared names nor town membership alone establish ancestry.
//! This history never participates in worker decisions, ABJ or civic hashes.
use crate::{
    chronicle::TICKS_PER_YEAR,
    civilizations::{worker_name, Civilizations},
    journal::MAX_TICK,
    Preset, Ruleset, World,
};
use std::collections::{BTreeMap, VecDeque};

use crate::civilizations::freezer::{fields, variants};

variants!(FamilyChange {
    0=>Leadership {previous, next}, 1=>Founded {resident, from},
    2=>Landed {resident, from}, 3=>Birth {resident, guardian}, 4=>Loss {resident}
});
fields!(FamilyEvent { tick, town, change });
fields!(Households {
    people,
    overflow,
    events,
    omitted
});
fields!(Entry {
    origin,
    entered,
    born,
    guardian,
    wards,
    lost
});

const MATURITY: u64 = 16 * TICKS_PER_YEAR;
// There are at most 12 towns, 3 original founders per town and one
// possible paid birth per town every 8 ticks. Never evict an ancestor.
const LIMIT: usize = 12 * (3 + MAX_TICK as usize / 8);
const EVENT_LIMIT: usize = 8192;

/// A witnessed change in one household or town. The named resident keeps
/// their original identity when a voyage, founding or succession succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyChange {
    Leadership {
        previous: Option<u32>,
        next: Option<u32>,
    },
    Founded {
        resident: u32,
        from: u32,
    },
    Landed {
        resident: u32,
        from: u32,
    },
    Birth {
        resident: u32,
        guardian: Option<u32>,
    },
    Loss {
        resident: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyEvent {
    pub tick: u64,
    pub town: u32,
    pub change: FamilyChange,
}

#[derive(Default)]
pub(crate) struct Households {
    people: BTreeMap<u32, Entry>,
    overflow: bool,
    events: VecDeque<FamilyEvent>,
    omitted: u32,
}

struct Entry {
    origin: u32,
    entered: u64,
    born: bool,
    guardian: Option<u32>,
    wards: u32,
    lost: Option<u64>,
}

impl Households {
    pub(crate) fn remember(&mut self, tick: u64, town: u32, change: FamilyChange) {
        if self.events.len() == EVENT_LIMIT {
            self.events.pop_front();
            self.omitted = self.omitted.saturating_add(1);
        }
        self.events.push_back(FamilyEvent { tick, town, change });
    }

    pub(crate) fn founder(&mut self, id: u32, town: u32, tick: u64) {
        self.register(id, town, tick, false, None);
    }

    pub(crate) fn welcome(&mut self, civ: &Civilizations, id: u32, town: u32, tick: u64) {
        // Share responsibility across households, then prefer a resident
        // nearest the hearth. Stable IDs break ties without consuming RNG.
        let home = civ
            .towns()
            .iter()
            .find(|t| t.id == town)
            .expect("birth town");
        let guardian = civ
            .workers()
            .iter()
            .filter_map(|w| {
                let e = self.people.get(&w.id)?;
                if w.id >= id
                    || w.town != town
                    || w.hp == 0
                    || civ.worker_away(w.id)
                    || e.lost.is_some()
                    || (e.born && tick.saturating_sub(e.entered) < MATURITY)
                {
                    return None;
                }
                let distance = u32::from(w.x.abs_diff(home.x)) + u32::from(w.y.abs_diff(home.y));
                Some((e.wards, distance, w.id))
            })
            .min()
            .map(|(_, _, id)| id);
        self.register(id, town, tick, true, guardian);
        self.remember(
            tick,
            town,
            FamilyChange::Birth {
                resident: id,
                guardian,
            },
        );
    }

    fn register(&mut self, id: u32, origin: u32, entered: u64, born: bool, guardian: Option<u32>) {
        if self.people.len() >= LIMIT {
            self.overflow = true;
            return;
        }
        if let Some(parent) = guardian.and_then(|p| self.people.get_mut(&p)) {
            parent.wards += 1;
        }
        self.people.insert(
            id,
            Entry {
                origin,
                entered,
                born,
                guardian,
                wards: 0,
                lost: None,
            },
        );
    }

    pub(crate) fn loss(&mut self, id: u32, town: u32, tick: u64) {
        if let Some(record) = self.people.get_mut(&id) {
            if record.lost.is_none() {
                record.lost = Some(tick);
                self.remember(tick, town, FamilyChange::Loss { resident: id });
            }
        }
    }
}

/// One immutable Chronicle row. The origin never changes after migration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resident {
    pub id: u32,
    pub name: String,
    pub origin: u32,
    pub home: Option<u32>,
    pub entered: u64,
    pub born: bool,
    pub guardian: Option<u32>,
    pub lost: Option<u64>,
    pub leader: bool,
}

impl World {
    /// A recent recorded loss of a guardian, a ward or a fellow ward.
    /// A common town or surname is never enough. Query only the recent
    /// end of the retained ledger rather than building a population list.
    pub(crate) fn mourning(&self, id: u32) -> Option<(u32, &'static str, String)> {
        let book = self.civilizations().households.as_ref()?;
        if book.overflow {
            return None;
        }
        let own = book.people.get(&id)?;
        for e in book
            .events
            .iter()
            .rev()
            .take_while(|e| self.tick().saturating_sub(e.tick) <= 192)
        {
            let FamilyChange::Loss { resident } = e.change else {
                continue;
            };
            if resident == id {
                continue;
            }
            let Some(entry) = book.people.get(&resident) else {
                continue;
            };
            let link = if own.guardian == Some(resident) {
                "guardian"
            } else if entry.guardian == Some(id) {
                "ward"
            } else if own.guardian.is_some() && own.guardian == entry.guardian {
                "sibling"
            } else {
                continue;
            };
            let town = self
                .civilizations()
                .towns()
                .iter()
                .find(|t| t.id == entry.origin)?;
            return Some((resident, link, worker_name(resident, town.culture)));
        }
        None
    }

    /// Number of omitted events followed by the retained events in simulation
    /// order. Truncation never removes a person or a recorded adoption.
    pub fn family_history(&self) -> Option<(u32, &VecDeque<FamilyEvent>)> {
        let book = self.civilizations().households.as_ref()?;
        (!book.overflow).then_some((book.omitted, &book.events))
    }

    /// ABJ8 and ABJ9 reopen via complete replay, including every birth.
    /// Unsupported or incomplete worlds have no family view.
    pub fn families(&self) -> Option<Vec<Resident>> {
        if (self.preset != Preset::Watershed && !self.preset.is_forged()) || self.ruleset() != Ruleset::V020 {
            return None;
        }
        let civ = self.civilizations();
        let book = civ.households.as_ref()?;
        if book.overflow {
            return None;
        }
        let living = civ
            .workers()
            .iter()
            .filter(|w| w.hp != 0)
            .map(|w| (w.id, w.town))
            .collect::<BTreeMap<_, _>>();
        if living.keys().any(|id| !book.people.contains_key(id)) {
            return None;
        }
        book.people
            .iter()
            .map(|(&id, entry)| {
                let home = living.get(&id).copied();
                if entry.lost.is_some() == home.is_some() {
                    return None;
                }
                let culture = civ.towns().iter().find(|t| t.id == entry.origin)?.culture;
                Some(Resident {
                    id,
                    name: worker_name(id, culture),
                    origin: entry.origin,
                    home,
                    entered: entry.entered,
                    born: entry.born,
                    guardian: entry.guardian,
                    lost: entry.lost,
                    leader: home
                        .and_then(|t| civ.leader(t))
                        .is_some_and(|l| l.worker_id == id),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::{Culture, EventKind},
        journal::{Command, Journal},
    };
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn meadow(_: u16, _: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 30,
            soil_moisture_mu: 40,
            ..Default::default()
        })
    }

    #[test]
    fn kinship_mourning_follows_actual_guardians_and_shared_wards_only() {
        let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        w.civilizations
            .found(Culture::Dawnfolk, 16, 16, meadow)
            .unwrap();
        let book = w.civilizations.households.as_mut().unwrap();
        book.register(6, 1, 0, true, Some(1));
        book.register(7, 1, 0, true, Some(1));
        book.register(8, 1, 0, true, Some(2));
        assert!(w.mourning(7).is_none());
        let book = w.civilizations.households.as_mut().unwrap();
        book.loss(6, 1, 0);
        assert_eq!(
            w.mourning(1),
            Some((6, "ward", worker_name(6, Culture::Dawnfolk)))
        );
        assert_eq!(
            w.mourning(7),
            Some((6, "sibling", worker_name(6, Culture::Dawnfolk)))
        );
        assert!(w.mourning(8).is_none());
        assert!(w.mourning(3).is_none());
        w.civilizations.households.as_mut().unwrap().loss(1, 1, 0);
        assert_eq!(
            w.mourning(7),
            Some((1, "guardian", worker_name(1, Culture::Dawnfolk)))
        );
        w.civilizations.households.as_mut().unwrap().overflow = true;
        assert!(w.mourning(7).is_none());
    }

    #[test]
    fn kinship_town_records_loss_succession_and_vacancy_in_order() {
        let mut world =
            World::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
        let c = &mut world.civilizations;
        c.found(Culture::Dawnfolk, 12, 13, meadow).unwrap();
        assert!(c.apply_calamity_hit(1, 999, 101));
        c.step(1, meadow);
        assert!(c.apply_calamity_hit(2, 999, 101));
        assert!(c.apply_calamity_hit(3, 999, 101));
        c.step(2, meadow);
        c.step(3, meadow);
        let (omitted, rows) = world.family_history().unwrap();
        assert_eq!(omitted, 0);
        assert!(rows.iter().all(|r| r.town == 1));
        assert_eq!(
            rows.iter().map(|e| (e.tick, e.change)).collect::<Vec<_>>(),
            [
                (
                    0,
                    FamilyChange::Leadership {
                        previous: None,
                        next: Some(1)
                    }
                ),
                (0, FamilyChange::Loss { resident: 1 }),
                (
                    1,
                    FamilyChange::Leadership {
                        previous: Some(1),
                        next: Some(2)
                    }
                ),
                (1, FamilyChange::Loss { resident: 2 }),
                (1, FamilyChange::Loss { resident: 3 }),
                (
                    2,
                    FamilyChange::Leadership {
                        previous: Some(2),
                        next: None
                    }
                ),
            ]
        );
    }

    #[test]
    fn kinship_bounded_history_does_not_evict_the_family() {
        let mut book = Households::default();
        book.founder(1, 1, 0);
        book.register(2, 1, 8, true, Some(1));
        for i in 0..EVENT_LIMIT + 7 {
            book.remember(
                i as u64,
                1,
                FamilyChange::Landed {
                    resident: 2,
                    from: 3,
                },
            );
        }
        assert_eq!(book.events.len(), EVENT_LIMIT);
        assert_eq!(book.omitted, 7);
        assert_eq!(book.events[0].tick, 7);
        assert_eq!(book.people[&2].guardian, Some(1));
    }

    #[test]
    fn kinship_birth_loss_and_maturity_survive_the_receipt_window() {
        let mut w = World::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
        let c = &mut w.civilizations;
        assert_eq!(c.found(Culture::Dawnfolk, 12, 13, meadow), Some(1));
        assert_eq!(c.found(Culture::Dawnfolk, 12, 13, meadow), None);
        assert!(c.try_credit_crop(1, 8));
        c.step(8, meadow);
        assert!(c
            .events()
            .any(|e| e.kind == EventKind::Birth && e.value == 4));
        for id in 1..=3 {
            assert!(c.apply_calamity_hit(id, 999, 101));
        }
        for tick in [16, 8 + MATURITY] {
            assert!(c.try_credit_crop(1, 8));
            c.step(tick, meadow);
        }
        let rows = w.families().unwrap();
        assert_eq!(rows.len(), 6);
        let guardian = rows[3].guardian.unwrap();
        assert!(rows[..3]
            .iter()
            .any(|r| r.id == guardian && !r.born && r.lost == Some(8)));
        assert!(rows[4].born && rows[4].guardian.is_none());
        assert_eq!(rows[5].guardian, Some(4));
        assert_eq!(rows[5].entered, 8 + MATURITY);
        let c = &mut w.civilizations;
        for i in 1..=72 {
            assert!(c.try_credit_crop(1, 8));
            c.step(8 + MATURITY + 8 * i, meadow);
            assert!(c.apply_calamity_hit(6 + i as u32, 999, 101));
        }
        assert!(!c
            .events()
            .any(|e| e.kind == EventKind::Birth && e.value == 4));
        let history = w.families().unwrap();
        assert_eq!(history.len(), 78);
        assert_eq!(history[3].guardian, Some(guardian));
        assert_eq!(history[5].guardian, Some(4));
        assert_eq!(history.iter().filter(|r| r.home.is_some()).count(), 3);
    }

    #[test]
    fn kinship_replays_from_paid_births_without_changing_the_simulation() {
        let open = || World::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
        let record =
            || Journal::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
        let mut world = open();
        let mut journal = record();
        let mut control = open();
        control.civilizations.households = None;
        let mut original = record();
        for (w, j) in [(&mut world, &mut journal), (&mut control, &mut original)] {
            j.commit(
                w,
                Command::Found {
                    x: 12,
                    y: 13,
                    culture: Culture::Dawnfolk,
                },
            )
            .unwrap();
            for _ in 0..96 {
                j.advance(w).unwrap();
            }
        }
        let rows = world.families().unwrap();
        assert!(rows.iter().any(|r| r.guardian.is_some()));
        assert!(control.families().is_none());
        assert_eq!(
            rows.iter().filter(|r| r.born).count(),
            world
                .civilizations
                .events()
                .filter(|e| e.kind == EventKind::Birth)
                .count()
        );
        for r in rows.iter().filter(|r| r.born) {
            assert!(world
                .civilizations
                .events()
                .any(|e| e.kind == EventKind::Birth
                    && e.value == r.id
                    && e.tick == r.entered
                    && e.town == r.origin));
        }
        let bytes = journal.encode();
        assert_eq!(bytes, original.encode());
        assert!(world.canonical_bytes().unwrap() == control.canonical_bytes().unwrap());
        let (mut j, mut replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(rows, replay.families().unwrap());
        assert_eq!(world.family_history(), replay.family_history());
        assert_eq!(j.encode(), bytes);
        for _ in 0..32 {
            journal.advance(&mut world).unwrap();
            j.advance(&mut replay).unwrap();
        }
        assert_eq!(world.families(), replay.families());
        assert_eq!(world.family_history(), replay.family_history());
        assert_eq!(j.encode(), journal.encode());
    }

    #[test]
    fn kinship_is_unavailable_in_legacy_and_unrelated_worlds() {
        for rules in [Ruleset::V010, Ruleset::V020] {
            let w = World::new_with_ruleset(9181, Preset::BoxWorld, 32, rules).unwrap();
            assert!(w.families().is_none());
            assert!(w.family_history().is_none());
        }
    }
}
