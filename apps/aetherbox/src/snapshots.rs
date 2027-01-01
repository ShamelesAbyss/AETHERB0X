//! Offline CPU still exports. These are neither Vulkan captures nor device
//! performance evidence. Each sample comes from current authoritative state.
use crate::{
    calamities::CalamityKind,
    civilizations::Culture,
    studio::{StudioAtlas, StudioFrame},
    World,
};
use eidolith::boss_engine::BossActionState;
use eidolith_ethelia::{
    anatomy::build_organism_sdf,
    blueprint::ExpressedOrganism,
    chroma_bio::{bake_creature_ortho, generate_bio_palette},
    locomotion::{evaluate_creature_pose, CreatureClip},
};
use eidolith_prometheus::{
    iconograph::BakeConfig,
    png::{encode_rgba_png, ImageRgba},
};
use std::fmt;

pub const MAP_MAX_SIDE: u16 = 512;
pub const CREATURE_MAX_SIDE: u16 = 160;
pub const MAX_PNG_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    InvalidSize,
    MalformedAtlas,
    MissingCreature,
    InvalidPortrait,
    OutputLimit,
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SnapshotError {}

fn encode(img: &ImageRgba) -> Result<Vec<u8>, SnapshotError> {
    let bytes = encode_rgba_png(img.width as u32, img.height as u32, &img.data);
    if bytes.len() > MAX_PNG_BYTES {
        return Err(SnapshotError::OutputLimit);
    }
    Ok(bytes)
}

fn checked_atlas(atlas: &StudioAtlas) -> bool {
    let image = &atlas.image;
    image.width > 0
        && image.height > 0
        && image.width <= 1024
        && image.height <= 1024
        && image
            .width
            .checked_mul(image.height)
            .and_then(|v| v.checked_mul(4))
            == Some(image.data.len())
        && StudioFrame::ALL.into_iter().all(|f| {
            let [x, y, w, h] = atlas.rect(f);
            w > 0 && h > 0 && x + w <= image.width && y + h <= image.height
        })
}

fn mark(
    img: &mut ImageRgba,
    atlas: &StudioAtlas,
    frame: StudioFrame,
    center: [f32; 2],
    size: usize,
) {
    let [x, y, w, h] = atlas.rect(frame);
    let [cx, cy] = center.map(|v| v.round() as i32);
    let size = size as i32;
    for row in 0..size {
        for col in 0..size {
            let (px, py) = (cx + col - size / 2, cy + row - size / 2);
            if px < 0 || py < 0 || px >= img.width as i32 || py >= img.height as i32 {
                continue;
            }
            let src = atlas.image.get(
                x + col as usize * w / size as usize,
                y + row as usize * h / size as usize,
            );
            img.blend(px as usize, py as usize, src);
        }
    }
}

/// Export a whole-realm square still using the runtime Studio Atlas.
pub fn map_png(world: &World, atlas: &StudioAtlas, size: u16) -> Result<Vec<u8>, SnapshotError> {
    if !(16..=MAP_MAX_SIDE).contains(&size) || world.side() == 0 {
        return Err(SnapshotError::InvalidSize);
    }
    if !checked_atlas(atlas) {
        return Err(SnapshotError::MalformedAtlas);
    }
    let n = usize::from(size);
    let side = usize::from(world.side());
    let mut image = ImageRgba::new(n, n, [16, 24, 32, 255]);
    // Sample the world once per tile. Rasterization can then scale either
    // direction without issuing up to 262K live terrain reads.
    let tiles: Vec<_> = (0..side)
        .flat_map(|y| (0..side).map(move |x| world.cell(x as u16, y as u16)))
        .collect();
    for py in 0..n {
        let tile_y = py * side / n;
        let v = py * side % n;
        for px in 0..n {
            let tile_x = px * side / n;
            let u = px * side % n;
            let Some(cell) = tiles[tile_y * side + tile_x] else {
                continue;
            };
            let [sx, sy, w, h] = atlas.rect(StudioFrame::terrain(&cell));
            let raw = atlas.image.get(sx + u * w / n, sy + v * h / n);
            let relief =
                (cell.elevation_cm.clamp(-2400, 4800) as f32 / 22_000.0 + 0.95).clamp(0.83, 1.16);
            let shade = if cell.water_mu > 0 || cell.lava_mu > 0 || cell.burning {
                1.0
            } else {
                relief
            };
            let tint = |i: usize| {
                let ash = (i == 0) && cell.burning;
                (f32::from(raw[i]) * shade + if ash { 38.0 } else { 0.0 })
                    .clamp(0.0, 255.0)
                    .round() as u8
            };
            image.set(px, py, [tint(0), tint(1), tint(2), 255]);
        }
    }
    let pitch = n as f32 / side as f32;
    let center = |x: f32, y: f32| [(x + 0.5) * pitch, (y + 0.5) * pitch];
    let icon = (pitch * 2.0).round().clamp(5.0, 22.0) as usize;
    let civ = world.civilizations();
    for e in world.bestiary().individuals() {
        mark(
            &mut image,
            atlas,
            StudioFrame::bestiary(e.kind).0,
            center(f32::from(e.x), f32::from(e.y)),
            icon,
        );
    }
    for t in civ.towns().iter().filter(|t| t.residents > 0) {
        let at = center(f32::from(t.x), f32::from(t.y));
        let dwelling = match t.houses {
            0 | 1 => StudioFrame::Hut,
            2 => StudioFrame::Hall,
            _ => StudioFrame::Fort,
        };
        mark(&mut image, atlas, dwelling, at, icon.saturating_add(4));
        let flag = match t.culture {
            Culture::Dawnfolk => [235, 179, 95, 255],
            Culture::Stonekin => [146, 195, 221, 255],
            Culture::Verdant => [151, 214, 133, 255],
            Culture::Emberborn => [222, 121, 112, 255],
            Culture::Mycelial => [189, 148, 247, 255],
            Culture::Rivetkin => [46, 214, 201, 255],
        };
        for d in 0..3 {
            let (x, y) = (
                at[0].round() as i32 + d,
                at[1].round() as i32 - icon as i32 / 3,
            );
            if x >= 0 && y >= 0 {
                image.set(x as usize, y as usize, flag);
            }
        }
    }
    for v in civ.voyages() {
        mark(
            &mut image,
            atlas,
            StudioFrame::Boat,
            center(f32::from(v.position.0), f32::from(v.position.1)),
            icon,
        );
    }
    for e in world
        .calamities()
        .encounters()
        .iter()
        .filter(|e| e.boss.action_state != BossActionState::Defeated)
    {
        let frame = match e.kind {
            CalamityKind::Cindercoil => StudioFrame::Cindercoil,
            CalamityKind::Flintskitter => StudioFrame::Flintskitter,
        };
        // Boss world positions already use floating point tile centers.
        mark(
            &mut image,
            atlas,
            frame,
            [e.boss.x * pitch, e.boss.y * pitch],
            icon.saturating_add(8),
        );
    }
    encode(&image)
}

