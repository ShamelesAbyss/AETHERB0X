//! Native harbor bustle, read only from a successful food delivery receipt.
//! These short-lived bundles confirm unloading, not inventory or capacity.
use crate::{
    civilizations::{MaritimeKind, VoyagePurpose},
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::lumen_aion::LumenQuadInstance;

const SHOW_TICKS: u64 = 3;
const MAX_HARBORS: usize = 3;
const PIECES: usize = 6;
const MIN_PITCH: f32 = 22.0;
const BUNDLES: [([f32; 4], [f32; 3]); PIECES] = [
    ([-0.17, -0.08, 0.28, 0.03], [0.17, 0.12, 0.10]), // shadow
    ([0.01, -0.26, 0.25, -0.08], [0.56, 0.36, 0.20]), // back sack
    ([0.06, -0.29, 0.19, -0.23], [0.83, 0.61, 0.34]), // tied neck
    ([-0.15, -0.18, 0.09, -0.02], [0.70, 0.49, 0.28]), // front sack
    ([-0.10, -0.22, 0.03, -0.15], [0.93, 0.71, 0.42]),
    ([-0.12, -0.08, 0.08, -0.045], [0.46, 0.30, 0.18]), // seam
];

pub(crate) fn append(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) {
    let pitch = camera.pitch();
    if pitch < MIN_PITCH || pane.contains(&0) || out.len() >= MAX_FRAME_QUADS {
        return;
    }
    let progress = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let origin = camera.origin(pane);
    let civ = state.civilizations();
    let mut seen = [0; MAX_HARBORS];
    let mut written = 0;
    let start = out.len();
    for event in civ.maritime_events().rev().take(24) {
        if written == seen.len() {
            break;
        }
        let Some(age) = state.tick().checked_sub(event.tick) else {
            continue;
        };
        if age >= SHOW_TICKS
            || event.purpose != VoyagePurpose::Supply
            || event.kind != MaritimeKind::Delivered
            || event.cargo_food == 0
            || seen[..written].contains(&event.destination)
        {
            continue;
        }
        let Some(town) = civ
            .towns()
            .iter()
            .find(|t| t.id == event.destination && t.residents > 0)
        else {
            continue;
        };
        if !state.cell(town.x, town.y).is_some_and(|c| {
            c.material.is_solid()
                && c.water_mu <= 32
                && c.lava_mu == 0
                && c.ice_mu == 0
                && !c.burning
                && !c.is_pillar
        }) {
            continue;
        }
        let [cx, cy] = [
            origin[0] + (f32::from(town.x) + 0.68) * pitch,
            origin[1] + (f32::from(town.y) + 0.93) * pitch,
        ];
        let [w, h] = pane.map(f32::from);
        let before = out.len();
        // Fade by native tick age; pause leaves the last confirmed delivery
        // visible. Rebuilding a frame cannot credit the cargo a second time.
        let shade = (1.0 - (age as f32 + progress) * 0.25).max(0.25);
        for (i, ([l, t, r, b], [tr, tg, tb])) in BUNDLES.into_iter().enumerate() {
            if out.len() >= MAX_FRAME_QUADS || out.len() - start >= PIECES * MAX_HARBORS {
                return;
            }
            let [x0, y0, x1, y1] = [
                (cx + l * pitch).max(0.0),
                (cy + t * pitch).max(0.0),
                (cx + r * pitch).min(w),
                (cy + b * pitch).min(h),
            ];
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let a = shade * if i == 0 { 0.44 } else { 0.98 };
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.,
                v0: 0.,
                u1: 0.,
                v1: 0.,
                tr,
                tg,
                tb,
                ta: a,
                br: tr,
                bg: tg,
                bb: tb,
                ba: a,
                flags: 0,
            });
        }
        if out.len() != before {
            seen[written] = town.id;
            written += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        harbor_pact,
        journal::{Command, Journal, Receipt},
    };

    #[test]
    fn only_a_paid_harbor_delivery_projects_bundles_and_cold_reopens_exactly() {
        let (mut log, mut w) = harbor_pact::prepare().unwrap();
        let pane = [512, 512];
        let mut camera = Camera::fit(w.side(), pane);
        camera.zoom_at(w.side(), pane, [256.; 2], 2.);
        let draw = |w: &World, camera| {
            let mut out = Vec::new();
            append(w, camera, pane, 1.0, &mut out);
            out
        };
        assert!(draw(&w, camera).is_empty());
        assert_eq!(
            log.commit(
                &mut w,
                Command::Supply {
                    origin: harbor_pact::ORIGIN_TOWN,
                    destination: harbor_pact::DESTINATION_TOWN,
                }
            )
            .unwrap(),
            Receipt::Voyage
        );
        let mut delivered = false;
        for _ in 0..14 {
            let receipt = w
                .civilizations()
                .maritime_events()
                .find(|r| {
                    r.kind == MaritimeKind::Delivered
                        && r.destination == harbor_pact::DESTINATION_TOWN
                })
                .copied();
            let picture = draw(&w, camera);
            if let Some(r) = receipt {
                assert!(r.cargo_food > 0);
                assert!(w.tick().abs_diff(r.tick) < SHOW_TICKS);
                assert_eq!(picture.len(), PIECES);
                assert!(picture.iter().all(|q| q.flags == 0
                    && q.x0 >= 256.0
                    && q.y0 >= 256.0
                    && q.x1 < 288.0
                    && q.y1 < 288.0));
                let far = Camera::fit(w.side(), pane);
                assert!(draw(&w, far).is_empty());
                let mut left = camera;
                left.pan(w.side(), pane, [256., 256.]);
                assert!(draw(&w, left).is_empty());
                let bytes = log.encode();
                let state = w.canonical_bytes().unwrap();
                let (replay, cold) = Journal::reopen(&bytes).unwrap();
                assert_eq!(draw(&cold, camera), picture);
                assert_eq!(replay.encode(), bytes);
                assert_eq!(w.canonical_bytes().unwrap(), state);
                assert_eq!(cold.canonical_bytes().unwrap(), state);
                for _ in 0..SHOW_TICKS {
                    log.advance(&mut w).unwrap();
                }
                assert!(draw(&w, camera).is_empty());
                delivered = true;
                break;
            }
            assert!(
                picture.is_empty(),
                "launch or transit doesn't count as delivery"
            );
            log.advance(&mut w).unwrap();
        }
        assert!(delivered);
    }
}
