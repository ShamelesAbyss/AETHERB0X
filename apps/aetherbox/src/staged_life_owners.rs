//! Stage standalone life owners against validated native ground identity.
//! No registry is installed or stepped in the caller's world. Terrain can
//! legitimately turn unsafe between owner ticks; restore does not kill fauna.
use crate::{
    bestiary::{Bestiary, BestiaryError},
    checkpoint_sections::SectionTag,
    exotics::{ExtraError, ExtraFauna},
    field_specimens::{FieldError, FieldSpecimens},
    population::{Population, PopulationError},
    staged_world_checkpoint::StagedCore,
};
use std::collections::BTreeMap;

pub struct StagedLifeOwners {
    pub bestiary: Bestiary,
    pub population: Option<Population>,
    pub exotics: Option<ExtraFauna>,
    pub field: Option<FieldSpecimens>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeOwnerError {
    CoreDimensions,
    CoreClock,
    MissingBestiary,
    Duplicate(SectionTag),
    NonCanonical(SectionTag),
    ClockMismatch(SectionTag),
    EmptyPopulation,
    ConflictingAuthority,
    Occupied {
        x: u16,
        y: u16,
        first: SectionTag,
        second: SectionTag,
    },
    Bestiary(BestiaryError),
    Population(PopulationError),
    Exotics(ExtraError),
    Field(FieldError),
}

impl std::fmt::Display for LifeOwnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "staged life checkpoint: {self:?}")
    }
}
impl std::error::Error for LifeOwnerError {}

/// Decode only the known life owner chunks, all-or-nothing into a new value.
pub fn decode_life_owners(core: &StagedCore<'_>) -> Result<StagedLifeOwners, LifeOwnerError> {
    let surface = &core.capsule.ground.surface;
    let (w, h) = surface.dimensions();
    if w != h || !u16::try_from(w).is_ok_and(crate::checkpoint_sections::supports_stage_side) {
        return Err(LifeOwnerError::CoreDimensions);
    }
    let seed = core.capsule.ground.clock.config().world_seed;
    let tick = core.capsule.tick();
    if surface.tick() != tick {
        return Err(LifeOwnerError::CoreClock);
    }
    decode_life(seed, w as u16, tick, core.unrestored_sections())
}

