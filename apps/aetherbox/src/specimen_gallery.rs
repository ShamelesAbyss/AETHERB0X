//! Shared display-only review of representative Ethelia archetypes.
//! No authoring product is installed into the active world here.
use crate::{
    specimen_studio::catalogue,
    studio_species_page::{PageError, SpeciesPage, SpeciesPose, TEX_SELECTOR},
};
use eidolith::lumen_aion::LumenQuadInstance;
use std::sync::OnceLock;

static PAGE: OnceLock<Result<SpeciesPage, PageError>> = OnceLock::new();

/// Bake once, on explicit library use, not at frame preparation time.
pub fn page() -> Result<&'static SpeciesPage, PageError> {
    PAGE.get_or_init(SpeciesPage::bake)
        .as_ref()
        .map_err(|err| *err)
}

/// Never bakes on the render path. Returns None before explicit preparation.
pub fn cached_page() -> Option<&'static SpeciesPage> {
    PAGE.get().and_then(|page| page.as_ref().ok())
}

pub fn frame(page: &SpeciesPage, pane: [u16; 2], pose: SpeciesPose) -> Vec<LumenQuadInstance> {
    if pane.contains(&0) {
        return Vec::new();
    }
    let columns = if pane[0] >= pane[1] { 9 } else { 6 };
    let rows = if columns == 9 { 6 } else { 9 };
    let [w, h] = pane.map(f32::from);
    let cell = (w / columns as f32).min(h / rows as f32) * 0.96;
    let grid = [cell * columns as f32, cell * rows as f32];
    let start = [(w - grid[0]) * 0.5, (h - grid[1]) * 0.5];
    let mut quads = Vec::with_capacity(103);
    quads.push(quad([0.0, 0.0, w, h], [0.0; 4], [0.04, 0.07, 0.09, 1.0], 0));
    for (i, entry) in catalogue().enumerate() {
        let col = (i % columns) as f32;
        let row = (i / columns) as f32;
        let x0 = start[0] + cell * (col + 0.06);
        let y0 = start[1] + cell * (row + 0.06);
        let edge = cell * 0.88;
        let accent = f32::from(entry.kingdom as u8) / 10.0;
        quads.push(quad(
            [x0, y0, x0 + edge, y0 + edge],
            [0.0; 4],
            [0.08 + 0.05 * accent, 0.12, 0.16 - 0.04 * accent, 1.0],
            0,
        ));
        if let Some(frame) = page.frame(entry, pose) {
            let inset = cell * 0.03;
            quads.push(quad(
                [x0 + inset, y0 + inset, x0 + edge - inset, y0 + edge - inset],
                frame.uv(),
                [1.0; 4],
                u32::from(TEX_SELECTOR),
            ));
        }
    }
    quads
}

fn quad(
    [x0, y0, x1, y1]: [f32; 4],
    [u0, v0, u1, v1]: [f32; 4],
    [r, g, b, a]: [f32; 4],
    flags: u32,
) -> LumenQuadInstance {
    LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0,
        v0,
        u1,
        v1,
        tr: r,
        tg: g,
        tb: b,
        ta: a,
        br: r,
        bg: g,
        bb: b,
        ba: a,
        flags,
    }
}

