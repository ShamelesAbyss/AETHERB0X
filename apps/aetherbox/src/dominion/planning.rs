// SPDX-License-Identifier: Apache-2.0
//! A single, immutable view for all councils acting on a growth tick.
//! This is rebuilt on demand and never becomes a second source of land titles.
use super::{survey, Claim, World};
use crate::bestiary::Kind;
use eidolith::entropy::EntropyMaterial;
use std::collections::BTreeSet;

type Tile = (u16, u16);
pub(crate) const CHARTER_SPACING: u16 = 10;
pub(crate) const COUNCIL_TICKS: u64 = 48;

pub(crate) struct Plan {
    side: u16,
    claims: Vec<Claim>,
    protected: BTreeSet<Tile>,
    leases: Vec<Tile>,
}

impl Plan {
    pub(crate) fn new(w: &World) -> Option<Self> {
        w.civilizations().dominion_law()?;
        let mut protected = BTreeSet::new();
        for animal in w.bestiary().individuals().filter(|a| a.health > 0) {
            let radius = if animal.kind == Kind::GloomStalker {
                3
            } else {
                1
            };
            for y in animal.y.saturating_sub(radius)..=animal.y.saturating_add(radius) {
                for x in animal.x.saturating_sub(radius)..=animal.x.saturating_add(radius) {
                    if x.abs_diff(animal.x) + y.abs_diff(animal.y) <= radius {
                        protected.insert((x, y));
                    }
                }
            }
        }
        if let Some(crops) = w.crops() {
            protected.extend(crops.plots().iter().map(|p| p.tile()));
        }
        Some(Self {
            side: w.side(),
            claims: survey(w),
            protected,
            leases: w
                .civilizations()
                .expeditions()
                .map(|m| m.destination)
                .collect(),
        })
    }

    pub(crate) fn for_tick(w: &World, tick: u64) -> Option<Self> {
        let civ = w.civilizations();
        civ.dominion_law()?;
        if civ.towns().is_empty()
            || (tick % 8 != 0 && !civ.expeditions().any(|m| m.position == Some(m.destination)))
        {
            return None;
        }
        Self::new(w)
    }

    /// A hall needs vacant land, even within a friendly neighbor's realm.
    /// Manual selection retains the normal distance rule and terrain checks.
    pub(crate) fn vacant(w: &World, x: u16, y: u16) -> bool {
        if w.civilizations().dominion_law().is_none() {
            return true;
        }
        if x >= w.side() || y >= w.side() {
            return false;
        }
        (w.civilizations().towns().is_empty()
            || survey(w)[usize::from(y) * usize::from(w.side()) + usize::from(x)].town == 0)
            && !w
                .crops()
                .is_some_and(|c| c.plots().iter().any(|p| p.tile() == (x, y)))
    }

    pub(crate) fn allows(&self, town: u32, p: Tile) -> bool {
        if p.0 >= self.side || p.1 >= self.side || self.protected.contains(&p) {
            return false;
        }
        let c = self.claims[usize::from(p.1) * usize::from(self.side) + usize::from(p.0)];
        !c.maritime && !c.contested && (c.town == 0 || c.town == town)
    }

    pub(crate) fn buildable(&self, town: u32, p: Tile) -> bool {
        self.allows(town, p) && !self.leases.contains(&p)
    }

    pub(crate) fn supports_colony(&self, w: &World, x: u16, y: u16) -> bool {
        if !self.allows(0, (x, y))
            || self
                .leases
                .iter()
                .any(|&(a, b)| x.abs_diff(a) + y.abs_diff(b) < CHARTER_SPACING)
        {
            return false;
        }
        let Some(ground) = w.cell(x, y) else {
            return false;
        };
        if ground.elevation_cm > 220 || ground.vegetation_mu >= 720 {
            return false;
        }
        // A camp needs enough land for crops, a clearing and a path.
        let mut garden = 0;
        for b in y.saturating_sub(1)..=(y + 1).min(self.side - 1) {
            for a in x.saturating_sub(1)..=(x + 1).min(self.side - 1) {
                if (a, b) != (x, y)
                    && self.allows(0, (a, b))
                    && w.cell(a, b).is_some_and(|c| {
                        c.material == EntropyMaterial::Soil
                            && c.soil_moisture_mu >= 24
                            && c.vegetation_mu < 720
                            && c.elevation_cm.abs_diff(ground.elevation_cm) <= 90
                            && c.water_mu <= 32
                            && c.ice_mu == 0
                            && c.lava_mu == 0
                            && !c.is_pillar
                            && !c.burning
                    })
                {
                    garden += 1;
                    if garden >= 3 {
                        return true;
                    }
                }
            }
        }
        false
    }
}
