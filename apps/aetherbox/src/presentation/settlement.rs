// SPDX-License-Identifier: Apache-2.0
//! Top-down frontier projection. Every roof, field and street depends on a
//! current simulation record. No inference from town radius or population.
use super::{architecture,battle};
use crate::{
    civilizations::{BuildStage, Cargo, CivicBuilding, CivicBuildingKind, CivicRole, Culture, Job, SettlementStage},
    studio::StudioFrame as F,
    studio_view::StudioOverlay,
    view::Camera,
    World,
};
use std::collections::{BTreeMap, BTreeSet};

type Tile = (u16, u16);

/// A reduced version of the town standard for densely populated overviews.
/// Even the one-quad style retains the actual court's color.
pub(super) fn map_flag(
    [x, y]: [f32; 2],
    p: f32,
    [r, g, b]: [f32; 3],
    trim: Option<[f32; 3]>,
    slots: usize,
    rect: &mut impl FnMut([f32; 4], [f32; 4]),
) {
    let ink = [0.13, 0.11, 0.20, 0.96];
    if slots >= 2 {
        rect([x - p * 0.5, y - p * 0.5, x + p * 6.5, y + p * 4.], ink);
    }
    rect([x, y, x + p * 6., y + p * 3.4], [r, g, b, 1.]);
    if slots >= 3 {
        if let Some([a, b, c]) = trim {
            rect(
                [x - p * 2., y + p * 3.6, x + p * 2., y + p * 5.8],
                [a, b, c, 1.],
            );
        }
    }
    if slots >= 4 {
        rect([x - p, y - p, x, y + p * 8.], ink);
    }
    if slots >= 5 {
        rect(
            [x - p * 1.2, y - p * 1.2, x + p * 0.2, y + p * 0.2],
            [1., 0.85, 0.52, 1.],
        );
    }
}
pub(super) fn colors(culture: Culture) -> [f32; 3] {
    match culture {
        Culture::Dawnfolk => [0.94, 0.66, 0.29],
        Culture::Stonekin => [0.36, 0.70, 0.87],
        Culture::Verdant => [0.30, 0.78, 0.42],
        Culture::Emberborn => [0.84, 0.32, 0.25],
        Culture::Mycelial => [0.71, 0.48, 0.89],
        Culture::Rivetkin => [0.12, 0.84, 0.78],
    }
}

/// Use the political map's actual sRGB livery for every Dominion standard.
pub(super) fn livery(state: &World, capital: u32) -> [f32; 3] {
    let tint = crate::dominion::heraldry(state.seed(), capital).primary;
    [16, 8, 0].map(|shift| ((tint >> shift) & 255u32) as f32 / 255.)
}

pub(super) fn heraldry(capital: u32) -> [f32; 3] {
    [
        [0.99, 0.25, 0.32],
        [0.17, 0.76, 0.97],
        [0.99, 0.67, 0.12],
        [0.19, 0.85, 0.54],
        [0.81, 0.35, 1.0],
        [0.94, 0.35, 0.70],
    ][capital as usize % 6]
}

/// Equipment is emitted only after the existing worker has survived
/// clipping and the frame budget. A rejected worker cannot leave an
/// independent shield or standard behind.
#[derive(Clone, Copy)]
pub(crate) enum Gear {
    Infantry { commander: bool, colors: [f32; 3], pose: battle::Pose },
    Parcel { goods: F, crop: [f32; 4] },
}

