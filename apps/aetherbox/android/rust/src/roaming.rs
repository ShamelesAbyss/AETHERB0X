// SPDX-License-Identifier: Apache-2.0
//! A local spectator camera. The director owns no world state or random stream.
use super::{Camera, Host, StudioAtlas, World};
use aetherbox::kinship::FamilyChange;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    Resident(u32),
    Town(u32),
    Harvest(u32, u16, u16),
    Fair(u32),
    Caravan(u32),
    Voyage(u32, u32, u32),
    Beast(u32),
    Wild(u64),
    Standard(u32),
    Garden([u16; 2]),
}
impl Subject {
    fn target(self, w: &World) -> Option<([u16; 2], f32)> {
        let c = w.civilizations();
        let (point, span) = match self {
            Self::Resident(id) | Self::Standard(id) => {
                let index = c.workers().binary_search_by_key(&id, |a| a.id).ok()?;
                let a = &c.workers()[index];
                if a.hp == 0 {
                    return None;
                }
                (
                    [a.x, a.y],
                    if matches!(self, Self::Standard(_)) {
                        11.
                    } else {
                        6.5
                    },
                )
            }
            Self::Town(id) => {
                let t = c.towns().iter().find(|t| t.id == id && t.residents > 0)?;
                ([t.x, t.y], 14.)
            }
            Self::Fair(town) => (aetherbox::presentation::harvest::at(w, town)?.center, 6.),
            Self::Harvest(town, x, y) => {
                c.fields()
                    .iter()
                    .find(|f| f.town == town && f.x == x && f.y == y)?;
                ([x, y], 8.)
            }
            Self::Voyage(a, b, id) => {
                let v = c
                    .voyages()
                    .iter()
                    .find(|v| (v.origin, v.destination, v.passenger) == (a, b, id))?;
                ([v.position.0, v.position.1], 12.)
            }
            Self::Caravan(id) => {
                let v = c.caravans().iter().find(|v| v.id == id)?;
                ([v.position.0, v.position.1], 9.)
            }
            Self::Beast(id) => {
                let e = w
                    .calamities()
                    .encounters()
                    .iter()
                    .find(|e| e.boss.id == id && e.boss.hp > 0.)?;
                let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for p in e.boss.parts.iter().filter(|p| !p.broken) {
                    bounds[0] = bounds[0].min(p.world_x);
                    bounds[1] = bounds[1].min(p.world_y);
                    bounds[2] = bounds[2].max(p.world_x);
                    bounds[3] = bounds[3].max(p.world_y);
                }
                let [l, t, r, b] = bounds;
                if r < l || b < t {
                    return None;
                }
                (
                    [((l + r) * 0.5) as u16, ((t + b) * 0.5) as u16],
                    ((r - l).max(b - t) * 1.6 + 4.).clamp(10., 25.),
                )
            }
            Self::Garden([x, y]) => {
                let site = w.cell(x, y)?;
                if site.burning
                    || site.lava_mu > 0
                    || site.ice_mu > 0
                    || site.water_mu > 0
                    || site.vegetation_mu < 120
                    || w.age() == aetherbox::powers::Age::Frostveil
                {
                    return None;
                }
                ([x, y], 5.5)
            }
            Self::Wild(id) => {
                let a = w.bestiary().get(id).filter(|a| a.health > 0)?;
                ([a.x, a.y], 6.)
            }
        };
        point.iter().all(|&n| n < w.side()).then_some((point, span))
    }
}

