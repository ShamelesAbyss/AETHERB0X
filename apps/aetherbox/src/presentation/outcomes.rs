// SPDX-License-Identifier: Apache-2.0
//! Short confirmations for accepted map taps. IDs and counts come from
//! the committed receipt, even when several animals share the target tile.
use crate::{
    bestiary::AfflictionEffect,
    godcraft::ChanceKind,
    hud::{tool_info, Action},
    journal::{Command, Receipt},
    World,
};

fn animal(world: &World, id: u64) -> String {
    let name = world
        .bestiary()
        .get(id)
        .map_or("Creature", |a| a.kind.label());
    format!("{name} #{id}")
}

pub(super) fn summary(
    world: &World,
    selected: Action,
    command: Command,
    receipt: Receipt,
) -> String {
    match (command, receipt) {
        (_, Receipt::Spawn(id)) => format!("Placed {}", animal(world, id)),
        (Command::SpawnExotic { recipe, .. }, Receipt::ExoticSpawned(id)) => {
            format!("Placed {} #{id}", recipe.label())
        }
        (_, Receipt::SpecimenDeployed(id)) => format!("Placed {} #{id}", tool_info(selected).name),
        (_, Receipt::ShepherdPull(pull)) => {
            let (x, y) = pull.to;
            format!("{} moved to {x}, {y}", animal(world, pull.id))
        }
        (Command::Affliction { id, effect }, Receipt::Affliction) => {
            let target = animal(world, id);
            if effect == AfflictionEffect::Clear {
                format!("{target} · No active enchantment")
            } else {
                format!("{} on {target}", effect.label())
            }
        }
        (Command::Trait { id, .. }, Receipt::Trait) => {
            format!("{} · {} set", animal(world, id), tool_info(selected).name)
        }
        (_, Receipt::Terrain) => format!("{} applied", tool_info(selected).name),
        (_, Receipt::Biome(changed)) => {
            let name = tool_info(selected).name;
            if changed {
                format!("Painted {name}")
            } else {
                format!("{name} · Tile unchanged")
            }
        }
        (_, Receipt::RuneOfChance(r)) => {
            let effect = match r.kind {
                ChanceKind::Sprout => "Sprout",
                ChanceKind::Drizzle => "Drizzle",
                ChanceKind::Thaw => "Thaw",
            };
            if r.changed {
                format!("Rune of chance · {effect}")
            } else {
                format!("Rune of chance · {effect} had no effect")
            }
        }
        (_, Receipt::RunesSeeded(0)) => "Rune pattern set · No active tiles".into(),
        (_, Receipt::RunesSeeded(1)) => "Rune pattern set · 1 active tile".into(),
        (_, Receipt::RunesSeeded(n)) => format!("Rune pattern set · {n} active tiles"),
        (_, Receipt::RunesCleared(true)) => "Rune pattern cleared".into(),
        (_, Receipt::RunesCleared(false)) => "No rune pattern to clear".into(),
        (_, Receipt::StarfallScattered(r)) => {
            format!(
                "Starfall · Tiles changed {} · Animals moved {}",
                r.terrain.changed, r.animals.moved
            )
        }
        (Command::Summon { kind, .. }, Receipt::Summoned(id)) => {
            format!("Summoned {} #{id}", kind.label())
        }
        (_, Receipt::Warded(0)) => "Ward dealt no damage".into(),
        (_, Receipt::Warded(n)) => format!("Ward dealt {}.{} damage", n / 10, n % 10),
        (_, Receipt::FootbridgeBuilt(id)) => format!("Built footbridge #{id}"),
        (Command::CancelLandCaravan(id), Receipt::LandCaravanCancelled) => {
            format!("Recalled caravan #{id}")
        }
        (_, Receipt::Fortified) => "Fort built".into(),
        (_, Receipt::CropPlanted(id)) => format!("Planted crop plot #{id}"),
        (_, Receipt::CropHarvested(r)) => format!("Harvested plot #{} · +{} food", r.id, r.food),
        // Other actions have their own confirmation panels or return early.
        _ => format!("{} accepted", tool_info(selected).name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        exotics::Recipe,
        hud::Category,
        journal::Journal,
        presentation::{Tap, WorldUi},
        view::Camera,
        Preset,
    };

    fn tap(
        world: &mut World,
        journal: &mut Journal,
        action: Action,
        x: u16,
        y: u16,
    ) -> (Receipt, String) {
        let mut ui = WorldUi::compact();
        let pane = [640, 640];
        let camera = Camera::fit(world.side(), pane);
        if matches!(action, Action::Spawn(_)) {
            let menu = ui.hud.category_center(pane, Category::Life).unwrap();
            assert_eq!(
                ui.tap(world, journal, camera, pane, menu).unwrap(),
                Tap::Consumed
            );
            let button = ui.hud.action_center(pane, action).unwrap();
            assert_eq!(
                ui.tap(world, journal, camera, pane, button).unwrap(),
                Tap::Consumed
            );
        } else {
            ui.hud.select_for_pick_test(action);
        }
        let [left, top] = camera.origin(pane);
        let point = [
            left + (f32::from(x) + 0.5) * camera.pitch(),
            top + (f32::from(y) + 0.5) * camera.pitch(),
        ];
        let Tap::Action(receipt) = ui.tap(world, journal, camera, pane, point).unwrap() else {
            panic!("expected an accepted tap");
        };
        let result = ui.last_outcome().unwrap();
        assert!(result.accepted && !result.summary.contains('('));
        (receipt, result.summary.clone())
    }

    #[test]
    fn life_drawer_names_the_new_animal_on_a_shared_tile() {
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut j, mut w) = Journal::reopen(&start.encode()).unwrap();
        for id in [1, 2] {
            let (receipt, text) = tap(&mut w, &mut j, Action::Spawn(Kind::VerdantStag), 30, 7);
            assert_eq!(receipt, Receipt::Spawn(id));
            assert_eq!(text, format!("Placed Verdant Stag #{id}"));
        }
        let (copy, restored) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(copy.encode(), j.encode());
        assert!(restored.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    }

    #[test]
    fn enchantment_and_exotic_placement_name_the_right_creature() {
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut j, mut w) = Journal::reopen(&start.encode()).unwrap();
        tap(&mut w, &mut j, Action::Spawn(Kind::VerdantStag), 30, 7);
        let (_, text) = tap(
            &mut w,
            &mut j,
            Action::Afflict(AfflictionEffect::Wardlight),
            30,
            7,
        );
        assert_eq!(text, "Wardlight on Verdant Stag #1");
        let (_, text) = tap(
            &mut w,
            &mut j,
            Action::Afflict(AfflictionEffect::Clear),
            30,
            7,
        );
        assert_eq!(text, "Verdant Stag #1 · No active enchantment");
        let (receipt, text) = tap(
            &mut w,
            &mut j,
            Action::SpawnExotic(Recipe::AbyssLantern),
            15,
            31,
        );
        assert_eq!(receipt, Receipt::ExoticSpawned(1));
        assert_eq!(text, "Placed Abyss Lantern #1");
    }

    #[test]
    fn accepted_empty_clear_does_not_claim_a_pattern_was_removed() {
        let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let (receipt, text) = tap(&mut w, &mut j, Action::ClearRune, 31, 33);
        assert_eq!(receipt, Receipt::RunesCleared(false));
        assert_eq!(text, "No rune pattern to clear");
    }
}