impl Gear {
    pub(crate) fn layers(self, actor: StudioOverlay) -> [Option<StudioOverlay>; 2] {
        match self {
            Gear::Parcel { .. } => [None, None],
            Gear::Infantry {
                commander,
                colors,
                pose,
            } => {
                let weapon = StudioOverlay {
                    frame: F::Pike,
                    motion: None,
                    ..actor
                };
                let standard = pose.banner(actor,colors);
                [Some(weapon), commander.then_some(standard)]
            }
        }
    }
}
pub(super) fn lane(id: u32) -> (f32, f32) {
    [(-0.29,0.42), (0.,0.46), (0.29,0.42), (-0.16,0.11), (0.16,0.11)][id as usize % 5]
}
pub(super) fn hash(x: u16, y: u16) -> u32 {
    let a = (u32::from(y) << 16) | u32::from(x);
    let b = (a ^ (a >> 16)).wrapping_mul(0x7feb352d);
    let c = (b ^ (b >> 15)).wrapping_mul(0x846ca68b);
    c ^ (c >> 16)
}
fn building_id(site: CivicBuilding) -> u64 {
    if site.kind == CivicBuildingKind::Hall {
        (2u64 << 60) | u64::from(site.town)
    } else {
        (12u64 << 60) | (u64::from(site.y) << 16) | u64::from(site.x)
    }
}
pub(super) fn regional_frame(culture: Culture, variant: usize) -> F {
    let first = if culture == Culture::Rivetkin {
        F::RivetHall as usize
    } else {
        F::DawnHall as usize + 4 * culture as usize
    };
    F::ALL[first + variant]
}

