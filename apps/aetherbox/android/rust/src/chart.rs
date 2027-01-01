// SPDX-License-Identifier: Apache-2.0
//! A read-only chart of the current world. Android draws its map in screen
//! space. The lens is cheap enough to send independently on moving frames.
use super::{Camera, Host, World};
use aetherbox::{
    civilizations::{worker_name, Accord, CampaignPhase, EventKind, Relation},
    dominion,
};

#[derive(Default)]
pub(super) struct Atlas {
    lens: [f32; 4],
    pane: [u16; 2],
    pub seat: u32,
}

impl Atlas {
    pub fn project(&mut self, camera: Camera, pane: [u16; 2]) {
        self.pane = pane;
        let [x, y] = camera.origin(pane);
        let p = camera.pitch();
        self.lens = [
            x / pane[0] as f32,
            y / pane[1] as f32,
            p / pane[0] as f32,
            p / pane[1] as f32,
        ];
    }
    pub fn lens(&self, w: &World, ui: &aetherbox::presentation::WorldUi) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(44);
        for f in self.lens {
            bytes.extend(f.to_le_bytes());
        }
        bytes.extend(w.tick().to_le_bytes());
        bytes.extend(u32::from(w.side()).to_le_bytes());
        for f in ui.dock_bounds(self.pane) {
            bytes.extend(f.to_le_bytes());
        }
        bytes
    }
}

fn words(buf: &mut Vec<u8>, fields: &[u32]) {
    for n in fields {
        buf.extend(n.to_le_bytes());
    }
}
fn text(buf: &mut Vec<u8>, s: &str) {
    words(buf, &[s.len() as u32]);
    buf.extend_from_slice(s.as_bytes());
}

fn crown(w: &World, id: u32) -> u32 {
    w.capital_of(w.protector_of(id).unwrap_or(id))
}

/// BIO1 is a private, read-only map observation. Only the Biomes lens pays for
/// a full survey. Use the live renderer's classification, including unclaimed
/// cells and terrain changed by the player while time is stopped.
pub(super) fn biomes(w: &World) -> Option<Vec<u8>> {
    use aetherbox::studio::StudioFrame as Frame;

    let side = w.side();
    let mut buf = Vec::with_capacity(16 + usize::from(side).pow(2));
    buf.extend(*b"BIO1");
    buf.extend(u32::from(side).to_le_bytes());
    buf.extend(w.tick().to_le_bytes());
    for y in 0..side {
        for x in 0..side {
            // Stable wire values shared with SurfaceChart, independent of atlas order.
            buf.push(match Frame::terrain(&w.cell(x, y)?) {
                Frame::DeepWater => 0,
                Frame::Shallows => 1,
                Frame::Sand => 2,
                Frame::Meadow => 3,
                Frame::Woodland => 4,
                Frame::Stone => 5,
                Frame::Snow => 6,
                Frame::Ash => 7,
                Frame::Lava => 8,
                _ => return None,
            });
        }
    }
    Some(buf)
}

/// ECO1 samples living Bestiary identities, never decorative sprites or the
/// separate mass-scheduler fixture. Movement is a comparison of observations
/// in the viewer. Nothing here schedules a tick, feeds an animal or writes a save.
pub(super) fn ecology(w: &World) -> Option<Vec<u8>> {
    use aetherbox::bestiary::Kind;
    let side = w.side();
    let bank = w.bestiary();
    let count = bank.individuals().len();
    if side > 256 || count > 4096 {
        return None;
    }
    let mut buf = Vec::with_capacity(40 + usize::from(side).pow(2) + 13 * count);
    buf.extend(*b"ECO1");
    buf.extend(u32::from(side).to_le_bytes());
    buf.extend(w.tick().to_le_bytes());
    for kind in Kind::ALL {
        buf.extend(bank.losses(kind).to_le_bytes());
    }
    for y in 0..side {
        for x in 0..side {
            let tile = w.cell(x, y)?;
            buf.push(match (tile.water_mu, tile.vegetation_mu) {
                (160.., _) => 0,
                (_, 0) => 1,
                (_, 1..=199) => 2,
                (_, 200..=499) => 3,
                _ => 4,
            });
        }
    }
    // The Bestiary is ordered by stable u64 ID, enabling a linear merge.
    for animal in bank.individuals() {
        if animal.x >= side || animal.y >= side {
            return None;
        }
        buf.extend(animal.id.to_le_bytes());
        buf.extend([animal.x as u8, animal.y as u8, animal.kind as u8]);
        buf.extend(animal.energy.to_le_bytes());
    }
    Some(buf)
}

