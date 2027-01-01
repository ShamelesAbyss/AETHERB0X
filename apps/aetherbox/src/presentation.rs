//! Shared presentation scene for independent native hosts. No authority or file I/O.
use crate::{studio::StudioAtlas, view::Camera, World};
use eidolith::lumen_aion::LumenQuadInstance;

mod follow;
mod founding;
mod weather;
mod chart;
pub(crate) mod architecture;
pub(crate) mod battle;
pub(crate) mod bloom;
pub use bloom::garden_view;
pub mod harvest;
pub(crate) mod countryside;
mod doorsteps;
mod herds;
pub(crate) mod figures;
mod monsters;
#[cfg(test)]
mod proof;
pub(crate) mod settlement;
pub(crate) mod woodcut;

/// Strictly display-only atmospheric palette for each World Age.
/// Never alters authoritative ENTROPY cells or canonical save bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgeVisual {
    pub rgb_scale: [f32; 3],
    pub veil_rgba: [f32; 4],
    pub mote_rgba: [f32; 4],
    pub mote_count: u8,
}

pub fn age_visual(age: crate::powers::Age) -> AgeVisual {
    use crate::powers::Age;
    match age {
        Age::Stillglass => AgeVisual {
            rgb_scale: [1.0, 1.0, 1.0],
            veil_rgba: [0.0, 0.0, 0.0, 0.0],
            mote_rgba: [1.0, 1.0, 1.0, 0.0],
            mote_count: 0,
        },
        Age::Veilrain => AgeVisual {
            rgb_scale: [0.88, 0.94, 1.04],
            veil_rgba: [0.36, 0.52, 0.72, 0.14],
            mote_rgba: [0.68, 0.84, 0.98, 0.42],
            mote_count: 14,
        },
        Age::Amberwane => AgeVisual {
            rgb_scale: [1.08, 0.97, 0.80],
            veil_rgba: [0.85, 0.56, 0.22, 0.11],
            mote_rgba: [1.0, 0.78, 0.36, 0.38],
            mote_count: 10,
        },
        Age::Frostveil => AgeVisual {
            rgb_scale: [0.82, 0.95, 1.12],
            veil_rgba: [0.62, 0.82, 0.98, 0.22],
            mote_rgba: [0.88, 0.96, 1.0, 0.56],
            mote_count: 18,
        },
        Age::Dusktide => AgeVisual {
            rgb_scale: [0.78, 0.80, 1.05],
            veil_rgba: [0.18, 0.19, 0.46, 0.20],
            mote_rgba: [0.74, 0.76, 1.0, 0.36],
            mote_count: 12,
        },
        Age::Seedtide => AgeVisual {
            rgb_scale: [0.95, 1.06, 0.90],
            veil_rgba: [0.46, 0.74, 0.40, 0.10],
            mote_rgba: [0.82, 0.97, 0.56, 0.44],
            mote_count: 12,
        },
        Age::Siltchorus => AgeVisual {
            rgb_scale: [1.02, 0.94, 0.82],
            veil_rgba: [0.66, 0.54, 0.36, 0.16],
            mote_rgba: [0.84, 0.72, 0.52, 0.36],
            mote_count: 14,
        },
        Age::Masonlight => AgeVisual {
            rgb_scale: [1.05, 1.04, 1.02],
            veil_rgba: [0.92, 0.90, 0.84, 0.08],
            mote_rgba: [1.0, 0.98, 0.92, 0.28],
            mote_count: 6,
        },
        Age::Hushfall => AgeVisual {
            rgb_scale: [0.86, 0.90, 0.94],
            veil_rgba: [0.58, 0.64, 0.70, 0.22],
            mote_rgba: [0.84, 0.88, 0.92, 0.34],
            mote_count: 10,
        },
        Age::Thawreach => AgeVisual {
            rgb_scale: [1.07, 1.01, 0.88],
            veil_rgba: [0.86, 0.76, 0.44, 0.12],
            mote_rgba: [0.98, 0.92, 0.66, 0.40],
            mote_count: 10,
        },
    }
}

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
    world_frame_with_facing(
        state, studio, camera, pane, pressure, progress, scene_page, None, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn world_frame_with_facing(
    state: &World,
    studio: &StudioAtlas,
    camera: Camera,
    pane: [u16; 2],
    pressure: u8,
    progress: f32,
    scene_page: Option<&crate::studio_species_page::SpeciesPage>,
    animal_facing: Option<&std::collections::BTreeMap<u64, bool>>,
    exotic_facing: Option<&std::collections::BTreeMap<u32, bool>>,
) -> Vec<LumenQuadInstance> {
    let mut overlays =
        visible_overlays_with_facing(state, camera, pane, progress, animal_facing, exotic_facing);
    let frontier = state.civilizations().is_frontier();
    if scene_page.is_some() && !frontier {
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
    let streets = frontier.then(|| {
        let mut s = settlement::Streets::project_at(state, camera, pane, progress);
        s.surface_phase=(((state.tick()%12) as f32+progress)/12.).fract();
        if pressure<3 {
            crate::crop_art::append(state,camera,pane,&mut s.plots);
        }
        s
    });
    let mut frame = crate::studio_view::build_studio_frame_with_relief(
        state.side(),
        camera,
        pane,
        Some(studio),
        crate::studio_view::GroundDetail {
            streets: streets.as_ref(),
            garden: bloom::Garden::new(state, studio, camera, pane, progress, pressure),
            tide: (pressure < 3).then(|| crate::studio_view::Tide::new(
                state.seed(), state.tick(), progress, state.age(),
            )),
            relief: pressure < 2,
            paths: if pressure < 3 && !frontier {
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
        if !frontier {
            crate::specimen_gallery::append_architecture(state, page, camera, pane, &mut frame);
        }
        crate::specimen_gallery::append_field(state, page, camera, pane, progress, &mut frame);
    } else {
        append_unbound_specimen_markers(state, camera, pane, &mut frame);
    }
    let weather = state.age().weather();
    if pressure < 3 && !frontier {
        crate::crop_art::append(state, camera, pane, &mut frame);
    }
    append_mire(state, camera, pane, &mut frame);
    append_runes(state, camera, pane, &mut frame);
    monsters::append(state, studio, camera, pane, progress, pressure, &mut frame);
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
        if !frontier {
            crate::caravan_art::append(state, camera, pane, &mut frame);
        }
        crate::harbor_delivery_art::append(state, camera, pane, progress, &mut frame);
        harvest::append(state, studio, camera, pane, progress, &mut frame);
        append_banners(state, camera, pane, progress, &mut frame);
        append_charters(state, camera, pane, &mut frame);
        append_clouds(state, camera, pane, &mut frame);
    }
    if frontier {
        chart::surround(state.side(), camera, pane, &mut frame);
    }
    let light = f32::from(weather.daylight_permille) / 1000.0;
    let lit = 0.52 + 0.48 * light;
    let visual = age_visual(state.age());
    for q in &mut frame {
        q.tr = (q.tr * lit * visual.rgb_scale[0]).clamp(0.0, 1.0);
        q.tg = (q.tg * lit * visual.rgb_scale[1]).clamp(0.0, 1.0);
        q.tb = (q.tb * (0.58 + 0.42 * light) * visual.rgb_scale[2]).clamp(0.0, 1.0);
        q.br = (q.br * lit * visual.rgb_scale[0]).clamp(0.0, 1.0);
        q.bg = (q.bg * lit * visual.rgb_scale[1]).clamp(0.0, 1.0);
        q.bb = (q.bb * (0.58 + 0.42 * light) * visual.rgb_scale[2]).clamp(0.0, 1.0);
    }
    if pressure < 3
        && (weather.fog_permille > 0 || visual.veil_rgba[3] > 0.0)
        && frame.len() < crate::view::MAX_FRAME_QUADS
        && !pane.contains(&0)
    {
        let fog_a = f32::from(weather.fog_permille) / 1000.0 * 0.23;
        let va = visual.veil_rgba[3];
        let a = (fog_a + va * 0.72).clamp(0.0, 0.42);
        let [vr, vg, vb, _] = visual.veil_rgba;
        let (r, g, b) = if va > 0.0 {
            (vr, vg, vb)
        } else {
            (0.49, 0.61, 0.69)
        };
        frame.push(LumenQuadInstance {
            x0: 0.0,
            y0: 0.0,
            x1: f32::from(pane[0]),
            y1: f32::from(pane[1]),
            u0: 0.0,
            v0: 0.0,
            u1: 0.0,
            v1: 0.0,
            tr: r,
            tg: g,
            tb: b,
            ta: a * 0.40,
            br: r * 0.88,
            bg: g * 0.88,
            bb: b * 0.88,
            ba: a,
            flags: 0,
        });
    }
    if pressure < 3 && visual.mote_count > 0 && !pane.contains(&0) {
        let [mr, mg, mb, ma] = visual.mote_rgba;
        let (pw, ph) = (f32::from(pane[0]), f32::from(pane[1]));
        let phase = (state.tick() % 256) as f32 + progress;
        for i in 0..visual.mote_count {
            if frame.len() >= crate::view::MAX_FRAME_QUADS {
                break;
            }
            let fi = f32::from(i);
            let sx = ((fi * 73.1 + phase * 1.9) % pw.max(1.0)).clamp(0.0, pw);
            let sy = ((fi * 41.7 + phase * 2.8) % ph.max(1.0)).clamp(0.0, ph);
            let (mw, mh) = if state.age() == crate::powers::Age::Veilrain {
                (1.6, 8.0)
            } else {
                (3.0, 3.0)
            };
            frame.push(LumenQuadInstance {
                x0: sx,
                y0: sy,
                x1: (sx + mw).min(pw),
                y1: (sy + mh).min(ph),
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr: mr,
                tg: mg,
                tb: mb,
                ta: ma,
                br: mr * 0.88,
                bg: mg * 0.88,
                bb: mb * 0.88,
                ba: ma * 0.72,
                flags: 0,
            });
        }
    }
    frame
}

const DISPUTE_CUE_TICKS: u64 = 8;

fn dispute_cue_fresh(now: u64, declared: u64) -> bool {
    now.checked_sub(declared).is_some_and(|age| age < DISPUTE_CUE_TICKS)
}

/// Single, shape-coded alert over the midpoint, not a route or a new world event.
/// It is drawn only while the latest authoritative declaration is still current.
fn append_dispute_cue(state: &World, camera: Camera, pane: [u16; 2], out: &mut Vec<LumenQuadInstance>) {
    use crate::civilizations::{Accord, CivicDecisionKind, DisputeCause, Relation};
    const QUADS: usize = 6;
    if pane.contains(&0) || camera.pitch() < 10.0
        || out.len().saturating_add(QUADS) > crate::view::MAX_FRAME_QUADS.saturating_sub(2000)
    {
        return;
    }
    let civ = state.civilizations();
    let Some(event) = civ.decisions().rev().find(|event| event.kind == CivicDecisionKind::DeclaredDispute) else {
        return;
    };
    let cause = DisputeCause::from_code(event.value);
    if !dispute_cue_fresh(state.tick(), event.tick) || cause.is_none()
        || civ.relation(event.town, event.other) != Some(Relation::War)
        || civ.accord(event.town, event.other) != Some(Accord::None)
        || civ.dispute_cause(event.town, event.other) != cause
    {
        return;
    }
    let origin = camera.origin(pane);
    let [w,h] = pane.map(f32::from);
    let point = |id| {
        let town = civ.towns().iter().find(|town| town.id == id && town.residents > 0)?;
        let x = (f32::from(town.x) + 0.5).mul_add(camera.pitch(), origin[0]);
        let y = (f32::from(town.y) + 0.5).mul_add(camera.pitch(), origin[1]);
        (x >= 0.0 && x < w && y >= 0.0 && y < h).then_some([x,y])
    };
    let (Some(a), Some(b)) = (point(event.town), point(event.other)) else { return; };
    let x = ((a[0]+b[0])*0.5).round();
    let y = ((a[1]+b[1])*0.5 - 8.0).round();
    if x < 8.0 || x+8.0 > w || y < 8.0 || y+8.0 > h { return; }
    let mut rect = |[l,t,r,b]: [f32;4], [red,green,blue,alpha]: [f32;4]| {
        out.push(LumenQuadInstance {
            x0:x+l, y0:y+t, x1:x+r, y1:y+b, u0:0.0,v0:0.0,u1:0.0,v1:0.0,
            tr:red,tg:green,tb:blue,ta:alpha,br:red,bg:green,bb:blue,ba:alpha,flags:0,
        });
    };
    rect([-8.0,-8.0,8.0,8.0],[1.0,0.69,0.40,1.0]);
    rect([-7.0,-7.0,7.0,7.0],[0.11,0.06,0.08,0.99]);
    // A broken link, distinguishable without hue. No line across the landscape.
    let ember = [1.0,0.79,0.48,0.9725];
    rect([-5.0,-4.0,-3.0,1.0],ember);
    rect([-3.0,-1.0,-0.5,1.0],ember);
    rect([0.5,-1.0,3.0,1.0],ember);
    rect([3.0,-1.0,5.0,4.0],ember);
}

#[cfg(test)]
#[test]
fn dispute_cue_rejects_future_and_expired_declarations() {
    assert!(dispute_cue_fresh(23,23));
    assert!(dispute_cue_fresh(30,23));
    assert!(!dispute_cue_fresh(31,23));
    assert!(!dispute_cue_fresh(22,23));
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
    let frontier = state.civilizations().is_frontier();
    if pitch < (if frontier { 7.0 } else { 12.0 }) || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let max = out
        .len()
        .saturating_add(if frontier { 320 } else { 72 })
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
    let window = settlement::Window::new(camera,pane);
    let mut seats = std::collections::BTreeMap::new();
    // Submission is effective on the recorded surrender tick. The next
    // council may subsequently elect a different capital.
    let seat=|town|state.capital_of(state.protector_of(town).unwrap_or(town));
    if frontier {
        for town in civ.towns().iter().filter(|t| t.residents > 0) {
            *seats.entry(seat(town.id)).or_insert(0usize) += 1;
        }
    }
    let mut visible:Vec<_>=civ.towns().iter()
        .filter(|t|t.residents>0 && window.sees(t.x,t.y))
        .filter_map(|town| {
        let capital = seat(town.id);
        let held = frontier && state.protector_of(town.id).is_some();
        let united = seats.get(&capital).is_some_and(|&n|n>1);
        (held || united || civ.leader(town.id).is_some()).then_some((town,capital,held,united))
    }).collect();
    // Leave at least one colored marker per eligible seat before adding
    // ceremonial detail. At extreme densities, favor capitals and subjects,
    // then sample by town ID instead of erasing the youngest districts.
    if frontier && visible.len()>320 {
        visible.sort_unstable_by_key(|(t,capital,held,united)|{
            (!(*held || *united && t.id==*capital),t.id.wrapping_mul(0x9e37_79b9))
        });
        visible.truncate(320);
    }
    let allowance=if frontier {320/visible.len().max(1)}else{usize::MAX};
    for (town,capital,held,united) in visible {
        let [r, g, b] = if civ.dominion_law().is_some() {
            settlement::livery(state, capital)
        } else if united || held {
            // Shared heraldry crosses culture boundaries without repainting
            // houses or residents. Only the actual capital carries the crown.
            settlement::heraldry(capital)
        } else { settlement::colors(town.culture) };
        let period = ((state.tick() + u64::from(town.id) * 13) % 16) as f32 + progress;
        let swing = 1.0 - (period * 0.125 - 1.0).abs();
        let x = origin[0] + (f32::from(town.x) + 0.86) * pitch;
        let y = origin[1] + (f32::from(town.y) - 0.31) * pitch;
        // Hold the crown to a legible marker as the camera approaches
        // the streets, leaving the marching column visible behind it.
        let p = (pitch * 0.060).clamp(1.0, if frontier { 4.5 } else { f32::MAX });
        if allowance<15 {
            let trim=if held {
                Some(settlement::colors(town.culture))
            } else if united && town.id==capital {
                Some([1.,0.79,0.15])
            }else{None};
            settlement::map_flag([x,y],p,[r,g,b],trim,allowance,&mut rect);
            continue;
        }
        if held {
            // The lower forked pennon keeps the town's own cultural colors
            // visible beneath its protector's banner.
            let [a,b,c]=settlement::colors(town.culture);
            rect([x-5.3*p,y+4.8*p,x+p,y+8.6*p],[0.13,0.10,0.19,1.]);
            rect([x-4.9*p,y+5.2*p,x,y+8.2*p],[a,b,c,1.]);
            rect([x-5.3*p,y+6.2*p,x-3.5*p,y+7.2*p],[0.13,0.10,0.19,1.]);
            rect([x-2.1*p,y+5.2*p,x-1.4*p,y+8.2*p],[1.,0.85,0.43,1.]);
        } else if united && town.id == capital {
            let cx=x-6.*p;
            let cy=y-4.*p;
            let gold=[1.,0.72,0.08,1.];
            rect([cx-3.6*p,cy, cx+3.6*p,cy+3.6*p],[0.23,0.11,0.16,0.97]);
            rect([cx-3.*p,cy,cx+3.*p,cy+2.8*p],gold);
            for d in [-2.5,0.,2.5] {
                let px=cx+d*p;
                rect([px-0.63*p,cy-1.7*p,px+0.63*p,cy+0.8*p],gold);
                rect([px-0.45*p,cy-1.9*p,px+0.45*p,cy-0.8*p],[1.,0.98,0.73,1.]);
            }
            rect([cx-0.6*p,cy+0.5*p,cx+0.6*p,cy+1.8*p],[r,g,b,1.]);
        }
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
    phased_overlays_with_facing(state, progress, None, None, None)
}

fn phased_overlays_with_facing(
    state: &World,
    progress: f32,
    animal_facing: Option<&std::collections::BTreeMap<u64, bool>>,
    exotic_facing: Option<&std::collections::BTreeMap<u32, bool>>,
    window: Option<settlement::Window>,
) -> Vec<crate::studio_view::StudioOverlay> {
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
    let frontier = civ.is_frontier();
    for city in civ.towns().iter().filter(|_| !frontier) {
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
    if frontier {
        settlement::townscape(state, window, progress, &mut overlays);
    }
    let town_cultures: std::collections::BTreeMap<_, _> = civ.towns().iter().map(|t| (t.id, t.culture)).collect();
    let mut rest = (frontier && window.is_some_and(|w| w.pitch >= 20.))
        .then(doorsteps::Doorsteps::default);
    for unit in civ.workers() {
        if frontier && window.is_some_and(|w| !w.sees(unit.x, unit.y)) {
            continue;
        }
        let orders = civ.campaign_role(unit.id);
        if frontier && orders.is_none() && window.is_some_and(|w| w.pitch < 4.2) {
            continue;
        }
        if unit.hp == 0 || civ.voyages().iter().any(|v| v.passenger == unit.id) {
            continue;
        }
        let Some(&culture) = town_cultures.get(&unit.town) else {
            continue;
        };
        let old = state
            .previous_worker_tile(unit.id)
            .unwrap_or((unit.x, unit.y));
        let frame = match culture {
            _ if frontier => figures::frame(state.lineage(unit.id), old.1.checked_sub(unit.y) == Some(1)),
            Culture::Dawnfolk => F::Human,
            Culture::Stonekin => F::Dwarf,
            Culture::Verdant => F::Elf,
            Culture::Emberborn => F::Orc,
            Culture::Mycelial => F::Mycelite,
            Culture::Rivetkin => F::RivetCitizen,
        };
        let id = (3u64 << 60) | u64::from(unit.id);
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
        if let Some(row) = &mut rest {
            row.observe(civ, unit, old, orders.is_none(), overlays.len());
        }
        // Occupants sharing a tile can stand abreast without crossing its boundary.
        let identity=unit.id.wrapping_mul(0x9e37_79b9);
        let warmth=((identity>>18)&15) as f32/15.;
        let (lane, depth) = if frontier {
            settlement::lane(unit.id)
        } else { (0.,0.45) };
        overlays.push(StudioOverlay {
            frame,
            motion: if frontier { None } else { frame.citizen_motion() },
            moving: pose.moving,
            phase: if frontier && pose.moving { (progress.clamp(0., 1.) * 255.) as u8 } else { pose.phase },
            feet: [pose.feet[0] + lane, pose.feet[1] + depth],
            size_tiles: if let Some((_, command)) = orders {
                let desired = if command { 39. } else { 31. };
                window.map_or(0.88, |w| (desired / w.pitch).clamp(0.88, if command { 3.3 } else { 1.8 }))
            } else if frontier {
                let size=0.56+0.095*((identity>>24)&7) as f32/7.;
                window.map_or(size, |w| (9.0 / w.pitch).clamp(size, 0.99))
            } else { 0.90 },
            facing_left: pose.facing_left || (frontier && old == (unit.x, unit.y) && lane > 0.),
            tint: if frontier && orders.is_none() {
                [0.86+0.14*warmth,0.91+0.09*warmth,1.-0.19*warmth,1.]
            } else { [1.0;4] },
            stable_id: id,
        });
    }
    if let Some(row) = rest {
        row.place(&mut overlays);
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
            frame: if frontier { F::Clinker } else { F::Boat },
            motion: None,
            moving: false,
            phase: 0,
            feet: [x + 0.5, y + 0.95],
            size_tiles: if frontier { 1.59 } else { 1.25 },
            facing_left: voyage.position.0 < ox,
            tint: [1.0; 4],
            stable_id: (5u64 << 60) | u64::from(voyage.passenger),
        });
    }
    let mut herds = window
        .filter(|w| state.preset.is_forged() && w.pitch > 12.)
        .map(|w| herds::Herds::new(w.pitch, progress));
    for animal in state.bestiary().individuals() {
        if frontier && window.is_some_and(|w|!w.sees(animal.x,animal.y)){continue}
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
        if let Some(groups) = &mut herds {
            groups.observe(old, (animal.x, animal.y), overlays.len());
        }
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
        let facing_left = if animal.x != old.0 {
            animal.x < old.0
        } else {
            animal_facing
                .and_then(|map| map.get(&animal.id).copied())
                .unwrap_or(p.facing_left)
        };
        let (chosen_frame, chosen_motion, chosen_moving, chosen_phase) =
            if let Some(living) = F::living_bestiary(animal.kind, o.blueprint.stage) {
                let pose = if p.moving {
                    let use_b = if frontier && progress>=1.0 {
                        (tick.wrapping_add(animal.id)&1)==1
                    } else {progress >= 0.50
                        || (tick.wrapping_add(animal.id) & 1) == 1 && progress >= 0.22};
                    if use_b {
                        living.move_b
                    } else {
                        living.move_a
                    }
                } else if (frontier || progress < 1.0) && ((tick / 2).wrapping_add(animal.id) & 1) == 1 {
                    living.idle_b
                } else {
                    living.idle_a
                };
                (pose, None, false, 0)
            } else {
                (frame, Some(motion), p.moving, p.phase)
            };
        overlays.push(StudioOverlay {
            frame: chosen_frame,
            motion: chosen_motion,
            moving: chosen_moving,
            phase: chosen_phase,
            feet: [p.feet[0], p.feet[1] + 0.45],
            size_tiles: size,
            facing_left,
            tint: [red, green, blue, 1.0],
            stable_id,
        });
    }
    if let Some(groups) = herds {
        groups.place(&mut overlays);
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
            let facing_left = if a.x != old.0 {
                a.x < old.0
            } else {
                exotic_facing
                    .and_then(|map| map.get(&a.id).copied())
                    .unwrap_or(q.facing_left)
            };
            let (chosen_frame, chosen_motion, chosen_moving, chosen_phase) = if let Some(living) =
                F::living_exotic(a.recipe, a.organism().blueprint.stage)
            {
                let pose = if q.moving {
                    if progress >= 0.50 {
                        living.move_b
                    } else {
                        living.move_a
                    }
                } else if progress < 1.0 && ((tick / 2).wrapping_add(u64::from(a.id)) & 1) == 1 {
                    living.idle_b
                } else {
                    living.idle_a
                };
                (pose, None, false, 0)
            } else {
                (frame, Some(motion), q.moving, q.phase)
            };
            overlays.push(StudioOverlay {
                frame: chosen_frame,
                motion: chosen_motion,
                moving: chosen_moving,
                phase: chosen_phase,
                feet: [q.feet[0], q.feet[1] + 0.45],
                size_tiles: 1.1,
                facing_left,
                tint: [1.; 4],
                stable_id: id,
            });
        }
    }
    use crate::calamities::CalamityKind;
    use eidolith::boss_engine::BossActionState;
    // Retain the compact cards for public scene_overlays consumers only.
    if window.is_some() {
        return overlays;
    }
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
                let broken = boss
                    .parts
                    .iter()
                    .any(|p| p.segment_index == Some(i) && p.broken);
                let scale = (0.76 - i as f32 * 0.055).max(0.42);
                let tint = if broken {
                    [0.36, 0.31, 0.29, 0.90]
                } else if i % 2 == 0 {
                    [0.78, 0.64, 0.46, 1.0]
                } else {
                    [0.58, 0.51, 0.44, 1.0]
                };
                overlays.push(StudioOverlay {
                    frame: F::Stone,
                    motion: None,
                    moving: false,
                    phase: 0,
                    feet: [x, y + 0.35],
                    size_tiles: scale,
                    facing_left: false,
                    tint,
                    stable_id: (8u64 << 60) | (u64::from(boss.id) << 8) | i as u64,
                });
            }
        }
        // Display-only markers for articulated wings / exposed core / broken armor.
        for p in &boss.parts {
            if p.kind == eidolith::boss_engine::BossPartKind::ShieldWing && !p.broken {
                overlays.push(StudioOverlay {
                    frame: F::CalamityGlint,
                    motion: None,
                    moving: false,
                    phase: 0,
                    feet: [p.world_x, p.world_y + 0.25],
                    size_tiles: 0.55,
                    facing_left: p.offset_x < 0.0,
                    tint: [1.0, 0.56, 0.28, 0.92],
                    stable_id: (9u64 << 60) | (u64::from(boss.id) << 8) | u64::from(p.id),
                });
            }
        }
    }
    for shot in state.calamities().projectiles() {
        let speed = (shot.vx * shot.vx + shot.vy * shot.vy).sqrt();
        if speed > 0.2 {
            // Short display-only swept tracer derived from live velocity.
            let tx = shot.x - (shot.vx / speed) * 0.42;
            let ty = shot.y - (shot.vy / speed) * 0.42;
            overlays.push(StudioOverlay {
                frame: F::CalamityGlint,
                motion: None,
                moving: false,
                phase: 0,
                feet: [tx, ty],
                size_tiles: (shot.radius * 1.9).clamp(0.24, 0.52),
                facing_left: shot.vx < 0.0,
                tint: [1.0, 0.72, 0.34, 0.58],
                stable_id: (11u64 << 60) | u64::from(shot.handle.index),
            });
        }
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

#[cfg(test)]
#[cfg(test)]
fn visible_overlays(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
) -> Vec<crate::studio_view::StudioOverlay> {
    visible_overlays_with_facing(state, camera, pane, progress, None, None)
}

fn visible_overlays_with_facing(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    animal_facing: Option<&std::collections::BTreeMap<u64, bool>>,
    exotic_facing: Option<&std::collections::BTreeMap<u32, bool>>,
) -> Vec<crate::studio_view::StudioOverlay> {
    use crate::{studio::StudioFrame, studio_view::StudioOverlay};
    let window = settlement::Window::new(camera, pane);
    let mut out = phased_overlays_with_facing(state, progress, animal_facing, exotic_facing, Some(window));
    // One sprite per real animal, as before. A close phenotype changes only
    // atlas choice; preserve LivingFrames for species with multi-frame life stages.
    if camera.pitch() >= 32.0 && !pane.contains(&0) {
        for overlay in out.iter_mut().filter(|o| o.stable_id >> 60 == 4) {
            let id = overlay.stable_id & ((1u64 << 60) - 1);
            if let Some(animal) = state.bestiary().get(id) {
                if StudioFrame::living_bestiary(animal.kind, animal.organism().blueprint.stage)
                    .is_some()
                {
                    continue;
                }
                if let Some((idle, moving)) = StudioFrame::detailed_bestiary(
                    animal.kind,
                    animal.organism().blueprint.genome.lineage_id.0,
                ) {
                    overlay.frame = idle;
                    overlay.motion = Some(moving);
                }
            }
        }
    }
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
                let (coarse, _) = StudioFrame::bestiary(actor.kind);
                // Mass ecology has stable row identities but rendering must
                // not materialize up to 256 genomes each frame. ID+world seed
                // picks the same close phenotype even across region movement.
                let detail = (pitch >= 32.0)
                    .then(|| {
                        StudioFrame::detailed_bestiary(
                            actor.kind,
                            state.seed() ^ u64::from(actor.id).rotate_left(19),
                        )
                    })
                    .flatten();
                let frame = detail.map_or(coarse, |pair| pair.0);
                out.push(StudioOverlay {
                    frame,
                    motion: None,
                    moving: false,
                    phase: 0,
                    feet: [
                        f32::from(actor.x) + 0.25 + (actor.id % 3) as f32 * 0.25,
                        f32::from(actor.y) + 0.8,
                    ],
                    size_tiles: if detail.is_some() { 0.92 } else { 0.72 },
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

/// Short afterimage of one accepted fantasy ward hit. No visual here
/// represents a predicted projectile path or enters the gameplay journal.
#[derive(Clone, Copy)]
struct WardglintCue {
    tiles: [crate::wardglint::Tile; 2],
    tick: u64,
    started: std::time::Instant,
}

impl WardglintCue {
    const LIFETIME: std::time::Duration = std::time::Duration::from_millis(280);

    fn append(
        self,
        tick: u64,
        now: std::time::Instant,
        camera: Camera,
        pane: [u16; 2],
        out: &mut Vec<LumenQuadInstance>,
    ) {
        let Some(elapsed) = now.checked_duration_since(self.started) else {
            return;
        };
        let pitch = camera.pitch();
        if tick != self.tick || elapsed >= Self::LIFETIME || pitch < 7.0 || pane.contains(&0) {
            return;
        }
        let origin = camera.origin(pane);
        let [a, b] = self.tiles.map(|(x, y)| {
            [
                origin[0] + (f32::from(x) + 0.5) * pitch,
                origin[1] + (f32::from(y) + 0.5) * pitch,
            ]
        });
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0].hypot(d[1]);
        if len < pitch * 0.5 {
            return;
        }
        let t = elapsed.as_secs_f32() / Self::LIFETIME.as_secs_f32();
        let alpha = (1.0 - t) * 0.86;
        let unit = (pitch * 0.085).clamp(1.0, 3.0);
        let mut ink = |[x, y]: [f32; 2], [rx, ry]: [f32; 2], color: [f32; 3]| {
            if out.len() >= crate::view::MAX_FRAME_QUADS.saturating_sub(1900) {
                return;
            }
            let [x0, y0] = [(x - rx).max(0.0), (y - ry).max(0.0)];
            let [x1, y1] = [
                (x + rx).min(f32::from(pane[0])),
                (y + ry).min(f32::from(pane[1])),
            ];
            if x0 >= x1 || y0 >= y1 {
                return;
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
                ta: alpha,
                br: r,
                bg: g,
                bb: b,
                ba: alpha * 0.54,
                flags: 0,
            });
        };
        let lilac = [0.67, 0.60, 0.99];
        let pearl = [0.94, 0.90, 1.0];
        for s in [0.14f32, 0.28, 0.42, 0.56, 0.70, 0.84] {
            let lift = s * (1.0 - s) * pitch * 0.68;
            ink(
                [a[0] + d[0] * s, a[1] + d[1] * s - lift],
                [unit * 1.4, unit * 0.65],
                lilac,
            );
        }
        ink(a, [unit * 1.25, unit * 1.25], lilac);
        ink(b, [unit * 2.4, unit * 0.62], pearl);
        ink(b, [unit * 0.62, unit * 2.4], pearl);
        ink(b, [unit * 0.98, unit * 0.98], lilac);
    }
}

/// Presentation-only feedback for the latest accepted or rejected action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcome {
    pub accepted: bool,
    pub summary: String,
}

/// Shared in-game overlay state. Gameplay mutations go through the same journal
/// as the scripted/headless host, so menu actions survive save/reopen.
pub struct WorldUi {
    hud: crate::hud::Hud,
    observing: bool,
    paused: bool,
    layer: crate::political::PoliticalLayer,
    selected_town: Option<u32>,
    selected_boss: Option<u32>,
    guided_wildlife: Option<u64>, // Transient touch selection, never part of a save.
    scene_page_ready: bool,
    frame_cpu_us: Option<u64>,
    start: std::time::Instant,
    last_tick: u64,
    last_tick_at: std::time::Instant,
    segment_s: f32,
    wardglint_cue: Option<WardglintCue>,
    last_outcome: Option<ActionOutcome>,
    animal_facing_left: std::collections::BTreeMap<u64, bool>,
    exotic_facing_left: std::collections::BTreeMap<u32, bool>,
}

impl Default for WorldUi {
    fn default() -> Self {
        Self {
            hud: crate::hud::Hud::default(),
            observing: false,
            paused: true,
            layer: crate::political::PoliticalLayer::Off,
            selected_town: None,
            selected_boss: None,
            guided_wildlife: None,
            scene_page_ready: false,
            frame_cpu_us: None,
            start: std::time::Instant::now(),
            last_tick: 0,
            last_tick_at: std::time::Instant::now(),
            segment_s: 0.0,
            wardglint_cue: None,
            last_outcome: None,
            animal_facing_left: std::collections::BTreeMap::new(),
            exotic_facing_left: std::collections::BTreeMap::new(),
        }
    }
}

/// Explicit allow-list for world-coordinate brush and directional gestures.
/// Other single-shot powers and all actor actions remain tap-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintSelection {
    Paint(eidolith::entropy::EntropyMaterial),
    Biome(crate::biome_brush::Profile),
    Waterline {
        rain: bool,
        intensity: crate::powers::Intensity,
    },
    Skyfront(crate::skyfronts::FrontSpec),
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

/// The live authority used by one native tap. UI picks can read the same
/// authoritative world that accepts commits, but cannot obtain mutable
/// simulation access or substitute an independent preview world.
pub trait TapOwner {
    fn world(&self) -> &World;
    fn commit(
        &mut self,
        command: crate::journal::Command,
    ) -> Result<crate::journal::Receipt, crate::journal::JournalError>;
    fn advance(&mut self) -> Result<(), crate::journal::JournalError>;
    fn remaining_ticks(&self) -> u64;
}

struct PortableTapOwner<'a> {
    world: &'a mut World,
    journal: &'a mut crate::journal::Journal,
}

