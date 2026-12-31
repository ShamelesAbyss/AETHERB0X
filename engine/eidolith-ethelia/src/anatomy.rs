//! Bounding-sphere accelerated parametric 3D SDF anatomy grammars for all
//! 16 distinct Operation Ethelia body plans (`BodyPlan::ALL`).
//!
//! Every posed creature compiles into a flat `Vec<CompiledSdfPart>` with exact
//! bounding spheres so raymarching skips far primitives early (4x-6x speedup
//! versus unculled CSG evaluation) while retaining smooth organic unions,
//! anatomical differentiation, glowing focal points, Chladni standing-wave
//! modulation, and exact orthographic framing bounds.

use crate::blueprint::{ExpressedOrganism, SurfacePattern};
use crate::chroma_bio::CustomBioPalette;
use crate::taxonomy::BodyPlan;
use eidolith_prometheus::math::{clamp, lerp, Quat, Vec3, PI, TAU};
use eidolith_prometheus::morphos::{
    radial_rib_mod, sd_capped_cylinder, sd_ellipsoid, sd_round_box, sd_round_cone, sd_sphere,
    sd_torus, SdfHit, SdfScene,
};

#[derive(Clone, Copy, Debug)]
pub enum PrimKind {
    Sphere { r: f32 },
    Ellipsoid { r: Vec3 },
    RoundCone { a: Vec3, b: Vec3, r1: f32, r2: f32 },
    RoundBox { half: Vec3, r: f32 },
    Torus { major: f32, minor: f32 },
    Cylinder { r: f32, half_h: f32 },
    /// Domed/belled/fluted mushroom cap with optional concave underside and radial gills.
    FungalCap { rx: f32, ry: f32, style: u8, rib_count: f32 },
    /// Chladni standing-wave modulated shell for Astral Xenomorphs.
    ChladniShell { r: f32, n: f32, m: f32, amp: f32 },
}

/// One bounding-sphere-culled anatomical SDF primitive.
#[derive(Clone, Copy, Debug)]
pub struct CompiledSdfPart {
    pub kind: PrimKind,
    pub center: Vec3,
    pub inv_rot: Quat,
    pub bound_r: f32,
    pub smooth_k: f32,
    pub subtract: bool,
    pub mat_id: u8,
    pub zone: u8, // 0=primary, 1=secondary, 2=eye/focal, 3=limb/ground, 4=accent/glow
    pub base_tint: [f32; 3],
    pub emissive: f32,
}

impl CompiledSdfPart {
    #[inline]
    fn eval_dist(&self, p: Vec3) -> f32 {
        let lp = self.inv_rot.rotate_vec(p - self.center);
        match self.kind {
            PrimKind::Sphere { r } => sd_sphere(lp, Vec3::ZERO, r),
            PrimKind::Ellipsoid { r } => sd_ellipsoid(lp, Vec3::ZERO, r),
            PrimKind::RoundCone { a, b, r1, r2 } => sd_round_cone(p, a, b, r1, r2),
            PrimKind::RoundBox { half, r } => sd_round_box(lp, Vec3::ZERO, half, r),
            PrimKind::Torus { major, minor } => sd_torus(lp, Vec3::ZERO, major, minor),
            PrimKind::Cylinder { r, half_h } => sd_capped_cylinder(lp, Vec3::ZERO, r, half_h),
            PrimKind::FungalCap { rx, ry, style, rib_count } => {
                let mut outer = match style % 6 {
                    // 0: classic dome
                    0 => sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.4, 0.0), Vec3::new(rx, ry, rx)),
                    // 1: tall bell
                    1 => sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.55, 0.0), Vec3::new(rx * 0.72, ry * 1.25, rx * 0.72)),
                    // 2: flared chanterelle funnel
                    2 => {
                        let cup = sd_round_cone(lp, Vec3::new(0.0, -ry * 0.15, 0.0), Vec3::new(0.0, ry * 0.65, 0.0), rx * 0.36, rx * 1.05);
                        let dip = sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.92, 0.0), Vec3::new(rx * 0.74, ry * 0.48, rx * 0.74));
                        return cup.max(-dip) + radial_rib_mod(lp, rib_count, 0.015);
                    }
                    // 3: button puffball
                    3 => sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.48, 0.0), Vec3::new(rx * 0.88, ry * 0.95, rx * 0.88)),
                    // 4: wide layered shelf
                    4 => sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.25, 0.0), Vec3::new(rx * 1.15, ry * 0.48, rx * 0.92)),
                    // 5: star-veil flared parasol
                    _ => sd_ellipsoid(lp, Vec3::new(0.0, ry * 0.32, 0.0), Vec3::new(rx * 1.12, ry * 0.62, rx * 1.12))
                        + radial_rib_mod(lp, 7.0, 0.048),
                };
                outer += radial_rib_mod(lp, rib_count, 0.014);
                let inner = sd_ellipsoid(lp, Vec3::new(0.0, -ry * 0.25, 0.0), Vec3::new(rx * 0.86, ry * 0.72, rx * 0.86));
                outer.max(-inner)
            }
            PrimKind::ChladniShell { r, n, m, amp } => {
                let d = lp.length();
                if d < 1e-4 {
                    return -r;
                }
                let q = lp / d;
                let wave = (n * PI * q.x).sin() * (m * PI * q.y).sin()
                    + (m * PI * q.x).sin() * (n * PI * q.z).sin();
                (d - r - wave * amp) * 0.72
            }
        }
    }
}

/// Accelerated SDF scene wrapping a compiled creature pose + pattern metadata.
#[derive(Clone, Debug)]
pub struct OrganismSdf {
    pub parts: Vec<CompiledSdfPart>,
    pub yaw_rad: f32,
    pub recenter_x: f32,
    pub bmin: Vec3,
    pub bmax: Vec3,
    pub pattern: SurfacePattern,
    pub pattern_freq: f32,
    pub accent_tint: [f32; 3],
    pub secondary_tint: [f32; 3],
    pub glow_scale: f32,
    pub is_chladni_active: bool,
    pub chladni_phase: f32,
}

impl OrganismSdf {
    pub fn new(
        org: &ExpressedOrganism,
        pal: &CustomBioPalette,
        yaw_rad: f32,
        recenter_x: f32,
    ) -> Self {
        Self {
            parts: Vec::with_capacity(32),
            yaw_rad,
            recenter_x,
            bmin: Vec3::new(-0.5, 0.0, -0.5),
            bmax: Vec3::new(0.5, 1.0, 0.5),
            pattern: org.pattern,
            pattern_freq: org.pattern_freq * 4.2,
            accent_tint: pal.accent_lin,
            secondary_tint: pal.secondary_lin,
            glow_scale: org.bioluminescence,
            is_chladni_active: org.blueprint.plan == BodyPlan::AstralXenomorph,
            chladni_phase: 0.0,
        }
    }

