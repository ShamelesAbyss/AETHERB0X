// SPDX-License-Identifier: Apache-2.0
//! Local wildlife rules for Worldforge. All durable inputs are existing
//! individual vitals, biosphere cells, identities and the enclosing world law.
use super::*;

pub(super) const PARENT_COST: u16 = 320;

pub(super) fn capacity(side: u16, forged: bool) -> usize {
    if forged {
        (usize::from(side).pow(2) / 16).clamp(256, 4096)
    } else {
        MAX_INDIVIDUALS
    }
}

pub(super) fn founding_age(seed: u64, id: u64, lineage: u64) -> u16 {
    // Most individuals can already establish families. A few younger
    // cohorts and older adults prevent a simultaneous mass die-off.
    let roll = mix64(seed ^ mix64(id) ^ lineage.rotate_left(19));
    let span = lineage_lifespan(lineage);
    let percentile = (roll % 100) as u16;
    let n = (roll >> 32) as u16;
    match percentile {
        0..=17 => 12 + n % 84,
        18..=24 => span - 120 + n % 56,
        _ => 96 + n % (span - 216),
    }
}

pub(super) fn prey(k: Kind) -> bool {
    matches!(k, Kind::VerdantStag | Kind::LanternMycelith)
}

pub(super) fn bite(kind: Kind) -> u16 {
    match kind {
        Kind::VerdantStag => 4,
        Kind::LanternMycelith | Kind::AbyssShoal => 2,
        _ => 0,
    }
}

#[derive(Default)]
struct Neighbourhood {
    occupants: [u8; 6],
    prey: u8,
    hunters: u8,
}

/// The trail map is frozen at the start of a step. Movement can respond
/// to one-hop cues without depending on which animal moved first.
#[derive(Default)]
pub(super) struct Habitat {
    signs: BTreeMap<Tile, Neighbourhood>,
    exchange: BTreeMap<Tile, i16>,
}

impl Habitat {
    pub(super) fn new(bank: &Bestiary) -> Self {
        let mut out = Self::default();
        for c in bank.entries.values() {
            let tile = (c.x, c.y);
            out.signs.entry(tile).or_default().occupants[c.kind as usize] += 1;
            if prey(c.kind) || c.kind == Kind::GloomStalker {
                for p in
                    std::iter::once(tile).chain(neighbors(tile, bank.side).into_iter().flatten())
                {
                    let site = out.signs.entry(p).or_default();
                    if prey(c.kind) {
                        site.prey += 1;
                    } else {
                        site.hunters += 1;
                    }
                }
            }
        }
        out
    }

    fn remaining(&self, tile: Tile, cell: EntropyCell) -> u16 {
        let spent = self.exchange.get(&tile).copied().unwrap_or(0).min(0);
        cell.vegetation_mu.saturating_sub(spent.unsigned_abs())
    }

    pub(super) fn appeal(&self, c: &Individual, p: Tile, cell: EntropyCell, tick: u64) -> i32 {
        let mut score = 0;
        if let Some(s) = self.signs.get(&p) {
            if prey(c.kind) {
                score -= i32::from(s.hunters) * 70;
            }
            if c.kind == Kind::GloomStalker && c.energy < 660 {
                score += i32::from(s.prey.min(3)) * 38;
            }
            let peers = s.occupants[c.kind as usize].saturating_sub(u8::from((c.x, c.y) == p));
            if peers > 0 && c.energy >= 530 {
                score += 24;
            }
            if peers >= 2 {
                score -= 32;
            }
        }
        let stock = self.remaining(p, cell);
        if habitat_credit(c, cell, tick) > 0 && stock >= bite(c.kind) {
            score += if c.energy < 500 { 85 } else { 26 };
            if bite(c.kind) > 0 {
                score += i32::from(stock.min(600) / 20);
            }
        }
        score
    }

    pub(super) fn feed(&mut self, c: &Individual, cell: EntropyCell, energy: u16) -> u16 {
        let units = bite(c.kind);
        if units == 0 {
            return energy;
        }
        let tile = (c.x, c.y);
        if self.remaining(tile, cell) < units {
            return 0;
        }
        *self.exchange.entry(tile).or_default() -= units as i16;
        energy
    }