impl TapOwner for PortableTapOwner<'_> {
    fn world(&self) -> &World {
        self.world
    }

    fn commit(
        &mut self,
        command: crate::journal::Command,
    ) -> Result<crate::journal::Receipt, crate::journal::JournalError> {
        self.journal.commit(self.world, command)
    }

    fn advance(&mut self) -> Result<(), crate::journal::JournalError> {
        self.journal.advance(self.world)
    }

    fn remaining_ticks(&self) -> u64 {
        self.journal.replay_ticks_remaining()
    }
}

impl WorldUi {
    /// Start with a collapsed tool dock on touch hosts. Categories still
    /// open the same journal-backed tools at the same touch targets.
    pub fn compact() -> Self {
        let mut ui = Self::default();
        ui.hud.set_dock_expanded(false);
        ui
    }

    pub fn paint_selection(&self) -> Option<PaintSelection> {
        match self.hud.selected() {
            crate::hud::Action::Paint(material) => Some(PaintSelection::Paint(material)),
            crate::hud::Action::Biome(profile) => Some(PaintSelection::Biome(profile)),
            crate::hud::Action::Power(
                power @ (crate::powers::Power::RainHalo | crate::powers::Power::Dryspell),
            ) => Some(PaintSelection::Waterline {
                rain: power == crate::powers::Power::RainHalo,
                intensity: self
                    .hud
                    .brush()
                    .map_or(crate::powers::Intensity::Steady, |brush| brush.intensity),
            }),
            crate::hud::Action::Skyfront(kind) => {
                Some(PaintSelection::Skyfront(self.hud.skyfront_spec(0, 0, kind)))
            }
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

    /// Append the exact geometric strip reach of a pending weather aim. No
    /// terrain forecast, climate edits, or promise of native cast admission.
    /// The small overlay is all-or-none against the caller's packet budget.
    pub fn append_skyfront_aim(
        &self,
        spec: crate::skyfronts::FrontSpec,
        side: u16,
        camera: Camera,
        pane: [u16; 2],
        cap: usize,
        out: &mut Vec<LumenQuadInstance>,
    ) {
        use crate::{powers::Direction, skyfronts::{FrontKind, MAX_HALF_WIDTH, MAX_STEPS}};
        if pane.contains(&0) || spec.x >= side || spec.y >= side
            || spec.steps == 0 || spec.steps > MAX_STEPS || spec.half_width > MAX_HALF_WIDTH
        {
            return;
        }
        let cap = cap.min(crate::view::MAX_FRAME_QUADS);
        if out.len() >= cap {
            return;
        }
        let [ox, oy] = camera.origin(pane);
        let pitch = camera.pitch();
        let span = f32::from(side) * pitch;
        let clip = [
            ox.max(0.0),
            oy.max(0.0),
            (ox + span).min(f32::from(pane[0])),
            (oy + span).min(self.hud.backing_top(pane)),
        ];
        let (dx, dy) = match spec.direction {
            Direction::North => (0, -1),
            Direction::East => (1, 0),
            Direction::South => (0, 1),
            Direction::West => (-1, 0),
        };
        let ink = match spec.kind {
            FrontKind::Rain => [0.18, 0.78, 0.99],
            FrontKind::Snow => [0.91, 0.83, 1.0],
        };
        let lane = f32::from(spec.half_width) + 0.41;
        let mut overlay = Vec::with_capacity(usize::from(spec.steps) + 2);
        let mut marker = |cx: f32, cy: f32, rx: f32, ry: f32, alpha| {
            let x0 = (ox + (cx - rx) * pitch).max(clip[0]);
            let y0 = (oy + (cy - ry) * pitch).max(clip[1]);
            let x1 = (ox + (cx + rx) * pitch).min(clip[2]);
            let y1 = (oy + (cy + ry) * pitch).min(clip[3]);
            if x1 > x0 && y1 > y0 {
                overlay.push(LumenQuadInstance {
                    x0, y0, x1, y1,
                    u0: 0.0, v0: 0.0, u1: 0.0, v1: 0.0,
                    tr: ink[0], tg: ink[1], tb: ink[2], ta: alpha,
                    br: ink[0], bg: ink[1], bb: ink[2], ba: alpha,
                    flags: 0,
                });
            }
        };
        let mut tip = None;
        for step in 0..i32::from(spec.steps) {
            let x = i32::from(spec.x) + dx * step;
            let y = i32::from(spec.y) + dy * step;
            if x < 0 || y < 0 || x >= i32::from(side) || y >= i32::from(side) {
                break; // Same world-edge termination as native propagation.
            }
            let xy = (x as f32 + 0.5, y as f32 + 0.5);
            tip = Some(xy);
            let (rx, ry) = if dx == 0 { (lane, 0.12) } else { (0.12, lane) };
            marker(xy.0, xy.1, rx, ry, 0.53);
        }
        marker(f32::from(spec.x) + 0.5, f32::from(spec.y) + 0.5, 0.31, 0.31, 0.89);
        if let Some((x, y)) = tip {
            marker(
                x + dx as f32 * 0.30,
                y + dy as f32 * 0.30,
                0.16, 0.16, 0.96,
            );
        }
        if overlay.len() <= cap - out.len() {
            out.extend(overlay);
        }
    }

    /// UI gesture/lifecycle cancellation only; no authoritative change.
    pub fn cancel_wardglint(&mut self) {
        self.hud.cancel_wardglint();
        // This existing Android pan/zoom/step cancellation also covers
        // the transient migrant selection, without changing the FFI.
        self.hud.cancel_migrant();
        self.wardglint_cue = None;
    }

    pub fn observe(&mut self, enabled: bool) {
        self.observing = enabled;
        if enabled { self.hud.set_dock_expanded(false); }
    }

    pub fn observing(&self) -> bool { self.observing }

    /// Normalized dock bounds for screen-space map layers over the native surface.
    pub fn dock_bounds(&self, pane: [u16; 2]) -> [f32; 4] {
        if self.observing { return [0.; 4]; }
        let Some(bounds) = self.hud.backing_bounds(pane) else { return [0.; 4] };
        std::array::from_fn(|i| f32::from(bounds[i]) / f32::from(pane[i % 2]))
    }

    pub fn tool_scale(&mut self, scale: Option<f32>) {
        self.hud.set_accessibility_scale(scale);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if !paused {
            self.wardglint_cue = None;
        }
        self.hud.set_paused(paused);
    }

    /// The host owns texture upload and visibility proof for the current renderer.
    pub fn set_scene_page_ready(&mut self, ready: bool) {
        if !ready {
            self.cancel_wardglint();
        }
        self.scene_page_ready = ready && crate::specimen_gallery::cached_page().is_some();
        self.hud.set_scene_page_ready(self.scene_page_ready);
    }

    pub fn set_layer(&mut self, layer: crate::political::PoliticalLayer) {
        self.layer = layer;
    }

    pub fn last_outcome(&self) -> Option<&ActionOutcome> {
        self.last_outcome.as_ref()
    }

    pub fn clear_outcome(&mut self) {
        self.last_outcome = None;
    }

    pub fn record_outcome(&mut self, accepted: bool, summary: impl Into<String>) {
        self.last_outcome = Some(ActionOutcome {
            accepted,
            summary: summary.into(),
        });
    }

    /// Track persistent horizontal facing across simulation ticks (display-only,
    /// never persisted or hashed into canonical world bytes).
    pub fn sync_facing(&mut self, state: &World) {
        self.animal_facing_left
            .retain(|id, _| state.bestiary().get(*id).is_some());
        for animal in state.bestiary().individuals() {
            if let Some((ox, _)) = state.animal_previous_tile(animal.id) {
                if animal.x != ox {
                    self.animal_facing_left.insert(animal.id, animal.x < ox);
                }
            }
        }
        if let Some(exotics) = state.exotics() {
            self.exotic_facing_left
                .retain(|id, _| exotics.get(*id).is_some());
            for a in exotics.individuals() {
                if let Some((ox, _)) = state.exotic_previous_tile(a.id) {
                    if a.x != ox {
                        self.exotic_facing_left.insert(a.id, a.x < ox);
                    }
                }
            }
        } else {
            self.exotic_facing_left.clear();
        }
    }

    pub fn animal_facing_left(&self, id: u64) -> Option<bool> {
        self.animal_facing_left.get(&id).copied()
    }

    pub fn exotic_facing_left(&self, id: u32) -> Option<bool> {
        self.exotic_facing_left.get(&id).copied()
    }

    pub fn frame_at_progress(
        &self,
        state: &World,
        studio: &StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
        progress: f32,
    ) -> Vec<LumenQuadInstance> {
        self.frame_with_pressure(state, studio, camera, pane, 0, progress.clamp(0.0, 1.0))
    }

    /// World-only presentation frame with persistent facing (no bottom HUD drawer).
    pub fn world_only_frame_at_progress(
        &self,
        state: &World,
        studio: &StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
        progress: f32,
    ) -> Vec<LumenQuadInstance> {
        let page = self
            .scene_page_ready
            .then(crate::specimen_gallery::cached_page)
            .flatten();
        world_frame_with_facing(
            state,
            studio,
            camera,
            pane,
            0,
            progress.clamp(0.0, 1.0),
            page,
            Some(&self.animal_facing_left),
            Some(&self.exotic_facing_left),
        )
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
        self.sync_facing(state);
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
        let mut quads = world_frame_with_facing(
            state,
            studio,
            camera,
            pane,
            pressure,
            progress,
            page,
            Some(&self.animal_facing_left),
            Some(&self.exotic_facing_left),
        );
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
        if pressure < 3 {
            if self.layer == crate::political::PoliticalLayer::Off && pending_town.is_none() {
                append_dispute_cue(state, camera, pane, &mut quads);
            }
            if let Some(cue) = self.wardglint_cue {
                cue.append(
                    state.tick(),
                    std::time::Instant::now(),
                    camera,
                    pane,
                    &mut quads,
                );
            }
        }
        if let Some(boss_id) = self.selected_boss {
            if pressure < 3 && !pane.contains(&0) {
                if let Some(enc) = state.calamities().encounters().iter().find(|e| {
                    e.boss.id == boss_id
                        && e.drive_intent().is_some()
                        && e.boss.action_state != eidolith::boss_engine::BossActionState::Defeated
                }) {
                    let pitch = camera.pitch();
                    let origin = camera.origin(pane);
                    let cx = origin[0] + enc.boss.x * pitch;
                    let cy = origin[1] + enc.boss.y * pitch;
                    let r = (pitch * 0.95).clamp(4.0, 26.0);
                    let t = 2.0f32;
                    for [x0, y0, x1, y1] in [
                        [cx - r, cy - r, cx + r, cy - r + t],
                        [cx - r, cy + r - t, cx + r, cy + r],
                        [cx - r, cy - r, cx - r + t, cy + r],
                        [cx + r - t, cy - r, cx + r, cy + r],
                    ] {
                        if quads.len() < crate::view::MAX_FRAME_QUADS.saturating_sub(2000) {
                            quads.push(LumenQuadInstance {
                                x0: x0.max(0.0),
                                y0: y0.max(0.0),
                                x1: x1.min(f32::from(pane[0])),
                                y1: y1.min(f32::from(pane[1])),
                                u0: 0.0,
                                v0: 0.0,
                                u1: 0.0,
                                v1: 0.0,
                                tr: 0.99,
                                tg: 0.72,
                                tb: 0.24,
                                ta: 0.92,
                                br: 0.94,
                                bg: 0.48,
                                bb: 0.16,
                                ba: 0.85,
                                flags: 0,
                            });
                        }
                    }
                }
            }
        }
        if self.observing {
            quads.truncate(crate::view::MAX_FRAME_QUADS);
            return quads;
        }
        let mut hud = self.hud;
        hud.set_age_cycle_enabled(state.age_cycle().is_some());
        hud.set_awakening_enabled(state.ruleset() == crate::Ruleset::V020);
        hud.set_goblin_charters(state.civilizations().dominion_law().is_some());
        hud.set_civic_expansion_enabled(state.civic_expansion());
        hud.refresh_farmhand_status(state);
        hud.refresh_migrant_status(state);
        hud.build(pane, state.age(), &mut quads);
        quads.truncate(crate::view::MAX_FRAME_QUADS);
        quads
    }

    fn guide_wildlife(
        &mut self,
        owner: &mut dyn TapOwner,
        x: u16,
        y: u16,
    ) -> Tap {
        use crate::{
            bestiary::BestiaryError,
            journal::{Command, JournalError},
            WorldError,
        };
        if let Some(id) = self.guided_wildlife {
            // Rebind the live position on every tap: autonomous motion or
            // natural loss never lets the old tile move another creature.
            if let Some(actor) = owner.world().bestiary().get(id).filter(|actor| actor.health > 0) {
                if (actor.x, actor.y) == (x, y) {
                    self.guided_wildlife = None;
                    self.record_outcome(true, "Wildlife guide released");
                    return Tap::Consumed;
                }
                if u32::from(actor.x.abs_diff(x)) + u32::from(actor.y.abs_diff(y)) != 1 {
                    self.record_outcome(false, "Tap a tile directly next to the guided creature");
                    return Tap::Consumed;
                }
                let name = actor.kind.label();
                return match owner.commit(Command::Relocate { id, x, y }) {
                    Ok(receipt) => {
                        self.record_outcome(true, format!("Guided {name} #{id} one tile"));
                        Tap::Action(receipt)
                    }
                    Err(error) => {
                        let why = match error {
                            JournalError::World(WorldError::TraitRejected(BestiaryError::Unsuitable)) =>
                                "That tile is not suitable for the guided creature",
                            JournalError::World(WorldError::TraitRejected(BestiaryError::Occupied)) =>
                                "The destination is full or occupied",
                            JournalError::Limit => "This world's save cannot record another action",
                            _ => "The creature could not move there",
                        };
                        self.record_outcome(false, why);
                        Tap::Consumed
                    }
                };
            }
            self.guided_wildlife = None;
            self.record_outcome(false, "That creature is no longer here · tap another standard creature");
            return Tap::Consumed;
        }
        if let Some(id) = crate::hud::creature_target(owner.world(), x, y) {
            if let Some(actor) = owner.world().bestiary().get(id) {
                self.guided_wildlife = Some(id);
                self.record_outcome(
                    true,
                    format!("Guiding {} #{id} · tap an adjacent tile", actor.kind.label()),
                );
                return Tap::Consumed;
            }
        }
        self.record_outcome(false, "Tap a live standard wildlife creature to guide it");
        Tap::Consumed
    }

    const LEGACY_POWER_GUIDANCE: &'static str =
        "This world uses legacy rules. Start a new world or Three Hearths to use this power.";

    pub fn tap(
        &mut self,
        state: &mut World,
        journal: &mut crate::journal::Journal,
        camera: Camera,
        pane: [u16; 2],
        point: [f32; 2],
    ) -> Result<Tap, crate::journal::JournalError> {
        self.tap_owned(
            &mut PortableTapOwner { world: state, journal },
            camera,
            pane,
            point,
        )
    }

    pub fn tap_owned(
        &mut self,
        owner: &mut dyn TapOwner,
        camera: Camera,
        pane: [u16; 2],
        point: [f32; 2],
    ) -> Result<Tap, crate::journal::JournalError> {
        use crate::{
            hud::{Action, HudCommand, HudHit},
            journal::{Command, Receipt},
        };
        // This specific explanation should not be announced again when the
        // next tap merely opens a drawer or chooses a different tool.
        if self
            .last_outcome()
            .is_some_and(|outcome| outcome.summary == Self::LEGACY_POWER_GUIDANCE)
        {
            self.last_outcome = None;
        }
        self.hud.set_awakening_enabled(owner.world().ruleset() == crate::Ruleset::V020);
        self.hud.set_goblin_charters(owner.world().civilizations().dominion_law().is_some());
        let hit = self.hud.tap(pane, point[0], point[1]);
        if self.hud.selected() != Action::GuideWildlife {
            self.guided_wildlife = None;
        }
        match hit {
            HudHit::Consumed => return Ok(Tap::Consumed),
            HudHit::Command(HudCommand::NextMigrant) => {
                self.hud.choose_migrant(owner.world(), true);
                return Ok(Tap::Consumed);
            }
            HudHit::Command(HudCommand::SelectMigrant) => {
                self.hud.choose_migrant(owner.world(), false);
                return Ok(Tap::Consumed);
            }
            HudHit::Command(HudCommand::CancelMigrant) => {
                self.hud.cancel_migrant();
                return Ok(Tap::Consumed);
            }
            HudHit::Command(HudCommand::ConfirmMigrant) => {
                return match self.hud.confirm_migrant(owner.world()) {
                    Some(command) => {
                        let receipt = owner.commit(command)?;
                        match receipt {
                            Receipt::MigrantLaunched(id) => {
                                self.record_outcome(true, founding::migrant(owner.world(), id, false));
                            }
                            Receipt::MigrantRecallRequested(id) => {
                                self.record_outcome(true, founding::migrant(owner.world(), id, true));
                            }
                            _ => {}
                        }
                        Ok(Tap::Action(receipt))
                    },
                    None => Ok(Tap::Consumed),
                };
            }
            HudHit::Command(HudCommand::CancelWardglint) => {
                self.cancel_wardglint();
                return Ok(Tap::Consumed);
            }
            HudHit::Command(HudCommand::ConfirmWardglint) => {
                return match self.hud.confirm_wardglint(owner.world()) {
                    Some((request, tiles)) => {
                        use crate::{journal::Receipt, wardglint::Outcome};
                        let receipt = owner.commit(Command::Wardglint(request))?;
                        if let Receipt::Wardglint(plan) = &receipt {
                            if let Outcome::Hit { victim, amount } = plan.outcome {
                                if victim == request.hostile && amount > 0 {
                                    self.wardglint_cue = Some(WardglintCue {
                                        tiles,
                                        tick: owner.world().tick(),
                                        started: std::time::Instant::now(),
                                    });
                                }
                            }
                        }
                        Ok(Tap::Action(receipt))
                    }
                    None => Ok(Tap::Consumed),
                };
            }
            HudHit::Command(HudCommand::Step) => {
                self.cancel_wardglint();
                if owner.remaining_ticks() == 0 {
                    return Ok(Tap::ReplayCapped);
                }
                owner.advance()?;
                return Ok(Tap::Stepped);
            }
            HudHit::Command(HudCommand::TogglePause) => {
                self.set_paused(!self.paused);
                return Ok(Tap::Paused(self.paused));
            }
            HudHit::Command(HudCommand::ToggleCivicExpansion) => {
                // Toggling future automatic proposals does not affect a
                // currently traveling lease or request its recall.
                let enabled = !owner.world().civic_expansion();
                let receipt = owner.commit(Command::SetCivicExpansion(enabled))?;
                if let crate::journal::Receipt::CivicExpansionSet(enabled) = receipt {
                    self.hud.set_civic_expansion_enabled(enabled);
                }
                return Ok(Tap::Action(receipt));
            }
            HudHit::Command(HudCommand::ToggleAgeCycle) => {
                self.cancel_wardglint();
                let enabled = owner.world().age_cycle().is_none();
                let receipt = owner.commit(Command::AgeCycle(enabled))?;
                self.hud.set_age_cycle_enabled(owner.world().age_cycle().is_some());
                return Ok(Tap::Action(receipt));
            }
            HudHit::Command(HudCommand::SetAge(age)) => {
                self.cancel_wardglint();
                let receipt = owner.commit(Command::Age(age))?;
                let changed = matches!(receipt, crate::journal::Receipt::Age(true));
                self.record_outcome(
                    true,
                    if changed {
                        format!("Age changed: {}", age.name())
                    } else {
                        format!("Age already {}", age.name())
                    },
                );
                return Ok(Tap::Action(receipt));
            }
            HudHit::Outside => {}
        }
        let Some([x, y]) = camera.hit(owner.world().side(), pane, point) else {
            self.cancel_wardglint();
            return Ok(Tap::Outside);
        };
        let selected = self.hud.selected();
        if owner.world().ruleset() == crate::Ruleset::V010
            && (matches!(
                selected,
                Action::MagmaVent
                    | Action::CalamityBurst
                    | Action::Naval(crate::civilizations::VoyagePurpose::Siege)
            ) || (matches!(selected, Action::Drive | Action::ReleaseControl)
                && crate::hud::drive_target(owner.world(), x, y).is_none()
                && crate::hud::ward_target(owner.world(), x, y).is_some_and(|id| {
                    owner.world().calamities().encounters().iter().any(|encounter| {
                        encounter.boss.id == id
                            && encounter.kind == crate::calamities::CalamityKind::Cindercoil
                    })
                })
                && (selected != Action::ReleaseControl || self.selected_boss.is_none())))
        {
            self.record_outcome(false, Self::LEGACY_POWER_GUIDANCE);
            // The Android tap path only exports an outcome for a consumed
            // response; returning Outside or Err would hide the explanation.
            return Ok(Tap::Consumed);
        }
        let action = match selected {
            Action::Inspect => {
                self.selected_boss = crate::hud::drive_target(owner.world(), x, y);
                self.selected_town = crate::political::select_town(
                    owner.world().civilizations(),
                    owner.world().side(),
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
                let Some([parent_a, parent_b]) = self.hud.breeding_tap(owner.world(), x, y) else {
                    return Ok(Tap::Consumed);
                };
                let receipt = owner.commit(Command::Breed {
                    x,
                    y,
                    parent_a,
                    parent_b,
                });
                if receipt.is_ok() {
                    self.hud.finish_breeding();
                } else {
                    self.hud.breeding_nursery_rejected();
                }
                return receipt.map(Tap::Action);
            }
            Action::Spawn(kind) => Command::Spawn { x, y, kind },
            Action::AwakenGrove => {
                use crate::field_specimens::{AwakenReject, FieldMotion};
                use crate::journal::{JournalError, Receipt};
                if !self.paused || !self.scene_page_ready {
                    self.record_outcome(false, "Pause the realm before awakening a rooted sprout");
                    return Ok(Tap::Consumed);
                }
                let target = owner.world().field().and_then(|field| {
                    let mut here = field.individuals().filter(|actor| actor.tile() == (x, y));
                    let actor = here.next()?;
                    (here.next().is_none() && actor.motion() == FieldMotion::Rooted)
                        .then(|| actor.id())
                });
                let Some(id) = target else {
                    self.record_outcome(false, "Awaken grove: tap one dormant rooted sprout");
                    return Ok(Tap::Consumed);
                };
                match owner.commit(Command::AwakenGrove { id, x, y }) {
                    Ok(receipt @ Receipt::GroveAwakened { vegetation_spent, .. }) => {
                        self.record_outcome(true, format!(
                            "Grove awakened · {vegetation_spent} vegetation used"
                        ));
                        return Ok(Tap::Action(receipt));
                    }
                    Err(JournalError::World(crate::WorldError::GroveAwakening(reason))) => {
                        let message = match reason {
                            AwakenReject::NotReady => "Rooted sprout needs 8 ticks and at least 80 health",
                            AwakenReject::Stock => "Not enough vegetation to awaken and keep the canopy",
                            AwakenReject::Site => "Rooted sprout needs a safe, unfrozen canopy",
                            _ => "Rooted sprout changed; survey it and try again",
                        };
                        self.record_outcome(false, message);
                        return Ok(Tap::Consumed);
                    }
                    Err(err) => {
                        self.record_outcome(false, format!("Awaken grove: {err}"));
                        return Ok(Tap::Consumed);
                    }
                    Ok(_) => unreachable!("awakening command has a single receipt kind"),
                }
            }
            Action::DeployField(choice) => {
                if !self.scene_page_ready {
                    return Ok(Tap::Outside);
                }
                Command::DeploySpecimen {
                    x,
                    y,
                    entry: choice.entry(),
                    stage: choice.stage(),
                    design: choice.design(owner.world().seed(), owner.world().tick(), x, y),
                }
            }
            Action::SpawnExotic(recipe) => Command::SpawnExotic { recipe, x, y },
            Action::Uplift => {
                let Some(id) = crate::hud::uplift_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Uplift { id, x, y }
            }
            Action::Rune(rule, stamp) => {
                let Some((origin, size)) = crate::hud::rune_window(owner.world().side(), x, y) else {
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
            Action::Siltweave => {
                use crate::journal::{JournalError, Receipt};
                use crate::siltweave::SiltweaveError;
                return match owner.commit(Command::Siltweave(self.hud.siltweave_spec(x, y)))
                {
                    Ok(Receipt::SiltweaveSettled(report)) => {
                        self.hud.set_silt_status(Ok(report));
                        self.record_outcome(true, format!("Siltweave · Bank tiles enriched · {}", report.bank_tiles));
                        Ok(Tap::Action(Receipt::SiltweaveSettled(report)))
                    }
                    Err(JournalError::Siltweave(SiltweaveError::NoTransfer)) => {
                        self.hud.set_silt_status(Err(()));
                        self.record_outcome(false, "No silt moved · Try shallow water beside an exposed bank");
                        Ok(Tap::Consumed)
                    }
                    other => other.map(Tap::Action),
                };
            }
            Action::Aethermire => Command::Aethermire { x, y },
            Action::ShepherdPull => Command::ShepherdPull { x, y },
            Action::GuideWildlife => return Ok(self.guide_wildlife(owner, x, y)),
            Action::RuneOfChance => Command::RuneOfChance { x, y },
            Action::Diplomacy(_) => {
                use crate::hud::DiplomacyTap;
                return match self.hud.diplomacy_tap(owner.world(), x, y) {
                    DiplomacyTap::Inactive | DiplomacyTap::MissingTown => Ok(Tap::Outside),
                    DiplomacyTap::Origin(_) => Ok(Tap::Consumed),
                    DiplomacyTap::Destination { decree, a, b } => {
                        let receipt =
                            owner.commit(Command::Decree { a, b, kind: decree })?;
                        self.hud.finish_diplomacy();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::Caravan => {
                use crate::hud::CaravanTap;
                return match self.hud.caravan_tap(owner.world(), x, y) {
                    CaravanTap::Inactive | CaravanTap::MissingTown => Ok(Tap::Outside),
                    CaravanTap::Origin(_) => Ok(Tap::Consumed),
                    CaravanTap::Destination {
                        origin,
                        destination,
                    } => {
                        let receipt = owner.commit(Command::LandCaravan {
                            origin,
                            destination,
                        })?;
                        self.hud.finish_naval();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::BuildFootbridge(_) => {
                let Some(spec) = self.hud.footbridge_spec(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::BuildFootbridge(spec)
            }
            Action::BridgeCaravan => {
                use crate::hud::BridgeCaravanTap;
                return match self.hud.bridge_caravan_tap(owner.world(), x, y) {
                    BridgeCaravanTap::Inactive
                    | BridgeCaravanTap::MissingBridge
                    | BridgeCaravanTap::MissingTown => Ok(Tap::Outside),
                    BridgeCaravanTap::Bridge(_) | BridgeCaravanTap::Origin(_) => Ok(Tap::Consumed),
                    BridgeCaravanTap::Destination {
                        origin,
                        destination,
                        bridge,
                    } => {
                        let receipt = owner.commit(Command::BridgeCaravan {
                            origin,
                            destination,
                            bridge,
                        })?;
                        self.hud.finish_bridge_caravan();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::RecallCaravan => {
                let Some(id) = crate::hud::caravan_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::CancelLandCaravan(id)
            }
            Action::Naval(_) => {
                use crate::{civilizations::VoyagePurpose, hud::NavalTap};
                return match self.hud.naval_tap(owner.world(), x, y) {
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
                            VoyagePurpose::Siege => Command::NavalSiege {
                                origin,
                                destination,
                            },
                        };
                        let receipt = owner.commit(command)?;
                        self.hud.finish_naval();
                        Ok(Tap::Action(receipt))
                    }
                };
            }
            Action::SendSettlers(culture) => Command::SendSettlers { x, y, culture },
            Action::Wardglint => {
                self.hud.wardglint_tile(owner.world(), x, y);
                return Ok(Tap::Consumed);
            }
            Action::Fortify => {
                let Some(town) = crate::hud::town_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Fortify(town)
            }
            Action::PlantCrop => {
                let Some(town) = crate::hud::crop_town_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::PlantCrop { town, x, y }
            }
            Action::MigrateWorker | Action::RecallMigrant => {
                self.hud.migrant_tile(owner.world(), x, y);
                return Ok(Tap::Consumed);
            }
            Action::AssignFarmhand => {
                let Some((town, plot)) = crate::hud::farmhand_plot_pick(owner.world(), x, y) else {
                    self.hud
                        .farmhand_feedback(None, Some("Farmhand: Tap one owned crop plot."));
                    return Ok(Tap::Consumed);
                };
                return match owner.commit(Command::AssignFarmhand(plot)) {
                    Ok(receipt) => {
                        self.hud.farmhand_feedback(Some(town), None);
                        Ok(Tap::Action(receipt))
                    }
                    Err(crate::journal::JournalError::World(
                        crate::WorldError::FarmhandRejected(error),
                    )) => {
                        use crate::FarmhandError::*;
                        let message = match error {
                            UnknownPlot | Ineligible => "Farmhand: Plot is no longer eligible.",
                            UnavailableWorker => "Farmhand: No eligible resident available.",
                            Unchanged => "Farmhand: That plot already has an order.",
                        };
                        self.hud.farmhand_feedback(Some(town), Some(message));
                        Ok(Tap::Consumed)
                    }
                    Err(other) => Err(other),
                };
            }
            Action::ClearFarmhand => {
                let Some(town) = crate::hud::farmhand_town_pick(owner.world(), x, y) else {
                    self.hud
                        .farmhand_feedback(None, Some("Farmhand: Tap an ordered town center."));
                    return Ok(Tap::Consumed);
                };
                let receipt = owner.commit(Command::ClearFarmhand(town))?;
                self.hud.farmhand_feedback(Some(town), None);
                return Ok(Tap::Action(receipt));
            }
            Action::HarvestCrop => {
                let Some(id) = crate::hud::crop_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::HarvestCrop(id)
            }
            Action::Found(culture) => Command::Found { x, y, culture },
            Action::Summon(kind) => Command::Summon { kind, x, y },
            Action::Ward => {
                let Some(id) = crate::hud::ward_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Ward { id, x, y }
            }
            Action::Drive => {
                if let Some(id) = crate::hud::drive_target(owner.world(), x, y) {
                    self.selected_boss = Some(id);
                    Command::DriveCalamity { id, dx: 0, dy: 0 }
                } else {
                    let Some(id) = self.selected_boss else {
                        return Ok(Tap::Outside);
                    };
                    let Some(boss) = owner.world()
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
                    .or_else(|| crate::hud::drive_target(owner.world(), x, y))
                else {
                    self.record_outcome(false, "Release boss rejected: no calamity selected");
                    return Ok(Tap::Outside);
                };
                Command::ReleaseCalamity { id }
            }
            Action::MagmaVent => {
                let brush = self
                    .hud
                    .brush()
                    .map(|b| crate::journal::Brush {
                        radius: b.radius.min(4),
                        ..b
                    })
                    .unwrap_or(crate::journal::Brush {
                        shape: crate::powers::BrushShape::Disk,
                        radius: 2,
                        intensity: crate::powers::Intensity::Steady,
                    });
                Command::MagmaVent { x, y, brush }
            }
            Action::CalamityBurst => {
                let Some(id) = self
                    .selected_boss
                    .or_else(|| crate::hud::drive_target(owner.world(), x, y))
                else {
                    self.record_outcome(false, "Calamity burst rejected: possess a calamity first");
                    return Ok(Tap::Outside);
                };
                let Some(enc) = owner.world()
                    .calamities()
                    .encounters()
                    .iter()
                    .find(|c| c.boss.id == id)
                else {
                    self.record_outcome(false, "Calamity burst rejected: calamity missing");
                    return Ok(Tap::Outside);
                };
                let raw_dx = i32::from(x) - enc.boss.x.floor() as i32;
                let raw_dy = i32::from(y) - enc.boss.y.floor() as i32;
                let (dx, dy) = if raw_dx == 0 && raw_dy == 0 {
                    match self.hud.direction() {
                        crate::powers::Direction::North => (0, -1),
                        crate::powers::Direction::East => (1, 0),
                        crate::powers::Direction::South => (0, 1),
                        crate::powers::Direction::West => (-1, 0),
                    }
                } else {
                    (raw_dx.signum() as i8, raw_dy.signum() as i8)
                };
                Command::CalamityBurst { id, dx, dy }
            }
            Action::EditTrait(slot) => {
                let Some(id) = crate::hud::creature_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Trait {
                    id,
                    slot: slot as u8,
                    value_permille: self.hud.trait_value_permille(),
                }
            }
            Action::Afflict(effect) => {
                let Some(id) = crate::hud::creature_target(owner.world(), x, y) else {
                    return Ok(Tap::Outside);
                };
                Command::Affliction { id, effect }
            }
        };
        match owner.commit(action) {
            Ok(receipt) => {
                if let Some(summary) = weather::cast(owner.world(), action, receipt) {
                    self.record_outcome(true, summary);
                    return Ok(Tap::Action(receipt));
                }
                let summary = match receipt {
                    Receipt::Found(id) | Receipt::Chartered(id) => founding::founded(owner.world(), id),
                    Receipt::Settlers(id) => founding::settlers(owner.world(), id),
                    crate::journal::Receipt::CalamityBurst(count) => {
                        format!("Calamity burst: fired {count} swept shots")
                    }
                    crate::journal::Receipt::Driven => "Drive boss: steering calamity".into(),
                    crate::journal::Receipt::Released => {
                        self.selected_boss = None;
                        "Release boss: returned to AI".into()
                    }
                    crate::journal::Receipt::Trait => "Trait edited: updated allele".into(),
                    crate::journal::Receipt::Power(r) => {
                        format!("Power applied: {} tiles changed", r.changed)
                    }
                    _ => format!("{:?}", receipt),
                };
                self.record_outcome(true, summary);
                Ok(Tap::Action(receipt))
            }
            Err(err) => {
                if let Some(hint) = weather::refusal(owner.world(), x, y, &err) {
                    // The Android host exports status only for consumed taps.
                    self.record_outcome(false, hint);
                    return Ok(Tap::Consumed);
                }
                if selected == Action::SpawnExotic(crate::exotics::Recipe::CinderShell)
                    && matches!(
                        err,
                        crate::journal::JournalError::World(crate::WorldError::ExoticRejected(
                            crate::exotics::ExtraError::Unsuitable
                        ))
                    )
                {
                    self.record_outcome(false, "Cinder shell needs hot, dry rock. Try Cinderwash.");
                } else {
                    self.record_outcome(false, format!("Rejected: {err}"));
                }
                Err(err)
            }
        }
    }
}

#[cfg(test)]
mod citizen_projection_tests {
    use super::*;
    #[test]
    fn skyfront_aim_clips_board_and_hud_and_omits_whole_overlay_under_cap() {
        use crate::{powers::Direction, skyfronts::{FrontKind, FrontSpec}};
        let ui = WorldUi::default();
        let pane = [320, 440];
        let camera = Camera::fit(64, pane);
        let mut out = Vec::new();
        let east_edge = FrontSpec {
            x: 63, y: 0, direction: Direction::East, kind: FrontKind::Rain,
            half_width: 3, steps: 12,
        };
        ui.append_skyfront_aim(east_edge, 64, camera, pane, 2, &mut out);
        assert!(out.is_empty(), "avoid a misleading truncation");
        ui.append_skyfront_aim(east_edge, 64, camera, pane, 3, &mut out);
        assert_eq!(out.len(), 3, "one reachable strip plus two markers");
        assert!(out.iter().all(|q| {
            q.x0 < q.x1 && q.x1 <= 320.0 && 60.0 <= q.y0 && q.y0 < q.y1
                && q.y1 <= ui.hud.backing_top(pane) && q.flags == 0
        }));

        out.clear();
        let y = (((ui.hud.backing_top(pane) - 60.0) / 5.0) as u16).saturating_sub(2);
        let south = FrontSpec { x: 32, y, direction: Direction::South, ..east_edge };
        ui.append_skyfront_aim(south, 64, camera, pane, 20, &mut out);
        assert!(!out.is_empty() && out.len() < 14);
        assert!(out.iter().all(|q| q.y1 <= ui.hud.backing_top(pane)));
    }

    #[test]
    fn tap_owned_routes_real_commits_and_ticks_with_exact_portable_parity() {
        use crate::{
            hud::{Action, Category, Hud, HudCommand, HudHit},
            journal::{Command, Journal, JournalError, Receipt},
            powers::Power,
            soundscape::EventKind,
            Preset, Ruleset,
        };

        struct ObservedOwner<'a> {
            portable: PortableTapOwner<'a>,
            commands: Vec<Command>,
            steps: usize,
        }
        impl TapOwner for ObservedOwner<'_> {
            fn world(&self) -> &World {
                self.portable.world()
            }
            fn commit(&mut self, command: Command) -> Result<Receipt, JournalError> {
                self.commands.push(command);
                self.portable.commit(command)
            }
            fn advance(&mut self) -> Result<(), JournalError> {
                self.steps += 1;
                self.portable.advance()
            }
            fn remaining_ticks(&self) -> u64 {
                self.portable.remaining_ticks()
            }
        }

        let pane = [540, 720];
        let camera = Camera::fit(64, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        let target = [origin[0] + 24.5 * pitch, origin[1] + 20.5 * pitch];
        let control = |hud: Hud, want| {
            for y in (400..720).step_by(2) {
                for x in (6..534).step_by(4) {
                    let p = [x as f32, y as f32];
                    let mut probe = hud;
                    if probe.tap(pane, p[0], p[1]) == HudHit::Command(want) {
                        return p;
                    }
                }
            }
            panic!("control {want:?} not reachable");
        };
        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let mut old_world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut old_journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut owned = ObservedOwner {
                portable: PortableTapOwner { world: &mut world, journal: &mut journal },
                commands: Vec::new(),
                steps: 0,
            };
            let mut before_ui = WorldUi::compact();
            let mut owned_ui = WorldUi::compact();
            let weather = before_ui.hud.category_center(pane, Category::Weather).unwrap();
            assert_eq!(before_ui.tap(&mut old_world, &mut old_journal, camera, pane, weather).unwrap(),
                Tap::Consumed);
            assert_eq!(owned_ui.tap_owned(&mut owned, camera, pane, weather).unwrap(), Tap::Consumed);
            let rain = before_ui.hud.action_center(pane, Action::Power(Power::RainHalo)).unwrap();
            assert_eq!(before_ui.tap(&mut old_world, &mut old_journal, camera, pane, rain).unwrap(),
                Tap::Consumed);
            assert_eq!(owned_ui.tap_owned(&mut owned, camera, pane, rain).unwrap(), Tap::Consumed);
            assert!(owned.commands.is_empty());
            let baseline = before_ui.tap(&mut old_world, &mut old_journal, camera, pane, target).unwrap();
            assert!(matches!(baseline, Tap::Action(Receipt::Power(r)) if r.changed > 0));
            assert_eq!(owned_ui.tap_owned(&mut owned, camera, pane, target).unwrap(), baseline);
            assert_eq!(owned.commands.len(), 1);
            assert!(matches!(
                owned.commands[0],
                Command::Power { x: 24, y: 20, power: Power::RainHalo, brush: None, .. }
            ));
            let a = before_ui.last_outcome().unwrap();
            let b = owned_ui.last_outcome().unwrap();
            assert_eq!((&a.summary, a.accepted), (&b.summary, b.accepted));
            let event_identity = |w: &mut World| w.take_sound_events().into_iter()
                .map(|e| (e.id, e.kind, e.pan.to_bits(), e.at_ms)).collect::<Vec<_>>();
            let original = event_identity(&mut old_world);
            assert!(original.iter().any(|e| e.1 == EventKind::Water));
            assert_eq!(event_identity(owned.portable.world), original);

            let inspect = before_ui.hud.category_center(pane, Category::Inspect).unwrap();
            before_ui.tap(&mut old_world, &mut old_journal, camera, pane, inspect).unwrap();
            owned_ui.tap_owned(&mut owned, camera, pane, inspect).unwrap();
            for (want, expected) in [
                (HudCommand::TogglePause, Tap::Paused(false)),
                (HudCommand::Step, Tap::Stepped),
                (HudCommand::TogglePause, Tap::Paused(true)),
            ] {
                let button = control(before_ui.hud, want);
                assert_eq!(before_ui.tap(&mut old_world, &mut old_journal, camera, pane, button).unwrap(),
                    expected);
                assert_eq!(owned_ui.tap_owned(&mut owned, camera, pane, button).unwrap(), expected);
            }
            assert_eq!(owned.steps, 1);
            assert_eq!(owned.commands.len(), 1);
            assert_eq!(owned.world().tick(), 1);
            assert_eq!(owned.portable.journal.encode(), old_journal.encode());
            let canonical = owned.world().canonical_bytes().unwrap();
            assert_eq!(canonical, old_world.canonical_bytes().unwrap());
            let (cold_j, cold_w) = Journal::reopen(&old_journal.encode()).unwrap();
            assert_eq!(cold_j.encode(), old_journal.encode());
            assert_eq!(cold_w.canonical_bytes().unwrap(), canonical);
        }
    }

    #[test]
    fn quench_drawer_extinguishes_real_fire_and_is_a_noop_on_the_unlit_fork() {
        use crate::{
            hud::{Action, Category},
            journal::{Brush, Command, Journal, Receipt},
            powers::{BrushShape, Direction, Intensity, Power},
            Preset, Ruleset, Tool,
        };
        use eidolith::entropy::EntropyMaterial;

        let pane = [540, 720];
        let camera = Camera::fit(64, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let mut world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let (x, y) = (14..28)
                .flat_map(|y| (12..25).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    world.cell(x, y).is_some_and(|c| {
                        c.material != EntropyMaterial::Bedrock && c.water_mu == 0
                            && c.lava_mu == 0 && c.ice_mu == 0 && c.soil_moisture_mu < 650
                    }) && (-2_i32..=2).all(|dy| (-2_i32..=2).all(|dx| {
                        dx * dx + dy * dy > 4 || world.cell(
                            (i32::from(x) + dx) as u16, (i32::from(y) + dy) as u16,
                        ).is_some_and(|c| !c.burning)
                    }))
                })
                .expect("generated dry fire-free stand");
            journal.commit(&mut world, Command::Terrain {
                x, y, tool: Tool::Paint(EntropyMaterial::Timber),
            }).unwrap();
            let base = journal.encode();
            let target = [
                origin[0] + (f32::from(x) + 0.5) * pitch,
                origin[1] + (f32::from(y) + 0.5) * pitch,
            ];
            for lit in [false, true] {
                let (mut j, mut w) = Journal::reopen(&base).unwrap();
                if lit {
                    // Same typed record as Weather > Shape: Point > Storm Arc.
                    // Native journal admission creates the fire; no fixture writes cells.
                    assert!(matches!(
                        j.commit(&mut w, Command::Power {
                            x, y,
                            power: Power::StormArc,
                            direction: Direction::East,
                            brush: Some(Brush {
                                shape: BrushShape::Point,
                                radius: 0,
                                intensity: Intensity::Steady,
                            }),
                        }).unwrap(),
                        Receipt::Power(r) if r.changed == 1
                    ));
                }
                let before = w.cell(x, y).unwrap();
                assert_eq!(before.burning, lit);
                let far = w.cell(3, 3).unwrap();
                let canonical = w.canonical_bytes().unwrap();
                let original = j.encode();
                let mut ui = WorldUi::compact();
                let drawer = ui.hud.category_center(pane, Category::Weather).unwrap();
                assert_eq!(ui.tap(&mut w, &mut j, camera, pane, drawer).unwrap(), Tap::Consumed);
                let mut button = ui.hud.action_center(pane, Action::Power(Power::QuenchHalo));
                for _ in 0..8 {
                    if button.is_some() {
                        break;
                    }
                    let next = ui.hud.next_page_center(pane).unwrap();
                    assert_eq!(ui.tap(&mut w, &mut j, camera, pane, next).unwrap(), Tap::Consumed);
                    button = ui.hud.action_center(pane, Action::Power(Power::QuenchHalo));
                }
                let button = button.expect("Quench reachable via Weather pages");
                assert_eq!(ui.tap(&mut w, &mut j, camera, pane, button).unwrap(), Tap::Consumed);
                assert_eq!(j.encode(), original);
                assert!(matches!(
                    ui.tap(&mut w, &mut j, camera, pane, target).unwrap(),
                    Tap::Action(Receipt::Power(r)) if r.changed == u16::from(lit) && !r.blocked
                ));
                let after = w.cell(x, y).unwrap();
                assert!(!after.burning);
                if lit {
                    assert_eq!(after.water_mu, before.water_mu + 700);
                    assert_eq!(after.temp_d10, before.temp_d10.min(250));
                    assert_eq!(after.fuel_mu, before.fuel_mu);
                    assert_eq!(after.material, before.material);
                } else {
                    // A deliberate zero-effect cast is still accepted and journaled.
                    assert_eq!(after, before);
                    assert_eq!(w.canonical_bytes().unwrap(), canonical);
                }
                assert_ne!(j.encode(), original);
                assert_eq!(w.cell(3, 3), Some(far));
                let (cold_j, cold_w) = Journal::reopen(&j.encode()).unwrap();
                assert_eq!(cold_j.encode(), j.encode());
                assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
            }
        }
    }

    #[test]
    fn rime_drawer_cools_actual_rainwater_and_cold_reopens_exactly() {
        use crate::{
            hud::{Action, Category},
            journal::{Journal, Receipt},
            powers::Power,
            Preset, Ruleset,
        };

        let pane = [540, 720];
        let camera = Camera::fit(64, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        let point = [origin[0] + 24.5 * pitch, origin[1] + 20.5 * pitch];

        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let mut world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut ui = WorldUi::compact();
            let select = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, power| {
                ui.hud.set_dock_expanded(false);
                let drawer = ui.hud.category_center(pane, Category::Weather).unwrap();
                let before = j.encode();
                assert_eq!(ui.tap(w, j, camera, pane, drawer).unwrap(), Tap::Consumed);
                for _ in 0..8 {
                    if let Some(button) = ui.hud.action_center(pane, Action::Power(power)) {
                        assert_eq!(ui.tap(w, j, camera, pane, button).unwrap(), Tap::Consumed);
                        assert_eq!(j.encode(), before);
                        return;
                    }
                    let next = ui.hud.next_page_center(pane).unwrap();
                    assert_eq!(ui.tap(w, j, camera, pane, next).unwrap(), Tap::Consumed);
                }
                panic!("weather power {power:?} not reachable");
            };
            select(&mut ui, &mut world, &mut journal, Power::RainHalo);
            assert!(matches!(
                ui.tap(&mut world, &mut journal, camera, pane, point).unwrap(),
                Tap::Action(Receipt::Power(r)) if r.changed > 0
            ));
            let wet = world.cell(24, 20).unwrap();
            assert!(wet.water_mu > 0 && wet.lava_mu == 0 && wet.temp_d10 > -800);
            let control = world.cell(3, 3).unwrap();
            let before = journal.encode();
            select(&mut ui, &mut world, &mut journal, Power::RimeVeil);
            assert!(matches!(
                ui.tap(&mut world, &mut journal, camera, pane, point).unwrap(),
                Tap::Action(Receipt::Power(r)) if r.changed > 0
            ));
            let cooled = world.cell(24, 20).unwrap();
            assert!(cooled.temp_d10 < wet.temp_d10);
            assert_eq!(cooled.water_mu, wet.water_mu);
            assert_eq!(world.cell(3, 3), Some(control));
            assert_ne!(journal.encode(), before);
            let (cold_j, cold_w) = Journal::reopen(&journal.encode()).unwrap();
            assert_eq!(cold_j.encode(), journal.encode());
            assert_eq!(cold_w.canonical_bytes().unwrap(), world.canonical_bytes().unwrap());
        }
    }

    #[test]
    fn storm_arc_drawer_ignites_dry_timber_tempers_sand_and_spares_wet_fuel() {
        use crate::{
            hud::{Action, Category},
            journal::{Command, Journal, Receipt},
            powers::Power,
            Preset, Ruleset, Tool,
        };
        use eidolith::entropy::EntropyMaterial;

        let pane = [540, 720];
        let camera = Camera::fit(64, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let (x, y) = (14..28)
                .flat_map(|y| (12..25).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    world.cell(x, y).is_some_and(|c| {
                        c.material != EntropyMaterial::Bedrock
                            && c.water_mu == 0 && c.lava_mu == 0 && c.ice_mu == 0
                            && c.soil_moisture_mu < 650 && c.temp_d10 < 2700
                    })
                })
                .expect("generated dry unprotected tile");
            let point = [
                origin[0] + (f32::from(x) + 0.5) * pitch,
                origin[1] + (f32::from(y) + 0.5) * pitch,
            ];
            let seed_save = journal.encode();
            for (material, wet) in [
                (EntropyMaterial::Timber, false),
                (EntropyMaterial::Sand, false),
                (EntropyMaterial::Timber, true),
            ] {
                let (mut j, mut w) = Journal::reopen(&seed_save).unwrap();
                assert!(matches!(
                    j.commit(&mut w, Command::Terrain { x, y, tool: Tool::Paint(material) }).unwrap(),
                    Receipt::Terrain
                ));
                let mut ui = WorldUi::compact();
                let select = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, power| {
                    ui.hud.set_dock_expanded(false);
                    let drawer = ui.hud.category_center(pane, Category::Weather).unwrap();
                    let before = j.encode();
                    assert_eq!(ui.tap(w, j, camera, pane, drawer).unwrap(), Tap::Consumed);
                    for _ in 0..8 {
                        if let Some(button) = ui.hud.action_center(pane, Action::Power(power)) {
                            assert_eq!(ui.tap(w, j, camera, pane, button).unwrap(), Tap::Consumed);
                            assert_eq!(j.encode(), before);
                            return;
                        }
                        let next = ui.hud.next_page_center(pane).unwrap();
                        assert_eq!(ui.tap(w, j, camera, pane, next).unwrap(), Tap::Consumed);
                    }
                    panic!("weather power {power:?} not reachable");
                };
                if wet {
                    select(&mut ui, &mut w, &mut j, Power::RainHalo);
                    assert!(matches!(
                        ui.tap(&mut w, &mut j, camera, pane, point).unwrap(),
                        Tap::Action(Receipt::Power(r)) if r.changed > 0
                    ));
                }
                let before = w.cell(x, y).unwrap();
                assert_eq!(before.water_mu > 0, wet);
                assert!(!before.burning);
                let distant = w.cell(3, 3).unwrap();
                select(&mut ui, &mut w, &mut j, Power::StormArc);
                assert!(matches!(
                    ui.tap(&mut w, &mut j, camera, pane, point).unwrap(),
                    Tap::Action(Receipt::Power(r)) if wet || r.changed > 0
                ));
                let after = w.cell(x, y).unwrap();
                if wet {
                    // Adjacent dry cells may react; the rained-on target must not.
                    assert_eq!(after, before);
                } else if material == EntropyMaterial::Timber {
                    assert!(after.burning);
                    assert!(after.temp_d10 > before.temp_d10);
                    assert_eq!(after.material, EntropyMaterial::Timber);
                } else {
                    assert_eq!(after.material, EntropyMaterial::Stone);
                    assert_eq!(after.erodible_mass_mu, 0);
                    assert_eq!(w.painted_material(x, y), Some(EntropyMaterial::Stone as u16));
                }
                assert_eq!(w.cell(3, 3), Some(distant));
                let (cold_j, cold_w) = Journal::reopen(&j.encode()).unwrap();
                assert_eq!(cold_j.encode(), j.encode());
                assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
            }
        }
    }

    #[test]
    fn guiding_stream_drawer_waters_real_eastward_cells_until_a_painted_wall() {
        use crate::{
            hud::{Action, Category},
            journal::{Command, Journal, Receipt},
            powers::{Direction, Power},
            Preset, Ruleset, Tool,
        };
        use eidolith::entropy::EntropyMaterial;

        let pane = [540, 720];
        let camera = Camera::fit(64, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let world = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let journal = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let (x, y) = (14..28)
                .flat_map(|y| (12..25).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    (0..=5).all(|i| {
                        world.cell(x + i, y).is_some_and(|c| {
                            !c.material.is_foundation() && c.lava_mu == 0 && c.water_mu < 30_000
                        })
                    })
                })
                .expect("generated clear eastward route");
            let point = [
                origin[0] + (f32::from(x) + 0.5) * pitch,
                origin[1] + (f32::from(y) + 0.5) * pitch,
            ];
            let seed_save = journal.encode();
            for wall in [false, true] {
                let (mut j, mut w) = Journal::reopen(&seed_save).unwrap();
                if wall {
                    j.commit(
                        &mut w,
                        Command::Terrain {
                            x: x + 3,
                            y,
                            tool: Tool::Paint(EntropyMaterial::Stone),
                        },
                    ).unwrap();
                    assert!(w.cell(x + 3, y).unwrap().material.is_foundation());
                }
                let before = (0..=5).map(|i| w.cell(x + i, y).unwrap()).collect::<Vec<_>>();
                let flank = w.cell(x, y + 1).unwrap();
                let original = j.encode();
                let mut ui = WorldUi::compact();
                let drawer = ui.hud.category_center(pane, Category::Weather).unwrap();
                assert_eq!(ui.tap(&mut w, &mut j, camera, pane, drawer).unwrap(), Tap::Consumed);
                let mut stream = ui.hud.action_center(pane, Action::Power(Power::GuidingStream));
                for _ in 0..8 {
                    if stream.is_some() {
                        break;
                    }
                    let next = ui.hud.next_page_center(pane).unwrap();
                    assert_eq!(ui.tap(&mut w, &mut j, camera, pane, next).unwrap(), Tap::Consumed);
                    stream = ui.hud.action_center(pane, Action::Power(Power::GuidingStream));
                }
                let stream = stream.expect("Guiding Stream reachable via Weather pages");
                assert_eq!(ui.tap(&mut w, &mut j, camera, pane, stream).unwrap(), Tap::Consumed);
                assert_eq!(j.encode(), original);
                assert_eq!(ui.hud.direction(), Direction::East);
                let wetted = if wall { 3 } else { 6 };
                assert!(matches!(
                    ui.tap(&mut w, &mut j, camera, pane, point).unwrap(),
                    Tap::Action(Receipt::Power(r)) if r.changed == wetted && r.blocked == wall
                ));
                for i in 0..=5 {
                    let after = w.cell(x + i, y).unwrap();
                    let prior = before[usize::from(i)];
                    if i < wetted {
                        assert_eq!(after.water_mu, prior.water_mu + 400 - 40 * u32::from(i));
                    } else {
                        assert_eq!(after, prior);
                    }
                }
                assert_eq!(w.cell(x, y + 1), Some(flank));
                let (cold_j, cold_w) = Journal::reopen(&j.encode()).unwrap();
                assert_eq!(cold_j.encode(), j.encode());
                assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
            }
        }
    }

    #[test]
    fn guide_wildlife_uses_exact_live_id_adjacent_habitat_and_cold_replay() {
        use crate::{
            bestiary::Kind,
            hud::{Action, Category},
            journal::{Command, Journal, Receipt},
            Preset, Ruleset, Tool,
        };
        const PANE: [u16; 2] = [540, 720];
        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let mut w = World::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let mut j = Journal::new_with_ruleset(4507, Preset::BoxWorld, 64, ruleset).unwrap();
            let (col, row) = (12..28)
                .flat_map(|y| (7..33).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    (x - 1..=x + 2).all(|xx| {
                        w.cell(xx, y).is_some_and(|c| Kind::VerdantStag.suitable(c))
                    })
                })
                .expect("real contiguous native stag habitat");
            let mut spawn = |x| {
                let Receipt::Spawn(id) = j.commit(&mut w, Command::Spawn {
                    x, y: row, kind: Kind::VerdantStag,
                }).unwrap() else {
                    panic!("expected a real wildlife individual");
                };
                id
            };
            let untouched = spawn(col - 1);
            let guide = spawn(col);
            j.commit(&mut w, Command::Terrain { x: col + 2, y: row, tool: Tool::Rain })
                .unwrap();

            let camera = Camera::fit(w.side(), PANE);
            let origin = camera.origin(PANE);
            let pitch = camera.pitch();
            let tile = |x: u16, y: u16| [
                origin[0] + (f32::from(x) + 0.5) * pitch,
                origin[1] + (f32::from(y) + 0.5) * pitch,
            ];
            let mut ui = WorldUi::compact();
            let life = ui.hud.category_center(PANE, Category::Life).unwrap();
            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, life).unwrap(), Tap::Consumed);
            for _ in 0..8 {
                if let Some(button) = ui.hud.action_center(PANE, Action::GuideWildlife) {
                    assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, button).unwrap(), Tap::Consumed);
                    break;
                }
                let next = ui.hud.next_page_center(PANE).unwrap();
                assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, next).unwrap(), Tap::Consumed);
            }
            assert_eq!(ui.hud.selected(), Action::GuideWildlife);

            let saved = j.encode();
            let initial = w.canonical_bytes().unwrap();
            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, tile(col, row)).unwrap(), Tap::Consumed);
            assert_eq!(ui.guided_wildlife, Some(guide));
            assert!(ui.last_outcome().is_some_and(|o| o.accepted));
            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, tile(col + 1, row + 1)).unwrap(), Tap::Consumed);
            assert!(ui.last_outcome().is_some_and(|o| !o.accepted));
            assert_eq!(j.encode(), saved);
            assert_eq!(w.canonical_bytes().unwrap(), initial);

            // Use the original active touch route and native accepted receipt.
            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, tile(col + 1, row)).unwrap(),
                Tap::Action(Receipt::Relocated));
            assert_eq!(w.bestiary().get(guide).unwrap().x, col + 1);
            assert_eq!(w.bestiary().get(untouched).unwrap().x, col - 1);
            assert_eq!(w.bestiary().individuals().count(), 2);
            assert_eq!(j.encode().len(), saved.len() + 32);
            let moved = j.encode();
            let moved_world = w.canonical_bytes().unwrap();

            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, tile(col + 2, row)).unwrap(), Tap::Consumed);
            assert!(ui.last_outcome().is_some_and(|o| !o.accepted && o.summary.contains("not suitable")));
            assert_eq!(ui.tap(&mut w, &mut j, camera, PANE, tile(col + 1, row)).unwrap(), Tap::Consumed);
            assert_eq!(ui.guided_wildlife, None);
            assert_eq!(j.encode(), moved);
            assert_eq!(w.canonical_bytes().unwrap(), moved_world);

            let (cj, cw) = Journal::reopen(&moved).unwrap();
            assert_eq!(cj.encode(), moved);
            assert_eq!(cw.canonical_bytes().unwrap(), moved_world);
            assert_eq!(cw.bestiary().get(guide).unwrap().x, col + 1);
            assert_eq!(WorldUi::compact().guided_wildlife, None);
        }
    }

    #[test]
    fn gesture_picks_repeatable_tools_and_never_captures_hud_backing() {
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

#[cfg(test)]
mod wardglint_ui_tests {
    use super::*;
    use crate::{
        civilizations::{Culture, Relation},
        journal::{Command, Journal, Receipt},
        wardglint::{Outcome, Request},
        Preset, Tool,
    };
    use eidolith::entropy::EntropyMaterial;
    use std::collections::BTreeMap;

    // Same public forestry/quarry and scarcity sequence as the independent
    // owner fixture. No direct state writes, relations, worker placement or
    // free money. #4 and #5 share a tile; #6 is the unambiguous actual target.
    fn public_encounter() -> (Journal, World) {
        let seed = 7;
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
        }
        assert_eq!(fort, Some(64));
        assert_eq!(w.tick(), 65);
        assert_eq!(w.civilizations().relation(1, 2), Some(Relation::War));
        assert!(w.civilizations().is_fortified(1));
        (j, w)
    }

    #[test]
    fn wardglint_hud_rejects_stack_cancel_pause_and_stale_then_records_one_exact_hit() {
        for pane in [[640, 640], [320, 440]] {
            exercise_wardglint(pane);
        }
    }

    fn exercise_wardglint(pane: [u16; 2]) {
        let (mut journal, mut world) = public_encounter();
        let initial = journal.encode();
        let initial_state = world.canonical_bytes().unwrap();
        let camera = Camera::fit(world.side(), pane);
        let mut ui = WorldUi::default();
        let tap = |ui: &mut WorldUi, world: &mut World, journal: &mut Journal, point| {
            ui.tap(world, journal, camera, pane, point).unwrap()
        };
        let control = |ui: &mut WorldUi, world: &mut World, journal: &mut Journal, action| {
            for _ in 0..16 {
                let (p, wanted) = ui.hud.wardglint_test_control(pane, action);
                let result = tap(ui, world, journal, p);
                if wanted {
                    return result;
                }
                assert_eq!(result, Tap::Consumed, "pager is not a world action");
            }
            panic!("Wardglint control {action} unreachable for {pane:?}");
        };
        for action in [0, 1] {
            assert_eq!(
                control(&mut ui, &mut world, &mut journal, action),
                Tap::Consumed
            );
        }
        let [origin_x, origin_y] = camera.origin(pane);
        let tile = |x: f32, y: f32| {
            [
                origin_x + camera.pitch() * (x + 0.5),
                origin_y + camera.pitch() * (y + 0.5),
            ]
        };
        let emitter = tile(8.0, 8.0);
        let ambiguous = tile(12.0, 8.0);
        let hostile = tile(11.0, 8.0);

        // True selected-world screen-space input. The stacked #4/#5 tile
        // cannot arm a preview and does not choose either lesser ID.
        for p in [emitter, ambiguous] {
            assert_eq!(tap(&mut ui, &mut world, &mut journal, p), Tap::Consumed);
        }
        assert_eq!(control(&mut ui, &mut world, &mut journal, 2), Tap::Consumed);
        assert_eq!(journal.encode(), initial);
        assert_eq!(world.canonical_bytes().unwrap(), initial_state);

        for p in [emitter, hostile] {
            assert_eq!(tap(&mut ui, &mut world, &mut journal, p), Tap::Consumed);
        }
        for action in [3, 2] {
            assert_eq!(
                control(&mut ui, &mut world, &mut journal, action),
                Tap::Consumed
            );
        }
        for p in [emitter, hostile] {
            assert_eq!(tap(&mut ui, &mut world, &mut journal, p), Tap::Consumed);
        }
        ui.set_paused(false);
        ui.set_paused(true);
        assert_eq!(control(&mut ui, &mut world, &mut journal, 2), Tap::Consumed);
        assert_eq!(journal.encode(), initial);
        assert_eq!(world.canonical_bytes().unwrap(), initial_state);

        let (mut older, mut changed) = Journal::reopen(&initial).unwrap();
        for p in [emitter, hostile] {
            assert_eq!(tap(&mut ui, &mut changed, &mut older, p), Tap::Consumed);
        }
        older.advance(&mut changed).unwrap();
        let advanced = older.encode();
        let advanced_world = changed.canonical_bytes().unwrap();
        assert_eq!(control(&mut ui, &mut changed, &mut older, 2), Tap::Consumed);
        assert_eq!(older.encode(), advanced);
        assert_eq!(changed.canonical_bytes().unwrap(), advanced_world);

        for p in [emitter, hostile] {
            assert_eq!(tap(&mut ui, &mut world, &mut journal, p), Tap::Consumed);
        }
        assert_eq!(journal.encode(), initial);
        assert_eq!(world.canonical_bytes().unwrap(), initial_state);
        assert!(
            ui.wardglint_cue.is_none(),
            "selecting/previewing never draws a strike"
        );
        let Tap::Action(Receipt::Wardglint(plan)) = control(&mut ui, &mut world, &mut journal, 2)
        else {
            panic!("explicit in-HUD confirmation did not record the native hit");
        };
        assert_eq!(
            plan.request,
            Request {
                town: 1,
                defender: 8,
                hostile: 6
            }
        );
        assert_eq!(
            plan.outcome,
            Outcome::Hit {
                victim: 6,
                amount: 8
            }
        );
        assert_eq!(world.civilizations().towns()[0].wood, 2);
        let after = journal.encode();
        let now = ui.wardglint_cue.unwrap().started;
        let cue = ui.wardglint_cue.take().unwrap();
        assert_eq!(cue.tiles, [(8, 8), (11, 8)]);
        let atlas = StudioAtlas::bake(world.seed()).unwrap();
        let no_effect = ui.frame(&world, &atlas, camera, pane);
        let mut art = Vec::new();
        cue.append(world.tick(), now, camera, pane, &mut art);
        assert_eq!(art.len(), 10);
        assert!(art.iter().all(|q| q.flags == 0
            && q.x0 >= 0.0
            && q.y0 >= 0.0
            && q.x1 <= f32::from(pane[0])
            && q.y1 <= f32::from(pane[1])));
        let mut expired = Vec::new();
        cue.append(
            world.tick(),
            now + WardglintCue::LIFETIME,
            camera,
            pane,
            &mut expired,
        );
        cue.append(world.tick() + 1, now, camera, pane, &mut expired);
        assert!(expired.is_empty());
        ui.wardglint_cue = Some(WardglintCue {
            started: now - WardglintCue::LIFETIME,
            ..cue
        });
        assert_eq!(ui.frame(&world, &atlas, camera, pane), no_effect);
        ui.wardglint_cue = Some(cue);
        ui.cancel_wardglint();
        assert!(ui.wardglint_cue.is_none());
        assert_eq!(journal.encode(), after);
        assert_eq!(&after[..4], b"ABJ3");
        assert_eq!(control(&mut ui, &mut world, &mut journal, 2), Tap::Consumed);
        assert_eq!(journal.encode(), after);
        let (mut cold_log, mut cold) = Journal::reopen(&after).unwrap();
        assert_eq!(cold_log.encode(), after);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        cold_log.advance(&mut cold).unwrap();
        journal.advance(&mut world).unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }
}

