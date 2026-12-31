//! Biological surface patterns, per-species OKLab palettes, custom-palette
//! ICONOGRAPH orthographic baking, and computational aesthetic evaluation.

use crate::blueprint::{AfflictionProfile, ExpressedOrganism, SurfacePattern};
use crate::taxonomy::KingdomId;
use eidolith_prometheus::iconograph::{BakeConfig, BakeOutput};
use eidolith_prometheus::math::{
    clamp, lerp, linear_to_srgb_chan, luminance_u8, oklab_dist_sq, srgb_u8_to_oklab, to_u8_rgb,
    Mat3, Vec3, PI,
};
use eidolith_prometheus::morphos::{ambient_occlusion, raymarch, sdf_normal, soft_shadow, SdfScene};
use eidolith_prometheus::png::ImageRgba;

const BAYER_4X4: [[f32; 4]; 4] = [
    [-0.5000, 0.0000, -0.3750, 0.1250],
    [0.2500, -0.2500, 0.3750, -0.1250],
    [-0.3125, 0.1875, -0.4375, 0.0625],
    [0.4375, -0.0625, 0.3125, -0.1875],
];

/// Convert OKLCh `(L in 0..1, C in 0..0.32, h_deg in 0..360)` to linear RGB `[0..1]`.
pub fn oklch_to_linear(l: f32, c: f32, h_deg: f32) -> [f32; 3] {
    let hr = h_deg.to_radians();
    let a = c * hr.cos();
    let b = c * hr.sin();

    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let bl = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    [clamp(r, 0.0, 1.0), clamp(g, 0.0, 1.0), clamp(bl, 0.0, 1.0)]
}

/// Convert OKLCh directly to sRGB `u8` `[r, g, b]`.
pub fn oklch_to_srgb_u8(l: f32, c: f32, h_deg: f32) -> [u8; 3] {
    let lin = oklch_to_linear(l, c, h_deg);
    to_u8_rgb([
        linear_to_srgb_chan(lin[0]),
        linear_to_srgb_chan(lin[1]),
        linear_to_srgb_chan(lin[2]),
    ])
}

/// Per-species harmonious 28-color perceptual OKLab palette with cool shadow
/// shift, warm key lift, neutral structure ramp, and bioluminescent accents.
#[derive(Clone, Debug)]
pub struct CustomBioPalette {
    pub colors: [[u8; 3]; 28],
    pub labs: [[f32; 3]; 28],
    pub outline_tint: [u8; 3],
    pub primary_lin: [f32; 3],
    pub secondary_lin: [f32; 3],
    pub accent_lin: [f32; 3],
    pub belly_lin: [f32; 3],
}

