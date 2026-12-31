//! Optional real crop growth. The app owns town leases, seed debits, and
//! native food credit. This module never creates food outside harvest.
use eidolith::entropy::{EntropyCell, EntropyMaterial};

pub type Tile = (u16, u16);
pub const MAX_PLOTS: usize = 24;
pub const MAX_PER_TOWN: usize = 4;
pub const GROWTH_REQUIRED: u8 = 12;
const MAX_STRESS: u8 = 7;
const MAX_AGE: u64 = 96;
const FLOOD: u32 = 32;
const PREFIX: u64 = 0x4352_0000_0000_0000;
const END_ID: u64 = PREFIX | 0x0000_ffff_ffff_ffff;
const HEADER: usize = 23;
const RECORD: usize = 26;
pub const MAX_BYTES: usize = HEADER + MAX_PLOTS * RECORD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropSite {
    pub cell: EntropyCell,
    /// Authoritative or explicitly authored ambient light, normalized to 0–255.
    pub light: u8,
}
impl CropSite {
    fn viable(self) -> bool {
        let c = self.cell;
        c.material == EntropyMaterial::Soil
            && c.water_mu < FLOOD
            && c.lava_mu == 0
            && c.ice_mu == 0
            && !c.burning
            && (30..=410).contains(&c.temp_d10)
    }
    fn growth(self) -> u8 {
        if !self.viable() || self.light < 48 || self.cell.soil_moisture_mu < 120 {
            0
        } else if self.light >= 112
            && self.cell.soil_moisture_mu >= 260
            && (120..=320).contains(&self.cell.temp_d10)
        {
            2
        } else {
            1
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropError {
    Invalid,
    Ineligible,
    Full,
    NoPayment,
    NotReady,
    Unknown,
    CreditRejected,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropEvent {
    Matured,
    Abandoned,
    Failed,
    Harvested,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropReceipt {
    pub id: u64,
    pub tick: u64,
    pub town: u32,
    pub tile: Tile,
    pub event: CropEvent,
    /// Nonzero only after successful native credit.
    pub food: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropPlot {
    id: u64,
    town: u32,
    tile: Tile,
    planted: u64,
    growth: u8,
    stress: u8,
}
impl CropPlot {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn town(&self) -> u32 {
        self.town
    }
    pub fn tile(&self) -> Tile {
        self.tile
    }
    pub fn planted_tick(&self) -> u64 {
        self.planted
    }
    pub fn growth(&self) -> u8 {
        self.growth
    }
    pub fn stress(&self) -> u8 {
        self.stress
    }
    pub fn is_mature(&self) -> bool {
        self.growth == GROWTH_REQUIRED
    }
    fn receipt(self, tick: u64, event: CropEvent, food: u16) -> CropReceipt {
        CropReceipt {
            id: self.id,
            tick,
            town: self.town,
            tile: self.tile,
            event,
            food,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropPlots {
    side: u16,
    tick: u64,
    next: u64,
    live: Vec<CropPlot>,
}
impl CropPlots {
    pub fn new(side: u16, tick: u64) -> Result<Self, CropError> {
        if side == 0 {
            return Err(CropError::Invalid);
        }
        Ok(Self {
            side,
            tick,
            next: PREFIX + 1,
            live: Vec::new(),
        })
    }
    pub fn plots(&self) -> &[CropPlot] {
        &self.live
    }

    /// The callback must debit the actual host seed payment and return true,
    /// or leave the host unchanged and return false.
    pub fn plant(
        &mut self,
        town: u32,
        tile: Tile,
        lease: impl Fn(u32, Tile) -> bool,
        terrain: impl Fn(Tile) -> CropSite,
        pay: impl FnOnce() -> bool,
    ) -> Result<u64, CropError> {
        if tile.0 >= self.side
            || tile.1 >= self.side
            || self.live.iter().any(|p| p.tile == tile)
            || !lease(town, tile)
            || !terrain(tile).viable()
        {
            return Err(CropError::Ineligible);
        }
        if self.next == END_ID
            || self.live.len() >= MAX_PLOTS
            || self.live.iter().filter(|p| p.town == town).count() >= MAX_PER_TOWN
        {
            return Err(CropError::Full);
        }
        if !pay() {
            return Err(CropError::NoPayment);
        }
        let id = self.next;
        self.next += 1;
        self.live.push(CropPlot {
            id,
            town,
            tile,
            planted: self.tick,
            growth: 0,
            stress: 0,
        });
        Ok(id)
    }

    pub fn step(
        &mut self,
        tick: u64,
        lease: impl Fn(u32, Tile) -> bool,
        terrain: impl Fn(Tile) -> CropSite,
    ) -> Result<Vec<CropReceipt>, CropError> {
        if self.tick.checked_add(1) != Some(tick) {
            return Err(CropError::Invalid);
        }
        self.tick = tick;
        let mut receipts = Vec::new();
        self.live.retain_mut(|p| {
            if !lease(p.town, p.tile) {
                receipts.push(p.receipt(tick, CropEvent::Abandoned, 0));
                return false;
            }
            let site = terrain(p.tile);
            if !site.viable() || tick - p.planted >= MAX_AGE {
                receipts.push(p.receipt(tick, CropEvent::Failed, 0));
                return false;
            }
            let growth = site.growth();
            if growth == 0 {
                p.stress += 1;
                if p.stress >= MAX_STRESS {
                    receipts.push(p.receipt(tick, CropEvent::Failed, 0));
                    return false;
                }
            } else {
                p.stress = p.stress.saturating_sub(1);
                if !p.is_mature() {
                    p.growth = (p.growth + growth).min(GROWTH_REQUIRED);
                    if p.is_mature() {
                        receipts.push(p.receipt(tick, CropEvent::Matured, 0));
                    }
                }
            }
            true
        });
        Ok(receipts)
    }

    /// Successful native credit consumes the plot. A rejected credit must be
    /// side effect free: the caller may retry, and the same plot stays live.
    pub fn harvest(
        &mut self,
        id: u64,
        lease: impl Fn(u32, Tile) -> bool,
        terrain: impl Fn(Tile) -> CropSite,
        credit: impl FnOnce(u32, u16) -> bool,
    ) -> Result<CropReceipt, CropError> {
        let at = self
            .live
            .iter()
            .position(|p| p.id == id)
            .ok_or(CropError::Unknown)?;
        let p = self.live[at];
        if !lease(p.town, p.tile) || !terrain(p.tile).viable() {
            return Err(CropError::Ineligible);
        }
        if !p.is_mature() {
            return Err(CropError::NotReady);
        }
        let food = 8 - u16::from(p.stress);
        if !credit(p.town, food) {
            return Err(CropError::CreditRejected);
        }
        self.live.remove(at);
        Ok(p.receipt(self.tick, CropEvent::Harvested, food))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut dst = Vec::with_capacity(MAX_BYTES);
        dst.extend(b"ACP1");
        dst.extend(self.side.to_le_bytes());
        dst.extend(self.tick.to_le_bytes());
        dst.extend(self.next.to_le_bytes());
        dst.push(self.live.len() as u8);
        for p in &self.live {
            dst.extend(p.id.to_le_bytes());
            dst.extend(p.town.to_le_bytes());
            dst.extend(p.tile.0.to_le_bytes());
            dst.extend(p.tile.1.to_le_bytes());
            dst.extend(p.planted.to_le_bytes());
            dst.extend([p.growth, p.stress]);
        }
        dst
    }
    pub fn decode(mut bytes: &[u8], side: u16, tick: u64) -> Result<Self, CropError> {
        let bad = CropError::Invalid;
        if bytes.len() > MAX_BYTES
            || take::<4>(&mut bytes)? != *b"ACP1"
            || u16::from_le_bytes(take(&mut bytes)?) != side
            || u64::from_le_bytes(take(&mut bytes)?) != tick
        {
            return Err(bad);
        }
        let mut value = Self::new(side, tick)?;
        value.next = u64::from_le_bytes(take(&mut bytes)?);
        let [count] = take(&mut bytes)?;
        if !(PREFIX + 1..=END_ID).contains(&value.next)
            || count as usize > MAX_PLOTS
            || bytes.len() != count as usize * RECORD
        {
            return Err(bad);
        }
        let mut prev = PREFIX;
        for _ in 0..count {
            let id = u64::from_le_bytes(take(&mut bytes)?);
            let town = u32::from_le_bytes(take(&mut bytes)?);
            let tile = (
                u16::from_le_bytes(take(&mut bytes)?),
                u16::from_le_bytes(take(&mut bytes)?),
            );
            let planted = u64::from_le_bytes(take(&mut bytes)?);
            let [growth, stress] = take(&mut bytes)?;
            let age = tick.checked_sub(planted).ok_or(bad)?;
            if id <= prev
                || id >= value.next
                || tile.0 >= side
                || tile.1 >= side
                || age >= MAX_AGE
                || growth > GROWTH_REQUIRED
                || stress >= MAX_STRESS
                || u64::from(growth) > age * 2
                || u64::from(stress) > age
                || value.live.iter().any(|p| p.tile == tile)
                || value.live.iter().filter(|p| p.town == town).count() >= MAX_PER_TOWN
            {
                return Err(bad);
            }
            value.live.push(CropPlot {
                id,
                town,
                tile,
                planted,
                growth,
                stress,
            });
            prev = id;
        }
        Ok(value)
    }
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], CropError> {
    let head = bytes.get(..N).ok_or(CropError::Invalid)?;
    *bytes = &bytes[N..];
    head.try_into().map_err(|_| CropError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn lease(town: u32, _: Tile) -> bool {
        town == 3
    }
    fn site(moisture: u16) -> CropSite {
        CropSite {
            cell: EntropyCell {
                material: EntropyMaterial::Soil,
                soil_moisture_mu: moisture,
                ..EntropyCell::default()
            },
            light: 170,
        }
    }

    #[test]
    fn irrigation_reaches_real_maturity_but_dry_rows_fail() {
        let mut wet = CropPlots::new(24, 20).unwrap();
        let id = wet.plant(3, (2, 3), lease, |_| site(500), || true).unwrap();
        let mut dry = wet.clone();
        for tick in 21..26 {
            assert!(wet.step(tick, lease, |_| site(500)).unwrap().is_empty());
            assert!(dry.step(tick, lease, |_| site(90)).unwrap().is_empty());
        }
        let bytes = wet.encode();
        let mut cold = CropPlots::decode(&bytes, 24, 25).unwrap();
        let matured = wet.step(26, lease, |_| site(500)).unwrap();
        assert_eq!(matured, cold.step(26, lease, |_| site(500)).unwrap());
        assert_eq!(matured[0].event, CropEvent::Matured);
        assert_eq!(matured[0].food, 0);
        assert_eq!(matured[0].id, id);
        dry.step(26, lease, |_| site(90)).unwrap();
        assert_eq!(
            dry.step(27, lease, |_| site(90)).unwrap()[0].event,
            CropEvent::Failed
        );
        assert!(dry.plots().is_empty());
    }

    #[test]
    fn harvest_is_exclusive_and_does_not_credit_flooded_or_abandoned_crop() {
        let mut farm = CropPlots::new(24, 0).unwrap();
        let id = farm
            .plant(3, (2, 3), lease, |_| site(500), || true)
            .unwrap();
        assert_eq!(
            farm.harvest(id, lease, |_| site(500), |_, _| panic!()),
            Err(CropError::NotReady)
        );
        for tick in 1..=6 {
            farm.step(tick, lease, |_| site(500)).unwrap();
        }
        let before = farm.encode();
        let flood = |_| {
            let mut s = site(500);
            s.cell.water_mu = FLOOD;
            s
        };
        assert_eq!(
            farm.harvest(id, lease, flood, |_, _| panic!()),
            Err(CropError::Ineligible)
        );
        assert_eq!(
            farm.harvest(id, |_, _| false, |_| site(500), |_, _| panic!()),
            Err(CropError::Ineligible)
        );
        assert_eq!(
            farm.harvest(id, lease, |_| site(500), |_, _| false),
            Err(CropError::CreditRejected)
        );
        assert_eq!(farm.encode(), before);
        let mut abandoned = farm.clone();
        assert_eq!(
            abandoned.step(7, |_, _| false, |_| site(500)).unwrap()[0].event,
            CropEvent::Abandoned
        );
        let mut drowned = farm.clone();
        assert_eq!(
            drowned.step(7, lease, flood).unwrap()[0].event,
            CropEvent::Failed
        );
        let stock = Cell::new(0);
        let credit = |town, qty| {
            assert_eq!(town, 3);
            stock.set(stock.get() + qty);
            true
        };
        assert_eq!(
            farm.harvest(id, lease, |_| site(500), credit).unwrap().food,
            8
        );
        assert_eq!(
            farm.harvest(id, lease, |_| site(500), credit),
            Err(CropError::Unknown)
        );
        assert_eq!(stock.get(), 8);
    }

    #[test]
    fn seed_callback_runs_only_after_admission_and_codec_is_bounded() {
        let mut farm = CropPlots::new(24, 412).unwrap();
        let eligible = |_, _| true;
        assert_eq!(
            farm.plant(3, (24, 3), eligible, |_| site(500), || panic!()),
            Err(CropError::Ineligible)
        );
        assert_eq!(
            farm.plant(3, (2, 3), eligible, |_| site(500), || false),
            Err(CropError::NoPayment)
        );
        let calls = Cell::new(0);
        for x in 0..MAX_PLOTS as u16 {
            farm.plant(
                u32::from(x) / 4,
                (x, 3),
                eligible,
                |_| site(500),
                || {
                    calls.set(calls.get() + 1);
                    true
                },
            )
            .unwrap();
        }
        assert_eq!(calls.get(), MAX_PLOTS);
        assert_eq!(
            farm.plant(999, (0, 12), eligible, |_| site(500), || panic!()),
            Err(CropError::Full)
        );
        let bytes = farm.encode();
        assert_eq!(bytes.len(), MAX_BYTES);
        assert_eq!(CropPlots::decode(&bytes, 24, 412), Ok(farm));
        for len in 0..bytes.len() {
            assert_eq!(
                CropPlots::decode(&bytes[..len], 24, 412),
                Err(CropError::Invalid)
            );
        }
        let mut wrong = bytes;
        wrong[HEADER + 24] = GROWTH_REQUIRED;
        assert_eq!(CropPlots::decode(&wrong, 24, 412), Err(CropError::Invalid));
    }

    #[test]
    fn cold_dark_and_shade_do_not_generate_growth() {
        let mut base = CropPlots::new(24, 0).unwrap();
        base.plant(3, (5, 7), lease, |_| site(500), || true)
            .unwrap();
        let mut shade = base.clone();
        let mut ice = base.clone();
        base.step(1, lease, |_| site(500)).unwrap();
        shade
            .step(1, lease, |_| CropSite {
                light: 43,
                ..site(500)
            })
            .unwrap();
        assert_eq!(
            ice.step(1, lease, |_| {
                let mut s = site(500);
                s.cell.ice_mu = 1;
                s
            })
            .unwrap()[0]
                .event,
            CropEvent::Failed
        );
        assert_eq!(base.plots()[0].growth(), 2);
        assert_eq!(shade.plots()[0].growth(), 0);
    }
}

#[cfg(test)]
mod edge_256 {
    use super::*;
    use crate::{
        civilizations::{Civilizations, Culture},
        crop_lease, crop_site,
        industry::Stores,
    };
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};

    #[test]
    fn exact_edge_plots_pay_native_seeds_continue_cold_and_credit_once() {
        let mut ground = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let soil = EntropyCell {
            material: EntropyMaterial::Soil,
            soil_moisture_mu: 650,
            ..Default::default()
        };
        for x in 253..=255 {
            ground.set_cell(x, 255, soil).unwrap();
        }
        let mut hot_civ = Civilizations::new(87, 256);
        let native = |x, y| ground.get_cell(i32::from(x), i32::from(y));
        assert_eq!(hot_civ.found(Culture::Dawnfolk, 253, 255, native), Some(1));
        let mut hot = CropPlots::new(256, 0).unwrap();
        let mut ids = Vec::new();
        for p in [(255, 255), (254, 255)] {
            let lease = crop_lease(&hot_civ, 1, p);
            ids.push(
                hot.plant(
                    1,
                    p,
                    |_, _| lease,
                    |p| crop_site(&ground, 170, p),
                    || {
                        hot_civ.try_debit_industry(
                            1,
                            Stores {
                                food: 2,
                                wood: 0,
                                stone: 0,
                            },
                        )
                    },
                )
                .unwrap(),
            );
        }
        assert_eq!(hot_civ.towns()[0].food, 14);
        assert_eq!(
            hot.plant(
                1,
                (256, 255),
                |_, _| panic!("invalid site assessed"),
                |_| panic!(),
                || panic!()
            ),
            Err(CropError::Ineligible)
        );
        for tick in 1..=3 {
            hot_civ.step_measured(tick, native, |_| Default::default(), |_, _, _, _| 0);
            hot.step(
                tick,
                |town, p| crop_lease(&hot_civ, town, p),
                |p| crop_site(&ground, 170, p),
            )
            .unwrap();
        }
        let snap = hot.encode();
        let mut cold = CropPlots::decode(&snap, 256, 3).unwrap();
        let mut cold_civ = Civilizations::decode_civic_checkpoint(
            &hot_civ.encode_civic_checkpoint().unwrap(),
            87,
            256,
            3,
        )
        .unwrap();
        assert_eq!(cold.encode(), snap);
        assert!(matches!(
            CropPlots::decode(&snap, 128, 3),
            Err(CropError::Invalid)
        ));
        assert!(matches!(CropPlots::new(0, 0), Err(CropError::Invalid)));
        ground
            .set_cell(
                254,
                255,
                EntropyCell {
                    water_mu: 64,
                    ..soil
                },
            )
            .unwrap();
        let native = |x, y| ground.get_cell(i32::from(x), i32::from(y));
        for tick in 4..=6 {
            for civ in [&mut hot_civ, &mut cold_civ] {
                civ.step_measured(tick, native, |_| Default::default(), |_, _, _, _| 0);
            }
            let events = hot
                .step(
                    tick,
                    |t, p| crop_lease(&hot_civ, t, p),
                    |p| crop_site(&ground, 170, p),
                )
                .unwrap();
            assert_eq!(
                events,
                cold.step(
                    tick,
                    |t, p| crop_lease(&cold_civ, t, p),
                    |p| crop_site(&ground, 170, p)
                )
                .unwrap()
            );
            if tick == 4 {
                assert_eq!(
                    (
                        events[0].id,
                        events[0].tile,
                        events[0].event,
                        events[0].food
                    ),
                    (ids[1], (254, 255), CropEvent::Failed, 0)
                );
            }
            if tick == 6 {
                assert_eq!(
                    (events[0].id, events[0].tile, events[0].event),
                    (ids[0], (255, 255), CropEvent::Matured)
                );
            }
        }
        let apply = |plots: &mut CropPlots, civ: &mut Civilizations| {
            let leased = crop_lease(civ, 1, (255, 255));
            let food = civ.towns()[0].food;
            let receipt = plots
                .harvest(
                    ids[0],
                    |_, _| leased,
                    |p| crop_site(&ground, 170, p),
                    |t, f| civ.try_credit_crop(t, f),
                )
                .unwrap();
            assert_eq!(civ.towns()[0].food, food + receipt.food);
            assert_eq!(
                plots.harvest(ids[0], |_, _| true, |_| panic!(), |_, _| panic!()),
                Err(CropError::Unknown)
            );
            receipt
        };
        assert_eq!(
            apply(&mut hot, &mut hot_civ),
            apply(&mut cold, &mut cold_civ)
        );
        assert_eq!(hot.encode(), cold.encode());
        assert_eq!(hot_civ.state_hash(), cold_civ.state_hash());
    }
}
