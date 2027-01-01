// SPDX-License-Identifier: Apache-2.0
//! Rebuildable province and sea influence for the political map.
//! Neither the resulting cells nor their heraldry enter a world or journal.
use crate::{
    civilizations::{Accord, CivicBuildingKind, Relation},
    World,
};
use eidolith::entropy::EntropyCell;

mod planning;
pub(crate) use planning::{Plan, CHARTER_SPACING, COUNCIL_TICKS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Claim {
    /// Local hall, even in a protectorate. Zero denotes wilderness or open sea.
    pub town: u32,
    /// Current seat of government, including a recorded surrender.
    pub capital: u32,
    pub contested: bool,
    pub occupied: bool,
    /// A coastal reach or a live voyage. Never a land bridge.
    pub maritime: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heraldry {
    /// Opaque sRGB packed as 0xRRGGBB. The map chooses opacity separately.
    pub primary: u32,
    pub secondary: u32,
    pub emblem: u8,
    pub pattern: u8,
}

/// Walk all 16 distinct hue families before reusing one. Interleave the
/// other twelve bits across the color channels so the first 65536 seats
/// are unique. Neither town order, population, alliances nor frame time
/// enters the identity of a given seat.
pub fn heraldry(seed: u64, capital: u32) -> Heraldry {
    const HUES: [u32; 16] = [
        0xf09020, 0x4070f0, 0x40c070, 0xe04070, 0x20c0d0, 0xb050e0, 0xe0d030, 0x309090, 0xf06030,
        0x8080f0, 0x90d040, 0xc040b0, 0x30a0f0, 0xf080b0, 0x00b090, 0xc07030,
    ];
    let salt = (seed ^ (seed >> 16) ^ (seed >> 32) ^ (seed >> 48)) as u16;
    let code = (capital as u16).wrapping_mul(0x9e31).wrapping_add(salt);
    let index = usize::from(code & 15);
    let noise = u32::from(code >> 4);
    let low = (noise & 15) | (noise & 0xf0) << 4 | (noise & 0xf00) << 8;
    const COMPANIONS: [u32; 16] = [
        0x101020, 0xf0f0e0, 0x201030, 0x101000, 0x201010, 0xf0f0d0, 0x201020, 0x001020, 0x001010,
        0x101010, 0x002020, 0xf0f0f0, 0x100010, 0x001030, 0x100020, 0x001000,
    ];
    Heraldry {
        primary: HUES[index] | low,
        secondary: COMPANIONS[index] | low,
        emblem: ((code as u8).wrapping_mul(5).wrapping_add((salt >> 8) as u8)) & 15,
        pattern: ((code >> 4) & 7) as u8,
    }
}

fn province(w: &World, town: u32) -> Option<Claim> {
    let civ = w.civilizations();
    let live = |id: u32| id > 0 && civ.population(id) > 0;
    if !live(town) {
        return None;
    }
    let lord = w.protector_of(town).filter(|&id| live(id));
    let seat = lord.unwrap_or(town);
    let elected = w.capital_of(seat);
    Some(Claim {
        town,
        capital: if live(elected) { elected } else { seat },
        occupied: lord.is_some(),
        ..Claim::default()
    })
}

/// Territorial permission for a proposed civic site, with a survey of this
/// same world and tick. The caller must still check its own terrain, occupancy,
/// resource, route and spacing rules. Diplomatic access is not a building deed.
pub fn may_build(w: &World, claims: &[Claim], town: u32, x: u16, y: u16) -> bool {
    let side = w.side();
    if x >= side || y >= side || claims.len() != usize::from(side).pow(2) {
        return false;
    }
    let Some(home) = province(w, town) else {
        return false;
    };
    let site = claims[usize::from(y) * usize::from(side) + usize::from(x)];
    if site.maritime || site.contested || (site.town != 0 && site.town != home.town) {
        return false;
    }
    w.cell(x, y).is_some_and(|c| {
        c.water_mu <= 32 && c.lava_mu == 0 && !c.burning && c.ice_mu == 0 && c.material.is_solid()
    })
}

const SEA: u8 = 254;
const CLOSED: u8 = 255;
const MAX: u8 = 96;
#[derive(Clone, Copy, Default)]
struct Tile {
    height: i16,
    cost: u8,
    strength: u8,
    road: bool,
    fixed: bool,
    bridges: u8,
}

impl Tile {
    fn ground(c: EntropyCell, road: bool) -> u8 {
        if c.burning || c.lava_mu > 0 || c.ice_mu >= 64 {
            return CLOSED;
        }
        if c.water_mu > 32 {
            return SEA;
        }
        if !c.material.is_solid() || c.elevation_cm > 340 {
            return CLOSED;
        }
        let woods = if c.vegetation_mu >= 720 {
            5
        } else if c.vegetation_mu >= 440 {
            2
        } else {
            0
        };
        let uplands = if c.elevation_cm > 220 {
            17
        } else if c.elevation_cm > 140 {
            7
        } else {
            0
        };
        (if road { 7 } else { 10 + woods }) + uplands
    }
}

/// Return exactly side² cells in x + y * side order. Cache at the consumer's
/// map refresh cadence. Terrain is fetched only once per reached cell or
/// its immediate neighbors, even when many districts compete for the land.
pub fn survey(w: &World) -> Vec<Claim> {
    survey_terrain(w, |x, y| w.cell(x, y))
}

fn survey_terrain(w: &World, sample: impl Fn(u16, u16) -> Option<EntropyCell>) -> Vec<Claim> {
    let side = usize::from(w.side());
    let result = vec![Claim::default(); side * side];
    if !w.civilizations().towns().iter().any(|t| t.residents > 0) {
        return result;
    }
    Survey {
        w,
        side,
        cells: vec![Tile::default(); result.len()],
        result,
        queues: std::array::from_fn(|_| Vec::new()),
        sample,
    }
    .paint()
}

struct Survey<'a, F> {
    w: &'a World,
    side: usize,
    cells: Vec<Tile>,
    result: Vec<Claim>,
    queues: [Vec<usize>; MAX as usize + 1],
    sample: F,
}

impl<F: Fn(u16, u16) -> Option<EntropyCell>> Survey<'_, F> {
    fn index(&self, (x, y): (u16, u16)) -> usize {
        usize::from(y) * self.side + usize::from(x)
    }
    fn terrain(&mut self, index: usize) -> Tile {
        let tile = &mut self.cells[index];
        if tile.cost == 0 {
            let x = (index % self.side) as u16;
            let y = (index / self.side) as u16;
            tile.cost = CLOSED;
            if let Some(c) = (self.sample)(x, y) {
                tile.height = c.elevation_cm.clamp(-32768, 32767) as i16;
                tile.cost = Tile::ground(c, tile.road);
            }
        }
        *tile
    }

    fn paint(mut self) -> Vec<Claim> {
        let w = self.w;
        let civ = w.civilizations();
        for lane in civ.lanes().iter().filter(|l| l.passes >= 2) {
            for tile in [lane.from, lane.to] {
                let i = self.index(tile);
                self.cells[i].road = true;
            }
        }
        if let Some(spans) = w.footbridges() {
            for &span in spans.bridges().iter().filter(|&&b| w.bridge_live(b)) {
                if let Some([a, b]) = span.banks() {
                    let (l, r) = (self.index(a), self.index(b));
                    let direction = if a.1 == b.1 { 1 } else { 4 };
                    self.cells[l].bridges |= direction;
                    self.cells[r].bridges |= direction << 1;
                }
            }
        }
        for t in civ.towns() {
            let Some(claim) = province(w, t.id) else {
                continue;
            };
            let people = civ.population(t.id).min(100) as u8;
            let houses = civ.house_count(t.id).min(10) as u8;
            let capital = if claim.capital == t.id { 4 } else { 0 };
            let fort = if civ.fort_hp(t.id) > 0 { 6 } else { 0 };
            let hunger = (t.hungry_ticks / 3).min(14) as u8;
            let power = 22
                + 2 * t.radius.min(8)
                + people.min(12)
                + people / 8
                + 2 * houses
                + capital
                + fort;
            self.anchor(
                self.index((t.x, t.y)),
                claim,
                power.saturating_sub(hunger).max(14),
            );
        }
        // Homes, unfinished works and productive outlying farms hold their
        // own footprint. Past road traffic alone cannot annex an enclave.
        for b in civ
            .buildings()
            .iter()
            .filter(|b| b.kind != CivicBuildingKind::Hall)
        {
            if let Some(claim) = province(w, b.town) {
                self.anchor(
                    self.index((b.x, b.y)),
                    claim,
                    if b.stage.is_some() { 11 } else { 22 },
                );
            }
        }
        for f in civ.fields() {
            if let Some(claim) = province(w, f.town) {
                self.anchor(
                    self.index((f.x, f.y)),
                    claim,
                    if f.growth >= 9 { 14 } else { 9 },
                );
            }
        }
        for ship in civ.voyages() {
            let i = self.index(ship.position);
            if let Some(mut claim) = province(w, ship.origin) {
                if self.terrain(i).cost == SEA {
                    claim.maritime = true;
                    self.offer(i, claim, 23);
                }
            }
        }
        // A descending integer priority queue makes the strongest reachable
        // influence final before it travels onward. Never scan all towns per tile.
        for strength in (1..=MAX).rev() {
            while let Some(i) = self.queues[strength as usize].pop() {
                if self.cells[i].strength != strength {
                    continue;
                }
                self.expand(i, strength);
            }
        }
        self.result
    }

    fn anchor(&mut self, i: usize, claim: Claim, power: u8) {
        if self.cells[i].fixed {
            return;
        }
        self.offer(i, claim, power);
        self.cells[i].fixed = true;
    }

    fn offer(&mut self, i: usize, mut claim: Claim, strength: u8) {
        if strength == 0
            || (self.cells[i].fixed && (self.result[i].town != claim.town || claim.maritime))
        {
            return;
        }
        let old = self.result[i];
        let before = self.cells[i].strength;
        let wins = strength > before || (strength == before && claim.town < old.town);
        let frontier =
            old.town != 0 && old.capital != claim.capital && old.maritime == claim.maritime;
        let competing = frontier && {
            let civ = self.w.civilizations();
            let r = civ.relation(old.town, claim.town);
            r == Some(Relation::War)
                || (strength.abs_diff(before) <= 5
                    && r == Some(Relation::Neutral)
                    && civ.accord(old.town, claim.town) == Some(Accord::None))
        };
        if wins {
            claim.contested = competing || (old.contested && strength.abs_diff(before) <= 5);
            self.result[i] = claim;
            self.cells[i].strength = strength;
            self.queues[strength as usize].push(i);
        } else if competing {
            self.result[i].contested = true;
        }
    }

    fn expand(&mut self, i: usize, strength: u8) {
        let here = self.terrain(i);
        let mut claim = self.result[i];
        claim.contested = false;
        if here.cost == CLOSED || (here.cost == SEA) != claim.maritime {
            return;
        }
        let s = self.side;
        let x = i % s;
        let y = i / s;
        for (dx, dy) in [
            (0, -1),
            (-1, 0),
            (1, 0),
            (0, 1),
            (-1, -1),
            (-1, 1),
            (1, -1),
            (1, 1),
        ] {
            let diagonal = dx != 0 && dy != 0;
            if diagonal && (claim.maritime || strength <= 9) {
                continue;
            }
            let (Some(a), Some(b)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                continue;
            };
            if a >= s || b >= s {
                continue;
            }
            let n = b * s + a;
            let tile = self.terrain(n);
            if tile.cost == CLOSED {
                continue;
            }
            if tile.cost == SEA {
                if diagonal || strength <= 5 {
                    continue;
                }
                // Only a narrow littoral band. A ship can extend influence
                // farther at sea, never onto the opposite bank.
                let mut sea = claim;
                sea.maritime = true;
                let reach = if claim.maritime {
                    strength.saturating_sub(10)
                } else {
                    (strength - 5).min(11)
                };
                self.offer(n, sea, reach);
            } else if !claim.maritime {
                if diagonal
                    && (self.terrain(y * s + a).cost >= SEA || self.terrain(b * s + x).cost >= SEA)
                {
                    continue;
                }
                let grade = here.height.abs_diff(tile.height);
                if grade > 180 {
                    continue;
                }
                let rise = if grade > 100 {
                    13
                } else if grade > 55 {
                    5
                } else {
                    0
                };
                let cost = tile.cost + rise + if diagonal { 4 } else { 0 };
                self.offer(n, claim, strength.saturating_sub(cost));
            }
        }
        if here.bridges != 0 && !claim.maritime && strength > 16 {
            let step = 2 * s as isize;
            for (bit, delta) in [(1, 2), (2, -2), (4, step), (8, -step)] {
                if here.bridges & bit != 0 {
                    if let Some(n) = i
                        .checked_add_signed(delta)
                        .filter(|&j| j < self.cells.len())
                    {
                        self.offer(n, claim, strength - 16);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
