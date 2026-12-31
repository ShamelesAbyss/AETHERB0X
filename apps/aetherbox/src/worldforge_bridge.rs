//! Optional, read-only WorldForge VI geology survey for the top-down sandbox.
//! Cosmogenesis generates side-view transects; each planar band selects one
//! transect. These are reportable cores, not interpolated planar ore seams or
//! a second surface/physics world. VII handles viewport overlap/reuse.
use eidolith::{
    chunk::{Chunk, CHUNK_SIDE},
    genesis::Size,
    worldforge::{
        cosmogenesis::{
            descriptor::{hash_domain, ModifierFlags, WorldDescriptor},
            geology::{DepositForm, DepositNode},
            materials::CosmoMatter,
            pipeline::generate_chunk_cosmo,
            plan::{TerrainFamily, WorldPlan},
        },
        overdrive::{RevisionedViewCache, ViewCacheKey, ViewCacheStats},
    },
};

const ROWS: usize = 4;
const COLS: usize = 8;
const CORES: usize = ROWS * COLS;
const MAX_VIEW_SIDE: u16 = 32;
const RECIPE: u64 = 1;
pub const OUTSIDE: u8 = 255;

// Exact-256 is a qualified native geometry, not permission to construct a
// larger public world. Survey cost still depends only on the bounded window.
fn supports_survey_side(side: u16) -> bool {
    (16..=128).contains(&side) || side == 256
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepositLead {
    pub id: u64,
    pub grade: u8,
    pub host: CosmoMatter,
    pub form: DepositForm,
    pub source_xy: [i32; 2],
}

impl From<&DepositNode> for DepositLead {
    fn from(n: &DepositNode) -> Self {
        Self {
            id: n.id,
            grade: n.grade,
            host: n.host,
            form: n.form,
            source_xy: [n.x, n.y],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeologySample {
    pub descriptor_fingerprint: u64,
    /// The exact side-view coordinate of the center sample.
    pub core_xy: [i32; 2],
    pub region: u16,
    pub family: TerrainFamily,
    pub moisture: u16,
    pub heat: u16,
    pub fault_offset: i32,
    /// Ordered upper / center / lower (8, 16, 24 in sampled chunk).
    pub strata: [CosmoMatter; 3],
    pub deposit: Option<DepositLead>,
}

pub struct WorldforgeBridge {
    seed: u64,
    cores: [GeologySample; CORES],
}

impl WorldforgeBridge {
    /// Explicit opt-in startup work: four Tiny plans and at most 32 chunk
    /// generations. Intermediate plans and chunks are not retained.
    pub fn build(seed: u64) -> Option<Self> {
        let mut found = Vec::with_capacity(CORES);
        for band in 0..ROWS {
            let plan = transect(seed, band);
            for col in 0..COLS {
                let x = column(&plan, col);
                let chunk = Chunk::from_world(x, plan.surface_y(x) + 32);
                let generated = generate_chunk_cosmo(&plan, chunk)?;
                let local_x = x.rem_euclid(CHUNK_SIDE) as usize;
                let y = chunk.y * CHUNK_SIDE + 16;
                let strata = [8, 16, 24].map(|ry| generated[ry * CHUNK_SIDE as usize + local_x]);
                let r = plan.region_for_x(x);
                let deposit = plan
                    .deposits
                    .iter()
                    .filter_map(|d| {
                        let (dx, dy) = ((d.x - x).abs(), (d.y - y).abs());
                        (dx <= 24 && dy <= 24).then_some((dx + dy, d))
                    })
                    .min_by_key(|&(distance, d)| (distance, d.id))
                    .map(|(_, d)| d.into());
                found.push(GeologySample {
                    descriptor_fingerprint: plan.fingerprint,
                    core_xy: [x, y],
                    region: r.index,
                    family: r.family,
                    moisture: r.moisture,
                    heat: plan.heat_at(x, y),
                    fault_offset: plan.fault_offset_at(x),
                    strata,
                    deposit,
                });
            }
        }
        Some(Self {
            seed,
            cores: found.try_into().ok()?,
        })
    }

    /// Coarse report lookup only. The caller still reads authoritative
    /// ENTROPY cells for actual world terrain, resources, or eligibility.
    pub fn sample(&self, side: u16, x: u16, y: u16) -> Option<GeologySample> {
        if !supports_survey_side(side) || x >= side || y >= side {
            return None;
        }
        let (x, y, n) = (usize::from(x), usize::from(y), usize::from(side));
        Some(self.cores[(y * ROWS / n) * COLS + (x * COLS / n)])
    }

    fn key(&self, side: u16) -> ViewCacheKey {
        let mut id = [0u8; 16];
        id[..8].copy_from_slice(&self.seed.to_le_bytes());
        id[8..].copy_from_slice(&RECIPE.to_le_bytes());
        ViewCacheKey {
            world_id: id,
            session_gen: RECIPE,
            content_rev: u64::from(side),
        }
    }
}

fn transect(seed: u64, band: usize) -> WorldPlan {
    let seed = hash_domain(seed, 0x4142_5856, RECIPE, 0, band as i32, 0);
    WorldPlan::build(WorldDescriptor::new(
        Size::Tiny,
        seed as i64,
        ModifierFlags::NONE,
    ))
}

fn column(plan: &WorldPlan, col: usize) -> i32 {
    -plan.width / 2 + ((2 * col + 1) as i32) * plan.width / (2 * COLS as i32)
}

/// A real WorldForge VII strip-scroll cache over the middle stratum of
/// generated survey cores. The cache is disposable presentation state.
pub struct SurveyViewport(RevisionedViewCache);

impl SurveyViewport {
    pub fn new(w: u16, h: u16) -> Option<Self> {
        if !(1..=MAX_VIEW_SIDE).contains(&w) || !(1..=MAX_VIEW_SIDE).contains(&h) {
            return None;
        }
        Some(Self(RevisionedViewCache::new(
            usize::from(w),
            usize::from(h),
        )))
    }
    /// Invalid geometry leaves the prior view unchanged; false also means
    /// an unchanged valid view. Out-of-world samples inside a valid view
    /// are marked OUTSIDE, not mistaken for Air.
    pub fn update(&mut self, bridge: &WorldforgeBridge, side: u16, [x, y]: [i32; 2]) -> bool {
        if !supports_survey_side(side)
            || x < -(MAX_VIEW_SIDE as i32)
            || y < -(MAX_VIEW_SIDE as i32)
            || x >= i32::from(side)
            || y >= i32::from(side)
        {
            return false;
        }
        self.0.update(bridge.key(side), x, y, |sx, sy| {
            let (Ok(tx), Ok(ty)) = (u16::try_from(sx), u16::try_from(sy)) else {
                return OUTSIDE;
            };
            bridge
                .sample(side, tx, ty)
                .map_or(OUTSIDE, |s| s.strata[1] as u8)
        })
    }
    pub fn cells(&self) -> &[u8] {
        self.0.cells()
    }
    pub fn stats(&self) -> ViewCacheStats {
        self.0.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_report_uses_real_vi_materials_and_repeats_by_seed() {
        let a = WorldforgeBridge::build(42).unwrap();
        let b = WorldforgeBridge::build(42).unwrap();
        let c = WorldforgeBridge::build(1989).unwrap();
        assert_eq!(a.cores, b.cores);
        assert!(a
            .cores
            .iter()
            .zip(c.cores)
            .any(|(p, q)| p.strata != q.strata));
        assert!(a
            .cores
            .iter()
            .zip(c.cores)
            .any(|(p, q)| p.moisture != q.moisture || p.family != q.family));
        assert_ne!(a.sample(64, 10, 4), a.sample(64, 10, 45));
        assert_ne!(a.sample(64, 10, 4), a.sample(64, 50, 4));
        assert!(a.sample(64, 64, 0).is_none() && a.sample(129, 0, 0).is_none());

        let plan = transect(42, 1);
        let core = a.sample(64, 18, 18).unwrap();
        assert_eq!(core.descriptor_fingerprint, plan.fingerprint);
        let [x, y] = core.core_xy;
        let block = generate_chunk_cosmo(&plan, Chunk::from_world(x, y)).unwrap();
        for (i, dy) in [-8, 0, 8].into_iter().enumerate() {
            let j = (y + dy).rem_euclid(CHUNK_SIDE) * CHUNK_SIDE + x.rem_euclid(CHUNK_SIDE);
            assert_eq!(core.strata[i], block[j as usize]);
        }
        if let Some(lead) = core.deposit {
            let d = plan.deposits.iter().find(|d| d.id == lead.id).unwrap();
            assert_eq!(lead, DepositLead::from(d));
        }
    }

    #[test]
    fn genuine_vii_view_scroll_reuses_only_overlap_and_seed_switch_invalidates() {
        let a = WorldforgeBridge::build(17).unwrap();
        let b = WorldforgeBridge::build(18).unwrap();
        assert!(SurveyViewport::new(33, 4).is_none());
        let mut v = SurveyViewport::new(8, 4).unwrap();
        assert!(v.update(&a, 64, [3, 3]));
        assert_eq!(v.stats().cells_regenerated, 32);
        assert!(!v.update(&a, 64, [3, 3]));
        assert_eq!(v.stats().no_op_hits, 1);
        assert!(v.update(&a, 64, [4, 3]));
        assert_eq!(v.stats().strip_updates, 1);
        assert_eq!(v.stats().cells_regenerated, 36);
        assert!(v.update(&b, 64, [4, 3]));
        assert_eq!(v.stats().full_rebuilds, 2);
        for (i, &m) in v.cells().iter().enumerate() {
            assert_eq!(
                m,
                b.sample(64, 4 + (i % 8) as u16, 3 + (i / 8) as u16)
                    .unwrap()
                    .strata[1] as u8
            );
        }
        assert!(v.update(&b, 64, [-1, 3]));
        assert_eq!(v.cells()[0], OUTSIDE);
    }
    #[test]
    fn exact_256_far_edge_uses_real_core_and_only_refreshes_exposed_strip() {
        let survey = WorldforgeBridge::build(17).unwrap();
        let expected = survey.sample(256, 255, 255).unwrap();
        assert_eq!(Some(expected), survey.sample(128, 127, 127));
        assert_eq!(expected, survey.cores[CORES - 1]);
        assert!(survey.sample(256, 256, 255).is_none());
        assert!(survey.sample(256, 255, 256).is_none());
        for invalid in [129, 255, 257] {
            assert!(survey.sample(invalid, 1, 1).is_none());
        }

        let mut v = SurveyViewport::new(4, 3).unwrap();
        assert!(v.update(&survey, 128, [126, 126]));
        let old = v.cells().to_vec();
        assert_eq!(old[5], expected.strata[1] as u8);
        assert_eq!(old[6], OUTSIDE);
        assert!(v.update(&survey, 256, [253, 254]));
        assert_eq!(v.stats().full_rebuilds, 2);
        assert_eq!(v.cells()[6], expected.strata[1] as u8); // (255, 255)
        assert_eq!(v.cells()[7], OUTSIDE); // next tile east, not wrapped
        assert_eq!(v.cells()[10], OUTSIDE); // next tile south, not wrapped
        let count = v.stats().cells_regenerated;
        assert!(v.update(&survey, 256, [254, 254]));
        assert_eq!(v.stats().strip_updates, 1);
        assert_eq!(v.stats().cells_regenerated, count + 3);
        assert_eq!(v.cells()[5], expected.strata[1] as u8);
        assert_eq!(v.cells()[6], OUTSIDE);
        let stable = v.cells().to_vec();
        assert!(!v.update(&survey, 256, [256, 254]));
        assert!(!v.update(&survey, 255, [1, 1]));
        assert_eq!(v.cells(), stable);

        assert!(v.update(&survey, 128, [126, 126]));
        assert_eq!(v.stats().full_rebuilds, 3);
        assert_eq!(v.cells(), old);
    }
}
