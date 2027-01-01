// SPDX-License-Identifier: Apache-2.0
//! Settlement workshop progression. Every completed tier spends measured town
//! stores through an atomic caller hook; a survey never grants stock or points.
use crate::civilizations::{Culture, Town};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    nexus::crc32_ieee,
};

const MAX_TOWNS: usize = 12;
pub const RECEIPT_BYTES: usize = 24;
const MAGIC: &[u8; 4] = b"ABW1";
const CHECKPOINT_MAGIC: &[u8; 4] = b"ABI1";
const CHECKPOINT_HEADER: usize = 8;
const CHECKPOINT_CRC: usize = 4;
const PAID_TIERS: usize = 3;
pub const MAX_CHECKPOINT_BYTES: usize =
    CHECKPOINT_HEADER + MAX_TOWNS * PAID_TIERS * RECEIPT_BYTES + CHECKPOINT_CRC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndustryCheckpointError {
    Envelope,
    Checksum,
    InvalidReceipt,
    Clock,
    DebitUnverified,
}
impl std::fmt::Display for IndustryCheckpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "industry checkpoint: {self:?}")
    }
}
impl std::error::Error for IndustryCheckpointError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stores {
    pub food: u16,
    pub wood: u16,
    pub stone: u16,
}
impl Stores {
    pub fn from_town(t: &Town) -> Self {
        Self {
            food: t.food,
            wood: t.wood,
            stone: t.stone,
        }
    }
    fn covers(self, other: Self) -> bool {
        self.food >= other.food && self.wood >= other.wood && self.stone >= other.stone
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorkshopTier {
    #[default]
    None,
    Fieldcraft,
    Stonewright,
    Kilnworks,
}
impl WorkshopTier {
    fn next(self) -> Option<Self> {
        match self {
            Self::None => Some(Self::Fieldcraft),
            Self::Fieldcraft => Some(Self::Stonewright),
            Self::Stonewright => Some(Self::Kilnworks),
            Self::Kilnworks => None,
        }
    }
    pub fn title(self, culture: Culture) -> &'static str {
        const NAMES: [[&str; 3]; Culture::PEOPLES.len()] = [
            ["Sunreed Frames", "Fir & Flint Yard", "Brasshearth Works"],
            ["Tallow Winch", "Deepstone Wedges", "Anvilward Kiln"],
            ["Living Loom", "Rootglass Chisels", "Amberbark Oven"],
            ["Ashcord Tools", "Cinderstone Vise", "Redglass Foundry"],
            ["Spore Loom", "Capstone Grooves", "Lantern Kiln"],
            ["Ratchet Mill", "Copper Lathes", "Bellows Foundry"],
        ];
        if self == Self::None {
            "No workshop"
        } else {
            NAMES[culture as usize][self as usize - 1]
        }
    }
}

/// Measured bonuses for host work and transport, not outputs from the ledger.
/// Permille lookup is intentionally bounded even for an excessively large job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Equipment {
    pub food_permille: u16,
    pub wood_permille: u16,
    pub stone_permille: u16,
    pub carry_bonus: u8,
}
impl Default for Equipment {
    fn default() -> Self {
        Self {
            food_permille: 1000,
            wood_permille: 1000,
            stone_permille: 1000,
            carry_bonus: 0,
        }
    }
}
impl Equipment {
    pub fn apply(units: u16, permille: u16) -> u16 {
        let scaled = (u32::from(units) * u32::from(permille.clamp(1000, 1600)) + 500) / 1000;
        scaled.min(u32::from(u16::MAX)) as u16
    }
}

