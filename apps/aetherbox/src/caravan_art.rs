// SPDX-License-Identifier: Apache-2.0
//! World-anchored native cart glyphs for actual, active civic caravans only.
//! Stylized cargo, not another agent, historical trail, or simulated wagon rig.
use crate::{
    civilizations::{Cargo, Culture},
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::lumen_aion::LumenQuadInstance;

const MIN_PITCH: f32 = 11.0;
const MAX_CARTS: usize = 3;
const PER_CART: usize = 16;
pub const MAX_QUADS: usize = MAX_CARTS * PER_CART;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CaravanArtStats {
    pub timber: usize,
    pub stone: usize,
    pub quads: usize,
}

#[derive(Clone, Copy)]
struct Marker {
    id: u32,
    tile: (u16, u16),
    origin_culture: Culture,
    cargo: Cargo,
}

#[derive(Clone, Copy)]
struct Piece {
    rect: [f32; 4],
    color: [f32; 4],
}

const fn shape(rect: [f32; 4], color: [f32; 4]) -> Piece {
    Piece { rect, color }
}

const SOFT_SHADOW: Piece = shape([-0.55, 0.18, 0.54, 0.34], [0.104, 0.071, 0.097, 0.31]);
const AXLE: Piece = shape([-0.46, 0.06, 0.44, 0.18], [0.202, 0.137, 0.106, 0.99]);
const BED: Piece = shape([-0.49, -0.095, 0.48, 0.092], [0.522, 0.320, 0.177, 1.0]);
const RIM: Piece = shape([-0.51, -0.108, 0.50, -0.038], [0.845, 0.615, 0.340, 1.0]);
const LEFT_WHEEL: Piece = shape([-0.36, 0.06, -0.17, 0.267], [0.126, 0.106, 0.126, 1.0]);
const RIGHT_WHEEL: Piece = shape([0.16, 0.06, 0.35, 0.267], [0.126, 0.106, 0.126, 1.0]);
const LEFT_HUB: Piece = shape([-0.299, 0.111, -0.227, 0.182], [0.663, 0.486, 0.306, 1.0]);
const RIGHT_HUB: Piece = shape([0.221, 0.111, 0.293, 0.182], [0.663, 0.486, 0.306, 1.0]);
const POST: Piece = shape([0.37, -0.61, 0.406, -0.09], [0.300, 0.217, 0.156, 1.0]);

const TIMBER_LOAD: [Piece; 6] = [
    shape([-0.39, -0.281, 0.36, -0.094], [0.490, 0.289, 0.148, 1.0]),
    shape([-0.32, -0.393, 0.29, -0.269], [0.682, 0.403, 0.177, 1.0]),
    shape([-0.405, -0.267, -0.301, -0.102], [0.727, 0.437, 0.234, 1.0]),
    shape([-0.31, -0.369, -0.234, -0.280], [0.866, 0.588, 0.307, 1.0]),
    shape([-0.147, -0.393, -0.106, -0.091], [0.302, 0.230, 0.172, 1.0]),
    shape([0.132, -0.373, 0.168, -0.094], [0.302, 0.230, 0.172, 1.0]),
];

const STONE_LOAD: [Piece; 6] = [
    shape([-0.39, -0.343, -0.11, -0.094], [0.379, 0.412, 0.494, 1.0]),
    shape([-0.323, -0.418, -0.179, -0.306], [0.577, 0.604, 0.660, 1.0]),
    shape([-0.144, -0.269, 0.36, -0.098], [0.395, 0.430, 0.507, 1.0]),
    shape([0.035, -0.445, 0.276, -0.239], [0.518, 0.548, 0.625, 1.0]),
    shape([0.098, -0.535, 0.217, -0.402], [0.668, 0.703, 0.760, 1.0]),
    shape([0.259, -0.317, 0.337, -0.184], [0.585, 0.617, 0.684, 1.0]),
];

fn ribbon(culture: Culture) -> Piece {
    let owner = match culture {
        Culture::Dawnfolk => [0.882, 0.625, 0.270, 1.0],
        Culture::Stonekin => [0.359, 0.636, 0.838, 1.0],
        Culture::Verdant => [0.363, 0.807, 0.499, 1.0],
        Culture::Emberborn => [0.848, 0.323, 0.202, 1.0],
        Culture::Mycelial => [0.759, 0.470, 0.821, 1.0],
        Culture::Rivetkin => [0.105, 0.748, 0.733, 1.0],
    };
    shape([0.402, -0.605, 0.603, -0.503], owner)
}

fn piece(p: Piece, anchor: [f32; 2], scale: f32, pane: [u16; 2]) -> Option<LumenQuadInstance> {
    let [l, t, r, b] = p.rect;
    let [red, green, blue, alpha] = p.color;
    let [x0, y0, x1, y1] = [
        (anchor[0] + l * scale).max(0.0),
        (anchor[1] + t * scale).max(0.0),
        (anchor[0] + r * scale).min(f32::from(pane[0])),
        (anchor[1] + b * scale).min(f32::from(pane[1])),
    ];
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let top = anchor[1] + t * scale;
    let lerp = |y: f32| 1.0 - 0.27 * ((y - top) / ((b - t) * scale)).clamp(0.0, 1.0);
    let high = lerp(y0);
    let low = lerp(y1);
    Some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.0,
        v0: 0.0,
        u1: 0.0,
        v1: 0.0,
        tr: red * high,
        tg: green * high,
        tb: blue * high,
        ta: alpha,
        br: red * low,
        bg: green * low,
        bb: blue * low,
        ba: alpha,
        flags: 0,
    })
}

