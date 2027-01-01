//! Local, bounded AETHERB0X application benchmark and presentation budget probe.
//! Run: cargo run --locked --release --example stress_world_aegis
//! Time samples are CPU-side wall clock on this host, not Android/GPU/FPS.
use aetherbox::{
    journal::{Command, Journal, Receipt},
    population::{ActorView, Lod, MAX_ADVANCED_PER_TICK, MAX_PROBES_PER_TICK},
    powers::Direction,
    presentation::WorldUi,
    skyfronts::{FrontKind, FrontSpec},
    studio::StudioAtlas,
    view::{Camera, MAX_FRAME_QUADS},
    Preset, Ruleset, World,
};
use eidolith::{
    aegis_governor::{AegisProfile, AegisReasonCode, HostTelemetryInput},
    velocity::ThermalState,
};
use std::time::Instant;

const SEED: u64 = 4507;
const SIDE: u16 = 128;
const ACTORS: u16 = 10_000;
const TICKS: usize = 24;
const PANE: [u16; 2] = [640, 520];
const SCHEDULE: [Lod; 5] = [
    Lod::Detail,
    Lod::Local,
    Lod::Broad,
    Lod::Dormant,
    Lod::Detail,
];

fn micros(start: Instant) -> u64 {
    start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64
}

fn summarize(name: &str, samples: &mut [u64]) {
    samples.sort_unstable();
    let rank = |percent: usize| samples[(samples.len() * percent + 99) / 100 - 1];
    println!(
        "{name}: n={} p50_us={} p95_us={} p99_us={} max_us={}",
        samples.len(),
        rank(50),
        rank(95),
        rank(99),
        samples.last().unwrap()
    );
}

fn rows(world: &World) -> Vec<ActorView> {
    let population = world.population().unwrap();
    assert_eq!(population.assigned_rows(), usize::from(ACTORS));
    (1..=u32::from(ACTORS))
        .map(|id| {
            let actor = population.actor(id).expect("individual indexed row");
            assert_eq!(actor.id, id);
            actor
        })
        .collect()
}

