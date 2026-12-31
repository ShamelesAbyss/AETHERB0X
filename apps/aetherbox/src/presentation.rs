//! Shared presentation scene for independent native hosts. No authority or file I/O.
use crate::{studio::StudioAtlas, view::Camera, World};
use eidolith::lumen_aion::LumenQuadInstance;

pub fn styled_frame(
    state: &World,
    studio: &StudioAtlas,
    camera: Camera,
    pane: [u16; 2],
) -> Vec<LumenQuadInstance> {
    world_frame(state, studio, camera, pane, 0, 1.0, None)
}

/// Composition for hosts that explicitly bound scene texture slot 4.
pub fn scene_page_frame(
    state: &World,
    studio: &StudioAtlas,
    page: &crate::studio_species_page::SpeciesPage,
    camera: Camera,
    pane: [u16; 2],
) -> Vec<LumenQuadInstance> {
    world_frame(state, studio, camera, pane, 0, 1.0, Some(page))
}

fn world_frame(
    state: &World,
    studio: &StudioAtlas,
    camera: Camera,
    pane: [u16; 2],
    pressure: u8,
    progress: f32,
    scene_page: Option<&crate::studio_species_page::SpeciesPage>,
) -> Vec<LumenQuadInstance> {
    let mut overlays = visible_overlays(state, camera, pane, progress);
    if scene_page.is_some() {
        overlays.retain(|o| {
            o.stable_id >> 60 != 2
                || !state
                    .civilizations()
                    .towns()
                    .iter()
                    .any(|t| t.residents > 0 && u64::from(t.id) == (o.stable_id & 0xffff_ffff))
        });
    }
    let bridges: Vec<_> = state
        .footbridges()
        .into_iter()
        .flat_map(|table| table.bridges())
        .filter(|bridge| state.bridge_live(**bridge))
        .map(|bridge| crate::footbridge_art::BridgeVisual {
            tile: bridge.spec.wet,
            east_west: bridge.spec.axis == crate::footbridges::BridgeAxis::EastWest,
            degraded: false,
        })
        .collect();
    let mut frame = crate::studio_view::build_studio_frame_with_relief(
        state.side(),
        camera,
        pane,
        Some(studio),
        crate::studio_view::GroundDetail {
            relief: pressure < 2,
            paths: if pressure < 3 {
                state.road_trails()
            } else {
                None
            },
            bridges: &bridges,
        },
        |x, y| state.cell(x, y),
        overlays,
    );
    if let Some(page) = scene_page {
        crate::specimen_gallery::append_architecture(state, page, camera, pane, &mut frame);
        crate::specimen_gallery::append_field(state, page, camera, pane, progress, &mut frame);
    } else {
        append_unbound_specimen_markers(state, camera, pane, &mut frame);
    }
    let weather = state.age().weather();
    if pressure < 3 {
        crate::crop_art::append(state, camera, pane, &mut frame);
    }
    append_mire(state, camera, pane, &mut frame);
    append_runes(state, camera, pane, &mut frame);
    if pressure < 3 {
        if let Some(fronts) = state.skyfronts() {
            crate::atmosphere::append(fronts, state.side(), camera, pane, progress, &mut frame);
        }
    }
    if let Some(storms) = state.tornadoes() {
        for storm in storms.active() {
            crate::tornado_art::append(
                crate::tornado_art::Funnel {
                    center: storm.center,
                    radius: storm.radius,
                    clockwise: storm.spin == crate::gales::Spin::Clockwise,
                    tick: state.tick(),
                    progress,
                },
                camera,
                pane,
                &mut frame,
            );
        }
    }
    if pressure < 4 {
        state.fx().append(
            1,
            state.tick(),
            progress,
            state.side(),
            camera,
            pane,
            crate::view::MAX_FRAME_QUADS,
            &mut frame,
        );
    }
    if pressure < 3 {
        crate::shorecraft::append(
            state.side(),
            camera,
            pane,
            crate::view::MAX_FRAME_QUADS,
            |x, y| state.cell(x, y),
            &mut frame,
        );
    }
    if pressure < 2 {
        crate::actor_traces::append(state, camera, pane, progress, &mut frame);
    }
    if pressure < 4 {
        let start = frame.len();
        crate::waves::append_waves(
            state.side(),
            camera,
            pane,
            ((state.tick() % 8000) as f32 + progress) / 8.0,
            |x, y| state.cell(x, y),
            &mut frame,
        );
        if pressure >= 2 {
            frame.truncate(start + 112);
        }
    }
    if pressure < 3 {
        crate::voyage_wakes::append(state, camera, pane, progress, &mut frame);
    }
    if pressure < 3 {
        crate::caravan_art::append(state, camera, pane, &mut frame);
        append_banners(state, camera, pane, progress, &mut frame);
        append_charters(state, camera, pane, &mut frame);
        append_clouds(state, camera, pane, &mut frame);
    }
    let light = f32::from(weather.daylight_permille) / 1000.0;
    let lit = 0.52 + 0.48 * light;
    for q in &mut frame {
        q.tr *= lit;
        q.tg *= lit;
        q.tb *= 0.58 + 0.42 * light;
        q.br *= lit;
        q.bg *= lit;
        q.bb *= 0.58 + 0.42 * light;
    }
    if pressure < 3
        && weather.fog_permille > 0
        && frame.len() < crate::view::MAX_FRAME_QUADS
        && !pane.contains(&0)
    {
        let a = f32::from(weather.fog_permille) / 1000.0 * 0.23;
        frame.push(LumenQuadInstance {
            x0: 0.0,
            y0: 0.0,
            x1: f32::from(pane[0]),
            y1: f32::from(pane[1]),
            u0: 0.0,
            v0: 0.0,
            u1: 0.0,
            v1: 0.0,
            tr: 0.49,
            tg: 0.61,
            tb: 0.69,
            ta: a * 0.35,
            br: 0.44,
            bg: 0.53,
            bb: 0.60,
            ba: a,
            flags: 0,
        });
    }
    frame
}