/// Export a whole-realm still with the current World Age's display-only
/// color grading and atmospheric veil applied on top of authoritative tiles.
/// Does not mutate simulated state.
pub fn map_graded_png(
    world: &World,
    atlas: &StudioAtlas,
    size: u16,
) -> Result<Vec<u8>, SnapshotError> {
    if !(16..=MAP_MAX_SIDE).contains(&size) || world.side() == 0 {
        return Err(SnapshotError::InvalidSize);
    }
    if !checked_atlas(atlas) {
        return Err(SnapshotError::MalformedAtlas);
    }
    let n = usize::from(size);
    let side = usize::from(world.side());
    let visual = crate::presentation::age_visual(world.age());
    let weather = world.age().weather();
    let light = f32::from(weather.daylight_permille) / 1000.0;
    let lit = 0.52 + 0.48 * light;
    let mut image = ImageRgba::new(n, n, [16, 24, 32, 255]);
    let tiles: Vec<_> = (0..side)
        .flat_map(|y| (0..side).map(move |x| world.cell(x as u16, y as u16)))
        .collect();
    let [vr, vg, vb, va] = visual.veil_rgba;
    for py in 0..n {
        let tile_y = py * side / n;
        let v = py * side % n;
        for px in 0..n {
            let tile_x = px * side / n;
            let u = px * side % n;
            let Some(cell) = tiles[tile_y * side + tile_x] else {
                continue;
            };
            let [sx, sy, w, h] = atlas.rect(StudioFrame::terrain(&cell));
            let raw = atlas.image.get(sx + u * w / n, sy + v * h / n);
            let relief =
                (cell.elevation_cm.clamp(-2400, 4800) as f32 / 22_000.0 + 0.95).clamp(0.83, 1.16);
            let shade = if cell.water_mu > 0 || cell.lava_mu > 0 || cell.burning {
                1.0
            } else {
                relief
            };
            let grade = |i: usize| {
                let mult = if i == 2 {
                    (0.58 + 0.42 * light) * visual.rgb_scale[2]
                } else {
                    lit * visual.rgb_scale[i]
                };
                let ash = if i == 0 && cell.burning { 38.0 } else { 0.0 };
                let base = (f32::from(raw[i]) * shade + ash) * mult / 255.0;
                let veil = match i {
                    0 => vr,
                    1 => vg,
                    _ => vb,
                };
                let blended = base * (1.0 - va) + veil * va;
                (blended * 255.0).clamp(0.0, 255.0).round() as u8
            };
            image.set(px, py, [grade(0), grade(1), grade(2), 255]);
        }
    }
    encode(&image)
}