fn cold_match(world: &World, journal: &Journal, cold: &World, other: &Journal) {
    assert_eq!(
        world.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    assert_eq!(journal.encode(), other.encode());
    assert_eq!(world.population_report(), cold.population_report());
    assert_eq!(rows(world), rows(cold));
}

fn app_presentation_emergency_probe(bytes: &[u8], studio: &StudioAtlas, cam: Camera) {
    let (mut journal, mut normal) = Journal::reopen(bytes).unwrap();
    // A dry map at the end of the roster run may have no optional layer
    // visible. Add one real accepted rain front inside this fixed camera,
    // then cold-open the exact checkpoint into both presentation conditions.
    let receipt = journal
        .commit(
            &mut normal,
            Command::Skyfront(FrontSpec {
                x: SIDE / 2,
                y: SIDE / 2,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 2,
                steps: 6,
            }),
        )
        .unwrap();
    let Receipt::Skyfront(front_id) = receipt else {
        panic!("expected a real rain front");
    };
    assert_eq!(normal.skyfronts().unwrap().fronts().len(), 1);
    let proof_journal = journal.encode();
    let (_, mut normal) = Journal::reopen(&proof_journal).unwrap();
    let (_, mut emergency) = Journal::reopen(&proof_journal).unwrap();
    let unchanged = normal.canonical_bytes().unwrap();
    assert_eq!(emergency.canonical_bytes().unwrap(), unchanged);
    let host = |high| HostTelemetryInput {
        timestamp_us: 0,
        // Explicitly synthetic tests of app governor policy, not device data.
        memory_pressure_permille: Some(if high { 990 } else { 0 }),
        thermal: Some(ThermalState::Nominal),
        display_size: Some((u32::from(PANE[0]), u32::from(PANE[1]))),
        ..Default::default()
    };
    let low = normal.presentation_budget(0, Some(host(false)));
    let high = emergency.presentation_budget(0, Some(host(true)));
    assert_eq!(low.profile, AegisProfile::Balanced);
    assert_eq!(high.profile, AegisProfile::Balanced);
    assert_eq!(low.pressure_level, 0);
    assert_eq!(high.pressure_level, 5);
    assert_eq!(high.reason, AegisReasonCode::EmergencyHostClamp);
    // The actual WorldUi reconsults each world's live governor. The documented
    // 60-frame recovery hysteresis keeps the injected clamp in its next frame.
    let full = WorldUi::default().frame_budgeted(&mut normal, studio, cam, PANE);
    let reduced = WorldUi::default().frame_budgeted(&mut emergency, studio, cam, PANE);
    assert!(full.len() <= MAX_FRAME_QUADS && reduced.len() <= MAX_FRAME_QUADS);
    assert!(!reduced.is_empty());
    let mut shadow = Vec::new();
    assert_eq!(
        aetherbox::atmosphere::append(
            normal.skyfronts().unwrap(),
            SIDE,
            cam,
            PANE,
            1.0,
            &mut shadow
        ),
        5
    );
    // Match the authoritative rain shadow's native geometry and alpha.
    // Its RGB is light/age-adjusted later by the normal scene adapter.
    let fingerprint =
        |q: &eidolith::lumen_aion::LumenQuadInstance| [q.x0, q.y0, q.x1, q.y1, q.ta, q.ba];
    let present = |q: &eidolith::lumen_aion::LumenQuadInstance, frame: &[_]| {
        frame
            .iter()
            .any(|x: &eidolith::lumen_aion::LumenQuadInstance| {
                x.flags == q.flags && fingerprint(x) == fingerprint(q)
            })
    };
    assert!(shadow.iter().all(|q| present(q, &full)));
    assert!(!shadow.iter().any(|q| present(q, &reduced)));
    // Aggregate count is descriptive only: alternative scene layers may
    // contribute an equal count without reproducing these exact shadow rows.
    assert_eq!(normal.canonical_bytes().unwrap(), unchanged);
    assert_eq!(emergency.canonical_bytes().unwrap(), unchanged);
    println!(
        "AEGIS app presentation probe: profile={:?} synthetic_memory_permille=[0,990] pressures=[{},{}] reason={:?} cpu_quads=[{},{}] profile_frame_budget_us={} assumed_refresh_hz={} journal_rain_front_id={} shadow_rows=[5,0] canonical_unchanged=true",
        high.profile, low.pressure_level, high.pressure_level, high.reason,
        full.len(), reduced.len(), low.frame_budget_us, low.display_hz, front_id
    );
}

fn main() {
    let mut w = World::new_with_ruleset(SEED, Preset::BoxWorld, SIDE, Ruleset::V020).unwrap();
    let mut j = Journal::new_with_ruleset(SEED, Preset::BoxWorld, SIDE, Ruleset::V020).unwrap();
    assert_eq!(
        j.commit(&mut w, Command::Populate { requested: ACTORS })
            .unwrap(),
        Receipt::Populated(ACTORS)
    );
    assert_eq!(w.population().unwrap().len(), usize::from(ACTORS));
    assert!(rows(&w).into_iter().all(|a| a.health > 0));
    let pos = |x, y| w.population().unwrap().region_actors(x, y).unwrap().count();
    let (rx, ry) = (0u8..8)
        .flat_map(|y| (0u8..8).map(move |x| (x, y)))
        .max_by_key(|&(x, y)| pos(x, y))
        .unwrap();
    let chosen_count = pos(rx, ry);
    assert!(chosen_count > 0);
    let studio = StudioAtlas::bake(SEED).unwrap();
    let mut cam = Camera::fit(SIDE, PANE);
    // Fixed pixels and current production camera path, no screen/device claims.
    cam.zoom_at(SIDE, PANE, [320., 260.], 3.0);
    let mut ui = WorldUi::default();
    let mut aggregate = Vec::with_capacity(TICKS * SCHEDULE.len());
    let mut frame_times = Vec::new();
    let mut resumed: Option<(Journal, World)> = None;
    let (mut moves, mut deaths, mut peak_quads) = (0, 0, 0);
    let (mut peak_advanced, mut peak_probes) = (0, 0);
    let mut reopen_us = None;
    println!(
        "seed={SEED} side={SIDE} initially_alive={ACTORS} ruleset=V020 manual_lod_region=[{rx},{ry}] region_initial_live={chosen_count} ticks_per_lod={TICKS} camera_pane={PANE:?} host_cpu_only=true release_compiler={}",
        !cfg!(debug_assertions)
    );
    for lod in SCHEDULE {
        let cmd = Command::PopulationLod { rx, ry, lod };
        let before = rows(&w);
        assert_eq!(j.commit(&mut w, cmd).unwrap(), Receipt::LodSet);
        assert_eq!(
            rows(&w),
            before,
            "LOD must not replace or reorder individual rows"
        );
        if let Some((other, cold)) = &mut resumed {
            assert_eq!(other.commit(cold, cmd).unwrap(), Receipt::LodSet);
        }
        let mut elapsed = Vec::with_capacity(TICKS);
        let (mut lm, mut ld, mut la, mut lp) = (0, 0, 0, 0);
        for step in 0..TICKS {
            let start = Instant::now();
            j.advance(&mut w).unwrap();
            let took = micros(start);
            elapsed.push(took);
            aggregate.push(took);
            let r = w.population_report();
            assert!(r.moved <= r.advanced && r.advanced <= r.probed);
            assert!(r.advanced <= MAX_ADVANCED_PER_TICK && r.probed <= MAX_PROBES_PER_TICK);
            peak_advanced = peak_advanced.max(r.advanced);
            peak_probes = peak_probes.max(r.probed);
            lm += r.moved;
            ld += r.died;
            la += r.advanced;
            lp += r.probed;
            deaths += r.died;
            assert_eq!(w.population().unwrap().len() + deaths, usize::from(ACTORS));
            if let Some((other, cold)) = &mut resumed {
                other.advance(cold).unwrap();
                assert_eq!(r, cold.population_report());
            }
            if (step + 1) % 6 == 0 {
                let frame_start = Instant::now();
                let frame = ui.frame_budgeted(&mut w, &studio, cam, PANE);
                frame_times.push(micros(frame_start));
                assert!(!frame.is_empty() && frame.len() <= MAX_FRAME_QUADS);
                peak_quads = peak_quads.max(frame.len());
            }
        }
        moves += lm;
        summarize(
            &format!("manual_lod={lod:?} Journal::advance"),
            &mut elapsed,
        );
        println!("manual_lod={lod:?} probes={lp} advances={la} moves={lm} deaths={ld}");
        if let Some((other, cold)) = &resumed {
            cold_match(&w, &j, cold, other);
        } else if lod == Lod::Broad {
            let bytes = j.encode();
            assert_eq!(&bytes[..4], b"ABJ8");
            let start = Instant::now();
            let (other, cold) = Journal::reopen(&bytes).unwrap();
            reopen_us = Some(micros(start));
            cold_match(&w, &j, &cold, &other);
            resumed = Some((other, cold));
        }
    }
    assert!(moves > 0);
    summarize("all Journal::advance phases", &mut aggregate);
    summarize("WorldUi::frame_budgeted CPU preparation", &mut frame_times);
    println!(
        "moves={moves} deaths={deaths} alive={} peak_advanced_per_tick={peak_advanced}/{MAX_ADVANCED_PER_TICK} peak_probes_per_tick={peak_probes}/{MAX_PROBES_PER_TICK} peak_cpu_quads={peak_quads}/{MAX_FRAME_QUADS} abj8_reopen_us={} cold_next_ticks={} identity_and_authority_exact=true",
        w.population().unwrap().len(), reopen_us.unwrap(), 2 * TICKS
    );
    app_presentation_emergency_probe(&j.encode(), &studio, cam);
    println!("Population LOD is journal/manual; AEGIS affects presentation only. No GPU submit, WSI present, panel timing, or FPS measured.");
}
