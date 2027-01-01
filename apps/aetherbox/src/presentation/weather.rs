// SPDX-License-Identifier: Apache-2.0
//! Feedback for a single weather tap. Describe what the command changed,
//! or what the next step will start. Never advance the simulation here.
use crate::{
    aethermire::{MireError, MAX_CHARGE, WET_LIMIT},
    journal::{Command, JournalError, Receipt},
    powers::{Direction, Power, PowerReceipt},
    skyfronts::{FrontError, FrontKind},
    tornadoes::StormError,
    World, WorldError,
};

fn heading(direction: Direction) -> &'static str {
    match direction {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
    }
}

fn tiles(n: u16) -> String {
    format!("{n} {}", if n == 1 { "tile" } else { "tiles" })
}

fn power(kind: Power, r: PowerReceipt) -> Option<String> {
    let (effect, hint) = match kind {
        Power::RainHalo => ("Rain soaked", "Rain had no effect · Try drier ground"),
        Power::QuenchHalo => (
            "Quench put out fires on",
            "Quench found no fire · Tap burning ground",
        ),
        Power::StormArc => (
            "Storm arc struck",
            "Storm arc had no effect · Try dry fuel or sand",
        ),
        Power::GuidingStream => (
            "Stream watered",
            "Stream had no effect · Try an open channel",
        ),
        Power::RimeVeil => ("Rime chilled", "Rime had no effect · Try wet ground"),
        Power::Dryspell => (
            "Dryspell drew water from",
            "Dryspell had no effect · Try damp soil",
        ),
        Power::Thawtouch => (
            "Thaw warmed ice on",
            "Thaw had no effect · Try an icy patch",
        ),
        _ => return None,
    };
    Some(if kind == Power::GuidingStream && r.blocked {
        if r.changed == 0 {
            "Stone blocked the stream · Try another direction".into()
        } else {
            format!("Stream watered {} before hitting stone", tiles(r.changed))
        }
    } else if r.changed == 0 {
        hint.into()
    } else {
        format!("{effect} {}", tiles(r.changed))
    })
}

pub(super) fn cast(world: &World, command: Command, receipt: Receipt) -> Option<String> {
    Some(match (command, receipt) {
        (Command::Aethermire { x, y }, Receipt::Aethermire(added)) => {
            // A second cast may only fit part of a dose. Look up the exact
            // deposit among the bounded active sites, never the whole map.
            let total = world
                .mire()
                .cells()
                .find(|&(tile, _)| tile == (x, y))
                .map(|(_, q)| q);
            match total {
                Some(q) if q == MAX_CHARGE => {
                    format!("Aethermire full · +{added} charge · {q}/{MAX_CHARGE}")
                }
                Some(q) => format!("Aethermire · +{added} charge · {q}/{MAX_CHARGE}"),
                None => format!("Aethermire · +{added} charge"),
            }
        }
        (Command::Power { power: kind, .. }, Receipt::Power(r)) => return power(kind, r),
        (_, Receipt::MagmaVent(r)) => format!("Magma vent affected {}", tiles(r.changed)),
        (_, Receipt::Gale(r)) if r.moved == 0 && r.stopped == 0 => {
            "Gale moved no wildlife · Try near animals".into()
        }
        (_, Receipt::Gale(r)) => {
            format!("Gale · Wildlife moved {} · Blocked {}", r.moved, r.stopped)
        }
        (_, Receipt::Tide(r)) if r.moved_mu == 0 => {
            "No water moved · Aim along an open waterway".into()
        }
        (_, Receipt::Tide(r)) => {
            let mut note = format!("Tide shifted water across {}", tiles(r.changed_tiles));
            if r.blocked_lanes > 0 {
                note.push_str(" · Path partly blocked");
            }
            note
        }
        (Command::Skyfront(spec), Receipt::Skyfront(_)) => {
            let kind = match spec.kind {
                FrontKind::Rain => "Rain",
                FrontKind::Snow => "Snow",
            };
            format!(
                "{kind} front forms next tick · Heading {}",
                heading(spec.direction)
            )
        }
        (Command::Tornado(spec), Receipt::Tornado(_)) => format!(
            "Tornado forms next tick · Heading {}",
            heading(spec.direction)
        ),
        _ => return None,
    })
}

