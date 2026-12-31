//! Detached farmhand owner qualification. Not installed by existing ACS/ACP
//! and not a portable journal or a crop payment witness. Decoding checks
//! namespace integrity only; activation also needs authenticated paired
//! provenance from the actual live journal/owner. No orders are applied here.
use crate::{
    checkpoint_sections::{supports_stage_side, Binding},
    civilizations::Civilizations,
    crop_plots::CropPlots,
    FarmhandOrder, World,
};
use std::collections::{BTreeMap, BTreeSet};

const HEADER: usize = 24;
const ROW: usize = 16;
const MAX_ORDERS: usize = 12; // native civic town budget
pub(crate) const MAX_BYTES: usize = HEADER + MAX_ORDERS * ROW;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FarmhandCheckpointError {
    Binding,
    Shape,
    Town,
    Plot,
    Worker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StagedFarmhands {
    binding: Binding,
    orders: BTreeMap<u32, FarmhandOrder>,
}

impl StagedFarmhands {
    pub(crate) fn capture(world: &World) -> Result<Option<Self>, FarmhandCheckpointError> {
        if !world.farmhand_history {
            // Absence is the original never-assigned state. Keep old cache
            // contents and canonical world bytes exactly as they were.
            return if world.farmhands.is_empty() {
                Ok(None)
            } else {
                Err(FarmhandCheckpointError::Shape)
            };
        }
        let staged = Self {
            binding: Binding {
                seed: world.seed(),
                side: world.side(),
                tick: world.tick(),
            },
            orders: world.farmhands.clone(),
        };
        staged.validate(world.civilizations(), world.crops())?;
        Ok(Some(staged))
    }

    pub(crate) fn orders(&self) -> impl ExactSizeIterator<Item = (u32, FarmhandOrder)> + '_ {
        self.orders.iter().map(|(&town, &order)| (town, order))
    }

    fn validate(
        &self,
        civic: &Civilizations,
        crops: Option<&CropPlots>,
    ) -> Result<(), FarmhandCheckpointError> {
        use FarmhandCheckpointError::*;
        if !supports_stage_side(self.binding.side) || self.binding.tick == u64::MAX {
            return Err(Binding);
        }
        if self.orders.len() > MAX_ORDERS {
            return Err(Shape);
        }
        let mut plot_ids = BTreeSet::new();
        let mut worker_ids = BTreeSet::new();
        for (town, order) in self.orders() {
            if !civic
                .towns()
                .iter()
                .any(|t| t.id == town && t.residents > 0)
            {
                return Err(Town);
            }
            let p = crops
                .and_then(|c| {
                    c.plots()
                        .iter()
                        .find(|p| p.id() == order.plot && p.town() == town)
                })
                .ok_or(Plot)?;
            let (x, y) = p.tile();
            if x >= self.binding.side
                || y >= self.binding.side
                || civic.owner_at(x, y) != Some(town)
                || !plot_ids.insert(order.plot)
            {
                return Err(Plot);
            }
            // The staged CIV loader checks actual Cortex ID/handle. Farm
            // assignment can persist while a real worker is temporarily away.
            // Availability at this instant is not a reason to erase an order.
            if !worker_ids.insert(order.worker)
                || !civic.workers().iter().any(|w| {
                    w.id == order.worker
                        && w.town == town
                        && w.hp > 0
                        && w.x < self.binding.side
                        && w.y < self.binding.side
                })
            {
                return Err(Worker);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + ROW * self.orders.len());
        out.extend_from_slice(b"FRMH");
        out.extend_from_slice(&self.binding.side.to_le_bytes());
        out.extend_from_slice(&self.binding.seed.to_le_bytes());
        out.extend_from_slice(&self.binding.tick.to_le_bytes());
        out.push(1); // history is true; absent section represents false
        out.push(self.orders.len() as u8);
        for (town, order) in self.orders() {
            out.extend_from_slice(&town.to_le_bytes());
            out.extend_from_slice(&order.plot.to_le_bytes());
            out.extend_from_slice(&order.worker.to_le_bytes());
        }
        out
    }

    pub(crate) fn decode(
        bytes: &[u8],
        binding: Binding,
        civic: &Civilizations,
        crops: Option<&CropPlots>,
    ) -> Result<Self, FarmhandCheckpointError> {
        use FarmhandCheckpointError::*;
        if !(HEADER..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != b"FRMH" {
            return Err(Shape);
        }
        if bytes[4..6] != binding.side.to_le_bytes()
            || bytes[6..14] != binding.seed.to_le_bytes()
            || bytes[14..22] != binding.tick.to_le_bytes()
        {
            return Err(Binding);
        }
        let count = usize::from(bytes[23]);
        if bytes[22] != 1 || count > MAX_ORDERS || bytes.len() != HEADER + count * ROW {
            return Err(Shape);
        }
        let mut prior = 0;
        let mut orders = BTreeMap::new();
        for row in bytes[HEADER..].chunks_exact(ROW) {
            let town = u32::from_le_bytes(row[..4].try_into().expect("fixed farmhand row"));
            let plot = u64::from_le_bytes(row[4..12].try_into().expect("fixed farmhand row"));
            let worker = u32::from_le_bytes(row[12..16].try_into().expect("fixed farmhand row"));
            if town <= prior || plot == 0 || worker == 0 {
                return Err(Shape);
            }
            orders.insert(town, FarmhandOrder { plot, worker });
            prior = town;
        }
        let staged = Self { binding, orders };
        staged.validate(civic, crops)?;
        if staged.encode() != bytes {
            return Err(Shape);
        }
        Ok(staged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::{Command, Journal, Receipt},
        Preset,
    };
    use eidolith::entropy::EntropyMaterial;

    fn meadow(w: &World) -> (u16, u16) {
        (8..24)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .into_iter()
                    .all(|(x, y)| {
                        w.cell(x, y).is_some_and(|c| {
                            c.material == EntropyMaterial::Soil
                                && c.water_mu == 0
                                && c.soil_moisture_mu >= 260
                                && (120..=320).contains(&c.temp_d10)
                        })
                    })
            })
            .expect("known suitable meadow")
    }

    #[test]
    fn real_portable_crop_worker_and_cleared_history_roundtrip() {
        let mut j = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        assert_eq!(StagedFarmhands::capture(&w).unwrap(), None);
        let (x, y) = meadow(&w);
        assert_eq!(
            j.commit(
                &mut w,
                Command::Found {
                    culture: Culture::Dawnfolk,
                    x,
                    y
                }
            )
            .unwrap(),
            Receipt::Found(1)
        );
        let Receipt::CropPlanted(id) = j
            .commit(
                &mut w,
                Command::PlantCrop {
                    town: 1,
                    x: x + 1,
                    y: y + 1,
                },
            )
            .unwrap()
        else {
            panic!("native paid crop not planted");
        };
        assert_eq!(StagedFarmhands::capture(&w).unwrap(), None);
        let Receipt::FarmhandAssigned { town, order } =
            j.commit(&mut w, Command::AssignFarmhand(id)).unwrap()
        else {
            panic!("native town did not assign real worker");
        };
        let state = w.canonical_bytes().unwrap();
        let owner = StagedFarmhands::capture(&w).unwrap().unwrap();
        let bytes = owner.encode();
        let (_, cold) = Journal::reopen(&j.encode()).unwrap();
        let got =
            StagedFarmhands::decode(&bytes, owner.binding, cold.civilizations(), cold.crops())
                .unwrap();
        assert_eq!(got, owner);
        assert_eq!(got.orders().collect::<Vec<_>>(), vec![(town, order)]);
        assert_eq!(cold.canonical_bytes().unwrap(), state);
        assert_eq!(w.canonical_bytes().unwrap(), state);
        assert!(crate::staged_world_checkpoint::capture_staged_world(&w).is_err());

        let decoded = |bytes: &[u8]| {
            StagedFarmhands::decode(bytes, owner.binding, cold.civilizations(), cold.crops())
        };
        assert_eq!(
            decoded(&bytes[..bytes.len() - 1]),
            Err(FarmhandCheckpointError::Shape)
        );
        for (offset, error) in [
            (4, FarmhandCheckpointError::Binding),
            (22, FarmhandCheckpointError::Shape),
            (24, FarmhandCheckpointError::Town),
            (28, FarmhandCheckpointError::Plot),
            (36, FarmhandCheckpointError::Worker),
        ] {
            let mut forged = bytes.clone();
            // Preserve nonzero row fields except when testing the flags.
            forged[offset] = if offset == 22 { 0 } else { 250 };
            assert_eq!(decoded(&forged), Err(error));
        }
        let mut duplicate = bytes.clone();
        duplicate[23] = 2;
        duplicate.extend_from_slice(&bytes[HEADER..]);
        assert_eq!(decoded(&duplicate), Err(FarmhandCheckpointError::Shape));
        assert_eq!(
            StagedFarmhands::decode(&bytes, owner.binding, cold.civilizations(), None),
            Err(FarmhandCheckpointError::Plot)
        );

        assert_eq!(
            j.commit(&mut w, Command::ClearFarmhand(town)).unwrap(),
            Receipt::FarmhandCleared(town)
        );
        let (_, cleared) = Journal::reopen(&j.encode()).unwrap();
        let retained = StagedFarmhands::capture(&cleared).unwrap().unwrap();
        assert_eq!(retained.orders().len(), 0);
        assert_eq!(retained.encode().len(), HEADER);
        assert_eq!(
            StagedFarmhands::decode(
                &retained.encode(),
                retained.binding,
                cleared.civilizations(),
                cleared.crops()
            )
            .unwrap(),
            retained
        );
        assert!(crate::staged_world_checkpoint::capture_staged_world(&cleared).is_err());
    }
}