/// Synthesize a cohesive 28-swatch palette tailored to a species' kingdom, hues, and affliction.
pub fn generate_bio_palette(
    kingdom: KingdomId,
    hue_primary_deg: f32,
    hue_accent_deg: f32,
    affliction: Option<&AfflictionProfile>,
) -> CustomBioPalette {
    let h1 = hue_primary_deg.rem_euclid(360.0);
    let h2 = hue_accent_deg.rem_euclid(360.0);
    let h_neutral = match kingdom {
        KingdomId::VolcanicExtreme => 18.0,
        KingdomId::CrystallineCaverns | KingdomId::OceanicAbyssal => 222.0,
        KingdomId::VerdantWoodlands => 82.0,
        _ => (h1 + 24.0).rem_euclid(360.0),
    };
    let sat_boost = match kingdom {
        KingdomId::VolcanicExtreme | KingdomId::CorruptedAfflicted => 0.16,
        KingdomId::BioluminescentFungal | KingdomId::XenomorphicUnknown => 0.18,
        KingdomId::CrystallineCaverns | KingdomId::CelestialFloating => 0.15,
        _ => 0.12,
    };
    let h_shadow = (h1 + 25.0).rem_euclid(360.0);
    let h_comp = (h1 + 150.0).rem_euclid(360.0);
    let h_aff = affliction.map(|a| a.hue_shift_deg).unwrap_or(h_comp);

    let mut colors = [[0u8; 3]; 28];
    // 0..6: Primary body ramp (cool deep shadow -> warm lit peak)
    for (i, slot) in colors.iter_mut().enumerate().take(6) {
        let t = i as f32 / 5.0;
        let l = lerp(0.16, 0.80, t);
        let c = lerp(0.05, sat_boost, (t * PI).sin().max(0.25));
        let h = lerp(h_shadow, (h1 - 12.0).rem_euclid(360.0), t);
        *slot = oklch_to_srgb_u8(l, c, h);
    }
    // 6..12: Neutral bone/bark/stone/underbelly ramp
    for i in 0..6 {
        let t = i as f32 / 5.0;
        colors[6 + i] = oklch_to_srgb_u8(lerp(0.20, 0.90, t), lerp(0.025, 0.055, t), h_neutral);
    }
    // 12..18: Accent / bioluminescent / marking ramp
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let l = lerp(0.32, 0.93, t);
        let c = lerp(0.12, 0.21, (1.0 - (t - 0.55).abs() * 1.4).max(0.3));
        colors[12 + i] = oklch_to_srgb_u8(l, c, h2);
    }
    // 18..22: Warm focal eye/highlight gold-ivory ramp
    for i in 0..4 {
        let t = i as f32 / 3.0;
        colors[18 + i] = oklch_to_srgb_u8(lerp(0.58, 0.97, t), lerp(0.13, 0.07, t), 86.0);
    }
    // 22..26: Symbiotic moss/mineral/shadow complement
    for i in 0..4 {
        let t = i as f32 / 3.0;
        colors[22 + i] = oklch_to_srgb_u8(lerp(0.24, 0.68, t), lerp(0.08, 0.14, t), (h_neutral + 48.0) % 360.0);
    }
    // 26..28: Affliction / deep crevice accents
    colors[26] = oklch_to_srgb_u8(0.26, 0.16, h_aff);
    colors[27] = oklch_to_srgb_u8(0.64, 0.22, h_aff);

    let mut labs = [[0.0f32; 3]; 28];
    for i in 0..28 {
        labs[i] = srgb_u8_to_oklab(colors[i]);
    }
    let outline_tint = oklch_to_srgb_u8(0.14, 0.055, (h1 + 210.0).rem_euclid(360.0));

    CustomBioPalette {
        colors,
        labs,
        outline_tint,
        primary_lin: oklch_to_linear(0.54, sat_boost, h1),
        secondary_lin: oklch_to_linear(0.36, sat_boost * 0.65, h_shadow),
        accent_lin: oklch_to_linear(0.76, 0.19, h2),
        belly_lin: oklch_to_linear(0.78, 0.055, h_neutral),
    }
}

