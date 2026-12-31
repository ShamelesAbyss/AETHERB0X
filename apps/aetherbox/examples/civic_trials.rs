//! Controlled public-API experiments, not balance, naval combat or renderer proof.
//! Usage: cargo run --release --example civic_trials -- NEW_OUTPUT_DIRECTORY
use aetherbox::{
    calamities::{CalamityKind, ReceiptKind},
    civilizations::{
        Accord, AccordEventKind, Culture, Decree, EventKind, MaritimeKind, Relation, Town,
        TRUCE_TICKS, VOYAGE_FOOD, VOYAGE_WOOD,
    },
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::{boss_engine::BossActionState, entropy::EntropyMaterial};
use std::{
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Tile = (u16, u16);
const SIDE: u16 = 48;
const SEEDS: [u64; 5] = [7, 8, 42, 9181, 0x4652_4845_4152_5341];
const WAR_TICKS: u64 = 112;
const GROW_TICKS: u64 = 128;
const SHORE_TICKS: u64 = 24;

fn start(seed: u64) -> Result<(Journal, World)> {
    Ok((
        Journal::new(seed, Preset::Continents, SIDE)?,
        World::new(seed, Preset::Continents, SIDE)?,
    ))
}
fn town(w: &World, id: u32) -> Town {
    *w.civilizations()
        .towns()
        .iter()
        .find(|t| t.id == id)
        .expect("accepted founding")
}
fn solid(w: &World, (x, y): Tile) -> bool {
    w.cell(x, y).is_some_and(|c| {
        c.material.is_solid()
            && c.water_mu <= 32
            && !c.burning
            && c.lava_mu == 0
            && c.temp_d10 <= 420
    })
}
fn ground(w: &World, tile: Tile) -> bool {
    w.cell(tile.0, tile.1)
        .is_some_and(|c| c.material == EntropyMaterial::Soil && c.vegetation_mu >= 18)
}
fn row_sites(w: &World, d: u16, fertile: bool) -> Option<[Tile; 4]> {
    // First matching rectangular cluster in row-major order, not outcome selection.
    (4..SIDE - d - 4)
        .flat_map(|y| (4..SIDE - d - 4).map(move |x| (x, y)))
        .find_map(|(x, y)| {
            let sites = [(x, y), (x + d, y), (x, y + d), (x + d, y + d)];
            sites
                .into_iter()
                .all(|t| solid(w, t) && (!fertile || ground(w, t)))
                .then_some(sites)
        })
}
fn found(j: &mut Journal, w: &mut World, (x, y): Tile, culture: Culture) -> Result<u32> {
    match j.commit(w, Command::Found { x, y, culture })? {
        Receipt::Found(id) => Ok(id),
        _ => Err("invalid founding receipt".into()),
    }
}
fn tool(j: &mut Journal, w: &mut World, (x, y): Tile, tool: Tool) -> Result<()> {
    if j.commit(w, Command::Terrain { x, y, tool })? != Receipt::Terrain {
        return Err("invalid terrain receipt".into());
    }
    Ok(())
}
fn verify(out: &Path, label: &str, mut j: Journal, mut w: World) -> Result<()> {
    let bytes = j.encode();
    let state = w.canonical_bytes()?;
    let (mut cj, mut cw) = Journal::reopen(&bytes)?;
    if cj.encode() != bytes || cw.canonical_bytes()? != state {
        return Err(format!("{label}: cold replay drift").into());
    }
    cj.advance(&mut cw)?;
    j.advance(&mut w)?;
    if cj.encode() != j.encode() || cw.canonical_bytes()? != w.canonical_bytes()? {
        return Err(format!("{label}: next tick drift").into());
    }
    fs::write(out.join(format!("{label}.abj")), bytes)?;
    fs::write(out.join(format!("{label}.state")), state)?;
    Ok(())
}
fn paint_drought(j: &mut Journal, w: &mut World, sites: [Tile; 4]) -> Result<()> {
    for (x, y) in sites {
        for oy in y - 3..=y + 3 {
            for ox in x - 3..=x + 3 {
                if x.abs_diff(ox) + y.abs_diff(oy) <= 3 {
                    tool(j, w, (ox, oy), Tool::Paint(EntropyMaterial::Sand))?;
                }
            }
        }
    }
    Ok(())
}
fn war(out: &Path, log: &mut String) -> Result<bool> {
    let mut found_war = false;
    for seed in SEEDS {
        for (spacing, branch) in [(6, "contact"), (17, "distance-control")] {
            let (mut j, mut w) = start(seed)?;
            let Some(sites) = row_sites(&w, spacing, false) else {
                writeln!(log, "war seed={seed} {branch}: no valid starting square")?;
                continue;
            };
            paint_drought(&mut j, &mut w, sites)?;
            for (site, culture) in sites.into_iter().zip([
                Culture::Stonekin,
                Culture::Verdant,
                Culture::Dawnfolk,
                Culture::Emberborn,
            ]) {
                found(&mut j, &mut w, site, culture)?;
            }
            let mut averted = None;
            let mut war_events = 0;
            let mut strikes = 0;
            let mut first = None;
            for _ in 0..WAR_TICKS {
                j.advance(&mut w)?;
                let (we, se, current) = {
                    let mut we = 0;
                    let mut se = 0;
                    let mut current = None;
                    for e in w.civilizations().events().filter(|e| e.tick == w.tick()) {
                        if e.kind == EventKind::War {
                            we += 1;
                            current = Some(*e);
                        }
                        if e.kind == EventKind::Strike {
                            se += 1;
                        }
                    }
                    (we, se, current)
                };
                war_events += we;
                strikes += se;
                if let Some(e) = current {
                    first.get_or_insert((e.tick, e.town, e.other));
                }
                // Preserve one untreated observation window. Thereafter try a
                // player decree on the still-living first natural belligerents.
                if let Some((tick, a, b)) = first {
                    if averted.is_none()
                        && w.tick() == tick + 8
                        && town(&w, a).residents > 0
                        && town(&w, b).residents > 0
                        && w.civilizations().relation(a, b) == Some(Relation::War)
                    {
                        let before = (town(&w, a), town(&w, b));
                        j.commit(
                            &mut w,
                            Command::Decree {
                                a,
                                b,
                                kind: Decree::Truce,
                            },
                        )?;
                        let after = (town(&w, a), town(&w, b));
                        let until = w.tick() + TRUCE_TICKS;
                        if before != after
                            || w.civilizations().accord(a, b)
                                != Some(Accord::Truce { until_tick: until })
                            || w.civilizations().relation(a, b) == Some(Relation::War)
                            || !w.civilizations().accord_events().any(|e| {
                                e.kind == AccordEventKind::TruceDecreed && e.value == until
                            })
                        {
                            return Err("invalid truce, cost, or receipt".into());
                        }
                        averted = Some((w.tick(), a, b, until));
                    }
                }
            }
            if branch == "distance-control" && war_events != 0 {
                return Err("distanced negative control unexpectedly produced war".into());
            }
            found_war |= war_events > 0;
            writeln!(log,"war seed={seed} {branch} sites={sites:?} natural_war_events={war_events} strikes={strikes} first_war_tick_and_pair={first:?} player_truce_tick_pair_expiry={averted:?} truce_cost_food_wood_stone=0")?;
            verify(out, &format!("war-{seed}-{branch}"), j, w)?;
        }
    }
    Ok(found_war)
}

fn center_between(a: Town, b: Town) -> Option<Tile> {
    if a.x == b.x && a.y.abs_diff(b.y) >= 4 {
        Some((a.x, (a.y + b.y) / 2))
    } else if a.y == b.y && a.x.abs_diff(b.x) >= 4 {
        Some(((a.x + b.x) / 2, a.y))
    } else {
        None
    }
}

// Transparent player supply intervention: native workers still have to
// harvest every unit. Paint can change a material, not add town stock.
// Tech-demo synthesis only: not the unassisted growth branch.
fn lay_supply(j: &mut Journal, w: &mut World) -> Result<()> {
    let mut terrain = std::collections::BTreeMap::new();
    for worker in w.civilizations().workers() {
        let t = town(w, worker.town);
        let (x, y) = (worker.x, worker.y);
        if !solid(w, (x, y)) {
            continue;
        }
        let quarry = match t.culture {
            Culture::Stonekin | Culture::Emberborn => t.stone < 40 && (w.tick() / 4) % 3 != 1,
            _ => t.stone < 9 && (w.tick() / 4) % 3 == 0,
        };
        let material = if t.food >= u16::from(t.residents) * 6 + 8
            && quarry
            && w.cell(x, y).unwrap().durability >= 20
        {
            EntropyMaterial::Stone
        } else {
            EntropyMaterial::Timber
        };
        terrain.entry((x, y)).or_insert(material);
    }
    for (tile, material) in terrain {
        let cell = w.cell(tile.0, tile.1).unwrap();
        if cell.material != material
            || (material == EntropyMaterial::Timber && cell.vegetation_mu < 25)
        {
            tool(j, w, tile, Tool::Paint(material))?;
        }
    }
    Ok(())
}

fn trade(out: &Path, log: &mut String) -> Result<(bool, bool)> {
    let mut paid = false;
    let mut dual_dense = false;
    for (seed, assisted) in SEEDS.into_iter().flat_map(|s| [(s, false), (s, true)]) {
        let mode = if assisted {
            "managed-terrain"
        } else {
            "natural"
        };
        let (mut j, mut w) = start(seed)?;
        let Some(sites) = row_sites(&w, 6, true) else {
            writeln!(
                log,
                "commerce seed={seed} mode={mode}: no valid fertile square"
            )?;
            continue;
        };
        for (site, culture) in sites.into_iter().zip(Culture::ALL) {
            found(&mut j, &mut w, site, culture)?;
        }
        // This natural track uses no god tool or accord until after measurement.
        let mut native_trades = 0;
        let mut first_blockade = None;
        let mut dense = false;
        let mut peak_dense = 0;
        let mut block_count = 0;
        for _ in 0..GROW_TICKS {
            if assisted {
                lay_supply(&mut j, &mut w)?;
            }
            // A fork immediately before an actual exchange preserves identical
            // native histories. Exchange policy examines terrain on the next tick.
            let previous = (w.tick() % 8 == 7).then(|| j.encode());
            j.advance(&mut w)?;
            let current: Vec<_> = w
                .civilizations()
                .events()
                .filter(|e| e.tick == w.tick() && e.kind == EventKind::Trade)
                .copied()
                .collect();
            native_trades += current.len();
            let growing = w
                .civilizations()
                .towns()
                .iter()
                .filter(|t| t.residents >= 5 && t.houses >= 2)
                .count();
            peak_dense = peak_dense.max(growing);
            if first_blockade.is_none() {
                if let (Some(previous), Some(e)) = (
                    previous,
                    current
                        .iter()
                        .find(|e| center_between(town(&w, e.town), town(&w, e.other)).is_some()),
                ) {
                    let (mut fj, mut fw) = Journal::reopen(&previous)?;
                    if e.value != 4 {
                        return Err("native trade must account for four units".into());
                    }
                    let tile = center_between(town(&fw, e.town), town(&fw, e.other)).unwrap();
                    for _ in 0..4 {
                        tool(&mut fj, &mut fw, tile, Tool::Rain)?;
                    }
                    fj.advance(&mut fw)?;
                    let depth = fw.cell(tile.0, tile.1).expect("bounded tile").water_mu;
                    let trades = fw
                        .civilizations()
                        .events()
                        .filter(|x| {
                            x.tick == fw.tick()
                                && x.kind == EventKind::Trade
                                && [x.town, x.other].contains(&e.town)
                                && [x.town, x.other].contains(&e.other)
                        })
                        .count();
                    if depth <= 32 {
                        return Err("physical blockade did not stay submerged at exchange".into());
                    }
                    let a = town(&fw, e.town);
                    let b = town(&fw, e.other);
                    let pair_preserved =
                        fw.civilizations().relation(a.id, b.id) == Some(Relation::Trade);
                    if trades == 0 && pair_preserved {
                        block_count += 1;
                        paid = true;
                    }
                    let oa = town(&w, e.town);
                    let ob = town(&w, e.other);
                    let stock_delta = [
                        i32::from(oa.wood) - i32::from(a.wood),
                        i32::from(oa.stone) - i32::from(a.stone),
                        i32::from(ob.wood) - i32::from(b.wood),
                        i32::from(ob.stone) - i32::from(b.stone),
                    ];
                    let open_bytes = j.encode();
                    let (open_j, open_world) = Journal::reopen(&open_bytes)?;
                    if open_world.canonical_bytes()? != w.canonical_bytes()? {
                        return Err("open opportunity replay changed state".into());
                    }
                    verify(
                        out,
                        &format!("commerce-{seed}-{mode}-open-fork"),
                        open_j,
                        open_world,
                    )?;
                    first_blockade = Some((
                        fw.tick(),
                        [a.id, b.id],
                        tile,
                        depth,
                        trades,
                        pair_preserved,
                        [a.wood, a.stone, b.wood, b.stone],
                        stock_delta,
                    ));
                    verify(out, &format!("commerce-{seed}-{mode}-flood-fork"), fj, fw)?;
                }
            }
        }
        let residents = w
            .civilizations()
            .towns()
            .iter()
            .map(|t| (t.id, t.residents, t.houses, t.food, t.wood, t.stone))
            .collect::<Vec<_>>();
        if residents.iter().filter(|t| t.1 >= 5 && t.2 >= 2).count() >= 2 {
            dense = true;
            dual_dense = true;
        }
        let live: Vec<_> = w
            .civilizations()
            .towns()
            .iter()
            .filter(|t| t.residents > 0)
            .map(|t| t.id)
            .collect();
        let alliance = if live.len() >= 2 {
            let (a, b) = (live[0], live[1]);
            let before = (town(&w, a), town(&w, b));
            j.commit(
                &mut w,
                Command::Decree {
                    a,
                    b,
                    kind: Decree::Alliance,
                },
            )?;
            if before != (town(&w, a), town(&w, b))
                || w.civilizations().accord(a, b) != Some(Accord::Alliance)
            {
                return Err("invalid alliance or alternate cost".into());
            }
            Some((w.tick(), a, b))
        } else {
            None
        };
        writeln!(log,"commerce seed={seed} mode={mode} sites={sites:?} native_paid_exchanges={native_trades} each_exchange_wood=2 each_exchange_stone=2 flood_outcome_tick_pair_tile_depth_trade_count_relation_stock_and_open_minus_blocked_wood_stone={first_blockade:?} blocked_matching_pair={block_count} peak_dense={peak_dense} final_dual_dense={dense} final_town_id_resident_houses_food_wood_stone={residents:?} player_alliance_tick_pair={alliance:?} alliance_cost_food_wood_stone=0")?;
        verify(out, &format!("commerce-{seed}-{mode}"), j, w)?;
    }
    Ok((paid, dual_dense))
}

fn voyage(out: &Path, log: &mut String) -> Result<bool> {
    let mut witnessed = false;
    for seed in SEEDS {
        let (mut j, mut w) = start(seed)?;
        let sites = (5..SIDE - 5)
            .flat_map(|y| (5..SIDE - 12).map(move |x| (x, y)))
            .find_map(|(x, y)| {
                let row = [(x, y), (x + 6, y)];
                (row.into_iter().all(|p| solid(&w, p) && ground(&w, p))
                    && (x + 1..x + 6).all(|cx| solid(&w, (cx, y))))
                .then_some(row)
            });
        let Some([a, b]) = sites else {
            writeln!(log, "voyage seed={seed}: no shore staging row")?;
            continue;
        };
        let origin = found(&mut j, &mut w, a, Culture::Verdant)?;
        let destination = found(&mut j, &mut w, b, Culture::Verdant)?;
        // Dig a one-tile straight channel into existing land with public
        // powers, never place actors, cargo, or water through internal fields.
        for x in a.0 + 1..b.0 {
            for _ in 0..7 {
                tool(&mut j, &mut w, (x, a.1), Tool::Lower)?;
            }
        }
        let mut paid = None;
        let mut rejected = 0;
        let mut outcome = None;
        let mut before_after = None;
        for _ in 0..SHORE_TICKS {
            if paid.is_none() && town(&w, origin).wood >= VOYAGE_WOOD {
                for x in a.0 + 1..b.0 {
                    if w.cell(x, a.1).unwrap().water_mu < 800 {
                        for _ in 0..3 {
                            tool(&mut j, &mut w, (x, a.1), Tool::Rain)?;
                        }
                    }
                }
                let from = town(&w, origin);
                match j.commit(
                    &mut w,
                    Command::Voyage {
                        origin,
                        destination,
                    },
                ) {
                    Ok(Receipt::Voyage) => {
                        let next = town(&w, origin);
                        if (from.wood - next.wood, from.food - next.food)
                            != (VOYAGE_WOOD, VOYAGE_FOOD)
                        {
                            return Err("incorrect voyage debit".into());
                        }
                        paid = Some(w.tick());
                        before_after = Some([from.wood, from.food, next.wood, next.food]);
                        witnessed = true;
                    }
                    Err(_) => rejected += 1,
                    _ => return Err("unexpected voyage receipt".into()),
                }
            }
            j.advance(&mut w)?;
            if paid.is_some() {
                outcome = w
                    .civilizations()
                    .maritime_events()
                    .rfind(|e| e.origin == origin && e.destination == destination)
                    .map(|e| (e.tick, e.kind, e.passenger));
                if outcome
                    .is_some_and(|e| matches!(e.1, MaritimeKind::Arrived | MaritimeKind::Returned))
                {
                    break;
                }
            }
        }
        writeln!(log,"voyage seed={seed} endpoints={a:?}/{b:?} paid_tick={paid:?} cost_wood={VOYAGE_WOOD} cost_food={VOYAGE_FOOD} origin_wood_food_before_after={before_after:?} rejected_attempts={rejected} last_maritime_receipt={outcome:?}")?;
        verify(out, &format!("voyage-{seed}"), j, w)?;
    }
    Ok(witnessed)
}
fn boss(out: &Path, log: &mut String) -> Result<bool> {
    let mut witnessed = false;
    for seed in SEEDS {
        let (mut j, mut w) = start(seed)?;
        let Some([_, _, a, b]) = row_sites(&w, 6, true) else {
            writeln!(log, "boss seed={seed}: no staging terrain")?;
            continue;
        };
        let home = found(&mut j, &mut w, a, Culture::Dawnfolk)?;
        let mut summoned = None;
        for y in b.1.saturating_sub(2)..=b.1 + 2 {
            for x in b.0.saturating_sub(2)..=b.0 + 2 {
                if let Ok(Receipt::Summoned(id)) = j.commit(
                    &mut w,
                    Command::Summon {
                        kind: CalamityKind::Flintskitter,
                        x,
                        y,
                    },
                ) {
                    summoned = Some((id, x, y));
                    break;
                }
            }
            if summoned.is_some() {
                break;
            }
        }
        let Some((id, x, y)) = summoned else {
            writeln!(log, "boss seed={seed}: no safe summon")?;
            continue;
        };
        let mut telegraph = None;
        let mut opening = None;
        let mut wards = Vec::new();
        for _ in 0..84 {
            j.advance(&mut w)?;
            for receipt in w.calamities().receipts().filter(|r| r.boss == id) {
                match receipt.kind {
                    ReceiptKind::Telegraph { .. } => {
                        telegraph.get_or_insert(receipt.tick);
                    }
                    ReceiptKind::Opening { .. } => {
                        opening.get_or_insert(receipt.tick);
                    }
                    _ => {}
                }
            }
            let encounter = &w.calamities().encounters()[0];
            let action = encounter.boss.action_state;
            if action == BossActionState::Defeated {
                break;
            }
            if opening.is_some() && action == BossActionState::RecoveryOpening {
                let target = encounter
                    .boss
                    .parts
                    .iter()
                    .find(|part| !part.broken)
                    .map(|p| (p.world_x.floor() as u16, p.world_y.floor() as u16));
                if let Some((x, y)) = target {
                    if let Ok(Receipt::Warded(damage)) =
                        j.commit(&mut w, Command::Ward { id, x, y })
                    {
                        if damage > 0 {
                            wards.push((w.tick(), x, y, damage));
                        }
                    }
                }
            }
        }
        let encounter = &w.calamities().encounters()[0];
        let defended = telegraph.zip(opening).is_some_and(|(t, o)| t < o) && !wards.is_empty();
        witnessed |= defended;
        let terrain_contacts = w
            .calamities()
            .receipts()
            .filter(|r| matches!(r.kind, ReceiptKind::TerrainContact { .. }))
            .count();
        writeln!(log,"boss seed={seed} id={id} spawn=({x},{y}) home={} home_residents={} telegraph_tick={telegraph:?} recovery_tick={opening:?} wards_tick_x_y_damage_tenths={wards:?} retained_terrain_contacts={terrain_contacts} phase={} defeated={} timed_recovery_damage_observed={defended}",home,town(&w,home).residents,encounter.boss.current_phase,encounter.boss.action_state==BossActionState::Defeated)?;
        verify(out, &format!("boss-{seed}"), j, w)?;
    }
    Ok(witnessed)
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("usage: civic_trials NEW_OUTPUT_DIRECTORY")?,
    );
    if args.next().is_some() || out.exists() {
        return Err("expected one new output directory".into());
    }
    fs::create_dir_all(&out)?;
    let mut log = String::new();
    writeln!(log,"AETHERB0X civic trials: controlled World + Journal tests; search is deterministic, all attempts reported.")?;
    writeln!(log,"seed_trials={SEEDS:?} preset=Continents side={SIDE} war_ticks={WAR_TICKS} commerce_ticks={GROW_TICKS} voyage_ticks={SHORE_TICKS}")?;
    writeln!(log,"Dense settlement criterion: at least five surviving residents and two houses. War uses openly painted sand-induced scarcity at spacing six vs spacing 17; no scripted warfare. Commerce runs both unassisted and managed terrain (painting worker tiles to present timber and stone choices; no direct stock changes). Forks occur only at actual native exchange, and flood is a player intervention.")?;
    let war = war(&out, &mut log)?;
    let (block, dense) = trade(&out, &mut log)?;
    let voyage = voyage(&out, &mut log)?;
    let defense = boss(&out, &mut log)?;
    writeln!(log,"observed natural_war={war} same_pair_physical_trade_blockade={block} two_dense_survivors={dense} paid_voyage={voyage} timed_native_ward={defense}")?;
    writeln!(log,"False means not observed in these bounded fixtures. Open-minus-blocked stock deltas also include that tick's other harvest, industry, or trade; not an isolated exchange receipt. No naval combat, hardware, rendering, or in-app gameplay claims. Every exported branch passed complete journal/state and first future tick byte equality on cold replay.")?;
    fs::write(out.join("civic-trials.txt"), &log)?;
    print!("{log}");
    Ok(())
}