fn recipe(culture: Culture, tier: WorkshopTier) -> Option<Stores> {
    let [food, wood, stone] = match tier {
        WorkshopTier::None => return None,
        WorkshopTier::Fieldcraft => [4, 10, 3],
        WorkshopTier::Stonewright => [6, 12, 14],
        WorkshopTier::Kilnworks => [9, 18, 22],
    };
    Some(match culture {
        Culture::Dawnfolk => Stores {
            food: food + 2,
            wood,
            stone,
        },
        Culture::Stonekin => Stores {
            food,
            wood: wood - 2,
            stone: stone + 2,
        },
        Culture::Verdant => Stores {
            food,
            wood: wood + 3,
            stone: stone - 2,
        },
        Culture::Emberborn => Stores {
            food: food + 1,
            wood: wood + 1,
            stone,
        },
        Culture::Rivetkin => Stores {
            food: food + 1,
            wood: wood - 1,
            stone: stone + 1,
        },
        Culture::Mycelial => Stores {
            food: food + 1,
            wood: wood + 2,
            stone,
        },
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkshopSurvey {
    pub samples: u8,
    pub dry_workable: u8,
    pub mineral_faces: u8,
    pub dry_warm: u8,
    pub site_hazard: bool,
}
impl WorkshopSurvey {
    /// 5x5 square with checked coordinates; unavailable, wet, ice, fire and
    /// lava never count as constructive evidence. Stone is not advertised as
    /// a named ore: ENTROPY exposes material and durability, not a vein ID.
    pub fn sample(
        x: u16,
        y: u16,
        mut terrain: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> Self {
        let mut s = Self {
            site_hazard: true,
            ..Self::default()
        };
        for dy in -2i16..=2 {
            for dx in -2i16..=2 {
                let (Some(tx), Some(ty)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                let Some(c) = terrain(tx, ty) else {
                    continue;
                };
                s.samples += 1;
                let usable = c.material.is_solid()
                    && !c.burning
                    && c.lava_mu == 0
                    && c.ice_mu == 0
                    && c.water_mu <= 8
                    && (-120..=460).contains(&c.temp_d10);
                if dx == 0 && dy == 0 {
                    s.site_hazard = !usable;
                }
                if !usable {
                    continue;
                }
                s.dry_workable += 1;
                if c.durability >= 180
                    && matches!(
                        c.material,
                        EntropyMaterial::Stone | EntropyMaterial::Bedrock
                    )
                {
                    s.mineral_faces += 1;
                }
                if (175..=400).contains(&c.temp_d10) && c.soil_moisture_mu <= 700 {
                    s.dry_warm += 1;
                }
            }
        }
        s
    }
    fn prerequisite(self, tier: WorkshopTier) -> Result<(), IndustryBlock> {
        if self.site_hazard {
            return Err(IndustryBlock::AdverseSite);
        }
        if self.dry_workable < 5 {
            return Err(IndustryBlock::NoWorkFloor);
        }
        if tier >= WorkshopTier::Stonewright && self.mineral_faces < 2 {
            return Err(IndustryBlock::MissingMineralFace);
        }
        if tier == WorkshopTier::Kilnworks && (self.mineral_faces < 4 || self.dry_warm < 4) {
            return Err(IndustryBlock::MissingDryHeat);
        }
        Ok(())
    }
}

// Ordering is the fixed canonical tier ID, not an invented score.
impl PartialOrd for WorkshopTier {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        (*self as u8).partial_cmp(&(*other as u8))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndustryBlock {
    UnknownTown,
    StaleTick,
    Hungry,
    AdverseSite,
    NoWorkFloor,
    MissingMineralFace,
    MissingDryHeat,
    InsufficientStores,
    DebitRefused,
    DuplicateOrOutOfOrderReceipt,
}

/// An eligibility snapshot, not a scheduled purchase. The food shortfall
/// includes the required reserve; only the recipe cost is ever debited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkshopPreview {
    pub current: WorkshopTier,
    pub next: Option<WorkshopTier>,
    pub cost: Option<Stores>,
    pub shortfall: Stores,
    pub food_reserve: u16,
    pub blocker: Option<IndustryBlock>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftReceipt {
    pub town_id: u32,
    pub tick: u64,
    pub culture: Culture,
    pub tier: WorkshopTier,
    pub spent: Stores,
}
impl CraftReceipt {
    pub fn encode(self) -> [u8; RECEIPT_BYTES] {
        let mut out = [0; RECEIPT_BYTES];
        out[..4].copy_from_slice(MAGIC);
        out[4..8].copy_from_slice(&self.town_id.to_le_bytes());
        out[8..16].copy_from_slice(&self.tick.to_le_bytes());
        out[16] = self.culture as u8;
        out[17] = self.tier as u8;
        out[18..20].copy_from_slice(&self.spent.food.to_le_bytes());
        out[20..22].copy_from_slice(&self.spent.wood.to_le_bytes());
        out[22..24].copy_from_slice(&self.spent.stone.to_le_bytes());
        out
    }
    pub fn decode(raw: &[u8]) -> Option<Self> {
        if raw.len() != RECEIPT_BYTES || &raw[..4] != MAGIC {
            return None;
        }
        let get = |a, b| u16::from_le_bytes(raw[a..b].try_into().expect("fixed receipt layout"));
        let c = Self {
            town_id: u32::from_le_bytes(raw[4..8].try_into().ok()?),
            tick: u64::from_le_bytes(raw[8..16].try_into().ok()?),
            culture: *Culture::PEOPLES.get(raw[16] as usize)?,
            tier: match raw[17] {
                1 => WorkshopTier::Fieldcraft,
                2 => WorkshopTier::Stonewright,
                3 => WorkshopTier::Kilnworks,
                _ => return None,
            },
            spent: Stores {
                food: get(18, 20),
                wood: get(20, 22),
                stone: get(22, 24),
            },
        };
        c.valid().then_some(c)
    }
    fn valid(self) -> bool {
        index(self.town_id).is_some()
            && self.tick > 0
            && recipe(self.culture, self.tier) == Some(self.spent)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftOutcome {
    Completed(CraftReceipt),
    Blocked(IndustryBlock),
    Complete,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Workshop {
    tier: WorkshopTier,
    culture: Option<Culture>,
    tick: u64,
    paid: [Option<CraftReceipt>; PAID_TIERS],
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Industry {
    // The private checkpoint codec retains its original bounds. Frontier
    // workshops exist only after a verified debit and reopen by full replay.
    towns: std::collections::BTreeMap<usize, Workshop>,
    frontier: bool,
}
fn index(id: u32) -> Option<usize> {
    let i = id.checked_sub(1)? as usize;
    (i < MAX_TOWNS).then_some(i)
}

impl Industry {
    pub(crate) fn frontier() -> Self {
        Self { frontier: true, ..Self::default() }
    }
    fn slot(&self, id: u32) -> Option<usize> {
        if self.frontier { id.checked_sub(1).map(|n| n as usize) } else { index(id) }
    }
    fn workshop(&self, i: usize) -> Workshop {
        self.towns.get(&i).copied().unwrap_or_default()
    }
    pub fn tier(&self, id: u32) -> WorkshopTier {
        self.slot(id).map_or(WorkshopTier::None, |i| self.workshop(i).tier)
    }
    pub fn equipment(&self, id: u32) -> Equipment {
        let Some(i) = self.slot(id) else {
            return Equipment::default();
        };
        let w = self.workshop(i);
        let mut e = match w.tier {
            WorkshopTier::None => return Equipment::default(),
            WorkshopTier::Fieldcraft => Equipment {
                food_permille: 1100,
                wood_permille: 1150,
                stone_permille: 1020,
                carry_bonus: 1,
            },
            WorkshopTier::Stonewright => Equipment {
                food_permille: 1150,
                wood_permille: 1240,
                stone_permille: 1260,
                carry_bonus: 2,
            },
            WorkshopTier::Kilnworks => Equipment {
                food_permille: 1260,
                wood_permille: 1350,
                stone_permille: 1430,
                carry_bonus: 4,
            },
        };
        match w.culture {
            Some(Culture::Dawnfolk) => e.food_permille += 120,
            Some(Culture::Stonekin) => e.stone_permille += 150,
            Some(Culture::Verdant) => e.wood_permille += 140,
            Some(Culture::Emberborn) => e.carry_bonus += 1,
            Some(Culture::Mycelial) => e.food_permille += 80,
            Some(Culture::Rivetkin) => {
                e.wood_permille += 70;
                e.stone_permille += 70;
            }
            None => {}
        }
        e
    }
    /// Read the same rule used by `advance` at the supplied tick, without
    /// touching either the workshop or the provided town. It cannot predict
    /// later terrain, stocks, automatic scheduling, or the external debit.
    pub fn preview_next(&self, tick: u64, town: &Town, survey: WorkshopSurvey) -> WorkshopPreview {
        let unknown = Some(IndustryBlock::UnknownTown);
        let Some(i) = self.slot(town.id) else {
            return WorkshopPreview {
                blocker: unknown,
                ..WorkshopPreview::default()
            };
        };
        let w = self.workshop(i);
        let mut preview = WorkshopPreview {
            current: w.tier,
            ..WorkshopPreview::default()
        };
        if town.residents == 0 || w.culture.is_some_and(|c| c != town.culture) {
            preview.blocker = unknown;
            return preview;
        }
        preview.next = w.tier.next();
        let available = Stores::from_town(town);
        if let Some(tier) = preview.next {
            let cost = recipe(town.culture, tier).expect("only real tiers have next recipes");
            let reserve = 4 + u16::from(town.residents);
            let required = Stores {
                food: cost.food.saturating_add(reserve),
                ..cost
            };
            preview.cost = Some(cost);
            preview.food_reserve = reserve;
            preview.shortfall = Stores {
                food: required.food.saturating_sub(available.food),
                wood: required.wood.saturating_sub(available.wood),
                stone: required.stone.saturating_sub(available.stone),
            };
            preview.blocker = if tick <= w.tick {
                Some(IndustryBlock::StaleTick)
            } else if town.hungry_ticks > 0 {
                Some(IndustryBlock::Hungry)
            } else if let Err(error) = survey.prerequisite(tier) {
                Some(error)
            } else if !available.covers(required) {
                Some(IndustryBlock::InsufficientStores)
            } else {
                None
            };
        } else if tick <= w.tick {
            preview.blocker = Some(IndustryBlock::StaleTick);
        }
        preview
    }

    /// The hook MUST spend all stores from the actual id transactionally and
    /// return true only once committed. Returns before calling on any block.
    /// Caller supplies a copy of the same town record as the debit target.
    pub fn advance(
        &mut self,
        tick: u64,
        town: &Town,
        survey: WorkshopSurvey,
        debit: impl FnOnce(u32, Stores) -> bool,
    ) -> CraftOutcome {
        let preview = self.preview_next(tick, town, survey);
        if let Some(blocker) = preview.blocker {
            return CraftOutcome::Blocked(blocker);
        }
        let (Some(tier), Some(spent)) = (preview.next, preview.cost) else {
            return CraftOutcome::Complete;
        };
        let i = self.slot(town.id).expect("ready workshop has valid town ID");
        if !debit(town.id, spent) {
            return CraftOutcome::Blocked(IndustryBlock::DebitRefused);
        }
        let receipt = CraftReceipt {
            town_id: town.id,
            tick,
            culture: town.culture,
            tier,
            spent,
        };
        self.commit(i, receipt);
        CraftOutcome::Completed(receipt)
    }

    /// Rebuild recorded tiers in order using a caller that proves this exact
    /// receipt's debit is already present in the authoritative snapshot/journal.
    /// No new stock is charged during this recovery path. Do not accept
    /// untrusted receipts without checking the matching world debit record.
    pub fn replay_verified(
        &mut self,
        r: CraftReceipt,
        verify_committed_debit: impl FnOnce(&CraftReceipt) -> bool,
    ) -> Result<(), IndustryBlock> {
        let i = index(r.town_id)
            .filter(|_| r.valid())
            .ok_or(IndustryBlock::DuplicateOrOutOfOrderReceipt)?;
        let w = self.workshop(i);
        if w.tick >= r.tick
            || w.tier.next() != Some(r.tier)
            || w.culture.is_some_and(|c| c != r.culture)
        {
            return Err(IndustryBlock::DuplicateOrOutOfOrderReceipt);
        }
        if !verify_committed_debit(&r) {
            return Err(IndustryBlock::DebitRefused);
        }
        self.commit(i, r);
        Ok(())
    }
    /// Staged ABI1 checkpoint, separate from the world's normal ABJ journal.
    /// The whole paid receipt chain preserves exact tier, culture and last
    /// successful tick for every workshop. Transient failed attempts have
    /// never changed the workshop clock and intentionally carry no state.
    pub fn encode_checkpoint(&self) -> Vec<u8> {
        let receipts = || self.towns.values().flat_map(|w| w.paid.iter().flatten());
        let count = receipts().count();
        let mut out =
            Vec::with_capacity(CHECKPOINT_HEADER + count * RECEIPT_BYTES + CHECKPOINT_CRC);
        out.extend_from_slice(CHECKPOINT_MAGIC);
        out.extend_from_slice(&(count as u16).to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        for &r in receipts() {
            out.extend_from_slice(&r.encode());
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    /// Decode into a new state after validating the entire canonical
    /// envelope, chronology and every tier/recipe. The callback must be a
    /// read-only query against the original authoritative paid debit log;
    /// a CRC is not proof of payment. This never charges stores.
    pub fn decode_checkpoint_verified(
        bytes: &[u8],
        max_tick: u64,
        mut verify_debit: impl FnMut(&CraftReceipt) -> bool,
    ) -> Result<Self, IndustryCheckpointError> {
        if !(CHECKPOINT_HEADER + CHECKPOINT_CRC..=MAX_CHECKPOINT_BYTES).contains(&bytes.len())
            || &bytes[..4] != CHECKPOINT_MAGIC
            || bytes[6..8] != [0; 2]
        {
            return Err(IndustryCheckpointError::Envelope);
        }
        let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        let end = bytes.len() - CHECKPOINT_CRC;
        if count > MAX_TOWNS * PAID_TIERS || end != CHECKPOINT_HEADER + count * RECEIPT_BYTES {
            return Err(IndustryCheckpointError::Envelope);
        }
        if crc32_ieee(&bytes[..end]).to_le_bytes() != bytes[end..] {
            return Err(IndustryCheckpointError::Checksum);
        }
        let mut recovered = Self::default();
        let mut prior = (0, 0);
        let mut parsed = Vec::with_capacity(count);
        for raw in bytes[CHECKPOINT_HEADER..end].chunks_exact(RECEIPT_BYTES) {
            let r = CraftReceipt::decode(raw).ok_or(IndustryCheckpointError::InvalidReceipt)?;
            let key = (r.town_id, r.tier as u8);
            if key <= prior {
                return Err(IndustryCheckpointError::InvalidReceipt);
            }
            if r.tick > max_tick {
                return Err(IndustryCheckpointError::Clock);
            }
            recovered
                .replay_verified(r, |_| true)
                .map_err(|_| IndustryCheckpointError::InvalidReceipt)?;
            prior = key;
            parsed.push(r);
        }
        if !parsed.iter().all(&mut verify_debit) {
            return Err(IndustryCheckpointError::DebitUnverified);
        }
        Ok(recovered)
    }

    fn commit(&mut self, i: usize, r: CraftReceipt) {
        let w = self.towns.entry(i).or_default();
        w.tier = r.tier;
        w.culture = Some(r.culture);
        w.tick = r.tick;
        w.paid[r.tier as usize - 1] = Some(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn town() -> Town {
        Town {
            id: 1,
            culture: Culture::Stonekin,
            x: 9,
            y: 9,
            food: 60,
            wood: 80,
            stone: 85,
            houses: 2,
            residents: 6,
            radius: 4,
            hungry_ticks: 0,
        }
    }
    fn stone(x: u16, y: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: if (x + y) % 2 == 0 {
                EntropyMaterial::Stone
            } else {
                EntropyMaterial::Soil
            },
            temp_d10: 200,
            soil_moisture_mu: 275,
            ..Default::default()
        })
    }
    #[test]
    fn preview_matches_native_debit_and_never_changes_checkpoint() {
        let mut t = town();
        let mut industry = Industry::default();
        let survey = WorkshopSurvey::sample(t.x, t.y, stone);
        let before = industry.encode_checkpoint();
        let preview = industry.preview_next(1, &t, survey);
        let field_cost = Stores {
            food: 4,
            wood: 8,
            stone: 5,
        };
        assert_eq!(
            preview,
            WorkshopPreview {
                current: WorkshopTier::None,
                next: Some(WorkshopTier::Fieldcraft),
                cost: Some(field_cost),
                food_reserve: 10,
                ..WorkshopPreview::default()
            }
        );
        assert_eq!(industry.encode_checkpoint(), before);
        assert_eq!(t.food, 60);
        let original = t;
        let CraftOutcome::Completed(receipt) =
            industry.advance(1, &original, survey, |id, spent| {
                assert_eq!(id, t.id);
                assert_eq!(spent, field_cost);
                t.food -= spent.food;
                t.wood -= spent.wood;
                t.stone -= spent.stone;
                true
            })
        else {
            panic!("ready preview did not complete");
        };
        assert_eq!(receipt.spent, field_cost);
        assert_eq!(receipt.tier, preview.next.unwrap());
        assert_eq!(
            industry.preview_next(1, &t, survey).blocker,
            Some(IndustryBlock::StaleTick)
        );
        let next = industry.preview_next(2, &t, survey);
        assert_eq!(next.current.title(t.culture), "Tallow Winch");
        assert_eq!(next.next.unwrap().title(t.culture), "Deepstone Wedges");
        assert_eq!(
            next.cost,
            Some(Stores {
                food: 6,
                wood: 10,
                stone: 16
            })
        );
        assert_eq!(industry.equipment(t.id).stone_permille, 1170);
        let scarce = Town {
            food: 11,
            wood: 8,
            stone: 7,
            ..t
        };
        let poverty = industry.preview_next(2, &scarce, survey);
        assert_eq!(poverty.blocker, Some(IndustryBlock::InsufficientStores));
        assert_eq!(
            poverty.shortfall,
            Stores {
                food: 5,
                wood: 2,
                stone: 9
            }
        );
        let flooded = WorkshopSurvey::sample(t.x, t.y, |x, y| {
            stone(x, y).map(|cell| EntropyCell {
                water_mu: 400,
                ..cell
            })
        });
        let after = industry.encode_checkpoint();
        assert_eq!(
            industry.preview_next(2, &scarce, flooded).blocker,
            Some(IndustryBlock::AdverseSite)
        );
        let hungry = Town {
            hungry_ticks: 1,
            ..scarce
        };
        assert_eq!(
            industry.preview_next(2, &hungry, flooded).blocker,
            Some(IndustryBlock::Hungry)
        );
        assert_eq!(industry.encode_checkpoint(), after);
        assert_eq!(
            industry.advance(2, &scarce, flooded, |_, _| panic!("blocked debit")),
            CraftOutcome::Blocked(IndustryBlock::AdverseSite)
        );
        assert_eq!(industry.encode_checkpoint(), after);
    }

    #[test]
    fn payable_craft_debits_once_then_receipts_rebuild_exact_effects() {
        let mut t = town();
        let mut i = Industry::default();
        let survey = WorkshopSurvey::sample(t.x, t.y, stone);
        let mut receipts = Vec::new();
        let mut balance = Stores::from_town(&t);
        for tick in 1..=3 {
            let before = balance;
            let CraftOutcome::Completed(r) = i.advance(tick, &t, survey, |id, cost| {
                assert_eq!(id, t.id);
                assert!(balance.covers(cost));
                balance.food -= cost.food;
                balance.wood -= cost.wood;
                balance.stone -= cost.stone;
                true
            }) else {
                panic!("workshop did not progress")
            };
            assert_eq!(CraftReceipt::decode(&r.encode()), Some(r));
            assert_eq!(before.food - balance.food, r.spent.food);
            assert_eq!(before.wood - balance.wood, r.spent.wood);
            assert_eq!(before.stone - balance.stone, r.spent.stone);
            t.food = balance.food;
            t.wood = balance.wood;
            t.stone = balance.stone;
            assert_eq!(
                i.advance(tick, &t, survey, |_, _| panic!("duplicate debit")),
                CraftOutcome::Blocked(IndustryBlock::StaleTick)
            );
            receipts.push(r);
        }
        assert_eq!(i.tier(1), WorkshopTier::Kilnworks);
        assert_eq!(
            i.advance(4, &t, survey, |_, _| panic!("over-levelled")),
            CraftOutcome::Complete
        );
        assert_eq!(Equipment::apply(4, i.equipment(1).stone_permille), 6);
        let mut recovered = Industry::default();
        assert!(recovered
            .replay_verified(receipts[1], |_| panic!("out of order"))
            .is_err());
        assert!(recovered.replay_verified(receipts[0], |_| false).is_err());
        for r in &receipts {
            recovered
                .replay_verified(*r, |r| receipts.contains(r))
                .unwrap();
        }
        assert_eq!(i.equipment(1), recovered.equipment(1));
        assert!(recovered
            .replay_verified(receipts[2], |_| panic!("duplicate replay"))
            .is_err());
    }
    #[test]
    fn poor_flooded_and_cold_sites_have_distinct_real_blocks() {
        let mut i = Industry::default();
        let mut t = town();
        let survey = WorkshopSurvey::sample(t.x, t.y, stone);
        let never = |_, _| panic!("blocked workshop attempted debit");
        let wood = t.wood;
        t.wood = 1;
        assert_eq!(
            i.advance(1, &t, survey, never),
            CraftOutcome::Blocked(IndustryBlock::InsufficientStores)
        );
        t.wood = wood;
        let flooded = WorkshopSurvey::sample(t.x, t.y, |x, y| {
            stone(x, y).map(|c| EntropyCell { water_mu: 90, ..c })
        });
        assert_eq!(
            i.advance(1, &t, flooded, never),
            CraftOutcome::Blocked(IndustryBlock::AdverseSite)
        );
        assert_eq!(
            i.advance(1, &t, survey, |_, _| false),
            CraftOutcome::Blocked(IndustryBlock::DebitRefused)
        );
        assert_eq!(i.tier(1), WorkshopTier::None);
        assert!(matches!(
            i.advance(1, &t, survey, |_, _| true),
            CraftOutcome::Completed(_)
        ));
        let flat = WorkshopSurvey::sample(t.x, t.y, |x, y| {
            stone(x, y).map(|c| EntropyCell {
                material: EntropyMaterial::Soil,
                ..c
            })
        });
        assert_eq!(
            i.advance(2, &t, flat, never),
            CraftOutcome::Blocked(IndustryBlock::MissingMineralFace)
        );
        assert!(matches!(
            i.advance(2, &t, survey, |_, _| true),
            CraftOutcome::Completed(_)
        ));
        let cold = WorkshopSurvey::sample(t.x, t.y, |x, y| {
            stone(x, y).map(|c| EntropyCell { temp_d10: 30, ..c })
        });
        assert_eq!(
            i.advance(3, &t, cold, never),
            CraftOutcome::Blocked(IndustryBlock::MissingDryHeat)
        );
        assert!(matches!(
            i.advance(3, &t, survey, |_, _| true),
            CraftOutcome::Completed(_)
        ));
    }
    #[test]
    fn malformed_or_inflated_receipts_are_rejected() {
        let r = CraftReceipt {
            town_id: 1,
            tick: 9,
            culture: Culture::Verdant,
            tier: WorkshopTier::Fieldcraft,
            spent: recipe(Culture::Verdant, WorkshopTier::Fieldcraft).unwrap(),
        };
        let mut raw = r.encode();
        assert!(CraftReceipt::decode(&raw[..23]).is_none());
        raw[20] ^= 1;
        assert!(CraftReceipt::decode(&raw).is_none());
        raw = r.encode();
        raw[17] = 80;
        assert!(CraftReceipt::decode(&raw).is_none());
    }

    fn paid(i: &mut Industry, tick: u64, t: &mut Town) -> CraftReceipt {
        let mut after = Stores::from_town(t);
        let outcome = i.advance(
            tick,
            t,
            WorkshopSurvey::sample(t.x, t.y, stone),
            |id, cost| {
                assert_eq!(id, t.id);
                after.food -= cost.food;
                after.wood -= cost.wood;
                after.stone -= cost.stone;
                true
            },
        );
        let CraftOutcome::Completed(r) = outcome else {
            panic!("fixture could not afford actual advancement")
        };
        t.food = after.food;
        t.wood = after.wood;
        t.stone = after.stone;
        r
    }

    #[test]
    fn checkpoint_preserves_all_paid_progress_and_next_transaction_bytes() {
        let mut provider = Industry::default();
        let mut home = town();
        let mut other = Town {
            id: 12,
            culture: Culture::Verdant,
            ..home
        };
        let paid_other = paid(&mut provider, 16, &mut other);
        let a = paid(&mut provider, 8, &mut home);
        let b = paid(&mut provider, 24, &mut home);
        let bytes = provider.encode_checkpoint();
        let original_balances = (Stores::from_town(&home), Stores::from_town(&other));
        let mut verified = Vec::new();
        let mut cold = Industry::decode_checkpoint_verified(&bytes, 24, |r| {
            verified.push(*r);
            [a, b, paid_other].contains(r)
        })
        .unwrap();
        assert_eq!(verified, [a, b, paid_other]);
        assert_eq!(provider, cold);
        assert_eq!(cold.encode_checkpoint(), bytes);
        assert_eq!(
            original_balances,
            (Stores::from_town(&home), Stores::from_town(&other))
        );

        let mut clone = home;
        for i in [&mut provider, &mut cold] {
            let survey = WorkshopSurvey::sample(home.x, home.y, stone);
            assert_eq!(
                i.advance(24, &home, survey, |_, _| panic!("stale attempted debit")),
                CraftOutcome::Blocked(IndustryBlock::StaleTick)
            );
            assert_eq!(
                i.advance(25, &home, survey, |_, _| false),
                CraftOutcome::Blocked(IndustryBlock::DebitRefused)
            );
            assert_eq!(i.encode_checkpoint(), bytes);
        }
        assert_eq!(
            paid(&mut provider, 32, &mut home),
            paid(&mut cold, 32, &mut clone)
        );
        assert_eq!(Stores::from_town(&home), Stores::from_town(&clone));
        assert_eq!(provider.encode_checkpoint(), cold.encode_checkpoint());
    }

    #[test]
    fn checkpoint_rejects_duplicate_future_unpaid_and_corrupt_receipts() {
        let mut i = Industry::default();
        let mut town = town();
        let _ = paid(&mut i, 10, &mut town);
        let latest = paid(&mut i, 20, &mut town);
        let raw = i.encode_checkpoint();
        let no_verify = |_: &CraftReceipt| panic!("malformed envelope invoked verification");
        assert_eq!(
            Industry::decode_checkpoint_verified(&raw[..raw.len() - 1], 99, no_verify),
            Err(IndustryCheckpointError::Envelope)
        );
        assert_eq!(
            Industry::decode_checkpoint_verified(&raw, 19, no_verify),
            Err(IndustryCheckpointError::Clock)
        );
        assert_eq!(
            Industry::decode_checkpoint_verified(&raw, 20, |r| r != &latest),
            Err(IndustryCheckpointError::DebitUnverified)
        );
        let mut damaged = raw.clone();
        damaged[CHECKPOINT_HEADER + 17] ^= 1;
        assert_eq!(
            Industry::decode_checkpoint_verified(&damaged, 99, no_verify),
            Err(IndustryCheckpointError::Checksum)
        );

        for replacement in [
            raw[CHECKPOINT_HEADER..CHECKPOINT_HEADER + RECEIPT_BYTES].to_vec(),
            CraftReceipt { tick: 10, ..latest }.encode().to_vec(),
            CraftReceipt {
                spent: Stores {
                    food: latest.spent.food + 1,
                    ..latest.spent
                },
                ..latest
            }
            .encode()
            .to_vec(),
        ] {
            let mut forged = raw.clone();
            let end = forged.len() - CHECKPOINT_CRC;
            forged[end - RECEIPT_BYTES..end].copy_from_slice(&replacement);
            let crc = crc32_ieee(&forged[..end]).to_le_bytes();
            forged[end..].copy_from_slice(&crc);
            assert_eq!(
                Industry::decode_checkpoint_verified(&forged, 99, no_verify),
                Err(IndustryCheckpointError::InvalidReceipt)
            );
        }
        assert_eq!(i.encode_checkpoint(), raw);
    }
}

impl Industry {
    /// Reconstitute paid tiers using the authenticated owner's ordered receipts.
    /// This does not charge any town or change the legacy twelve-town codec.
    pub(crate) fn from_paid_frontier(receipts: &[CraftReceipt], tick: u64) -> Option<Self> {
        let mut state = Self::frontier();
        for &r in receipts {
            let id = state.slot(r.town_id)?;
            let old = state.workshop(id);
            if r.tick > tick || r.tick <= old.tick || old.tier.next() != Some(r.tier)
                || old.culture.is_some_and(|c| c != r.culture)
                || recipe(r.culture, r.tier) != Some(r.spent)
            {
                return None;
            }
            state.commit(id, r);
        }
        Some(state)
    }
}
