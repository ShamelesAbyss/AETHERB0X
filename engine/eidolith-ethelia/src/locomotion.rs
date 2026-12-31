//! ANIMA-Ethelia — Automatic hierarchical skeletons, coupled Central Pattern
//! Generator (CPG) multi-leg gaits (`2`, `4`, `6`, `8` legs), FABRIK serpentine
//! and tendril chains, personality-modulated posture, locomotion validation
//! measuring **actual IK-solved foot joints** (`solved_end`), SDF geometry
//! attachment verification, and generic N-legged Atelier `contacts.json` export.

use crate::anatomy::{build_organism_sdf, PoseHints};
use crate::blueprint::ExpressedOrganism;
use crate::chroma_bio::generate_bio_palette;
use crate::taxonomy::BodyPlan;
use eidolith_prometheus::anima::{solve_fabrik, solve_two_bone_ik};
use eidolith_prometheus::math::{clamp, lerp, Vec3, PI, TAU};
use eidolith_prometheus::morphos::SdfScene;
use std::collections::BTreeMap;

/// Ten expressive procedural animation clips covering locomotion, rest & emotion.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CreatureClip {
    Idle,
    Walk,
    Run,
    Curious,
    Forage,
    Rest,
    Call,
    Threat,
    Flee,
    MagicalPulse,
}

impl CreatureClip {
    pub const ALL: [Self; 10] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Curious,
        Self::Forage,
        Self::Rest,
        Self::Call,
        Self::Threat,
        Self::Flee,
        Self::MagicalPulse,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Curious => "curious",
            Self::Forage => "forage",
            Self::Rest => "rest",
            Self::Call => "call",
            Self::Threat => "threat",
            Self::Flee => "flee",
            Self::MagicalPulse => "magical_pulse",
        }
    }

    pub const fn frame_count(self) -> usize {
        match self {
            Self::Walk | Self::Run | Self::Idle => 8,
            _ => 6,
        }
    }

    pub const fn frame_duration_ms(self) -> u32 {
        match self {
            Self::Run | Self::Flee => 75,
            Self::Walk => 100,
            Self::Idle | Self::Rest => 160,
            _ => 125,
        }
    }
}

/// Active planted stance contact in world coordinates (meters), recording the
/// **actual IK-solved** foot position (`world_pos = solved_end`) alongside the
/// pre-IK desired target (`desired_pos`).
#[derive(Clone, Debug)]
pub struct LimbContact {
    pub id: String,
    pub limb_idx: usize,
    pub world_pos: Vec3,
    pub desired_pos: Vec3,
}

/// Posed hierarchical skeleton + honest diagnostic data driving `anatomy::build_organism_sdf`.
#[derive(Clone, Debug)]
pub struct PosedCreature {
    pub hints: PoseHints,
    pub bone_segments: Vec<(Vec3, Vec3)>,
    pub contacts: Vec<LimbContact>,
    pub ground_penetration_m: f32,
    pub max_bone_stretch_ratio: f32,
    pub max_ik_reach_error_m: f32,
    pub root_world_x: f32,
    pub thigh_len: f32,
    pub shin_len: f32,
}

/// Return coupled CPG phase offsets for `2`, `4`, `6`, or `8` legs.
/// Legs are grouped front-to-back, alternating left (`+Z`) and right (`-Z`).
pub fn cpg_phase_offsets(leg_count: u8) -> Vec<f32> {
    match leg_count {
        2 => vec![0.0, 0.5],
        4 => vec![0.0, 0.5, 0.5, 0.0],
        6 => vec![0.0, 0.5, 0.5, 0.0, 0.0, 0.5],
        8 => vec![0.0, 0.5, 0.25, 0.75, 0.5, 0.0, 0.75, 0.25],
        _ => Vec::new(),
    }
}

