// SPDX-License-Identifier: Apache-2.0
use super::World;
use aetherbox::civilizations::Relation;
use std::collections::BTreeSet;

pub(super) fn summary(world: &World) -> String {
    let civ = world.civilizations();
    let live: Vec<_> = civ.towns().iter().filter(|t| t.residents > 0).collect();
    let capitals: BTreeSet<_> = live.iter().map(|t| world.capital_of(t.id)).collect();
    let (births, losses, _, trades, declarations) = world.civic_totals();
    let contacts = civ.known_pairs();
    let mut wars = 0;
    for (i, a) in live.iter().enumerate() {
        for b in &live[i + 1..] {
            wars += usize::from(civ.relation(a.id, b.id) == Some(Relation::War));
        }
    }
    let food: u64 = live.iter().map(|t| u64::from(t.food)).sum();
    let sites = civ.buildings().iter().filter(|b| b.stage.is_some()).count();
    let homes = if world.is_frontier() {
        civ.buildings().len() - sites
    } else {
        live.iter().map(|t| t.houses as usize).sum()
    };
    format!("tick={} people={} homes={} sites={} towns={} realms={} food={} fields={} roads={} caravans={} ships={} wars={} births={} losses={} contacts={} trades={} declarations={} armies={} orders={} returns={}",
            world.tick(),civ.workers().iter().filter(|w|w.hp>0).count(),homes,sites,live.len(),capitals.len(),
            food,civ.fields().len(),civ.lanes().len(),civ.caravans().len(),civ.voyages().len(),wars,
            births,losses,contacts,trades,declarations,civ.campaigns().len(),civ.campaign_counts().0,civ.campaign_counts().1)
}

#[cfg(test)]
mod tests {
    use super::super::{ab_android_create_sized, ab_android_destroy, own, Journal};
    use super::*;
    use std::{fs, io::Write, path::PathBuf, time::Instant};