fn append_clouds(state: &World, camera: Camera, pane: [u16; 2], out: &mut Vec<LumenQuadInstance>) {
    let Some(fronts) = state.skyfronts() else {
        return;
    };
    let pitch = camera.pitch();
    if pitch < 5.0 || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let [w, h] = pane.map(f32::from);
    for front in fronts.fronts() {
        let (x, y) = front.center;
        let cx = origin[0] + (f32::from(x) + 0.50) * pitch;
        let cy = origin[1] + (f32::from(y) + 0.26) * pitch;
        let span = (pitch * (0.62 + f32::from(front.half_width) * 0.24)).clamp(4.0, 90.0);
        let height = (pitch * 0.111).clamp(1.1, 13.0);
        let rain = front.kind == crate::skyfronts::FrontKind::Rain;
        for i in 0..5 {
            if out.len() >= crate::view::MAX_FRAME_QUADS {
                return;
            }
            let (px, py, radius, depth, color) = if i < 3 {
                let i = i as f32;
                (
                    cx,
                    cy + (i - 1.0) * height,
                    span * (0.9 - (i - 1.0).abs() * 0.22),
                    height,
                    if rain {
                        [0.31, 0.43, 0.56, 0.45]
                    } else {
                        [0.65, 0.77, 0.88, 0.58]
                    },
                )
            } else {
                let q = i as f32 - 3.52;
                (
                    cx + q * span,
                    cy + (1.9 + (state.tick() % 3) as f32 * 0.24) * height,
                    height * 0.31,
                    height * if rain { 1.22 } else { 0.33 },
                    if rain {
                        [0.51, 0.76, 0.92, 0.53]
                    } else {
                        [0.86, 0.92, 1.0, 0.70]
                    },
                )
            };
            let x0 = (px - radius).max(0.0);
            let x1 = (px + radius).min(w);
            let y0 = (py - depth * 0.51).max(0.0);
            let y1 = (py + depth * 0.51).min(h);
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let [r, g, b, a] = color;
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr: r,
                tg: g,
                tb: b,
                ta: a,
                br: r * 0.88,
                bg: g * 0.88,
                bb: b * 0.88,
                ba: a * 0.76,
                flags: 0,
            });
        }
    }
}

/// A restored live specimen still has an inspectable map marker while the
/// host has no valid scene texture for this renderer/surface generation.
fn append_unbound_specimen_markers(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    let Some(field) = state.field() else { return };
    let pitch = camera.pitch();
    if pane.contains(&0) || pitch < 4.0 {
        return;
    }
    let origin = camera.origin(pane);
    let [w, h] = pane.map(f32::from);
    let width = (pitch * 0.15).clamp(1.0, 5.5);
    for actor in field.individuals() {
        let (x, y) = actor.tile();
        let px = origin[0] + (f32::from(x) + 0.5) * pitch;
        let py = origin[1] + (f32::from(y) + 0.5) * pitch;
        let color = match actor.motion() {
            crate::field_specimens::FieldMotion::Rooted => [0.60, 0.82, 0.40],
            crate::field_specimens::FieldMotion::Ground => [0.87, 0.72, 0.43],
            crate::field_specimens::FieldMotion::Water => [0.57, 0.83, 0.91],
        };
        for [l, t, r, b] in [
            [px - width, py - width * 0.36, px + width, py + width * 0.36],
            [px - width * 0.36, py - width, px + width * 0.36, py + width],
        ] {
            if out.len() >= crate::view::MAX_FRAME_QUADS {
                return;
            }
            let (x0, y0, x1, y1) = (l.max(0.0), t.max(0.0), r.min(w), b.min(h));
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let [r, g, b] = color;
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr: r,
                tg: g,
                tb: b,
                ta: 0.90,
                br: r,
                bg: g,
                bb: b,
                ba: 0.78,
                flags: 0,
            });
        }
    }
}

fn append_mire(state: &World, camera: Camera, pane: [u16; 2], out: &mut Vec<LumenQuadInstance>) {
    if pane.contains(&0) || camera.pitch() < 4.0 {
        return;
    }
    let pitch = camera.pitch();
    let origin = camera.origin(pane);
    for ((x, y), charge) in state.mire().cells() {
        if out.len() >= crate::view::MAX_FRAME_QUADS {
            break;
        }
        let alpha = 0.30 + f32::from(charge) / f32::from(crate::aethermire::MAX_CHARGE) * 0.41;
        let (px, py) = (
            origin[0] + f32::from(x) * pitch,
            origin[1] + f32::from(y) * pitch,
        );
        let x0 = (px + pitch * 0.06).max(0.0);
        let y0 = (py + pitch * 0.16).max(0.0);
        let x1 = (px + pitch * 0.94).min(f32::from(pane[0]));
        let y1 = (py + pitch * 0.91).min(f32::from(pane[1]));
        if x0 < x1 && y0 < y1 {
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr: 0.61,
                tg: 0.22,
                tb: 0.88,
                ta: alpha,
                br: 0.27,
                bg: 0.11,
                bb: 0.48,
                ba: 0.8 * alpha,
                flags: 0,
            });
        }
    }
}

fn append_charters(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    let Some(charters) = state.settlers() else {
        return;
    };
    let pitch = camera.pitch();
    if pitch < 6.0 || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let [w, h] = pane.map(f32::from);
    for party in charters.parties() {
        let (x, y) = party.tile();
        let px = origin[0] + (f32::from(x) + 0.5) * pitch;
        let py = origin[1] + (f32::from(y) + 0.5) * pitch;
        let stroke = (pitch * 0.10).clamp(1.0, 5.0);
        let width = (pitch * 0.22).clamp(2.0, 12.0);
        for row in -1i8..=1 {
            if out.len() >= crate::view::MAX_FRAME_QUADS {
                return;
            }
            let wide = if row == 0 { width } else { width * 0.55 };
            let x0 = (px - wide).max(0.0);
            let x1 = (px + wide).min(w);
            let y0 = (py + (f32::from(row) - 0.5) * stroke).max(0.0);
            let y1 = (py + (f32::from(row) + 0.5) * stroke).min(h);
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr: 0.97,
                tg: 0.83,
                tb: 0.50,
                ta: 0.94,
                br: 0.81,
                bg: 0.63,
                bb: 0.33,
                ba: 0.88,
                flags: 0,
            });
        }
    }
}

/// World-space pennants distinguish active civic centers, not every old
/// structure. Their pulse is presentation-only and never changes a save.
fn append_banners(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) {
    let pitch = camera.pitch();
    if pitch < 12.0 || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let max = out
        .len()
        .saturating_add(72)
        .min(crate::view::MAX_FRAME_QUADS);
    let civ = state.civilizations();
    let mut rect = |[l, t, r, b]: [f32; 4], color: [f32; 4]| {
        if out.len() >= max {
            return;
        }
        let x0 = l.max(0.0);
        let y0 = t.max(0.0);
        let x1 = r.min(f32::from(pane[0]));
        let y1 = b.min(f32::from(pane[1]));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let [r, g, b, a] = color;
        out.push(LumenQuadInstance {
            x0,
            y0,
            x1,
            y1,
            u0: 0.0,
            v0: 0.0,
            u1: 0.0,
            v1: 0.0,
            tr: r,
            tg: g,
            tb: b,
            ta: a,
            br: r,
            bg: g,
            bb: b,
            ba: a,
            flags: 0,
        });
    };
    use crate::civilizations::Culture;
    for town in civ.towns().iter().filter(|t| t.residents > 0) {
        if civ.leader(town.id).is_none() {
            continue;
        }
        let [r, g, b] = match town.culture {
            Culture::Dawnfolk => [0.94, 0.66, 0.29],
            Culture::Stonekin => [0.36, 0.70, 0.87],
            Culture::Verdant => [0.30, 0.78, 0.42],
            Culture::Emberborn => [0.84, 0.32, 0.25],
            Culture::Mycelial => [0.71, 0.48, 0.89],
        };
        let period = ((state.tick() + u64::from(town.id) * 13) % 16) as f32 + progress;
        let swing = 1.0 - (period * 0.125 - 1.0).abs();
        let x = origin[0] + (f32::from(town.x) + 0.86) * pitch;
        let y = origin[1] + (f32::from(town.y) - 0.31) * pitch;
        let p = (pitch * 0.060).max(1.0);
        rect([x, y - p, x + p, y + 9.5 * p], [0.31, 0.22, 0.15, 0.97]);
        rect(
            [x - p * 0.3, y - p * 1.2, x + p * 1.35, y + p * 0.3],
            [0.89, 0.72, 0.44, 0.96],
        );
        for row in 0..4 {
            let v = row as f32;
            let flag_end = 6.2 - v * 0.78 + swing * (0.55 + v * 0.18);
            let shade = 0.96 - v * 0.085;
            rect(
                [
                    x + p,
                    y + (0.4 + v) * p,
                    x + p * flag_end,
                    y + (1.4 + v) * p,
                ],
                [r * shade, g * shade, b * shade, 0.93],
            );
        }
    }
}