fn emit(
    markers: impl IntoIterator<Item = Marker>,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) -> CaravanArtStats {
    let mut result = CaravanArtStats::default();
    let pitch = camera.pitch();
    let budget = MAX_FRAME_QUADS.saturating_sub(out.len()).min(MAX_QUADS);
    if pitch < MIN_PITCH || pane.contains(&0) || budget == 0 {
        return result;
    }
    let origin = camera.origin(pane);
    // Sort only the owner's bounded active registry. Ordering id-breaks equal
    // rows, not the route plan after a failed/blocked trip.
    let mut list: Vec<_> = markers.into_iter().take(MAX_CARTS).collect();
    list.sort_unstable_by_key(|marker| (marker.tile.1, marker.tile.0, marker.id));
    let scale = pitch.clamp(12.0, 56.0);
    for m in list {
        let anchor = [
            origin[0] + (f32::from(m.tile.0) + 0.5) * pitch,
            origin[1] + (f32::from(m.tile.1) + 0.63) * pitch,
        ];
        if anchor[0] + scale < 0.0
            || anchor[0] - scale > f32::from(pane[0])
            || anchor[1] + scale < 0.0
            || anchor[1] - scale > f32::from(pane[1])
        {
            continue;
        }
        let chosen = match m.cargo {
            Cargo::Timber => TIMBER_LOAD,
            Cargo::Stone => STONE_LOAD,
        };
        let parts = [SOFT_SHADOW, AXLE, BED].into_iter().chain(chosen).chain([
            RIM,
            LEFT_WHEEL,
            RIGHT_WHEEL,
            LEFT_HUB,
            RIGHT_HUB,
            POST,
            ribbon(m.origin_culture),
        ]);
        let instances: [Option<LumenQuadInstance>; PER_CART] = {
            let mut parts = parts;
            std::array::from_fn(|_| parts.next().and_then(|p| piece(p, anchor, scale, pane)))
        };
        let visible = instances.iter().flatten().count();
        if visible == 0 {
            continue;
        }
        if visible > budget.saturating_sub(result.quads) {
            break;
        }
        match m.cargo {
            Cargo::Timber => result.timber += 1,
            Cargo::Stone => result.stone += 1,
        }
        result.quads += visible;
        out.extend(instances.into_iter().flatten());
    }
    result
}

