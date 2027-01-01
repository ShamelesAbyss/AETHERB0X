// SPDX-License-Identifier: Apache-2.0
//! Field observations on the current surface. No prediction of a future step.
use super::*;

/// Conditions for a single living Worldforge animal, using its expressed diet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HabitatSigns {
    pub exposed: bool,
    pub temperature_stress: bool,
    pub can_feed_here: bool,
    pub open_exits: u8,
    /// An accessible adjacent tile. Prefer food, then thermal quality.
    pub refuge: Option<(u16, u16)>,
    pub refuge_has_food: bool,
    pub nearby_hunters: u16,
}

impl crate::World {
    /// Read the same four exits, crowding, obstructions and food thresholds
    /// used in the game. A direction is an opportunity, never a planned path.
    pub fn habitat_signs(&self, id: u64) -> Option<HabitatSigns> {
        let bank = self.bestiary();
        let sites = bank.sites.as_ref()?;
        let c = bank.get(id).filter(|a| a.health > 0)?;
        let here = (c.x, c.y);
        let accessible = |(x, y): Tile| {
            let cell = self.cell(x, y)?;
            if !traversable(c.kind, cell)
                || self
                    .exotics()
                    .is_some_and(|e| e.individuals().any(|a| (a.x, a.y) == (x, y)))
                || self
                    .field()
                    .is_some_and(|f| f.individuals().any(|a| a.tile() == (x, y)))
            {
                return None;
            }
            Some(cell)
        };
        let local =
            |p: Tile| std::iter::once(p).chain(neighbors(p, bank.side).into_iter().flatten());
        let hunter = c.kind == Kind::GloomStalker;
        let nearby_hunters = if ecology::prey(c.kind) {
            bank.individuals()
                .filter(|a| {
                    a.kind == Kind::GloomStalker
                        && a.health > 0
                        && local(here).any(|p| p == (a.x, a.y))
                })
                .count() as u16
        } else {
            0
        };
        let food = |p: Tile, cell: EntropyCell| {
            if hunter {
                return bank.individuals().any(|a| {
                    ecology::prey(a.kind)
                        && a.health > 0
                        && local(p).any(|q| q == (a.x, a.y))
                        && accessible((a.x, a.y)).is_some()
                });
            }
            thermal_quality(c, cell) > 0
                && cell.vegetation_mu >= ecology::bite(c.kind)
                && habitat_credit(c, cell, self.tick()) > 0
        };
        let current = accessible(here);
        let mut open_exits = 0;
        let best = neighbors(here, bank.side)
            .into_iter()
            .flatten()
            .filter_map(|p| {
                if sites.get(&p).copied().unwrap_or(0) >= MAX_TILE_WILDLIFE {
                    return None;
                }
                let cell = accessible(p)?;
                open_exits += 1;
                Some((
                    food(p, cell),
                    thermal_quality(c, cell),
                    std::cmp::Reverse(p),
                ))
            })
            .max();
        Some(HabitatSigns {
            exposed: current.is_none(),
            temperature_stress: current.is_some_and(|cell| thermal_quality(c, cell) == 0),
            can_feed_here: current.is_some_and(|cell| food(here, cell)),
            open_exits,
            refuge: best.map(|(_, _, p)| p.0),
            refuge_has_food: best.is_some_and(|(feeds, _, _)| feeds),
            nearby_hunters,
        })
    }
}