/// Add genuine field-registry actors to a view that has already bound the
/// immutable representative page. Phenotype-specific stills use organism_png.
pub fn append_field(
    world: &crate::World,
    page: &SpeciesPage,
    camera: crate::view::Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) -> usize {
    let Some(field) = world.field() else {
        return 0;
    };
    if pane.contains(&0) || camera.pitch() < 4.0 {
        return 0;
    }
    let progress = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let start = out.len();
    let origin = camera.origin(pane);
    let pitch = camera.pitch();
    let [w, h] = pane.map(f32::from);
    let count = field.individuals().len();
    for (slot, actor) in field.individuals().enumerate() {
        if out.len() >= crate::view::MAX_FRAME_QUADS {
            break;
        }
        let (x, y) = actor.tile();
        let (old_x, old_y) = world.field_previous_tile(actor.id()).unwrap_or((x, y));
        let moving = (x, y) != (old_x, old_y);
        use crate::field_specimens::FieldMotion::{Rooted, Water};
        let motion = actor.motion();
        let swim = (motion == Water)
            .then(|| SwimStroke::new((old_x, old_y), (x, y), progress))
            .flatten();
        let body_scale = if moving && pitch >= 12.0 && umbral_jelly(actor.entry()) {
            jelly_body_scale(progress)
        } else {
            [1.0; 2]
        };
        let pose = if motion == Rooted {
            SpeciesPose::IdleA
        } else if let Some(stroke) = swim {
            stroke.pose
        } else if moving && progress < 0.55 {
            SpeciesPose::WalkA
        } else if moving {
            SpeciesPose::WalkB
        } else if (world.tick() / 3 + actor.id()) % 2 == 0 {
            SpeciesPose::IdleA
        } else {
            SpeciesPose::IdleB
        };
        let Some(source) = (if actor.motion() == Rooted {
            page.rooted_botanical_frame()
        } else {
            page.frame(actor.entry(), pose)
        }) else {
            continue;
        };
        let [px, py] = if let Some(stroke) = swim {
            stroke.position
        } else {
            [
                f32::from(old_x) + (f32::from(x) - f32::from(old_x)) * progress + 0.50,
                f32::from(old_y)
                    + (f32::from(y) - f32::from(old_y)) * progress
                    + if motion == Water { 0.72 } else { 0.85 },
            ]
        };
        let size = (pitch * if actor.motion() == Rooted { 0.82 } else { 1.15 }).max(4.0);
        let c = crate::studio_species_page::CONTENT as f32;
        let [pivot_x, pivot_y] = source.pivot_px;
        let mirror = x < old_x;
        let [sx, sy] = body_scale.map(|axis| axis * size);
        let x0 = origin[0] + px * pitch - sx * (if mirror { c - pivot_x } else { pivot_x }) / c;
        let y0 = origin[1] + py * pitch - sy * pivot_y / c;
        if x0 >= w || y0 >= h || x0 + sx <= 0.0 || y0 + sy <= 0.0 {
            continue;
        }
        let [u0, v0, u1, v1] = source.uv();
        let (u0, u1) = if mirror { (u1, u0) } else { (u0, u1) };
        let l = x0.max(0.0);
        let r = (x0 + sx).min(w);
        let t = y0.max(0.0);
        let b = (y0 + sy).min(h);
        let uv = [
            u0 + (u1 - u0) * (l - x0) / sx,
            v0 + (v1 - v0) * (t - y0) / sy,
            u0 + (u1 - u0) * (r - x0) / sx,
            v0 + (v1 - v0) * (b - y0) / sy,
        ];
        if let Some(stroke) = swim.filter(|_| pitch >= 12.0) {
            use crate::bestiary::BiomeProfile::OpenWater;
            // A resolved escape from draining water still animates the actor,
            // but it must not draw a new water effect onto the dry origin.
            if world
                .cell(old_x, old_y)
                .is_some_and(|c| OpenWater.admits(c))
                && world.cell(x, y).is_some_and(|c| OpenWater.admits(c))
            {
                stroke.append_wake(origin, pitch, pane, count - slot, out);
            }
        }
        let vigor = 0.7 + f32::from(actor.health()) * 0.003;
        out.push(quad(
            [l, t, r, b],
            uv,
            [vigor, vigor, 1.0, 1.0],
            u32::from(TEX_SELECTOR),
        ));
    }
    out.len() - start
}

fn umbral_jelly(entry: crate::specimen_studio::CatalogEntry) -> bool {
    use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
    entry.kingdom == KingdomId::XenomorphicUnknown && entry.plan == BodyPlan::GelatinousAmoeboid
}

/// Add a low squash, elastic stretch and soft landing to the existing native
/// HopBounce frames. Only sprite proportions change around the atlas contact
/// pivot. The real movement remains the same planar tile interpolation.
fn jelly_body_scale(progress: f32) -> [f32; 2] {
    let envelope = (std::f32::consts::PI * progress).sin().max(0.0);
    let shape = -(std::f32::consts::TAU * progress).sin().powi(2)
        + 1.30 * (std::f32::consts::TAU * progress).cos().min(0.0).powi(4);
    let pulse = envelope * shape;
    [1.0 - 0.20 * pulse, 1.0 + 0.31 * pulse]
}

/// Presentation of an actual one-cell aquatic move. The representative
/// ETHELIA motion slots use the native hydrofoil wing/tail poses (the shared
/// Walk clip name is not a hoof/contact claim). Neither the stroke nor its
/// wake moves cells, affects health, or creates an additional saved state.
#[derive(Clone, Copy)]
struct SwimStroke {
    position: [f32; 2],
    direction: [f32; 2],
    progress: f32,
    pose: SpeciesPose,
}

impl SwimStroke {
    fn new(from: (u16, u16), to: (u16, u16), t: f32) -> Option<Self> {
        if u32::from(from.0.abs_diff(to.0)) + u32::from(from.1.abs_diff(to.1)) != 1 {
            return None;
        }
        let dir = [
            f32::from(to.0) - f32::from(from.0),
            f32::from(to.1) - f32::from(from.1),
        ];
        let wave = (std::f32::consts::TAU * t).sin();
        // Faster during the fin stroke, slower at mid-move glide;
        // along remains monotonic and endpoints exactly match the tile anchors.
        let along = t + 0.08 * wave;
        let scull = 0.06 * wave * (std::f32::consts::PI * t).sin();
        Some(Self {
            position: [
                f32::from(from.0) + 0.50 + dir[0] * along - dir[1] * scull,
                f32::from(from.1) + 0.72 + dir[1] * along + dir[0] * scull,
            ],
            direction: dir,
            progress: t,
            pose: if t < 0.5 {
                SpeciesPose::WalkA
            } else {
                SpeciesPose::WalkB
            },
        })
    }

