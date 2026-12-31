//! Engine-native fictional specimen authoring. Cards and their phenotypes
//! are not live actors, habitat proofs, or authored animation assets.
use crate::trait_cards::{TraitCard, TraitCardError};
use eidolith_ethelia::{
    blueprint::{
        CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism,
        RegionalEnvironment,
    },
    taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId},
};

pub const CATALOGUE_SIZE: usize = 51;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogEntry {
    pub kingdom: KingdomId,
    pub plan: BodyPlan,
}

impl CatalogEntry {
    pub fn from_codes(kingdom: u8, plan: u8) -> Option<Self> {
        let choice = Self {
            kingdom: KingdomId::try_from_u8(kingdom)?,
            plan: BodyPlan::try_from_u8(plan)?,
        };
        choice.is_preferred().then_some(choice)
    }

    pub fn is_preferred(self) -> bool {
        self.kingdom.preferred_plans().contains(&self.plan)
    }
}

/// Stable engine catalogue order: kingdoms by discriminant and the
/// declared native order within their preferred body plans.
pub fn catalogue() -> impl Iterator<Item = CatalogEntry> {
    KingdomId::ALL.into_iter().flat_map(|kingdom| {
        kingdom
            .preferred_plans()
            .iter()
            .copied()
            .map(move |plan| CatalogEntry { kingdom, plan })
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    /// Only a portable design: not yet promoted to any live world registry.
    /// This is separate from the engine's Dormant developmental stage.
    CardOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuthoredSpecimen {
    pub card: TraitCard,
    pub organism: ExpressedOrganism,
    pub availability: Availability,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StudioError {
    UnpreferredPair,
    Card(TraitCardError),
    ExpressionMismatch,
}

impl std::fmt::Display for StudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for StudioError {}

/// Author one deterministic ETH1 card at a fictional reference environment.
/// The fixed reference environment is not a lookup of a playable world tile.
/// Design IDs use a distinct taxonomy namespace from live cards.
pub fn author(
    seed: u64,
    design: u32,
    entry: CatalogEntry,
    stage: DevelopmentalStage,
) -> Result<AuthoredSpecimen, StudioError> {
    if !entry.is_preferred() {
        return Err(StudioError::UnpreferredPair);
    }
    let species = 0x4000_0000 | (u32::from(entry.kingdom as u8) << 4) | u32::from(entry.plan as u8);
    let key =
        EtheliaSeedKey::for_species(seed, 0, 0, species).for_individual(u64::from(design) + 1);
    let blueprint = CreatureBlueprint::generate(
        key,
        entry.kingdom,
        entry.plan,
        stage,
        RegionalEnvironment::default(),
        DiscoveryTuning::default(),
        None,
    );
    let card = TraitCard::from_blueprint(&blueprint).map_err(StudioError::Card)?;
    let organism = card.express();
    if !organism.is_valid
        || organism.blueprint.kingdom != entry.kingdom
        || organism.blueprint.plan != entry.plan
        || organism.blueprint.stage != stage
        || organism.locomotion != entry.plan.primary_locomotion()
    {
        return Err(StudioError::ExpressionMismatch);
    }
    Ok(AuthoredSpecimen {
        card,
        organism,
        availability: Availability::CardOnly,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn exactly_all_native_preferred_pairs_cover_all_kingdoms_and_plans() {
        let rows: Vec<_> = catalogue().collect();
        assert_eq!(rows.len(), CATALOGUE_SIZE);
        assert_eq!(
            rows.iter()
                .map(|e| e.kingdom)
                .collect::<BTreeSet<_>>()
                .len(),
            11
        );
        assert_eq!(
            rows.iter().map(|e| e.plan).collect::<BTreeSet<_>>().len(),
            16
        );
        for kingdom in KingdomId::ALL {
            for plan in BodyPlan::ALL {
                let expected = kingdom.preferred_plans().contains(&plan);
                let c = CatalogEntry::from_codes(kingdom as u8, plan as u8);
                assert_eq!(c.is_some(), expected);
                assert_eq!(
                    rows.iter()
                        .filter(|r| **r == CatalogEntry { kingdom, plan })
                        .count(),
                    usize::from(expected)
                );
            }
        }
        assert!(CatalogEntry::from_codes(11, 0).is_none());
        assert!(CatalogEntry::from_codes(0, 16).is_none());
    }

    #[test]
    fn every_preferred_pair_and_stage_canonical_over_multiple_designs() {
        let mut identities = BTreeSet::new();
        for entry in catalogue() {
            for (seed, design) in [(0, 0), (4507, 17), (u64::MAX, u32::MAX)] {
                for stage in DevelopmentalStage::ALL {
                    let first = author(seed, design, entry, stage).unwrap();
                    let packet = first.card.export_eth1();
                    assert_eq!(packet.len(), 228);
                    assert_eq!(first.availability, Availability::CardOnly);
                    assert_eq!(first.organism.blueprint.stage, stage);
                    assert_eq!(TraitCard::import_eth1(&packet).unwrap(), first.card);
                    assert_eq!(
                        packet,
                        author(seed, design, entry, stage)
                            .unwrap()
                            .card
                            .export_eth1()
                    );
                    if stage == DevelopmentalStage::MatureAdult {
                        assert!(identities.insert(first.organism.blueprint.genome.lineage_id.0));
                    }
                }
            }
        }
        assert_eq!(identities.len(), CATALOGUE_SIZE * 3);
        let invalid = CatalogEntry {
            kingdom: KingdomId::VerdantWoodlands,
            plan: BodyPlan::AquaticPelagic,
        };
        assert_eq!(
            author(17, 0, invalid, DevelopmentalStage::MatureAdult),
            Err(StudioError::UnpreferredPair)
        );
    }
}