fn rest_leg_anchors(plan: BodyPlan, elong: f32, limb_scale: f32) -> (Vec<Vec3>, Vec<Vec3>, f32, f32) {
    let (hips, feet) = match plan {
        BodyPlan::MyceloidBiped => (
            vec![Vec3::new(0.0, 0.42 * limb_scale, 0.13), Vec3::new(0.0, 0.42 * limb_scale, -0.13)],
            vec![Vec3::new(0.0, 0.035, 0.13), Vec3::new(0.0, 0.035, -0.13)],
        ),
        BodyPlan::TroglodyteHumanoid => (
            vec![Vec3::new(0.0, 0.40, 0.11), Vec3::new(0.0, 0.40, -0.11)],
            vec![Vec3::new(0.0, 0.04, 0.11), Vec3::new(0.0, 0.04, -0.11)],
        ),
        BodyPlan::CervidQuadruped => (
            vec![
                Vec3::new(0.32 * elong, 0.50 * limb_scale, 0.14),
                Vec3::new(0.32 * elong, 0.50 * limb_scale, -0.14),
                Vec3::new(-0.32 * elong, 0.50 * limb_scale, 0.14),
                Vec3::new(-0.32 * elong, 0.50 * limb_scale, -0.14),
            ],
            vec![
                Vec3::new(0.32 * elong, 0.035, 0.14),
                Vec3::new(0.32 * elong, 0.035, -0.14),
                Vec3::new(-0.32 * elong, 0.035, 0.14),
                Vec3::new(-0.32 * elong, 0.035, -0.14),
            ],
        ),
        BodyPlan::ArmoredCarapace => (
            vec![
                Vec3::new(0.26, 0.24, 0.26), Vec3::new(0.26, 0.24, -0.26),
                Vec3::new(-0.26, 0.24, 0.26), Vec3::new(-0.26, 0.24, -0.26),
            ],
            vec![
                Vec3::new(0.26, 0.04, 0.28), Vec3::new(0.26, 0.04, -0.28),
                Vec3::new(-0.26, 0.04, 0.28), Vec3::new(-0.26, 0.04, -0.28),
            ],
        ),
        BodyPlan::BotanicalAmbulatory => (
            vec![
                Vec3::new(0.16, 0.42, 0.18), Vec3::new(0.16, 0.42, -0.18),
                Vec3::new(-0.16, 0.42, 0.18), Vec3::new(-0.16, 0.42, -0.18),
            ],
            vec![
                Vec3::new(0.22, 0.04, 0.24), Vec3::new(0.22, 0.04, -0.24),
                Vec3::new(-0.22, 0.04, 0.24), Vec3::new(-0.22, 0.04, -0.24),
            ],
        ),
        BodyPlan::ColossalBehemoth => (
            vec![
                Vec3::new(0.38, 0.48, 0.32), Vec3::new(0.38, 0.48, -0.32),
                Vec3::new(-0.38, 0.48, 0.32), Vec3::new(-0.38, 0.48, -0.32),
            ],
            vec![
                Vec3::new(0.38, 0.05, 0.32), Vec3::new(0.38, 0.05, -0.32),
                Vec3::new(-0.38, 0.05, 0.32), Vec3::new(-0.38, 0.05, -0.32),
            ],
        ),
        BodyPlan::HexapodArthropod => (
            vec![
                Vec3::new(0.18, 0.26 * limb_scale, 0.16), Vec3::new(0.18, 0.26 * limb_scale, -0.16),
                Vec3::new(0.0, 0.26 * limb_scale, 0.17), Vec3::new(0.0, 0.26 * limb_scale, -0.17),
                Vec3::new(-0.18, 0.26 * limb_scale, 0.16), Vec3::new(-0.18, 0.26 * limb_scale, -0.16),
            ],
            vec![
                Vec3::new(0.26, 0.028, 0.34), Vec3::new(0.26, 0.028, -0.34),
                Vec3::new(0.0, 0.028, 0.38), Vec3::new(0.0, 0.028, -0.38),
                Vec3::new(-0.26, 0.028, 0.34), Vec3::new(-0.26, 0.028, -0.34),
            ],
        ),
        BodyPlan::OctopodArachnid => (
            vec![
                Vec3::new(0.20, 0.26 * limb_scale, 0.15), Vec3::new(0.20, 0.26 * limb_scale, -0.15),
                Vec3::new(0.09, 0.26 * limb_scale, 0.17), Vec3::new(0.09, 0.26 * limb_scale, -0.17),
                Vec3::new(-0.04, 0.26 * limb_scale, 0.17), Vec3::new(-0.04, 0.26 * limb_scale, -0.17),
                Vec3::new(-0.16, 0.26 * limb_scale, 0.15), Vec3::new(-0.16, 0.26 * limb_scale, -0.15),
            ],
            vec![
                Vec3::new(0.42, 0.025, 0.36), Vec3::new(0.42, 0.025, -0.36),
                Vec3::new(0.18, 0.025, 0.48), Vec3::new(0.18, 0.025, -0.48),
                Vec3::new(-0.12, 0.025, 0.48), Vec3::new(-0.12, 0.025, -0.48),
                Vec3::new(-0.36, 0.025, 0.36), Vec3::new(-0.36, 0.025, -0.36),
            ],
        ),
        _ => (Vec::new(), Vec::new()),
    };

    if hips.is_empty() {
        return (hips, feet, 0.0, 0.0);
    }
    // Derive bone segment lengths directly from actual hip-to-foot rest geometry so
    // every bauplan, life stage, and extreme limb proportion retains bent-knee reachability.
    let mut max_rest_d = 0.0f32;
    for (h, f) in hips.iter().zip(&feet) {
        max_rest_d = max_rest_d.max((*h - *f).length());
    }
    let seg_len = (max_rest_d * 0.72).max(0.12);
    (hips, feet, seg_len, seg_len)
}

