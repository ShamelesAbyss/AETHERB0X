//! Optional paused Harbor Pact lesson, built entirely with ordinary accepted
//! ABJ commands. It grants no extra stocks and never launches the player's boat.
use crate::{
    civilizations::{Culture, Decree, Relation, VoyageError, VoyagePurpose},
    journal::{Command, Journal, JournalError, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

pub const SEED: u64 = 3;
pub const SIDE: u16 = 32;
pub const ORIGIN: (u16, u16) = (10, 16);
pub const DESTINATION: (u16, u16) = (16, 16);
pub const ORIGIN_TOWN: u32 = 1;
pub const DESTINATION_TOWN: u32 = 2;
pub const MAX_SETUP_TICK: u64 = 90;
pub const MAX_SETUP_ACTIONS: usize = 616;
const BOARD_PREPARATION_LIMIT: u64 = MAX_SETUP_TICK - 2;

#[derive(Debug)]
pub enum HarborPactError {
    Journal(JournalError),
    UnexpectedReceipt,
    MissingWar,
    MissingDockWorker,
    LaunchBlocked(VoyageError),
    MissingVoyagePlan,
}
impl std::fmt::Display for HarborPactError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Harbor Pact setup: {self:?}")
    }
}
impl std::error::Error for HarborPactError {}
impl From<JournalError> for HarborPactError {
    fn from(value: JournalError) -> Self {
        Self::Journal(value)
    }
}

fn edit(
    j: &mut Journal,
    w: &mut World,
    (x, y): (u16, u16),
    tool: Tool,
) -> Result<(), HarborPactError> {
    if j.commit(w, Command::Terrain { x, y, tool })? != Receipt::Terrain {
        return Err(HarborPactError::UnexpectedReceipt);
    }
    Ok(())
}

fn replant(j: &mut Journal, w: &mut World) -> Result<(), HarborPactError> {
    for y in 13..=19 {
        for x in 7..=12 {
            edit(j, w, (x, y), Tool::Paint(EntropyMaterial::Timber))?;
        }
    }
    Ok(())
}

fn found(
    j: &mut Journal,
    w: &mut World,
    (x, y): (u16, u16),
    culture: Culture,
    id: u32,
) -> Result<(), HarborPactError> {
    if j.commit(w, Command::Found { x, y, culture })? != Receipt::Found(id) {
        return Err(HarborPactError::UnexpectedReceipt);
    }
    Ok(())
}