fn decode_life<'a>(
    seed: u64,
    side: u16,
    tick: u64,
    sections: impl Iterator<Item = (SectionTag, &'a [u8])>,
) -> Result<StagedLifeOwners, LifeOwnerError> {
    let mut bestiary = None;
    let mut population = None;
    let mut exotics = None;
    let mut field = None;
    for (tag, payload) in sections {
        match tag {
            SectionTag::Bestiary => {
                if bestiary.is_some() {
                    return Err(LifeOwnerError::Duplicate(tag));
                }
                let owner =
                    Bestiary::decode(payload, seed, side).map_err(LifeOwnerError::Bestiary)?;
                let canonical = owner.encode();
                expect_bytes(tag, payload, &canonical)?;
                // Canonical ABG2–ABG4 share the current last_tick field.
                if clock_at(&canonical, 24) != Some(tick) {
                    return Err(LifeOwnerError::ClockMismatch(tag));
                }
                bestiary = Some((owner, canonical));
            }
            SectionTag::Population => {
                if population.is_some() {
                    return Err(LifeOwnerError::Duplicate(tag));
                }
                let owner =
                    Population::decode(payload, seed, side).map_err(LifeOwnerError::Population)?;
                let canonical = owner.encode();
                expect_bytes(tag, payload, &canonical)?;
                if clock_at(&canonical, 14) != Some(tick) {
                    return Err(LifeOwnerError::ClockMismatch(tag));
                }
                if owner.assigned_rows() == 0 {
                    return Err(LifeOwnerError::EmptyPopulation);
                }
                population = Some(owner);
            }
            SectionTag::Exotics => {
                if exotics.is_some() {
                    return Err(LifeOwnerError::Duplicate(tag));
                }
                let owner =
                    ExtraFauna::decode(payload, seed, side).map_err(LifeOwnerError::Exotics)?;
                let canonical = owner.encode();
                expect_bytes(tag, payload, &canonical)?;
                // World creates ExtraFauna via new(seed, side), then may
                // spawn several entries before the first real registry tick.
                let created_this_tick =
                    clock_at(&canonical, 18) == Some(0) && pristine_exotics(&owner, &canonical);
                if clock_at(&canonical, 18) != Some(tick) && !created_this_tick {
                    return Err(LifeOwnerError::ClockMismatch(tag));
                }
                exotics = Some(owner);
            }
            SectionTag::Field => {
                if field.is_some() {
                    return Err(LifeOwnerError::Duplicate(tag));
                }
                // AFS1 binds its clock and side; its exact ETH1 cards do not
                // expose an authoring seed. The enclosing core binds seed.
                let owner =
                    FieldSpecimens::decode(payload, side, tick).map_err(LifeOwnerError::Field)?;
                expect_bytes(tag, payload, &owner.encode())?;
                field = Some(owner);
            }
            _ => {}
        }
    }
    let (bestiary, canonical) = bestiary.ok_or(LifeOwnerError::MissingBestiary)?;
    if population.is_some() {
        let mut unused = Bestiary::new(seed, side);
        // The mutually exclusive World path still advances the empty
        // Bestiary's clock. Any consumed IDs/losses/imports are invalid here.
        unused.step(tick, |_, _| None);
        if canonical != unused.encode() || exotics.is_some() || field.is_some() {
            return Err(LifeOwnerError::ConflictingAuthority);
        }
    }
    let mut occupied = BTreeMap::new();
    let mut admit = |tag, x, y| {
        if let Some(&first) = occupied.get(&(x, y)) {
            if first != tag {
                return Err(LifeOwnerError::Occupied {
                    x,
                    y,
                    first,
                    second: tag,
                });
            }
        } else {
            occupied.insert((x, y), tag);
        }
        Ok(())
    };
    // Only cross-owner overlap is rejected. The native codecs own all
    // within-owner limits; Bestiary intentionally stacks up to three actors.
    for a in bestiary.individuals() {
        admit(SectionTag::Bestiary, a.x, a.y)?;
    }
    for a in exotics.iter().flat_map(ExtraFauna::individuals) {
        admit(SectionTag::Exotics, a.x, a.y)?;
    }
    for a in field.iter().flat_map(FieldSpecimens::individuals) {
        let (x, y) = a.tile();
        admit(SectionTag::Field, x, y)?;
    }
    Ok(StagedLifeOwners {
        bestiary,
        population,
        exotics,
        field,
    })
}

