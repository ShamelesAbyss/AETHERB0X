//! Read-only admission of terrain-adjacent owners from a staged core.
//! This does not install a World or restore weather/crop/settlement receipt
//! histories. Absence of an owner section stays absent rather than defaulting
//! to a new state. Live terrain interactions remain the host's responsibility.
use crate::{
    aethermire::{Aethermire, MireError},
    checkpoint_sections::SectionTag,
    civilizations::Culture,
    crop_plots::{CropError, CropPlots},
    runic_patterns::{RunicError, RunicPatterns},
    settlers::{SettlerError, Settlers},
    skyfronts::{FrontError, Skyfronts},
    staged_world_checkpoint::StagedCore,
};
use eidolith::entropy::EntropyWorld;

pub struct StagedLandOwners {
    pub skyfronts: Option<Skyfronts>,
    pub runes: Option<RunicPatterns>,
    pub mire: Option<Aethermire>,
    pub crops: Option<CropPlots>,
    pub settlers: Option<Settlers>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LandOwnerError {
    CoreDimensions,
    CoreTick,
    ClockMismatch(SectionTag),
    SideMismatch(SectionTag),
    NonCanonical(SectionTag),
    Skyfront(FrontError),
    Rune(RunicError),
    Mire(MireError),
    Crop(CropError),
    UnknownCropTown(u32),
    Settler(SettlerError),
    UnresolvedProposal(u64),
    UnavailableSettlerCulture(u64),
}

impl std::fmt::Display for LandOwnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for LandOwnerError {}

/// Stage exactly the known land owners and leave the original borrowed
/// sections accessible through the immutable core. No receipt history is
/// claimed; other registries are not parsed by this reader.
pub fn decode_land_owners(core: &StagedCore<'_>) -> Result<StagedLandOwners, LandOwnerError> {
    decode_land(
        &core.capsule.ground.surface,
        core.capsule.tick(),
        core.unrestored_sections(),
        |town| core.capsule.civic.towns().iter().any(|t| t.id == town),
    )
}

fn decode_land<'a>(
    surface: &EntropyWorld,
    tick: u64,
    sections: impl Iterator<Item = (SectionTag, &'a [u8])>,
    has_town: impl Fn(u32) -> bool,
) -> Result<StagedLandOwners, LandOwnerError> {
    let (w, h) = surface.dimensions();
    if w != h || !u16::try_from(w).is_ok_and(crate::checkpoint_sections::supports_stage_side) {
        return Err(LandOwnerError::CoreDimensions);
    }
    if surface.tick() != tick {
        return Err(LandOwnerError::CoreTick);
    }
    let side = w as u16;
    let mut out = StagedLandOwners {
        skyfronts: None,
        runes: None,
        mire: None,
        crops: None,
        settlers: None,
    };
    for (tag, payload) in sections {
        match tag {
            SectionTag::Skyfront => {
                let value = Skyfronts::decode(payload).map_err(LandOwnerError::Skyfront)?;
                let canonical = value.encode();
                require_equal(tag, payload, &canonical)?;
                check_native_header(tag, &canonical, side, tick, value.tick())?;
                out.skyfronts = Some(value);
            }
            SectionTag::Rune => {
                let value =
                    RunicPatterns::decode(payload, surface).map_err(LandOwnerError::Rune)?;
                let canonical = value.encode();
                require_equal(tag, payload, &canonical)?;
                let generation = u64::from_le_bytes(
                    canonical[16..24].try_into().expect("validated RUNE header"),
                );
                if generation > tick {
                    return Err(LandOwnerError::ClockMismatch(tag));
                }
                out.runes = Some(value);
            }
            SectionTag::Mire => {
                let value = Aethermire::decode(payload).map_err(LandOwnerError::Mire)?;
                let canonical = value.encode();
                require_equal(tag, payload, &canonical)?;
                check_native_header(tag, &canonical, side, tick, value.tick())?;
                out.mire = Some(value);
            }
            SectionTag::Crop => {
                let value = CropPlots::decode(payload, side, tick).map_err(LandOwnerError::Crop)?;
                for plot in value.plots() {
                    // An existing town can lose its lease or see a new
                    // hazard between ticks; the native crop step owns that
                    // consequence, so don't delete or reject its plot here.
                    if !has_town(plot.town()) {
                        return Err(LandOwnerError::UnknownCropTown(plot.town()));
                    }
                }
                require_equal(tag, payload, &value.encode())?;
                out.crops = Some(value);
            }
            SectionTag::Settler => {
                let value =
                    Settlers::decode(payload, side, tick).map_err(LandOwnerError::Settler)?;
                for party in value.parties() {
                    if !Culture::ALL.contains(&party.culture()) {
                        return Err(LandOwnerError::UnavailableSettlerCulture(party.id()));
                    }
                    // World resolves proposals synchronously. It never leaves
                    // one pending at an owner capture boundary.
                    if party.proposed() {
                        return Err(LandOwnerError::UnresolvedProposal(party.id()));
                    }
                }
                require_equal(tag, payload, &value.encode())?;
                out.settlers = Some(value);
            }
            _ => {}
        }
    }
    Ok(out)
}

fn require_equal(tag: SectionTag, original: &[u8], canonical: &[u8]) -> Result<(), LandOwnerError> {
    if original != canonical {
        return Err(LandOwnerError::NonCanonical(tag));
    }
    Ok(())
}

fn check_native_header(
    tag: SectionTag,
    canonical: &[u8],
    side: u16,
    tick: u64,
    owner_tick: u64,
) -> Result<(), LandOwnerError> {
    // AMR1/SKF1 both put their side at 4. Called only after successful
    // native decode and exact re-encode: no parsing of unchecked offsets.
    if canonical.get(4..6) != Some(&side.to_le_bytes()) {
        return Err(LandOwnerError::SideMismatch(tag));
    }
    if owner_tick != tick {
        return Err(LandOwnerError::ClockMismatch(tag));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crop_plots::CropSite,
        powers::Direction,
        runic_patterns::{Rule, Stamp},
        skyfronts::{FrontKind, FrontSpec},
    };
    use eidolith::entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial};