/// Evaluate a deterministic posed creature using coupled CPG phases + exact 2-bone IK
/// (world-locked stance contacts validated on `solved_end`) or FABRIK serpentine chains.
pub fn evaluate_creature_pose(
    org: &ExpressedOrganism,
    clip: CreatureClip,
    frame_idx: usize,
) -> PosedCreature {
    let n = clip.frame_count();
    let fi = frame_idx % n;
    let phase = fi as f32 / n as f32;
    let ang = phase * TAU;

    let heavy_damp = clamp(1.0 / (0.65 + org.mass_kg.ln().max(0.0) * 0.22), 0.38, 1.15);
    let nervous_jitter = if org.caution > 0.65 && matches!(clip, CreatureClip::Curious | CreatureClip::Idle) {
        (ang * 3.0).sin() * 0.015 * org.caution
    } else {
        0.0
    };
    let limb_scale = match org.blueprint.plan {
        BodyPlan::MyceloidBiped => org.limb_length.clamp(0.45, 1.35),
        BodyPlan::CervidQuadruped => org.limb_length.clamp(0.75, 1.35),
        BodyPlan::HexapodArthropod | BodyPlan::OctopodArachnid => org.limb_length.clamp(0.70, 1.30),
        _ => 1.0,
    };

    let (hips_rest, feet_rest, l1, l2) = rest_leg_anchors(org.blueprint.plan, org.elongation, limb_scale);
    let reach_budget = if l1 > 0.0 {
        // Guarantee stance targets stay cleanly inside the 2-bone IK reachable envelope.
        (l1 + l2) * 0.34
    } else {
        0.36
    };
    let stride = match clip {
        CreatureClip::Walk => (0.28 * heavy_damp.min(1.0)).min(reach_budget),
        CreatureClip::Run | CreatureClip::Flee => (0.36 * heavy_damp.min(1.0)).min(reach_budget * 1.10),
        _ => 0.0,
    };
    let root_x = phase * stride;

    let (bob, head_pitch, head_roll, flap, pulse, burst, eye_open, glow_mult) = match clip {
        CreatureClip::Idle => (ang.sin() * 0.020 * heavy_damp, nervous_jitter, (ang * 0.5).sin() * 0.04, 0.2 + ang.sin() * 0.14, 1.0 + ang.sin() * 0.05, 0.0, 0.96, 1.0 + ang.sin() * 0.12),
        CreatureClip::Walk => ((ang * 2.0).cos() * -0.020 * heavy_damp, 0.08, (ang).sin() * 0.05, 0.1 + ang.sin() * 0.58, 1.0 + ang.sin() * 0.12, 0.0, 1.0, 1.02),
        CreatureClip::Run | CreatureClip::Flee => ((ang * 2.0).cos() * -0.028 * heavy_damp, 0.18, ang.sin() * 0.08, ang.sin() * 0.78, 1.0 + ang.sin() * 0.16, 0.0, 1.12, 1.10),
        CreatureClip::Curious => ((phase * PI).sin() * 0.02, 0.22 * (phase * PI).sin(), 0.26 * (phase * PI).sin(), 0.35 + (phase * PI).sin() * 0.2, 1.06, 0.0, 1.25, 1.22),
        CreatureClip::Forage => (-(phase * PI).sin() * 0.04, 0.36 * (phase * PI).sin(), 0.0, 0.12, 0.98, 0.0, 0.92, 1.05),
        CreatureClip::Rest => (-0.03 + ang.sin() * 0.010, 0.16, 0.0, 0.02, 0.92, 0.0, 0.32, 0.55),
        CreatureClip::Call => ((phase * PI).sin() * 0.03, -0.26 * (phase * PI).sin(), 0.0, 0.45, 1.14, 0.0, 1.15, 1.32),
        CreatureClip::Threat => (0.04 * (phase * PI).sin(), -0.18, 0.0, 0.62, 1.18, 0.55 * (phase * PI).sin(), 0.65, 1.25),
        CreatureClip::MagicalPulse => ((phase * PI).sin() * 0.06, -0.1, 0.0, 0.35 + (phase * PI).sin() * 0.4, 1.16, (phase * PI).sin() * 0.95, 1.10, 1.35),
    };

    let mut limb_hips = Vec::with_capacity(hips_rest.len());
    let mut limb_knees = Vec::with_capacity(hips_rest.len());
    let mut limb_targets = Vec::with_capacity(hips_rest.len());
    let mut bone_segments = Vec::new();
    let mut contacts = Vec::new();
    let mut ground_pen = 0.0f32;
    let mut max_stretch = 0.0f32;
    let mut max_reach_err = 0.0f32;

    if !hips_rest.is_empty() {
        let offsets = cpg_phase_offsets(hips_rest.len() as u8);
        let is_walking = matches!(clip, CreatureClip::Walk | CreatureClip::Run | CreatureClip::Flee);
        let lift_h = match org.blueprint.plan {
            BodyPlan::ColossalBehemoth => 0.07,
            BodyPlan::HexapodArthropod | BodyPlan::OctopodArachnid => 0.09,
            _ => 0.13,
        };

        for i in 0..hips_rest.len() {
            let hip = hips_rest[i] + Vec3::new(root_x, bob, 0.0);
            let leg_phase = (phase + offsets[i]).rem_euclid(1.0);
            let rest_f = feet_rest[i];

            let (foot_world, contact_id) = if !is_walking {
                (rest_f, Some(format!("{}_l{}_rest", clip.name(), i)))
            } else if leg_phase < 0.55 {
                let cycle_anchor = if offsets[i] < 0.45 {
                    stride * 0.25
                } else {
                    stride * 0.65
                };
                let fw = Vec3::new(rest_f.x + cycle_anchor, rest_f.y, rest_f.z);
                let pin_group = if offsets[i] < 0.45 { "grpA" } else { "grpB" };
                (fw, Some(format!("{}_l{}_{}", clip.name(), i, pin_group)))
            } else {
                let s = (leg_phase - 0.55) / 0.45;
                let base_shift = if offsets[i] < 0.45 { stride * 0.25 } else { stride * 0.65 };
                let x = lerp(rest_f.x + base_shift - stride * 0.35, rest_f.x + base_shift + stride * 0.35, s);
                let y = rest_f.y + (s * PI).sin() * lift_h;
                (Vec3::new(x, y, rest_f.z), None)
            };

            let side = if hips_rest[i].z >= 0.0 { 1.0 } else { -1.0 };
            let pole = match org.blueprint.plan {
                BodyPlan::HexapodArthropod | BodyPlan::OctopodArachnid => {
                    hip + Vec3::new(0.0, 0.38, side * 0.32)
                }
                BodyPlan::CervidQuadruped => {
                    let is_front = i < 2;
                    hip + Vec3::new(if is_front { -0.4 } else { 0.4 }, -0.05, side * 0.06)
                }
                _ => hip + Vec3::new(0.55, 0.08, side * 0.10),
            };

            // Solve 2-bone IK FIRST so contacts, drift, penetration, and stretch reflect actual geometry!
            let (knee, solved_end) = solve_two_bone_ik(hip, foot_world, pole, l1, l2);
            let actual_l1 = (knee - hip).length();
            let actual_l2 = (solved_end - knee).length();
            let reach_err = (solved_end - foot_world).length();
            max_reach_err = max_reach_err.max(reach_err);
            max_stretch = max_stretch
                .max((actual_l1 - l1).abs() / l1.max(0.01))
                .max((actual_l2 - l2).abs() / l2.max(0.01));
            if solved_end.y < 0.0 {
                ground_pen = ground_pen.max(-solved_end.y);
            }
            if knee.y < 0.0 {
                ground_pen = ground_pen.max(-knee.y);
            }

            if let Some(id) = contact_id {
                contacts.push(LimbContact {
                    id,
                    limb_idx: i,
                    world_pos: solved_end,
                    desired_pos: foot_world,
                });
            }

            limb_hips.push(hip);
            limb_knees.push(knee);
            limb_targets.push(solved_end);
            bone_segments.push((hip, knee));
            bone_segments.push((knee, solved_end));
        }

        let spine_base = Vec3::new(root_x - 0.18, hips_rest[0].y + 0.08 + bob, 0.0);
        let spine_top = Vec3::new(root_x + 0.18, hips_rest[0].y + 0.24 + bob, 0.0);
        bone_segments.push((spine_base, spine_top));
    }

    // FABRIK undulatory chain for serpentine creatures (segment-length preserving!)
    let mut spine_pts = Vec::new();
    if org.blueprint.plan == BodyPlan::SerpentineSegmented {
        let count = org.segment_count.clamp(7, 13);
        let seg_len = 1.45 * org.elongation * 0.85 / (count - 1) as f32;
        let head = Vec3::new(root_x + 0.62 * org.elongation * 0.85, 0.36 + bob, (ang).sin() * 0.10);
        spine_pts.push(head);
        for i in 1..count {
            let t = i as f32 / (count - 1) as f32;
            let wave_z = (t * TAU * 1.1 + ang).sin() * 0.16 * (0.35 + org.flexibility * 0.65);
            let prev = spine_pts[i - 1];
            let dir = Vec3::new(-seg_len, -0.02, wave_z - (prev.z - head.z) * 0.35).normalized();
            let next = prev + dir * seg_len;
            spine_pts.push(Vec3::new(next.x, next.y.max(0.10), next.z));
        }
        let target_tail = Vec3::new(
            root_x - 0.72 * org.elongation * 0.85,
            0.16,
            (ang + PI * 0.7).sin() * 0.32,
        );
        solve_fabrik(&mut spine_pts, target_tail, 6);
        // Clamp ground clearance while re-enforcing exact vertebra spacing from head to tail.
        for i in 1..count {
            let prev = spine_pts[i - 1];
            let mut cur = spine_pts[i];
            cur.y = cur.y.max(0.10);
            let delta = cur - prev;
            let dist = delta.length();
            if dist > 1e-4 {
                spine_pts[i] = prev + delta * (seg_len / dist);
                if spine_pts[i].y < 0.10 {
                    // Rotate downward tilt back onto the ground plane while keeping exact seg_len.
                    spine_pts[i].y = 0.10;
                    let dy = spine_pts[i].y - prev.y;
                    let horiz_need = (seg_len * seg_len - dy * dy).max(0.0).sqrt();
                    let hx = spine_pts[i].x - prev.x;
                    let hz = spine_pts[i].z - prev.z;
                    let hlen = (hx * hx + hz * hz).sqrt().max(1e-4);
                    spine_pts[i].x = prev.x + (hx / hlen) * horiz_need;
                    spine_pts[i].z = prev.z + (hz / hlen) * horiz_need;
                }
            } else {
                spine_pts[i] = prev + Vec3::new(-seg_len, 0.0, 0.0);
            }
        }
        for w in spine_pts.windows(2) {
            bone_segments.push((w[0], w[1]));
            let d = (w[1] - w[0]).length();
            max_stretch = max_stretch.max((d - seg_len).abs() / seg_len.max(0.01));
        }
    } else if bone_segments.is_empty() {
        let c = Vec3::new(root_x, 0.64 + bob, 0.0);
        bone_segments.push((c + Vec3::new(-0.34, 0.0, 0.0), c + Vec3::new(0.34, 0.0, 0.0)));
        bone_segments.push((c, c + Vec3::new(0.0, 0.32, 0.0)));
        bone_segments.push((c, c + Vec3::new(0.0, 0.08 + flap.sin() * 0.22, 0.44)));
        bone_segments.push((c, c + Vec3::new(0.0, 0.08 + flap.sin() * 0.22, -0.44)));
    }

    PosedCreature {
        hints: PoseHints {
            root_x,
            body_bob: bob,
            head_pitch,
            head_roll,
            wing_flap_rad: flap,
            tail_phase: ang,
            pulse_scale: pulse,
            spore_burst: burst,
            eye_open,
            glow_mult,
            limb_targets,
            limb_knees,
            limb_hips,
            spine_pts,
        },
        bone_segments,
        contacts,
        ground_penetration_m: ground_pen,
        max_bone_stretch_ratio: max_stretch,
        max_ik_reach_error_m: max_reach_err,
        root_world_x: root_x,
        thigh_len: l1,
        shin_len: l2,
    }
}