#[cfg(test)]
mod farmhand_hud_tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        hud::Action,
        journal::{Command, Journal, Receipt},
        Preset,
    };
    use eidolith::entropy::EntropyMaterial;

    #[test]
    fn farmhand_hud_orders_only_exact_owned_plot_and_clears_only_town_center() {
        let (seed, side, preset) = (4507, 32, Preset::BoxWorld);
        let mut world = World::new(seed, preset, side).unwrap();
        let mut journal = Journal::new(seed, preset, side).unwrap();
        let (x, y) = (8..18)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .into_iter()
                    .all(|(a, b)| {
                        world.cell(a, b).is_some_and(|c| {
                            c.material == EntropyMaterial::Soil
                                && c.water_mu == 0
                                && c.soil_moisture_mu >= 260
                                && (120..=320).contains(&c.temp_d10)
                        })
                    })
            })
            .unwrap();
        let Receipt::Found(town) = journal
            .commit(
                &mut world,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Dawnfolk,
                },
            )
            .unwrap()
        else {
            panic!("native town");
        };
        let Receipt::CropPlanted(plot) = journal
            .commit(
                &mut world,
                Command::PlantCrop {
                    town,
                    x: x + 1,
                    y: y + 1,
                },
            )
            .unwrap()
        else {
            panic!("native crop");
        };
        let mut ui = WorldUi::default();
        let pane = [420, 540];
        let camera = Camera::fit(side, pane);
        let origin = camera.origin(pane);
        let tile = |x, y| {
            [
                origin[0] + (f32::from(x) + 0.5) * camera.pitch(),
                origin[1] + (f32::from(y) + 0.5) * camera.pitch(),
            ]
        };
        let menu = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, target| {
            for _ in 0..16 {
                let (p, wanted) = ui.hud.farmhand_test_control(pane, target);
                assert_eq!(ui.tap(w, j, camera, pane, p).unwrap(), Tap::Consumed);
                if wanted {
                    return;
                }
            }
            panic!("unreachable paged farmhand tool");
        };
        let home = tile(x, y);
        let bed = tile(x + 1, y + 1);

        menu(&mut ui, &mut world, &mut journal, None);
        menu(
            &mut ui,
            &mut world,
            &mut journal,
            Some(Action::AssignFarmhand),
        );
        let initial = journal.encode();
        let initial_state = world.canonical_bytes().unwrap();
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, home)
                .unwrap(),
            Tap::Consumed
        );
        assert!(ui.hud.farmhand_test_heading().contains("owned crop plot"));
        assert_eq!(journal.encode(), initial);
        assert_eq!(world.canonical_bytes().unwrap(), initial_state);

        assert!(matches!(
            ui.tap(&mut world, &mut journal, camera, pane, bed),
            Ok(Tap::Action(_))
        ));
        let order = world.farmhand(town).unwrap();
        assert_eq!(order.plot, plot);
        assert!(world
            .civilizations()
            .workers()
            .iter()
            .any(|w| w.id == order.worker && w.town == town));
        ui.hud.refresh_farmhand_status(&world);
        let caption = ui.hud.farmhand_test_heading();
        assert!(caption.contains(&format!("Worker #{}", order.worker)));
        assert!(caption.contains(&format!("plot #{}", order.plot)));
        assert!(
            caption.contains("away"),
            "worker is not teleported to a plot"
        );
        let ordered = journal.encode();
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, bed).unwrap(),
            Tap::Consumed
        );
        assert_eq!(journal.encode(), ordered);

        menu(
            &mut ui,
            &mut world,
            &mut journal,
            Some(Action::ClearFarmhand),
        );
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, bed).unwrap(),
            Tap::Consumed
        );
        assert_eq!(world.farmhand(town), Some(order));
        assert_eq!(journal.encode(), ordered);
        assert!(matches!(
            ui.tap(&mut world, &mut journal, camera, pane, home),
            Ok(Tap::Action(_))
        ));
        assert!(world.farmhand(town).is_none());
        assert!(ui
            .hud
            .farmhand_test_heading()
            .contains("No active farmhand"));
        assert_eq!(world.crops().unwrap().plots()[0].id(), plot);
        let cleared = journal.encode();
        let (cold_log, cold) = Journal::reopen(&cleared).unwrap();
        assert_eq!(cold_log.encode(), cleared);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }
}

