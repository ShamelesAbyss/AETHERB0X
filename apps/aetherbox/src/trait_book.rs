//! Bounded edits to ETHELIA's fictional game-creature traits. No external
//! biological data or inference; values map only to the engine's own schema.
use crate::trait_cards::{TraitCard, TraitCardError};
use eidolith::hereditas::{GeneSpec, GeneValue};
use eidolith_ethelia::blueprint::{ethelia_genome_schema, ExpressedOrganism};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum TraitSlot {
    Stature,
    LanternGlow,
    PrismSheen,
    StrideReach,
    Caution,
    SocialAffinity,
    ThermalComfort,
    Curiosity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraitSpec {
    pub label: &'static str,
    pub index: usize,
    pub gene_id: u16,
    pub min: f32,
    pub max: f32,
}

impl TraitSlot {
    pub const ALL: [Self; 8] = [
        Self::Stature,
        Self::LanternGlow,
        Self::PrismSheen,
        Self::StrideReach,
        Self::Caution,
        Self::SocialAffinity,
        Self::ThermalComfort,
        Self::Curiosity,
    ];

    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.get(usize::from(byte)).copied()
    }

    pub const fn spec(self) -> TraitSpec {
        let (label, index, gene_id, min, max) = match self {
            Self::Stature => ("Stature", 0, 1, 0.35, 2.20),
            Self::LanternGlow => ("Lantern Glow", 22, 23, 0.0, 1.0),
            Self::PrismSheen => ("Prism Sheen", 20, 21, 0.0, 1.0),
            Self::StrideReach => ("Stride Reach", 3, 4, 0.55, 1.75),
            Self::Caution => ("Caution", 25, 26, 0.0, 1.0),
            Self::SocialAffinity => ("Social Affinity", 26, 27, 0.0, 1.0),
            Self::ThermalComfort => ("Thermal Comfort (°C)", 31, 32, -25.0, 65.0),
            Self::Curiosity => ("Curiosity", 24, 25, 0.0, 1.0),
        };
        TraitSpec {
            label,
            index,
            gene_id,
            min,
            max,
        }
    }

    /// Actual expressed readout, not necessarily the raw input. Stage,
    /// afflictions, and anatomy can affect how far the readout changes.
    pub fn expressed_value(self, organism: &ExpressedOrganism) -> f32 {
        match self {
            Self::Stature => organism.body_scale,
            Self::LanternGlow => organism.bioluminescence,
            Self::PrismSheen => organism.iridescence,
            Self::StrideReach => organism.stride_length_m,
            Self::Caution => organism.caution,
            Self::SocialAffinity => organism.sociability,
            Self::ThermalComfort => organism.thermal_optimum_c,
            Self::Curiosity => organism.curiosity,
        }
    }
}

/// Copy only one allowed numeric allele and let the engine encode and
/// validate the new canonical ETH1 card and its integrity trailer.
pub fn edit_eth1(
    card: &TraitCard,
    slot: TraitSlot,
    value: f32,
) -> Result<TraitCard, TraitCardError> {
    let spec = slot.spec();
    if !value.is_finite() || !(spec.min..=spec.max).contains(&value) {
        return Err(TraitCardError::TraitRange);
    }
    let schema = ethelia_genome_schema();
    let Some(GeneSpec::NumericRange {
        gene_id, min, max, ..
    }) = schema.genes.get(spec.index)
    else {
        return Err(TraitCardError::NonCanonical);
    };
    if (*gene_id, min.to_bits(), max.to_bits())
        != (spec.gene_id, spec.min.to_bits(), spec.max.to_bits())
    {
        return Err(TraitCardError::NonCanonical);
    }
    let mut blueprint = card.blueprint().clone();
    let Some(gene @ GeneValue::Numeric(_)) = blueprint.genome.values.get_mut(spec.index) else {
        return Err(TraitCardError::NonCanonical);
    };
    *gene = GeneValue::Numeric(value);
    TraitCard::from_blueprint(&blueprint)
}

pub fn edit_permille(
    card: &TraitCard,
    slot: TraitSlot,
    permille: u16,
) -> Result<TraitCard, TraitCardError> {
    let spec = slot.spec();
    let value = match permille {
        0 => spec.min,
        1000 => spec.max,
        1..=999 => spec.min + (spec.max - spec.min) * f32::from(permille) / 1_000.0,
        _ => return Err(TraitCardError::TraitRange),
    };
    edit_eth1(card, slot, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith_ethelia::{
        blueprint::{
            ActivityCycle, CreatureBlueprint, DevelopmentalStage, DiscoveryTuning,
            RegionalEnvironment,
        },
        taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId},
    };

    fn fixture() -> TraitCard {
        let bp = CreatureBlueprint::generate(
            EtheliaSeedKey::for_species(4591, 2, 5, 0).for_individual(7),
            KingdomId::VerdantWoodlands,
            BodyPlan::CervidQuadruped,
            DevelopmentalStage::MatureAdult,
            RegionalEnvironment {
                temp_c: 18.0,
                moisture: 0.5,
                light_level: 0.65,
                crystal_density: 0.05,
                gravity_g: 1.0,
            },
            DiscoveryTuning::default(),
            None,
        );
        TraitCard::from_blueprint(&bp).unwrap()
    }

    #[test]
    fn each_of_eight_slots_uses_only_its_exact_locus_and_changes_its_real_readout() {
        let card = fixture();
        for slot in TraitSlot::ALL {
            assert_eq!(TraitSlot::from_byte(slot as u8), Some(slot));
            let lo = edit_permille(&card, slot, 0).unwrap();
            let hi = edit_permille(&card, slot, 1000).unwrap();
            let plo = lo.express();
            let phi = hi.express();
            assert!(
                slot.expressed_value(&phi) > slot.expressed_value(&plo),
                "{slot:?}"
            );
            if slot == TraitSlot::StrideReach {
                assert!(phi.stride_freq_hz < plo.stride_freq_hz);
            }
            if slot == TraitSlot::LanternGlow {
                assert_eq!(
                    (plo.activity, phi.activity),
                    (ActivityCycle::Diurnal, ActivityCycle::Crepuscular)
                );
            }
            for changed in [lo, hi] {
                let mut expected = card.blueprint().clone();
                let index = slot.spec().index;
                expected.genome.values[index] = changed.blueprint().genome.values[index];
                assert_eq!(changed.blueprint(), &expected);
                let bytes = changed.export_eth1();
                assert_eq!(TraitCard::import_eth1(&bytes).unwrap(), changed);
                let mut forged = bytes;
                let last = forged.len() - 1;
                forged[last] ^= 1;
                assert!(TraitCard::import_eth1(&forged).is_err());
            }
        }
        assert_eq!(TraitSlot::from_byte(8), None);
    }

    #[test]
    fn rejects_nonfinite_out_of_range_and_forged_card_inputs_without_touching_origin() {
        let card = fixture();
        let bytes = card.export_eth1();
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -25.0001, 65.001] {
            assert_eq!(
                edit_eth1(&card, TraitSlot::ThermalComfort, value),
                Err(TraitCardError::TraitRange)
            );
        }
        assert_eq!(
            edit_permille(&card, TraitSlot::Caution, 1001),
            Err(TraitCardError::TraitRange)
        );
        assert_eq!(card.export_eth1(), bytes);
    }
}