/// Complete locomotion quality validation report across one animation clip.
#[derive(Clone, Debug)]
pub struct LocomotionReport {
    pub plan: BodyPlan,
    pub clip: CreatureClip,
    pub max_pin_drift_px: f32,
    pub max_ik_reach_error_m: f32,
    pub max_ground_penetration_m: f32,
    pub max_bone_stretch_ratio: f32,
    pub max_frame_jump_m: f32,
    pub pass: bool,
}

/// Validate actual IK-solved contact-pin drift, reach error, ground penetration,
/// bone-length invariants, and frame-to-frame skeletal continuity.
pub fn validate_creature_locomotion(
    org: &ExpressedOrganism,
    clip: CreatureClip,
    scale_px_per_m: f32,
    max_drift_px: f32,
) -> LocomotionReport {
    let mut groups: BTreeMap<String, Vec<(f32, f32)>> = BTreeMap::new();
    let mut max_pen = 0.0f32;
    let mut max_stretch = 0.0f32;
    let mut max_reach_err = 0.0f32;
    let mut max_frame_jump = 0.0f32;
    let mut prev_pose: Option<PosedCreature> = None;

    for fi in 0..clip.frame_count() {
        let p = evaluate_creature_pose(org, clip, fi);
        max_pen = max_pen.max(p.ground_penetration_m);
        max_stretch = max_stretch.max(p.max_bone_stretch_ratio);
        max_reach_err = max_reach_err.max(p.max_ik_reach_error_m);
        if let Some(ref prev) = prev_pose {
            max_frame_jump = max_frame_jump.max((p.root_world_x - prev.root_world_x).abs());
            for (&a, &b) in prev.hints.limb_targets.iter().zip(&p.hints.limb_targets) {
                max_frame_jump = max_frame_jump.max((b - a).length());
            }
        }
        for c in &p.contacts {
            groups
                .entry(c.id.clone())
                .or_default()
                .push((c.world_pos.x * scale_px_per_m, -c.world_pos.y * scale_px_per_m));
        }
        prev_pose = Some(p);
    }

    let mut worst_drift = 0.0f32;
    for pts in groups.values() {
        for a in pts {
            for b in pts {
                let dx = a.0 - b.0;
                let dy = a.1 - b.1;
                worst_drift = worst_drift.max((dx * dx + dy * dy).sqrt());
            }
        }
    }

    let pass = worst_drift <= max_drift_px
        && max_reach_err <= 0.025
        && max_pen <= 0.001
        && max_stretch <= 0.05
        && max_frame_jump <= 0.65;

    LocomotionReport {
        plan: org.blueprint.plan,
        clip,
        max_pin_drift_px: worst_drift,
        max_ik_reach_error_m: max_reach_err,
        max_ground_penetration_m: max_pen,
        max_bone_stretch_ratio: max_stretch,
        max_frame_jump_m: max_frame_jump,
        pass,
    }
}

