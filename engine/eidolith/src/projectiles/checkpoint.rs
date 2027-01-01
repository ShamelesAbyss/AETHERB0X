//! Transfer live slot state and the allocator order at the end of a step.
//! The spatial hashes and scratch buffers are rebuilt before their next use.
//! Dead slot data is overwritten in full by spawn, except for its generation.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectileSlotState {
    pub index: u32,
    pub spec: ProjectileSpec,
    pub stuck: bool,
    pub hit_ring: [u32; 8],
    /// This cursor wraps at 256. The solver masks it to three bits on use.
    pub hit_ring_pos: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectilePoolState {
    pub generations: Vec<u32>,
    pub free_list: Vec<u32>,
    pub live: Vec<ProjectileSlotState>,
    pub events: Vec<ProjectileEvent>,
    pub terrain_reactions: Vec<TerrainReactionRequest>,
}

impl ProjectileWorld2D {
    pub fn checkpoint(&self) -> ProjectilePoolState {
        let mut live = Vec::with_capacity(self.active_count);
        for i in 0..self.capacity {
            if self.alive[i] {
                live.push(ProjectileSlotState {
                    index: i as u32,
                    spec: ProjectileSpec {
                        kind: self.kind[i],
                        element: self.element[i],
                        owner_id: self.owner_id[i],
                        faction: self.faction[i],
                        x: self.x[i],
                        y: self.y[i],
                        vx: self.vx[i],
                        vy: self.vy[i],
                        ax: self.ax[i],
                        ay: self.ay[i],
                        radius: self.radius[i],
                        damage: self.damage[i],
                        poise_damage: self.poise_damage[i],
                        knockback: self.knockback[i],
                        life_ticks: self.life_ticks[i],
                        pierce_remaining: self.pierce_remaining[i],
                        bounces_remaining: self.bounces_remaining[i],
                        ricochet_damp: self.ricochet_damp[i],
                        homing_range: self.homing_range[i],
                        homing_turn_rate: self.homing_turn_rate[i],
                        aoe_radius: self.aoe_radius[i],
                        status_apply: self.status_apply[i],
                        flags: self.flags[i],
                    },
                    stuck: self.stuck[i],
                    hit_ring: self.hit_ring[i],
                    hit_ring_pos: self.hit_ring_pos[i],
                });
            }
        }
        ProjectilePoolState {
            generations: self.generations.clone(),
            free_list: self.free_list.clone(),
            live,
            events: self.events.clone(),
            terrain_reactions: self.terrain_reactions.clone(),
        }
    }

    /// Build a detached pool. Reject holes, repeated slots, stale live handles
    /// and any values that normal spawn would silently change.
    pub fn from_checkpoint(state: ProjectilePoolState) -> Option<Self> {
        let ProjectilePoolState {
            generations,
            free_list,
            live,
            events,
            terrain_reactions,
        } = state;
        let cap = generations.len();
        if !(16..=Self::MAX_CAPACITY).contains(&cap)
            || live.len().checked_add(free_list.len())? != cap
            || live.windows(2).any(|pair| pair[0].index >= pair[1].index)
        {
            return None;
        }
        let mut claimed = vec![false; cap];
        for i in free_list
            .iter()
            .copied()
            .chain(live.iter().map(|slot| slot.index))
        {
            if std::mem::replace(claimed.get_mut(i as usize)?, true) {
                return None;
            }
        }

        let mut pool = Self::new(cap);
        pool.free_list = live.iter().rev().map(|s| s.index).collect();
        for slot in live {
            let i = slot.index as usize;
            let s = slot.spec;
            if generations[i] == 0
                || s.life_ticks == 0
                || !(0.04..=2.0).contains(&s.radius)
                || !(0.1..=1.0).contains(&s.ricochet_damp)
                || ![s.x, s.y, s.vx, s.vy, s.ax, s.ay, s.knockback]
                    .iter()
                    .all(|x| x.is_finite())
                || ![
                    s.damage,
                    s.poise_damage,
                    s.homing_range,
                    s.homing_turn_rate,
                    s.aoe_radius,
                ]
                .iter()
                .all(|x| x.is_finite() && *x >= 0.0)
                || s.status_apply
                    .is_some_and(|(_, _, value)| !value.is_finite())
            {
                return None;
            }
            pool.spawn(s)?;
            pool.stuck[i] = slot.stuck;
            pool.hit_ring[i] = slot.hit_ring;
            pool.hit_ring_pos[i] = slot.hit_ring_pos;
        }
        pool.generations = generations;
        pool.free_list = free_list;
        pool.events = events;
        pool.terrain_reactions = terrain_reactions;
        Some(pool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Air;
    impl TerrainQuery2D for Air {
        fn surface(&self, _: i32, _: i32) -> TileSurface2D {
            TileSurface2D::Empty
        }
    }

    #[test]
    fn checkpoint_preserves_piercing_hit_exclusion_and_exact_handle_reuse() {
        let mut pool = ProjectileWorld2D::new(16);
        let mut arrow = ProjectileSpec::arrow(9, 1, 1.0, 2.0, 10.0, 0.0);
        arrow.pierce_remaining = 3;
        arrow.flags = 0;
        arrow.life_ticks = 6;
        let a = pool.spawn(arrow).unwrap();
        let b = pool.spawn(arrow).unwrap();
        let c = pool.spawn(arrow).unwrap();
        assert!(pool.kill(a) && pool.kill(c));
        let targets = [ProjectileTarget2D {
            id: 8,
            faction: 2,
            x: 1.7,
            y: 2.0,
            half_w: 0.3,
            half_h: 0.4,
            shield_active: false,
            parry_active: false,
            shield_dir_x: 0.0,
            shield_dir_y: 0.0,
            shield_half_arc_cos: 0.0,
            melee_deflect_active: false,
            alive: true,
        }];
        pool.step(0.05, &Air, &targets);
        assert!(matches!(
            pool.events.as_slice(),
            [ProjectileEvent::HitTarget { target_id: 8, .. }]
        ));
        let mut resumed = ProjectileWorld2D::from_checkpoint(pool.checkpoint()).unwrap();
        assert_eq!(pool.checkpoint(), resumed.checkpoint());
        assert!(resumed.snapshot(b).is_some());
        assert!(!resumed.kill(a));
        for _ in 0..6 {
            pool.step(0.05, &Air, &targets);
            resumed.step(0.05, &Air, &targets);
            assert_eq!(pool.checkpoint(), resumed.checkpoint());
            assert!(!resumed
                .events
                .iter()
                .any(|e| matches!(e, ProjectileEvent::HitTarget { .. })));
        }
        for _ in 0..16 {
            assert_eq!(pool.spawn(arrow), resumed.spawn(arrow));
        }
        assert_eq!(pool.checkpoint(), resumed.checkpoint());
        assert!(!resumed.kill(b));
    }

    #[test]
    fn checkpoint_rejects_bad_slots_without_touching_the_live_pool() {
        let mut pool = ProjectileWorld2D::new(16);
        pool.spawn(ProjectileSpec::arrow(9, 1, 1.0, 2.0, 10.0, 0.0))
            .unwrap();
        let clean = pool.checkpoint();
        for fault in 0..5 {
            let mut bad = clean.clone();
            match fault {
                0 => bad.free_list[0] = 0,
                1 => bad.generations[0] = 0,
                2 => bad.live[0].spec.life_ticks = 0,
                3 => bad.live[0].spec.x = f32::NAN,
                _ => bad.live[0].index = 16,
            }
            assert!(ProjectileWorld2D::from_checkpoint(bad).is_none());
            assert_eq!(pool.checkpoint(), clean);
        }
    }
}