fn append_runes(state: &World, camera: Camera, pane: [u16; 2], out: &mut Vec<LumenQuadInstance>) {
    let Some(([x0, y0], [w, h])) = state.runes().bounds() else {
        return;
    };
    let pitch = camera.pitch();
    if pitch < 7.0 || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let start = out.len();
    for y in y0..y0 + u16::from(h) {
        for x in x0..x0 + u16::from(w) {
            if out.len() >= crate::view::MAX_FRAME_QUADS || out.len() - start >= 144 {
                return;
            }
            if !state.runes().is_active(x, y) {
                continue;
            }
            let px = origin[0] + (f32::from(x) + 0.5) * pitch;
            let py = origin[1] + (f32::from(y) + 0.52) * pitch;
            let radius = (pitch * 0.23).clamp(1.5, 7.0);
            let (x0, x1) = (
                (px - radius).max(0.0),
                (px + radius).min(f32::from(pane[0])),
            );
            let (y0, y1) = (
                (py - radius).max(0.0),
                (py + radius).min(f32::from(pane[1])),
            );
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.,
                v0: 0.,
                u1: 0.,
                v1: 0.,
                tr: 0.80,
                tg: 0.48,
                tb: 0.99,
                ta: 0.57,
                br: 0.25,
                bg: 0.35,
                bb: 0.71,
                ba: 0.30,
                flags: 0,
            });
        }
    }
}

pub fn scene_overlays(state: &World) -> Vec<crate::studio_view::StudioOverlay> {
    phased_overlays(state, 1.0)
}