#[test]
fn dominion_ecology_observes_exact_residents_and_replays() {
    for side in [64, 256] {
        let (mut w, mut journal) = super::forge::prepare(13762283057876645407, 0x270a, side).unwrap();
        for target in [0, 8] {
            while w.tick() < target {
                journal.advance(&mut w).unwrap();
            }
            let before = w.canonical_bytes().unwrap();
            let bytes = ecology(&w).unwrap();
            assert_eq!(before, w.canonical_bytes().unwrap());
            assert_eq!(bytes, ecology(&w).unwrap());
            let creatures = w.bestiary().individuals();
            assert!(creatures.len() > 0);
            let from = 40 + (side * side) as usize;
            assert_eq!(bytes.len(), from + creatures.len() * 13);
            for (row, c) in bytes[from..].chunks_exact(13).zip(creatures) {
                assert_eq!(&row[..8], &c.id.to_le_bytes());
                assert_eq!(row[8..11], [c.x as u8, c.y as u8, c.kind as u8]);
                assert_eq!(&row[11..], &c.energy.to_le_bytes());
            }
            let (_, replay) = super::Journal::reopen(&journal.encode()).unwrap();
            assert_eq!(bytes, ecology(&replay).unwrap());
            if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                let file = format!("eco-{side}-{target}.bin");
                std::fs::write(std::path::Path::new(&dir).join(file), bytes).unwrap();
            }
        }
    }
}

fn ties(w: &World, seat: u32, id: u32) -> u32 {
    let c = w.civilizations();
    if seat == 0 {
        return 0;
    }
    if w.protector_of(id).is_some_and(|p| w.capital_of(p) == seat) {
        return 6;
    }
    let other = crown(w, id);
    if seat == other {
        return 7;
    }
    if c.relation(seat, other) == Some(Relation::War) {
        return 2;
    }
    match c.accord(seat, other) {
        Some(Accord::Alliance) => 1,
        Some(Accord::Truce { .. }) => 5,
        _ if c.relation(seat, other) == Some(Relation::Trade) => 3,
        _ if c.knows(seat, other) => 4,
        _ => 0,
    }
}

/// REL1 extends only the on-demand prayer map. Reading the map cannot
/// awaken the gods, allocate a circle, or commit an intervention.
pub(super) fn religions(host: &Host) -> Option<Vec<u8>> {
    let mut buf = snapshot(host)?;
    buf[..4].copy_from_slice(b"REL1");
    let w = &host.world;
    let state = if !w.is_frontier() || w.civilizations().peaceful() {
        0
    } else if !host.pantheon.listening() {
        1
    } else {
        2
    };
    let circles = host.pantheon.map_circles(w);
    words(&mut buf, &[state, circles.len() as u32]);
    for circle in circles {
        words(&mut buf, &[circle.town, circle.devotees]);
        text(&mut buf, &circle.name);
        text(&mut buf, &circle.speaker);
        text(&mut buf, circle.domain);
        text(&mut buf, circle.sign);
        if buf.len() > 2 * 1024 * 1024 {
            return None;
        }
    }
    Some(buf)
}

