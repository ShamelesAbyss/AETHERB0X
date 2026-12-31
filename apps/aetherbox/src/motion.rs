// SPDX-License-Identifier: Apache-2.0
//! Presentation interpolation from authoritative tile observations. No time
//! source, pathfinding, simulation mutation, fabricated foot lock or draw calls.
use crate::view::Camera;
use std::collections::BTreeMap;

/// Leave the existing renderer's 512-quad actor/prop budget intact. Use one
/// namespaced id for each live citizen, creature, voyage or effect.
pub const MAX_TRACKS: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MotionObservation {
    pub id: u64,
    /// Monotonic caller-owned world/roster reset epoch.
    pub epoch: u64,
    pub tick: u64,
    pub tile: [u16; 2],
    /// Set for teleports, authoritative corrections or non-walk changes,
    /// including a move to a neighboring tile.
    pub discontinuity: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionFrame {
    pub id: u64,
    pub tick: u64,
    pub feet: [f32; 2],
    pub moving: bool,
    /// Existing StudioOverlay uses parity for a planted/striding pair.
    pub phase: u8,
    pub facing_left: bool,
}

impl MotionFrame {
    /// Conservative draw envelope for transparent sprite overhang, independent
    /// of simulated position. Camera may change for folding without restarting
    /// or re-anchoring animation.
    pub fn may_draw(self, camera: Camera, pane: [u16; 2], size_tiles: f32) -> bool {
        if pane.contains(&0) || !(0.18..=5.).contains(&size_tiles) {
            return false;
        }
        let pitch = camera.pitch();
        let origin = camera.origin(pane);
        let extent = pitch * size_tiles;
        (0..2).all(|i| {
            let center = origin[i] + self.feet[i] * pitch;
            center.is_finite() && center + extent > 0. && center - extent < f32::from(pane[i])
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MotionTrack {
    prev: [u16; 2],
    last: MotionObservation,
    phase_cursor: f32,
    facing_left: bool,
}

impl MotionTrack {
    pub fn new(first: MotionObservation) -> Self {
        Self {
            prev: first.tile,
            last: first,
            phase_cursor: 1.,
            facing_left: false,
        }
    }

    /// False means wrong id, stale epoch or stale tick; current track remains
    /// intact. Exact repeated samples do not reset the cursor.
    pub fn observe(&mut self, next: MotionObservation) -> bool {
        if next.id != self.last.id
            || next.epoch < self.last.epoch
            || (next.epoch == self.last.epoch && next.tick < self.last.tick)
        {
            return false;
        }
        if next == self.last {
            return true;
        }
        let before = self.last.tile;
        let same_epoch = next.epoch == self.last.epoch;
        let consecutive = self.last.tick.checked_add(1) == Some(next.tick);
        let adjacent = before != next.tile
            && before[0].abs_diff(next.tile[0]) <= 1
            && before[1].abs_diff(next.tile[1]) <= 1;
        if same_epoch && consecutive && adjacent && !next.discontinuity {
            self.prev = before;
            self.phase_cursor = 0.;
            if next.tile[0] != before[0] {
                self.facing_left = next.tile[0] < before[0];
            }
        } else {
            // No guessed path if an observation was skipped, a saved world
            // replaced, an actor warped, or the same tick was corrected.
            self.prev = next.tile;
            self.phase_cursor = 1.;
            if !same_epoch || next.discontinuity {
                self.facing_left = false;
            }
        }
        self.last = next;
        true
    }

    /// progress is the caller's normalized presentation phase for this tick.
    /// A pause resolves to authoritative feet without a lingering walk frame.
    /// NaN and backward phase jitter do not move an actor in reverse.
    pub fn frame(&mut self, progress: f32, paused: bool) -> MotionFrame {
        if paused {
            self.phase_cursor = 1.;
        } else if progress.is_finite() {
            self.phase_cursor = self.phase_cursor.max(progress.clamp(0., 1.));
        }
        let p = self.phase_cursor;
        // Cubic smoothstep gives zero endpoint speed but preserves the
        // authoritative segment; use the same path for all body plans.
        let t = p * p * (3. - 2. * p);
        let feet = std::array::from_fn(|i| {
            let a = f32::from(self.prev[i]);
            let b = f32::from(self.last.tile[i]);
            a + (b - a) * t + 0.5
        });
        let moving = p < 1. && self.prev != self.last.tile;
        // Hold the planted artwork at the two segment ends. This is a
        // stylized two-frame pacing choice, not a contact solver.
        let phase = u8::from(moving && (0.22..0.82).contains(&p));
        MotionFrame {
            id: self.last.id,
            tick: self.last.tick,
            feet,
            moving,
            phase,
            facing_left: self.facing_left,
        }
    }
}

#[derive(Default)]
pub struct MotionRoster {
    tracks: BTreeMap<u64, MotionTrack>,
}

impl MotionRoster {
    pub fn observe(&mut self, sample: MotionObservation) -> bool {
        if let Some(track) = self.tracks.get_mut(&sample.id) {
            return track.observe(sample);
        }
        if self.tracks.len() >= MAX_TRACKS {
            return false;
        }
        self.tracks.insert(sample.id, MotionTrack::new(sample));
        true
    }
    pub fn retain(&mut self, mut is_live: impl FnMut(u64) -> bool) {
        self.tracks.retain(|id, _| is_live(*id));
    }
    pub fn frames(
        &mut self,
        progress: f32,
        paused: bool,
    ) -> impl Iterator<Item = MotionFrame> + '_ {
        self.tracks
            .values_mut()
            .map(move |t| t.frame(progress, paused))
    }
    pub fn frame(&mut self, id: u64, progress: f32, paused: bool) -> Option<MotionFrame> {
        Some(self.tracks.get_mut(&id)?.frame(progress, paused))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ob(id: u64, tick: u64, tile: [u16; 2]) -> MotionObservation {
        MotionObservation {
            id,
            epoch: 7,
            tick,
            tile,
            discontinuity: false,
        }
    }

    #[test]
    fn stationary_and_paused_never_invent_gait_or_drift() {
        let mut t = MotionTrack::new(ob(4, 10, [7, 2]));
        assert!(t.observe(ob(4, 11, [7, 2])));
        for p in [-0.5, 0., 0.4, 1., 3., f32::NAN] {
            let f = t.frame(p, false);
            assert_eq!(f.feet, [7.5, 2.5]);
            assert_eq!((f.moving, f.phase), (false, 0));
        }
        t.observe(ob(4, 12, [6, 2]));
        assert!(t.frame(0.5, false).moving);
        let paused = t.frame(0.5, true);
        assert_eq!(paused.feet, [6.5, 2.5]);
        assert_eq!((paused.moving, paused.phase), (false, 0));
        assert_eq!(
            t.frame(0., false),
            paused,
            "resume cannot rewind the consumed segment"
        );
    }

    #[test]
    fn segment_uses_easing_and_presentation_phase_is_monotone() {
        let mut t = MotionTrack::new(ob(4, 1, [7, 2]));
        assert!(t.observe(ob(4, 2, [6, 3])));
        let f = t.frame(0.25, false);
        assert_eq!(f.feet, [7.34375, 2.65625]);
        assert!(f.facing_left && f.moving && f.phase == 1);
        assert!(t.observe(ob(4, 2, [6, 3])));
        assert_eq!(t.frame(0.1, false), f);
        assert_eq!(t.frame(f32::NAN, false), f);
        assert_eq!(t.frame(1., false).feet, [6.5, 3.5]);
        assert!(!t.frame(1., false).moving);
    }

    #[test]
    fn tick_skips_and_teleports_snap_but_wrong_identity_cannot_replace() {
        let mut t = MotionTrack::new(ob(4, 1, [7, 2]));
        assert!(!t.observe(ob(5, 2, [8, 2])));
        assert!(t.observe(ob(4, 4, [8, 2])));
        assert_eq!(t.frame(0., false).feet, [8.5, 2.5]);
        assert!(!t.frame(0., false).moving);
        assert!(t.observe(MotionObservation {
            discontinuity: true,
            ..ob(4, 5, [9, 2])
        }));
        assert_eq!(t.frame(0., false).feet, [9.5, 2.5]);
        assert!(t.observe(ob(4, 6, [14, 4])));
        assert_eq!(t.frame(0., false).feet, [14.5, 4.5]);
        assert!(!t.observe(ob(4, 5, [9, 2])));
        assert!(t.observe(MotionObservation {
            epoch: 8,
            ..ob(4, 0, [0, 1])
        }));
        assert_eq!(t.frame(0., false).feet, [0.5, 1.5]);
        assert!(!t.observe(ob(4, 90, [7, 2])));
    }

    #[test]
    fn roster_cap_and_folded_camera_do_not_change_motion_state() {
        let mut roster = MotionRoster::default();
        for id in 0..MAX_TRACKS as u64 {
            assert!(roster.observe(ob(id, 10, [7, 2])));
        }
        assert!(!roster.observe(ob(MAX_TRACKS as u64, 10, [7, 2])));
        assert_eq!(roster.frames(0.5, false).count(), MAX_TRACKS);
        roster.retain(|id| id == 7);
        assert!(roster.observe(ob(7, 11, [8, 2])));
        let f = roster.frame(7, 0.5, false).unwrap();
        let wide = [320, 240];
        let folded = [189, 320];
        assert!(f.may_draw(Camera::fit(16, wide), wide, 1.5));
        assert!(f.may_draw(Camera::fit(16, folded), folded, 1.5));
        assert!(!f.may_draw(Camera::fit(16, folded), [0, 320], 1.5));
        let mut zoom = Camera::fit(16, folded);
        zoom.zoom_at(16, folded, [0.25, 318.], 5.);
        assert!(!f.may_draw(zoom, folded, 1.5));
        assert_eq!(roster.frame(7, 0.5, false), Some(f));
    }
}