    // Android game code, no renderer and no wall-clock pacing. Keep failed
    // starts in the table. Only the ordinary world picker issues commands.
    #[test]
    #[ignore = "set AETHERBOX_CENSUS to a fresh directory on a build volume"]
    fn ordinary_worlds() {
        let dir = PathBuf::from(std::env::var_os("AETHERBOX_CENSUS").unwrap());
        fs::create_dir(&dir).unwrap();
        let limit = std::env::var("AETHERBOX_OBSERVE_TICKS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(384u64);
        let worlds = [
            (9181, 9),
            (7433, 0),
            (241, 1),
            (4507, 3),
            (1729, 9),
            (13, 2),
            (97, 0),
            (2027, 4),
            (713, 1),
            (31415, 9),
            (31, 3),
            (6103, 0),
            (4837, 9),
            (11813, 9),
        ];
        let mut report = fs::File::create_new(dir.join("census.txt")).unwrap();
        for &(seed, preset) in &worlds {
            let p = ab_android_create_sized(seed, 0x700 | preset, false, 64);
            if p.is_null() {
                writeln!(report, "seed={seed} terrain={preset} rejected").unwrap();
                continue;
            }
            // SAFETY: created on this thread, single exclusive reader.
            let host = unsafe { own(p).unwrap() };
            let mut first = [0u64; 6];
            let mut peak = [0usize; 3];
            let initial = host.world.civilizations().towns().len();
            let mut micros = Vec::new();
            let mut probe = 0;
            let mut states = BTreeSet::new();
            let mut high = [0usize; 4];
            let mut transport = [0usize; 3];
            let mut diversion = None;
            let initial_people = host.world.civilizations().workers().len();
            let mut restored_next = None;
            for tick in 0..=limit {
                if tick != 0 {
                    let clock = Instant::now();
                    host.journal.advance(&mut host.world).unwrap();
                    micros.push(clock.elapsed().as_micros());
                }
                let w = &host.world;
                let c = w.civilizations();
                let (born, lost, _, _, _) = w.civic_totals();
                assert_eq!(
                    initial_people + born,
                    c.workers().len() + lost,
                    "population balance seed {seed} tick {tick}"
                );
                for (v, n) in transport.iter_mut().zip([
                    c.expeditions().count(),
                    w.footbridges().map_or(0, |f| f.bridges().len()),
                    c.towns()
                        .iter()
                        .filter(|t| w.protector_of(t.id).is_some())
                        .count(),
                ]) {
                    *v = (*v).max(n);
                }
                // Copy the first active outbound route across a real bridge
                // or a river bank. Change terrain in the fork only.
                if diversion.is_none() && tick + 64 <= limit {
                    let crossing =
                        c.caravans()
                            .iter()
                            .filter(|cart| !cart.returning)
                            .find_map(|cart| {
                                cart.route()
                                    .iter()
                                    .copied()
                                    .skip(cart.cursor() + 1)
                                    .take_while(|&p| Some(&p) != cart.route().last())
                                    .find_map(|(x, y)| {
                                        let span = w.footbridges().is_some_and(|f| {
                                            f.bridges()
                                                .iter()
                                                .any(|b| b.spec.wet == (x, y) && w.bridge_live(*b))
                                        });
                                        let bank = [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)]
                                            .into_iter()
                                            .any(|(dx, dy)| {
                                                let (Some(i), Some(j)) = (
                                                    x.checked_add_signed(dx),
                                                    y.checked_add_signed(dy),
                                                ) else {
                                                    return false;
                                                };
                                                w.cell(i, j).is_some_and(|v| v.water_mu > 32)
                                            });
                                        (span || bank).then_some((cart.id, x, y, span))
                                    })
                            });
                    if let Some((id, x, y, span)) = crossing {
                        let saved = host.journal.encode();
                        let (mut branch, mut copy) = Journal::reopen(&saved).unwrap();
                        assert_eq!(
                            copy.canonical_bytes().unwrap(),
                            w.canonical_bytes().unwrap()
                        );
                        fs::write(dir.join(format!("{seed}-control-{tick}.abj")), &saved).unwrap();
                        use aetherbox::{journal::Command, Tool};
                        for tool in [Tool::Lower, Tool::Lower, Tool::Rain] {
                            branch
                                .commit(&mut copy, Command::Terrain { x, y, tool })
                                .unwrap();
                        }
                        fs::write(
                            dir.join(format!("{seed}-diversion-{tick}.abj")),
                            branch.encode(),
                        )
                        .unwrap();
                        writeln!(
                            report,
                            "river seed={seed} tick={tick} cart={id} road=({x},{y}) bridge={span}"
                        )
                        .unwrap();
                        diversion = Some((tick, id, branch, copy));
                    }
                }
                if let Some((at, id, branch, copy)) = &mut diversion {
                    let age = tick - *at;
                    if (1..=64).contains(&age) {
                        branch.advance(copy).unwrap();
                        if [1, 4, 12, 32, 64].contains(&age) {
                            for (case, world) in [("control", w), ("diverted", &*copy)] {
                                let route = world
                                    .civilizations()
                                    .caravans()
                                    .iter()
                                    .find(|cart| cart.id == *id)
                                    .map(|cart| (cart.position, cart.returning, cart.cargo));
                                writeln!(
                                    report,
                                    "river seed={seed} after={age} {case} cart={route:?} {}",
                                    summary(world)
                                )
                                .unwrap();
                            }
                        }
                    }
                }
                if let Some(expected) = restored_next.take() {
                    assert_eq!(
                        w.canonical_bytes().unwrap(),
                        expected,
                        "diverged after reopening seed {seed} tick {tick}"
                    );
                }
                let (_, _, _, _, wars) = w.civic_totals();
                let contacts = c.known_pairs();
                let strikes = c
                    .events()
                    .any(|e| e.kind == aetherbox::civilizations::EventKind::Strike);
                let counts = [
                    c.towns().iter().filter(|t| t.residents > 0).count(),
                    c.workers().len(),
                    c.voyages().len(),
                ];
                for (a, b) in peak.iter_mut().zip(counts) {
                    *a = (*a).max(b);
                }
                let at_once = [
                    c.towns()
                        .iter()
                        .map(|t| c.house_count(t.id))
                        .max()
                        .unwrap_or(0),
                    c.towns()
                        .iter()
                        .map(|t| c.population(t.id))
                        .max()
                        .unwrap_or(0),
                    c.caravans().len(),
                    c.campaigns().iter().map(|a| a.roster.len()).sum(),
                ];
                for (a, b) in high.iter_mut().zip(at_once) {
                    *a = (*a).max(b);
                }
                assert_eq!(
                    c.workers().len(),
                    c.towns().iter().map(|t| c.population(t.id)).sum::<usize>()
                );
                let mut recruited = BTreeSet::new();
                for army in c.campaigns() {
                    for &id in &army.roster {
                        assert!(recruited.insert(id) && !c.is_hauling(id));
                    }
                }
                let house = c.towns().iter().any(|t| t.houses > 1);
                for (a, b) in first.iter_mut().zip([
                    house,
                    c.towns().len() > initial,
                    contacts > 0,
                    wars > 0 || c.campaign_counts().0 > 0,
                    strikes,
                    w.migration_status().is_some(),
                ]) {
                    if b && *a == 0 && tick != 0 {
                        *a = tick;
                    }
                }
                if tick % 64 == 0
                    || tick == limit
                    || c.campaigns()
                        .iter()
                        .any(|a| a.ordered == tick || a.first_contact == Some(tick))
                {
                    writeln!(report, "seed={seed} terrain={preset} {}", summary(w)).unwrap();
                }
                if seed == 9181 {
                    for a in c.campaigns() {
                        let positions: Vec<_> = c
                            .workers()
                            .iter()
                            .filter(|v| a.roster.contains(&v.id))
                            .map(|v| (v.id, v.x, v.y, v.hp))
                            .collect();
                        writeln!(report,"column tick={tick} {}->{} ruler={} cause={:?} {:?} food={} citizens={positions:?} strike={:?}",a.origin,a.target,a.ruler,a.cause,a.phase,a.food,a.first_contact).unwrap();
                    }
                }
                if seed == 9181 && tick == 0 {
                    fs::write(dir.join("baseline.abj"), host.journal.encode()).unwrap();
                }
                let mut points = Vec::new();
                if seed == 9181 {
                    if w.migration_status().is_some() {
                        points.push("migration");
                    }
                    if c.expeditions().count() > 1 {
                        points.push("expeditions");
                    }
                    if c.buildings().iter().any(|b| b.stage.is_some()) {
                        points.push("building");
                    }
                    if !c.caravans().is_empty() {
                        points.push("caravan");
                    }
                    if c.towns().iter().any(|t| w.protector_of(t.id).is_some()) {
                        points.push("occupation");
                    }
                    if strikes {
                        points.push("battle");
                    }
                    for army in c.campaigns() {
                        use aetherbox::civilizations::CampaignPhase::*;
                        points.push(match army.phase {
                            Muster => "muster",
                            March => "march",
                            Hold => "hold",
                            Return => "return",
                        });
                    }
                    if c.campaign_counts().1 > 0 {
                        points.push("disband");
                    }
                }
                if !c.voyages().is_empty() {
                    points.push("voyage");
                }
                if c.towns().iter().any(|t| w.protector_of(t.id).is_some()) {
                    points.push("occupation");
                }
                if let Some(label) = points.into_iter().find(|p| !states.contains(p)) {
                    states.insert(label);
                    probe = tick;
                    let saved = host.journal.encode();
                    fs::write(dir.join(format!("{seed}-{label}-{tick}.abj")), &saved).unwrap();
                    let (mut restored, mut copy) = Journal::reopen(&saved).unwrap();
                    assert_eq!(restored.encode(), saved);
                    assert_eq!(
                        copy.canonical_bytes().unwrap(),
                        w.canonical_bytes().unwrap()
                    );
                    restored.advance(&mut copy).unwrap();
                    restored_next = Some(copy.canonical_bytes().unwrap());
                }
            }
            micros.sort_unstable();
            let c = host.world.civilizations();
            writeln!(
                report,
                "seed={seed} peak_expeditions_bridges_occupations={transport:?}"
            )
            .unwrap();
            writeln!(report,"seed={seed} historical_towns={} abandoned={} peak_houses_residents_merchants_mobilized={high:?} checks={states:?}",
                c.towns().len(),c.towns().iter().filter(|t|t.residents==0).count()).unwrap();
            writeln!(report,"seed={seed} first_home_colony_contact_war_strike_migration={first:?} peaks_town_people_ships={peak:?} host_step_us_p50_p95_p99={:?} replay_at={probe}",
                [50,95,99].map(|q|micros[(micros.len()-1)*q/100])).unwrap();
            unsafe {
                ab_android_destroy(p);
            }
        }
    }

