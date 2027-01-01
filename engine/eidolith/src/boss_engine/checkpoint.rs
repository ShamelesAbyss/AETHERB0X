//! Exact ownership transfer for the private save of a segmented encounter.

use super::SegmentedChainRig;

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedChainState {
    pub segment_count: usize,
    pub spacing: f32,
    pub seg_x: Vec<f32>,
    pub seg_y: Vec<f32>,
    pub trail_x: Vec<f32>,
    pub trail_y: Vec<f32>,
    pub trail_head: usize,
    pub trail_len: usize,
}

impl SegmentedChainRig {
    pub fn checkpoint(&self) -> SegmentedChainState {
        SegmentedChainState {
            segment_count: self.segment_count,
            spacing: self.spacing,
            seg_x: self.seg_x.clone(),
            seg_y: self.seg_y.clone(),
            trail_x: self.trail_x.clone(),
            trail_y: self.trail_y.clone(),
            trail_head: self.trail_head,
            trail_len: self.trail_len,
        }
    }

    /// Require the same geometry and ring invariants as new/update_head.
    pub fn from_checkpoint(state: SegmentedChainState) -> Option<Self> {
        let SegmentedChainState {
            segment_count,
            spacing,
            seg_x,
            seg_y,
            trail_x,
            trail_y,
            trail_head,
            trail_len,
        } = state;
        if !(2..=32).contains(&segment_count) || !spacing.is_finite() || spacing < 0.5 {
            return None;
        }
        let cap = (segment_count * 32).max(128);
        if seg_x.len() != segment_count
            || seg_y.len() != segment_count
            || trail_x.len() != cap
            || trail_y.len() != cap
            || trail_head >= cap
            || !(1..=cap).contains(&trail_len)
            || (trail_len < cap && trail_head + 1 != trail_len)
            || seg_x[0] != trail_x[trail_head]
            || seg_y[0] != trail_y[trail_head]
            || !seg_x
                .iter()
                .chain(&seg_y)
                .chain(&trail_x)
                .chain(&trail_y)
                .all(|x| x.is_finite())
        {
            return None;
        }
        Some(Self {
            segment_count,
            spacing,
            seg_x,
            seg_y,
            trail_x,
            trail_y,
            trail_head,
            trail_len,
        })
    }
}

#[test]
fn checkpoint_chain_continues_before_and_after_wrap() {
    let mut rig = SegmentedChainRig::new(10, 1.4, 2.0, 2.0);
    for t in 0..700 {
        if matches!(t, 0 | 1 | 319 | 320 | 321 | 699) {
            let mut resumed = SegmentedChainRig::from_checkpoint(rig.checkpoint()).unwrap();
            assert_eq!(rig.checkpoint(), resumed.checkpoint());
            rig.update_head(t as f32, 6.0);
            resumed.update_head(t as f32, 6.0);
            assert_eq!(rig.checkpoint(), resumed.checkpoint());
            let mut bad = rig.checkpoint();
            bad.trail_head = bad.trail_x.len();
            assert!(SegmentedChainRig::from_checkpoint(bad).is_none());
        } else {
            rig.update_head(t as f32, (t % 9) as f32);
        }
    }
    let mut bad = rig.checkpoint();
    bad.seg_x[1] = f32::NAN;
    assert!(SegmentedChainRig::from_checkpoint(bad).is_none());
    let mut bad = rig.checkpoint();
    bad.trail_y.pop();
    assert!(SegmentedChainRig::from_checkpoint(bad).is_none());
}