fn phased_overlays(state: &World, progress: f32) -> Vec<crate::studio_view::StudioOverlay> {
    use crate::{civilizations::Culture, studio::StudioFrame as F, studio_view::StudioOverlay};
    let civ = state.civilizations();
    let mut overlays = Vec::new();
    let mut add = |frame, x, y, size, tint, stable_id| {
        overlays.push(StudioOverlay {
            frame,
            motion: None,
            moving: false,
            phase: 0,
            feet: [f32::from(x) + 0.5, f32::from(y) + 0.95],
            size_tiles: size,
            facing_left: false,
            tint,
            stable_id,
        })
    };
    for city in civ.towns() {
        let frame = if civ.is_fortified(city.id) {
            F::Fort
        } else if city.houses >= 2 {
            F::Hall
        } else {
            F::Hut
        };
        add(
            frame,
            city.x,
            city.y,
            1.65,
            [1.0, 1.0, 1.0, 1.0],
            (2u64 << 60) | u64::from(city.id),
        );
    }
    for unit in civ.workers() {
        if unit.hp == 0 || civ.voyages().iter().any(|v| v.passenger == unit.id) {
            continue;
        }
        let Some(city) = civ.towns().iter().find(|t| t.id == unit.town) else {
            continue;
        };
        let frame = match city.culture {
            Culture::Dawnfolk => F::Human,
            Culture::Stonekin => F::Dwarf,
            Culture::Verdant => F::Elf,
            Culture::Emberborn => F::Orc,
            Culture::Mycelial => F::Mycelite,
        };
        let id = (3u64 << 60) | u64::from(unit.id);
        let old = state
            .previous_worker_tile(unit.id)
            .unwrap_or((unit.x, unit.y));
        let tick = state.tick();
        let from = crate::motion::MotionObservation {
            id,
            epoch: 0,
            tick: tick.saturating_sub(1),
            tile: [old.0, old.1],
            discontinuity: false,
        };
        let mut track = crate::motion::MotionTrack::new(from);
        track.observe(crate::motion::MotionObservation {
            tick,
            tile: [unit.x, unit.y],
            ..from
        });
        let pose = track.frame(progress, progress >= 1.0);
        overlays.push(StudioOverlay {
            frame,
            motion: frame.citizen_motion(),
            moving: pose.moving,
            phase: pose.phase,
            feet: [pose.feet[0], pose.feet[1] + 0.45],
            size_tiles: 0.90,
            facing_left: pose.facing_left,
            tint: [1.0; 4],
            stable_id: id,
        });
    }
    for voyage in civ.voyages() {
        let (x, y) = voyage.position;
        let (ox, oy) = state.previous_boat_tile(voyage.passenger).unwrap_or((x, y));
        let progress = if x.abs_diff(ox) + y.abs_diff(oy) <= 1 {
            progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let x = f32::from(ox) + (f32::from(x) - f32::from(ox)) * progress;
        let y = f32::from(oy) + (f32::from(y) - f32::from(oy)) * progress;
        overlays.push(StudioOverlay {
            frame: F::Boat,
            motion: None,
            moving: false,
            phase: 0,
            feet: [x + 0.5, y + 0.95],
            size_tiles: 1.25,
            facing_left: voyage.position.0 < ox,
            tint: [1.0; 4],
            stable_id: (5u64 << 60) | u64::from(voyage.passenger),
        });
    }
    for animal in state.bestiary().individuals() {
        let (frame, motion) = F::bestiary(animal.kind);
        let old = state
            .animal_previous_tile(animal.id)
            .unwrap_or((animal.x, animal.y));
        let tick = state.tick();
        let stable_id = (4u64 << 60) | animal.id;
        use crate::motion::{MotionObservation, MotionTrack};
        let previous = MotionObservation {
            id: stable_id,
            epoch: 0,
            tick: tick.saturating_sub(1),
            tile: [old.0, old.1],
            discontinuity: false,
        };
        let mut path = MotionTrack::new(previous);
        path.observe(MotionObservation {
            tick,
            tile: [animal.x, animal.y],
            ..previous
        });
        let p = path.frame(progress, progress >= 1.0);
        let o = animal.organism();
        let vigor = 0.74 + f32::from(animal.health) / u8::MAX as f32 * 0.26;
        let mature_size = (0.87 + 0.15 * o.body_scale).clamp(0.8, 1.4);
        // Ethelia owns the stage; this changes only scale around the same atlas
        // pivot. The actor ID, tile, facing, motion, and adult atlas art stay put.
        use eidolith_ethelia::blueprint::DevelopmentalStage::*;
        let size = mature_size
            * match o.blueprint.stage {
                Hatchling => 0.60,
                Juvenile => 0.76,
                YoungAdult => 0.90,
                _ => 1.0,
            };
        let glow = o.bioluminescence.clamp(0.0, 1.0);
        let sheen = o.iridescence.clamp(0.0, 1.0);
        let surface = [
            vigor,
            (vigor + glow * 0.16).min(1.0),
            (vigor + sheen * 0.19).min(1.0),
        ];
        use crate::bestiary::AfflictionEffect::*;
        let effect_tint = match animal.affliction().map(|a| a.effect) {
            Some(PrismBind) => [0.83, 0.77, 1.0],
            Some(LanternSurge) => [1.0, 0.93, 0.68],
            Some(Wardlight) => [0.86, 1.0, 0.91],
            Some(Dreamhold) => [0.77, 0.85, 1.0],
            _ => [1.0; 3],
        };
        let [red, green, blue] = std::array::from_fn(|i| surface[i] * effect_tint[i]);
        overlays.push(StudioOverlay {
            frame,
            motion: Some(motion),
            moving: p.moving,
            phase: p.phase,
            feet: [p.feet[0], p.feet[1] + 0.45],
            size_tiles: size,
            facing_left: p.facing_left,
            tint: [red, green, blue, 1.0],
            stable_id,
        });
    }
    if let Some(registry) = state.exotics() {
        for a in registry.individuals() {
            let (frame, motion) = F::exotic(a.recipe);
            let tick = state.tick();
            let id = (10u64 << 60) | u64::from(a.id);
            let old = state.exotic_previous_tile(a.id).unwrap_or((a.x, a.y));
            let from = crate::motion::MotionObservation {
                id,
                epoch: 0,
                tick: tick.saturating_sub(1),
                tile: [old.0, old.1],
                discontinuity: false,
            };
            let mut track = crate::motion::MotionTrack::new(from);
            track.observe(crate::motion::MotionObservation {
                tick,
                tile: [a.x, a.y],
                ..from
            });
            let q = track.frame(progress, progress >= 1.0);
            overlays.push(StudioOverlay {
                frame,
                motion: Some(motion),
                moving: q.moving,
                phase: q.phase,
                feet: [q.feet[0], q.feet[1] + 0.45],
                size_tiles: 1.1,
                facing_left: q.facing_left,
                tint: [1.; 4],
                stable_id: id,
            });
        }
    }
    use crate::calamities::CalamityKind;
    use eidolith::boss_engine::BossActionState;
    for encounter in state.calamities().encounters() {
        let boss = &encounter.boss;
        if boss.action_state == BossActionState::Defeated {
            continue;
        }
        let frame = match encounter.kind {
            CalamityKind::Cindercoil => F::Cindercoil,
            CalamityKind::Flintskitter => F::Flintskitter,
        };
        overlays.push(StudioOverlay {
            frame,
            motion: None,
            moving: false,
            phase: 0,
            feet: [boss.x, boss.y + 0.6],
            size_tiles: 2.35,
            facing_left: boss.vx < 0.0,
            tint: [1.0; 4],
            stable_id: (6u64 << 60) | u64::from(boss.id),
        });
        if let Some(chain) = &boss.chain {
            for (i, (&x, &y)) in chain.seg_x.iter().zip(&chain.seg_y).enumerate().skip(1) {
                overlays.push(StudioOverlay {
                    frame: F::Stone,
                    motion: None,
                    moving: false,
                    phase: 0,
                    feet: [x, y + 0.35],
                    size_tiles: 0.68,
                    facing_left: false,
                    tint: [0.69, 0.61, 0.51, 1.0],
                    stable_id: (8u64 << 60) | (u64::from(boss.id) << 8) | i as u64,
                });
            }
        }
    }
    for shot in state.calamities().projectiles() {
        overlays.push(StudioOverlay {
            frame: F::CalamityGlint,
            motion: None,
            moving: false,
            phase: 0,
            feet: [shot.x, shot.y],
            size_tiles: (shot.radius * 2.8).clamp(0.36, 0.78),
            facing_left: shot.vx < 0.0,
            tint: [1.0; 4],
            stable_id: (7u64 << 60) | u64::from(shot.handle.index),
        });
    }
    overlays
}

fn visible_overlays(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
) -> Vec<crate::studio_view::StudioOverlay> {
    use crate::{studio::StudioFrame, studio_view::StudioOverlay};
    let mut out = phased_overlays(state, progress);
    let Some(population) = state.population() else {
        return out;
    };
    let pitch = camera.pitch();
    if pitch < 7.0 || pane.contains(&0) {
        return out;
    }
    let origin = camera.origin(pane);
    let axis = |i: usize| {
        let max_tile = f32::from(state.side() - 1);
        let a = ((-origin[i] / pitch).floor() - 1.0).clamp(0.0, max_tile) as u16;
        let b =
            (((f32::from(pane[i]) - origin[i]) / pitch).ceil() + 1.0).clamp(0.0, max_tile) as u16;
        (a, b)
    };
    let (a, b) = axis(0);
    let (c, d) = axis(1);
    let mut offers = 0;
    for ry in (c / 16) as u8..=(d / 16) as u8 {
        for rx in (a / 16) as u8..=(b / 16) as u8 {
            let Some(actors) = population.region_actors(rx, ry) else {
                continue;
            };
            let density_limit = 24 + if pitch >= 20.0 { 56 } else { 0 };
            for actor in actors
                .filter(|actor| (a..=b).contains(&actor.x) && (c..=d).contains(&actor.y))
                .take(density_limit)
            {
                let (frame, _) = StudioFrame::bestiary(actor.kind);
                out.push(StudioOverlay {
                    frame,
                    motion: None,
                    moving: false,
                    phase: 0,
                    feet: [
                        f32::from(actor.x) + 0.25 + (actor.id % 3) as f32 * 0.25,
                        f32::from(actor.y) + 0.8,
                    ],
                    size_tiles: 0.72,
                    facing_left: false,
                    tint: [1.0; 4],
                    stable_id: (9u64 << 60) | u64::from(actor.id),
                });
                offers += 1;
                if offers >= 256 {
                    return out;
                }
            }
        }
    }
    out
}

/// Shared in-game overlay state. Gameplay mutations go through the same journal
/// as the scripted/headless host, so menu actions survive save/reopen.
pub struct WorldUi {
    hud: crate::hud::Hud,
    paused: bool,
    layer: crate::political::PoliticalLayer,
    selected_town: Option<u32>,
    selected_boss: Option<u32>,
    scene_page_ready: bool,
    frame_cpu_us: Option<u64>,
    start: std::time::Instant,
    last_tick: u64,
    last_tick_at: std::time::Instant,
    segment_s: f32,
}

impl Default for WorldUi {
    fn default() -> Self {
        Self {
            hud: crate::hud::Hud::default(),
            paused: true,
            layer: crate::political::PoliticalLayer::Off,
            selected_town: None,
            selected_boss: None,
            scene_page_ready: false,
            frame_cpu_us: None,
            start: std::time::Instant::now(),
            last_tick: 0,
            last_tick_at: std::time::Instant::now(),
            segment_s: 0.0,
        }
    }
}

/// Explicit allow-list for repeatable, world-coordinate brush strokes.
/// A single-shot power, actor action, or inspector tap is never a paint tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintSelection {
    Paint(eidolith::entropy::EntropyMaterial),
    Biome(crate::biome_brush::Profile),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Tap {
    Consumed,
    Outside,
    Inspected(u16, u16),
    Action(crate::journal::Receipt),
    Paused(bool),
    Stepped,
    ReplayCapped,
}

impl WorldUi {
    pub fn paint_selection(&self) -> Option<PaintSelection> {
        match self.hud.selected() {
            crate::hud::Action::Paint(material) => Some(PaintSelection::Paint(material)),
            crate::hud::Action::Biome(profile) => Some(PaintSelection::Biome(profile)),
            _ => None,
        }
    }

    /// Read-only screen-space pick. The same HUD backing that intercepts a
    /// tap also blocks brush capture, even between its actionable buttons.
    pub fn paint_gesture_pick(
        &self,
        state: &World,
        camera: Camera,
        pane: [u16; 2],
        point: [f32; 2],
    ) -> Option<(PaintSelection, [u16; 2])> {
        let selection = self.paint_selection()?;
        if self.hud.captures_point(pane, point) {
            return None;
        }
        let tile = camera.hit(state.side(), pane, point)?;
        Some((selection, tile))
    }

    /// Validate the entire finite viewport segment rather than its sample
    /// endpoints, so sparse MOVE events cannot jump across the toolbar.
    pub fn paint_gesture_segment_clear(
        &self,
        pane: [u16; 2],
        from: [f32; 2],
        to: [f32; 2],
    ) -> bool {
        let in_viewport = |point: [f32; 2]| {
            (0..2).all(|axis| (0.0..f32::from(pane[axis])).contains(&point[axis]))
        };
        in_viewport(from) && in_viewport(to) && !self.hud.intersects_segment(pane, from, to)
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.hud.set_paused(paused);
    }

    /// The host owns texture upload and visibility proof for the current renderer.
    pub fn set_scene_page_ready(&mut self, ready: bool) {
        self.scene_page_ready = ready && crate::specimen_gallery::cached_page().is_some();
        self.hud.set_scene_page_ready(self.scene_page_ready);
    }

    pub fn set_layer(&mut self, layer: crate::political::PoliticalLayer) {
        self.layer = layer;
    }

    pub fn frame(
        &self,
        state: &World,
        studio: &StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
    ) -> Vec<LumenQuadInstance> {
        self.frame_with_pressure(state, studio, camera, pane, 0, 1.0)
    }

    pub fn frame_budgeted(
        &mut self,
        state: &mut World,
        studio: &StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
    ) -> Vec<LumenQuadInstance> {
        use eidolith::aegis_governor::HostTelemetryInput;
        let before = std::time::Instant::now();
        let us = before
            .duration_since(self.start)
            .as_micros()
            .min(u128::from(u64::MAX)) as u64;
        let host = HostTelemetryInput {
            timestamp_us: us,
            cpu_time_us: self.frame_cpu_us,
            display_size: Some((u32::from(pane[0]), u32::from(pane[1]))),
            ..Default::default()
        };
        let decision = state.presentation_budget(us, Some(host));
        if state.tick() != self.last_tick {
            self.segment_s = if state.tick() == self.last_tick.saturating_add(1) && !self.paused {
                before
                    .duration_since(self.last_tick_at)
                    .as_secs_f32()
                    .clamp(0.016, 0.25)
            } else {
                0.0
            };
            self.last_tick = state.tick();
            self.last_tick_at = before;
        }
        let progress = if self.paused || self.segment_s <= 0.0 {
            1.0
        } else {
            (before.duration_since(self.last_tick_at).as_secs_f32() / self.segment_s)
                .clamp(0.0, 1.0)
        };
        let result = self.frame_with_pressure(
            state,
            studio,
            camera,
            pane,
            decision.pressure_level,
            progress,
        );
        self.frame_cpu_us = Some(before.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
        result
    }

    fn frame_with_pressure(
        &self,
        state: &World,
        studio: &StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
        pressure: u8,
        progress: f32,
    ) -> Vec<LumenQuadInstance> {
        let page = self
            .scene_page_ready
            .then(crate::specimen_gallery::cached_page)
            .flatten();
        let mut quads = world_frame(state, studio, camera, pane, pressure, progress, page);
        // Reserve a bounded tail for menu labels even when overview detail is saturated.
        quads.truncate(crate::view::MAX_FRAME_QUADS.saturating_sub(2500));
        let pending_town = self.hud.naval_origin().or(self.hud.diplomacy_origin());
        crate::political::append_politics(
            if pending_town.is_some() && self.layer == crate::political::PoliticalLayer::Off {
                crate::political::PoliticalLayer::Combined
            } else {
                self.layer
            },
            pending_town.or(self.selected_town),
            state.civilizations(),
            state.side(),
            camera,
            pane,
            crate::view::MAX_FRAME_QUADS.saturating_sub(2000),
            &mut quads,
        );
        let mut hud = self.hud;
        hud.set_age_cycle_enabled(state.age_cycle().is_some());
        hud.build(pane, state.age(), &mut quads);
        quads.truncate(crate::view::MAX_FRAME_QUADS);
        quads
    }

    pub fn tap(
        &mut self,
        state: &mut World,
        journal: &mut crate::journal::Journal,
        camera: Camera,
        pane: [u16; 2],
        point: [f32; 2],
    ) -> Result<Tap, crate::journal::JournalError> {
        use crate::{
            hud::{Action, HudCommand, HudHit},
            journal::Command,
        };
        match self.hud.tap(pane, point[0], point[1]) {
            HudHit::Consumed => return Ok(Tap::Consumed),
            HudHit::Command(HudCommand::Step) => {
                if journal.replay_ticks_remaining() == 0 {
                    return Ok(Tap::ReplayCapped);
                }
                journal.advance(state)?;
                return Ok(Tap::Stepped);
            }
            HudHit::Command(HudCommand::TogglePause) => {
                self.set_paused(!self.paused);
                return Ok(Tap::Paused(self.paused));
            }
            HudHit::Command(HudCommand::ToggleAgeCycle) => {
                let enabled = state.age_cycle().is_none();
                let receipt = journal.commit(state, Command::AgeCycle(enabled))?;
                self.hud.set_age_cycle_enabled(state.age_cycle().is_some());
                return Ok(Tap::Action(receipt));
            }
            HudHit::Command(HudCommand::SetAge(age)) => {
                return Ok(Tap::Action(journal.commit(state, Command::Age(age))?))
            }
            HudHit::Outside => {}
        }
        let Some([x, y]) = camera.hit(state.side(), pane, point) else {
            return Ok(Tap::Outside);
        };
        let action = match self.hud.selected() {
            Action::Inspect => {
                self.selected_boss = crate::hud::drive_target(state, x, y);
                self.selected_town = crate::political::select_town(
                    state.civilizations(),
                    state.side(),
                    camera,
                    pane,
                    point,
                )
                .map(|a| a.id);
                return Ok(Tap::Inspected(x, y));
            }
            Action::StarfallScatter => Command::StarfallScatter {
                x,
                y,
                brush: self.hud.scatter_brush(),
            },
            Action::Power(power) => Command::Power {
                x,
                y,
                power,
                direction: self.hud.direction(),
                brush: self.hud.brush(),
            },
            Action::Paint(material) => Command::Terrain {
                x,
                y,
                tool: crate::Tool::Paint(material),
            },
            Action::Breed => {
                let Some([parent_a, parent_b]) = self.hud.breeding_tap(state, x, y) else {
                    return Ok(Tap::Consumed);
                };
                let receipt = journal.commit(
                    state,
                    Command::Breed {
                        x,
                        y,
                        parent_a,
                        parent_b,
                    },
                );
                if receipt.is_ok() {
                    self.hud.finish_breeding();
                } else {
                    self.hud.breeding_nursery_rejected();
                }
                return receipt.map(Tap::Action);
            }
            Action::Spawn(kind) => Command::Spawn { x, y, kind },
            Action::DeployField(choice) => {
                if !self.scene_page_ready {
                    return Ok(Tap::Outside);
                }
                Command::DeploySpecimen {
                    x,
                    y,
                    entry: choice.entry(),
                    stage: choice.stage(),
                    design: choice.design(state.seed(), state.tick(), x, y),
                }
            }
            Action::SpawnExotic(recipe) => Command::SpawnExotic { recipe, x, y },
            Action::Uplift => {
                let Some(id) = crate::hud::uplift_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Uplift { id, x, y }
            }
            Action::Rune(rule, stamp) => {
                let Some((origin, size)) = crate::hud::rune_window(state.side(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::SeedRunes {
                    origin,
                    size,
                    rule,
                    stamp,
                }
            }
            Action::ClearRune => Command::ClearRunes,
            Action::Biome(profile) => Command::Biome { x, y, profile },
            Action::Gale(spin) => Command::Gale {
                x,
                y,
                radius: self.hud.gale_radius(),
                spin,
            },
            Action::Tornado(spin) => Command::Tornado(self.hud.tornado_spec(x, y, spin)),
            Action::Skyfront(kind) => Command::Skyfront(self.hud.skyfront_spec(x, y, kind)),
            Action::TideCall => Command::Tide(self.hud.tide_spec(x, y)),
            Action::Aethermire => Command::Aethermire { x, y },
            Action::ShepherdPull => Command::ShepherdPull { x, y },
            Action::RuneOfChance => Command::RuneOfChance { x, y },
            Action::Diplomacy(_) => {
                use crate::hud::DiplomacyTap;
                return match self.hud.diplomacy_tap(state, x, y) {
                    DiplomacyTap::Inactive | DiplomacyTap::MissingTown => Ok(Tap::Outside),
                    DiplomacyTap::Origin(_) => Ok(Tap::Consumed),
                    DiplomacyTap::Destination { decree, a, b } => {
                        let receipt =
                            journal.commit(state, Command::Decree { a, b, kind: decree })?;
                        self.hud.finish_diplomacy();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::Caravan => {
                use crate::hud::CaravanTap;
                return match self.hud.caravan_tap(state, x, y) {
                    CaravanTap::Inactive | CaravanTap::MissingTown => Ok(Tap::Outside),
                    CaravanTap::Origin(_) => Ok(Tap::Consumed),
                    CaravanTap::Destination {
                        origin,
                        destination,
                    } => {
                        let receipt = journal.commit(
                            state,
                            Command::LandCaravan {
                                origin,
                                destination,
                            },
                        )?;
                        self.hud.finish_naval();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::BuildFootbridge(_) => {
                let Some(spec) = self.hud.footbridge_spec(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::BuildFootbridge(spec)
            }
            Action::BridgeCaravan => {
                use crate::hud::BridgeCaravanTap;
                return match self.hud.bridge_caravan_tap(state, x, y) {
                    BridgeCaravanTap::Inactive
                    | BridgeCaravanTap::MissingBridge
                    | BridgeCaravanTap::MissingTown => Ok(Tap::Outside),
                    BridgeCaravanTap::Bridge(_) | BridgeCaravanTap::Origin(_) => Ok(Tap::Consumed),
                    BridgeCaravanTap::Destination {
                        origin,
                        destination,
                        bridge,
                    } => {
                        let receipt = journal.commit(
                            state,
                            Command::BridgeCaravan {
                                origin,
                                destination,
                                bridge,
                            },
                        )?;
                        self.hud.finish_bridge_caravan();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::RecallCaravan => {
                let Some(id) = crate::hud::caravan_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::CancelLandCaravan(id)
            }
            Action::Naval(_) => {
                use crate::{civilizations::VoyagePurpose, hud::NavalTap};
                return match self.hud.naval_tap(state, x, y) {
                    NavalTap::Inactive | NavalTap::MissingTown => Ok(Tap::Outside),
                    NavalTap::Origin(_) => Ok(Tap::Consumed),
                    NavalTap::Destination {
                        purpose,
                        origin,
                        destination,
                    } => {
                        let command = match purpose {
                            VoyagePurpose::Migration => Command::Voyage {
                                origin,
                                destination,
                            },
                            VoyagePurpose::Raid => Command::Raid {
                                origin,
                                destination,
                            },
                            VoyagePurpose::Supply => Command::Supply {
                                origin,
                                destination,
                            },
                        };
                        let receipt = journal.commit(state, command)?;
                        self.hud.finish_naval();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::SendSettlers(culture) => Command::SendSettlers { x, y, culture },
            Action::Fortify => {
                let Some(town) = crate::hud::town_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Fortify(town)
            }
            Action::PlantCrop => {
                let Some(town) = crate::hud::crop_town_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::PlantCrop { town, x, y }
            }
            Action::HarvestCrop => {
                let Some(id) = crate::hud::crop_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::HarvestCrop(id)
            }
            Action::Found(culture) => Command::Found { x, y, culture },
            Action::Summon(kind) => Command::Summon { kind, x, y },
            Action::Ward => {
                let Some(id) = crate::hud::ward_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Ward { id, x, y }
            }
            Action::Drive => {
                if let Some(id) = crate::hud::drive_target(state, x, y) {
                    self.selected_boss = Some(id);
                    Command::DriveCalamity { id, dx: 0, dy: 0 }
                } else {
                    let Some(id) = self.selected_boss else {
                        return Ok(Tap::Outside);
                    };
                    let Some(boss) = state
                        .calamities()
                        .encounters()
                        .iter()
                        .find(|c| c.boss.id == id)
                        .map(|c| &c.boss)
                    else {
                        return Ok(Tap::Outside);
                    };
                    let (dx, dy) = (
                        i32::from(x) - boss.x.floor() as i32,
                        i32::from(y) - boss.y.floor() as i32,
                    );
                    if dx.abs() > 2 || dy.abs() > 2 {
                        return Ok(Tap::Outside);
                    }
                    Command::DriveCalamity {
                        id,
                        dx: dx.signum() as i8,
                        dy: dy.signum() as i8,
                    }
                }
            }
            Action::ReleaseControl => {
                let Some(id) = self
                    .selected_boss
                    .or_else(|| crate::hud::drive_target(state, x, y))
                else {
                    return Ok(Tap::Outside);
                };
                Command::ReleaseCalamity { id }
            }
            Action::EditTrait(slot) => {
                let Some(id) = crate::hud::creature_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Trait {
                    id,
                    slot: slot as u8,
                    value_permille: self.hud.trait_value_permille(),
                }
            }
            Action::Afflict(effect) => {
                let Some(id) = crate::hud::creature_target(state, x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Affliction { id, effect }
            }
        };
        Ok(Tap::Action(journal.commit(state, action)?))
    }
}

#[cfg(test)]
mod citizen_projection_tests {
    use super::*;
    #[test]
    fn gesture_picks_only_paint_and_biome_and_never_captures_hud_backing() {
        use crate::{biome_brush::Profile, hud::Action, Preset};
        use eidolith::entropy::EntropyMaterial;
        let world = World::new(17, Preset::BoxWorld, 32).unwrap();
        let before = world.canonical_bytes().unwrap();
        let mut ui = WorldUi::default();
        for pane in [[420, 390], [2152, 2076], [1080, 2320]] {
            let camera = Camera::fit(world.side(), pane);
            let origin = camera.origin(pane);
            let surface = [
                origin[0] + camera.pitch() * 4.5,
                origin[1] + camera.pitch() * 1.5,
            ];
            let backing = [f32::from(pane[0]) / 2.0, f32::from(pane[1]) - 10.0];
            assert!(ui.hud.captures_point(pane, backing));
            assert!(!ui.hud.captures_point(pane, surface));
            for action in [
                Action::Inspect,
                Action::StarfallScatter,
                Action::ShepherdPull,
            ] {
                ui.hud.select_for_pick_test(action);
                assert_eq!(ui.paint_selection(), None);
                assert_eq!(ui.paint_gesture_pick(&world, camera, pane, surface), None);
            }
            for (action, expect) in [
                (
                    Action::Paint(EntropyMaterial::Soil),
                    PaintSelection::Paint(EntropyMaterial::Soil),
                ),
                (
                    Action::Biome(Profile::Tidemark),
                    PaintSelection::Biome(Profile::Tidemark),
                ),
            ] {
                ui.hud.select_for_pick_test(action);
                assert_eq!(ui.paint_selection(), Some(expect));
                assert_eq!(
                    ui.paint_gesture_pick(&world, camera, pane, surface),
                    Some((expect, [4, 1]))
                );
                assert_eq!(ui.paint_gesture_pick(&world, camera, pane, backing), None);
                assert_eq!(
                    ui.paint_gesture_pick(&world, camera, pane, [f32::NAN, 0.0]),
                    None
                );
                assert_eq!(
                    ui.paint_gesture_pick(&world, camera, pane, [-1.0, 0.0]),
                    None
                );
            }
        }
        let wide = [2300, 1200];
        let inside = [0.0, 1190.0];
        let opposite = [2299.0, 1190.0];
        assert!(!ui.hud.captures_point(wide, inside));
        assert!(!ui.hud.captures_point(wide, opposite));
        assert!(!ui.paint_gesture_segment_clear(wide, inside, opposite));
        assert!(!ui.paint_gesture_segment_clear(wide, opposite, inside));
        assert!(ui.paint_gesture_segment_clear(wide, [0.0, 5.0], [2299.0, 5.0]));
        assert!(!ui.paint_gesture_segment_clear(wide, inside, [f32::INFINITY, 0.0]));
        assert_eq!(world.canonical_bytes().unwrap(), before);
    }

    #[test]
    fn real_harbor_worker_uses_motion_between_authoritative_tiles_and_pause_stays_still() {
        let (mut journal, mut world) = crate::harbor_pact::prepare().unwrap();
        let mut observed = false;
        for _ in 0..8 {
            journal.advance(&mut world).unwrap();
            let Some((worker, from)) = world.civilizations().workers().iter().find_map(|worker| {
                let old = world.previous_worker_tile(worker.id)?;
                let dx = old.0.abs_diff(worker.x);
                let dy = old.1.abs_diff(worker.y);
                (worker.hp > 0 && dx <= 1 && dy <= 1 && dx + dy > 0).then_some((worker, old))
            }) else {
                continue;
            };
            let identity = (3u64 << 60) | u64::from(worker.id);
            let before = world.canonical_bytes().unwrap();
            let mid = phased_overlays(&world, 0.5)
                .into_iter()
                .find(|o| o.stable_id == identity)
                .unwrap();
            let stopped = scene_overlays(&world)
                .into_iter()
                .find(|o| o.stable_id == identity)
                .unwrap();
            assert!(mid.moving && mid.motion.is_some_and(|m| m != mid.frame));
            assert!(!stopped.moving);
            assert_eq!(
                stopped.feet,
                [f32::from(worker.x) + 0.5, f32::from(worker.y) + 0.95]
            );
            assert_eq!(
                mid.feet,
                [
                    (f32::from(from.0) + f32::from(worker.x)) * 0.5 + 0.5,
                    (f32::from(from.1) + f32::from(worker.y)) * 0.5 + 0.95
                ]
            );
            assert_eq!(mid.facing_left, worker.x < from.0);
            assert_eq!(world.canonical_bytes().unwrap(), before);
            observed = true;
            break;
        }
        assert!(observed);
    }
}

#[cfg(test)]
mod breeding_tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        journal::{Command, Journal, Receipt},
        Preset,
    };
    use eidolith_ethelia::blueprint::DevelopmentalStage;

    #[test]
    fn native_pairing_taps_cancel_recheck_current_positions_and_commit_exact_lineage() {
        let (seed, side, preset) = (9181, 32, Preset::Continents);
        let mut world = World::new(seed, preset, side).unwrap();
        let mut journal = Journal::new(seed, preset, side).unwrap();
        let kind = Kind::AetherDrift;
        let (x, y) = (1..12)
            .flat_map(|y| (1..13).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x + 2, y), (x, y + 1), (x, y + 2)]
                    .into_iter()
                    .all(|(x, y)| world.cell(x, y).is_some_and(|cell| kind.suitable(cell)))
            })
            .unwrap();
        let mut spawn = |x, y| {
            let Receipt::Spawn(id) = journal
                .commit(&mut world, Command::Spawn { x, y, kind })
                .unwrap()
            else {
                panic!("missing native actor");
            };
            id
        };
        let (a, b) = (spawn(x, y), spawn(x + 1, y));
        assert_ne!(spawn(x, y + 2), spawn(x, y + 2));
        let pane = [640, 640];
        let camera = Camera::fit(side, pane);
        let mut ui = WorldUi::default();
        let mut menu = None;
        for _ in 0..8 {
            let (point, is_tool) = ui.hud.breeding_test_control(pane);
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, point)
                    .unwrap(),
                Tap::Consumed
            );
            if is_tool {
                menu = Some(point);
                break;
            }
        }
        let menu = menu.expect("reachable Life control");
        let tile = |x, y| [f32::from(x) * 20.0 + 10.0, f32::from(y) * 20.0 + 10.0];
        let original = journal.encode();
        let initial_state = world.canonical_bytes().unwrap();

        // Invalid stacked tile and retap cancellation do not stage a parent.
        for point in [tile(x, y + 2), tile(x, y), menu, tile(x, y + 1)] {
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, point)
                    .unwrap(),
                Tap::Consumed
            );
        }
        // No accidental retained parent: these are two actual parent picks.
        for point in [tile(x, y), tile(x, y), tile(x + 1, y)] {
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, point)
                    .unwrap(),
                Tap::Consumed
            );
        }
        assert_eq!(journal.encode(), original);
        assert_eq!(world.canonical_bytes().unwrap(), initial_state);

        journal
            .commit(&mut world, Command::Relocate { id: b, x: x + 2, y })
            .unwrap();
        let moved_bytes = journal.encode();
        let moved_state = world.canonical_bytes().unwrap();
        assert!(ui
            .tap(&mut world, &mut journal, camera, pane, tile(x, y + 1))
            .is_err());
        assert_eq!(journal.encode(), moved_bytes);
        assert_eq!(world.canonical_bytes().unwrap(), moved_state);
        journal
            .commit(&mut world, Command::Relocate { id: b, x: x + 1, y })
            .unwrap();
        let Tap::Action(Receipt::Breed(child)) = ui
            .tap(&mut world, &mut journal, camera, pane, tile(x, y + 1))
            .unwrap()
        else {
            panic!("expected accepted native breed");
        };
        let bp = |id| &world.bestiary().get(id).unwrap().organism().blueprint;
        assert_eq!(bp(child).stage, DevelopmentalStage::Hatchling);
        assert_eq!(bp(child).genome.parent_a, Some(bp(a).genome.lineage_id));
        assert_eq!(bp(child).genome.parent_b, Some(bp(b).genome.lineage_id));
        let final_bytes = journal.encode();
        let (copy, cold) = Journal::reopen(&final_bytes).unwrap();
        assert_eq!(copy.encode(), final_bytes);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }
}

#[cfg(test)]
mod wildlife_scale_tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        journal::{Command, Journal, Receipt},
        studio::StudioFrame,
        Preset,
    };
    use eidolith_ethelia::blueprint::DevelopmentalStage;

    #[test]
    fn real_hatchling_adds_one_smaller_anchored_quad_without_changing_adults() {
        let (seed, side, preset) = (9181, 64, Preset::Continents);
        let kind = Kind::AetherDrift;
        let mut world = World::new(seed, preset, side).unwrap();
        let mut log = Journal::new(seed, preset, side).unwrap();
        let (x, y) = (22, 22);
        let mut spawn = |x, y| {
            let Receipt::Spawn(id) = log
                .commit(&mut world, Command::Spawn { x, y, kind })
                .unwrap()
            else {
                panic!("requested native parent")
            };
            id
        };
        let (a, b) = (spawn(x, y), spawn(x + 1, y));
        let stage =
            |world: &World, id| world.bestiary().get(id).unwrap().organism().blueprint.stage;
        assert_eq!(stage(&world, a), DevelopmentalStage::MatureAdult);
        assert_eq!(stage(&world, b), DevelopmentalStage::MatureAdult);
        let pane = [512, 512];
        let camera = Camera::fit(side, pane);
        let atlas = StudioAtlas::bake(seed).unwrap();
        let before = styled_frame(&world, &atlas, camera, pane);
        let Receipt::Breed(child) = log
            .commit(
                &mut world,
                Command::Breed {
                    x,
                    y: y + 1,
                    parent_a: a,
                    parent_b: b,
                },
            )
            .unwrap()
        else {
            panic!("requested native hatchling")
        };
        assert_eq!(stage(&world, child), DevelopmentalStage::Hatchling);
        let save = world.canonical_bytes().unwrap();
        let after = styled_frame(&world, &atlas, camera, pane);
        let added: Vec<_> = after.iter().filter(|q| !before.contains(q)).collect();
        assert_eq!(after.len(), before.len() + 1);
        assert!(before.iter().all(|q| after.contains(q)));
        assert_eq!(added.len(), 1);
        let q = added[0];
        let key = StudioFrame::bestiary(kind).0;
        assert_eq!(q.flags, 2);
        assert_eq!([q.u0, q.v0, q.u1, q.v1], atlas.uv(key));
        let [px, py] = atlas.pivot(key).map(|v| v / 32.0);
        let width = q.x1 - q.x0;
        let height = q.y1 - q.y0;
        let [ox, oy] = camera.origin(pane);
        let pitch = camera.pitch();
        assert!((q.x0 + px * width - (ox + (f32::from(x) + 0.5) * pitch)).abs() < 0.001);
        assert!((q.y0 + py * height - (oy + (f32::from(y + 1) + 0.95) * pitch)).abs() < 0.001);
        let before_widths: Vec<_> = before
            .iter()
            .filter(|q| q.flags == 2 && [q.u0, q.v0, q.u1, q.v1] == atlas.uv(key))
            .map(|q| q.x1 - q.x0)
            .collect();
        assert_eq!(before_widths.len(), 2);
        assert!(before_widths.into_iter().all(|adult| width < adult * 0.82));
        assert_eq!(world.canonical_bytes().unwrap(), save);
    }
}
