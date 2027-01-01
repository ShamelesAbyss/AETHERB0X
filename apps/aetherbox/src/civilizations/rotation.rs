// SPDX-License-Identifier: Apache-2.0
//! Four field rotations. Positions and the most recent paid harvest already
//! travel in frontier checkpoints. No species flag or random stream to save.
use super::*;
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CivicCrop {
    Barley,
    Sunflower,
    Squash,
    Pea,
}

impl CivicCrop {
    /// A dry hillside suits barley and sunflowers. Broad squash leaves and
    /// garden peas reward a wetter site. All food still travels by carrier.
    pub(crate) fn yield_at(self, moisture: u16) -> u16 {
        let needs = match self {
            Self::Barley => 120,
            Self::Sunflower => 96,
            Self::Squash => 220,
            Self::Pea => 160,
        };
        if moisture >= needs {
            14
        } else {
            10
        }
    }
}

impl Civilizations {
    pub fn field_crop(&self, field: CivicField) -> CivicCrop {
        if self.dominion_law().is_none() {
            return CivicCrop::Barley;
        }
        let plot = field.x.wrapping_mul(31) ^ field.y.wrapping_mul(53) ^ (field.town as u16);
        let turn = field.last_harvest ^ (field.last_harvest >> 3) ^ (field.last_harvest >> 7);
        match (plot as u64 ^ turn) & 3 {
            0 => CivicCrop::Barley,
            1 => CivicCrop::Sunflower,
            2 => CivicCrop::Squash,
            _ => CivicCrop::Pea,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, World};
    #[test]
    fn a_worked_plot_keeps_its_variety_until_a_real_harvest() {
        let w = World::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
        let older = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut f = CivicField {
            town: 1,
            x: 19,
            y: 14,
            growth: 0,
            last_harvest: 0,
        };
        let mut options = std::collections::BTreeSet::new();
        for tick in [0, 13, 24, 35, 47, 61, 77, 101] {
            f.last_harvest = tick;
            let crop = w.civilizations().field_crop(f);
            options.insert(crop as u8);
            for growth in (0..=100).step_by(20) {
                f.growth = growth;
                assert_eq!(w.civilizations().field_crop(f), crop);
                assert_eq!(older.civilizations().field_crop(f), CivicCrop::Barley);
            }
        }
        assert_eq!(options.len(), 4);
        assert_eq!(CivicCrop::Pea.yield_at(160), 14);
        assert_eq!(CivicCrop::Squash.yield_at(160), 10);
        assert_eq!(CivicCrop::Barley.yield_at(112), 10);
        assert_eq!(CivicCrop::Sunflower.yield_at(112), 14);
    }
}