/// Assemble an independently playable lesson while leaving any existing world
/// untouched. This freezes exactly at validated supply readiness; the caller
/// owns the paused UI and should not advance before the player is ready.
pub fn prepare() -> Result<(Journal, World), HarborPactError> {
    let mut j = Journal::new(SEED, Preset::BoxWorld, SIDE)?;
    let mut w = World::new(SEED, Preset::BoxWorld, SIDE).map_err(JournalError::from)?;
    for tile in [ORIGIN, DESTINATION] {
        for _ in 0..3 {
            edit(&mut j, &mut w, tile, Tool::Raise)?;
        }
    }
    // This authored setup uses real local scarcity, not an injected treaty or
    // treasury. The final peace and alliance are public accepted actions.
    for y in 13..=19 {
        for x in 13..=19 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone))?;
        }
    }
    replant(&mut j, &mut w)?;
    found(&mut j, &mut w, ORIGIN, Culture::Verdant, ORIGIN_TOWN)?;
    found(
        &mut j,
        &mut w,
        DESTINATION,
        Culture::Emberborn,
        DESTINATION_TOWN,
    )?;
    while w.tick() < BOARD_PREPARATION_LIMIT
        && w.civilizations().relation(ORIGIN_TOWN, DESTINATION_TOWN) != Some(Relation::War)
    {
        if w.tick() % 8 == 0 {
            replant(&mut j, &mut w)?;
        }
        j.advance(&mut w)?;
    }
    if w.civilizations().relation(ORIGIN_TOWN, DESTINATION_TOWN) != Some(Relation::War) {
        return Err(HarborPactError::MissingWar);
    }

    // The work radius is no longer flooded. A small local flood prompts a
    // real worker to return to the raised home berth before the lane opens.
    for _ in 0..3 {
        edit(&mut j, &mut w, (9, 16), Tool::Raise)?;
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Lower)?;
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Rain)?;
    }
    for _ in 0..2 {
        j.advance(&mut w)?;
    }
    if !w
        .civilizations()
        .workers()
        .iter()
        .any(|a| a.town == ORIGIN_TOWN && (a.x, a.y) == ORIGIN && a.hp >= 70)
    {
        return Err(HarborPactError::MissingDockWorker);
    }
    for x in 11..=15 {
        for _ in 0..4 {
            edit(&mut j, &mut w, (x, 16), Tool::Lower)?;
        }
        for _ in 0..5 {
            edit(&mut j, &mut w, (x, 16), Tool::Rain)?;
        }
    }
    let receipt = j.commit(
        &mut w,
        Command::Decree {
            a: ORIGIN_TOWN,
            b: DESTINATION_TOWN,
            kind: Decree::Alliance,
        },
    )?;
    if receipt != Receipt::Decreed {
        return Err(HarborPactError::UnexpectedReceipt);
    }
    let preview = w.voyage_preview(ORIGIN_TOWN, DESTINATION_TOWN, VoyagePurpose::Supply);
    if let Some(error) = preview.blocker {
        return Err(HarborPactError::LaunchBlocked(error));
    }
    if preview.passenger.is_none() || preview.route_edges.is_none() {
        return Err(HarborPactError::MissingVoyagePlan);
    }
    // These sound cues describe past setup, not gameplay after opening.
    w.take_sound_events();
    Ok((j, w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::{Accord, MaritimeKind, SUPPLY_FOOD, VOYAGE_FOOD, VOYAGE_WOOD},
        WorldError,
    };

    #[test]
    fn harbor_pact_is_bounded_unlaunched_portable_and_pays_for_same_crew_return() {
        let (mut live_j, mut live) = prepare().unwrap();
        assert!(live.tick() <= MAX_SETUP_TICK);
        assert!(live.civilizations().voyages().is_empty());
        assert_eq!(
            live.civilizations().accord(ORIGIN_TOWN, DESTINATION_TOWN),
            Some(Accord::Alliance)
        );
        let bytes = live_j.encode();
        assert_eq!(&bytes[..4], b"ABJ1");
        assert!(bytes.len() <= 28 + MAX_SETUP_ACTIONS * 32 + 4);
        let (mut replay_j, mut replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(replay_j.encode(), bytes);
        assert_eq!(
            replay.canonical_bytes().unwrap(),
            live.canonical_bytes().unwrap()
        );
        let preview = live.voyage_preview(ORIGIN_TOWN, DESTINATION_TOWN, VoyagePurpose::Supply);
        let crew = preview.passenger.unwrap();
        let before = live.civilizations().towns()[0];
        let command = Command::Supply {
            origin: ORIGIN_TOWN,
            destination: DESTINATION_TOWN,
        };
        for (journal, world) in [(&mut live_j, &mut live), (&mut replay_j, &mut replay)] {
            assert_eq!(journal.commit(world, command).unwrap(), Receipt::Voyage);
            let town = world.civilizations().towns()[0];
            assert_eq!(before.wood - town.wood, VOYAGE_WOOD);
            assert_eq!(before.food - town.food, VOYAGE_FOOD + SUPPLY_FOOD);
            assert_eq!(world.civilizations().voyages()[0].passenger, crew);
            assert_eq!(world.civilizations().voyages()[0].cargo_food, SUPPLY_FOOD);
            let accepted = journal.encode();
            assert!(matches!(
                journal.commit(world, command),
                Err(JournalError::World(WorldError::VoyageRejected(
                    VoyageError::Busy
                )))
            ));
            assert_eq!(journal.encode(), accepted);
        }
        for _ in 0..14 {
            live_j.advance(&mut live).unwrap();
            replay_j.advance(&mut replay).unwrap();
            assert_eq!(
                replay.canonical_bytes().unwrap(),
                live.canonical_bytes().unwrap()
            );
        }
        assert!(live.civilizations().voyages().is_empty());
        let receipts: Vec<_> = live
            .civilizations()
            .maritime_events()
            .filter(|e| e.passenger == crew && e.purpose == VoyagePurpose::Supply)
            .collect();
        assert_eq!(
            receipts
                .iter()
                .filter(|e| e.kind == MaritimeKind::Delivered)
                .count(),
            1
        );
        assert!(receipts
            .iter()
            .any(|e| e.kind == MaritimeKind::Delivered && e.cargo_food == SUPPLY_FOOD));
        assert!(receipts.iter().any(|e| e.kind == MaritimeKind::Returned));
        assert_eq!(live_j.encode(), replay_j.encode());
    }
}