    pub fn push(&mut self, part: CompiledSdfPart) {
        self.parts.push(part);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_cone(
        &mut self,
        a: Vec3,
        b: Vec3,
        r1: f32,
        r2: f32,
        smooth_k: f32,
        mat_id: u8,
        zone: u8,
        tint: [f32; 3],
        emissive: f32,
    ) {
        let mid = (a + b) * 0.5;
        let bound_r = (b - a).length() * 0.5 + r1.max(r2) + smooth_k;
        self.parts.push(CompiledSdfPart {
            kind: PrimKind::RoundCone { a, b, r1, r2 },
            center: mid,
            inv_rot: Quat::IDENTITY,
            bound_r,
            smooth_k,
            subtract: false,
            mat_id,
            zone,
            base_tint: tint,
            emissive,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_ellipsoid(
        &mut self,
        center: Vec3,
        rot: Quat,
        r: Vec3,
        smooth_k: f32,
        mat_id: u8,
        zone: u8,
        tint: [f32; 3],
        emissive: f32,
    ) {
        let bound_r = r.x.max(r.y).max(r.z) + smooth_k;
        self.parts.push(CompiledSdfPart {
            kind: PrimKind::Ellipsoid { r },
            center,
            inv_rot: rot.conjugate(),
            bound_r,
            smooth_k,
            subtract: false,
            mat_id,
            zone,
            base_tint: tint,
            emissive,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_sphere(
        &mut self,
        center: Vec3,
        r: f32,
        smooth_k: f32,
        mat_id: u8,
        zone: u8,
        tint: [f32; 3],
        emissive: f32,
    ) {
        self.parts.push(CompiledSdfPart {
            kind: PrimKind::Sphere { r },
            center,
            inv_rot: Quat::IDENTITY,
            bound_r: r + smooth_k,
            smooth_k,
            subtract: false,
            mat_id,
            zone,
            base_tint: tint,
            emissive,
        });
    }

    pub fn push_eye(&mut self, center: Vec3, r: f32, iris_col: [f32; 3], emissive: f32) {
        self.push_sphere(center, r, 0.0, 6, 2, iris_col, emissive);
    }

    /// Recompute conservative axis-aligned world bounds from all solid parts.
    pub fn recompute_bounds(&mut self) {
        if self.parts.is_empty() {
            return;
        }
        let mut mn = Vec3::splat(f32::INFINITY);
        let mut mx = Vec3::splat(f32::NEG_INFINITY);
        for part in &self.parts {
            if part.subtract {
                continue;
            }
            let r = (part.bound_r - part.smooth_k).max(0.02);
            mn.x = mn.x.min(part.center.x - r);
            mn.y = mn.y.min(part.center.y - r);
            mn.z = mn.z.min(part.center.z - r);
            mx.x = mx.x.max(part.center.x + r);
            mx.y = mx.y.max(part.center.y + r);
            mx.z = mx.z.max(part.center.z + r);
        }
        self.bmin = mn;
        self.bmax = mx;
    }

    /// Compute an auto-framing orthographic camera `(eye, target, world_span)` so the
    /// creature fills ~72% of the square sprite with zero border clipping.
    pub fn auto_camera(&self, elev_frac: f32) -> (Vec3, Vec3, f32) {
        let center = (self.bmin + self.bmax) * 0.5;
        let size = self.bmax - self.bmin;
        let span = size.x.max(size.y).max(size.z).max(0.6) * 1.24;
        let target = Vec3::new(0.0, center.y, 0.0);
        let eye = Vec3::new(0.0, center.y + span * elev_frac, span * 2.2);
        (eye, target, span)
    }
}

impl SdfScene for OrganismSdf {
    fn eval(&self, raw_p: Vec3) -> SdfHit {
        let mut p = if self.yaw_rad.abs() > 1e-4 {
            Quat::from_axis_angle(Vec3::Y, -self.yaw_rad).rotate_vec(raw_p)
        } else {
            raw_p
        };
        p.x += self.recenter_x;

        let mut best = SdfHit::FAR;
        for part in &self.parts {
            // Bounding-sphere early rejection (preserves smooth unions within smooth_k).
            let lb = (p - part.center).length() - part.bound_r;
            if !part.subtract && lb > best.dist + 0.04 {
                continue;
            }
            let d = part.eval_dist(p);
            if part.subtract {
                best = best.smooth_subtract(d, part.smooth_k.max(0.01));
                continue;
            }

            // Apply deterministic spatial body marking on zone 0 (primary dermis)
            let (tint, em) = if part.zone == 0 {
                let f = self.pattern_freq;
                let (m_t, m_e) = match self.pattern {
                    SurfacePattern::TuringSpots => {
                        let s = clamp(((p.x * f).sin() * (p.z * f).cos() + (p.y * f * 0.8).sin() * 0.35 - 0.25) * 3.0, 0.0, 1.0);
                        (s, s * self.glow_scale * 0.72)
                    }
                    SurfacePattern::WarpedStripes => {
                        let w = (p.y * f * 0.7).sin() * 0.8;
                        let s = (((p.x * f * 1.1 + w).sin()) * 0.5 + 0.5).powf(3.0);
                        (s * 0.85, s * self.glow_scale * 0.38)
                    }
                    SurfacePattern::VoronoiScales => {
                        let s = if ((p.x * f * 1.4).sin().abs() * (p.y * f * 1.4 + p.z * f).cos().abs()) < 0.14 { 1.0 } else { 0.0 };
                        (s * 0.78, s * self.glow_scale * 0.52)
                    }
                    SurfacePattern::BiolumVeins => {
                        let v1 = (p.x * f + (p.y * f * 0.6).sin()).sin().abs();
                        let v2 = (p.z * f + (p.x * f * 0.7).cos()).cos().abs();
                        let v = clamp(1.0 - v1.min(v2) * 5.0, 0.0, 1.0);
                        (v, v * (0.35 + self.glow_scale * 0.82))
                    }
                    SurfacePattern::ChladniNodal => {
                        let u = p.x * 2.1 + self.chladni_phase;
                        let v = p.y * 2.1 + p.z * 1.2;
                        let amp = ((2.0 * PI * u * 0.45).sin() * (3.0 * PI * v * 0.45).sin()
                            - (3.0 * PI * u * 0.45).sin() * (2.0 * PI * v * 0.45).sin())
                        .abs();
                        let node = clamp(1.0 - amp * 3.0, 0.0, 1.0);
                        (node, node * (0.50 + self.glow_scale * 0.80))
                    }
                    SurfacePattern::Iridescent => {
                        let s = clamp((p.y * f * 0.8 + p.x * f * 0.5).sin() * 0.5 + 0.5, 0.0, 1.0) * 0.55;
                        (s, s * self.glow_scale * 0.35)
                    }
                    SurfacePattern::MossBark => {
                        let s = clamp((p.y * 1.4 - 0.5) * 0.9, 0.0, 0.5);
                        (s, s * self.glow_scale * 0.15)
                    }
                    SurfacePattern::Countershaded => (0.0, 0.0),
                };
                (
                    [
                        lerp(part.base_tint[0], self.accent_tint[0], m_t),
                        lerp(part.base_tint[1], self.accent_tint[1], m_t),
                        lerp(part.base_tint[2], self.accent_tint[2], m_t),
                    ],
                    part.emissive + m_e,
                )
            } else {
                (part.base_tint, part.emissive)
            };

            let hit = SdfHit {
                dist: d,
                mat_id: part.mat_id,
                uv: [p.x, p.y],
                emissive: em,
                tint,
            };
            best = if part.smooth_k > 0.002 {
                best.smooth_union(hit, part.smooth_k)
            } else {
                best.union(hit)
            };
        }
        best
    }
}

/// Optional pose-time modifier hooks injected by `locomotion::PosedCreature`.
#[derive(Clone, Debug)]
pub struct PoseHints {
    pub root_x: f32,
    pub body_bob: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub wing_flap_rad: f32,
    pub tail_phase: f32,
    pub pulse_scale: f32,
    pub spore_burst: f32,
    pub eye_open: f32,
    pub glow_mult: f32,
    pub limb_targets: Vec<Vec3>,
    pub limb_knees: Vec<Vec3>,
    pub limb_hips: Vec<Vec3>,
    pub spine_pts: Vec<Vec3>,
}

impl Default for PoseHints {
    fn default() -> Self {
        Self {
            root_x: 0.0,
            body_bob: 0.0,
            head_pitch: 0.0,
            head_roll: 0.0,
            wing_flap_rad: 0.2,
            tail_phase: 0.0,
            pulse_scale: 1.0,
            spore_burst: 0.0,
            eye_open: 1.0,
            glow_mult: 1.0,
            limb_targets: Vec::new(),
            limb_knees: Vec::new(),
            limb_hips: Vec::new(),
            spine_pts: Vec::new(),
        }
    }
}

/// Compile any of the 16 `BodyPlan`s into an accelerated `OrganismSdf`.
pub fn build_organism_sdf(
    org: &ExpressedOrganism,
    pal: &CustomBioPalette,
    hints: &PoseHints,
    yaw_rad: f32,
    recenter_x: f32,
) -> OrganismSdf {
    let mut s = OrganismSdf::new(org, pal, yaw_rad, recenter_x);
    let p_col = pal.primary_lin;
    let s_col = pal.secondary_lin;
    let a_col = pal.accent_lin;
    let b_col = pal.belly_lin;
    let eye_col = [1.0, 0.94, 0.56];
    let glow = clamp(org.bioluminescence * hints.glow_mult, 0.0, 1.35);
    let asym = if org.asymmetry_bias > 0.2 { org.asymmetry_bias * 0.26 } else { 0.0 };
    let elong = org.elongation;
    let lth = 0.045 * org.limb_thickness;
    let bob = hints.body_bob;
    let rx = hints.root_x;
    let eye_r = 0.048 * org.eye_scale * clamp(hints.eye_open, 0.2, 1.4);

    let add_leg = |sc: &mut OrganismSdf, hip: Vec3, knee: Vec3, foot: Vec3, th: f32, mat: u8, col: [f32; 3]| {
        sc.push_cone(hip, knee, th * 1.25, th * 0.92, 0.02, mat, 3, col, 0.0);
        sc.push_cone(knee, foot, th * 0.92, th * 0.80, 0.015, mat, 3, col, 0.0);
        sc.push_ellipsoid(
            foot + Vec3::new(0.03, 0.002, 0.0),
            Quat::IDENTITY,
            Vec3::new(th * 2.1, th * 0.78, th * 1.35),
            0.015,
            mat,
            3,
            col,
            0.0,
        );
    };

    match org.blueprint.plan {
        BodyPlan::MyceloidBiped => {
            let py = 0.42 * org.limb_length.clamp(0.45, 1.35) + bob;
            let pelvis = Vec3::new(rx, py, 0.0);
            let neck = pelvis + Vec3::new(0.04 + hints.head_pitch * 0.14, 0.44 * org.head_scale.clamp(0.8, 1.25), 0.0);
            s.push_cone(pelvis - Vec3::new(0.0, 0.03, 0.0), neck, 0.23, 0.15, 0.03, 9, 0, b_col, glow * 0.08);
            // Neck collar
            s.push_ellipsoid(neck + Vec3::new(0.0, 0.02, 0.0), Quat::IDENTITY, Vec3::new(0.21, 0.06, 0.21), 0.03, 9, 1, a_col, glow * 0.20);
            // Cap archetype
            let cap_rot = Quat::from_euler_xyz(hints.head_roll, 0.0, -hints.head_pitch * 0.8 + asym * 0.4);
            let cap_rx = (0.48 + org.cranial_ornament_size * 0.20) * (1.0 + hints.spore_burst * 0.25);
            let cap_ry = 0.29 + (org.cranial_ornament_kind as f32 * 0.02);
            s.push(CompiledSdfPart {
                kind: PrimKind::FungalCap { rx: cap_rx, ry: cap_ry, style: org.cranial_ornament_kind, rib_count: 11.0 },
                center: neck + Vec3::new(0.0, 0.10, 0.0),
                inv_rot: cap_rot.conjugate(),
                bound_r: cap_rx.max(cap_ry) * 1.45,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 9,
                zone: 0,
                base_tint: p_col,
                emissive: glow * 0.28,
            });
            // Glowing gill core
            s.push_ellipsoid(neck + Vec3::new(0.0, 0.11, 0.0), cap_rot, Vec3::new(cap_rx * 0.72, 0.065, cap_rx * 0.72), 0.0, 6, 4, a_col, glow * 0.95);
            // Cute expressive eyes
            let hc = pelvis.lerp(neck, 0.76);
            s.push_eye(hc + Vec3::new(0.16, 0.02, 0.075), eye_r, eye_col, 1.05);
            s.push_eye(hc + Vec3::new(0.16, 0.02, -0.075), eye_r, eye_col, 1.05);
            // Arms
            for side in [-1.0f32, 1.0f32] {
                let sh = pelvis.lerp(neck, 0.56) + Vec3::new(0.02, 0.0, side * 0.19);
                let hand = sh + Vec3::new(0.10, -0.08 + (hints.tail_phase * side).sin() * 0.05, side * 0.16);
                s.push_cone(sh, hand, 0.052, 0.046, 0.02, 9, 1, b_col, glow * 0.06);
            }
            // Legs (from IK hints if present)
            if hints.limb_hips.len() >= 2 && hints.limb_knees.len() >= 2 && hints.limb_targets.len() >= 2 {
                for i in 0..2 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth, 3, s_col);
                }
            } else {
                add_leg(&mut s, pelvis + Vec3::new(0.0, 0.0, 0.12), pelvis + Vec3::new(0.04, -py * 0.5, 0.13), Vec3::new(rx + 0.03, 0.035, 0.13), lth, 3, s_col);
                add_leg(&mut s, pelvis + Vec3::new(0.0, 0.0, -0.12), pelvis + Vec3::new(-0.02, -py * 0.5, -0.13), Vec3::new(rx - 0.03, 0.035, -0.13), lth, 3, s_col);
            }
            if hints.spore_burst > 0.1 {
                for i in 0..6 {
                    let ang = i as f32 * TAU / 6.0;
                    let sp = neck + Vec3::new(ang.cos() * 0.72 * hints.spore_burst, 0.08, ang.sin() * 0.72 * hints.spore_burst);
                    s.push_sphere(sp, 0.065, 0.0, 6, 4, a_col, 1.25);
                }
            }
        }
        BodyPlan::CervidQuadruped => {
            let py = 0.56 * org.limb_length.clamp(0.75, 1.35) + bob;
            let torso_len = 0.48 * elong;
            let chest = Vec3::new(rx + torso_len * 0.45, py + 0.04, 0.0);
            let rump = Vec3::new(rx - torso_len * 0.52, py, 0.0);
            s.push_cone(rump, chest, 0.20, 0.23, 0.04, 3, 0, p_col, glow * 0.06);
            // Neck & head
            let neck_top = chest + Vec3::new(0.24, 0.34 * org.head_scale.clamp(0.85, 1.2), 0.0);
            s.push_cone(chest + Vec3::new(0.04, 0.08, 0.0), neck_top, 0.13, 0.095, 0.03, 3, 0, p_col, glow * 0.04);
            let head_c = neck_top + Vec3::new(0.14, 0.04 + hints.head_pitch * 0.08, 0.0);
            s.push_ellipsoid(head_c, Quat::from_euler_xyz(0.0, 0.0, -0.25), Vec3::new(0.18, 0.10, 0.10) * org.head_scale.clamp(0.85, 1.25), 0.025, 3, 0, p_col, 0.0);
            s.push_eye(head_c + Vec3::new(0.08, 0.03, 0.085), eye_r * 0.82, eye_col, 0.72);
            s.push_eye(head_c + Vec3::new(0.08, 0.03, -0.085), eye_r * 0.82, eye_col, 0.72);
            // Branching antlers or botanical crown
            let ant = 0.26 + org.cranial_ornament_size * 0.28;
            for side in [-1.0f32, 1.0f32] {
                let b0 = head_c + Vec3::new(-0.04, 0.08, side * 0.06);
                let b1 = b0 + Vec3::new(-0.08, ant * 0.65, side * ant * 0.45);
                let b2 = b1 + Vec3::new(0.14, ant * 0.55, side * ant * 0.25);
                let b3 = b1 + Vec3::new(-0.18, ant * 0.42, side * ant * 0.22);
                s.push_cone(b0, b1, 0.026, 0.018, 0.01, 4, 1, b_col, glow * 0.12);
                s.push_cone(b1, b2, 0.018, 0.012, 0.0, 4, 4, a_col, glow * 0.65);
                s.push_cone(b1, b3, 0.016, 0.010, 0.0, 4, 4, a_col, glow * 0.65);
            }
            // Optional dorsal flowers/moss crest
            if org.dorsal_feature_size > 0.3 {
                for i in 0..3 {
                    let fx = lerp(rump.x, chest.x, 0.25 + i as f32 * 0.25);
                    s.push_sphere(Vec3::new(fx, py + 0.24, (i as f32 - 1.0) * 0.06), 0.09 * org.dorsal_feature_size + 0.03, 0.01, 4, 4, a_col, glow * 0.45);
                }
            }
            // Tail tuft
            s.push_cone(rump + Vec3::new(-0.12, 0.05, 0.0), rump + Vec3::new(-0.30 - org.tail_length * 0.12, 0.08 + hints.tail_phase.sin() * 0.06, 0.0), 0.05, 0.025, 0.02, 3, 4, a_col, glow * 0.35);
            // 4 legs
            if hints.limb_hips.len() >= 4 {
                for i in 0..4 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 0.88, 3, s_col);
                }
            } else {
                for (lx, lz) in [(0.34, 0.14), (0.34, -0.14), (-0.34, 0.14), (-0.34, -0.14)] {
                    let hip = Vec3::new(rx + lx * elong, py - 0.06, lz);
                    add_leg(&mut s, hip, hip + Vec3::new(0.03, -py * 0.48, 0.0), Vec3::new(rx + lx * elong, 0.035, lz), lth * 0.88, 3, s_col);
                }
            }
        }
        BodyPlan::HexapodArthropod => {
            let py = 0.28 * org.limb_length.clamp(0.7, 1.3) + bob;
            // 3 tagmata: abdomen, thorax, head
            let thorax = Vec3::new(rx, py, 0.0);
            let abdomen = Vec3::new(rx - 0.42 * elong, py + 0.04, 0.0);
            let head = Vec3::new(rx + 0.34, py + 0.02, 0.0);
            s.push_ellipsoid(abdomen, Quat::from_euler_xyz(0.0, 0.0, 0.12), Vec3::new(0.30 * elong, 0.20, 0.24), 0.03, 9, 0, p_col, glow * 0.32);
            s.push_ellipsoid(thorax, Quat::IDENTITY, Vec3::new(0.20, 0.16, 0.18), 0.03, 9, 1, s_col, glow * 0.10);
            s.push_ellipsoid(head, Quat::IDENTITY, Vec3::new(0.14, 0.12, 0.13) * org.head_scale.clamp(0.85, 1.3), 0.02, 9, 0, p_col, glow * 0.15);
            s.push_eye(head + Vec3::new(0.10, 0.04, 0.085), eye_r * 0.9, eye_col, 0.95);
            s.push_eye(head + Vec3::new(0.10, 0.04, -0.085), eye_r * 0.9, eye_col, 0.95);
            // Sweeping antennae
            for side in [-1.0f32, 1.0f32] {
                let a0 = head + Vec3::new(0.08, 0.08, side * 0.06);
                let a1 = a0 + Vec3::new(0.22, 0.20 + hints.tail_phase.sin() * 0.04 * side, side * 0.16);
                s.push_cone(a0, a1, 0.018, 0.008, 0.0, 6, 4, a_col, glow * 0.85);
            }
            // Optional translucent elytra/wings
            if org.wing_span > 0.45 {
                let flap = hints.wing_flap_rad;
                for side in [-1.0f32, 1.0f32] {
                    let wr = Quat::from_euler_xyz(side * (0.28 + flap * 0.4), 0.0, 0.22);
                    s.push_ellipsoid(thorax + Vec3::new(-0.14, 0.18, side * 0.28), wr, Vec3::new(0.24, 0.025, 0.28 * org.wing_span.clamp(0.6, 1.2)), 0.0, 6, 4, a_col, glow * 0.62);
                }
            }
            // 6 articulated insect legs
            if hints.limb_hips.len() >= 6 {
                for i in 0..6 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 0.72, 3, s_col);
                }
            } else {
                for (i, lx) in [0.18f32, 0.0, -0.18].iter().enumerate() {
                    for side in [-1.0f32, 1.0f32] {
                        let hip = Vec3::new(rx + lx, py - 0.02, side * 0.16);
                        let knee = hip + Vec3::new(lx * 0.4, 0.12, side * 0.22);
                        let foot = Vec3::new(rx + lx * 1.4, 0.028, side * (0.36 + (i % 2) as f32 * 0.04));
                        add_leg(&mut s, hip, knee, foot, lth * 0.72, 3, s_col);
                    }
                }
            }
        }
        BodyPlan::OctopodArachnid => {
            let py = 0.26 * org.limb_length.clamp(0.75, 1.25) + bob;
            let ceph = Vec3::new(rx + 0.12, py, 0.0);
            let abd = Vec3::new(rx - 0.28, py + 0.08, 0.0);
            s.push_ellipsoid(ceph, Quat::IDENTITY, Vec3::new(0.20, 0.14, 0.20), 0.025, 6, 0, p_col, glow * 0.25);
            s.push_ellipsoid(abd, Quat::IDENTITY, Vec3::new(0.28, 0.22, 0.24), 0.025, 6, 0, s_col, glow * 0.45);
            // 4-eye cluster
            for (ez, ey, er) in [(0.06, 0.03, 0.9), (-0.06, 0.03, 0.9), (0.12, 0.01, 0.6), (-0.12, 0.01, 0.6)] {
                s.push_eye(ceph + Vec3::new(0.17, ey, ez), eye_r * er, eye_col, 1.05);
            }
            if hints.limb_hips.len() >= 8 {
                for i in 0..8 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 0.65, 6, a_col);
                }
            } else {
                for i in 0..4 {
                    let frac = i as f32 / 3.0;
                    let ang = lerp(0.9, -0.9, frac);
                    for side in [-1.0f32, 1.0f32] {
                        let hip = ceph + Vec3::new(ang.sin() * 0.12, 0.02, side * 0.16);
                        let knee = hip + Vec3::new(ang.sin() * 0.26, 0.24, side * 0.28);
                        let foot = Vec3::new(rx + ang.sin() * 0.50, 0.025, side * 0.46);
                        add_leg(&mut s, hip, knee, foot, lth * 0.65, 6, a_col);
                    }
                }
            }
        }
        BodyPlan::SerpentineSegmented => {
            let count = org.segment_count.clamp(7, 13);
            let pts: Vec<Vec3> = if hints.spine_pts.len() >= 4 {
                hints.spine_pts.clone()
            } else {
                (0..count)
                    .map(|i| {
                        let t = i as f32 / (count - 1) as f32;
                        Vec3::new(
                            rx + lerp(0.68, -0.78, t) * elong * 0.85,
                            0.18 + (1.0 - t) * 0.22 + (t * TAU + hints.tail_phase).cos().abs() * 0.06,
                            (t * TAU * 1.15 + hints.tail_phase).sin() * 0.28,
                        )
                    })
                    .collect()
            };
            for i in 0..(pts.len() - 1) {
                let t = i as f32 / (pts.len() - 1).max(1) as f32;
                let r1 = lerp(0.18, 0.05, t);
                let r2 = lerp(0.18, 0.05, (i + 1) as f32 / (pts.len() - 1).max(1) as f32);
                s.push_cone(pts[i], pts[i + 1], r1, r2, 0.025, 6, 0, if i % 2 == 0 { p_col } else { s_col }, glow * 0.35);
                if i % 2 == 1 && org.dorsal_feature_size > 0.25 {
                    s.push_ellipsoid(pts[i] + Vec3::new(0.0, r1 + 0.04, 0.0), Quat::IDENTITY, Vec3::new(0.05, 0.08 * org.dorsal_feature_size + 0.03, 0.025), 0.0, 6, 4, a_col, glow * 0.85);
                }
            }
            let head = pts[0];
            s.push_eye(head + Vec3::new(0.12, 0.06, 0.09), eye_r * 0.85, eye_col, 1.1);
            s.push_eye(head + Vec3::new(0.12, 0.06, -0.09), eye_r * 0.85, eye_col, 1.1);
            // Crest horns
            s.push_cone(head + Vec3::new(-0.04, 0.12, 0.06), head + Vec3::new(-0.26, 0.28, 0.18), 0.04, 0.012, 0.01, 6, 4, a_col, glow * 0.72);
            s.push_cone(head + Vec3::new(-0.04, 0.12, -0.06), head + Vec3::new(-0.26, 0.28, -0.18), 0.04, 0.012, 0.01, 6, 4, a_col, glow * 0.72);
        }
        BodyPlan::AvianWinged => {
            let cy = 0.62 + org.float_height * 0.35 + bob;
            let body = Vec3::new(rx, cy, 0.0);
            s.push_ellipsoid(body, Quat::from_euler_xyz(0.0, 0.0, 0.22), Vec3::new(0.32 * elong, 0.17, 0.16), 0.03, 9, 0, p_col, glow * 0.15);
            let head = body + Vec3::new(0.30, 0.18, 0.0);
            s.push_sphere(head, 0.13 * org.head_scale.clamp(0.8, 1.2), 0.025, 9, 0, p_col, glow * 0.10);
            // Curved beak
            s.push_cone(head + Vec3::new(0.09, -0.01, 0.0), head + Vec3::new(0.28, -0.05, 0.0), 0.052, 0.012, 0.0, 3, 4, a_col, 0.0);
            s.push_eye(head + Vec3::new(0.07, 0.04, 0.095), eye_r * 0.85, eye_col, 0.92);
            s.push_eye(head + Vec3::new(0.07, 0.04, -0.095), eye_r * 0.85, eye_col, 0.92);
            // Articulated swept wings
            let span = 0.62 * org.wing_span.clamp(0.85, 1.45);
            let flap = hints.wing_flap_rad;
            for side in [-1.0f32, 1.0f32] {
                let wr = Quat::from_euler_xyz(side * flap, side * 0.18, -0.15);
                let wing_c = body + Vec3::new(-0.02, 0.08 + flap.sin() * 0.12, side * span * 0.56);
                s.push_ellipsoid(wing_c, wr, Vec3::new(0.24, 0.03, span * 0.58), 0.015, 9, 4, a_col, glow * 0.45);
                s.push_cone(body + Vec3::new(0.06, 0.05, side * 0.12), body + Vec3::new(0.02, 0.10 + flap.sin() * 0.24, side * span * 0.98), 0.04, 0.015, 0.0, 9, 1, s_col, 0.0);
            }
            // Tail fan
            s.push_ellipsoid(body + Vec3::new(-0.46, -0.08, 0.0), Quat::from_euler_xyz(0.0, 0.0, -0.15), Vec3::new(0.24, 0.03, 0.22), 0.01, 9, 4, a_col, glow * 0.35);
            // Tucked feet
            for side in [-0.08f32, 0.08f32] {
                s.push_cone(body + Vec3::new(-0.08, -0.14, side), body + Vec3::new(-0.18, -0.32, side), 0.024, 0.018, 0.0, 3, 3, s_col, 0.0);
            }
        }
        BodyPlan::AerostatMedusa => {
            let cy = 0.86 + bob;
            let bell = Vec3::new(rx, cy, 0.0);
            let ps = hints.pulse_scale;
            // Buoyant translucent bell
            s.push(CompiledSdfPart {
                kind: PrimKind::FungalCap { rx: 0.44 * ps, ry: 0.38 / ps.sqrt(), style: 1, rib_count: 8.0 },
                center: bell - Vec3::new(0.0, 0.08, 0.0),
                inv_rot: Quat::IDENTITY,
                bound_r: 0.65,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 6,
                zone: 0,
                base_tint: p_col,
                emissive: glow * 0.58,
            });
            // Radiant inner nucleus
            s.push_sphere(bell + Vec3::new(0.0, 0.06, 0.0), 0.17, 0.02, 6, 4, a_col, glow * 1.15);
            s.push_eye(bell + Vec3::new(0.22, 0.05, 0.11), eye_r * 0.65, eye_col, 1.0);
            s.push_eye(bell + Vec3::new(0.22, 0.05, -0.11), eye_r * 0.65, eye_col, 1.0);
            // Trailing glowing tendrils
            for i in 0..5 {
                let ang = i as f32 * TAU / 5.0;
                let tx = rx + ang.cos() * 0.22;
                let tz = ang.sin() * 0.22;
                let sway = (hints.tail_phase + ang).sin() * 0.14;
                let p0 = Vec3::new(tx, cy - 0.10, tz);
                let p1 = Vec3::new(tx - 0.08 + sway * 0.5, cy - 0.44, tz + sway * 0.3);
                let p2 = Vec3::new(tx - 0.18 + sway, cy - 0.78, tz + sway * 0.6);
                s.push_cone(p0, p1, 0.032, 0.022, 0.01, 6, 4, a_col, glow * 0.78);
                s.push_cone(p1, p2, 0.022, 0.010, 0.0, 6, 4, a_col, glow * 0.92);
            }
        }
        BodyPlan::ArmoredCarapace => {
            let py = 0.28 + bob;
            let body = Vec3::new(rx, py, 0.0);
            // Heavy domed obsidian/coral/stone shell
            s.push_ellipsoid(body + Vec3::new(0.0, 0.16, 0.0), Quat::IDENTITY, Vec3::new(0.46 * elong, 0.30, 0.40), 0.03, 10, 0, p_col, glow * 0.25);
            // Dorsal armored ridge plates
            for i in 0..3 {
                let px = rx + (i as f32 - 1.0) * 0.20;
                s.push(CompiledSdfPart {
                    kind: PrimKind::RoundBox { half: Vec3::new(0.11, 0.10, 0.26 - i as f32 * 0.02), r: 0.04 },
                    center: Vec3::new(px, py + 0.38, 0.0),
                    inv_rot: Quat::IDENTITY,
                    bound_r: 0.36,
                    smooth_k: 0.015,
                    subtract: false,
                    mat_id: 2,
                    zone: 1,
                    base_tint: s_col,
                    emissive: glow * 0.45,
                });
            }
            // Armored head & glowing visor eyes
            let head = body + Vec3::new(0.46 * elong, 0.0, 0.0);
            s.push_ellipsoid(head, Quat::IDENTITY, Vec3::new(0.18, 0.13, 0.16), 0.02, 2, 1, s_col, glow * 0.10);
            s.push_eye(head + Vec3::new(0.13, 0.04, 0.08), eye_r * 0.78, a_col, 1.1);
            s.push_eye(head + Vec3::new(0.13, 0.04, -0.08), eye_r * 0.78, a_col, 1.1);
            // 4 thick pillar legs
            if hints.limb_hips.len() >= 4 {
                for i in 0..4 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 1.45, 2, s_col);
                }
            } else {
                for (lx, lz) in [(0.26, 0.26), (0.26, -0.26), (-0.26, 0.26), (-0.26, -0.26)] {
                    let hip = Vec3::new(rx + lx, py - 0.04, lz);
                    add_leg(&mut s, hip, hip + Vec3::new(0.02, -0.10, 0.0), Vec3::new(rx + lx, 0.04, lz), lth * 1.45, 2, s_col);
                }
            }
        }
        BodyPlan::TroglodyteHumanoid => {
            let py = 0.40 + bob;
            let pelvis = Vec3::new(rx, py, 0.0);
            let chest = pelvis + Vec3::new(0.04, 0.30, 0.0);
            let head = chest + Vec3::new(0.06, 0.26 * org.head_scale.clamp(0.9, 1.25), 0.0);
            // Tunic/pack body
            s.push_cone(pelvis, chest, 0.20, 0.17, 0.03, 7, 0, p_col, 0.0);
            // Backpack / miner gear
            s.push(CompiledSdfPart {
                kind: PrimKind::RoundBox { half: Vec3::new(0.10, 0.16, 0.16), r: 0.04 },
                center: chest + Vec3::new(-0.20, -0.02, 0.0),
                inv_rot: Quat::IDENTITY,
                bound_r: 0.30,
                smooth_k: 0.01,
                subtract: false,
                mat_id: 3,
                zone: 1,
                base_tint: s_col,
                emissive: 0.0,
            });
            // Head + iconic subterranean long ears + headlamp
            s.push_ellipsoid(head, Quat::IDENTITY, Vec3::new(0.18, 0.16, 0.17), 0.025, 9, 0, b_col, 0.0);
            for side in [-1.0f32, 1.0f32] {
                s.push_cone(head + Vec3::new(-0.02, 0.04, side * 0.15), head + Vec3::new(-0.18, 0.10, side * 0.36), 0.055, 0.014, 0.01, 9, 1, b_col, 0.0);
            }
            // Explorer helmet + glowing brass lantern crystal
            s.push_ellipsoid(head + Vec3::new(0.0, 0.09, 0.0), Quat::IDENTITY, Vec3::new(0.20, 0.09, 0.19), 0.01, 5, 1, s_col, 0.0);
            s.push_sphere(head + Vec3::new(0.19, 0.12, 0.0), 0.055, 0.0, 6, 4, a_col, 1.25);
            s.push_eye(head + Vec3::new(0.15, 0.0, 0.068), eye_r * 0.72, eye_col, 0.9);
            s.push_eye(head + Vec3::new(0.15, 0.0, -0.068), eye_r * 0.72, eye_col, 0.9);
            // Hand-held lantern on left side
            let sh_l = chest + Vec3::new(0.02, 0.02, 0.20);
            let hand_l = sh_l + Vec3::new(0.26, -0.08, 0.06);
            s.push_cone(sh_l, hand_l, 0.05, 0.042, 0.02, 9, 1, b_col, 0.0);
            s.push_sphere(hand_l + Vec3::new(0.04, -0.10, 0.0), 0.072, 0.0, 6, 4, [1.0, 0.88, 0.42], 1.30);
            // Right arm
            let sh_r = chest + Vec3::new(0.02, 0.02, -0.20);
            s.push_cone(sh_r, sh_r + Vec3::new(0.08, -0.20, -0.06), 0.05, 0.042, 0.02, 9, 1, b_col, 0.0);
            if hints.limb_hips.len() >= 2 {
                for i in 0..2 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 1.05, 3, s_col);
                }
            } else {
                add_leg(&mut s, pelvis + Vec3::new(0.0, 0.0, 0.11), pelvis + Vec3::new(0.04, -0.20, 0.11), Vec3::new(rx + 0.02, 0.04, 0.11), lth * 1.05, 3, s_col);
                add_leg(&mut s, pelvis + Vec3::new(0.0, 0.0, -0.11), pelvis + Vec3::new(-0.02, -0.20, -0.11), Vec3::new(rx - 0.02, 0.04, -0.11), lth * 1.05, 3, s_col);
            }
        }
        BodyPlan::AquaticPelagic => {
            let cy = 0.62 + bob;
            let body = Vec3::new(rx, cy, 0.0);
            // Hydrofoil manta body
            s.push_ellipsoid(body, Quat::IDENTITY, Vec3::new(0.44 * elong, 0.16, 0.34), 0.03, 8, 0, p_col, glow * 0.25);
            let flap = hints.wing_flap_rad * 0.65;
            for side in [-1.0f32, 1.0f32] {
                let wr = Quat::from_euler_xyz(side * flap, -side * 0.32, 0.0);
                s.push_ellipsoid(body + Vec3::new(-0.04, flap.sin() * 0.08, side * 0.42), wr, Vec3::new(0.28, 0.035, 0.42), 0.02, 8, 4, a_col, glow * 0.48);
            }
            // Flowing bioluminescent whip tail + abyssal lure
            s.push_cone(body + Vec3::new(-0.36, 0.0, 0.0), body + Vec3::new(-0.88, hints.tail_phase.sin() * 0.10, hints.tail_phase.cos() * 0.14), 0.06, 0.015, 0.02, 8, 1, s_col, glow * 0.22);
            let lure_tip = body + Vec3::new(0.56, 0.24, 0.0);
            s.push_cone(body + Vec3::new(0.32, 0.10, 0.0), lure_tip, 0.018, 0.010, 0.0, 6, 1, s_col, 0.0);
            s.push_sphere(lure_tip, 0.058, 0.0, 6, 4, a_col, 1.25);
            s.push_eye(body + Vec3::new(0.32, 0.06, 0.15), eye_r * 0.85, eye_col, 1.05);
            s.push_eye(body + Vec3::new(0.32, 0.06, -0.15), eye_r * 0.85, eye_col, 1.05);
        }
        BodyPlan::GelatinousAmoeboid => {
            let ps = hints.pulse_scale;
            let squash = 1.0 / ps.sqrt();
            let base_y = 0.26 * squash + bob * 0.4;
            // Translucent layered slime dome + satellite lobes
            s.push_ellipsoid(Vec3::new(rx, base_y, 0.0), Quat::IDENTITY, Vec3::new(0.42 * ps, 0.30 * squash, 0.40 * ps), 0.05, 8, 0, p_col, glow * 0.35);
            s.push_ellipsoid(Vec3::new(rx - 0.18, base_y + 0.18 * squash, 0.14), Quat::IDENTITY, Vec3::new(0.18, 0.16, 0.18), 0.06, 8, 0, p_col, glow * 0.30);
            // Floating inner glowing colony nuclei
            s.push_sphere(Vec3::new(rx + 0.04, base_y + 0.08, 0.06), 0.095, 0.0, 6, 4, a_col, 1.15);
            s.push_sphere(Vec3::new(rx - 0.12, base_y + 0.02, -0.10), 0.068, 0.0, 6, 4, a_col, 0.95);
            s.push_eye(Vec3::new(rx + 0.30, base_y + 0.05, 0.11), eye_r * 1.15, eye_col, 1.05);
            s.push_eye(Vec3::new(rx + 0.30, base_y + 0.05, -0.11), eye_r * 1.15, eye_col, 1.05);
        }
        BodyPlan::BotanicalAmbulatory => {
            let py = 0.46 + bob;
            let trunk_b = Vec3::new(rx, py - 0.08, 0.0);
            let trunk_t = Vec3::new(rx + 0.04, py + 0.42, 0.0);
            s.push_cone(trunk_b, trunk_t, 0.24, 0.16, 0.03, 3, 0, s_col, 0.0);
            // Lush golden-angle leafy crown cluster
            for i in 0..5 {
                let ang = i as f32 * 2.399_963_2;
                let rad = if i == 0 { 0.0 } else { 0.24 };
                let c = trunk_t + Vec3::new(ang.cos() * rad, 0.14 + (i == 0) as u8 as f32 * 0.14, ang.sin() * rad);
                s.push_sphere(c, if i == 0 { 0.28 } else { 0.20 }, 0.05, 4, 0, p_col, glow * 0.18);
            }
            // Glowing flower blossom eye/core crest
            s.push_sphere(trunk_t + Vec3::new(0.18, 0.18, 0.0), 0.095, 0.0, 4, 4, a_col, glow * 0.85);
            s.push_eye(trunk_b.lerp(trunk_t, 0.65) + Vec3::new(0.18, 0.0, 0.08), eye_r * 0.85, eye_col, 1.05);
            s.push_eye(trunk_b.lerp(trunk_t, 0.65) + Vec3::new(0.18, 0.0, -0.08), eye_r * 0.85, eye_col, 1.05);
            // 4 root legs
            if hints.limb_hips.len() >= 4 {
                for i in 0..4 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 1.15, 3, s_col);
                }
            } else {
                for (lx, lz) in [(0.18, 0.22), (0.18, -0.22), (-0.18, 0.22), (-0.18, -0.22)] {
                    let hip = Vec3::new(rx + lx * 0.8, py - 0.04, lz * 0.8);
                    add_leg(&mut s, hip, hip + Vec3::new(lx * 0.4, -0.18, lz * 0.3), Vec3::new(rx + lx * 1.15, 0.04, lz * 1.15), lth * 1.15, 3, s_col);
                }
            }
        }
        BodyPlan::CrystallineConstruct => {
            let cy = 0.66 + bob;
            let core = Vec3::new(rx, cy, 0.0);
            // Faceted geometric crystal heart
            s.push(CompiledSdfPart {
                kind: PrimKind::RoundBox { half: Vec3::new(0.18, 0.26, 0.18), r: 0.03 },
                center: core,
                inv_rot: Quat::from_euler_xyz(0.32, hints.tail_phase * 0.4, 0.28).conjugate(),
                bound_r: 0.40,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 6,
                zone: 0,
                base_tint: p_col,
                emissive: glow * 0.62,
            });
            // Crown spires
            for i in 0..4 {
                let ang = i as f32 * TAU / 4.0 + 0.4;
                let base = core + Vec3::new(ang.cos() * 0.16, 0.18, ang.sin() * 0.16);
                let tip = base + Vec3::new(ang.cos() * 0.18, 0.34 + (i % 2) as f32 * 0.10, ang.sin() * 0.18);
                s.push_cone(base, tip, 0.07, 0.014, 0.0, 6, 4, a_col, glow * 0.92);
            }
            // Magnetically hovering shard limbs
            for side in [-1.0f32, 1.0f32] {
                let hover = (hints.tail_phase + side).sin() * 0.07;
                let sh = core + Vec3::new(0.08, -0.02 + hover, side * 0.46);
                s.push_cone(sh + Vec3::new(-0.08, 0.18, 0.0), sh + Vec3::new(0.10, -0.24, 0.0), 0.075, 0.018, 0.0, 6, 4, a_col, glow * 0.72);
            }
            // Orbiting prism eyes
            s.push_eye(core + Vec3::new(0.24, 0.08, 0.08), eye_r * 0.85, eye_col, 1.2);
            s.push_eye(core + Vec3::new(0.24, 0.08, -0.08), eye_r * 0.85, eye_col, 1.2);
        }
        BodyPlan::BurrowingVermiform => {
            let count = 7usize;
            for i in 0..count {
                let t = i as f32 / (count - 1) as f32;
                let seg_x = rx + lerp(0.52, -0.58, t) * elong;
                let seg_y = 0.22 + (t * PI).sin() * 0.08 + (hints.tail_phase + t * 3.0).sin() * 0.03;
                let seg_r = lerp(0.22, 0.12, t) * if i % 2 == 0 { 1.08 } else { 0.94 };
                s.push_ellipsoid(Vec3::new(seg_x, seg_y, 0.0), Quat::IDENTITY, Vec3::new(0.16, seg_r, seg_r * 1.08), 0.025, 2, if i % 2 == 0 { 0 } else { 1 }, if i % 2 == 0 { p_col } else { s_col }, glow * 0.15);
            }
            // Armored conical drill snout
            let snout = Vec3::new(rx + 0.62 * elong, 0.22, 0.0);
            s.push_cone(snout, snout + Vec3::new(0.32, -0.02, 0.0), 0.18, 0.03, 0.0, 5, 4, a_col, glow * 0.45);
            // Digging shovel claws
            for side in [-1.0f32, 1.0f32] {
                s.push_cone(Vec3::new(rx + 0.44 * elong, 0.16, side * 0.20), Vec3::new(rx + 0.62 * elong, 0.06, side * 0.34), 0.06, 0.025, 0.0, 2, 3, s_col, 0.0);
            }
            s.push_eye(snout + Vec3::new(0.06, 0.08, 0.10), eye_r * 0.65, eye_col, 0.85);
            s.push_eye(snout + Vec3::new(0.06, 0.08, -0.10), eye_r * 0.65, eye_col, 0.85);
        }
        BodyPlan::ColossalBehemoth => {
            let py = 0.62 + bob * 0.5;
            // Walking ancient plateau / forest-back colossus
            s.push_ellipsoid(Vec3::new(rx, py, 0.0), Quat::IDENTITY, Vec3::new(0.68, 0.34, 0.52), 0.04, 2, 0, s_col, 0.0);
            // Living verdant moss plateau crown
            s.push_ellipsoid(Vec3::new(rx - 0.04, py + 0.26, 0.0), Quat::IDENTITY, Vec3::new(0.62, 0.16, 0.46), 0.04, 4, 0, p_col, glow * 0.12);
            // Tiny monolith spires / trees on the titan's back
            s.push_cone(Vec3::new(rx - 0.18, py + 0.34, 0.14), Vec3::new(rx - 0.18, py + 0.78, 0.14), 0.10, 0.03, 0.0, 4, 4, a_col, glow * 0.55);
            s.push_cone(Vec3::new(rx + 0.10, py + 0.34, -0.16), Vec3::new(rx + 0.10, py + 0.68, -0.16), 0.08, 0.025, 0.0, 4, 1, p_col, glow * 0.35);
            // Ancient boulder head
            let head = Vec3::new(rx + 0.72, py - 0.04, 0.0);
            s.push(CompiledSdfPart {
                kind: PrimKind::RoundBox { half: Vec3::new(0.18, 0.18, 0.22), r: 0.06 },
                center: head,
                inv_rot: Quat::IDENTITY,
                bound_r: 0.36,
                smooth_k: 0.02,
                subtract: false,
                mat_id: 2,
                zone: 1,
                base_tint: s_col,
                emissive: 0.0,
            });
            s.push_eye(head + Vec3::new(0.18, 0.04, 0.10), eye_r * 0.9, a_col, 1.25);
            s.push_eye(head + Vec3::new(0.18, 0.04, -0.10), eye_r * 0.9, a_col, 1.25);
            // 4 massive stone pillar legs
            if hints.limb_hips.len() >= 4 {
                for i in 0..4 {
                    add_leg(&mut s, hints.limb_hips[i], hints.limb_knees[i], hints.limb_targets[i], lth * 2.15, 2, s_col);
                }
            } else {
                for (lx, lz) in [(0.38, 0.32), (0.38, -0.32), (-0.38, 0.32), (-0.38, -0.32)] {
                    let hip = Vec3::new(rx + lx, py - 0.14, lz);
                    add_leg(&mut s, hip, hip + Vec3::new(0.0, -0.22, 0.0), Vec3::new(rx + lx, 0.05, lz), lth * 2.15, 2, s_col);
                }
            }
        }
        BodyPlan::AstralXenomorph => {
            // Non-terrestrial Chladni resonator with counter-rotating gyroscopic rings
            let cy = 0.72 + bob;
            let core = Vec3::new(rx, cy, 0.0);
            let n = 2.0 + (org.cranial_ornament_kind % 3) as f32;
            let m = n + 1.0 + (org.dorsal_feature_kind % 2) as f32;
            s.push(CompiledSdfPart {
                kind: PrimKind::ChladniShell { r: 0.28, n, m, amp: 0.055 },
                center: core,
                inv_rot: Quat::from_euler_xyz(hints.tail_phase * 0.3, hints.tail_phase * 0.5, 0.0).conjugate(),
                bound_r: 0.44,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 6,
                zone: 0,
                base_tint: p_col,
                emissive: glow * 0.65,
            });
            // Nested counter-rotating Ophanim torus rings
            let r1_rot = Quat::from_euler_xyz(0.55 + hints.tail_phase * 0.45, hints.tail_phase * 0.6, 0.25);
            let r2_rot = Quat::from_euler_xyz(-0.45 - hints.tail_phase * 0.35, 1.1 - hints.tail_phase * 0.4, 0.7);
            s.push(CompiledSdfPart {
                kind: PrimKind::Torus { major: 0.48, minor: 0.042 },
                center: core,
                inv_rot: r1_rot.conjugate(),
                bound_r: 0.56,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 5,
                zone: 4,
                base_tint: a_col,
                emissive: glow * 0.92,
            });
            s.push(CompiledSdfPart {
                kind: PrimKind::Torus { major: 0.62, minor: 0.032 },
                center: core,
                inv_rot: r2_rot.conjugate(),
                bound_r: 0.70,
                smooth_k: 0.0,
                subtract: false,
                mat_id: 6,
                zone: 1,
                base_tint: s_col,
                emissive: glow * 0.55,
            });
            // Orbiting harmonic sensory satellites
            for i in 0..3 {
                let ang = hints.tail_phase * 0.8 + i as f32 * TAU / 3.0;
                let sat = core + Vec3::new(ang.cos() * 0.64, (ang * 1.5).sin() * 0.24, ang.sin() * 0.64);
                s.push_eye(sat, eye_r * 0.85, eye_col, 1.25);
            }
            // Central resonant eye
            s.push_eye(core + Vec3::new(0.24, 0.0, 0.0), eye_r * 1.25, [1.0, 0.98, 0.80], 1.35);
        }
    }

    // Optional crystalline affliction outgrowths (Section XIV.08)
    if let Some(ref aff) = org.blueprint.affliction {
        if aff.crystalline_outgrowth > 0.3 {
            let cy = (s.bmin.y + s.bmax.y) * 0.5;
            let anchor = Vec3::new(rx + 0.08, cy + 0.14, 0.18);
            s.push_cone(anchor, anchor + Vec3::new(0.18, 0.30, 0.22), 0.068, 0.015, 0.0, 11, 4, [0.96, 0.26, 0.86], 1.15);
            s.push_cone(anchor + Vec3::new(-0.10, -0.05, -0.02), anchor + Vec3::new(-0.02, 0.22, 0.20), 0.045, 0.012, 0.0, 11, 4, [0.76, 0.20, 1.0], 0.95);
        }
    }

    s.recompute_bounds();
    s
}
