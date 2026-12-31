//! Bounded observational traffic: only committed cardinal ground passages.
//! Callers own movement legality and visibility on current terrain; this owner
//! never writes terrain, changes routing or credits a simulated resource.

use std::collections::BTreeMap;

pub const MAX_EDGES: usize = 256;
pub const VISIBLE_PASSES: u16 = 2;
const HEADER: usize = 16;
const ROW: usize = 18;
type Tile = (u16, u16);
type Edge = (Tile, Tile);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoadError {
    InvalidSide,
    InvalidPassage,
    InvalidTick,
    InvalidEncoding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoadEdge {
    pub from: Tile,
    pub to: Tile,
    pub passes: u16,
    pub last_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoadTraffic {
    side: u16,
    tick: u64,
    edges: BTreeMap<Edge, (u16, u64)>,
}

impl RoadTraffic {
    pub fn new(side: u16) -> Result<Self, RoadError> {
        if side == 0 {
            return Err(RoadError::InvalidSide);
        }
        Ok(Self {
            side,
            tick: 0,
            edges: BTreeMap::new(),
        })
    }

    fn validate(&self, from: Tile, to: Tile) -> Result<(), RoadError> {
        if [from.0, from.1, to.0, to.1]
            .into_iter()
            .any(|v| v >= self.side)
            || u32::from(from.0.abs_diff(to.0)) + u32::from(from.1.abs_diff(to.1)) != 1
        {
            return Err(RoadError::InvalidPassage);
        }
        Ok(())
    }

    /// Observe *one* committed move, including a terminal return. Same-tick
    /// moves by different actors are distinct; caller never records a retry.
    pub fn observe(&mut self, from: Tile, to: Tile, tick: u64) -> Result<(), RoadError> {
        self.validate(from, to)?;
        if tick == 0 || tick < self.tick {
            return Err(RoadError::InvalidTick);
        }
        let key = (from.min(to), from.max(to));
        if let Some((passes, last)) = self.edges.get_mut(&key) {
            *passes = passes.saturating_add(1);
            *last = tick;
        } else {
            if self.edges.len() == MAX_EDGES {
                if let Some((&victim, _)) = self
                    .edges
                    .iter()
                    .min_by_key(|(edge, (passes, last))| (*last, *passes, **edge))
                {
                    self.edges.remove(&victim);
                }
            }
            self.edges.insert(key, (1, tick));
        }
        self.tick = tick;
        Ok(())
    }

    pub fn edges(&self) -> impl Iterator<Item = RoadEdge> + '_ {
        self.edges
            .iter()
            .map(|(&(from, to), &(passes, last_tick))| RoadEdge {
                from,
                to,
                passes,
                last_tick,
            })
    }

    /// Canonical ART1 owned data, not a journal migration or save integration.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.edges.len() * ROW);
        out.extend_from_slice(b"ART1");
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&(self.edges.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        for edge in self.edges() {
            for v in [edge.from.0, edge.from.1, edge.to.0, edge.to.1, edge.passes] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&edge.last_tick.to_le_bytes());
        }
        out
    }

    pub fn decode(side: u16, bytes: &[u8]) -> Result<Self, RoadError> {
        let bad = RoadError::InvalidEncoding;
        if bytes.len() < HEADER || bytes.len() > HEADER + MAX_EDGES * ROW || &bytes[..4] != b"ART1"
        {
            return Err(bad);
        }
        let us = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let count = usize::from(us(6));
        if us(4) != side || count > MAX_EDGES || bytes.len() != HEADER + count * ROW {
            return Err(bad);
        }
        let read_tick =
            |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().expect("bounded row"));
        let mut data = Self::new(side)?;
        data.tick = read_tick(8);
        let mut previous = None;
        let mut newest = 0;
        for i in (HEADER..bytes.len()).step_by(ROW) {
            let edge = ((us(i), us(i + 2)), (us(i + 4), us(i + 6)));
            let passes = us(i + 8);
            let last = read_tick(i + 10);
            data.validate(edge.0, edge.1).map_err(|_| bad)?;
            if edge.0 >= edge.1
                || previous.is_some_and(|p| p >= edge)
                || passes == 0
                || last == 0
                || last > data.tick
            {
                return Err(bad);
            }
            previous = Some(edge);
            newest = newest.max(last);
            data.edges.insert(edge, (passes, last));
        }
        if newest != data.tick {
            return Err(bad);
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_passages_share_an_edge_and_unwalked_diagonals_never_appear() {
        let mut roads = RoadTraffic::new(256).unwrap();
        let a = (254, 255);
        let b = (255, 255);
        roads.observe(a, b, 7).unwrap();
        assert_eq!(roads.edges().next().unwrap().passes, 1);
        roads.observe(b, a, 8).unwrap();
        let before = roads.encode();
        assert_eq!(
            roads.observe(a, (255, 254), 9),
            Err(RoadError::InvalidPassage)
        );
        assert_eq!(roads.observe(a, b, 6), Err(RoadError::InvalidTick));
        assert_eq!(
            roads.observe(b, (256, 255), 9),
            Err(RoadError::InvalidPassage)
        );
        assert_eq!(roads.encode(), before);
        assert_eq!(
            roads.edges().collect::<Vec<_>>(),
            vec![RoadEdge {
                from: a,
                to: b,
                passes: VISIBLE_PASSES,
                last_tick: 8
            }]
        );
    }

    #[test]
    fn cap_evicts_oldest_then_least_used_then_lexical_and_counter_saturates() {
        let mut roads = RoadTraffic::new(256).unwrap();
        for y in 0..256 {
            roads.observe((0, y), (1, y), 1).unwrap();
        }
        roads.observe((1, 0), (0, 0), 1).unwrap();
        roads.observe((2, 1), (3, 1), 2).unwrap();
        assert_eq!(roads.edges().count(), MAX_EDGES);
        assert!(roads.edges().any(|e| e.from == (0, 0)));
        assert!(!roads.edges().any(|e| e.from == (0, 1)));
        assert!(roads.edges().any(|e| e.from == (0, 2)));
        for _ in 0..=u16::MAX {
            roads.observe((2, 1), (3, 1), 3).unwrap();
        }
        assert_eq!(
            roads.edges().find(|e| e.from == (2, 1)).unwrap().passes,
            u16::MAX
        );
    }

    #[test]
    fn canonical_cold_follow_on_and_malformed_rows() {
        let mut hot = RoadTraffic::new(64).unwrap();
        assert_eq!(RoadTraffic::decode(64, &hot.encode()), Ok(hot.clone()));
        hot.observe((10, 11), (11, 11), 1).unwrap();
        hot.observe((11, 11), (12, 11), 2).unwrap();
        let bytes = hot.encode();
        let mut cold = RoadTraffic::decode(64, &bytes).unwrap();
        for w in [&mut hot, &mut cold] {
            w.observe((12, 11), (11, 11), 3).unwrap();
        }
        assert_eq!(hot.encode(), cold.encode());
        assert!(RoadTraffic::decode(63, &bytes).is_err());
        assert!(RoadTraffic::decode(64, &bytes[..bytes.len() - 1]).is_err());
        let mut duplicate = bytes.clone();
        duplicate.copy_within(HEADER..HEADER + ROW, HEADER + ROW);
        assert!(RoadTraffic::decode(64, &duplicate).is_err());
        let mut invalid_tick = bytes;
        invalid_tick[8] = 9;
        assert!(RoadTraffic::decode(64, &invalid_tick).is_err());
    }
}
