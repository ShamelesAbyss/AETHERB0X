//! Opt-in civic charters. A charter is not a native worker, town, or demographic
//! record. Only the owning app can pay any civic costs and register a town.
use crate::civilizations::Culture;
use std::collections::{BTreeSet, VecDeque};

pub type Tile = (u16, u16);
pub const MAX_PARTIES: usize = 8;
pub const MIN_TRAVEL: usize = 3;
pub const MAX_TRAVEL: usize = 16;
const SEARCH_DEPTH: usize = 6;
pub const MAX_SLOPE_CM: u32 = 145;
const PREFIX: u64 = 0x5345_0000_0000_0000;
const LAST_ID: u64 = PREFIX | 0x0000_ffff_ffff_ffff;
const HEADER: usize = 23;
pub const MAX_BYTES: usize = HEADER + MAX_PARTIES * (19 + 4 * (MAX_TRAVEL + 1));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlerTile {
    pub traversable: bool,
    pub elevation_cm: i32,
    pub fertile: u8,
    pub resources: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlerError {
    Invalid,
    Ineligible,
    Full,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptKind {
    Moved,
    Proposed,
    Stranded,
    Hazard,
    TravelLimit,
    Cancelled,
    Registered,
    RejectedByCiv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: u64,
    pub tick: u64,
    pub culture: Culture,
    pub tile: Tile,
    pub kind: ReceiptKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    id: u64,
    culture: Culture,
    issued: u64,
    path: Vec<Tile>,
    proposed: bool,
}
impl Party {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn culture(&self) -> Culture {
        self.culture
    }
    pub fn tile(&self) -> Tile {
        self.path[self.path.len() - 1]
    }
    pub fn path(&self) -> &[Tile] {
        &self.path
    }
    pub fn issued_tick(&self) -> u64 {
        self.issued
    }
    pub fn proposed(&self) -> bool {
        self.proposed
    }
    fn receipt(&self, tick: u64, kind: ReceiptKind) -> Receipt {
        Receipt {
            id: self.id,
            tick,
            culture: self.culture,
            tile: self.tile(),
            kind,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settlers {
    side: u16,
    tick: u64,
    next: u64,
    live: Vec<Party>,
}

type Candidate = (u8, u8, usize, Tile);
impl Settlers {
    pub fn new(side: u16, tick: u64) -> Result<Self, SettlerError> {
        if side == 0 {
            return Err(SettlerError::Invalid);
        }
        Ok(Self {
            side,
            tick,
            next: PREFIX + 1,
            live: Vec::new(),
        })
    }
    pub fn parties(&self) -> &[Party] {
        &self.live
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    fn inside(&self, p: Tile) -> bool {
        p.0 < self.side && p.1 < self.side
    }
    pub fn charter(
        &mut self,
        culture: Culture,
        start: Tile,
        eligible: impl Fn(Culture, Tile) -> bool,
        tile: impl Fn(Tile) -> SettlerTile,
    ) -> Result<u64, SettlerError> {
        if self.live.len() >= MAX_PARTIES || self.next == LAST_ID {
            return Err(SettlerError::Full);
        }
        if !self.inside(start)
            || !eligible(culture, start)
            || !tile(start).traversable
            || self.live.iter().any(|p| p.tile() == start)
        {
            return Err(SettlerError::Ineligible);
        }
        let id = self.next;
        self.next += 1;
        self.live.push(Party {
            id,
            culture,
            issued: self.tick,
            path: vec![start],
            proposed: false,
        });
        Ok(id)
    }

    /// Exactly the next simulation tick. Sorted ID order; older parties have priority
    /// but no party may enter another's position at the beginning of this tick.
    /// A proposal stays pending until resolved/cancelled or its site becomes invalid.
    pub fn step(
        &mut self,
        tick: u64,
        tile: impl Fn(Tile) -> SettlerTile,
        eligible: impl Fn(Culture, Tile) -> bool,
    ) -> Result<Vec<Receipt>, SettlerError> {
        if self.tick.checked_add(1) != Some(tick) {
            return Err(SettlerError::Invalid);
        }
        self.tick = tick;
        let mut reserved: BTreeSet<Tile> = self.live.iter().map(Party::tile).collect();
        let mut out = Vec::new();
        self.live.retain_mut(|p| {
            let at = p.tile();
            let cell = tile(at);
            let valid = site(cell) && eligible(p.culture, at);
            let steps = p.path.len() - 1;
            let outcome = if !cell.traversable {
                Some(ReceiptKind::Hazard)
            } else if p.proposed && valid {
                return true;
            } else if p.proposed {
                Some(ReceiptKind::RejectedByCiv)
            } else if steps >= MIN_TRAVEL && valid {
                p.proposed = true;
                Some(ReceiptKind::Proposed)
            } else if steps >= MAX_TRAVEL {
                Some(ReceiptKind::TravelLimit)
            } else if let Some(next) = route(self.side, p, &reserved, &tile, &eligible) {
                reserved.insert(next);
                p.path.push(next);
                Some(ReceiptKind::Moved)
            } else {
                Some(ReceiptKind::Stranded)
            };
            let kind = outcome.expect("nonpending charter reports one outcome");
            out.push(p.receipt(tick, kind));
            matches!(kind, ReceiptKind::Moved | ReceiptKind::Proposed)
        });
        Ok(out)
    }

    /// Call with true only after the app's real registration succeeds. A failed
    /// registration is explicitly rejected, never quietly counted as a village.
    pub fn resolve(&mut self, id: u64, accepted: bool) -> Result<Receipt, SettlerError> {
        let index = self
            .live
            .iter()
            .position(|p| p.id == id && p.proposed)
            .ok_or(SettlerError::Unknown)?;
        let p = self.live.remove(index);
        Ok(p.receipt(
            self.tick,
            if accepted {
                ReceiptKind::Registered
            } else {
                ReceiptKind::RejectedByCiv
            },
        ))
    }
    pub fn cancel(&mut self, id: u64) -> Result<Receipt, SettlerError> {
        let index = self
            .live
            .iter()
            .position(|p| p.id == id)
            .ok_or(SettlerError::Unknown)?;
        Ok(self
            .live
            .remove(index)
            .receipt(self.tick, ReceiptKind::Cancelled))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(MAX_BYTES);
        b.extend(b"AST1");
        b.extend(self.side.to_le_bytes());
        b.extend(self.tick.to_le_bytes());
        b.extend(self.next.to_le_bytes());
        b.push(self.live.len() as u8);
        for p in &self.live {
            b.extend(p.id.to_le_bytes());
            b.extend(p.issued.to_le_bytes());
            b.extend([p.culture as u8, u8::from(p.proposed), p.path.len() as u8]);
            for &(x, y) in &p.path {
                b.extend(x.to_le_bytes());
                b.extend(y.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(mut bytes: &[u8], side: u16, tick: u64) -> Result<Self, SettlerError> {
        let invalid = SettlerError::Invalid;
        if bytes.len() > MAX_BYTES
            || take::<4>(&mut bytes)? != *b"AST1"
            || u16::from_le_bytes(take(&mut bytes)?) != side
            || u64::from_le_bytes(take(&mut bytes)?) != tick
        {
            return Err(invalid);
        }
        let mut model = Self::new(side, tick)?;
        model.next = u64::from_le_bytes(take(&mut bytes)?);
        let [count] = take(&mut bytes)?;
        if count as usize > MAX_PARTIES || !(PREFIX + 1..=LAST_ID).contains(&model.next) {
            return Err(invalid);
        }
        let mut prev = PREFIX;
        let mut distinct = BTreeSet::new();
        for _ in 0..count {
            let id = u64::from_le_bytes(take(&mut bytes)?);
            let issued = u64::from_le_bytes(take(&mut bytes)?);
            let [culture, proposed, len] = take(&mut bytes)?;
            let culture = [
                Culture::Dawnfolk,
                Culture::Stonekin,
                Culture::Verdant,
                Culture::Emberborn,
                Culture::Mycelial,
            ]
            .get(culture as usize)
            .copied()
            .ok_or(invalid)?;
            let len = len as usize;
            if id <= prev
                || id >= model.next
                || issued > tick
                || !(1..=MAX_TRAVEL + 1).contains(&len)
                || proposed > 1
                || (proposed == 1 && len <= MIN_TRAVEL)
                || tick - issued < (len - 1 + proposed as usize) as u64
            {
                return Err(invalid);
            }
            let mut path = Vec::with_capacity(len);
            for _ in 0..len {
                let p = (
                    u16::from_le_bytes(take(&mut bytes)?),
                    u16::from_le_bytes(take(&mut bytes)?),
                );
                if !model.inside(p)
                    || path.contains(&p)
                    || path.last().is_some_and(|&q| !adjacent(p, q))
                {
                    return Err(invalid);
                }
                path.push(p);
            }
            if !distinct.insert(path[len - 1]) {
                return Err(invalid);
            }
            model.live.push(Party {
                id,
                culture,
                issued,
                path,
                proposed: proposed == 1,
            });
            prev = id;
        }
        if !bytes.is_empty() {
            return Err(invalid);
        }
        Ok(model)
    }
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], SettlerError> {
    let head = bytes.get(..N).ok_or(SettlerError::Invalid)?;
    *bytes = &bytes[N..];
    head.try_into().map_err(|_| SettlerError::Invalid)
}
fn adjacent(a: Tile, b: Tile) -> bool {
    u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1)) == 1
}
fn site(c: SettlerTile) -> bool {
    c.traversable && c.fertile > 0 && c.resources > 0
}
fn neighbors((x, y): Tile, side: u16) -> impl Iterator<Item = Tile> {
    [
        x.checked_sub(1).map(|x| (x, y)),
        y.checked_sub(1).map(|y| (x, y)),
        y.checked_add(1).filter(|&y| y < side).map(|y| (x, y)),
        x.checked_add(1).filter(|&x| x < side).map(|x| (x, y)),
    ]
    .into_iter()
    .flatten()
}

fn route(
    side: u16,
    p: &Party,
    reserved: &BTreeSet<Tile>,
    terrain: &impl Fn(Tile) -> SettlerTile,
    eligible: &impl Fn(Culture, Tile) -> bool,
) -> Option<Tile> {
    let mut seen: BTreeSet<Tile> = p.path.iter().copied().collect();
    let mut queue = VecDeque::from([(p.tile(), p.tile(), 0)]);
    let budget = SEARCH_DEPTH.min(MAX_TRAVEL + 1 - p.path.len());
    let mut best: Option<(Candidate, Tile)> = None;
    let mut fallback = None;
    while let Some((at, first, depth)) = queue.pop_front() {
        if depth >= budget {
            continue;
        }
        let from = terrain(at);
        for next in neighbors(at, side) {
            if reserved.contains(&next) || seen.contains(&next) {
                continue;
            }
            let cell = terrain(next);
            if !cell.traversable || from.elevation_cm.abs_diff(cell.elevation_cm) > MAX_SLOPE_CM {
                continue;
            }
            seen.insert(next);
            let first = if depth == 0 { next } else { first };
            if fallback.is_none() {
                fallback = Some(first);
            }
            let nd = depth + 1;
            if site(cell) && p.path.len() - 1 + nd >= MIN_TRAVEL && eligible(p.culture, next) {
                let key = (u8::MAX - cell.fertile, u8::MAX - cell.resources, nd, next);
                if best.as_ref().map_or(true, |(old, _)| key < *old) {
                    best = Some((key, first));
                }
            }
            queue.push_back((next, first, nd));
        }
    }
    best.map(|(_, first)| first).or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn land((x, y): Tile) -> SettlerTile {
        SettlerTile {
            elevation_cm: 0,
            traversable: y == 2 && (1..=6).contains(&x),
            fertile: if x == 4 { 80 } else { 0 },
            resources: if x == 4 { 50 } else { 0 },
        }
    }
    fn allow(_: Culture, _: Tile) -> bool {
        true
    }

    #[test]
    fn settler_moves_three_edges_before_native_site_proposal_and_replays() {
        let mut live = Settlers::new(12, 40).unwrap();
        let id = live
            .charter(Culture::Stonekin, (1, 2), allow, land)
            .unwrap();
        assert_eq!(live.resolve(id, true), Err(SettlerError::Unknown));
        assert_eq!(live.step(42, land, allow), Err(SettlerError::Invalid));
        let first = live.step(41, land, allow).unwrap();
        assert_eq!((first[0].kind, first[0].tile), (ReceiptKind::Moved, (2, 2)));
        let bytes = live.encode();
        let mut cold = Settlers::decode(&bytes, 12, 41).unwrap();
        for tick in 42..=45 {
            assert_eq!(live.step(tick, land, allow), cold.step(tick, land, allow));
        }
        assert_eq!(live.parties()[0].path(), &[(1, 2), (2, 2), (3, 2), (4, 2)]);
        assert!(live.parties()[0].proposed());
        assert_eq!(live.encode(), cold.encode());
        assert_eq!(
            live.resolve(id, true).unwrap().kind,
            ReceiptKind::Registered
        );
        assert_eq!(
            cold.resolve(id, false).unwrap().kind,
            ReceiptKind::RejectedByCiv
        );
        assert!(live.parties().is_empty());
        assert_eq!(live.resolve(id, true), Err(SettlerError::Unknown));
    }

    #[test]
    fn hazard_and_severed_route_without_fake_settlement() {
        let mut live = Settlers::new(12, 0).unwrap();
        live.charter(Culture::Dawnfolk, (1, 2), allow, land)
            .unwrap();
        live.step(1, land, allow).unwrap();
        let mut flood = live.clone();
        let cut = |p| {
            if p == (3, 2) {
                SettlerTile::default()
            } else {
                land(p)
            }
        };
        let wet = |p| {
            if p == (2, 2) {
                SettlerTile::default()
            } else {
                land(p)
            }
        };
        assert_eq!(
            live.step(2, cut, allow).unwrap()[0].kind,
            ReceiptKind::Stranded
        );
        assert_eq!(
            flood.step(2, wet, allow).unwrap()[0].kind,
            ReceiptKind::Hazard
        );
        assert!(live.parties().is_empty() && flood.parties().is_empty());
    }

    #[test]
    fn stable_collision_order_and_capped_validated_codec() {
        let floor = |_| SettlerTile {
            traversable: true,
            elevation_cm: 0,
            fertile: 0,
            resources: 0,
        };
        let mut live = Settlers::new(32, 3).unwrap();
        assert_eq!(
            live.charter(Culture::Dawnfolk, (1, 0), |_, _| false, floor),
            Err(SettlerError::Ineligible)
        );
        for x in 1..=8 {
            live.charter(Culture::Mycelial, (x, 0), allow, floor)
                .unwrap();
        }
        assert_eq!(
            live.charter(Culture::Verdant, (9, 0), allow, floor),
            Err(SettlerError::Full)
        );
        let r = live.step(4, floor, allow).unwrap();
        assert!(r.windows(2).all(|s| s[0].id < s[1].id));
        assert_eq!(r.iter().map(|r| r.tile).collect::<BTreeSet<_>>().len(), 8);
        let b = live.encode();
        assert!(b.len() <= MAX_BYTES);
        assert_eq!(Settlers::decode(&b, 32, 4), Ok(live));
        for len in 0..b.len() {
            assert_eq!(
                Settlers::decode(&b[..len], 32, 4),
                Err(SettlerError::Invalid)
            );
        }
        assert_eq!(Settlers::decode(&b, 31, 4), Err(SettlerError::Invalid));
        assert_eq!(Settlers::decode(&b, 32, 5), Err(SettlerError::Invalid));
        let mut malformed = b;
        malformed[HEADER + 17] = 2;
        assert_eq!(
            Settlers::decode(&malformed, 32, 4),
            Err(SettlerError::Invalid)
        );
    }

    #[test]
    fn cliff_is_impassable_but_a_legal_slope_allows_the_same_route() {
        let mut steep = Settlers::new(12, 0).unwrap();
        steep
            .charter(Culture::Dawnfolk, (1, 2), allow, land)
            .unwrap();
        let mut gentle = steep.clone();
        let cliff = |p: Tile| SettlerTile {
            elevation_cm: if p.0 >= 2 { 146 } else { 0 },
            ..land(p)
        };
        let ramp = |p: Tile| SettlerTile {
            elevation_cm: if p.0 >= 2 { 145 } else { 0 },
            ..land(p)
        };
        assert_eq!(
            steep.step(1, cliff, allow).unwrap()[0].kind,
            ReceiptKind::Stranded
        );
        for tick in 1..=4 {
            gentle.step(tick, ramp, allow).unwrap();
        }
        assert!(gentle.parties()[0].proposed());
    }

    #[test]
    fn richer_reachable_site_is_preferred_over_weaker_equidistant_one() {
        let terrain = |(x, y): Tile| {
            let fertile = match (x, y) {
                (1, 3) => 14,
                (7, 3) => 60,
                _ => 0,
            };
            SettlerTile {
                elevation_cm: 0,
                traversable: y == 3 && (1..=7).contains(&x),
                fertile,
                resources: 2,
            }
        };
        let mut live = Settlers::new(12, 0).unwrap();
        live.charter(Culture::Verdant, (4, 3), allow, terrain)
            .unwrap();
        for time in 1..=4 {
            live.step(time, terrain, allow).unwrap();
        }
        assert_eq!(live.parties()[0].tile(), (7, 3));
        assert!(live.parties()[0].proposed());
    }
}

#[cfg(test)]
mod edge_256 {
    use super::*;
    use crate::{
        civilizations::{Civilizations, EventKind},
        settler_ground, settler_site,
    };
    use eidolith::entropy::{
        EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld,
    };

    #[test]
    fn real_edge_charter_crosses_dry_native_cells_and_cold_replays_foundation() {
        let side = 256;
        let mut surface = EntropyWorld::new(
            side,
            side,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            soil_moisture_mu: 650,
            vegetation_mu: 550,
            ..Default::default()
        };
        for y in 252..=255 {
            surface.set_cell(255, y, dry).unwrap();
        }
        let query = |x, y| surface.get_cell(i32::from(x), i32::from(y));
        let terrain = |p: Tile| {
            assert!(p.0 < 256 && p.1 < 256);
            settler_ground(&surface, side as u16, p)
        };
        let mut a = Settlers::new(256, 0).unwrap();
        let mut civ = Civilizations::new(13, 256);
        let id = a
            .charter(
                Culture::Dawnfolk,
                (255, 252),
                |c, p| settler_site(&surface, &civ, c, p),
                terrain,
            )
            .unwrap();
        assert_eq!(
            a.charter(
                Culture::Dawnfolk,
                (256, 252),
                |_, _| panic!("escaped edge"),
                terrain
            ),
            Err(SettlerError::Ineligible)
        );
        civ.step(1, query);
        assert_eq!(
            a.step(1, terrain, |c, p| settler_site(&surface, &civ, c, p))
                .unwrap()[0]
                .tile,
            (255, 253)
        );
        let bytes = a.encode();
        let mut b = Settlers::decode(&bytes, 256, 1).unwrap();
        let mut cold = Civilizations::decode_civic_checkpoint(
            &civ.encode_civic_checkpoint().unwrap(),
            13,
            256,
            1,
        )
        .unwrap();
        assert_eq!(b.encode(), bytes);
        let mut cut = Settlers::decode(&bytes, 256, 1).unwrap();
        let mut flooded = EntropyWorld::decode_ent1(&surface.encode_ent1().unwrap()).unwrap();
        flooded
            .set_cell(
                255,
                254,
                EntropyCell {
                    water_mu: 480,
                    ..dry
                },
            )
            .unwrap();
        let failure = cut
            .step(
                2,
                |p| settler_ground(&flooded, 256, p),
                |c, p| settler_site(&flooded, &civ, c, p),
            )
            .unwrap();
        assert_eq!(
            (failure[0].id, failure[0].kind),
            (id, ReceiptKind::Stranded)
        );
        assert!(civ.towns().is_empty());

        for tick in 2..=4 {
            civ.step(tick, query);
            cold.step(tick, query);
            let result = a
                .step(tick, terrain, |c, p| settler_site(&surface, &civ, c, p))
                .unwrap();
            assert_eq!(
                result,
                b.step(tick, terrain, |c, p| settler_site(&surface, &cold, c, p))
                    .unwrap()
            );
            if tick == 4 {
                let proposal = result[0];
                assert_eq!(
                    (proposal.id, proposal.tile, proposal.kind),
                    (id, (255, 255), ReceiptKind::Proposed)
                );
                let at = proposal.tile;
                let accepted = civ.found(proposal.culture, at.0, at.1, query);
                assert_eq!(accepted, Some(1));
                assert_eq!(accepted, cold.found(proposal.culture, at.0, at.1, query));
                assert_eq!(a.resolve(id, true).unwrap(), b.resolve(id, true).unwrap());
                assert!(civ
                    .events()
                    .any(|e| e.tick == 4 && e.kind == EventKind::Founded));
            }
            assert_eq!(a.encode(), b.encode());
        }
        assert_eq!(civ.state_hash(), cold.state_hash());
        assert_eq!(b.resolve(id, true), Err(SettlerError::Unknown));
        assert!(matches!(Settlers::new(0, 0), Err(SettlerError::Invalid)));
        assert!(matches!(
            Settlers::decode(&bytes, 255, 1),
            Err(SettlerError::Invalid)
        ));
    }
}
