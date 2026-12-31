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
