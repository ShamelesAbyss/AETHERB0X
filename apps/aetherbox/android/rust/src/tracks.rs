// SPDX-License-Identifier: Apache-2.0
use aetherbox::{
    bestiary::{Individual, Kind},
    World,
};
use std::fmt::Write;

pub(super) fn describe(world: &World, animal: &Individual, out: &mut String) {
    let Some(signs) = world.habitat_signs(animal.id) else {
        return;
    };
    if let Some((x, y)) = world.animal_previous_tile(animal.id) {
        if (x, y) != (animal.x, animal.y) {
            let _ = writeln!(out, "Last position · {x}, {y} → {}, {}", animal.x, animal.y);
        }
    }
    let need = if signs.exposed {
        if animal.kind == Kind::AbyssShoal
            && world
                .cell(animal.x, animal.y)
                .is_some_and(|c| c.water_mu < 180)
        {
            "Stranded · needs deeper water"
        } else {
            "Exposed · needs refuge"
        }
    } else if signs.temperature_stress {
        "Temperature stress"
    } else if animal.energy < 200 {
        "Low energy"
    } else {
        "Within temperature range"
    };
    let supply = match animal.kind {
        Kind::GloomStalker => {
            if signs.can_feed_here {
                "prey within reach"
            } else {
                "no prey within reach"
            }
        }
        Kind::AetherDrift => {
            if signs.can_feed_here {
                "sunlight available"
            } else {
                "cannot recharge here"
            }
        }
        _ => {
            if signs.can_feed_here {
                "food here"
            } else {
                "cannot feed here"
            }
        }
    };
    let _ = writeln!(out, "{need} · {supply}");
    if signs.nearby_hunters > 0 {
        let _ = writeln!(out, "Gloom Stalkers nearby · {}", signs.nearby_hunters);
    }
    if let Some((x, y)) = signs.refuge {
        let label = if !signs.refuge_has_food {
            "Open passage"
        } else {
            match animal.kind {
                Kind::GloomStalker => "Hunting ground",
                Kind::AetherDrift => "Sunlit passage",
                _ => "Feeding ground",
            }
        };
        let _ = writeln!(
            out,
            "{label} · {x}, {y}  ·  Open exits {}",
            signs.open_exits
        );
    } else {
        let _ = writeln!(out, "No open exit on adjacent tiles");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inspection_subject, InspectionSubject};
    use aetherbox::{
        journal::{Command, Journal, Receipt},
        powers::{Direction, Power},
        Preset,
    };

    #[test]
    fn tracked_shoal_reports_actual_distress_and_refuge_without_writing_the_save() {
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut journal, mut world) = Journal::reopen(&start.encode()).unwrap();
        let Receipt::Spawn(id) = journal
            .commit(
                &mut world,
                Command::Spawn {
                    x: 16,
                    y: 34,
                    kind: Kind::AbyssShoal,
                },
            )
            .unwrap()
        else {
            panic!("missing shoal")
        };
        let read = |w: &World| {
            inspection_subject(w, 16, 34, Some(InspectionSubject::Bestiary(id))).unwrap()
        };
        assert!(read(&world).contains("Open exits"));
        for (power, exposed) in [(Power::Dryspell, true), (Power::RainHalo, false)] {
            journal
                .commit(
                    &mut world,
                    Command::Power {
                        x: 16,
                        y: 34,
                        power,
                        direction: Direction::East,
                        brush: None,
                    },
                )
                .unwrap();
            let state = world.canonical_bytes().unwrap();
            let bytes = journal.encode();
            let report = read(&world);
            assert_eq!(report.contains("Stranded"), exposed, "{report}");
            if exposed {
                assert!(report.contains("No open exit"));
            }
            assert!(state == world.canonical_bytes().unwrap());
            assert_eq!(journal.encode(), bytes);
            assert_eq!(read(&Journal::reopen(&bytes).unwrap().1), report);
            for _ in 0..4 {
                journal.advance(&mut world).unwrap();
            }
        }
    }
}