pub(super) fn snapshot(host: &Host) -> Option<Vec<u8>> {
    let w = &host.world;
    let c = w.civilizations();
    let towns = c.towns();
    let grid = dominion::survey(w);
    if grid.len() != usize::from(w.side()).pow(2) {
        return None;
    }
    let active = towns.iter().filter(|t| c.population(t.id) > 0).count();
    let mut buf = Vec::with_capacity(32 + grid.len() * 4 + active * 120);
    words(
        &mut buf,
        &[0x444f4d32, w.side().into(), active as u32, host.chart.seat],
    );
    buf.extend(w.tick().to_le_bytes());
    for k in grid {
        if k.town > 0xffffff {
            return None;
        }
        words(
            &mut buf,
            &[k.town
                | ((k.contested as u32) << 24)
                | ((k.occupied as u32) << 25)
                | ((k.maritime as u32) << 26)],
        );
    }
    let mut census = vec![[0u32; aetherbox::lineage::Lineage::ALL.len()]; towns.len()];
    for a in c.workers().iter().filter(|a| a.hp > 0) {
        if let (Some(item), Some(kind)) = (
            census.get_mut(a.town.saturating_sub(1) as usize),
            w.lineage(a.id),
        ) {
            item[kind as usize] += 1;
        }
    }
    for (i, t) in towns.iter().enumerate() {
        let pop = c.population(t.id);
        if pop == 0 {
            continue;
        }
        let capital = crown(w, t.id);
        let h = dominion::heraldry(w.seed(), capital);
        words(
            &mut buf,
            &[
                t.id,
                capital,
                t.x.into(),
                t.y.into(),
                pop as u32,
                c.house_count(t.id) as u32,
                t.food.into(),
                t.hungry_ticks.into(),
                h.primary,
                h.secondary,
                h.emblem.into(),
                h.pattern.into(),
                ties(w, host.chart.seat, t.id),
                t.culture as u32,
            ],
        );
        words(&mut buf, &census[i]);
        text(
            &mut buf,
            &w.town_name(t.id).unwrap_or_else(|| "Outpost".into()),
        );
        text(&mut buf, t.culture.name());
        let leader = c
            .leader(t.id)
            .map(|l| worker_name(l.worker_id, t.culture))
            .unwrap_or_default();
        text(&mut buf, &leader);
        if buf.len() > 1_900_000 {
            return None;
        }
    }
    let count_pos = buf.len();
    words(&mut buf, &[0]);
    let mut count = 0u32;
    let strikes: std::collections::BTreeSet<_> = c.events().rev()
        .take_while(|e| e.tick == w.tick())
        .filter(|e| e.kind == EventKind::Strike && e.value > 0)
        .map(|e| (e.town, e.other))
        .collect();
    for army in c.campaigns() {
        let mut ranks = army.roster.iter().filter_map(|id| {
            let i = c.workers().binary_search_by_key(id, |a| a.id).ok()?;
            let a = &c.workers()[i];
            (a.hp > 0).then_some(a)
        });
        let Some(a) = ranks.next() else {
            continue;
        };
        let phase = match army.phase {
            CampaignPhase::Muster => 0,
            CampaignPhase::March => 1,
            CampaignPhase::Hold => 2,
            CampaignPhase::Return => 3,
        };
        let goal = if army.phase == CampaignPhase::Return {
            let Some(home) = towns.get(army.origin.saturating_sub(1) as usize) else { continue; };
            (home.x, home.y)
        } else {
            army.objective
        };
        let fighting = phase != 3 && (strikes.contains(&(army.origin, army.target))
            || strikes.contains(&(army.target, army.origin)));
        words(
            &mut buf,
            &[
                army.origin,
                army.target,
                a.x.into(),
                a.y.into(),
                1 + ranks.count() as u32,
                fighting as u32,
                phase,
                goal.0.into(),
                goal.1.into(),
                army.food.into(),
                army.cause as u32,
            ],
        );
        count += 1;
    }
    buf[count_pos..count_pos + 4].copy_from_slice(&count.to_le_bytes());
    let traffic = c
        .voyages()
        .iter()
        .map(|v| (v.origin, v.destination, v.position, 1))
        .chain(
            c.caravans()
                .iter()
                .map(|v| (v.origin, v.destination, v.position, 0)),
        );
    words(&mut buf, &[(c.voyages().len() + c.caravans().len()) as u32]);
    for (from, to, (x, y), kind) in traffic {
        words(&mut buf, &[from, to, x.into(), y.into(), kind]);
    }
    Some(buf)
}