/// Independently evaluate the compiled 3D `OrganismSdf` at every solved skeletal joint
/// (hips, knees, solved feet, and spine points) and return the maximum signed distance.
/// Values `<= 0.06 m` confirm rendered geometry stays genuinely attached to the skeleton.
pub fn verify_skeleton_geometry_attachment(
    org: &ExpressedOrganism,
    clip: CreatureClip,
    frame_idx: usize,
) -> f32 {
    let pal = generate_bio_palette(
        org.blueprint.kingdom,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let pose = evaluate_creature_pose(org, clip, frame_idx);
    let sdf = build_organism_sdf(org, &pal, &pose.hints, 0.0, 0.0);
    let mut worst_dist = f32::NEG_INFINITY;
    for pt in pose
        .hints
        .limb_hips
        .iter()
        .chain(&pose.hints.limb_knees)
        .chain(&pose.hints.limb_targets)
        .chain(&pose.hints.spine_pts)
    {
        worst_dist = worst_dist.max(sdf.eval(*pt).dist);
    }
    if worst_dist.is_finite() {
        worst_dist
    } else {
        0.0
    }
}

/// Export an Atelier-compatible `contacts.json` for any `N`-legged Ethelia creature.
pub fn export_creature_contacts_json(
    org: &ExpressedOrganism,
    clip: CreatureClip,
    scale_px_per_m: f32,
) -> String {
    let dt_ms = clip.frame_duration_ms();
    let origin_x = 18.0f32;
    let origin_y = 56.0f32;
    let mut samples_json = Vec::new();

    for fi in 0..clip.frame_count() {
        let pose = evaluate_creature_pose(org, clip, fi);
        let root_px_x = origin_x + pose.root_world_x * scale_px_per_m;
        let root_px_y = origin_y;
        let time_ms = fi as u32 * dt_ms;
        let mut cs = Vec::new();
        for c in &pose.contacts {
            let wx = origin_x + c.world_pos.x * scale_px_per_m;
            let wy = origin_y - c.world_pos.y * scale_px_per_m;
            cs.push(format!(
                "        {{\"id\": \"{}\", \"limb\": \"leg_{}\", \"local_px\": [{:.4}, {:.4}]}}",
                c.id,
                c.limb_idx,
                wx - root_px_x,
                wy - root_px_y
            ));
        }
        samples_json.push(format!(
            "    {{\n      \"time_ms\": {time_ms},\n      \"root_px\": [{root_px_x:.4}, {root_px_y:.4}],\n      \"contacts\": [\n{}\n      ]\n    }}",
            cs.join(",\n")
        ));
    }

    format!(
        "{{\n  \"clip\": \"{}_{}\",\n  \"bauplan\": \"{}\",\n  \"leg_count\": {},\n  \"scale_px_per_m\": {:.2},\n  \"samples\": [\n{}\n  ]\n}}\n",
        org.blueprint.names.species_code.to_lowercase(),
        clip.name(),
        org.blueprint.plan.short_label(),
        org.leg_count,
        scale_px_per_m,
        samples_json.join(",\n")
    )
}