#[cfg(test)]
mod migrate_hud_tests {
    use super::*;
    use crate::{
        civilizations::{Culture, MigrationPhase},
        journal::{Command, Journal, Receipt},
        migrant_test_support::fixture,
        Preset,
    };

    #[test]
    fn civic_expansion_is_explicit_off_by_default_and_round_trips_from_compact_hud() {
        let (seed, preset, side) = (4507, Preset::BoxWorld, 32);
        let mut world = World::new(seed, preset, side).unwrap();
        let mut journal = Journal::new(seed, preset, side).unwrap();
        let pane = [320, 440];
        let camera = Camera::fit(side, pane);
        let mut ui = WorldUi::default();
        assert!(!world.civic_expansion());
        assert!(world.civilizations().towns().is_empty());
        let before = journal.encode();
        let state_before = world.canonical_bytes().unwrap();
        assert_eq!(&before[..4], b"ABJ1");
        let (_, legacy) = Journal::reopen(&before).unwrap();
        assert!(!legacy.civic_expansion());
        assert_eq!(legacy.canonical_bytes().unwrap(), state_before);
        let (towns, _) = ui.hud.migrant_test_control(pane, 0);
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, towns)
                .unwrap(),
            Tap::Consumed
        );
        let mut toggle = None;
        for _ in 0..24 {
            let (p, wanted) = ui.hud.migrant_test_control(pane, 7);
            if wanted {
                toggle = Some(p);
                break;
            }
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, p).unwrap(),
                Tap::Consumed
            );
        }
        let toggle = toggle.expect("compact Towns pager reaches expansion rule");
        assert_eq!(
            ui.hud.civic_expansion_test_label(pane).as_deref(),
            Some("Civic expansion Off")
        );
        assert_eq!(journal.encode(), before);
        assert_eq!(world.canonical_bytes().unwrap(), state_before);
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, toggle)
                .unwrap(),
            Tap::Action(Receipt::CivicExpansionSet(true))
        );
        assert!(world.civic_expansion());
        assert_eq!(
            ui.hud.civic_expansion_test_label(pane).as_deref(),
            Some("Civic expansion On")
        );
        let enabled = journal.encode();
        let (mut cold_log, mut cold) = Journal::reopen(&enabled).unwrap();
        assert!(cold.civic_expansion());
        assert_eq!(cold_log.encode(), enabled);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        for _ in 0..32 {
            journal.advance(&mut world).unwrap();
            cold_log.advance(&mut cold).unwrap();
        }
        assert!(world.migration_status().is_none());
        assert!(world.civilizations().towns().is_empty());
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, toggle)
                .unwrap(),
            Tap::Action(Receipt::CivicExpansionSet(false))
        );
        assert!(!world.civic_expansion());
        assert_eq!(
            ui.hud.civic_expansion_test_label(pane).as_deref(),
            Some("Civic expansion Off")
        );
        let off = journal.encode();
        let (cold_log, cold) = Journal::reopen(&off).unwrap();
        assert_eq!(cold_log.encode(), off);
        assert!(!cold.civic_expansion());
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn migration_confirmation_uses_exact_live_worker_and_paid_kit_before_recalling_moved_lease() {
        for pane in [[320, 440], [640, 640]] {
            confirm_real_migration(pane);
        }
    }

    fn confirm_real_migration(pane: [u16; 2]) {
        let (mut journal, mut world, worker) = fixture::prepared();
        let home = fixture::HOME;
        let destination = fixture::SITE;
        let side = world.side();
        let mut ui = WorldUi::default();
        let camera = Camera::fit(side, pane);
        let [ox, oy] = camera.origin(pane);
        let screen = |(x, y): (u16, u16)| {
            [
                ox + (f32::from(x) + 0.5) * camera.pitch(),
                oy + (f32::from(y) + 0.5) * camera.pitch(),
            ]
        };
        let navigate = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, action| {
            for _ in 0..24 {
                let (point, wanted) = ui.hud.migrant_test_control(pane, action);
                if wanted {
                    return point;
                }
                assert_eq!(ui.tap(w, j, camera, pane, point).unwrap(), Tap::Consumed);
            }
            panic!("migrant command {action} unreachable on {pane:?}");
        };
        let choose = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, action| {
            let point = navigate(ui, w, j, action);
            assert_eq!(ui.tap(w, j, camera, pane, point).unwrap(), Tap::Consumed);
        };
        let base = journal.encode();
        let before = world.canonical_bytes().unwrap();
        let stock = world.civilizations().towns()[0];
        assert!(stock.residents >= 4);
        for action in [0, 1] {
            choose(&mut ui, &mut world, &mut journal, action);
        }
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, screen(home))
                .unwrap(),
            Tap::Consumed
        );
        // Each displayed ID is real and the same one can be chosen even if
        // multiple residents share the source tile. No implicit reservation.
        for _ in 0..16 {
            if ui.hud.migrant_test_pick() == Some((worker, false)) {
                break;
            }
            choose(&mut ui, &mut world, &mut journal, 2);
        }
        assert_eq!(ui.hud.migrant_test_pick(), Some((worker, false)));
        choose(&mut ui, &mut world, &mut journal, 3);
        assert_eq!(ui.hud.migrant_test_pick(), Some((worker, true)));
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, screen(destination))
                .unwrap(),
            Tap::Consumed
        );
        let confirm = navigate(&mut ui, &mut world, &mut journal, 6);
        assert_eq!(
            ui.hud.migrant_test_confirm_label(pane).as_deref(),
            Some(format!("Send #{worker} 8F/4W").as_str())
        );
        assert_eq!(journal.encode(), base);
        assert_eq!(world.canonical_bytes().unwrap(), before);
        assert!(world.migration_status().is_none());
        let Tap::Action(Receipt::MigrantLaunched(lease)) = ui
            .tap(&mut world, &mut journal, camera, pane, confirm)
            .unwrap()
        else {
            panic!("explicit confirmation must launch the native lease");
        };
        assert_eq!(
            Journal::describe(&journal.encode()).unwrap().actions,
            Journal::describe(&base).unwrap().actions + 1
        );
        assert!(ui.hud.migrant_test_confirm_label(pane).is_none());
        let active = world.migration_status().unwrap();
        assert_eq!(
            (active.lease_id, active.worker_id, active.position),
            (lease, worker, Some(home))
        );
        assert_eq!(active.destination, destination);
        let paid = world.civilizations().towns()[0];
        let name = crate::civilizations::worker_name(worker, paid.culture);
        let town = world.town_name(paid.id).unwrap();
        assert_eq!(
            ui.last_outcome().unwrap().summary,
            format!("{name} set out for land east of {town}")
        );
        assert_eq!((stock.food - paid.food, stock.wood - paid.wood), (8, 4));
        assert_eq!(stock.residents, paid.residents);
        assert_eq!(world.civilizations().towns().len(), 1);

        journal.advance(&mut world).unwrap();
        let moved = world.migration_status().unwrap().position.unwrap();
        assert_ne!(moved, home);
        let before_recall = journal.encode();
        let before_stock = world.civilizations().towns()[0];
        choose(&mut ui, &mut world, &mut journal, 5);
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, screen(home))
                .unwrap(),
            Tap::Consumed
        );
        assert!(ui.hud.migrant_test_confirm_label(pane).is_none());
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, screen(moved))
                .unwrap(),
            Tap::Consumed
        );
        let confirm = navigate(&mut ui, &mut world, &mut journal, 6);
        assert_eq!(
            ui.hud.migrant_test_confirm_label(pane).as_deref(),
            Some(format!("Recall #{lease}").as_str())
        );
        assert_eq!(journal.encode(), before_recall);
        assert_eq!(
            ui.tap(&mut world, &mut journal, camera, pane, confirm)
                .unwrap(),
            Tap::Action(Receipt::MigrantRecallRequested(lease))
        );
        assert_eq!(
            ui.last_outcome().unwrap().summary,
            format!("Recall requested · {name} back to {town}")
        );
        assert_eq!(
            world.civilizations().towns()[0],
            before_stock,
            "recall only requests return; no immediate refund"
        );
        assert_eq!(
            world.migration_status().unwrap().phase,
            MigrationPhase::RecallRequested
        );
        let after = journal.encode();
        assert_eq!(
            Journal::describe(&after).unwrap().actions,
            Journal::describe(&before_recall).unwrap().actions + 1
        );
        let (reopened, cold) = Journal::reopen(&after).unwrap();
        assert_eq!(reopened.encode(), after);
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn exact_migrant_picker_cycles_real_nonleaders_and_cancels_without_spending() {
        let (seed, preset, side) = (4507, Preset::BoxWorld, 64);
        let mut journal = Journal::new(seed, preset, side).unwrap();
        let mut world = World::new(seed, preset, side).unwrap();
        let Receipt::Found(source) = journal
            .commit(
                &mut world,
                Command::Found {
                    x: 27,
                    y: 30,
                    culture: Culture::Dawnfolk,
                },
            )
            .unwrap()
        else {
            panic!("public native town");
        };
        let leader = world.civilizations().leader(source).unwrap().worker_id;
        let before = journal.encode();
        let canonical = world.canonical_bytes().unwrap();
        let pane = [320, 440];
        let camera = Camera::fit(side, pane);
        let [ox, oy] = camera.origin(pane);
        let tile = |x: f32, y: f32| {
            [
                ox + (x + 0.5) * camera.pitch(),
                oy + (y + 0.5) * camera.pitch(),
            ]
        };
        let mut ui = WorldUi::default();
        let click = |ui: &mut WorldUi, world: &mut World, journal: &mut Journal, p| {
            assert_eq!(
                ui.tap(world, journal, camera, pane, p).unwrap(),
                Tap::Consumed
            );
        };
        let menu = |ui: &mut WorldUi, world: &mut World, journal: &mut Journal, id| {
            for _ in 0..24 {
                let (p, wanted) = ui.hud.migrant_test_control(pane, id);
                click(ui, world, journal, p);
                if wanted {
                    return;
                }
            }
            panic!("migrant control not reachable on compact pane");
        };
        for id in [0, 1] {
            menu(&mut ui, &mut world, &mut journal, id);
        }
        // A neighboring claimed tile is not a source selection.
        click(&mut ui, &mut world, &mut journal, tile(28.0, 30.0));
        assert_eq!(ui.hud.migrant_test_pick(), None);
        click(&mut ui, &mut world, &mut journal, tile(27.0, 30.0));
        let (first, false) = ui.hud.migrant_test_pick().unwrap() else {
            panic!("explicit pick required");
        };
        assert_ne!(first, leader);
        menu(&mut ui, &mut world, &mut journal, 2);
        let (second, false) = ui.hud.migrant_test_pick().unwrap() else {
            panic!("cycled but unlocked");
        };
        assert_ne!(first, second);
        assert_ne!(second, leader);
        menu(&mut ui, &mut world, &mut journal, 3);
        assert_eq!(ui.hud.migrant_test_pick(), Some((second, true)));
        // No capacity/route is inferred for this still-claimed site.
        click(&mut ui, &mut world, &mut journal, tile(28.0, 30.0));
        assert_eq!(ui.hud.migrant_test_pick(), Some((second, true)));
        menu(&mut ui, &mut world, &mut journal, 4);
        assert_eq!(ui.hud.migrant_test_pick(), None);
        click(&mut ui, &mut world, &mut journal, tile(27.0, 30.0));
        assert!(ui.hud.migrant_test_pick().is_some());
        ui.set_paused(false);
        assert_eq!(ui.hud.migrant_test_pick(), None);
        click(&mut ui, &mut world, &mut journal, tile(27.0, 30.0)); // refuses while playing
        assert_eq!(ui.hud.migrant_test_pick(), None);
        ui.set_paused(true);
        menu(&mut ui, &mut world, &mut journal, 5);
        click(&mut ui, &mut world, &mut journal, tile(27.0, 30.0)); // no active lease to recall
        assert!(world.migration_status().is_none());
        assert_eq!(journal.encode(), before);
        assert_eq!(world.canonical_bytes().unwrap(), canonical);
    }
}