#[derive(Default)]
pub(super) struct Roaming {
    focus: Option<Subject>,
    next: usize,
    pass: usize,
    interest: u8,
    retry_after: f32,
    age: f32,
    last: Option<Instant>,
}
impl Roaming {
    // Change subject only after a complete shot, or if its original actor has left.
    // A quiet itinerary never cuts away to an approaching army. A search can
    // come up empty, for example if all of the ships have returned to port.
    fn choose(&mut self, w: &World, atlas: &StudioAtlas) -> Option<([u16; 2], f32)> {
        use Subject::*;
        let c = w.civilizations();
        let route: &[u8] = match self.interest {
            2 => &[8, 6],
            3 => &[10, 9, 7, 3, 1],
            4 => &[2, 5],
            5 => &[0, 4],
            _ => &[0, 10, 1, 2, 8, 3, 4, 5, 6, 9, 7],
        };
        for _ in route {
            let k = route[self.next];
            let n = self.pass;
            self.next = (self.next + 1) % route.len();
            if self.next == 0 {
                self.pass = self.pass.wrapping_add(1);
            }
            let subject = match k {
                0 => w
                    .calamities()
                    .encounters()
                    .iter()
                    .rev()
                    .find(|e| e.boss.hp > 0.)
                    .map(|e| Beast(e.boss.id)),
                1 => c
                    .towns()
                    .get(n % c.towns().len().max(1))
                    .map(|t| Town(t.id)),
                2 => c
                    .voyages()
                    .get(n % c.voyages().len().max(1))
                    .map(|v| Voyage(v.origin, v.destination, v.passenger)),
                3 => c
                    .fields()
                    .get(n % c.fields().len().max(1))
                    .map(|f| Harvest(f.town, f.x, f.y)),
                4 => c
                    .campaigns()
                    .get(n % c.campaigns().len().max(1))
                    .and_then(|a| a.roster.first().copied())
                    .map(Standard),
                5 => c
                    .caravans()
                    .get(n % c.caravans().len().max(1))
                    .map(|v| Caravan(v.id)),
                6 => w
                    .bestiary()
                    .individuals()
                    .filter(|a| a.health > 0)
                    .take(128)
                    .enumerate()
                    .min_by_key(|(i, _)| i.wrapping_sub(n % 128) % 128)
                    .map(|(_, a)| Wild(a.id)),
                10 => aetherbox::presentation::harvest::latest(w).map(|fair| Fair(fair.town)),
                8 => aetherbox::presentation::garden_view(w, atlas, n).map(Garden),
                9 => w.family_history().and_then(|(_, events)| {
                    let births = events.iter().rev().take(64).filter_map(|e| match e.change {
                        FamilyChange::Birth { resident, guardian } => Some(if n % 2 == 0 {
                            resident
                        } else {
                            guardian.unwrap_or(resident)
                        }),
                        _ => None,
                    });
                    births.map(Resident).find(|a| a.target(w).is_some())
                }),
                _ => c
                    .workers()
                    .get(n % c.workers().len().max(1))
                    .map(|a| Resident(a.id)),
            };
            if let Some(a) = subject {
                if let Some(shot) = a.target(w) {
                    self.focus = Some(a);
                    self.age = 0.;
                    self.retry_after = 0.;
                    return Some(shot);
                }
            }
        }
        self.focus = None;
        self.retry_after = 2.;
        None
    }
    fn step(
        &mut self,
        w: &World,
        atlas: &StudioAtlas,
        cam: &mut Camera,
        pane: [u16; 2],
        now: Instant,
    ) {
        // A pause, lost surface or app switch must not skip the whole tour.
        let dt = self.last.replace(now).map_or(0., |t| {
            now.saturating_duration_since(t).as_secs_f32().min(0.25)
        });
        self.age += dt;
        self.retry_after = (self.retry_after - dt).max(0.);
        if self.retry_after > 0. {
            return;
        }
        let mut target = self.focus.and_then(|a| a.target(w));
        if target.is_none() || self.age >= 7.5 {
            target = self.choose(w, atlas);
        }
        if let Some((tile, span)) = target {
            cam.glide(w.side(), pane, tile, span, dt);
        }
    }
}
impl Host {
    pub(super) fn start_roaming(&mut self, pane: [u16; 2], interest: u8) -> bool {
        if !self.ui.observing() {
            return false;
        }
        let mut tour = Roaming {
            interest,
            ..Roaming::default()
        };
        let Some((point, span)) = tour.choose(&self.world, &self.atlas) else {
            return false;
        };
        self.following = None;
        tour.last = Some(Instant::now());
        let side = self.world.side();
        self.camera(pane).focus(side, pane, point, Some(span));
        self.roaming = Some(tour);
        true
    }
    pub(super) fn tour_frame(&mut self, pane: [u16; 2], now: Instant) {
        if let (Some(t), Some(c)) = (&mut self.roaming, &mut self.camera) {
            t.step(&self.world, &self.atlas, c, pane, now);
        }
    }
}

#[cfg(test)]
mod tests {

