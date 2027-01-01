// SPDX-License-Identifier: Apache-2.0
//! New Dominion residents inherit a recorded biological lineage. Previously
//! released worlds retain their exact seeded four-species assignment.
use crate::{
    civilizations::{
        freezer::{fields, variants},
        Accord, Civilizations, Culture, Relation, Town, Worker,
    },
    Preset, World, WorldError,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Lineage {
    Human,
    Elf,
    Dwarf,
    Orc,
    Mycelial,
    Goblin,
}

impl Lineage {
    const LEGACY: [Self; 4] = [Self::Human, Self::Elf, Self::Dwarf, Self::Orc];
    pub const ALL: [Self; 6] = [
        Self::Human,
        Self::Elf,
        Self::Dwarf,
        Self::Orc,
        Self::Mycelial,
        Self::Goblin,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Human => "Human",
            Self::Elf => "Elf",
            Self::Dwarf => "Dwarf",
            Self::Orc => "Orc",
            Self::Mycelial => "Lantern Kin",
            Self::Goblin => "Goblin",
        }
    }

    // A founding band has a predominant physical lineage and an independent
    // fifth settler. Later arrivals draw from the world population. Never
    // derive ancestry from an adoptive parent, terrain or the current flag.
    fn for_id(seed: u64, id: u32) -> Self {
        let n = u64::from(id - 1);
        let mixed = |mut z: u64| {
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            z ^ (z >> 31)
        };
        let origin = mixed(seed ^ 0x5a48_ac72_5fdc_8e51);
        let index = if n < 20 {
            let offset = if n % 5 == 4 {
                1 + ((origin >> (4 + n / 5 * 8)) % 3)
            } else {
                0
            };
            let stride = if origin & 4 == 0 { 1 } else { 3 };
            (origin & 3) + stride * (n / 5) + offset
        } else {
            mixed(seed ^ n.wrapping_mul(0x9e3779b97f4a7c15))
        };
        Self::LEGACY[(index & 3) as usize]
    }
}

/// Biological descent is separate from guardianship. A founding adult has
/// no recorded parent. Children retain their parent's ID even after a loss.
/// Only living residents take space in the descent register.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Descent {
    pub species: Lineage,
    pub parent: Option<u32>,
    pub born: Option<u64>,
}

pub(crate) struct Heritage {
    independent: bool,
    // One permanent founding house per town, including abandoned seats.
    roots: Vec<u32>,
    pub(crate) people: BTreeMap<u32, Descent>,
}

fields!(Descent {
    species,
    parent,
    born
});
fields!(Heritage {
    independent,
    roots,
    people
});
variants!(Lineage {0=>Human, 1=>Elf, 2=>Dwarf, 3=>Orc, 4=>Mycelial, 5=>Goblin});

impl Lineage {
    pub const fn from_culture(culture: Culture) -> Self {
        match culture {
            Culture::Dawnfolk => Self::Human,
            Culture::Stonekin => Self::Dwarf,
            Culture::Verdant => Self::Elf,
            Culture::Emberborn => Self::Orc,
            Culture::Mycelial => Self::Mycelial,
            Culture::Rivetkin => Self::Goblin,
        }
    }

    pub const fn culture(self) -> Culture {
        match self {
            Self::Human => Culture::Dawnfolk,
            Self::Dwarf => Culture::Stonekin,
            Self::Elf => Culture::Verdant,
            Self::Orc => Culture::Emberborn,
            Self::Mycelial => Culture::Mycelial,
            Self::Goblin => Culture::Rivetkin,
        }
    }
}

impl Heritage {
    pub(crate) fn found(&mut self, town: u32, culture: Culture, band: &[Worker]) {
        self.roots.push(town);
        let founder = Descent {
            species: Lineage::from_culture(culture),
            parent: None,
            born: None,
        };
        for worker in band {
            self.people.insert(worker.id, founder);
        }
    }