    fn append_wake(
        self,
        origin: [f32; 2],
        pitch: f32,
        pane: [u16; 2],
        actors_remaining: usize,
        out: &mut Vec<LumenQuadInstance>,
    ) {
        let t = self.progress;
        let alpha = 0.36 * (std::f32::consts::PI * t).sin().max(0.0);
        if alpha <= 0.01 {
            return;
        }
        let [dx, dy] = self.direction;
        let [w, h] = pane.map(f32::from);
        // Keep wake stamps inside this move's two cardinal tiles, including
        // the starting edge where the animation is only beginning.
        let travel = t + 0.08 * (std::f32::consts::TAU * t).sin();
        for (lag, side) in [(0.14, 0.0), (0.28, -0.12), (0.28, 0.12)] {
            if out.len() >= crate::view::MAX_FRAME_QUADS.saturating_sub(actors_remaining) {
                break; // do not starve the live actors by drawing decoration
            }
            let back = travel.min(lag);
            let x = self.position[0] - dx * back - dy * side;
            let y = self.position[1] - dy * back + dx * side;
            let [hx, hy] = if dx == 0.0 {
                [0.055, 0.08]
            } else {
                [0.08, 0.055]
            };
            let x0 = (origin[0] + (x - hx) * pitch).clamp(0.0, w);
            let y0 = (origin[1] + (y - hy) * pitch).clamp(0.0, h);
            let x1 = (origin[0] + (x + hx) * pitch).clamp(0.0, w);
            let y1 = (origin[1] + (y + hy) * pitch).clamp(0.0, h);
            if x0 < x1 && y0 < y1 {
                out.push(quad(
                    [x0, y0, x1, y1],
                    [0.0; 4],
                    [0.44, 0.88, 0.93, alpha],
                    0,
                ));
            }
        }
    }
}

#[cfg(test)]
mod pelagic_tests {
    use super::*;
    use crate::bestiary::BiomeProfile::OpenWater;
    use crate::journal::{Journal, Receipt};
    use crate::presentation::{Tap, WorldUi};
    use crate::view::{Camera, MAX_FRAME_QUADS};
    use crate::{Preset, World};

    #[test]
    fn stroke_has_native_pose_changes_exact_endpoints_and_bounded_wake() {
        let from = (6, 6);
        for to in [(7, 6), (5, 6), (6, 7), (6, 5)] {
            let start = SwimStroke::new(from, to, 0.0).unwrap();
            let end = SwimStroke::new(from, to, 1.0).unwrap();
            assert_eq!(start.position, [6.0 + 0.5, 6.0 + 0.72]);
            assert_eq!(
                end.position,
                [f32::from(to.0) + 0.5, f32::from(to.1) + 0.72]
            );
            assert_ne!(start.pose, end.pose);
            let mut last = 0.0;
            for substep in 1..=20 {
                let stroke = SwimStroke::new(from, to, substep as f32 / 20.0).unwrap();
                let traveled = ((stroke.position[0] - start.position[0]) * start.direction[0])
                    + ((stroke.position[1] - start.position[1]) * start.direction[1]);
                assert!(traveled > last && traveled <= 1.00001);
                last = traveled;
                let mut wake = Vec::new();
                stroke.append_wake([0.0, 0.0], 16.0, [256, 256], 1, &mut wake);
                assert!(wake.iter().all(|q| {
                    q.flags == 0
                        && q.x0 >= f32::from(from.0.min(to.0)) * 16.0
                        && q.y0 >= f32::from(from.1.min(to.1)) * 16.0
                        && q.x1 <= f32::from(from.0.max(to.0) + 1) * 16.0
                        && q.y1 <= f32::from(from.1.max(to.1) + 1) * 16.0
                }));
            }
        }
        assert!(SwimStroke::new(from, from, 0.5).is_none());
        assert!(SwimStroke::new(from, (7, 7), 0.5).is_none());
        let stroke = SwimStroke::new(from, (7, 6), 0.3).unwrap();
        let q = quad([0.0; 4], [0.0; 4], [0.0; 4], 0);
        let mut budgeted = vec![q; MAX_FRAME_QUADS - 5];
        stroke.append_wake([0.0, 0.0], 16.0, [256, 256], 4, &mut budgeted);
        assert_eq!(budgeted.len(), MAX_FRAME_QUADS - 4);
    }