    use crate::{
        ab_android_action, ab_android_create_sized, ab_android_destroy, own, FRONTIER_FLAG,
        RULESET_V020_FLAG,
    };
    use std::time::Duration;
    #[test]
    fn interests_select_only_live_subjects_and_do_not_create_a_fight() {
        let p = ab_android_create_sized(
            9181,
            FRONTIER_FLAG | RULESET_V020_FLAG | 0x200 | 9,
            false,
            64,
        );
        assert!(!p.is_null());
        unsafe {
            let send = |op, n| ab_android_action(p, 720, 1440, op, 0., 0., n);
            let before = own(p).unwrap().journal.encode();
            let snapshot = own(p).unwrap().world.canonical_bytes().unwrap();
            assert_eq!(send(11, 1.), 1);
            assert_eq!(send(18, 5.), 0);
            assert_eq!(send(18, 2.5), 0);
            assert_eq!(send(18, 6.), 0);
            assert_eq!(send(18, 2.), 1);
            let h = own(p).unwrap();
            let shot = h.roaming.as_ref().unwrap().focus.unwrap();
            assert!(matches!(
                shot,
                super::Subject::Garden(_) | super::Subject::Wild(_)
            ));
            assert!(shot.target(&h.world).is_some());
            let garden = aetherbox::presentation::garden_view(&h.world, &h.atlas, 0).unwrap();
            assert_eq!(
                garden,
                aetherbox::presentation::garden_view(&h.world, &h.atlas, 0).unwrap()
            );
            assert_eq!(send(18, 3.), 1);
            let h = own(p).unwrap();
            assert!(matches!(
                h.roaming.as_ref().unwrap().focus,
                Some(
                    super::Subject::Resident(_)
                        | super::Subject::Harvest(..)
                        | super::Subject::Town(_)
                )
            ));
            assert!(snapshot == h.world.canonical_bytes().unwrap());
            assert_eq!(before, h.journal.encode());
            ab_android_destroy(p);
        }
    }
    #[test]
    fn camera_visits_real_subjects_and_lets_go_without_an_edit() {
        let p = ab_android_create_sized(
            584,
            FRONTIER_FLAG | RULESET_V020_FLAG | 0x200 | 9,
            false,
            64,
        );
        assert!(!p.is_null());
        unsafe {
            let send = |op, value| ab_android_action(p, 720, 1440, op, 360., 720., value);
            assert_eq!(send(18, 1.), 0);
            assert_eq!(send(11, 1.), 1);
            let before = own(p).unwrap().world.canonical_bytes().unwrap();
            let journal = own(p).unwrap().journal.encode();
            assert_eq!(send(18, 1.), 1);
            let h = own(p).unwrap();
            let tour = h.roaming.as_ref().unwrap();
            let start = tour.last.unwrap();
            let first = tour.focus.unwrap();
            let (tile, _) = first.target(&h.world).unwrap();
            assert_eq!(
                h.camera.unwrap().hit(64, [720, 1440], [360., 720.]),
                Some(tile)
            );
            for k in 1..=42 {
                let pane = if k < 20 { [720, 1440] } else { [1200, 900] };
                h.tour_frame(pane, start + Duration::from_millis(220 * k));
            }
            assert_ne!(h.roaming.as_ref().unwrap().focus, Some(first));
            for (op, val) in [(1, 1.), (2, 1.5), (4, 1.), (14, 1.), (11, 0.)] {
                assert_eq!(send(18, 1.), 1);
                assert_eq!(send(op, val), 1);
                assert!(own(p).unwrap().roaming.is_none());
            }
            let h = own(p).unwrap();
            assert_eq!(journal, h.journal.encode());
            assert!(before == h.world.canonical_bytes().unwrap());
            ab_android_destroy(p);
        }
    }

    #[test]
    fn harvest_fair_visits_a_real_delivery_and_ends_after_the_lanterns_go_out() {
        use aetherbox::{
            crop_plots::CropEvent, journal::Journal, presentation::harvest, Preset, World,
        };
        let mut w = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        assert!(crate::everbloom::settle(&mut w, &mut j));
        for _ in 0..6 {
            j.advance(&mut w).unwrap();
        }
        assert!(w.crop_receipts().any(|r| r.event == CropEvent::Matured));
        assert!(harvest::latest(&w).is_none());
        for _ in 0..2 {
            j.advance(&mut w).unwrap();
        }
        let fair = harvest::latest(&w).unwrap();
        let receipt = w
            .crop_receipts()
            .find(|r| r.id == fair.plot && r.event == CropEvent::Harvested)
            .unwrap();
        assert_eq!(
            (fair.town, fair.food, fair.field, fair.tick),
            (
                receipt.town,
                receipt.food,
                receipt.tile.into(),
                receipt.tick
            )
        );
        assert!(fair.caption(&w).contains(&w.town_name(fair.town).unwrap()));
        assert!(harvest::at(&w, 0).is_none());
        let journal = j.encode();
        let snapshot = w.canonical_bytes().unwrap();
        let (_, cold) = Journal::reopen(&journal).unwrap();
        let frame = j.new_rolling_copy(&w).unwrap().encode_rolling().unwrap();
        let (_, warm) = Journal::reopen_rolling(&frame, |b| b == frame).unwrap();
        assert_eq!(Some(fair), harvest::latest(&cold));
        assert_eq!(Some(fair), harvest::latest(&warm));
        let atlas = crate::board_atlas(9181).unwrap();
        let mut tour = super::Roaming {
            interest: 3,
            ..Default::default()
        };
        assert_eq!(tour.choose(&w, &atlas).unwrap().0, fair.center);
        let stop = tour.focus.unwrap();
        assert_eq!(stop, super::Subject::Fair(fair.town));
        assert_eq!(stop.target(&warm).unwrap().0, fair.center);
        assert_eq!(j.encode(), journal);
        assert!(w.canonical_bytes().unwrap() == snapshot);
        for _ in 8..40 {
            j.advance(&mut w).unwrap();
        }
        assert!(stop.target(&w).is_none());
        assert!(harvest::latest(&w).is_none());
        assert!(tour.choose(&w, &atlas).is_some());
    }
}
