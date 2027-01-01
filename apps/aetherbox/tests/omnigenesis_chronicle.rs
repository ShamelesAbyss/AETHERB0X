use aetherbox::{
    chronicle::TICKS_PER_YEAR,
    civilizations::{worker_name, Culture, Decree},
    journal::{Command, Journal},
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    Preset, Ruleset, Tool, World,
};

fn valley(rules: Ruleset) -> (Journal, World) {
    let w = World::new_with_ruleset(7433, Preset::BoxWorld, 32, rules).unwrap();
    let j = Journal::new_with_ruleset(7433, Preset::BoxWorld, 32, rules).unwrap();
    (j, w)
}

#[test]
fn watershed_pays_for_fields_and_uses_real_resident_harvests() {
    let mut w = World::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
    let mut j = Journal::new_with_ruleset(9181, Preset::Watershed, 32, Ruleset::V020).unwrap();
    j.commit(
        &mut w,
        Command::Found {
            x: 12,
            y: 13,
            culture: Culture::Dawnfolk,
        },
    )
    .unwrap();
    let mut assigned = false;
    let mut harvested = 0;
    for tick in 1..=192 {
        j.advance(&mut w).unwrap();
        if let Some(order) = w.farmhand(1) {
            assigned = true;
            assert!(w
                .civilizations()
                .workers()
                .iter()
                .any(|worker| worker.id == order.worker && worker.town == 1));
            assert!(w
                .crops()
                .unwrap()
                .plots()
                .iter()
                .any(|p| p.id() == order.plot && p.town() == 1));
        }
        for receipt in w.crop_receipts().rev().take_while(|r| r.tick == tick) {
            if receipt.event == aetherbox::crop_plots::CropEvent::Harvested {
                assert!(receipt.food > 0);
                harvested += 1;
            }
        }
    }
    assert!(assigned && harvested > 0);
    let history = w.chronicle_text();
    assert_eq!(history.matches("first harvest").count(), 1);
    assert!(history.contains(&format!("Harvests {harvested}  ·")));
    let (_, replay) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(history, replay.chronicle_text());
    assert!(w.canonical_bytes().unwrap() == replay.canonical_bytes().unwrap());
}

#[test]
fn paused_commands_and_later_censuses_replay_without_changing_state() {
    let (mut j, mut w) = valley(Ruleset::V020);
    assert!(w.chronicle_text().contains("first page awaits"));
    for (x, culture) in [(12, Culture::Verdant), (19, Culture::Stonekin)] {
        j.commit(&mut w, Command::Found { x, y: 16, culture })
            .unwrap();
    }
    let first = w.chronicle_text();
    assert_eq!(first.matches(" founded ").count(), 2);
    assert!(first.contains(&worker_name(1, Culture::Verdant)));
    assert!(j
        .commit(
            &mut w,
            Command::Found {
                x: 12,
                y: 16,
                culture: Culture::Dawnfolk
            }
        )
        .is_err());
    assert_eq!(first, w.chronicle_text());
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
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
    assert!(w.chronicle_text().contains("became allies"));
    j.commit(
        &mut w,
        Command::Terrain {
            x: 12,
            y: 16,
            tool: Tool::Rain,
        },
    )
    .unwrap();
    assert!(w.chronicle_text().contains("Water covered the heart"));
    for _ in 0..TICKS_PER_YEAR * 2 {
        j.advance(&mut w).unwrap();
    }
    let state = w.canonical_bytes().unwrap();
    let bytes = j.encode();
    let expected = w.chronicle_for_journal(&j);
    assert_eq!(expected.matches("became allies").count(), 1);
    assert!(expected.contains("Census from year 1 to 3"));
    assert_eq!(w.canonical_bytes().unwrap(), state);
    assert_eq!(j.encode(), bytes);
    let (cold_j, cold_w) = Journal::reopen(&bytes).unwrap();
    assert_eq!(expected, cold_w.chronicle_for_journal(&cold_j));
    assert_eq!(cold_w.canonical_bytes().unwrap(), state);
}

#[test]
fn staged_private_cache_restores_annals_on_demand_even_at_tick_zero() {
    for ticks in [0, 7] {
        let (mut j, mut w) = valley(Ruleset::V010);
        j.commit(
            &mut w,
            Command::Terrain {
                x: 12,
                y: 16,
                tool: Tool::Lower,
            },
        )
        .unwrap();
        for _ in 0..ticks {
            j.advance(&mut w).unwrap();
        }
        let bytes = j.encode();
        let payload = capture_local_payload(&w, &j).unwrap();
        let (mut cj, mut cw) =
            reopen_local_payload(&bytes, &payload, |a, b| a == bytes && b == payload).unwrap();
        assert_eq!(cw.chronicle_for_journal(&cj), w.chronicle_text());
        for _ in 0..5 {
            j.advance(&mut w).unwrap();
            cj.advance(&mut cw).unwrap();
        }
        assert_eq!(cw.chronicle_for_journal(&cj), w.chronicle_text());
        assert_eq!(cw.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    }
}

#[test]
fn retained_history_keeps_both_ends_and_discloses_omissions() {
    let (mut j, mut w) = valley(Ruleset::V020);
    for tick in 0..220 {
        let tool = if tick % 2 == 0 {
            Tool::Lower
        } else {
            Tool::Raise
        };
        j.commit(&mut w, Command::Terrain { x: 12, y: 16, tool })
            .unwrap();
        j.advance(&mut w).unwrap();
    }
    let text = w.chronicle_text();
    assert!(text.contains("Y1  ·  Terrain lowered"));
    assert!(text.contains("Y7  ·  Terrain raised"));
    assert!(text.contains("60 intervening entries omitted"));
    assert!(text.len() <= 24 * 1024);
}
