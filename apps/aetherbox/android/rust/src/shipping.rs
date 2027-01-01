// SPDX-License-Identifier: Apache-2.0
//! Maritime observations for the existing Frontier tile inspector.
use aetherbox::{
    civilizations::{MaritimeKind, VoyagePhase, VoyagePurpose},
    World,
};
use std::fmt::Write;

fn name(world: &World, town: u32) -> String {
    world
        .town_name(town)
        .unwrap_or_else(|| format!("Town #{town}"))
}

fn purpose(kind: VoyagePurpose) -> &'static str {
    match kind {
        VoyagePurpose::Supply => "Supply",
        VoyagePurpose::Migration => "Migration",
        VoyagePurpose::Raid => "Raid",
        VoyagePurpose::Siege => "Siege",
    }
}

pub(super) fn describe(
    world: &World,
    tile: (u16, u16),
    owner: Option<u32>,
    watched_worker: Option<u32>,
    out: &mut String,
) {
    let civ = world.civilizations();
    // A passing ship may be crossing another town's territory. Prefer the
    // selected crew at a crossing. Only look up a local route otherwise.
    let here = civ
        .voyages()
        .iter()
        .filter(|v| v.position == tile)
        .min_by_key(|v| (Some(v.passenger) != watched_worker, v.passenger));
    let local = owner.filter(|id| here.map_or(true, |v| [v.origin, v.destination].contains(id)));
    let ship = here.or_else(|| {
        let town = local?;
        civ.voyages()
            .iter()
            .find(|v| v.origin == town || v.destination == town)
    });

    if let Some(port) =
        local.and_then(|id| civ.towns().iter().find(|t| t.id == id && t.residents > 0))
    {
        // Shore access says nothing about supplies, alliances or readiness.
        if world.has_harbor(port.x, port.y) {
            let _ = writeln!(
                out,
                "Harbor · {} #{} · Hall at {}, {}",
                name(world, port.id),
                port.id,
                port.x,
                port.y
            );
        }
    }

    if let Some(v) = ship {
        let from = name(world, v.origin);
        let to = name(world, v.destination);
        let _ = writeln!(
            out,
            "{} ship · Crew #{} · At {}, {}",
            purpose(v.purpose),
            v.passenger,
            v.position.0,
            v.position.1
        );
        match v.phase {
            VoyagePhase::Outbound => {
                let _ = write!(out, "{from} → {to}");
            }
            // A ship can turn back before reaching its destination.
            VoyagePhase::Returning => {
                let _ = write!(out, "Returning to {from} · {to} route");
            }
        }
        if v.purpose == VoyagePurpose::Supply {
            let _ = write!(out, " · {} food aboard", v.cargo_food);
        }
        out.push('\n');
    }

    if local.is_none() && ship.is_none() {
        return;
    }
    // The log is bounded. Show one observed outcome, never a lifetime total.
    // A return alone is not a delivery. Siege arrivals carry damage, not food.
    let latest = civ.maritime_events().rev().find(|e| {
        let related = match ship {
            Some(v) => {
                (e.origin, e.destination) == (v.origin, v.destination)
                    || (e.destination, e.origin) == (v.origin, v.destination)
            }
            None => Some(e.origin) == local || Some(e.destination) == local,
        };
        related
            && matches!(
                e.kind,
                MaritimeKind::Delivered
                    | MaritimeKind::Arrived
                    | MaritimeKind::Lost
                    | MaritimeKind::Reclaimed
            )
    });
    if let Some(e) = latest {
        let from = name(world, e.origin);
        let to = name(world, e.destination);
        let detail = match e.kind {
            MaritimeKind::Delivered => format!("{from} delivered {} food to {to}", e.cargo_food),
            MaritimeKind::Reclaimed => format!("{from} recovered {} food", e.cargo_food),
            MaritimeKind::Arrived => format!("{} from {from} landed at {to}", purpose(e.purpose)),
            MaritimeKind::Lost => format!(
                "{} crew #{}, from {from}, lost at {to}",
                purpose(e.purpose),
                e.passenger
            ),
            _ => return,
        };
        let _ = writeln!(out, "Tick {} · {detail}", e.tick);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        forge, inspection, inspection_subject, InspectionSubject, Journal, INSPECTION_CAPACITY,
    };
    use aetherbox::civilizations::{VoyagePhase, VoyagePurpose};

    #[test]
    fn island_supply_distinguishes_cargo_from_prior_delivery() {
        // Ordinary populated Shattered Seas. No orders after the atlas opens.
        let (mut w, mut j) = forge::prepare(13_762_283_057_876_645_407, 0x270a, 64).unwrap();
        let home = w.town_name(3).unwrap();
        let away = w.town_name(1).unwrap();
        for tick in [57, 66, 76] {
            while w.tick() < tick {
                j.advance(&mut w).unwrap();
            }
            let state = w.canonical_bytes().unwrap();
            let bytes = j.encode();
            let report = inspection(&w, 32, 5).unwrap();
            let destination = inspection(&w, 26, 3).unwrap();
            assert!(report.contains(&format!("Harbor · {home} #3")));
            assert!(destination.contains(&format!("Harbor · {away} #1")));
            let delivery = format!("Tick 66 · {home} delivered 12 food to {away}");
            for note in [&report, &destination] {
                assert!(note.len() <= INSPECTION_CAPACITY);
                assert_eq!(note.contains(&delivery), tick >= 66, "{note}");
                assert_eq!(note.contains("Supply ship · Crew #12"), tick < 76, "{note}");
            }
            if tick < 76 {
                let v = w
                    .civilizations()
                    .voyages()
                    .iter()
                    .find(|v| v.passenger == 12)
                    .unwrap();
                assert_eq!(v.purpose, VoyagePurpose::Supply);
                let (x, y) = v.position;
                let detail =
                    inspection_subject(&w, x, y, Some(InspectionSubject::Worker(12))).unwrap();
                assert!(detail.contains(&format!("Supply ship · Crew #12 · At {x}, {y}")));
                if tick == 57 {
                    assert_eq!(v.phase, VoyagePhase::Outbound);
                    assert!(detail.contains(&format!("{home} → {away} · 12 food aboard")));
                    assert!(!detail.contains("delivered 12 food"));
                } else {
                    assert_eq!(v.phase, VoyagePhase::Returning);
                    assert!(detail.contains(&format!("Returning to {home}")));
                    assert!(detail.contains("0 food aboard"));
                }
            }
            assert!(state == w.canonical_bytes().unwrap());
            assert_eq!(bytes, j.encode());
            if tick == 76 {
                let (_, copy) = Journal::reopen(&bytes).unwrap();
                assert_eq!(inspection(&copy, 32, 5).unwrap(), report);
            }
        }
    }
}