    fn fixture() -> (EntropyWorld, EntropyCell) {
        let mut world = EntropyWorld::new(
            16,
            16,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let cell = EntropyCell {
            material: EntropyMaterial::Soil,
            soil_moisture_mu: 600,
            ..Default::default()
        };
        for x in 4..9 {
            for y in 4..9 {
                world.set_cell(x, y, cell).unwrap();
            }
        }
        (world, cell)
    }

    #[test]
    fn canonical_native_land_owners_and_exact_weather_mire_next_plans() {
        let (world, cell) = fixture();
        let mut fronts = Skyfronts::new_at(16, 0).unwrap();
        fronts
            .cast(FrontSpec {
                x: 7,
                y: 7,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 1,
                steps: 3,
            })
            .unwrap();
        let mut mire = Aethermire::new(16).unwrap();
        mire.deposit(6, 6, 60, cell).unwrap();
        let mut runes = RunicPatterns::default();
        runes
            .seed(&world, [4, 4], [5, 5], Rule::Life, Stamp::Block)
            .unwrap();
        let w = fronts.encode();
        let m = mire.encode();
        let r = runes.encode();
        let sections: [(SectionTag, &[u8]); 3] = [
            (SectionTag::Skyfront, &w),
            (SectionTag::Mire, &m),
            (SectionTag::Rune, &r),
        ];
        let cold = decode_land(&world, 0, sections.into_iter(), |_| false).unwrap();
        assert!(cold.crops.is_none() && cold.settlers.is_none());
        assert_eq!(cold.runes.unwrap().encode(), r);
        let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
        let a = fronts.plan_step(1, terrain).unwrap();
        let b = cold.skyfronts.unwrap().plan_step(1, terrain).unwrap();
        assert_eq!(a.edits, b.edits);
        assert_eq!(a.next.encode(), b.next.encode());
        let a = mire.plan_step(1, terrain).unwrap();
        let b = cold.mire.unwrap().plan_step(1, terrain).unwrap();
        assert_eq!(a.edits, b.edits);
        assert_eq!(a.next.encode(), b.next.encode());
    }

    #[test]
    fn valid_unbound_owners_and_unknown_crop_town_are_rejected() {
        let (world, cell) = fixture();
        let foreign = Skyfronts::new_at(17, 0).unwrap().encode();
        assert!(matches!(
            decode_land(
                &world,
                0,
                [(SectionTag::Skyfront, foreign.as_slice())].into_iter(),
                |_| false
            ),
            Err(LandOwnerError::SideMismatch(SectionTag::Skyfront))
        ));
        let wrong_clock = Skyfronts::new_at(16, 1).unwrap().encode();
        assert!(matches!(
            decode_land(
                &world,
                0,
                [(SectionTag::Skyfront, wrong_clock.as_slice())].into_iter(),
                |_| false
            ),
            Err(LandOwnerError::ClockMismatch(SectionTag::Skyfront))
        ));
        let mut crop = CropPlots::new(16, 0).unwrap();
        crop.plant(
            999,
            (5, 5),
            |_, _| true,
            |_| CropSite { cell, light: 210 },
            || true,
        )
        .unwrap();
        let crop = crop.encode();
        assert!(matches!(
            decode_land(
                &world,
                0,
                [(SectionTag::Crop, crop.as_slice())].into_iter(),
                |_| false
            ),
            Err(LandOwnerError::UnknownCropTown(999))
        ));
        let existing = decode_land(
            &world,
            0,
            [(SectionTag::Crop, crop.as_slice())].into_iter(),
            |id| id == 999,
        )
        .unwrap();
        assert_eq!(existing.crops.unwrap().encode(), crop);
    }
}
