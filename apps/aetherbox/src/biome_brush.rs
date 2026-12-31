//! Original terrain recipes over real ENTROPY fields. The profile is an
//! input command; there is no second biome map or fabricated resource stock.
use eidolith::entropy::{EntropyCell, EntropyMaterial};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Profile {
    Hearthmeadow = 0,
    CanopyHollow = 1,
    SedgeMire = 2,
    Sunbarrow = 3,
    ShaleStep = 4,
    Cinderwash = 5,
    PaleHeath = 6,
    WhisperGlade = 7,
    UmbralShelf = 8,
    Tidemark = 9,
    SlateBastion = 10,
}

impl Profile {
    pub const ALL: [Self; 11] = [
        Self::Hearthmeadow,
        Self::CanopyHollow,
        Self::SedgeMire,
        Self::Sunbarrow,
        Self::ShaleStep,
        Self::Cinderwash,
        Self::PaleHeath,
        Self::WhisperGlade,
        Self::UmbralShelf,
        Self::Tidemark,
        Self::SlateBastion,
    ];

    pub fn from_wire(id: u8) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hearthmeadow => "Hearthmeadow",
            Self::CanopyHollow => "Canopy Hollow",
            Self::SedgeMire => "Sedge Mire",
            Self::Sunbarrow => "Sunbarrow",
            Self::ShaleStep => "Shale Step",
            Self::Cinderwash => "Cinderwash",
            Self::PaleHeath => "Pale Heath",
            Self::WhisperGlade => "Whisper Glade",
            Self::UmbralShelf => "Umbral Shelf",
            Self::Tidemark => "Tidemark",
            Self::SlateBastion => "Slate Bastion",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Hearthmeadow => "Moist grassland with light fuel and real vegetation.",
            Self::CanopyHollow => "Dense timber canopy; high vegetation and combustible fuel.",
            Self::SedgeMire => "Wet soil and sedges without flooding dry land.",
            Self::Sunbarrow => "Hot dry sand; no timber or fuel.",
            Self::ShaleStep => "Cool exposed stone; no added ore deposit.",
            Self::Cinderwash => "Dry warm rubble; does not create fire or lava.",
            Self::PaleHeath => "Chilly low heath; does not create ice.",
            Self::WhisperGlade => "Moist woodland with a native growth influence.",
            Self::UmbralShelf => "Cold stone with native vegetation-suppressing influence.",
            Self::Tidemark => "Sand beneath already-existing shallows; preserves the water.",
            Self::SlateBastion => "Dry native firebreak stone; no automatic repair.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiomeReject {
    ActiveFire,
    ActiveLava,
    Frozen,
    TooHot,
    ProtectedGround,
    StandingWater,
    NeedsShallows,
}

impl std::fmt::Display for BiomeReject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ActiveFire => "Active fire prevents biome painting.",
            Self::ActiveLava => "Active lava prevents biome painting.",
            Self::Frozen => "Thaw the existing ice first.",
            Self::TooHot => "Ground is too hot to seed.",
            Self::ProtectedGround => "Biome paint requires exposed non-bedrock ground.",
            Self::StandingWater => "This recipe requires a dry surface.",
            Self::NeedsShallows => "Tidemark requires existing shallow water.",
        })
    }
}
impl std::error::Error for BiomeReject {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeReceipt {
    pub before: EntropyCell,
    pub after: EntropyCell,
    pub changed: bool,
}

#[derive(Clone, Copy)]
struct Recipe {
    material: EntropyMaterial,
    moisture: u16,
    vegetation: u16,
    fuel: u16,
    temp: i16,
    influence: Option<(usize, u16)>,
}

const RECIPES: [Recipe; 11] = {
    use EntropyMaterial::{FirebreakStone, Rubble, Sand, Soil, Stone, Timber};
    [
        Recipe {
            material: Soil,
            moisture: 380,
            vegetation: 310,
            fuel: 170,
            temp: 208,
            influence: None,
        },
        Recipe {
            material: Timber,
            moisture: 535,
            vegetation: 730,
            fuel: 670,
            temp: 184,
            influence: None,
        },
        Recipe {
            material: Soil,
            moisture: 860,
            vegetation: 410,
            fuel: 95,
            temp: 161,
            influence: None,
        },
        Recipe {
            material: Sand,
            moisture: 65,
            vegetation: 0,
            fuel: 0,
            temp: 382,
            influence: None,
        },
        Recipe {
            material: Stone,
            moisture: 115,
            vegetation: 0,
            fuel: 0,
            temp: 145,
            influence: None,
        },
        Recipe {
            material: Rubble,
            moisture: 40,
            vegetation: 0,
            fuel: 0,
            temp: 505,
            influence: None,
        },
        Recipe {
            material: Soil,
            moisture: 310,
            vegetation: 160,
            fuel: 155,
            temp: 18,
            influence: None,
        },
        Recipe {
            material: Soil,
            moisture: 605,
            vegetation: 460,
            fuel: 270,
            temp: 204,
            influence: Some((2, 480)),
        },
        Recipe {
            material: Stone,
            moisture: 210,
            vegetation: 0,
            fuel: 0,
            temp: 118,
            influence: Some((3, 520)),
        },
        Recipe {
            material: Sand,
            moisture: 960,
            vegetation: 0,
            fuel: 0,
            temp: 156,
            influence: None,
        },
        Recipe {
            material: FirebreakStone,
            moisture: 75,
            vegetation: 0,
            fuel: 0,
            temp: 220,
            influence: None,
        },
    ]
};

/// Validate and prepare exactly one change. The caller commits to live
/// ENTROPY only after the command's brush/permission checks. Existing water,
/// ice, lava, elevation, durability, sediment and conduits remain untouched.
pub fn transform(profile: Profile, before: EntropyCell) -> Result<BiomeReceipt, BiomeReject> {
    if before.burning {
        return Err(BiomeReject::ActiveFire);
    }
    if before.lava_mu != 0 {
        return Err(BiomeReject::ActiveLava);
    }
    if before.ice_mu != 0 {
        return Err(BiomeReject::Frozen);
    }
    if before.temp_d10 >= 900 {
        return Err(BiomeReject::TooHot);
    }
    if matches!(
        before.material,
        EntropyMaterial::Air | EntropyMaterial::Bedrock
    ) {
        return Err(BiomeReject::ProtectedGround);
    }
    match profile {
        Profile::Tidemark if !(24..=600).contains(&before.water_mu) => {
            return Err(BiomeReject::NeedsShallows)
        }
        Profile::Tidemark => (),
        _ if before.water_mu != 0 => return Err(BiomeReject::StandingWater),
        _ => (),
    }
    let r = RECIPES[profile as usize];
    let mut after = before;
    after.material = r.material;
    after.soil_moisture_mu = r.moisture;
    after.vegetation_mu = r.vegetation;
    after.fuel_mu = r.fuel;
    after.temp_d10 = r.temp;
    if let Some((i, v)) = r.influence {
        // Never clear native influence from a separate action/source.
        after.influence_fields[i] = after.influence_fields[i].max(v);
    }
    Ok(BiomeReceipt {
        before,
        after,
        changed: before != after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};

    fn dirt() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm: 87,
            erodible_mass_mu: 245,
            sediment_suspended_mu: 13,
            deposited_sediment_mu: 22,
            durability: 612,
            influence_fields: [31, 17, 29, 29],
            ..EntropyCell::default()
        }
    }

