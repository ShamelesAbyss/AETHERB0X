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
    for actor in field.individuals() {
        if out.len() >= crate::view::MAX_FRAME_QUADS {
            break;
        }
        let (x, y) = actor.tile();
        let (old_x, old_y) = world.field_previous_tile(actor.id()).unwrap_or((x, y));
        let moving = (x, y) != (old_x, old_y);
        use crate::field_specimens::FieldMotion::Rooted;
        let pose = if actor.motion() == Rooted {
            SpeciesPose::IdleA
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
        let px = f32::from(old_x) + (f32::from(x) - f32::from(old_x)) * progress + 0.50;
        let py = f32::from(old_y) + (f32::from(y) - f32::from(old_y)) * progress + 0.85;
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
    let [w, h] = pane.map(f32::from);
    let mut towns: Vec<_> = world
        .civilizations()
        .towns()
        .iter()
        .filter(|t| t.residents > 0)
        .collect();
    towns.sort_unstable_by_key(|t| (t.y, t.x, t.id));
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
        let [px, py] = frame.pivot_px;
        let x0 = origin[0] + (f32::from(town.x) + 0.5) * pitch - size * px / 28.0;
        let y0 = origin[1] + (f32::from(town.y) + 0.93) * pitch - size * py / 28.0;
        if x0 >= w || y0 >= h || x0 + size <= 0.0 || y0 + size <= 0.0 {
            continue;
        }
        let l = x0.max(0.0);
        let r = (x0 + size).min(w);
        let t = y0.max(0.0);
        let b = (y0 + size).min(h);
        let [u0, v0, u1, v1] = frame.uv();
        let uv = [
            u0 + (u1 - u0) * (l - x0) / size,
            v0 + (v1 - v0) * (t - y0) / size,
            u0 + (u1 - u0) * (r - x0) / size,
            v0 + (v1 - v0) * (b - y0) / size,
        ];
        out.push(quad([l, t, r, b], uv, [1.0; 4], u32::from(TEX_SELECTOR)));
    }
}