    pub(crate) fn colony(&mut self, sponsor: Town, town: u32, culture: Culture) {
        // A mixed port may sponsor a different people's expedition.
        let root = if culture == sponsor.culture {
            self.roots[sponsor.id as usize - 1]
        } else {
            town
        };
        self.roots.push(root);
    }

    pub(crate) fn validate(&self, civ: &Civilizations, tick: u64) -> Option<()> {
        if self.roots.len() != civ.towns().len() || self.people.len() != civ.workers().len() {
            return None;
        }
        for (town, &root) in civ.towns().iter().zip(&self.roots) {
            if root == 0
                || root > town.id
                || self.roots[root as usize - 1] != root
                || civ.towns()[root as usize - 1].culture != town.culture
            {
                return None;
            }
        }
        for worker in civ.workers() {
            let child = self.people.get(&worker.id)?;
            if self.independent
                && child.species.culture()
                    != civ
                        .towns()
                        .get(worker.town.checked_sub(1)? as usize)?
                        .culture
            {
                return None;
            }
            match (child.parent, child.born) {
                (None, None) => (),
                (Some(id), Some(at)) if id > 0 && id < worker.id && at <= tick => {
                    if let Some(p) = self.people.get(&id) {
                        if p.species != child.species || !p.adult(at) {
                            return None;
                        }
                    }
                }
                _ => return None,
            }
        }
        Some(())
    }

    pub(crate) fn hash(&self, mix: &mut impl FnMut(u64)) {
        mix(0x444f4d49);
        mix(u64::from(self.independent));
        mix(self.roots.len() as u64);
        for &root in &self.roots {
            mix(root.into());
        }
        mix(self.people.len() as u64);
        for (&id, d) in &self.people {
            mix(id.into());
            mix(d.species as u64);
            mix(d.parent.unwrap_or(0).into());
            mix(d.born.unwrap_or(u64::MAX));
        }
    }
}

impl Descent {
    fn adult(self, tick: u64) -> bool {
        self.born
            .is_none_or(|born| tick.saturating_sub(born) >= 16 * crate::chronicle::TICKS_PER_YEAR)
    }
}

// ABJF, AFB1 and AFT1 share this byte. Bit 4 only makes sense with bit 5.
pub(crate) fn frontier_flags(peaceful: bool, independent: Option<bool>) -> u8 {
    0x81 | if peaceful { 0x40 } else { 0 }
        | match independent {
            None => 0,
            Some(true) => 0x20,
            Some(false) => 0x30,
        }
}

impl Civilizations {
    pub(crate) fn frontier_flags(&self) -> u8 {
        frontier_flags(self.peaceful(), self.dominion_law())
    }
    pub fn dominion_law(&self) -> Option<bool> {
        self.heritage.as_ref().map(|h| h.independent)
    }
    pub fn independent_civilizations(&self) -> bool {
        self.dominion_law() == Some(true)
    }
    pub(crate) fn same_house(&self, a: Town, b: Town) -> bool {
        self.heritage.as_ref().map_or(a.culture == b.culture, |h| {
            h.roots[a.id as usize - 1] == h.roots[b.id as usize - 1]
        })
    }
    pub(crate) fn can_resettle(&self, a: Town, b: Town) -> bool {
        if self.heritage.is_none() {
            return a.culture == b.culture;
        }
        self.relation(a.id, b.id) != Some(Relation::War)
            && (a.culture == b.culture
                || (!self.independent_civilizations()
                    && self.accord(a.id, b.id) == Some(Accord::Alliance)))
    }
    pub(crate) fn settler_culture(&self, sponsor: Town, worker: u32) -> Culture {
        self.heritage
            .as_ref()
            .map_or(sponsor.culture, |h| h.people[&worker].species.culture())
    }
    pub(crate) fn inheritance(&self, town: u32, hearth: (u16, u16), tick: u64) -> Option<Descent> {
        let h = self.heritage.as_ref()?;
        // Select the nearest eligible resident. Stable IDs only break ties.
        // A paid birth waits when no adult is home, including at a new colony.
        let (_, id, species) = self
            .workers()
            .iter()
            .filter_map(|w| {
                if w.hp == 0 || w.town != town || self.worker_away(w.id) {
                    return None;
                }
                let d = h.people.get(&w.id)?;
                let distance = w.x.abs_diff(hearth.0) + w.y.abs_diff(hearth.1);
                d.adult(tick).then_some((distance, w.id, d.species))
            })
            .min()?;
        Some(Descent {
            species,
            parent: Some(id),
            born: Some(tick),
        })
    }
}