/// Evaluate surface pattern modulation `(albedo_rgb, emissive_boost)` at a local 3D point.
pub fn eval_bio_surface_pattern(
    org: &ExpressedOrganism,
    pal: &CustomBioPalette,
    local_p: Vec3,
    normal: Vec3,
    view_dir: Vec3,
    zone: u8,
) -> ([f32; 3], f32) {
    // Zone 2 = eye/focal core (always high contrast!), Zone 3 = limb/bark, Zone 4 = crown/accent
    if zone == 2 {
        return ([1.0, 0.96, 0.72], 0.95);
    }
    if zone == 3 {
        let belly = clamp(0.5 - normal.y * 0.45, 0.0, 1.0);
        return (
            [
                lerp(pal.secondary_lin[0], pal.belly_lin[0], belly * 0.5),
                lerp(pal.secondary_lin[1], pal.belly_lin[1], belly * 0.5),
                lerp(pal.secondary_lin[2], pal.belly_lin[2], belly * 0.5),
            ],
            org.bioluminescence * 0.12,
        );
    }
    if zone == 4 {
        return (pal.accent_lin, org.bioluminescence * 0.85);
    }

    let freq = org.pattern_freq * 4.2;
    let base = pal.primary_lin;
    let acc = pal.accent_lin;
    let belly = pal.belly_lin;

    let (mut col, mut em) = match org.pattern {
        SurfacePattern::Countershaded => {
            let cs = clamp((-normal.y + 0.35) * 0.8, 0.0, 1.0);
            let stripe = ((local_p.z * freq * 0.8).sin() * 0.5 + 0.5).powf(4.0) * 0.25;
            (
                [
                    lerp(base[0], belly[0], cs * 0.75) * (1.0 - stripe) + acc[0] * stripe,
                    lerp(base[1], belly[1], cs * 0.75) * (1.0 - stripe) + acc[1] * stripe,
                    lerp(base[2], belly[2], cs * 0.75) * (1.0 - stripe) + acc[2] * stripe,
                ],
                stripe * org.bioluminescence * 0.65,
            )
        }
        SurfacePattern::TuringSpots => {
            let sx = (local_p.x * freq).sin();
            let sy = (local_p.y * freq * 0.9 + 0.7).cos();
            let sz = (local_p.z * freq).sin();
            let spot = clamp((sx * sz + sy * 0.35 - 0.32) * 3.8, 0.0, 1.0);
            (
                [
                    lerp(base[0], acc[0], spot),
                    lerp(base[1], acc[1], spot),
                    lerp(base[2], acc[2], spot),
                ],
                spot * org.bioluminescence * 0.82,
            )
        }
        SurfacePattern::WarpedStripes => {
            let warp = (local_p.y * freq * 0.6).sin() * 0.8 + (local_p.z * freq * 0.5).cos() * 0.6;
            let band = (((local_p.x * freq * 1.15 + warp).sin()) * 0.5 + 0.5).powf(3.0);
            (
                [
                    lerp(base[0], pal.secondary_lin[0], band * 0.55) + acc[0] * band * 0.35,
                    lerp(base[1], pal.secondary_lin[1], band * 0.55) + acc[1] * band * 0.35,
                    lerp(base[2], pal.secondary_lin[2], band * 0.55) + acc[2] * band * 0.35,
                ],
                band * org.bioluminescence * 0.45,
            )
        }
        SurfacePattern::VoronoiScales => {
            let u = (local_p.x * freq * 1.4).sin().abs();
            let v = (local_p.y * freq * 1.4 + local_p.z * freq).cos().abs();
            let cell = clamp(u * v * 1.8, 0.0, 1.0);
            let edge = if cell < 0.22 { 1.0 } else { 0.0 };
            (
                [
                    lerp(base[0] * 0.85, acc[0], edge * 0.85),
                    lerp(base[1] * 0.85, acc[1], edge * 0.85),
                    lerp(base[2] * 0.85, acc[2], edge * 0.85),
                ],
                edge * org.bioluminescence * 0.55,
            )
        }
        SurfacePattern::Iridescent => {
            let fresnel = (1.0 - normal.dot(-view_dir).abs()).powf(1.8);
            let shift = (fresnel * 140.0 + local_p.y * 55.0).rem_euclid(360.0);
            let ir = oklch_to_linear(0.72, 0.20, (org.hue_primary_deg + shift) % 360.0);
            let t = clamp(fresnel * 0.85 * (0.4 + org.iridescence * 0.6), 0.0, 1.0);
            (
                [lerp(base[0], ir[0], t), lerp(base[1], ir[1], t), lerp(base[2], ir[2], t)],
                fresnel * org.bioluminescence * 0.72,
            )
        }
        SurfacePattern::BiolumVeins => {
            let w1 = (local_p.x * freq + (local_p.y * freq * 0.7).sin()).sin().abs();
            let w2 = (local_p.z * freq + (local_p.x * freq * 0.8).cos()).cos().abs();
            let vein = clamp(1.0 - w1.min(w2) * 5.2, 0.0, 1.0);
            (
                [
                    lerp(pal.secondary_lin[0], acc[0], vein),
                    lerp(pal.secondary_lin[1], acc[1], vein),
                    lerp(pal.secondary_lin[2], acc[2], vein),
                ],
                vein * (0.35 + org.bioluminescence * 0.85),
            )
        }
        SurfacePattern::MossBark => {
            let up_moss = clamp((normal.y - 0.15) * 1.4, 0.0, 1.0) * (0.35 + org.moss_weathering * 0.65);
            let moss_col = [0.22, 0.56, 0.24];
            let bark = ((local_p.x * freq * 2.2).sin() * 0.15 + 0.85).clamp(0.6, 1.1);
            (
                [
                    lerp(pal.secondary_lin[0] * bark, moss_col[0], up_moss),
                    lerp(pal.secondary_lin[1] * bark, moss_col[1], up_moss),
                    lerp(pal.secondary_lin[2] * bark, moss_col[2], up_moss),
                ],
                up_moss * org.bioluminescence * 0.25,
            )
        }
        SurfacePattern::ChladniNodal => {
            // Standing-wave eigenmode interference pattern on non-terrestrial bodies
            let n = 2.0 + (org.pattern_freq * 1.5).floor();
            let m = n + 1.0;
            let u = local_p.x * 2.2;
            let v = local_p.y * 2.2 + local_p.z * 1.1;
            let amp = ((n * PI * u * 0.5).sin() * (m * PI * v * 0.5).sin()
                - (m * PI * u * 0.5).sin() * (n * PI * v * 0.5).sin())
            .abs();
            let node = clamp(1.0 - amp * 3.2, 0.0, 1.0);
            (
                [
                    lerp(base[0], acc[0], node),
                    lerp(base[1], acc[1], node),
                    lerp(base[2], acc[2], node),
                ],
                node * (0.45 + org.bioluminescence * 0.80),
            )
        }
    };

    // Subtle iridescence glint across all patterns if iridescence gene is high
    if org.iridescence > 0.35 && org.pattern != SurfacePattern::Iridescent {
        let f = (1.0 - normal.dot(-view_dir).abs()).powf(2.4) * (org.iridescence - 0.35) * 0.6;
        col[0] = lerp(col[0], acc[0], f);
        col[1] = lerp(col[1], acc[1], f);
        col[2] = lerp(col[2], acc[2], f);
    }
    em = clamp(em, 0.0, 1.35);
    (col, em)
}

