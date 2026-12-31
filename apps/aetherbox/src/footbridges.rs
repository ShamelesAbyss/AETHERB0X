//! App-only shallow crossing authority, not terrain, route, or treasury.
//! A span is usable only while both banks and its wet cell are legal.

use eidolith::entropy::EntropyCell;

pub const MAX_BRIDGES: usize = 16;
pub const MIN_WATER: u32 = 33;
pub const MAX_WATER: u32 = 159;
pub const MAX_BANK_GRADE_CM: u32 = 145;
const HEADER: usize = 8;
const ROW: usize = 13;
pub(crate) const CHECKPOINT_MIN_BYTES: usize = HEADER + ROW;
pub(crate) const CHECKPOINT_MAX_BYTES: usize = HEADER + MAX_BRIDGES * ROW;

type Tile = (u16, u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BridgeAxis {
    EastWest = 0,
    NorthSouth = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeSpec {
    pub town: u32,
    pub wet: Tile,
    pub axis: BridgeAxis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Footbridge {
    pub id: u32,
    pub spec: BridgeSpec,
}

impl Footbridge {
    pub fn banks(&self) -> Option<[Tile; 2]> {
        self.spec.banks()
    }
}

impl BridgeSpec {
    fn banks(self) -> Option<[Tile; 2]> {
        let (x, y) = self.wet;
        Some(match self.axis {
            BridgeAxis::EastWest => [(x.checked_sub(1)?, y), (x.checked_add(1)?, y)],
            BridgeAxis::NorthSouth => [(x, y.checked_sub(1)?), (x, y.checked_add(1)?)],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeError {
    InvalidBinding,
    Boundary,
    Overlap,
    ClosedSpan,
    Capacity,
    DebitRejected,
    InvalidEncoding,
}

/// Opaque approval of geometry and current terrain, not a treasury receipt.
/// Caller must keep a single authoritative tick/terrain throughout plan and
/// commit; if it cannot, discard this plan and plan again.
#[derive(Debug)]
pub struct BridgePlan {
    side: u16,
    spec: BridgeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footbridges {
    side: u16,
    bridges: Vec<Footbridge>,
}

impl Footbridges {
    pub fn new(side: u16) -> Result<Self, BridgeError> {
        if side == 0 {
            return Err(BridgeError::InvalidBinding);
        }
        Ok(Self {
            side,
            bridges: Vec::new(),
        })
    }

    pub fn bridges(&self) -> &[Footbridge] {
        &self.bridges
    }

    fn claims(&self, spec: BridgeSpec) -> Result<[Tile; 3], BridgeError> {
        if spec.town == 0 {
            return Err(BridgeError::InvalidBinding);
        }
        let [a, b] = spec.banks().ok_or(BridgeError::Boundary)?;
        let claims = [a, spec.wet, b];
        if claims
            .iter()
            .any(|&(x, y)| x >= self.side || y >= self.side)
        {
            return Err(BridgeError::Boundary);
        }
        Ok(claims)
    }

    fn topology(&self, spec: BridgeSpec) -> Result<(), BridgeError> {
        let claims = self.claims(spec)?;
        if self.bridges.iter().any(|other| {
            let Some([a, b]) = other.banks() else {
                return true;
            };
            [a, other.spec.wet, b]
                .iter()
                .any(|tile| claims.contains(tile))
        }) {
            return Err(BridgeError::Overlap);
        }
        if self.bridges.len() == MAX_BRIDGES {
            return Err(BridgeError::Capacity);
        }
        Ok(())
    }

    /// Live shallow geometry excludes navigator water (>=160) and water which
    /// would already qualify as dry ground (<=32). Bridge grade is bank-to-bank;
    /// the submerged bed itself is not the deck.
    fn span_ok(
        &self,
        spec: BridgeSpec,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
        bank_ok: &impl Fn(&EntropyCell) -> bool,
    ) -> bool {
        let Ok([(ax, ay), (wx, wy), (bx, by)]) = self.claims(spec) else {
            return false;
        };
        let (Some(a), Some(wet), Some(b)) = (terrain(ax, ay), terrain(wx, wy), terrain(bx, by))
        else {
            return false;
        };
        let clear = |c: &EntropyCell| !c.burning && c.lava_mu == 0 && c.ice_mu == 0 && !c.is_pillar;
        let eligible_bank =
            |c: &EntropyCell| clear(c) && c.water_mu <= 32 && c.material.is_solid() && bank_ok(c);
        eligible_bank(&a)
            && eligible_bank(&b)
            && clear(&wet)
            && wet.material.is_solid()
            && (MIN_WATER..=MAX_WATER).contains(&wet.water_mu)
            && a.elevation_cm.abs_diff(b.elevation_cm) <= MAX_BANK_GRADE_CM
    }

    pub fn plan(
        &self,
        spec: BridgeSpec,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        bank_ok: impl Fn(&EntropyCell) -> bool,
    ) -> Result<BridgePlan, BridgeError> {
        self.topology(spec)?;
        if !self.span_ok(spec, &terrain, &bank_ok) {
            return Err(BridgeError::ClosedSpan);
        }
        Ok(BridgePlan {
            side: self.side,
            spec,
        })
    }

    /// Complete every owner-side check before asking the live treasury for
    /// exactly one transaction. No state or ID changes on a rejected debit.
    pub fn commit(
        &mut self,
        plan: BridgePlan,
        debit: impl FnOnce() -> bool,
    ) -> Result<u32, BridgeError> {
        if plan.side != self.side {
            return Err(BridgeError::InvalidBinding);
        }
        self.topology(plan.spec)?;
        if !debit() {
            return Err(BridgeError::DebitRejected);
        }
        let id = self.bridges.len() as u32 + 1;
        self.bridges.push(Footbridge {
            id,
            spec: plan.spec,
        });
        Ok(id)
    }

    /// Open only the two exact cardinal deck edges, in either direction.
    /// A dry bank collapsing also closes traversal from the opposite bank.
    pub fn allows(
        &self,
        from: Tile,
        to: Tile,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        bank_ok: impl Fn(&EntropyCell) -> bool,
    ) -> bool {
        self.bridges.iter().any(|bridge| {
            let Some(banks) = bridge.banks() else {
                return false;
            };
            let wet = bridge.spec.wet;
            ((from == wet && banks.contains(&to)) || (to == wet && banks.contains(&from)))
                && self.span_ok(bridge.spec, &terrain, &bank_ok)
        })
    }

    pub(crate) fn matches_builds(&self, builds: impl Iterator<Item = BridgeSpec>) -> bool {
        self.bridges.iter().map(|deck| deck.spec).eq(builds)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + ROW * self.bridges.len());
        bytes.extend_from_slice(b"AFB1");
        bytes.extend_from_slice(&self.side.to_le_bytes());
        bytes.extend_from_slice(&(self.bridges.len() as u16).to_le_bytes());
        for bridge in &self.bridges {
            bytes.extend_from_slice(&bridge.id.to_le_bytes());
            bytes.extend_from_slice(&bridge.spec.town.to_le_bytes());
            bytes.extend_from_slice(&bridge.spec.wet.0.to_le_bytes());
            bytes.extend_from_slice(&bridge.spec.wet.1.to_le_bytes());
            bytes.push(bridge.spec.axis as u8);
        }
        bytes
    }

    /// Structural validation only; durable decks may currently be inundated.
    /// Caller binds town IDs to its authoritative civic namespace.
    pub fn decode(side: u16, bytes: &[u8]) -> Result<Self, BridgeError> {
        let bad = BridgeError::InvalidEncoding;
        if bytes.len() < HEADER
            || bytes.len() > HEADER + ROW * MAX_BRIDGES
            || &bytes[..4] != b"AFB1"
        {
            return Err(bad);
        }
        let us = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let ui = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().expect("bounded row"));
        let count = usize::from(us(6));
        if us(4) != side || count > MAX_BRIDGES || bytes.len() != HEADER + ROW * count {
            return Err(bad);
        }
        let mut owner = Self::new(side)?;
        for i in (HEADER..bytes.len()).step_by(ROW) {
            let id = ui(i);
            let spec = BridgeSpec {
                town: ui(i + 4),
                wet: (us(i + 8), us(i + 10)),
                axis: match bytes[i + 12] {
                    0 => BridgeAxis::EastWest,
                    1 => BridgeAxis::NorthSouth,
                    _ => return Err(bad),
                },
            };
            if id != owner.bridges.len() as u32 + 1 {
                return Err(bad);
            }
            owner.topology(spec).map_err(|_| bad)?;
            owner.bridges.push(Footbridge { id, spec });
        }
        Ok(owner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::EntropyMaterial;
    use std::cell::Cell;

    fn cells(x: u16, y: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            water_mu: if x % 3 == 1 && y == 255 { 96 } else { 0 },
            ..Default::default()
        })
    }
    const SPEC: BridgeSpec = BridgeSpec {
        town: 1,
        wet: (253, 255),
        axis: BridgeAxis::EastWest,
    };

    #[test]
    fn exact_edges_and_live_full_span() {
        let mut state = Footbridges::new(256).unwrap();
        let plan = state.plan(SPEC, cells, |_| true).unwrap();
        assert_eq!(state.commit(plan, || true), Ok(1));
        assert!(state.allows((254, 255), (253, 255), cells, |_| true));
        assert!(state.allows((253, 255), (252, 255), cells, |_| true));
        assert!(!state.allows((252, 255), (254, 255), cells, |_| true));
        assert!(!state.allows((253, 255), (253, 254), cells, |_| true));
        for depth in [0, 32, 160, 255] {
            let flooded = |x, y| {
                cells(x, y).map(|mut c| {
                    if (x, y) == SPEC.wet {
                        c.water_mu = depth;
                    }
                    c
                })
            };
            assert!(!state.allows((252, 255), (253, 255), flooded, |_| true));
        }
        let burnt_far_bank = |x, y| {
            cells(x, y).map(|mut c| {
                c.burning = (x, y) == (254, 255);
                c
            })
        };
        assert!(!state.allows((252, 255), (253, 255), burnt_far_bank, |_| true));
        let cliff_far_bank = |x, y| {
            cells(x, y).map(|mut c| {
                if (x, y) == (254, 255) {
                    c.elevation_cm = 146;
                }
                c
            })
        };
        assert!(!state.allows((252, 255), (253, 255), cliff_far_bank, |_| true));
        assert!(state.allows((252, 255), (253, 255), cells, |_| true));
    }

    #[test]
    fn payment_and_conflict_refusal_do_not_change_state() {
        let mut state = Footbridges::new(256).unwrap();
        let p1 = state.plan(SPEC, cells, |_| true).unwrap();
        let p2 = state.plan(SPEC, cells, |_| true).unwrap();
        let p3 = state.plan(SPEC, cells, |_| true).unwrap();
        let debit = Cell::new(0);
        assert_eq!(state.commit(p1, || false), Err(BridgeError::DebitRejected));
        assert!(state.bridges().is_empty());
        assert_eq!(
            state.commit(p2, || {
                debit.set(debit.get() + 1);
                true
            }),
            Ok(1)
        );
        let before = state.encode();
        assert_eq!(
            state.commit(p3, || {
                debit.set(debit.get() + 1);
                true
            }),
            Err(BridgeError::Overlap)
        );
        assert_eq!(debit.get(), 1);
        assert_eq!(before, state.encode());
    }

    #[test]
    fn cap_and_exact_cold_state_with_malformed_rejection() {
        let mut hot = Footbridges::new(256).unwrap();
        for i in 0..MAX_BRIDGES as u16 {
            let plan = hot
                .plan(
                    BridgeSpec {
                        wet: (i * 3 + 1, 255),
                        ..SPEC
                    },
                    cells,
                    |_| true,
                )
                .unwrap();
            assert!(hot.commit(plan, || true).is_ok());
        }
        assert_eq!(
            hot.plan(SPEC, cells, |_| true).unwrap_err(),
            BridgeError::Capacity
        );
        let bytes = hot.encode();
        let cold = Footbridges::decode(256, &bytes).unwrap();
        assert_eq!(cold, hot);
        assert_eq!(cold.encode(), bytes);
        assert!(cold.allows((0, 255), (1, 255), cells, |_| true));
        assert!(Footbridges::decode(255, &bytes).is_err());
        assert!(Footbridges::decode(256, &bytes[..bytes.len() - 1]).is_err());
        for (offset, value) in [(HEADER, 2), (HEADER + 4, 0), (HEADER + 12, 2)] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            assert!(Footbridges::decode(256, &bad).is_err());
        }
    }
}