    pub(super) fn recycle(&mut self, c: &Individual, cause: DeathCause, cell: Option<EntropyCell>) {
        let Some(cell) = cell else { return };
        if !cell.material.is_solid() || cell.lava_mu > 0 || cell.burning || cell.ice_mu > 0 {
            return;
        }
        let litter = match cause {
            DeathCause::Predation { .. } => 3,
            DeathCause::Starvation => 5,
            _ => 18,
        };
        *self.exchange.entry((c.x, c.y)).or_default() += litter;
    }

    pub(super) fn finish(self) -> Vec<(u16, u16, i16)> {
        self.exchange
            .into_iter()
            .filter_map(|((x, y), d)| (d != 0).then_some((x, y, d)))
            .collect()
    }
}

impl Bestiary {
    pub(super) fn capacity(&self) -> usize {
        capacity(self.side, self.sites.is_some())
    }

    pub(super) fn density(&self, p: Tile) -> usize {
        match &self.sites {
            Some(sites) => sites.get(&p).copied().unwrap_or(0),
            None => self.entries.values().filter(|c| (c.x, c.y) == p).count(),
        }
    }

    /// The world drains this immediately after step, before a checkpoint.
    /// Repeated reads or legacy games cannot deliver a second vegetation change.
    pub(crate) fn forage(&mut self) -> Vec<(u16, u16, i16)> {
        std::mem::take(&mut self.exchange)
    }