fn nearest_bio_color(rgb: [u8; 3], pal: &CustomBioPalette) -> [u8; 3] {
    let lab = srgb_u8_to_oklab(rgb);
    let mut best_i = 0usize;
    let mut best_d = f32::INFINITY;
    for (i, &pl) in pal.labs.iter().enumerate() {
        let d = oklab_dist_sq(lab, pl);
        if d < best_d {
            best_d = d;
            best_i = i;
        }
    }
    pal.colors[best_i]
}

fn mat_debug_rgb(mat: u8) -> [u8; 3] {
    match mat {
        0 => [16, 18, 28],
        2 => [164, 174, 188],
        3 => [152, 98, 60],
        4 => [82, 188, 92],
        6 => [84, 240, 232],
        9 => [174, 92, 224],
        10 => [236, 98, 52],
        11 => [212, 68, 198],
        _ => [180, 188, 200],
    }
}

/// Render an SDF scene with a species-specific `CustomBioPalette`, Bayer 4x4
/// material-aware dithering, orphan cleanup, and hue-shifted selective outline.
pub fn bake_creature_ortho<S: SdfScene>(
    scene: &S,
    cfg: &BakeConfig,
    pal: &CustomBioPalette,
) -> BakeOutput {
    let w = cfg.width.max(4);
    let h = cfg.height.max(4);
    let ss = cfg.supersample.max(1);
    let basis = Mat3::look_at(cfg.eye, cfg.target, Vec3::Y);
    let texel_w = cfg.world_width / w as f32;
    let texel_h = cfg.world_height / h as f32;

    let mut lit_hires = ImageRgba::new(w, h, [0, 0, 0, 0]);
    let mut normal_view = ImageRgba::new(w, h, [16, 18, 28, 255]);
    let mut depth_view = ImageRgba::new(w, h, [16, 18, 28, 255]);
    let mut mat_view = ImageRgba::new(w, h, [16, 18, 28, 255]);
    let mut emission_view = ImageRgba::new(w, h, [12, 12, 20, 255]);
    let mut mat_ids = vec![0u8; w * h];
    let mut depths = vec![f32::INFINITY; w * h];

    let max_dist = (cfg.eye - cfg.target).length() + cfg.world_width * 2.2 + 3.0;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;

    for py in 0..h {
        for px in 0..w {
            let mut hit_count = 0usize;
            let mut sum_rgb = [0.0f32; 3];
            let mut sum_emit = [0.0f32; 3];
            let mut best_t = f32::INFINITY;
            let mut best_norm = Vec3::Y;
            let mut best_mat = 0u8;

            for sy in 0..ss {
                for sx in 0..ss {
                    let fx = (px as f32 + (sx as f32 + 0.5) / ss as f32) / w as f32 - 0.5;
                    let fy = 0.5 - (py as f32 + (sy as f32 + 0.5) / ss as f32) / h as f32;
                    let ro = cfg.eye
                        + basis.right * (fx * cfg.world_width)
                        + basis.up * (fy * cfg.world_height);
                    let rd = basis.forward;

                    if let Some(res) = raymarch(scene, ro, rd, 0.05, max_dist, 72, 0.011, 0.88) {
                        let n = sdf_normal(scene, res.pos, 0.016);
                        let ao = ambient_occlusion(scene, res.pos, n, 0.42);
                        let sh = soft_shadow(scene, res.pos + n * 0.025, cfg.key_dir, 3.2, 5.5);
                        let ndl = n.dot(cfg.key_dir).max(0.0);
                        let hemi = n.y * 0.5 + 0.5;
                        let rim = (1.0 - n.dot(-rd).max(0.0)).powf(2.4) * 0.58;

                        let amb_r = lerp(cfg.ambient_ground[0], cfg.ambient_sky[0], hemi) * ao;
                        let amb_g = lerp(cfg.ambient_ground[1], cfg.ambient_sky[1], hemi) * ao;
                        let amb_b = lerp(cfg.ambient_ground[2], cfg.ambient_sky[2], hemi) * ao;

                        let key_f = ndl * (0.38 + 0.62 * sh);
                        let tint = res.hit.tint;
                        let emit = if cfg.glow_enabled { res.hit.emissive } else { 0.0 };

                        sum_rgb[0] += tint[0] * (amb_r + cfg.key_color[0] * key_f)
                            + cfg.rim_color[0] * rim
                            + tint[0] * emit * 0.88;
                        sum_rgb[1] += tint[1] * (amb_g + cfg.key_color[1] * key_f)
                            + cfg.rim_color[1] * rim
                            + tint[1] * emit * 0.88;
                        sum_rgb[2] += tint[2] * (amb_b + cfg.key_color[2] * key_f)
                            + cfg.rim_color[2] * rim
                            + tint[2] * emit * 0.88;
                        sum_emit[0] += tint[0] * emit;
                        sum_emit[1] += tint[1] * emit;
                        sum_emit[2] += tint[2] * emit;
                        hit_count += 1;

                        if res.t < best_t {
                            best_t = res.t;
                            best_norm = n;
                            best_mat = res.hit.mat_id;
                        }
                    }
                }
            }

            let idx = py * w + px;
            if hit_count * 2 >= ss * ss && hit_count > 0 {
                let inv = 1.0 / hit_count as f32;
                let rgb = to_u8_rgb([
                    linear_to_srgb_chan(sum_rgb[0] * inv),
                    linear_to_srgb_chan(sum_rgb[1] * inv),
                    linear_to_srgb_chan(sum_rgb[2] * inv),
                ]);
                let em = to_u8_rgb([sum_emit[0] * inv, sum_emit[1] * inv, sum_emit[2] * inv]);
                lit_hires.set(px, py, [rgb[0], rgb[1], rgb[2], 255]);
                emission_view.set(px, py, [em[0], em[1], em[2], 255]);
                normal_view.set(
                    px,
                    py,
                    [
                        (clamp(best_norm.x * 0.5 + 0.5, 0.0, 1.0) * 255.0) as u8,
                        (clamp(best_norm.y * 0.5 + 0.5, 0.0, 1.0) * 255.0) as u8,
                        (clamp(best_norm.z * 0.5 + 0.5, 0.0, 1.0) * 255.0) as u8,
                        255,
                    ],
                );
                let mc = mat_debug_rgb(best_mat);
                mat_view.set(px, py, [mc[0], mc[1], mc[2], 255]);
                mat_ids[idx] = best_mat;
                depths[idx] = best_t;
                min_z = min_z.min(best_t);
                max_z = max_z.max(best_t);
            }
        }
    }

    let z_span = (max_z - min_z).max(0.1);
    for py in 0..h {
        for px in 0..w {
            let d = depths[py * w + px];
            if d.is_finite() {
                let v = (clamp(1.0 - (d - min_z) / z_span, 0.0, 1.0) * 235.0 + 20.0) as u8;
                depth_view.set(px, py, [v, v, (u16::from(v) + 12).min(255) as u8, 255]);
            }
        }
    }

    // Quantize to custom species OKLab palette with material-aware Bayer 4x4 dithering
    let mut sprite = ImageRgba::new(w, h, [0, 0, 0, 0]);
    for py in 0..h {
        for px in 0..w {
            let src = lit_hires.get(px, py);
            if src[3] == 0 {
                continue;
            }
            let mat = mat_ids[py * w + px];
            let mut same = true;
            if px > 0 && mat_ids[py * w + px - 1] != mat { same = false; }
            if px + 1 < w && mat_ids[py * w + px + 1] != mat { same = false; }
            if py > 0 && mat_ids[(py - 1) * w + px] != mat { same = false; }
            if py + 1 < h && mat_ids[(py + 1) * w + px] != mat { same = false; }

            let dither = if cfg.enable_dither && same { BAYER_4X4[py & 3][px & 3] * 12.0 } else { 0.0 };
            let adj = [
                clamp(f32::from(src[0]) + dither, 0.0, 255.0).round() as u8,
                clamp(f32::from(src[1]) + dither, 0.0, 255.0).round() as u8,
                clamp(f32::from(src[2]) + dither, 0.0, 255.0).round() as u8,
            ];
            let q = nearest_bio_color(adj, pal);
            sprite.set(px, py, [q[0], q[1], q[2], 255]);
        }
    }

    // Orphan-pixel alpha cleanup
    if cfg.enable_orphan_cleanup {
        let copy = sprite.clone();
        for py in 0..h {
            for px in 0..w {
                if copy.get(px, py)[3] == 0 {
                    continue;
                }
                let mut neigh = 0u8;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = px as i32 + dx;
                    let ny = py as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32
                        && copy.get(nx as usize, ny as usize)[3] > 0
                    {
                        neigh += 1;
                    }
                }
                if neigh == 0 {
                    sprite.set(px, py, [0, 0, 0, 0]);
                }
            }
        }
    }

    // Hue-shifted selective outline ("sel-out")
    if cfg.enable_selout {
        let copy = sprite.clone();
        let depth_thresh = texel_w.max(texel_h) * 6.0;
        let ot = pal.outline_tint;
        for py in 0..h {
            for px in 0..w {
                let c = copy.get(px, py);
                if c[3] == 0 {
                    let mut adj_px = None;
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let nx = px as i32 + dx;
                        let ny = py as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let nc = copy.get(nx as usize, ny as usize);
                            if nc[3] > 0 {
                                adj_px = Some(nc);
                                break;
                            }
                        }
                    }
                    if let Some(a) = adj_px {
                        sprite.set(
                            px,
                            py,
                            [
                                (f32::from(a[0]) * 0.22 + f32::from(ot[0]) * 0.78).min(255.0) as u8,
                                (f32::from(a[1]) * 0.22 + f32::from(ot[1]) * 0.78).min(255.0) as u8,
                                (f32::from(a[2]) * 0.26 + f32::from(ot[2]) * 0.74).min(255.0) as u8,
                                255,
                            ],
                        );
                    }
                } else {
                    let my_d = depths[py * w + px];
                    let my_lum = luminance_u8([c[0], c[1], c[2]]);
                    let mut crease = false;
                    for (dx, dy) in [(0i32, 1i32), (1, 0)] {
                        let nx = px as i32 + dx;
                        let ny = py as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            let nd = depths[ny as usize * w + nx as usize];
                            if nd.is_finite() && my_d.is_finite() && (nd - my_d) > depth_thresh {
                                crease = true;
                            }
                        }
                    }
                    if crease && my_lum > 0.22 {
                        sprite.set(
                            px,
                            py,
                            [
                                (f32::from(c[0]) * 0.68) as u8,
                                (f32::from(c[1]) * 0.66) as u8,
                                (f32::from(c[2]) * 0.76) as u8,
                                255,
                            ],
                        );
                    }
                }
            }
        }
    }

    BakeOutput {
        width: w,
        height: h,
        lit_hires,
        normal_view,
        depth_view,
        mat_view,
        emission_view,
        sprite,
        mat_ids,
        depths,
    }
}

