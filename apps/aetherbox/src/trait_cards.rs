//! Shareable ETHELIA cards for fictional creatures. A card is a recipe, not
//! a spawned actor, authoritative game save, or real-world genetic format.
use eidolith::hereditas::{GeneSpec, GeneValue};
use eidolith_ethelia::{
    blueprint::{ethelia_genome_schema, CreatureBlueprint, ExpressedOrganism, ETH1_RECORD_BYTES},
    EtheliaError,
};
use std::fmt;

pub const CARD_BYTES: usize = ETH1_RECORD_BYTES;
const MAX_SUMMARY_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraitCardError {
    Codec(EtheliaError),
    NonCanonical,
    TraitRange,
    NotExpressible,
    SummaryLimit { required: usize, limit: usize },
}
impl fmt::Display for TraitCardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for TraitCardError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TraitEdit {
    BodySilhouette(f32),
    PrismSheen(f32),
    LanternGlow(f32),
}
impl TraitEdit {
    pub const fn label(self) -> &'static str {
        match self {
            Self::BodySilhouette(_) => "Body Silhouette",
            Self::PrismSheen(_) => "Prism Sheen",
            Self::LanternGlow(_) => "Lantern Glow",
        }
    }
    fn schema_slot(self) -> (usize, u16, f32) {
        // Ship only three explicitly allowed ETHELIA v2 slots. Checking both
        // ID and numeric type rejects a silent schema reorder.
        match self {
            Self::BodySilhouette(v) => (0, 1, v),
            Self::PrismSheen(v) => (20, 21, v),
            Self::LanternGlow(v) => (22, 23, v),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FictionalEffect {
    Starblessing,
    Lanternblight,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TraitCard {
    blueprint: CreatureBlueprint,
    bytes: [u8; CARD_BYTES],
}

impl TraitCard {
    pub fn import_eth1(bytes: &[u8]) -> Result<Self, TraitCardError> {
        let blueprint =
            CreatureBlueprint::from_compact_bytes(bytes).map_err(TraitCardError::Codec)?;
        if blueprint.to_compact_bytes() != bytes {
            return Err(TraitCardError::NonCanonical);
        }
        if !ExpressedOrganism::from_blueprint(blueprint.clone()).is_valid {
            return Err(TraitCardError::NotExpressible);
        }
        let bytes = bytes.try_into().map_err(|_| TraitCardError::NonCanonical)?;
        Ok(Self { blueprint, bytes })
    }

    pub fn from_blueprint(blueprint: &CreatureBlueprint) -> Result<Self, TraitCardError> {
        // The stock encoder alone fills missing values and does not carry
        // every possible in-memory extension. Reject any lossy conversion.
        let out = Self::import_eth1(&blueprint.to_compact_bytes())?;
        if out.blueprint != *blueprint {
            return Err(TraitCardError::NonCanonical);
        }
        Ok(out)
    }

    pub fn export_eth1(&self) -> [u8; CARD_BYTES] {
        self.bytes
    }
    pub fn blueprint(&self) -> &CreatureBlueprint {
        &self.blueprint
    }
    pub fn express(&self) -> ExpressedOrganism {
        ExpressedOrganism::from_blueprint(self.blueprint.clone())
    }

    /// Copy-on-edit, never changes lineage, parents, stage or unlisted genes.
    pub fn edit(&self, edit: TraitEdit) -> Result<Self, TraitCardError> {
        let (index, expected_id, value) = edit.schema_slot();
        let schema = ethelia_genome_schema();
        let Some(GeneSpec::NumericRange {
            gene_id, min, max, ..
        }) = schema.genes.get(index)
        else {
            return Err(TraitCardError::NonCanonical);
        };
        if *gene_id != expected_id {
            return Err(TraitCardError::NonCanonical);
        }
        if !value.is_finite() || !(*min..=*max).contains(&value) {
            return Err(TraitCardError::TraitRange);
        }
        let mut blueprint = self.blueprint.clone();
        let Some(gene @ GeneValue::Numeric(_)) = blueprint.genome.values.get_mut(index) else {
            return Err(TraitCardError::NonCanonical);
        };
        *gene = GeneValue::Numeric(value);
        Self::from_blueprint(&blueprint)
    }

    /// Fictional cosmetic spells only. They do not imply a new real-world
    /// trait, mark the creature as diseased, or add a live simulation status.
    pub fn apply_effect(&self, effect: FictionalEffect) -> Result<Self, TraitCardError> {
        self.edit(TraitEdit::LanternGlow(match effect {
            FictionalEffect::Starblessing => 1.0,
            FictionalEffect::Lanternblight => 0.0,
        }))
    }

    pub fn summary(&self, max_bytes: usize) -> Result<String, TraitCardError> {
        let p = self.express();
        let out=format!("ETH1 v2 · {} bytes · lineage {:016x} · generation {} · {:?} {:?}\nBody Silhouette {:.3} · Prism Sheen {:.3} · Lantern Glow {:.3}",
            CARD_BYTES,self.blueprint.genome.lineage_id.0,self.blueprint.genome.generation,
            self.blueprint.kingdom,self.blueprint.stage,p.body_scale,p.iridescence,p.bioluminescence);
        let limit = max_bytes.min(MAX_SUMMARY_BYTES);
        if out.len() > limit {
            return Err(TraitCardError::SummaryLimit {
                required: out.len(),
                limit,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith_ethelia::{
        blueprint::{DevelopmentalStage, DiscoveryTuning, RegionalEnvironment},
        taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId},
    };

    fn original() -> CreatureBlueprint {
        CreatureBlueprint::generate(
            EtheliaSeedKey {
                world_seed: 17,
                region_x: -3,
                region_y: 9,
                species_ordinal: 4,
                individual_ordinal: 13,
                schema_version: eidolith_ethelia::ETHELIA_SCHEMA_VERSION,
            },
            KingdomId::VerdantWoodlands,
            BodyPlan::CervidQuadruped,
            DevelopmentalStage::MatureAdult,
            RegionalEnvironment {
                temp_c: 19.0,
                moisture: 0.64,
                light_level: 0.8,
                crystal_density: 0.1,
                gravity_g: 1.0,
            },
            DiscoveryTuning::default(),
            None,
        )
    }

    #[test]
    fn exact_export_and_phenotype_changes_without_lineage_or_unlisted_gene_changes() {
        let card = TraitCard::from_blueprint(&original()).unwrap();
        let bytes = card.export_eth1();
        assert_eq!(bytes.len(), 228);
        assert_eq!(TraitCard::import_eth1(&bytes).unwrap(), card);
        let edited = card
            .edit(TraitEdit::BodySilhouette(2.1))
            .unwrap()
            .edit(TraitEdit::PrismSheen(0.93))
            .unwrap();
        assert!(edited.express().body_scale > card.express().body_scale);
        assert_eq!(edited.express().iridescence, 0.93);
        let light = edited.apply_effect(FictionalEffect::Starblessing).unwrap();
        let dim = edited.apply_effect(FictionalEffect::Lanternblight).unwrap();
        assert!(light.express().bioluminescence > dim.express().bioluminescence);
        assert_eq!(
            light.blueprint().genome.lineage_id,
            card.blueprint().genome.lineage_id
        );
        assert_eq!(
            light.blueprint().genome.parent_a,
            card.blueprint().genome.parent_a
        );
        assert_eq!(
            light.blueprint().genome.parent_b,
            card.blueprint().genome.parent_b
        );
        assert_eq!(light.blueprint().key, card.blueprint().key);
        for (index, (then, now)) in card
            .blueprint()
            .genome
            .values
            .iter()
            .zip(&light.blueprint().genome.values)
            .enumerate()
        {
            if ![0, 20, 22].contains(&index) {
                assert_eq!(then, now);
            }
        }
        assert!(light.summary(1024).unwrap().contains("Lantern Glow"));
        assert!(matches!(
            light.summary(4),
            Err(TraitCardError::SummaryLimit { .. })
        ));
        assert_eq!(card.export_eth1(), bytes);
    }

    #[test]
    fn rejects_malformed_bytes_even_with_recalculated_crc_and_invalid_typed_edits() {
        let card = TraitCard::from_blueprint(&original()).unwrap();
        let bytes = card.export_eth1();
        assert!(TraitCard::import_eth1(&bytes[..227]).is_err());
        assert!(TraitCard::import_eth1(&[0; 229]).is_err());
        let mut damaged = bytes;
        damaged[112] ^= 1;
        assert!(matches!(
            TraitCard::import_eth1(&damaged),
            Err(TraitCardError::Codec(EtheliaError::ChecksumMismatch { .. }))
        ));
        damaged = bytes;
        damaged[96..100].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        // Mutate the fixture deliberately and refresh the trailer to prove
        // the stock decoder validates the payload beyond checksum agreement.
        let mut crc = u32::MAX;
        for &byte in &damaged[..224] {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xedb88320
                } else {
                    crc >> 1
                };
            }
        }
        damaged[224..].copy_from_slice(&(!crc).to_le_bytes());
        assert!(matches!(
            TraitCard::import_eth1(&damaged),
            Err(TraitCardError::Codec(EtheliaError::InvalidGeneValue {
                index: 0,
                ..
            }))
        ));
        for v in [f32::NAN, f32::INFINITY, -1.0, 2.0] {
            assert_eq!(
                card.edit(TraitEdit::LanternGlow(v)),
                Err(TraitCardError::TraitRange)
            );
        }
        let mut malformed = original();
        malformed.genome.values.pop();
        assert!(TraitCard::from_blueprint(&malformed).is_err());
    }
}