#[cfg(test)]
#[test]
fn siltweave_weather_hud_reports_no_transfer_on_dry_native_terrain() {
    use crate::{journal::Journal, Preset};
    let (seed, preset, side) = (9, Preset::BoxWorld, 32);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut journal = Journal::new(seed, preset, side).unwrap();
    let camera = Camera::fit(side, [320, 440]);
    let pane = [320, 440];
    let mut ui = WorldUi::default();
    let before = journal.encode();
    let old_state = world.canonical_bytes().unwrap();
    for menu in [true, false] {
        let mut reached = false;
        for _ in 0..12 {
            let (point, wanted) = ui.hud.silt_test_control(pane, menu);
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, point)
                    .unwrap(),
                Tap::Consumed
            );
            if wanted {
                reached = true;
                break;
            }
        }
        assert!(reached, "compact Weather menu paging");
    }
    assert_eq!(ui.hud.siltweave_spec(16, 12).radius, 1);
    let [x, y] = camera.origin(pane);
    let tile = [x + 16.5 * camera.pitch(), y + 12.5 * camera.pitch()];
    assert_eq!(world.cell(16, 12).unwrap().water_mu, 0);
    assert_eq!(
        ui.tap(&mut world, &mut journal, camera, pane, tile)
            .unwrap(),
        Tap::Consumed
    );
    assert_eq!(
        ui.hud.silt_test_status(pane).as_deref(),
        Some("Silt: No deposit")
    );
    assert_eq!(&before[..4], b"ABJ1");
    assert_eq!(journal.encode(), before);
    assert_eq!(world.canonical_bytes().unwrap(), old_state);
}