    #[test]
    fn life_menu_pelagic_swims_and_reopens_without_persisting_visual_state() {
        let side = 32;
        let seed = 4507;
        let pane = [420, 390];
        let mut world = World::new(seed, Preset::Ring, side).unwrap();
        let mut journal = Journal::new(seed, Preset::Ring, side).unwrap();
        let page = page().unwrap();
        let mut ui = WorldUi::default();
        ui.set_scene_page_ready(true);
        let camera = Camera::fit(side, pane);
        // Life → four pages forward → Pelagic. This reaches the real Android
        // shared UI, not a forced assignment to its private selected action.
        for point in std::iter::once([176.0, 367.0])
            .chain(std::iter::repeat([350.0, 341.0]).take(4))
            .chain(std::iter::once([320.0, 252.0]))
        {
            assert_eq!(
                ui.tap(&mut world, &mut journal, camera, pane, point)
                    .unwrap(),
                Tap::Consumed
            );
        }
        let wet = |w: &World, x, y| w.cell(x, y).is_some_and(|c| OpenWater.admits(c));
        let (x, y) = (2..14)
            .flat_map(|y| (2..side - 2).map(move |x| (x, y)))
            .find(|&(x, y)| wet(&world, x, y) && wet(&world, x + 1, y))
            .expect("generated ring contains open water above compact HUD");
        let pitch = camera.pitch();
        let origin = camera.origin(pane);
        let id = match ui
            .tap(
                &mut world,
                &mut journal,
                camera,
                pane,
                [
                    origin[0] + (f32::from(x) + 0.5) * pitch,
                    origin[1] + (f32::from(y) + 0.5) * pitch,
                ],
            )
            .unwrap()
        {
            Tap::Action(Receipt::SpecimenDeployed(id)) => id,
            other => panic!("expected native field deployment, got {other:?}"),
        };
        let initial = world.field().unwrap().get(id).unwrap().tile();
        let mut moved = false;
        for _ in 0..6 {
            journal.advance(&mut world).unwrap();
            let actor = world.field().unwrap().get(id).unwrap();
            if actor.tile() != initial {
                assert_eq!(actor.motion(), crate::field_specimens::FieldMotion::Water);
                assert_eq!(world.field_previous_tile(id), Some(initial));
                assert!(
                    wet(&world, initial.0, initial.1)
                        && wet(&world, actor.tile().0, actor.tile().1)
                );
                moved = true;
                break;
            }
        }
        assert!(moved);
        let state_bytes = world.canonical_bytes().unwrap();
        let command_bytes = journal.encode();
        let mut a = Vec::new();
        let mut b = Vec::new();
        assert_eq!(append_field(&world, page, camera, pane, 0.25, &mut a), 4);
        assert_eq!(append_field(&world, page, camera, pane, 0.75, &mut b), 4);
        assert_eq!(a.last().unwrap().flags, u32::from(TEX_SELECTOR));
        assert_ne!(a.last().unwrap().u0, b.last().unwrap().u0);
        assert!(a[..3].iter().all(|q| q.flags == 0));
        assert_eq!(world.canonical_bytes().unwrap(), state_bytes);
        assert_eq!(journal.encode(), command_bytes);
        let (mut cold_journal, mut cold) = Journal::reopen(&command_bytes).unwrap();
        assert_eq!(cold.canonical_bytes().unwrap(), state_bytes);
        let mut cold_frame = Vec::new();
        append_field(&cold, page, camera, pane, 0.25, &mut cold_frame);
        assert_eq!(cold_frame, a);
        journal.advance(&mut world).unwrap();
        cold_journal.advance(&mut cold).unwrap();
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
}

/// Decorative campus extensions, not separately pickable buildings.
const MAX_ARCHITECTURE_ANNEXES: usize = 32;
const CAMPUS_MIN_PITCH: f32 = 22.0;

fn completed_annexes(houses: u8) -> usize {
    usize::from(houses.saturating_sub(2).min(2))
}

fn ownership_safe(c: eidolith::entropy::EntropyCell) -> bool {
    c.material.is_solid()
        && !c.burning
        && !c.is_pillar
        && c.water_mu == 0
        && c.lava_mu == 0
        && c.ice_mu == 0
}

fn append_architecture_sprite(
    frame: crate::studio_species_page::FrameRef,
    anchor: [f32; 2],
    size: f32,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) -> bool {
    if out.len() >= crate::view::MAX_FRAME_QUADS {
        return false;
    }
    let [w, h] = pane.map(f32::from);
    let [px, py] = frame.pivot_px;
    let [x0, y0] = [anchor[0] - size * px / 28.0, anchor[1] - size * py / 28.0];
    let [l, t, r, b] = [
        x0.max(0.0),
        y0.max(0.0),
        (x0 + size).min(w),
        (y0 + size).min(h),
    ];
    if l >= r || t >= b {
        return false;
    }
    let [u0, v0, u1, v1] = frame.uv();
    let uv = [
        u0 + (u1 - u0) * (l - x0) / size,
        v0 + (v1 - v0) * (t - y0) / size,
        u0 + (u1 - u0) * (r - x0) / size,
        v0 + (v1 - v0) * (b - y0) / size,
    ];
    out.push(quad([l, t, r, b], uv, [1.0; 4], u32::from(TEX_SELECTOR)));
    true
}

#[cfg(test)]
mod jelly_tests {
    use super::*;
    use crate::journal::Journal;
    use crate::view::Camera;