    #[test]
    fn eleven_unique_recipes_are_idempotent_native_deltas_and_preserve_state() {
        let mut world = EntropyWorld::new(
            16,
            16,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let mut traits = Vec::new();
        for (id, profile) in Profile::ALL.into_iter().enumerate() {
            assert_eq!(Profile::from_wire(id as u8), Some(profile));
            assert!(profile.label().is_ascii() && profile.description().is_ascii());
            let mut start = dirt();
            if profile == Profile::Tidemark {
                start.water_mu = 266;
            }
            world.set_cell(id as i32, 0, start).unwrap();
            let receipt = transform(profile, start).unwrap();
            let c = receipt.after;
            assert!(receipt.changed);
            assert_eq!(receipt.before, start);
            assert_eq!(c.total_h2o(), start.total_h2o());
            assert_eq!(c.total_sediment(), start.total_sediment());
            assert_eq!(
                (c.elevation_cm, c.durability),
                (start.elevation_cm, start.durability)
            );
            assert_eq!((c.lava_mu, c.ice_mu, c.burning), (0, 0, false));
            assert_eq!(&c.influence_fields[..2], &start.influence_fields[..2]);
            let trait_row = (
                c.material,
                c.soil_moisture_mu,
                c.vegetation_mu,
                c.fuel_mu,
                c.temp_d10,
                c.influence_fields,
            );
            assert!(!traits.contains(&trait_row));
            traits.push(trait_row);
            assert!(!transform(profile, c).unwrap().changed);
            world.set_cell(id as i32, 0, c).unwrap();
        }
        let encoded = world.encode_ent1().unwrap();
        let reopened = EntropyWorld::decode_ent1(&encoded).unwrap();
        assert_eq!(reopened.encode_ent1().unwrap(), encoded);
        assert_eq!(Profile::from_wire(11), None);
    }

    #[test]
    fn unsafe_and_incompatible_targets_reject_without_a_delta() {
        let dry = dirt();
        for (before, reason) in [
            (
                EntropyCell {
                    burning: true,
                    ..dry
                },
                BiomeReject::ActiveFire,
            ),
            (EntropyCell { lava_mu: 8, ..dry }, BiomeReject::ActiveLava),
            (EntropyCell { ice_mu: 1, ..dry }, BiomeReject::Frozen),
            (
                EntropyCell {
                    temp_d10: 910,
                    ..dry
                },
                BiomeReject::TooHot,
            ),
            (
                EntropyCell {
                    material: EntropyMaterial::Bedrock,
                    ..dry
                },
                BiomeReject::ProtectedGround,
            ),
            (
                EntropyCell {
                    material: EntropyMaterial::Air,
                    ..dry
                },
                BiomeReject::ProtectedGround,
            ),
            (
                EntropyCell {
                    water_mu: 200,
                    ..dry
                },
                BiomeReject::StandingWater,
            ),
        ] {
            assert_eq!(transform(Profile::CanopyHollow, before), Err(reason));
        }
        assert_eq!(
            transform(Profile::Tidemark, dry),
            Err(BiomeReject::NeedsShallows)
        );
        assert_eq!(
            transform(
                Profile::Tidemark,
                EntropyCell {
                    water_mu: 601,
                    ..dry
                }
            ),
            Err(BiomeReject::NeedsShallows)
        );
        assert!(transform(
            Profile::Tidemark,
            EntropyCell {
                water_mu: 600,
                ..dry
            }
        )
        .is_ok());
        let whisper = transform(
            Profile::WhisperGlade,
            EntropyCell {
                influence_fields: [12, 34, 870, 170],
                ..dry
            },
        )
        .unwrap()
        .after;
        assert_eq!(whisper.influence_fields, [12, 34, 870, 170]);
        let bastion = transform(Profile::SlateBastion, dry).unwrap().after;
        assert_eq!(bastion.material, EntropyMaterial::FirebreakStone);
        assert_eq!(bastion.fuel_mu, 0);
    }
}