#[cfg(test)]
mod close_wildlife_tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        journal::{Command, Journal, Receipt},
        studio::StudioFrame,
        Preset,
    };

    #[test]
    fn native_close_view_replaces_only_the_atlas_choice_for_a_real_animal() {
        let (seed, side, preset) = (9181, 64, Preset::Continents);
        let mut world = World::new(seed, preset, side).unwrap();
        let mut journal = Journal::new(seed, preset, side).unwrap();
        let kind = Kind::AetherDrift;
        let Receipt::Spawn(id) = journal
            .commit(&mut world, Command::Spawn { x: 22, y: 22, kind })
            .unwrap()
        else {
            panic!("native Aether Drift fixture")
        };
        let stable = (4u64 << 60) | id;
        let actor = world.bestiary().get(id).unwrap();
        let lineage = actor.organism().blueprint.genome.lineage_id.0;
        let before = world.canonical_bytes().unwrap();
        let pane = [512, 512];
        let far = Camera::fit(side, pane);
        let mut near = far;
        near.zoom_at(side, pane, [256.0; 2], 4.0);
        let get = |camera| {
            visible_overlays(&world, camera, pane, 1.0)
                .into_iter()
                .find(|o| o.stable_id == stable)
                .unwrap()
        };
        let a = get(far);
        let b = get(near);
        assert_eq!(
            (a.frame, a.motion),
            (
                StudioFrame::bestiary(kind).0,
                Some(StudioFrame::bestiary(kind).1)
            )
        );
        let close = StudioFrame::detailed_bestiary(kind, lineage).unwrap();
        assert_eq!((b.frame, b.motion), (close.0, Some(close.1)));
        assert_eq!(
            (a.feet, a.size_tiles, a.tint, a.facing_left),
            (b.feet, b.size_tiles, b.tint, b.facing_left)
        );
        assert_eq!(world.canonical_bytes().unwrap(), before);
    }
    #[test]
    fn ecology_detail_resolves_real_visible_actor_ids_without_increasing_offers() {
        let (seed, side, preset) = (4507, 64, Preset::Continents);
        let mut world = World::new(seed, preset, side).unwrap();
        let mut j = Journal::new(seed, preset, side).unwrap();
        let Receipt::Populated(1024) = j
            .commit(&mut world, Command::Populate { requested: 1024 })
            .unwrap()
        else {
            panic!("native population fixture")
        };
        let state = world.canonical_bytes().unwrap();
        let pane = [512, 512];
        let mut camera = Camera::fit(side, pane);
        camera.zoom_at(side, pane, [256.; 2], 4.);
        let mut count = 0;
        for overlay in visible_overlays(&world, camera, pane, 1.0) {
            if overlay.stable_id >> 60 != 9 {
                continue;
            }
            count += 1;
            let id = overlay.stable_id as u32;
            let actor = world.population().unwrap().actor(id).unwrap();
            let close =
                StudioFrame::detailed_bestiary(actor.kind, seed ^ u64::from(id).rotate_left(19));
            assert_eq!(
                overlay.frame,
                close.map_or(StudioFrame::bestiary(actor.kind).0, |p| p.0)
            );
            assert_eq!(
                overlay.size_tiles,
                if close.is_some() { 0.92 } else { 0.72 }
            );
            assert!(!overlay.moving);
        }
        assert!((1..=256).contains(&count));
        assert_eq!(state, world.canonical_bytes().unwrap());
    }

    #[test]
    fn m4_real_input_path_drawer_magma_drive_burst_release() {
        use crate::calamities::CalamityKind;
        use crate::hud::{Action, Category};
        let pane = [540u16, 720u16];
        let mut w =
            World::new_with_ruleset(404, Preset::BoxWorld, 48, crate::Ruleset::V020).unwrap();
        let mut j =
            Journal::new_with_ruleset(404, Preset::BoxWorld, 48, crate::Ruleset::V020).unwrap();
        // Prepare dry timber near magma site and solid ground for Cindercoil.
        for (x, y) in [(14u16, 15u16), (14, 16), (15, 16), (24, 20)] {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: crate::Tool::Paint(eidolith::entropy::EntropyMaterial::Soil),
                },
            )
            .unwrap();
        }
        j.commit(
            &mut w,
            Command::Terrain {
                x: 14,
                y: 15,
                tool: crate::Tool::Paint(eidolith::entropy::EntropyMaterial::Timber),
            },
        )
        .unwrap();
        let Receipt::Summoned(cinder) = j
            .commit(
                &mut w,
                Command::Summon {
                    kind: CalamityKind::Cindercoil,
                    x: 24,
                    y: 20,
                },
            )
            .unwrap()
        else {
            panic!("expected Cindercoil");
        };
        let camera = Camera::fit(w.side(), pane);
        let mut ui = WorldUi::default();
        let tile_screen = |x: u16, y: u16| {
            let o = camera.origin(pane);
            let p = camera.pitch();
            [o[0] + (x as f32 + 0.5) * p, o[1] + (y as f32 + 0.5) * p]
        };

        // Switching across all 6 categories writes zero journal entries.
        let before_tabs = j.encode();
        for cat in Category::ALL {
            let pt = ui.hud.category_center(pane, cat).expect("category button");
            assert_eq!(ui.tap(&mut w, &mut j, camera, pane, pt).unwrap(), Tap::Consumed);
        }
        assert_eq!(j.encode(), before_tabs);

        let select_action = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, action: Action| {
            let pre = j.encode();
            for _ in 0..8 {
                if let Some(pt) = ui.hud.action_center(pane, action) {
                    assert_eq!(ui.tap(w, j, camera, pane, pt).unwrap(), Tap::Consumed);
                    assert_eq!(j.encode(), pre, "selecting tool wrote journal entries");
                    return;
                }
                let next = ui.hud.next_page_center(pane).expect("expected drawer Next button");
                assert_eq!(ui.tap(w, j, camera, pane, next).unwrap(), Tap::Consumed);
                assert_eq!(j.encode(), pre, "paging drawer wrote journal entries");
            }
            panic!("action {action:?} not found across drawer pages");
        };

        // Select MagmaVent through real drawer tabs + pagination, tap tile (14, 16).
        let pt = ui.hud.category_center(pane, Category::Weather).unwrap();
        assert_eq!(ui.tap(&mut w, &mut j, camera, pane, pt).unwrap(), Tap::Consumed);
        select_action(&mut ui, &mut w, &mut j, Action::MagmaVent);
        let res = ui.tap(&mut w, &mut j, camera, pane, tile_screen(14, 16)).unwrap();
        assert!(matches!(res, Tap::Action(Receipt::MagmaVent(r)) if r.changed >= 1));
        assert!(ui.last_outcome().is_some_and(|o| o.accepted && o.summary.contains("Magma vent")));

        // Select Drive -> possess Cindercoil -> CalamityBurst -> cooldown reject -> ReleaseControl.
        let pt = ui.hud.category_center(pane, Category::Inspect).unwrap();
        assert_eq!(ui.tap(&mut w, &mut j, camera, pane, pt).unwrap(), Tap::Consumed);
        select_action(&mut ui, &mut w, &mut j, Action::Drive);
        let drove = ui.tap(&mut w, &mut j, camera, pane, tile_screen(24, 20)).unwrap();
        assert_eq!(drove, Tap::Action(Receipt::Driven));
        select_action(&mut ui, &mut w, &mut j, Action::CalamityBurst);
        let burst = ui.tap(&mut w, &mut j, camera, pane, tile_screen(26, 20)).unwrap();
        assert_eq!(burst, Tap::Action(Receipt::CalamityBurst(3)));
        let after_burst = j.encode();
        // Immediate second burst is rejected by cooldown with zero journal mutation.
        let _ = ui.tap(&mut w, &mut j, camera, pane, tile_screen(26, 20));
        assert_eq!(j.encode(), after_burst);
        assert!(ui.last_outcome().is_some_and(|o| !o.accepted));

        select_action(&mut ui, &mut w, &mut j, Action::ReleaseControl);
        let released = ui.tap(&mut w, &mut j, camera, pane, tile_screen(24, 20)).unwrap();
        assert_eq!(released, Tap::Action(Receipt::Released));
        assert!(w.calamities().encounters().iter().all(|e| e.boss.id != cinder || e.drive_intent().is_none()));
    }

    #[test]
    fn legacy_power_taps_announce_new_rules_without_touching_world_or_journal() {
        use crate::{
            calamities::CalamityKind,
            civilizations::VoyagePurpose,
            hud::{Action, Category},
            journal::{Command, Journal, Receipt},
            Preset, Tool,
        };
        let pane = [540, 720];
        let mut w = World::new(404, Preset::BoxWorld, 48).unwrap();
        let mut j = Journal::new(404, Preset::BoxWorld, 48).unwrap();
        for (x, y) in [(24, 20), (14, 20)] {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(eidolith::entropy::EntropyMaterial::Soil),
                },
            )
            .unwrap();
            for _ in 0..8 {
                if w.cell(x, y).unwrap().water_mu <= 32 {
                    break;
                }
                j.commit(
                    &mut w,
                    Command::Power {
                        x,
                        y,
                        power: crate::powers::Power::Dryspell,
                        direction: crate::powers::Direction::North,
                        brush: None,
                    },
                )
                .unwrap();
            }
        }
        for (kind, x) in [
            (CalamityKind::Cindercoil, 24),
            (CalamityKind::Flintskitter, 14),
        ] {
            assert!(matches!(
                j.commit(&mut w, Command::Summon { kind, x, y: 20 })
                    .unwrap(),
                Receipt::Summoned(_)
            ));
        }
        let camera = Camera::fit(w.side(), pane);
        let tile = |x: f32, y: f32| {
            let origin = camera.origin(pane);
            let p = camera.pitch();
            [origin[0] + (x + 0.5) * p, origin[1] + (y + 0.5) * p]
        };
        let bytes = j.encode();
        let canon = w.canonical_bytes().unwrap();
        let mut ui = WorldUi::default();
        let select = |ui: &mut WorldUi, w: &mut World, j: &mut Journal, cat, action| {
            ui.hud.set_dock_expanded(false);
            let button = ui.hud.category_center(pane, cat).unwrap();
            assert_eq!(ui.tap(w, j, camera, pane, button).unwrap(), Tap::Consumed);
            for _ in 0..8 {
                if let Some(button) = ui.hud.action_center(pane, action) {
                    assert_eq!(ui.tap(w, j, camera, pane, button).unwrap(), Tap::Consumed);
                    return;
                }
                let next = ui.hud.next_page_center(pane).unwrap();
                assert_eq!(ui.tap(w, j, camera, pane, next).unwrap(), Tap::Consumed);
            }
            panic!("tool {action:?} not found in drawer");
        };
        for (category, action) in [
            (Category::Weather, Action::MagmaVent),
            (Category::Inspect, Action::CalamityBurst),
            (Category::Towns, Action::Naval(VoyagePurpose::Siege)),
            (Category::Inspect, Action::Drive),
            (Category::Inspect, Action::ReleaseControl),
        ] {
            select(&mut ui, &mut w, &mut j, category, action);
            assert!(ui.last_outcome().is_none());
            assert_eq!(
                ui.tap(&mut w, &mut j, camera, pane, tile(24., 20.))
                    .unwrap(),
                Tap::Consumed,
            );
            let outcome = ui.last_outcome().unwrap();
            assert!(!outcome.accepted);
            assert_eq!(outcome.summary, WorldUi::LEGACY_POWER_GUIDANCE);
            assert_eq!(j.encode(), bytes);
            assert_eq!(w.canonical_bytes().unwrap(), canon);
        }
        select(&mut ui, &mut w, &mut j, Category::Inspect, Action::Drive);
        assert_eq!(
            ui.tap(&mut w, &mut j, camera, pane, tile(14., 20.))
                .unwrap(),
            Tap::Action(Receipt::Driven),
        );
        assert_ne!(j.encode(), bytes);
    }
}
