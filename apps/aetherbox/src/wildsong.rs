//! Optional paused ecology starter built through ordinary portable ABJ actions.
//! No precomputed actor outcomes, treasury or hidden world state.
use crate::{
    bestiary::{BiomeProfile, Kind},
    biome_brush::Profile,
    journal::{Command, Journal, JournalError, Receipt},
    specimen_studio::CatalogEntry,
    Preset, World,
};
use eidolith_ethelia::{
    blueprint::DevelopmentalStage,
    taxonomy::{BodyPlan, KingdomId},
};
use std::collections::BTreeSet;

pub const SEED: u64 = 4507;
pub const SIDE: u16 = 64;
pub const PRESET: Preset = Preset::Ring;

const WILDLIFE: [(Kind, u16, u16); 5] = [
    (Kind::VerdantStag, 8, 29),
    (Kind::VerdantStag, 10, 28),
    (Kind::GloomStalker, 13, 28),
    (Kind::AbyssShoal, 4, 29),
    (Kind::AbyssShoal, 4, 31),
];
const FIELD: [(CatalogEntry, BiomeProfile, u16, u16, u32); 2] = [
    (
        CatalogEntry {
            kingdom: KingdomId::MicrofaunaTinyLife,
            plan: BodyPlan::HexapodArthropod,
        },
        BiomeProfile::DampForestFloor,
        10,
        25,
        29,
    ),
    (
        CatalogEntry {
            kingdom: KingdomId::XenomorphicUnknown,
            plan: BodyPlan::GelatinousAmoeboid,
        },
        BiomeProfile::UmbralFloor,
        12,
        24,
        30,
    ),
];

#[derive(Debug)]
pub enum WildsongError {
    Journal(JournalError),
    UnexpectedReceipt,
    Habitat,
    Actor,
}
impl std::fmt::Display for WildsongError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wildsong setup: {self:?}")
    }
}
impl std::error::Error for WildsongError {}
impl From<JournalError> for WildsongError {
    fn from(value: JournalError) -> Self {
        Self::Journal(value)
    }
}

/// Prepare a new independent Ring world at tick zero. The host owns pausing
/// its UI before gameplay resumes; this function cannot advance that clock.
pub fn prepare() -> Result<(Journal, World), WildsongError> {
    let mut journal = Journal::new(SEED, PRESET, SIDE)?;
    let mut world = World::new(SEED, PRESET, SIDE).map_err(JournalError::from)?;
    for (profile, x0, y0) in [
        (Profile::WhisperGlade, 10, 25),
        (Profile::UmbralShelf, 12, 24),
    ] {
        for x in x0..=x0 + 1 {
            for y in y0..=y0 + 1 {
                if journal.commit(&mut world, Command::Biome { x, y, profile })?
                    != Receipt::Biome(true)
                {
                    return Err(WildsongError::UnexpectedReceipt);
                }
            }
        }
    }
    let mut ids = BTreeSet::new();
    for (kind, x, y) in WILDLIFE {
        if !world.cell(x, y).is_some_and(|cell| kind.suitable(cell)) {
            return Err(WildsongError::Habitat);
        }
        let Receipt::Spawn(id) = journal.commit(&mut world, Command::Spawn { x, y, kind })? else {
            return Err(WildsongError::UnexpectedReceipt);
        };
        if !ids.insert(id)
            || !world
                .bestiary()
                .get(id)
                .is_some_and(|actor| (actor.kind, actor.x, actor.y) == (kind, x, y))
        {
            return Err(WildsongError::Actor);
        }
    }
    for (entry, habitat, x, y, design) in FIELD {
        if !world.cell(x, y).is_some_and(|cell| habitat.admits(cell)) {
            return Err(WildsongError::Habitat);
        }
        let Receipt::SpecimenDeployed(id) = journal.commit(
            &mut world,
            Command::DeploySpecimen {
                x,
                y,
                entry,
                stage: DevelopmentalStage::MatureAdult,
                design,
            },
        )?
        else {
            return Err(WildsongError::UnexpectedReceipt);
        };
        if !ids.insert(id)
            || !world
                .field()
                .and_then(|field| field.get(id))
                .is_some_and(|actor| actor.entry() == entry && actor.tile() == (x, y))
        {
            return Err(WildsongError::Actor);
        }
    }
    world.take_sound_events();
    Ok((journal, world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specimen_studio::author;

    #[test]
    fn wildsong_starts_paused_from_public_commands_and_replays_live_movers() {
        let (mut outbound, mut live) = prepare().unwrap();
        assert_eq!((live.seed(), live.side(), live.tick()), (SEED, SIDE, 0));
        assert!(live.civilizations().towns().is_empty());
        let actors: Vec<_> = live
            .bestiary()
            .individuals()
            .map(|actor| (actor.id, actor.kind, (actor.x, actor.y), actor.age_ticks))
            .collect();
        assert_eq!(
            actors
                .iter()
                .map(|&(_, kind, (x, y), _)| (kind, x, y))
                .collect::<Vec<_>>(),
            WILDLIFE
        );
        let cards: Vec<_> = live.field().unwrap().individuals().collect();
        assert_eq!(cards.len(), FIELD.len());
        for (actor, (entry, habitat, x, y, design)) in cards.into_iter().zip(FIELD) {
            let authored = author(SEED, design, entry, DevelopmentalStage::MatureAdult)
                .unwrap()
                .card
                .export_eth1();
            assert_eq!(actor.card(), &authored);
            assert_eq!(actor.tile(), (x, y));
            assert_eq!(actor.age_ticks(), 0);
            assert!(habitat.admits(live.cell(x, y).unwrap()));
        }
        let initial = outbound.encode();
        assert_eq!(&initial[..4], b"ABJ1");
        assert_eq!(prepare().unwrap().0.encode(), initial);
        let (mut reopened, mut cold) = Journal::reopen(&initial).unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            live.canonical_bytes().unwrap()
        );
        assert_eq!(reopened.encode(), initial);
        let mut observed_mover = false;
        let mut observed_swimmer = false;
        for _ in 0..8 {
            outbound.advance(&mut live).unwrap();
            reopened.advance(&mut cold).unwrap();
            assert_eq!(
                cold.canonical_bytes().unwrap(),
                live.canonical_bytes().unwrap()
            );
            assert_eq!(outbound.encode(), reopened.encode());
            for &(id, kind, origin, age) in &actors {
                if let Some(actor) = live.bestiary().get(id) {
                    assert_eq!(actor.kind, kind);
                    assert_eq!(actor.age_ticks, age + live.tick() as u16);
                    if (actor.x, actor.y) != origin {
                        observed_mover = true;
                        if kind == Kind::AbyssShoal
                            && live.cell(actor.x, actor.y).unwrap().water_mu >= 180
                        {
                            observed_swimmer = true;
                        }
                    }
                }
            }
        }
        assert!(observed_mover && observed_swimmer);
        assert_eq!(live.field().unwrap().individuals().count(), FIELD.len());
    }
}