// Only expected player-correctable refusals become UI notices. Preserve
// journal and integrity failures for the host's regular error path.
pub(super) fn refusal(world: &World, x: u16, y: u16, err: &JournalError) -> Option<&'static str> {
    let JournalError::World(reason) = err else {
        return None;
    };
    Some(match reason {
        WorldError::MireRejected(MireError::UnsafeSite) => {
            let c = world.cell(x, y)?;
            if c.lava_mu != 0 {
                "Aethermire needs ground clear of lava"
            } else if c.burning {
                "Aethermire needs ground clear of fire"
            } else if c.water_mu >= WET_LIMIT {
                "Too wet for Aethermire · Try dry ground"
            } else {
                "Aethermire needs solid ground"
            }
        }
        WorldError::MireRejected(MireError::Saturated) => {
            "Aethermire is full here · Let it fade or choose another tile"
        }
        WorldError::MireRejected(MireError::Capacity) => {
            "Too many active spills · Let one fade or weaken it with water"
        }
        WorldError::SkyfrontRejected(FrontError::Duplicate) => {
            "That front is already here · Try another direction"
        }
        WorldError::SkyfrontRejected(FrontError::Capacity) => {
            "Too many weather fronts · Wait for one to pass"
        }
        WorldError::TornadoRejected(StormError::Full) => {
            "Too many tornadoes · Wait for one to pass"
        }
        WorldError::MagmaRejected => "No room for lava · Try ground away from bedrock",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        aethermire::MAX_CELLS,
        hud::Action,
        journal::Journal,
        presentation::{Tap, WorldUi},
        view::Camera,
        Preset,
    };

    fn session() -> (World, Journal) {
        (
            World::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap(),
            Journal::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap(),
        )
    }
    fn tap(w: &mut World, j: &mut Journal, action: Action) -> (Tap, String) {
        let mut ui = WorldUi::compact();
        ui.hud.select_for_pick_test(action);
        let pane = [640, 640];
        let camera = Camera::fit(w.side(), pane);
        let [x, y] = camera.origin(pane);
        let hit = ui
            .tap(
                w,
                j,
                camera,
                pane,
                [x + 31.5 * camera.pitch(), y + 33.5 * camera.pitch()],
            )
            .unwrap();
        let result = ui
            .last_outcome()
            .expect("every weather tap needs a message");
        assert_eq!(result.accepted, matches!(hit, Tap::Action(_)));
        assert!(result.summary.len() < 100 && !result.summary.contains('('));
        (hit, result.summary.clone())
    }

    fn refused(w: &mut World, j: &mut Journal, action: Action, why: &str) {
        let saved = j.encode();
        let state = w.canonical_bytes().unwrap();
        let (hit, text) = tap(w, j, action);
        assert_eq!(hit, Tap::Consumed);
        assert!(text.contains(why), "{text}");
        assert_eq!(j.encode(), saved);
        assert_eq!(w.canonical_bytes().unwrap(), state);
    }

    #[test]
    fn mire_taps_report_only_real_top_ups_and_rejections_never_enter_the_save() {
        let (mut w, mut j) = session();
        let mire = Action::Aethermire;
        for (amount, total) in [(72, 72), (24, 96)] {
            let (hit, text) = tap(&mut w, &mut j, mire);
            assert_eq!(hit, Tap::Action(Receipt::Aethermire(amount)));
            assert!(
                text.contains(&format!("+{amount} charge"))
                    && text.contains(&format!("{total}/96"))
            );
        }
        refused(&mut w, &mut j, mire, "full here");
        let (_, text) = tap(&mut w, &mut j, Action::Power(Power::RainHalo));
        assert!(text.contains("Rain soaked"));
        refused(&mut w, &mut j, mire, "Too wet");
        let (copy, restored) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(copy.encode(), j.encode());
        assert_eq!(
            restored.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn mire_map_capacity_is_distinct_from_a_full_tile() {
        let (mut w, mut j) = session();
        let mut filled = 0;
        'outer: for y in 0..w.side() {
            for x in 0..w.side() {
                if (x, y) != (31, 33) && j.commit(&mut w, Command::Aethermire { x, y }).is_ok() {
                    filled += 1;
                    if filled == MAX_CELLS {
                        break 'outer;
                    }
                }
            }
        }
        assert_eq!(filled, MAX_CELLS);
        refused(&mut w, &mut j, Action::Aethermire, "active spills");
        assert!(refusal(&w, 31, 33, &JournalError::Limit).is_none());
    }

    #[test]
    fn weather_taps_distinguish_no_effect_partial_flow_and_delayed_fronts() {
        let (mut w, mut j) = session();
        let (hit, text) = tap(&mut w, &mut j, Action::Power(Power::QuenchHalo));
        assert!(matches!(hit,Tap::Action(Receipt::Power(r)) if r.changed==0));
        assert!(text.contains("no fire"));
        for (k, name) in [
            (Power::Dryspell, "Dryspell"),
            (Power::StormArc, "Storm arc"),
            (Power::RimeVeil, "Rime"),
            (Power::Thawtouch, "Thaw"),
            (Power::GuidingStream, "Stream"),
        ] {
            let (_, text) = tap(&mut w, &mut j, Action::Power(k));
            assert!(text.to_lowercase().contains(&name.to_lowercase()), "{text}");
        }
        assert_eq!(
            power(
                Power::GuidingStream,
                PowerReceipt {
                    changed: 1,
                    blocked: true
                }
            )
            .unwrap(),
            "Stream watered 1 tile before hitting stone"
        );
        let front = Action::Skyfront(FrontKind::Rain);
        let (_, text) = tap(&mut w, &mut j, front);
        assert!(text.contains("next tick"));
        refused(&mut w, &mut j, front, "already here");
    }
}
