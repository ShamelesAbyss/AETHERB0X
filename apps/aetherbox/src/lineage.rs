// SPDX-License-Identifier: Apache-2.0
//! Physical identity is fixed at a resident's entry, separately from the
//! culture they live in. The immutable world seed and monotonically assigned
//! worker ID survive adoption, migration, conquest and replay.
use crate::World;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Lineage {
    Human,
    Elf,
    Dwarf,
    Orc,
}

impl Lineage {
    pub const ALL: [Self; 4] = [Self::Human, Self::Elf, Self::Dwarf, Self::Orc];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Human => "Human",
            Self::Elf => "Elf",
            Self::Dwarf => "Dwarf",
            Self::Orc => "Orc",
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
        Self::ALL[(index & 3) as usize]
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
        (roster[at].hp > 0).then(|| Lineage::for_id(self.seed(), worker))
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
