// SPDX-License-Identifier: Apache-2.0
//! Actual paid local exchanges, without editing civic stocks or receipts.
use aetherbox::{
    civilizations::{Culture, Decree},
    journal::{Command, Journal},
    trade_winds::{Delivery, Exchange},
    Preset, Ruleset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

fn valley(rules: Ruleset, soil_rows: bool) -> (Journal, World) {
    let mut w = World::new_with_ruleset(7433, Preset::BoxWorld, 32, rules).unwrap();
    let mut j = Journal::new_with_ruleset(7433, Preset::BoxWorld, 32, rules).unwrap();
    for (center, culture, crop) in [
        (12u16, Culture::Verdant, EntropyMaterial::Timber),
        (19, Culture::Stonekin, EntropyMaterial::Stone),
    ] {
        for y in 13..=19 {
            for x in center - 3..=center + 3 {
                let surface = if soil_rows && y % 2 == 0 {
                    EntropyMaterial::Soil
                } else {
                    crop
                };
                j.commit(
                    &mut w,
                    Command::Terrain {
                        x,
                        y,
                        tool: Tool::Paint(surface),
                    },
                )
                .unwrap();
            }
        }
        j.commit(
            &mut w,
            Command::Found {
                x: center,
                y: 16,
                culture,
            },
        )
        .unwrap();
    }
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
    assert!(w.trade_winds(0).links.is_empty());
    (j, w)
}

#[test]
fn one_paid_swap_records_both_materials_and_the_timber_giver() {
    let (mut j, mut w) = valley(Ruleset::V010, true);
    for _ in 0..16 {
        j.advance(&mut w).unwrap();
    }
    let map = w.trade_winds(16);
    assert_eq!(
        map.links[0].deliveries,
        vec![Delivery {
            tick: 16,
            from: 1,
            to: 2,
            goods: Exchange::LocalBarter {
                timber: 2,
                stone: 2
            }
        }]
    );
    assert!(w.trade_winds(17).links.is_empty());
}

#[test]
fn local_food_aid_is_counted_at_the_first_actual_transfer() {
    let (mut j, mut w) = valley(Ruleset::V020, false);
    for _ in 0..47 {
        j.advance(&mut w).unwrap();
    }
    assert!(w.trade_winds(0).links.is_empty());
    j.advance(&mut w).unwrap();
    let map = w.trade_winds(0);
    assert_eq!(
        map.links[0].deliveries,
        vec![Delivery {
            tick: 48,
            from: 1,
            to: 2,
            goods: Exchange::AlliedFood { rations: 2 }
        }]
    );
    let saved = j.encode();
    let (journal, world) = Journal::reopen(&saved).unwrap();
    assert_eq!(world.trade_winds(0), map);
    assert_eq!(journal.encode(), saved);
}