    #[test]
    fn jelly_stretch_settles_to_normal_size_and_keeps_positive_dimensions() {
        assert_eq!(jelly_body_scale(0.0), [1.0, 1.0]);
        assert_eq!(jelly_body_scale(1.0), [1.0, 1.0]);
        let [w_down, h_down] = jelly_body_scale(0.25);
        let [w_up, h_up] = jelly_body_scale(0.5);
        assert!(w_down > 1.0 && h_down < 1.0 && w_up < 1.0 && h_up > 1.0);
        for t in 0..=100 {
            let [w, h] = jelly_body_scale(t as f32 / 100.0);
            assert!((0.73..=1.20).contains(&w) && (0.69..=1.41).contains(&h));
        }
    }

    #[test]
    fn wildsong_jelly_uses_native_fitted_pose_during_real_planar_move_and_exact_reopen() {
        let (mut journal, mut world) = crate::wildsong::prepare().unwrap();
        let page = page().unwrap();
        let pane = [512, 512];
        let side = world.side();
        let mut cam = Camera::fit(side, pane);
        cam.zoom_at(side, pane, [59.0, 168.0], 4.0);
        let initial = world
            .field()
            .unwrap()
            .individuals()
            .find(|a| umbral_jelly(a.entry()))
            .unwrap();
        let id = initial.id();
        let mut move_edge = None;
        for _ in 0..8 {
            journal.advance(&mut world).unwrap();
            let actor = world.field().unwrap().get(id).unwrap();
            if let Some(from) = world
                .field_previous_tile(id)
                .filter(|&from| from != actor.tile())
            {
                move_edge = Some((from, actor.tile(), actor.entry()));
                break;
            }
        }
        let (from, to, entry) = move_edge.expect("Wildsong jelly actually moves");
        assert_eq!(from.0.abs_diff(to.0) + from.1.abs_diff(to.1), 1);
        let read = |world: &crate::World, progress: f32| {
            let mut quads = Vec::new();
            append_field(world, page, cam, pane, progress, &mut quads);
            let pose = if progress < 0.55 {
                SpeciesPose::WalkA
            } else {
                SpeciesPose::WalkB
            };
            let uv = page.frame(entry, pose).unwrap().uv();
            quads
                .into_iter()
                .find(|q| {
                    q.flags == u32::from(TEX_SELECTOR)
                        && q.u0.min(q.u1) >= uv[0]
                        && q.u0.max(q.u1) <= uv[2]
                        && q.v0 >= uv[1]
                        && q.v1 <= uv[3]
                })
                .expect("actual jelly atlas quad")
        };
        let size = cam.pitch() * 1.15;
        let capture = world.canonical_bytes().unwrap();
        let packed = journal.encode();
        let (_, restored) = Journal::reopen(&packed).unwrap();
        for t in [0.25, 0.5, 0.75] {
            let q = read(&world, t);
            let w = q.x1 - q.x0;
            let h = q.y1 - q.y0;
            let [sx, sy] = jelly_body_scale(t);
            assert!((w - size * sx).abs() < 0.001);
            assert!((h - size * sy).abs() < 0.001);
            let pose = if t < 0.55 {
                SpeciesPose::WalkA
            } else {
                SpeciesPose::WalkB
            };
            let [ax, ay] = page.frame(entry, pose).unwrap().pivot_px;
            let [ox, oy] = cam.origin(pane);
            let c = crate::studio_species_page::CONTENT as f32;
            let blend = |u: u16, v: u16| f32::from(u) + (f32::from(v) - f32::from(u)) * t;
            let x = ox + (blend(from.0, to.0) + 0.50) * cam.pitch();
            let y = oy + (blend(from.1, to.1) + 0.85) * cam.pitch();
            assert!((q.x0 + w * (if to.0 < from.0 { c - ax } else { ax }) / c - x).abs() < 0.001);
            assert!((q.y0 + h * ay / c - y).abs() < 0.001);
            assert_eq!(read(&restored, t), q);
        }
        assert_eq!(world.canonical_bytes().unwrap(), capture);
        assert_eq!(restored.canonical_bytes().unwrap(), capture);
        assert_eq!(journal.encode(), packed);
    }
}

const MAX_FORT_SCARS: usize = 40;
const FORT_SCAR_MIN_PITCH: f32 = 24.0;

fn fort_scar_severity(hp: u16) -> u8 {
    let max = crate::civilizations::FORT_MAX_HP;
    if !(1..max).contains(&hp) {
        0 // untouched or gone
    } else if hp <= max / 2 {
        2
    } else {
        1
    }
}

/// Stamp a stepped fissure on real opaque Fort source pixels. The fixture
/// records damage but does not record impact location; these are decorative
/// wall cracks, not claims about hit location, wall collision, or new ruins.
fn append_fort_scars(
    hp: u16,
    anchor: [f32; 2],
    size: f32,
    pane: [u16; 2],
    opaque: impl Fn(usize, usize) -> bool,
    budget: &mut usize,
    out: &mut Vec<LumenQuadInstance>,
) {
    let severity = fort_scar_severity(hp);
    if severity == 0 || *budget == 0 {
        return;
    }
    let [px, py] = crate::settlement_architecture::PIVOT;
    let step = size / 28.0;
    let [x0, y0] = [anchor[0] - step * px, anchor[1] - step * py];
    // Pairs intentionally descend in the facade; highlight stamps are
    // shifted diagonally rather than painting a full-width health stripe.
    let primary = [
        (11, 15),
        (12, 16),
        (12, 17),
        (13, 18),
        (14, 19),
        (14, 20),
        (15, 21),
    ];
    let breach = [
        (17, 16),
        (18, 17),
        (18, 18),
        (17, 19),
        (16, 20),
        (16, 21),
        (17, 22),
    ];
    let width = f32::from(pane[0]);
    let height = f32::from(pane[1]);
    let mut stamp = |x: usize, y: usize, lit: bool| {
        if *budget == 0 || out.len() >= crate::view::MAX_FRAME_QUADS || !opaque(x, y) {
            return;
        }
        let scale = if lit { 0.64 } else { 1.08 };
        let x = x0 + step * x as f32;
        let y = y0 + step * y as f32;
        let bounds = [
            x.max(0.0),
            y.max(0.0),
            (x + step * scale).min(width),
            (y + step * scale).min(height),
        ];
        if bounds[0] >= bounds[2] || bounds[1] >= bounds[3] {
            return;
        }
        let color = if lit {
            [0.92, 0.69, 0.44, 0.71]
        } else {
            [0.074, 0.059, 0.052, 0.92]
        };
        out.push(quad(bounds, [0.0; 4], color, 0));
        *budget -= 1;
    };
    for &(x, y) in &primary {
        stamp(x, y, false);
    }
    for &(x, y) in &[(13, 16), (15, 19), (16, 21)] {
        stamp(x, y, true);
    }
    if severity == 2 {
        for &(x, y) in &breach {
            stamp(x, y, false);
        }
        for &(x, y) in &[(19, 17), (18, 20), (18, 22)] {
            stamp(x, y, true);
        }
    }
}

const MAX_BUILD_SITE_QUADS: usize = 32;

fn paid_stage(
    houses: u8,
    site: Option<crate::civilizations::ConstructionSite>,
) -> Option<crate::civilizations::BuildStage> {
    site.filter(|s| {
        s.target_houses == houses.saturating_add(1)
            && s.target_houses <= 4
            && s.wood_paid > 0
            && s.stone_paid > 0
            && s.progress < s.required
    })
    .map(crate::civilizations::ConstructionSite::stage)
}

/// Presentation of the live town's paid, unfinished project. The owner stores
/// no project tile: this is an aggregate campus silhouette, not a new placed
/// building. A finished house is represented by the separate native house count.
fn append_build_site(
    stage: crate::civilizations::BuildStage,
    anchor: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    budget: &mut usize,
    out: &mut Vec<LumenQuadInstance>,
) -> usize {
    use crate::civilizations::BuildStage::{Finishing, Foundation};
    let start = out.len();
    let [cx, cy] = anchor;
    let [w, h] = pane.map(f32::from);
    let mut paint = |[l, t, r, b]: [f32; 4], value| {
        if *budget == 0 || out.len() >= crate::view::MAX_FRAME_QUADS {
            return;
        }
        let bounds = [
            (cx + l * pitch).max(0.0),
            (cy + t * pitch).max(0.0),
            (cx + r * pitch).min(w),
            (cy + b * pitch).min(h),
        ];
        if bounds[0] >= bounds[2] || bounds[1] >= bounds[3] {
            return;
        }
        out.push(quad(bounds, [0.0; 4], value, 0));
        *budget -= 1;
    };
    let shadow = [0.12, 0.10, 0.08, 0.52];
    let stone = [0.54, 0.48, 0.35, 0.96];
    let cut = [0.73, 0.65, 0.48, 1.0];
    let timber = [0.44, 0.28, 0.15, 1.0];
    let grain = [0.72, 0.52, 0.30, 1.0];
    let cloth = [0.61, 0.48, 0.30, 0.78];
    paint([-0.38, -0.12, 0.37, 0.02], shadow);
    paint([-0.34, -0.17, 0.32, -0.08], stone);
    paint([-0.33, -0.15, -0.25, -0.09], cut);
    paint([0.22, -0.17, 0.32, -0.09], cut);
    paint([-0.05, -0.13, 0.07, -0.07], cut);
    if stage != Foundation {
        paint([-0.30, -0.43, -0.25, -0.10], timber);
        paint([0.24, -0.43, 0.29, -0.10], timber);
        paint([-0.29, -0.44, 0.28, -0.38], grain);
        paint([-0.13, -0.30, 0.13, -0.25], grain);
        paint([-0.25, -0.27, -0.11, -0.22], timber);
        paint([0.11, -0.35, 0.25, -0.30], timber);
    }
    if stage == Finishing {
        paint([-0.24, -0.52, 0.23, -0.42], cloth);
        paint([-0.14, -0.60, 0.16, -0.50], cloth);
        paint([-0.09, -0.65, 0.09, -0.57], grain);
    }
    out.len() - start
}

/// Draw a Fort only when the town actually paid for native protection.
pub fn append_architecture(
    world: &crate::World,
    page: &SpeciesPage,
    camera: crate::view::Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    let pitch = camera.pitch();
    if pitch < 2.0 || pane.contains(&0) {
        return;
    }
    let origin = camera.origin(pane);
    let mut towns: Vec<_> = world
        .civilizations()
        .towns()
        .iter()
        .filter(|t| t.residents > 0)
        .collect();
    towns.sort_unstable_by_key(|t| (t.y, t.x, t.id));
    // Never let added detail exhaust slots reserved for the original civic scene.
    let mut annex_budget = MAX_ARCHITECTURE_ANNEXES
        .min(crate::view::MAX_FRAME_QUADS.saturating_sub(out.len().saturating_add(towns.len())));
    let mut scar_budget = MAX_FORT_SCARS.min(
        crate::view::MAX_FRAME_QUADS.saturating_sub(
            out.len()
                .saturating_add(towns.len())
                .saturating_add(annex_budget),
        ),
    );
    let mut build_budget = MAX_BUILD_SITE_QUADS.min(
        crate::view::MAX_FRAME_QUADS.saturating_sub(
            out.len()
                .saturating_add(towns.len())
                .saturating_add(annex_budget)
                .saturating_add(scar_budget),
        ),
    );
    for town in towns {
        if out.len() >= crate::view::MAX_FRAME_QUADS {
            return;
        }
        use crate::settlement_architecture::Tier;
        let tier = if world.civilizations().is_fortified(town.id) {
            Tier::Fort
        } else if town.houses >= 2 {
            Tier::Hall
        } else {
            Tier::Hut
        };
        let frame = page.architecture_frame(town.culture, tier);
        let size = (pitch
            * match tier {
                Tier::Fort => 1.94,
                Tier::Hall => 1.65,
                Tier::Hut => 1.28,
            })
        .max(5.0);
        let anchor = [
            origin[0] + (f32::from(town.x) + 0.5) * pitch,
            origin[1] + (f32::from(town.y) + 0.93) * pitch,
        ];
        let exact_visible = append_architecture_sprite(frame, anchor, size, pane, out);
        if exact_visible && tier == Tier::Fort && pitch >= FORT_SCAR_MIN_PITCH {
            let [x, y, w, h] = frame.rect;
            append_fort_scars(
                world.civilizations().fort_hp(town.id),
                anchor,
                size,
                pane,
                |dx, dy| dx < w && dy < h && page.image.get(x + dx, y + dy)[3] >= 192,
                &mut scar_budget,
                out,
            );
        }
        if !exact_visible
            || pitch < CAMPUS_MIN_PITCH
            || (annex_budget == 0 && build_budget == 0)
            || !world.cell(town.x, town.y).is_some_and(ownership_safe)
        {
            continue;
        }
        let mut remaining = completed_annexes(town.houses);
        let mut site = paid_stage(town.houses, world.civilizations().construction(town.id));
        for dx in [-1i16, 1] {
            if (remaining == 0 && (site.is_none() || build_budget == 0))
                || (remaining != 0 && annex_budget == 0)
            {
                break;
            }
            let Some(x) = town.x.checked_add_signed(dx) else {
                continue;
            };
            if world.civilizations().owner_at(x, town.y) != Some(town.id)
                || !world.cell(x, town.y).is_some_and(ownership_safe)
                || world
                    .civilizations()
                    .towns()
                    .iter()
                    .any(|t| t.x == x && t.y == town.y)
                || world
                    .crops()
                    .is_some_and(|p| p.plots().iter().any(|c| c.tile() == (x, town.y)))
            {
                continue;
            }
            let wing = [
                anchor[0] + f32::from(dx) * pitch * 0.86,
                anchor[1] + pitch * 0.065,
            ];
            if remaining != 0 {
                let add = page.architecture_annex(town.culture);
                if append_architecture_sprite(add, wing, pitch * 0.80, pane, out) {
                    remaining -= 1;
                    annex_budget -= 1;
                }
            } else if let Some(stage) = site {
                if append_build_site(stage, wing, pitch, pane, &mut build_budget, out) != 0 {
                    site = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod architecture_render_tests {
    use super::*;
    use crate::{civilizations::Culture, settlement_architecture, studio_species_page::FrameRef};
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    #[test]
    fn only_native_paid_unfinished_stages_draw_foundation_frame_or_roof() {
        use crate::civilizations::{BuildStage, ConstructionSite};
        let paid = ConstructionSite {
            target_houses: 3,
            progress: 0,
            required: 3,
            wood_paid: 8,
            stone_paid: 14,
        };
        assert_eq!(paid_stage(2, None), None);
        assert_eq!(paid_stage(3, Some(paid)), None);
        assert_eq!(
            paid_stage(
                2,
                Some(ConstructionSite {
                    wood_paid: 0,
                    ..paid
                })
            ),
            None
        );
        assert_eq!(
            paid_stage(
                2,
                Some(ConstructionSite {
                    progress: 3,
                    ..paid
                })
            ),
            None
        );
        for (i, stage) in [
            BuildStage::Foundation,
            BuildStage::Framing,
            BuildStage::Finishing,
        ]
        .into_iter()
        .enumerate()
        {
            let real = paid_stage(
                2,
                Some(ConstructionSite {
                    progress: i as u8,
                    ..paid
                }),
            );
            assert_eq!(real, Some(stage));
            let check = |anchor, limit| {
                let mut budget = limit;
                let mut q = Vec::new();
                let n =
                    append_build_site(real.unwrap(), anchor, 40.0, [128, 128], &mut budget, &mut q);
                assert_eq!(limit - budget, n);
                assert_eq!(n, q.len());
                q
            };
            let q = check([64., 64.], 20);
            assert_eq!(q.len(), [5, 11, 14][i]);
            assert_eq!(check([64., 64.], 2).len(), 2);
            assert!(check([-64., 32.], 20).is_empty());
            let top = q.iter().map(|p| p.y0).fold(f32::INFINITY, f32::min);
            assert!((top - [57.2, 46.4, 38.0][i]).abs() < 0.01);
            assert!(q
                .iter()
                .all(|p| p.flags == 0 && p.x0 >= 48.0 && p.x1 <= 80.0 && p.y1 <= 65.0));
        }
    }

    #[test]
    fn actual_fort_atlas_healthy_damaged_and_breached_stamps_are_bounded() {
        use crate::civilizations::FORT_MAX_HP;
        for culture in settlement_architecture::CULTURES {
            let sprite =
                settlement_architecture::bake(culture, settlement_architecture::Tier::Fort);
            let draw = |hp, budget, anchor| {
                let mut q = Vec::new();
                let mut remaining = budget;
                append_fort_scars(
                    hp,
                    anchor,
                    84.0,
                    [128, 112],
                    |x, y| sprite.get(x, y)[3] >= 192,
                    &mut remaining,
                    &mut q,
                );
                assert_eq!(remaining + q.len(), budget);
                q
            };
            assert!(draw(FORT_MAX_HP, MAX_FORT_SCARS, [64., 92.]).is_empty());
            assert!(draw(0, MAX_FORT_SCARS, [64., 92.]).is_empty());
            let hurt = draw(FORT_MAX_HP - 1, MAX_FORT_SCARS, [64., 92.]);
            let critical = draw(FORT_MAX_HP / 2, MAX_FORT_SCARS, [64., 92.]);
            assert!(hurt.len() >= 3, "barely visible {culture:?}");
            assert!(
                critical.len() > hurt.len() + 3,
                "missing heavy damage {culture:?}"
            );
            assert!(critical.iter().all(|q| q.flags == 0
                && q.x0 >= 22.0
                && q.x1 <= 106.0
                && q.y0 >= 17.0
                && q.y1 <= 101.0));
            assert_eq!(draw(1, 2, [64., 92.]).len(), 2);
            assert!(draw(1, MAX_FORT_SCARS, [-120., 92.]).is_empty());
        }
    }

    #[test]
    fn only_completed_houses_get_compound_quads_with_culture_uv_and_native_cap() {
        assert_eq!(
            (0..6).map(completed_annexes).collect::<Vec<_>>(),
            [0, 0, 0, 1, 2, 2]
        );
        assert!(ownership_safe(EntropyCell {
            material: EntropyMaterial::Soil,
            ..EntropyCell::default()
        }));
        assert!(!ownership_safe(EntropyCell {
            material: EntropyMaterial::Soil,
            water_mu: 1,
            ..EntropyCell::default()
        }));
        let frame = |c| FrameRef {
            rect: settlement_architecture::annex_rect(c),
            pivot_px: settlement_architecture::PIVOT,
            duration_ms: 0,
        };
        let h = frame(Culture::Stonekin);
        let v = frame(Culture::Verdant);
        let mut q = Vec::new();
        assert!(append_architecture_sprite(
            h,
            [56., 56.],
            42.,
            [200, 160],
            &mut q
        ));
        assert!(append_architecture_sprite(
            v,
            [56., 56.],
            42.,
            [200, 160],
            &mut q
        ));
        assert_eq!(
            [q[0].x0, q[0].y0, q[0].x1, q[0].y1],
            [q[1].x0, q[1].y0, q[1].x1, q[1].y1]
        );
        assert_ne!(
            [q[0].u0, q[0].v0, q[0].u1, q[0].v1],
            [q[1].u0, q[1].v0, q[1].u1, q[1].v1]
        );
        assert!(q.iter().all(|q| q.flags == u32::from(TEX_SELECTOR)));
        assert!(!append_architecture_sprite(
            v,
            [-80., 56.],
            42.,
            [200, 160],
            &mut q
        ));
        q.resize(crate::view::MAX_FRAME_QUADS, q[0]);
        assert!(!append_architecture_sprite(
            h,
            [56., 56.],
            42.,
            [200, 160],
            &mut q
        ));
    }
}