fn roof(site: CivicBuilding, culture: Culture, in_use: bool, fortified: bool, style: u32) -> F {
    if !in_use {
        return F::Ruin;
    }
    match site.stage {
        Some(BuildStage::Foundation) => F::StonePad,
        Some(BuildStage::Framing) => F::TimberFrame,
        Some(BuildStage::Finishing) => F::RoofFrame,
        None if site.kind == CivicBuildingKind::Hall && fortified => F::Citadel,
        None => {
            let v = match site.kind {
                CivicBuildingKind::Hall => 0,
                CivicBuildingKind::House => {
                    1 + ((style ^ site.ordinal) % 3) as usize
                }
            };
            regional_frame(culture, v)
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Window {
    lo: [i32; 2],
    hi: [i32; 2],
    pub pitch: f32,
}
impl Window {
    pub(super) fn new(camera: Camera, pane: [u16; 2]) -> Self {
        let pitch = camera.pitch();
        let origin = camera.origin(pane);
        // Margin includes the largest sprite, panning into roofs and one
        // tile of interpolation for residents approaching the viewport.
        let lo = origin.map(|n| (-n / pitch).floor() as i32 - 4);
        let hi =
            std::array::from_fn(|i| ((f32::from(pane[i]) - origin[i]) / pitch).ceil() as i32 + 4);
        Self { lo, hi, pitch }
    }
    pub(super) fn sees(self, x: u16, y: u16) -> bool {
        (self.lo[0]..self.hi[0]).contains(&i32::from(x))
            && (self.lo[1]..self.hi[1]).contains(&i32::from(y))
    }
}

pub(super) fn townscape(
    state: &World,
    window: Option<Window>,
    progress: f32,
    out: &mut Vec<StudioOverlay>,
) {
    let civ = state.civilizations();
    let towns: BTreeMap<_, _> = civ
        .towns()
        .iter()
        .map(|t| (t.id, (t.culture, civ.is_fortified(t.id), architecture::style(state.seed(), t.x, t.y))))
        .collect();
    let pitch = window.map_or(32., |w| w.pitch);
    for &site in civ.buildings() {
        if window.is_some_and(|w| !w.sees(site.x, site.y)) {
            continue;
        }
        let Some(&(culture, fort, origin)) = towns.get(&site.town) else {
            continue;
        };
        let occupied = civ.population(site.town) > 0;
        let hall = site.kind == CivicBuildingKind::Hall;
        let h = architecture::style(state.seed(), site.x, site.y);
        let frame = roof(site, culture, occupied, fort, h);
        let id = building_id(site);
        let size = if hall {
            let tier = state.industry().tier(site.town);
            let scale = match civ.town_stage(site.town, tier) {
                Some(SettlementStage::Stronghold) => 1.85,
                Some(SettlementStage::Town) => 1.65,
                Some(SettlementStage::Hamlet) => 1.54,
                _ => 1.45,
            };
            (10. / pitch).clamp(scale, 4.8)
        } else {
            let height = 1.08 + ((h >> 12) & 15) as f32 * 0.008;
            (3.5 / pitch).clamp(height, 1.75)
        };
        let lit = hall || site.stage.is_some() || civ.occupancy(site.town, site.ordinal).is_some_and(|(people, _)| people > 0);
        let cell = state.cell(site.x, site.y);
        out.push(StudioOverlay {
            frame,
            motion: None,
            moving: false,
            phase: 0,
            feet: [f32::from(site.x) + 0.5, f32::from(site.y) + 0.88],
            size_tiles: size,
            facing_left: false,
            tint: {
                let tint = architecture::climate(cell, h, lit && occupied);
                if occupied && site.stage.is_none() && !cell.is_some_and(|c| c.burning) {
                    architecture::regional(tint, origin)
                } else { tint }
            },
            stable_id: id,
        });
        // Chimney positions correspond to the roof variant. A cold hearth
        // has no plume, nor does a worksite or a storm-exposed ruin.
        if pitch > 31.
            && occupied
            && site.stage.is_none()
            && !hall
            && !matches!(culture, Culture::Mycelial | Culture::Verdant)
            && lit
            && h % 4 == 1
            && cell.is_some_and(|c| !c.burning && c.water_mu == 0)
        {
            let v = frame as usize - regional_frame(culture, 1) as usize;
            let rise = (((state.tick() % 24) as f32 + progress + (h % 24) as f32) / 24.).fract();
            let y = f32::from(site.y) + 0.88 + size * ([8., 3., 7.][v] - 27.) / 32. - rise * 0.32;
            let x = f32::from(site.x) + 0.5 + size * [8., 7., 9.][v] / 32. + rise * rise * 0.17;
            out.push(StudioOverlay {
                frame: F::Puff,
                motion: None,
                moving: false,
                phase: 0,
                feet: [x, y],
                size_tiles: 0.19 + rise * 0.25,
                facing_left: false,
                tint: [1., 0.96, 0.92, (1. - rise) * 0.72],
                stable_id: (13u64 << 60) | (id & 0xffffffff),
            });
        }
    }
    for cart in civ.caravans() {
        let (x, y) = cart.position;
        if window.is_some_and(|w| !w.sees(x, y)) {
            continue;
        }
        out.push(StudioOverlay {
            frame: match cart.cargo {
                Cargo::Timber => F::TimberWagon,
                Cargo::Stone => F::StoneWagon,
            },
            motion: None,
            moving: false,
            phase: 0,
            feet: [f32::from(x) + 0.5, f32::from(y) + 0.92],
            size_tiles: 1.03,
            facing_left: false,
            tint: [1.; 4],
            stable_id: (14u64 << 60) | u64::from(cart.id),
        });
    }
}

/// A tile's street arms are a union, so repeated trips never overdraw a
/// junction. Even opposite-oriented passages share exactly one tile sprite.
#[derive(Default)]
pub(crate) struct Streets {
    pub plots: Vec<eidolith::lumen_aion::LumenQuadInstance>,
    pub surface_phase: f32,
    pub landscape_seed: u64,
    pub ground: BTreeMap<Tile, (F, f32, Option<Culture>)>,
    pub roofs: BTreeSet<Tile>,
    pub architecture: BTreeMap<u64, architecture::Detail>,
    pub gear: BTreeMap<u64, Gear>,
    pub uniforms: BTreeMap<u64, super::figures::Look>,
}

#[derive(Default)]
struct Junction {
    mask: usize,
    load: u16,
    // Greatest civic use wins a shared junction, smaller town ID breaks ties.
    works: Option<(u16, std::cmp::Reverse<u32>)>,
}

fn join(lanes: &mut BTreeMap<Tile, Junction>, a: Tile, b: Tile, passes: u16, town: Option<u32>) {
    if passes == 0 || u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1)) != 1 {
        return;
    }
    let (ab, ba) = if a.0 < b.0 {
        (2, 8)
    } else if a.0 > b.0 {
        (8, 2)
    } else if a.1 < b.1 {
        (4, 1)
    } else {
        (1, 4)
    };
    for (p, bit) in [(a, ab), (b, ba)] {
        let j = lanes.entry(p).or_default();
        j.mask |= bit;
        j.load = j.load.max(passes);
        if let Some(id) = town {
            j.works = j.works.max(Some((passes, std::cmp::Reverse(id))));
        }
    }
}

impl Streets {
    #[cfg(test)]
    pub(crate) fn project(state: &World, camera: Camera, pane: [u16; 2]) -> Self {
        Self::project_at(state,camera,pane,1.)
    }

    pub(crate) fn project_at(state: &World, camera: Camera, pane: [u16; 2], progress: f32) -> Self {
        let mut streets = Self { landscape_seed: state.seed(), ..Self::default() };
        let window = Window::new(camera, pane);
        let civ = state.civilizations();
        battle::marshal(state, window, progress, &mut streets.gear);
        // At most a quarter of the existing optional architecture budget.
        let mut dormers = if window.pitch >= 16. { 24 } else { 0 };
        for &b in civ.buildings().iter().filter(|s| window.sees(s.x, s.y)) {
            streets.roofs.insert((b.x, b.y));
            if window.pitch >= 12. && (b.kind == CivicBuildingKind::Hall || b.stage.is_some() || dormers > 0) {
                if let Some(details) = architecture::Detail::at(state, b) {
                    if matches!(details, architecture::Detail::Dormer { .. }) {
                        dormers -= 1;
                    }
                    streets.architecture.insert(building_id(b), details);
                }
            }
        }
        // Crop the carried good from its existing atlas art. A worker with an
        // assigned gathering trip has no payload until delivery actually starts.
        if window.pitch >= 16. {
            let cultures: BTreeMap<_, _> = civ.towns().iter()
                .filter(|_| window.pitch >= 42.)
                .map(|t| (t.id, t.culture)).collect();
            for w in civ
                .workers()
                .iter()
                .filter(|w| w.hp > 0 && window.sees(w.x, w.y))
            {
                if let Some(&culture) = cultures.get(&w.town) {
                    let key = (3u64 << 60) | u64::from(w.id);
                    let marching = streets.gear.contains_key(&key);
                    streets.uniforms.insert(key, super::figures::Look::new(state, w, culture, marching));
                }
                let Some(task) = civ.task(w.id) else { continue };
                let cargo = match task.role {
                    CivicRole::Deliver if task.units > 0 => task.job,
                    // The builder may be approaching the stores, carrying
                    // paid materials or already working on the scaffold.
                    // Show the heavier constituent only while in transit.
                    CivicRole::Build => match civ.build_load(w.id) {
                        Some((wood, stone)) if wood > stone => Job::Fell,
                        Some((_, stone)) if stone > 0 => Job::Quarry,
                        _ => continue,
                    },
                    _ => continue,
                };
                let (goods, crop) = match cargo {
                    Job::Forage => (F::Barley, [6., 3., 23., 13.]),
                    Job::Quarry => (F::StoneWagon, [3., 6., 23., 16.]),
                    Job::Fell => (F::TimberWagon, [3., 7., 23., 16.]),
                    _ => continue,
                };
                streets
                    .gear
                    .entry((3u64 << 60) | u64::from(w.id))
                    .or_insert(Gear::Parcel { goods, crop });
            }
        }
        if window.pitch < 3.5 {
            return streets;
        }
        let mut lanes = BTreeMap::new();
        let mut add = |a: Tile, b: Tile, n: u16, town: Option<u32>| {
            if !window.sees(a.0, a.1) && !window.sees(b.0, b.1) {
                return;
            }
            let land = |(x, y): Tile| {
                state.cell(x, y).filter(|c| {
                    c.material.is_solid()
                        && !c.burning
                        && c.ice_mu == 0
                        && c.water_mu <= 32
                        && c.lava_mu == 0
                        && c.temp_d10 <= 360
                })
            };
            if let (Some(from), Some(to)) = (land(a), land(b)) {
                if from.elevation_cm.abs_diff(to.elevation_cm) <= 145 {
                    join(&mut lanes, a, b, n, town);
                }
            }
        };
        for lane in civ.lanes() {
            add(lane.from, lane.to, lane.passes, Some(lane.town));
        }
        if let Some(traffic) = state.road_trails() {
            for edge in traffic
                .edges()
                .filter(|e| e.passes >= crate::road_art::MIN_TRAFFIC)
            {
                add(edge.from, edge.to, edge.passes, None);
            }
        }
        for (tile, junction) in lanes {
            let wear = 0.17 + f32::from(junction.load.min(12)) * 0.068;
            let stone = junction.works.and_then(|(_, std::cmp::Reverse(id))| {
                civ.towns().get(id.checked_sub(1)? as usize)
                    .filter(|town| town.id == id && town.residents > 0)
                    .map(|town| town.culture)
            });
            let frame = F::ALL[F::Lane1 as usize + junction.mask - 1];
            streets.ground.insert(tile, (frame, wear, stone));
        }
        for f in civ.fields().iter().filter(|s| window.sees(s.x, s.y)) {
            let Some(c) = state.cell(f.x, f.y) else {
                continue;
            };
            if c.burning || c.lava_mu > 0 || c.ice_mu > 0 || c.water_mu > 32 {
                continue;
            }
            let crop = match f.growth {
                0..=8 => F::Furrows,
                _ if c.soil_moisture_mu < 12 && c.vegetation_mu < 5 => F::Wilt,
                growth if civ.dominion_law().is_some() => {
                    use crate::civilizations::CivicCrop;
                    let base = match civ.field_crop(*f) {
                        CivicCrop::Barley => F::Barley20,
                        CivicCrop::Sunflower => F::Sunflower20,
                        CivicCrop::Squash => F::Squash20,
                        CivicCrop::Pea => F::Pea20,
                    };
                    let stage = usize::from((growth / 20).clamp(1, 5) - 1);
                    F::ALL[base as usize + stage]
                }
                9..=68 => F::Sprouts,
                _ => F::Barley,
            };
            streets.ground.insert((f.x, f.y), (crop, 1., None));
        }
        streets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduced_standards_fit_near_capacity_even_if_every_town_needs_trim() {
        for count in [22, 40, 64, 67, 91, 158, 220, 320] {
            let mut packets = 0;
            for id in 0..count {
                let mut seen = false;
                let colors = heraldry(id as u32);
                map_flag(
                    [0., 0.],
                    1.,
                    colors,
                    Some([1.; 3]),
                    320 / count,
                    &mut |_, tint| {
                        packets += 1;
                        seen |= tint[..3] == colors;
                    },
                );
                assert!(seen);
            }
            assert!(packets <= 320);
        }
    }
    #[test]
    fn weapon_is_bound_to_the_marching_actor_and_only_commanders_carry_the_standard() {
        let actor = StudioOverlay {
            frame: F::EmberCitizen,
            motion: Some(F::EmberStride),
            moving: true,
            phase: 1,
            feet: [3.5, 4.2],
            size_tiles: 0.9,
            facing_left: true,
            tint: [1.; 4],
            stable_id: (3u64 << 60) | 72,
        };
        for commander in [false, true] {
            let [shield, banner] = Gear::Infantry {
                commander,
                colors: heraldry(4),
                pose: battle::Pose::default(),
            }
            .layers(actor);
            let shield = shield.unwrap();
            assert_eq!(shield.frame, F::Pike);
            assert_eq!(shield.stable_id, actor.stable_id);
            assert_eq!(shield.feet, actor.feet);
            assert_eq!(shield.facing_left, actor.facing_left);
            assert!(shield.motion.is_none());
            assert_eq!(banner.is_some(), commander);
            if let Some(flag) = banner {
                assert_eq!(flag.frame, F::Standard);
                assert!(flag.feet[1] < actor.feet[1] && flag.feet[0] < actor.feet[0]);
                assert_eq!(flag.tint[..3], heraldry(4));
            }
        }
    }
    #[test]
    fn frontier_overview_and_closeup_preserve_the_journal() {
        use crate::{
            journal::{Command, Journal, Receipt},
            studio::StudioAtlas,
            Preset,
        };
        let side = 256;
        let preset = Preset::Watershed;
        let mut w = World::new_frontier(9181, preset, side).unwrap();
        let mut j = Journal::new_frontier(9181, preset, side).unwrap();
        let (x, y) = (64..192)
            .flat_map(|y| (64..192).map(move |x| (x, y)))
            .find(|&(x, y)| {
                w.cell(x, y).is_some_and(|c| {
                    c.material.is_solid()
                        && c.vegetation_mu >= 60
                        && c.water_mu == 0
                        && c.ice_mu == 0
                        && c.temp_d10 <= 400
                        && !c.burning
                        && c.lava_mu == 0
                })
            })
            .unwrap();
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Verdant
                }
            ),
            Ok(Receipt::Found(_))
        ));
        let before = w.canonical_bytes().unwrap();
        let atlas = StudioAtlas::bake(w.seed()).unwrap();
        let pane = [540, 960];
        let mut cam = Camera::fit(side, pane);
        let is_hall = |q: &eidolith::lumen_aion::LumenQuadInstance| {
            let [l, t, r, b] = atlas.uv(F::LeafHall);
            q.flags == 2
                && (q.u0 - l).abs() < 1e-5
                && (q.u1 - r).abs() < 1e-5
                && (q.v0 - t).abs() < 1e-5
                && (q.v1 - b).abs() < 1e-5
        };
        for span in [256., 72., 14., 4.] {
            cam.focus(side, pane, [x, y], Some(span));
            let f = crate::presentation::styled_frame(&w, &atlas, cam, pane);
            assert_eq!(f.iter().filter(|q| is_hall(q)).count(), 1, "span {span}");
            assert!(f.len() < crate::view::MAX_FRAME_QUADS - 2500);
            assert!(f.iter().all(|q| q.x0 >= 0.
                && q.y0 >= 0.
                && q.x0 < q.x1
                && q.y0 < q.y1
                && q.x1 <= 540.
                && q.y1 <= 960.));
            assert_eq!(f, crate::presentation::styled_frame(&w, &atlas, cam, pane));
        }
        cam.focus(side, pane, [0, 0], Some(8.));
        let away = crate::presentation::styled_frame(&w, &atlas, cam, pane);
        assert!(!away.iter().any(is_hall));
        assert_eq!(before, w.canonical_bytes().unwrap());
    }
    #[test]
    fn lanes_join_real_passages_only_and_reversals_do_not_double_draw() {
        let mut map = BTreeMap::new();
        let a = (32, 20);
        join(&mut map, a, (30, 20), 2, Some(1));
        join(&mut map, a, (33, 21), 4, Some(1));
        join(&mut map, a, (33, 20), 0, Some(1));
        assert!(map.is_empty());
        for b in [(32, 19), (32, 21), (33, 20)] {
            join(&mut map, a, b, 1, Some(5));
            join(&mut map, b, a, 7, Some(3));
        }
        assert_eq!(map.len(), 4);
        assert_eq!((map[&a].mask, map[&a].load), (7, 7));
        let east = (33, 20);
        assert_eq!((map[&east].mask, map[&east].load), (8, 7));
        join(&mut map, a, east, 7, Some(2));
        join(&mut map, a, east, 7, Some(4));
        join(&mut map, east, a, 12, None);
        assert_eq!(map[&a].works, Some((7, std::cmp::Reverse(2))));
        assert_eq!(map[&east].works, map[&a].works);
        assert_eq!(map[&a].load, 12);
    }
    #[test]
    fn distinct_site_stages_occupancy_and_fortification() {
        let mut b = CivicBuilding {
            town: 12,
            x: 4,
            y: 12,
            kind: CivicBuildingKind::Hall,
            stage: None,
            ordinal: 0,
        };
        assert_eq!(roof(b, Culture::Dawnfolk, false, true, 0), F::Ruin);
        assert_eq!(roof(b, Culture::Dawnfolk, true, true, 0), F::Citadel);
        assert_eq!(roof(b, Culture::Verdant, true, false, 0), F::LeafHall);
        b.kind = CivicBuildingKind::House;
        for (stage, frame) in [
            (BuildStage::Foundation, F::StonePad),
            (BuildStage::Framing, F::TimberFrame),
            (BuildStage::Finishing, F::RoofFrame),
        ] {
            b.stage = Some(stage);
            assert_eq!(roof(b, Culture::Stonekin, true, true, 0), frame);
        }
    }
}
