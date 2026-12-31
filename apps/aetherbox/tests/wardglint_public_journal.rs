// Independently replayable discovery through public commands only.
use aetherbox::{
    civilizations::{Culture, Relation},
    journal::{Command, Journal, Receipt},
    wardglint::{Outcome, Request},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;
use std::collections::BTreeMap;
// Seed 7 was the second of five candidates in the bounded discovery harness.
// Player-assisted timber/quarry and sand scarcity are deliberate inputs.
// Diplomacy, work, and the combat outcome are all actual app authority.
#[test]
fn paid_fort_native_hit_round_trips_through_public_journal() {
    for seed in [7] {
        let mut w = World::new(seed, Preset::BoxWorld, 32).unwrap();
        let mut j = Journal::new(seed, Preset::BoxWorld, 32).unwrap();
        let (x, y) = (8..20)
            .flat_map(|y| (8..18).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (x..=x + 6).all(|x| {
                    w.cell(x, y).is_some_and(|c| {
                        c.material.is_solid()
                            && c.water_mu == 0
                            && c.lava_mu == 0
                            && c.ice_mu == 0
                            && !c.burning
                            && c.temp_d10 < 420
                    })
                })
            })
            .unwrap();
        j.commit(
            &mut w,
            Command::Found {
                x,
                y,
                culture: Culture::Stonekin,
            },
        )
        .unwrap();
        j.commit(
            &mut w,
            Command::Found {
                x: x + 6,
                y,
                culture: Culture::Emberborn,
            },
        )
        .unwrap();
        let mut fort = None;
        let mut native_war = None;
        for tick in 0..=64 {
            if fort.is_none() && j.commit(&mut w, Command::Fortify(1)).is_ok() {
                fort = Some(tick);
            }
            let mut fields = BTreeMap::new();
            let owners = w.civilizations();
            for worker in owners.workers() {
                let t = owners.towns()[(worker.town - 1) as usize];
                if worker.town == 1 {
                    let m = if t.food >= u16::from(t.residents) * 6 + 8
                        && t.stone < 170
                        && tick % 6 != 0
                        && w.cell(worker.x, worker.y).unwrap().durability >= 20
                    {
                        EntropyMaterial::Stone
                    } else {
                        EntropyMaterial::Timber
                    };
                    fields.entry((worker.x, worker.y)).or_insert(m);
                } else {
                    fields
                        .entry((worker.x, worker.y))
                        .or_insert(EntropyMaterial::Sand);
                }
            }
            for ((x, y), material) in fields {
                let c = w.cell(x, y).unwrap();
                if c.material != material
                    || (material == EntropyMaterial::Timber && c.vegetation_mu < 25)
                {
                    j.commit(
                        &mut w,
                        Command::Terrain {
                            x,
                            y,
                            tool: Tool::Paint(material),
                        },
                    )
                    .unwrap();
                }
            }
            j.advance(&mut w).unwrap();
            if w.civilizations().relation(1, 2) == Some(Relation::War) {
                native_war.get_or_insert(w.tick());
                let mut good = vec![];
                let workers = w.civilizations().workers();
                for a in workers.iter().filter(|a| a.town == 1) {
                    for b in workers.iter().filter(|b| b.town == 2) {
                        let distance =
                            |p: (u16, u16), q: (u16, u16)| p.0.abs_diff(q.0) + p.1.abs_diff(q.1);
                        if distance((a.x, a.y), (x, y)) <= 1 && distance((b.x, b.y), (x, y)) <= 4 {
                            good.push((a.id, b.id, b.hp));
                        }
                    }
                }
                for (a, b, hp) in good {
                    let wood = w.civilizations().towns()[0].wood;
                    let previous = j.encode();
                    let (_, mut warm_copy) = Journal::reopen(&previous).unwrap();
                    let request = Request {
                        town: 1,
                        defender: a,
                        hostile: b,
                    };
                    if let Ok(Receipt::Wardglint(r)) = j.commit(&mut w, Command::Wardglint(request))
                    {
                        assert!(
                            matches!(r.outcome,Outcome::Hit{victim,amount} if victim==b && amount==hp.min(8))
                        );
                        assert_eq!(w.civilizations().towns()[0].wood, wood - 1);
                        assert_eq!(
                            w.civilizations()
                                .workers()
                                .iter()
                                .find(|v| v.id == b)
                                .map_or(0, |v| v.hp),
                            hp.saturating_sub(8)
                        );
                        assert_eq!(r, warm_copy.cast_wardglint(request).unwrap());
                        let bytes = j.encode();
                        let (mut cold_log, mut cold) = Journal::reopen(&bytes).unwrap();
                        assert_eq!(&previous[..4], b"ABJ1");
                        assert_eq!(&bytes[..4], b"ABJ3");
                        assert_eq!(
                            &previous[28..previous.len() - 4],
                            &bytes[28..previous.len() - 4]
                        );
                        assert_eq!(
                            (fort, native_war, w.tick(), a, b, hp, wood),
                            (Some(64), Some(64), 65, 8, 4, 88, 3)
                        );
                        assert_eq!(cold_log.encode(), bytes);
                        assert_eq!(
                            cold.canonical_bytes().unwrap(),
                            w.canonical_bytes().unwrap()
                        );
                        cold_log.advance(&mut cold).unwrap();
                        j.advance(&mut w).unwrap();
                        assert_eq!(
                            cold.canonical_bytes().unwrap(),
                            w.canonical_bytes().unwrap()
                        );
                        println!("seed={seed} fort={fort:?} war={native_war:?} pulse_tick={} emitted request {a}/{b} hp={hp} wood={wood} receipt={r:?}",w.tick()-1);
                        return;
                    }
                }
            }
        }
        println!("seed={seed} fort={fort:?} war={native_war:?}");
    }
    panic!("bounded search found no valid public scenario")
}