impl World {
    /// Start a hereditary Frontier. Independent is the standard choice.
    /// Legacy constructors intentionally preserve historical replay rules.
    pub fn new_dominion(
        seed: u64,
        preset: Preset,
        side: u16,
        peaceful: bool,
        independent: bool,
    ) -> Result<Self, WorldError> {
        let mut w = if peaceful {
            Self::new_peaceful_frontier(seed, preset, side)?
        } else {
            Self::new_frontier(seed, preset, side)?
        };
        w.civilizations.heritage = Some(Heritage {
            independent,
            roots: Vec::new(),
            people: BTreeMap::new(),
        });
        Ok(w)
    }
    pub fn independent_civilizations(&self) -> bool {
        self.civilizations().independent_civilizations()
    }
    pub fn founding_house(&self, town: u32) -> Option<u32> {
        self.civilizations()
            .heritage
            .as_ref()?
            .roots
            .get(town.checked_sub(1)? as usize)
            .copied()
    }
    pub fn town_lineage(&self, town: u32) -> Option<Lineage> {
        self.founding_house(town)?;
        Some(Lineage::from_culture(
            self.civilizations().towns()[town as usize - 1].culture,
        ))
    }
    pub fn descent(&self, worker: u32) -> Option<Descent> {
        self.civilizations()
            .heritage
            .as_ref()?
            .people
            .get(&worker)
            .copied()
    }
}

impl World {
    /// Return a living Frontier resident's permanent physical identity. The
    /// roster appends increasing IDs and retirement retains survivor order.
    pub fn lineage(&self, worker: u32) -> Option<Lineage> {
        if !self.is_frontier() || worker == 0 {
            return None;
        }
        let roster = self.civilizations().workers();
        let at = roster.binary_search_by_key(&worker, |a| a.id).ok()?;
        if roster[at].hp == 0 {
            return None;
        }
        if self.civilizations().heritage.is_some() {
            return self.descent(worker).map(|d| d.species);
        }
        Some(Lineage::for_id(self.seed(), worker))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::{Command, Journal},
        Preset,
    };
    use std::collections::BTreeSet;

    #[test]
    fn lineage_is_independent_of_town_and_survives_replay() {
        let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
        }
        let before = w.canonical_bytes().unwrap();
        let origins: Vec<_> = (1..=20).map(|id| w.lineage(id).unwrap()).collect();
        assert_eq!(origins.iter().copied().collect::<BTreeSet<_>>().len(), 4);
        for band in origins.chunks_exact(5) {
            assert_ne!(band[0], band[4]);
        }
        assert_eq!(w.lineage(0), None);
        assert_eq!(w.lineage(u32::MAX), None);
        assert!(before == w.canonical_bytes().unwrap());
        for _ in 0..80 {
            j.advance(&mut w).unwrap();
        }
        let (_, restored) = Journal::reopen(&j.encode()).unwrap();
        for a in w.civilizations().workers() {
            if a.hp == 0 {
                continue;
            }
            let lineage = w.lineage(a.id).unwrap();
            assert_eq!(restored.lineage(a.id), Some(lineage));
            if a.id <= 20 {
                assert_eq!(lineage, origins[(a.id - 1) as usize]);
            }
        }
        assert!(World::new(9181, Preset::Watershed, 64)
            .unwrap()
            .lineage(1)
            .is_none());
    }
}
