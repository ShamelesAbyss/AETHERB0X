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
        let x0 = origin[0] + px * pitch - size * (if mirror { c - pivot_x } else { pivot_x }) / c;
        let y0 = origin[1] + py * pitch - size * pivot_y / c;
        if x0 >= w || y0 >= h || x0 + size <= 0.0 || y0 + size <= 0.0 {
            continue;
        }
        let [u0, v0, u1, v1] = source.uv();
        let (u0, u1) = if mirror { (u1, u0) } else { (u0, u1) };
        let l = x0.max(0.0);
        let r = (x0 + size).min(w);
        let t = y0.max(0.0);
        let b = (y0 + size).min(h);
        let uv = [
            u0 + (u1 - u0) * (l - x0) / size,
            v0 + (v1 - v0) * (t - y0) / size,
            u0 + (u1 - u0) * (r - x0) / size,
            v0 + (v1 - v0) * (b - y0) / size,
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
        if !exact_visible
            || pitch < CAMPUS_MIN_PITCH
            || annex_budget == 0
            || !world.cell(town.x, town.y).is_some_and(ownership_safe)
        {
            continue;
        }
        let mut remaining = completed_annexes(town.houses);
        for dx in [-1i16, 1] {
            if remaining == 0 || annex_budget == 0 {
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
            let add = page.architecture_annex(town.culture);
            let wing = [
                anchor[0] + f32::from(dx) * pitch * 0.86,
                anchor[1] + pitch * 0.065,
            ];
            if append_architecture_sprite(add, wing, pitch * 0.80, pane, out) {
                remaining -= 1;
                annex_budget -= 1;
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