    #[test]
    fn councils_obey_the_founding_law_through_save_and_resume() {
        assert!(ab_android_create_sized(9181, 0xb09, false, 64).is_null());
        for peaceful in [false, true] {
            let p = ab_android_create_sized(9181, if peaceful { 0xf09 } else { 0x709 }, false, 64);
            assert!(!p.is_null());
            // SAFETY: this test thread is the sole owner of the fresh host.
            let host = unsafe { own(p).unwrap() };
            assert_eq!(host.world.civilizations().workers().len(), 20);
            let (mut saved, mut copy) = Journal::reopen(&host.journal.encode()).unwrap();
            assert_eq!(copy.civilizations().peaceful(), peaceful);
            for _ in 0..192 {
                saved.advance(&mut copy).unwrap();
                host.journal.advance(&mut host.world).unwrap();
                if peaceful {
                    assert_eq!(copy.civilizations().campaign_counts(), (0, 0));
                    assert_eq!(copy.civic_totals().4, 0);
                }
            }
            assert!(copy.civilizations().known_pairs() > 0);
            assert_eq!(
                copy.canonical_bytes().unwrap(),
                host.world.canonical_bytes().unwrap()
            );
            eprintln!("peaceful={peaceful} {}", summary(&copy));
            unsafe {
                ab_android_destroy(p);
            }
        }
    }
}