fn expect_bytes(tag: SectionTag, payload: &[u8], canonical: &[u8]) -> Result<(), LifeOwnerError> {
    if payload != canonical {
        return Err(LifeOwnerError::NonCanonical(tag));
    }
    Ok(())
}
fn clock_at(canonical: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        canonical.get(offset..offset + 8)?.try_into().ok()?,
    ))
}
fn pristine_exotics(registry: &ExtraFauna, canonical: &[u8]) -> bool {
    let count = registry.individuals().len();
    if count == 0 {
        return false;
    }
    let expected_cursor = (count as u32 + 1).to_le_bytes();
    canonical.get(14..18) == Some(&expected_cursor)
        && registry.individuals().enumerate().all(|(i, a)| {
            a.id == i as u32 + 1 && a.age_ticks == 96 && a.energy == 640 && a.health == 100
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        exotics::Recipe,
        specimen_studio::{author, CatalogEntry},
    };
    use eidolith::entropy::{EntropyCell, EntropyMaterial};
    use eidolith_ethelia::{
        blueprint::DevelopmentalStage,
        taxonomy::{BodyPlan, KingdomId},
    };
    const SIDE: u16 = 32;
    const SEED: u64 = 4507;

    fn dry() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 400,
            soil_moisture_mu: 650,
            temp_d10: 180,
            durability: 450,
            ..Default::default()
        }
    }

    #[test]
    fn native_stacking_and_disjoint_life_competitors_restore_exactly() {
        let tick = 12;
        let mut bank = Bestiary::new(SEED, SIDE);
        bank.step(tick, |_, _| None);
        for _ in 0..3 {
            bank.spawn(Kind::VerdantStag, 3, 3, dry()).unwrap();
        }
        let mut extra = ExtraFauna::new(SEED, SIDE);
        extra.spawn(Recipe::CanopySkimmer, 3, 2, dry()).unwrap();
        let entry = CatalogEntry {
            kingdom: KingdomId::VerdantWoodlands,
            plan: BodyPlan::BotanicalAmbulatory,
        };
        let card = author(SEED, 3, entry, DevelopmentalStage::Dormant)
            .unwrap()
            .card
            .export_eth1();
        let mut field = FieldSpecimens::new(SIDE, tick).unwrap();
        field
            .deploy(entry, &card, 10, 10, |_, _| Some(dry()), |_, _| false)
            .unwrap();
        let (a, b, c) = (bank.encode(), extra.encode(), field.encode());
        let entries = [
            (SectionTag::Bestiary, a.as_slice()),
            (SectionTag::Exotics, &b),
            (SectionTag::Field, &c),
        ];
        let staged = decode_life(SEED, SIDE, tick, entries.into_iter()).unwrap();
        assert_eq!(staged.bestiary.individuals().count(), 3);
        assert_eq!(staged.bestiary.encode(), a);
        assert_eq!(staged.exotics.unwrap().encode(), b);
        assert_eq!(staged.field.unwrap().encode(), c);
        let mut overlap = FieldSpecimens::new(SIDE, tick).unwrap();
        overlap
            .deploy(entry, &card, 3, 2, |_, _| Some(dry()), |_, _| false)
            .unwrap();
        let overlap = overlap.encode();
        assert!(matches!(
            decode_life(
                SEED,
                SIDE,
                tick,
                [
                    (SectionTag::Bestiary, a.as_slice()),
                    (SectionTag::Exotics, &b),
                    (SectionTag::Field, &overlap)
                ]
                .into_iter()
            ),
            Err(LifeOwnerError::Occupied {
                x: 3,
                y: 2,
                first: SectionTag::Exotics,
                second: SectionTag::Field
            })
        ));
        let mut later = extra;
        later.step(tick, |_, _| Some(dry()));
        assert!(matches!(
            decode_life(
                SEED,
                SIDE,
                tick + 1,
                [(SectionTag::Exotics, later.encode().as_slice())].into_iter()
            ),
            Err(LifeOwnerError::ClockMismatch(SectionTag::Exotics))
        ));
    }

    #[test]
    fn mass_run_must_exclusively_own_life_and_keep_exact_scheduler_clock() {
        let tick = 6;
        let mut population = Population::new(SEED, SIDE).unwrap();
        assert!(
            population
                .seed_from_surface(10, |_, _| Some(dry()))
                .unwrap()
                > 0
        );
        population.step(tick, |_, _| Some(dry()));
        let mut empty = Bestiary::new(SEED, SIDE);
        empty.step(tick, |_, _| None);
        let (p, e) = (population.encode(), empty.encode());
        let staged = decode_life(
            SEED,
            SIDE,
            tick,
            [
                (SectionTag::Bestiary, e.as_slice()),
                (SectionTag::Population, &p),
            ]
            .into_iter(),
        )
        .unwrap();
        assert_eq!(staged.population.unwrap().encode(), p);
        assert_eq!(staged.bestiary.encode(), e);
        empty.spawn(Kind::VerdantStag, 7, 7, dry()).unwrap();
        let b = empty.encode();
        assert!(matches!(
            decode_life(
                SEED,
                SIDE,
                tick,
                [
                    (SectionTag::Bestiary, b.as_slice()),
                    (SectionTag::Population, &p)
                ]
                .into_iter()
            ),
            Err(LifeOwnerError::ConflictingAuthority)
        ));
        assert!(matches!(
            decode_life(
                SEED,
                SIDE,
                tick + 1,
                [(SectionTag::Population, p.as_slice())].into_iter()
            ),
            Err(LifeOwnerError::ClockMismatch(SectionTag::Population))
        ));
        assert!(matches!(
            decode_life(SEED, SIDE, tick, std::iter::empty()),
            Err(LifeOwnerError::MissingBestiary)
        ));
    }
}
