// SPDX-License-Identifier: Apache-2.0
//! A short list of places a player can visit now. Only the ephemeral host
//! retains targets. A new slot or a restored world has an empty list.
use super::{Host, InspectionSubject, World};
use aetherbox::{
    civilizations::worker_name,
    presentation::{garden_view, harvest},
};

#[derive(Clone, Copy)]
pub(super) enum Visit {
    Fair(u32, u64, u64),
    Grove([u16; 2]),
    Animal(u64),
    Farmer(u32, u32),
}

impl Visit {
    fn resolve(self, w: &World) -> Option<([u16; 2], f32, Option<InspectionSubject>)> {
        match self {
            Self::Fair(town, tick, plot) => {
                let f = harvest::at(w, town)?;
                (f.tick == tick && f.plot == plot).then_some((f.center, 7., None))
            }
            Self::Grove(tile) => {
                let c = w.cell(tile[0], tile[1])?;
                (!c.burning
                    && c.vegetation_mu >= 120
                    && c.lava_mu == 0
                    && c.ice_mu == 0
                    && c.water_mu == 0
                    && w.age() != aetherbox::powers::Age::Frostveil)
                    .then_some((tile, 5.5, None))
            }
            Self::Animal(id) => {
                let a = w.bestiary().get(id).filter(|a| a.health > 0)?;
                Some(([a.x, a.y], 6., Some(InspectionSubject::Bestiary(id))))
            }
            Self::Farmer(town, id) => {
                if w.farmhand(town)?.worker != id {
                    return None;
                }
                let a = w
                    .civilizations()
                    .workers()
                    .iter()
                    .find(|a| a.id == id && a.town == town && a.hp > 0)?;
                Some(([a.x, a.y], 6., Some(InspectionSubject::Worker(id))))
            }
        }
    }
}

// Field notes refresh only when opened. Survey a different stretch of the
// live roster each turn, even when a large world has thousands of animals.
// Rotate within a page on later passes, so a herd never has a fixed leader.
fn sightings(world: &World, turn: usize) -> Vec<&aetherbox::bestiary::Individual> {
    const PAGE: usize = 128;
    let animals = world.bestiary();
    let n = animals.individuals().len();
    if n == 0 {
        return Vec::new();
    }
    let pages = (n + PAGE - 1) / PAGE;
    let start = turn % pages * PAGE;
    let count = PAGE.min(n - start);
    let offset = (turn / pages) % count;
    let mut rows = Vec::with_capacity(3);
    let page: Vec<_> = animals.individuals().skip(start).take(count).collect();
    for a in page.iter().copied().cycle().skip(offset).take(count) {
        if a.health == 0
            || rows
                .iter()
                .any(|b: &&aetherbox::bestiary::Individual| b.kind == a.kind)
        {
            continue;
        }
        rows.push(a);
        if rows.len() == 3 {
            break;
        }
    }
    rows
}

impl Host {
    pub(super) fn field_notes(&mut self) -> Vec<u8> {
        let w = &self.world;
        let mut labels = Vec::new();
        self.visits.clear();
        let mut add = |target: Visit, title: String| {
            if target.resolve(w).is_some() && !title.contains(['\r', '\n']) {
                labels.push(title);
                self.visits.push(target);
            }
        };
        if let Some(f) = harvest::latest(w) {
            add(Visit::Fair(f.town, f.tick, f.plot), f.caption(w));
        }
        // Rotate the view without consuming any randomness from the world.
        let turn = (w.tick() / 16) as usize;
        if let Some(tile) = garden_view(w, &self.atlas, turn) {
            add(
                Visit::Grove(tile),
                format!("Wildflowers · Visit the grove at {}, {}", tile[0], tile[1]),
            );
        }
        let civ = w.civilizations();
        let towns = civ.towns();
        if let Some((t, id)) = towns
            .iter()
            .cycle()
            .skip(turn % towns.len().max(1))
            .take(towns.len().min(64))
            .find_map(|t| w.farmhand(t.id).map(|f| (t, f.worker)))
        {
            let farmer = worker_name(id, t.culture);
            let village = w
                .town_name(t.id)
                .unwrap_or_else(|| format!("Town {}", t.id));
            add(
                Visit::Farmer(t.id, id),
                format!("Follow {farmer} · Farmhand in {village}"),
            );
        }
        for a in sightings(w, turn) {
            let sight = match w.habitat_signs(a.id) {
                Some(s) if s.exposed && s.open_exits == 0 => "Trapped",
                Some(s) if s.exposed => "Exposed",
                Some(s) if s.nearby_hunters > 0 => "Hunters nearby",
                Some(_) if a.energy < 200 => "Low energy",
                _ => "Spotted",
            };
            add(
                Visit::Animal(a.id),
                format!("Follow {} · {sight} at {}, {}", a.kind.label(), a.x, a.y),
            );
        }
        labels.join("\n").into_bytes()
    }