/// Aesthetic & readability metrics evaluating silhouette clarity on glow-on AND glow-off bakes.
#[derive(Clone, Copy, Debug)]
pub struct AestheticScore {
    pub fill_ratio: f32,
    pub contrast_glow_on: f32,
    pub contrast_glow_off: f32,
    pub orphan_pixels: usize,
    pub clipped_border_pixels: usize,
    pub oklab_palette_spread: f32,
    pub overall_score: f32,
    pub pass: bool,
}

pub fn evaluate_aesthetics(glow_on: &ImageRgba, glow_off: &ImageRgba, pal: &CustomBioPalette) -> AestheticScore {
    let inspect = |img: &ImageRgba| -> (usize, usize, usize, f32) {
        let mut opaque = 0usize;
        let mut orphans = 0usize;
        let mut clipped = 0usize;
        let mut min_l = 1.0f32;
        let mut max_l = 0.0f32;
        for y in 0..img.height {
            for x in 0..img.width {
                let p = img.get(x, y);
                if p[3] == 0 {
                    continue;
                }
                opaque += 1;
                if x == 0 || y == 0 || x + 1 == img.width || y + 1 == img.height {
                    clipped += 1;
                }
                let l = luminance_u8([p[0], p[1], p[2]]);
                min_l = min_l.min(l);
                max_l = max_l.max(l);
                let mut n = 0u8;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < img.width as i32 && ny < img.height as i32
                        && img.get(nx as usize, ny as usize)[3] > 0
                    {
                        n += 1;
                    }
                }
                if n == 0 {
                    orphans += 1;
                }
            }
        }
        (opaque, orphans, clipped, (max_l + 0.05) / (min_l + 0.05))
    };

    let (op_on, orphans, clipped, cr_on) = inspect(glow_on);
    let (_, _, _, cr_off) = inspect(glow_off);
    let fill = op_on as f32 / (glow_on.width * glow_on.height).max(1) as f32;

    // Mean pairwise OKLab spread among representative primary/neutral/accent/focal swatches
    let key = [pal.labs[2], pal.labs[4], pal.labs[9], pal.labs[15], pal.labs[19]];
    let mut sum_d = 0.0f32;
    let mut cnt = 0usize;
    for i in 0..key.len() {
        for j in (i + 1)..key.len() {
            sum_d += oklab_dist_sq(key[i], key[j]).sqrt();
            cnt += 1;
        }
    }
    let spread = if cnt > 0 { sum_d / cnt as f32 } else { 0.0 };

    let fill_score = if (0.08..=0.78).contains(&fill) { 1.0 } else { 0.45 };
    let cr_score = clamp(cr_off.min(cr_on) / 6.0, 0.0, 1.0);
    let clip_pen = if clipped == 0 { 1.0 } else { 0.72 };
    let overall = clamp((fill_score * 0.35 + cr_score * 0.40 + clamp(spread / 0.35, 0.0, 1.0) * 0.25) * clip_pen, 0.0, 1.0);
    let pass = op_on > 20 && orphans == 0 && cr_on >= 2.5 && cr_off >= 2.2;

    AestheticScore {
        fill_ratio: fill,
        contrast_glow_on: cr_on,
        contrast_glow_off: cr_off,
        orphan_pixels: orphans,
        clipped_border_pixels: clipped,
        oklab_palette_spread: spread,
        overall_score: overall,
        pass,
    }
}