/// Bake a transparent portrait from the selected active individual's own
/// expressed genome, stage and affinity palette, not a species atlas tap.
pub fn creature_png(world: &World, id: u64, size: u16) -> Result<Vec<u8>, SnapshotError> {
    let org = world
        .bestiary()
        .get(id)
        .ok_or(SnapshotError::MissingCreature)?
        .organism();
    organism_png(org, size)
}

/// Exact phenotype, independent of whether the organism is a living actor.
pub fn organism_png(org: &ExpressedOrganism, size: u16) -> Result<Vec<u8>, SnapshotError> {
    if !(24..=CREATURE_MAX_SIDE).contains(&size) {
        return Err(SnapshotError::InvalidSize);
    }
    if !org.is_valid {
        return Err(SnapshotError::InvalidPortrait);
    }
    let palette = generate_bio_palette(
        org.blueprint.kingdom,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let pose = evaluate_creature_pose(org, CreatureClip::Idle, 0);
    let sdf = build_organism_sdf(org, &palette, &pose.hints, -0.38, 0.0);
    let (eye, target, span) = sdf.auto_camera(0.34);
    let n = usize::from(size);
    let cfg = BakeConfig {
        width: n,
        height: n,
        supersample: 1,
        eye,
        target,
        world_width: span,
        world_height: span,
        ..BakeConfig::default()
    };
    let mut portrait = bake_creature_ortho(&sdf, &cfg, &palette).sprite;
    // Clear the outer pixel for safe sheet insertion and canonical transparent
    // margins; retain the silhouette's actual inner alpha and pigment.
    for i in 0..n {
        portrait.set(i, 0, [0; 4]);
        portrait.set(i, n - 1, [0; 4]);
        portrait.set(0, i, [0; 4]);
        portrait.set(n - 1, i, [0; 4]);
    }
    if !portrait.data.chunks_exact(4).any(|px| px[3] > 0) {
        return Err(SnapshotError::InvalidPortrait);
    }
    encode(&portrait)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bestiary::Kind, Input, Preset, Tool};
    use eidolith_ethelia::png_fast::decode_rgba_png;

    #[test]
    fn map_decodes_is_repeatable_and_uses_current_tile_material() {
        let mut w = World::new(71, Preset::BoxWorld, 32).unwrap();
        let atlas = StudioAtlas::bake(w.seed()).unwrap();
        for n in [0, 15, 513] {
            assert_eq!(map_png(&w, &atlas, n), Err(SnapshotError::InvalidSize));
        }
        let snapshot = w.canonical_bytes().unwrap();
        let first = map_png(&w, &atlas, 96).unwrap();
        assert_eq!(first, map_png(&w, &atlas, 96).unwrap());
        assert_eq!(snapshot, w.canonical_bytes().unwrap());
        let first = decode_rgba_png(&first).unwrap();
        assert_eq!((first.width, first.height), (96, 96));
        assert!(first.data.chunks_exact(4).all(|p| p[3] == 255));
        let (x, y) = (16, 16);
        w.apply(Input {
            tick: 0,
            x,
            y,
            tool: Tool::Lava,
        })
        .unwrap();
        let changed = decode_rgba_png(&map_png(&w, &atlas, 96).unwrap()).unwrap();
        assert_ne!(first.get(49, 49), changed.get(49, 49));
        assert_eq!(first.get(0, 0), changed.get(0, 0));
        let mut broken = atlas;
        broken.image.data.clear();
        assert_eq!(map_png(&w, &broken, 96), Err(SnapshotError::MalformedAtlas));
    }

    #[test]
    fn selected_active_individual_has_exact_repeat_and_clear_alpha() {
        let mut w = World::new(13, Preset::BoxWorld, 32).unwrap();
        let mut ids = Vec::new();
        'world: for y in 0..w.side() {
            for x in 0..w.side() {
                if let Ok(id) = w.spawn(Kind::AetherDrift, x, y) {
                    ids.push(id);
                    if ids.len() == 2 {
                        break 'world;
                    }
                }
            }
        }
        assert_eq!(ids.len(), 2);
        let id = ids[0];
        assert_eq!(creature_png(&w, id, 0), Err(SnapshotError::InvalidSize));
        assert_eq!(
            creature_png(&w, id, CREATURE_MAX_SIDE + 1),
            Err(SnapshotError::InvalidSize)
        );
        assert_eq!(
            creature_png(&w, u64::MAX, 64),
            Err(SnapshotError::MissingCreature)
        );
        let before = w.canonical_bytes().unwrap();
        let a = creature_png(&w, id, 64).unwrap();
        assert_eq!(a, creature_png(&w, id, 64).unwrap());
        assert_ne!(a, creature_png(&w, ids[1], 64).unwrap());
        assert_eq!(before, w.canonical_bytes().unwrap());
        let decoded = decode_rgba_png(&a).unwrap();
        assert_eq!((decoded.width, decoded.height), (64, 64));
        assert_eq!(decoded.get(0, 0), [0; 4]);
        assert!(decoded.data.chunks_exact(4).any(|p| p[3] > 0));
    }
}