/// No carts are synthesized from trade pacts, lost cargo or old events.
/// The only identity here is the actual origin town of the active cart.
pub fn append(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) -> CaravanArtStats {
    let civ = state.civilizations();
    let markers = civ.caravans().iter().filter_map(|cart| {
        let town = civ.towns().iter().find(|town| town.id == cart.origin)?;
        if cart.position.0 >= state.side() || cart.position.1 >= state.side() {
            return None;
        }
        Some(Marker {
            id: cart.id,
            tile: cart.position,
            origin_culture: town.culture,
            cargo: cart.cargo,
        })
    });
    emit(markers, camera, pane, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark(id: u32, cargo: Cargo) -> Marker {
        Marker {
            id,
            tile: (7, 7),
            origin_culture: Culture::Verdant,
            cargo,
        }
    }
    #[test]
    fn two_distinct_cargo_profiles_share_ground_and_real_origin_color() {
        let pane = [384, 384];
        let camera = Camera::fit(16, pane);
        let mut wood = Vec::new();
        let mut rock = Vec::new();
        let t = mark(1, Cargo::Timber);
        let s = mark(1, Cargo::Stone);
        assert_eq!(
            emit([t], camera, pane, &mut wood),
            CaravanArtStats {
                timber: 1,
                stone: 0,
                quads: 16
            }
        );
        assert_eq!(
            emit([s], camera, pane, &mut rock),
            CaravanArtStats {
                timber: 0,
                stone: 1,
                quads: 16
            }
        );
        let bounds = |q: &LumenQuadInstance| [q.x0, q.y0, q.x1, q.y1];
        assert!(wood[..3]
            .iter()
            .zip(&rock)
            .all(|(a, b)| bounds(a) == bounds(b)));
        assert!(wood[3..9]
            .iter()
            .zip(&rock[3..9])
            .all(|(a, b)| bounds(a) != bounds(b)));
        assert_eq!(wood.last(), rock.last());
        let mut other = Vec::new();
        emit(
            [Marker {
                origin_culture: Culture::Stonekin,
                ..t
            }],
            camera,
            pane,
            &mut other,
        );
        assert_eq!(&wood[..15], &other[..15]);
        assert_eq!(bounds(&wood[15]), bounds(&other[15]));
        assert_ne!(wood[15].tg, other[15].tg);
    }

    #[test]
    fn absent_and_low_detail_are_empty_and_clipped_near_cart_respects_budget() {
        let pane = [512, 384];
        let camera = Camera::fit(24, pane);
        let mut q = Vec::new();
        assert_eq!(emit([], camera, pane, &mut q).quads, 0);
        assert_eq!(
            emit(
                [mark(1, Cargo::Timber)],
                Camera::fit(64, pane),
                pane,
                &mut q
            )
            .quads,
            0
        );
        let m = Marker {
            tile: (0, 23),
            ..mark(1, Cargo::Stone)
        };
        let geometry = emit([m], camera, pane, &mut q);
        assert!(geometry.quads > 0 && geometry.quads <= PER_CART);
        assert!(q.iter().all(|p| p.flags == 0
            && p.x0 >= 0.0
            && p.x1 <= 512.0
            && p.y0 >= 0.0
            && p.y1 <= 384.0));
        let mut out = vec![q[0]; MAX_FRAME_QUADS - 1];
        assert_eq!(
            emit([mark(1, Cargo::Timber)], camera, pane, &mut out).quads,
            0
        );
        let mut a = Vec::new();
        let mut b = Vec::new();
        emit(
            [mark(2, Cargo::Timber), mark(1, Cargo::Stone)],
            camera,
            pane,
            &mut a,
        );
        emit(
            [mark(1, Cargo::Stone), mark(2, Cargo::Timber)],
            camera,
            pane,
            &mut b,
        );
        assert_eq!(a, b);
    }
}