    pub(super) fn visit(&mut self, pane: [u16; 2], row: usize) -> bool {
        // A missed fair or lost subject must never switch to a different one.
        let Some(target) = self.visits.get(row).copied() else {
            return false;
        };
        let Some((tile, span, follow)) = target.resolve(&self.world) else {
            return false;
        };
        let side = self.world.side();
        self.following = follow;
        self.roaming = None;
        self.camera(pane).focus(side, pane, tile, Some(span));
        self.visits.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ab_android_action, ab_android_create_sized, ab_android_destroy, own, EVERBLOOM_START,
    };

    #[test]
    fn field_notes_can_reach_beyond_the_first_128_animals() {
        let raw = ab_android_create_sized(9181, 0x270a, false, 128);
        assert!(!raw.is_null());
        // SAFETY: this test is the sole owner of the newly created host.
        let host = unsafe { Box::from_raw(raw) };
        let w = &host.world;
        let bytes = w.canonical_bytes().unwrap();
        let ids: Vec<_> = w.bestiary().individuals().map(|a| a.id).collect();
        assert!(ids.len() > 128);
        let pages = (ids.len() + 127) / 128;
        for i in 0..ids.len() {
            let turn = (i / 128) + pages * (i % 128);
            let visible = sightings(w, turn);
            assert_eq!(visible[0].id, ids[i]);
            assert!(visible.len() <= 3);
            assert!(visible
                .iter()
                .enumerate()
                .all(|(j, a)| visible[..j].iter().all(|b| b.kind != a.kind)));
        }
        assert!(w.canonical_bytes().unwrap() == bytes);
    }

    #[test]
    fn real_time_notes_are_read_only_and_reject_stale_subjects() {
        let raw = ab_android_create_sized(9181, EVERBLOOM_START, false, 64);
        assert!(!raw.is_null());
        unsafe {
            let host = own(raw).unwrap();
            let initial = host.world.canonical_bytes().unwrap();
            let bytes = host.journal.encode();
            let rows = String::from_utf8(host.field_notes()).unwrap();
            assert!(rows.contains("Farmhand in"));
            assert_eq!(rows.lines().count(), host.visits.len());
            assert!(host.visits.len() <= 6);
            let pos = host
                .visits
                .iter()
                .position(|v| matches!(v, Visit::Animal(_)))
                .unwrap();
            let Visit::Animal(id) = host.visits[pos] else {
                unreachable!()
            };
            for n in [-1., 0.5, 6., f32::NAN] {
                assert_eq!(ab_android_action(raw, 720, 1440, 19, 0., 0., n), 0);
            }
            assert_eq!(ab_android_action(raw, 720, 1440, 19, 0., 0., pos as f32), 1);
            let host = own(raw).unwrap();
            assert_eq!(host.following, Some(InspectionSubject::Bestiary(id)));
            assert!(!host.visit([720, 1440], pos));
            assert_eq!(host.world.canonical_bytes().unwrap(), initial);
            assert_eq!(host.journal.encode(), bytes);
            for _ in 0..8 {
                host.journal.advance(&mut host.world).unwrap();
            }
            let rows = String::from_utf8(host.field_notes()).unwrap();
            assert!(rows.starts_with("Harvest Fair"));
            let old = host.visits[0];
            assert!(host.visit([720, 1440], 0));
            assert!(host.following.is_none());
            for _ in 0..26 {
                host.journal.advance(&mut host.world).unwrap();
            }
            host.visits.push(old);
            assert!(!host.visit([720, 1440], 0));
            ab_android_destroy(raw);
        }
    }
}