    pub(super) fn reproduction(
        &mut self,
        tick: u64,
        tiles: &BTreeMap<Tile, Vec<u64>>,
        habitat: &Habitat,
        lookup: &mut impl FnMut(u16, u16) -> Option<EntropyCell>,
        report: &mut StepReport,
    ) {
        // One brief breeding opportunity per taxon in a 64-tick season.
        // No saved timer, world-wide partner search or scheduled births.
        let Some(kind) = Kind::ALL
            .into_iter()
            .find(|k| tick % 64 == 10 + 7 * (*k as u64))
        else {
            return;
        };
        let ready = |a: &Individual| {
            a.kind == kind
                && a.health >= 80
                && a.energy >= 620
                && a.affliction.is_none()
                && a.expressed.blueprint.stage == DevelopmentalStage::MatureAdult
        };
        let mut paired = std::collections::BTreeSet::new();
        for (&tile, here) in tiles {
            if self.entries.len() >= self.capacity() {
                break;
            }
            for &id in here {
                if paired.contains(&id) || !self.entries.get(&id).is_some_and(ready) {
                    continue;
                }
                let Some(cell) = lookup(tile.0, tile.1) else {
                    continue;
                };
                if !kind.suitable(cell) || thermal_quality(&self.entries[&id], cell) == 0 {
                    continue;
                }
                let food = habitat.remaining(tile, cell);
                // Shelter a hatchling only where there is food to spare.
                // Stalkers require actual surviving prey here or next door.
                if kind == Kind::GloomStalker {
                    let prey_count = std::iter::once(tile)
                        .chain(neighbors(tile, self.side).into_iter().flatten())
                        .flat_map(|p| tiles.get(&p).into_iter().flatten())
                        .filter(|id| self.entries.get(id).is_some_and(|a| prey(a.kind)))
                        .take(2)
                        .count();
                    if prey_count < 2 {
                        continue;
                    }
                } else if food < bite(kind) * 16
                    || habitat_credit(&self.entries[&id], cell, tick) == 0
                {
                    continue;
                }
                let nearby =
                    std::iter::once(tile).chain(neighbors(tile, self.side).into_iter().flatten());
                for &mate in nearby.flat_map(|p| tiles.get(&p).into_iter().flatten()) {
                    if mate <= id
                        || paired.contains(&mate)
                        || !self.entries.get(&mate).is_some_and(ready)
                    {
                        continue;
                    }
                    // Use the real breeding path, including lineage, mature
                    // stage, site, capacity and genome validation. A failed
                    // attempt cannot debit either parent or consume an ID.
                    if let Ok(child) = self.breed(id, mate, tile.0, tile.1, cell) {
                        paired.insert(id);
                        paired.insert(mate);
                        report.births.push(child);
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn meadow() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 620,
            soil_moisture_mu: 630,
            temp_d10: 180,
            ..EntropyCell::default()
        }
    }

    fn adults() -> Bestiary {
        for seed in 1..=32 {
            let mut bank = Bestiary::for_world(seed, 64, true);
            for _ in 0..2 {
                bank.spawn(Kind::VerdantStag, 11, 11, meadow()).unwrap();
            }
            if bank.individuals().all(|a| {
                a.expressed.blueprint.stage == DevelopmentalStage::MatureAdult
                    && thermal_quality(a, meadow()) > 0
            }) {
                return bank;
            }
        }
        panic!("no adult pair")
    }

    #[test]
    fn law_selects_capacity_initial_ages_and_decoding_without_changing_legacy_bytes() {
        for (side, expected) in [(32, 256), (64, 256), (128, 1024), (256, 4096)] {
            assert_eq!(Bestiary::for_world(9181, side, true).capacity(), expected);
            assert_eq!(Bestiary::for_world(9181, side, false).capacity(), 96);
        }
        let mut live = Bestiary::for_world(113, 64, true);
        let mut legacy = Bestiary::new(113, 64);
        let mut old = Bestiary::for_world(113, 64, false);
        for n in 0..256 {
            let add = |b: &mut Bestiary| b.spawn(Kind::VerdantStag, n % 16, n / 16, meadow());
            add(&mut live).unwrap();
            if n < 96 {
                add(&mut legacy).unwrap();
                add(&mut old).unwrap();
            } else if n == 96 {
                assert_eq!(add(&mut legacy), Err(BestiaryError::Capacity));
            }
        }
        assert_eq!(
            live.spawn(Kind::VerdantStag, 20, 20, meadow()),
            Err(BestiaryError::Capacity)
        );
        assert!(live.individuals().any(|a| a.age_ticks < 96));
        assert!(live
            .individuals()
            .any(|a| a.expressed.blueprint.stage == DevelopmentalStage::Elder));
        assert!(live
            .individuals()
            .all(|a| age_stage(a.age_ticks, lifespan(a)) == a.expressed.blueprint.stage));
        assert_eq!(
            Bestiary::decode_world(&live.encode(), 113, 64, true).unwrap(),
            live
        );
        assert!(Bestiary::decode(&live.encode(), 113, 64).is_err());
        assert!(legacy.individuals().all(|a| a.age_ticks == 96));
        for tick in 1..=15 {
            let a = legacy.step(tick, |_, _| Some(meadow()));
            let b = old.step(tick, |_, _| Some(meadow()));
            assert_eq!(a, b);
            assert!(b.births.is_empty() && old.forage().is_empty());
            assert_eq!(legacy.encode(), old.encode());
        }
    }

    #[test]
    fn successful_pair_pays_for_a_real_lineage_and_a_failed_attempt_costs_nothing() {
        let mut bank = adults();
        let original = bank.encode();
        assert!(bank.breed(1, 2, 31, 31, meadow()).is_err());
        assert_eq!(bank.encode(), original);
        let child = bank.breed(1, 2, 11, 11, meadow()).unwrap();
        let newborn = bank.get(child).unwrap();
        assert_eq!(newborn.age_ticks, 0);
        assert_eq!(newborn.energy, PARENT_COST * 2);
        for (parent_id, ancestor) in [
            (1, newborn.expressed.blueprint.genome.parent_a),
            (2, newborn.expressed.blueprint.genome.parent_b),
        ] {
            let parent = bank.get(parent_id).unwrap();
            assert_eq!(parent.energy, 640 - PARENT_COST);
            assert_eq!(ancestor, Some(parent.expressed.blueprint.genome.lineage_id));
        }
        assert_eq!(bank.density((11, 11)), 3);
        bank.relocate(child, 11, 12, meadow()).unwrap();
        assert_eq!(bank.density((11, 11)), 2);
        assert_eq!(bank.density((11, 12)), 1);
        assert_eq!(
            Bestiary::decode_world(&bank.encode(), bank.seed, 64, true).unwrap(),
            bank
        );
    }

    #[test]
    fn first_season_consumes_food_and_continues_identically_across_a_reopen() {
        let mut bank = adults();
        let mut grass = meadow();
        let mut births = 0;
        let mut fed = 0;
        for tick in 1..=90 {
            let mut cold = Bestiary::decode_world(&bank.encode(), bank.seed, 64, true).unwrap();
            let lookup = |x, y| ((x, y) == (11, 11)).then_some(grass);
            let report = bank.step(tick, lookup);
            assert_eq!(cold.step(tick, lookup), report);
            let changes = bank.forage();
            assert_eq!(cold.forage(), changes);
            assert_eq!(cold, bank);
            assert!(bank.forage().is_empty());
            assert!(bank.step(tick, lookup).births.is_empty());
            assert!(bank.forage().is_empty());
            if tick <= 10 {
                assert_eq!(
                    changes.iter().map(|v| v.2).sum::<i16>(),
                    -4 * (report.habitat_fed as i16)
                );
            }
            for (x, y, d) in changes {
                assert_eq!((x, y), (11, 11));
                grass.vegetation_mu = grass.vegetation_mu.checked_add_signed(d).unwrap();
            }
            fed += report.habitat_fed;
            for child in report.births {
                assert_eq!(tick % 64, 10);
                assert_eq!(bank.get(child).unwrap().age_ticks, 0);
                births += 1;
            }
            assert_eq!(
                bank.next_id,
                bank.entries.len() as u64 + u64::from(bank.losses(Kind::VerdantStag)) + 1
            );
        }
        assert!(fed > 0 && births > 0);
    }

    #[test]
    fn shoals_share_local_stock_without_overdrawing_or_crossing_dry_ground() {
        let pond = EntropyCell {
            water_mu: 600,
            vegetation_mu: 2,
            ..meadow()
        };
        let mut bank = Bestiary::for_world(91, 64, true);
        for _ in 0..3 {
            bank.spawn(Kind::AbyssShoal, 5, 5, pond).unwrap();
        }
        let mut feed = 0;
        let mut remaining = pond.vegetation_mu;
        for tick in 1..=25 {
            let report = bank.step(tick, |x, y| {
                Some(if (x, y) == (5, 5) {
                    EntropyCell {
                        vegetation_mu: remaining,
                        ..pond
                    }
                } else {
                    meadow()
                })
            });
            feed += report.habitat_fed;
            for (x, y, delta) in bank.forage() {
                assert_eq!((x, y), (5, 5));
                remaining = remaining.checked_add_signed(delta).unwrap();
            }
            assert!(bank.individuals().all(|c| (c.x, c.y) == (5, 5)));
            assert!(report.births.is_empty());
        }
        assert_eq!((feed, remaining), (1, 0));
    }

    #[test]
    fn predation_removes_one_neighbour_once_and_never_refills_it() {
        let mut bank = Bestiary::for_world(518, 64, true);
        let hunter = bank.spawn(Kind::GloomStalker, 9, 12, meadow()).unwrap();
        let prey = bank.spawn(Kind::VerdantStag, 9, 12, meadow()).unwrap();
        bank.entries.get_mut(&hunter).unwrap().energy = 350;
        let ground = |x, y| ((x, y) == (9, 12)).then_some(meadow());
        let report = bank.step(1, ground);
        assert_eq!(report.hunted, 1);
        assert_eq!(
            report.deaths[0],
            Death {
                id: prey,
                kind: Kind::VerdantStag,
                cause: DeathCause::Predation { id: hunter }
            }
        );
        assert_eq!(report.extinctions, vec![Kind::VerdantStag]);
        assert_eq!(
            bank.forage(),
            vec![(9, 12, 3 - 4 * report.habitat_fed as i16)]
        );
        for tick in 2..=128 {
            assert!(bank.step(tick, ground).births.is_empty());
            bank.forage();
        }
        assert_eq!(bank.losses(Kind::VerdantStag), 1);
        assert_eq!(bank.losses(Kind::GloomStalker), 1);
        assert!(bank.individuals().len() == 0 && bank.sites.unwrap().is_empty());
    }
}
