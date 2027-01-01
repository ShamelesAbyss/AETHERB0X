// SPDX-License-Identifier: Apache-2.0
//! Campaign projection. Contact is recorded by town pair. A weapon reaction
//! is a group cue, not a claim about who dealt damage to a particular person.
use super::{
    figures::Stage,
    settlement::{colors, heraldry, Gear, Window},
};
use crate::{
    civilizations::{CampaignPhase, Culture, EventKind, Relation},
    industry::WorkshopTier,
    studio::StudioFrame as F,
    studio_view::{Drawing, StudioOverlay},
    World,
};
use eidolith::lumen_aion::LumenQuadInstance as Quad;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Pose {
    rank: usize,
    wave: f32,
    beat: f32,
    thrust: f32,
    parry: f32,
    bearing: [i8; 2],
    axe: bool,
    school: Option<Culture>,
    tier: WorkshopTier,
    return_home: bool,
}

pub(super) fn marshal(
    state: &World,
    window: Window,
    progress: f32,
    gear: &mut BTreeMap<u64, Gear>,
) {
    let civ = state.civilizations();
    if civ.campaigns().is_empty() {
        return;
    }
    let tick = state.tick();
    let p = if progress.is_finite() {
        progress.clamp(0., 1.)
    } else {
        1.
    };
    let strikes: BTreeSet<_> = civ
        .events()
        .rev()
        .take_while(|e| e.tick == tick)
        .filter(|e| e.kind == EventKind::Strike && e.value > 0 && e.other != 0)
        .map(|e| (e.town, e.other))
        .collect();
    let parties: BTreeSet<_> = strikes.iter().flat_map(|&(a, b)| [a, b]).collect();
    let mut targets = BTreeSet::new();
    if !strikes.is_empty() {
        for w in civ.workers().iter().filter(|w| {
            w.hp > 0
                && window.sees(w.x, w.y)
                && parties.contains(&w.town)
                && !civ.worker_in_transit(w.id)
        }) {
            targets.insert((w.town, w.x, w.y));
        }
    }
    for army in civ.campaigns() {
        let Some(home) = civ
            .towns()
            .get(army.origin.saturating_sub(1) as usize)
            .filter(|h| h.id == army.origin)
        else {
            continue;
        };
        let realm = state.capital_of(home.id);
        let tier = state.industry().tier(home.id);
        let colors = if civ.dominion_law().is_some() {
            let lord = state.protector_of(home.id).unwrap_or(home.id);
            super::settlement::livery(state, state.capital_of(lord))
        } else if state.realm_size(home.id) > 1 {
            heraldry(realm)
        } else {
            colors(home.culture)
        };
        let returning = army.phase == CampaignPhase::Return;
        let contact = !returning
            && army.first_contact.is_some_and(|t| t <= tick)
            && civ.relation(army.origin, army.target) == Some(Relation::War);
        let attack = contact && strikes.contains(&(army.origin, army.target));
        let defend = contact && strikes.contains(&(army.target, army.origin));
        let goal = if returning {
            (home.x, home.y)
        } else {
            army.objective
        };
        for (rank, &id) in army.roster.iter().enumerate() {
            let Some((target, commander)) = civ.campaign_role(id) else {
                continue;
            };
            if target != army.target {
                continue;
            }
            let Ok(index) = civ.workers().binary_search_by_key(&id, |w| w.id) else {
                continue;
            };
            let w = civ.workers()[index];
            if w.hp == 0
                || w.town != army.origin
                || !window.sees(w.x, w.y)
                || civ.worker_in_transit(id)
            {
                continue;
            }
            let mut bearing = [
                (i32::from(goal.0) - i32::from(w.x)).signum() as i8,
                (i32::from(goal.1) - i32::from(w.y)).signum() as i8,
            ];
            // The same five cardinal tiles as the simulation's contact test.
            // March, hold and first_contact alone never cause an impact.
            let mut adjacent = false;
            if attack || defend {
                for [dx, dy] in [[1i8, 0i8], [-1, 0], [0, 1], [0, -1], [0, 0]] {
                    let (Some(x), Some(y)) = (
                        w.x.checked_add_signed(i16::from(dx)),
                        w.y.checked_add_signed(i16::from(dy)),
                    ) else {
                        continue;
                    };
                    if targets.contains(&(army.target, x, y)) {
                        bearing = [dx, dy];
                        adjacent = true;
                        break;
                    }
                }
            }
            let wave = (((tick % 6) as f32 + p) * TAU / 6. + (home.id % 6) as f32).sin();
            let beat = (((tick % 4) as f32 + p) * TAU / 4. + rank as f32 * 0.6).sin();
            // The first sampled frame shows contact even on a slow host.
            // Settle back to guard so pausing never repeats the impact.
            let segment = ((p + 0.27 - rank.min(5) as f32 * 0.011) / 1.18).clamp(0., 1.);
            let pulse = if adjacent && segment > 0. && segment < 1. {
                (PI * segment).sin()
            } else {
                0.
            };
            let pose = Pose {
                rank,
                wave,
                beat,
                thrust: if attack { pulse } else { 0. },
                parry: if defend { pulse } else { 0. },
                bearing,
                axe: realm % 2 == 0,
                school: Some(home.culture),
                tier,
                return_home: returning,
            };
            gear.insert(
                (3u64 << 60) | u64::from(id),
                Gear::Infantry {
                    commander,
                    colors,
                    pose,
                },
            );
        }
    }
}

impl Pose {
    // The roster fixes positions in the file. Incoming ranks no longer stack
    // just because their worker IDs have the same remainder.
    pub(crate) fn position(self, actor: &mut StudioOverlay) {
        let original = super::settlement::lane(actor.stable_id as u32);
        let (dx, dy) = [
            (0., 0.38),
            (-0.33, -0.04),
            (0.33, -0.03),
            (-0.36, 0.39),
            (0.36, 0.39),
            (0., -0.35),
            (-0.35, -0.33),
            (0.35, -0.33),
        ][self.rank % 8];
        actor.feet[0] += dx - original.0;
        actor.feet[1] += dy - original.1;
        if !actor.moving || self.thrust > 0.2 {
            actor.facing_left = match self.bearing[0] {
                -1 => true,
                1 => false,
                _ => dx > 0.,
            };
        }
        if !actor.moving
            && self.bearing[1] < 0
            && self.thrust > 0.
            && super::figures::body(actor.frame)
        {
            actor.frame = super::figures::facing_away(actor.frame);
        }
        let reach = (self.thrust - self.parry * 0.6) * 0.075;
        actor.feet[0] += f32::from(self.bearing[0]) * reach;
        actor.feet[1] += f32::from(self.bearing[1]) * reach;
    }

    pub(super) fn banner(self, actor: StudioOverlay, colors: [f32; 3]) -> StudioOverlay {
        let [r, g, b] = colors;
        let dir = if actor.facing_left { -1. } else { 1. };
        let size = actor.size_tiles;
        let flutter = if self.return_home { 0.57 } else { 1. };
        let scale = 1.12 + 0.055 * self.wave * flutter;
        StudioOverlay {
            frame: F::Standard,
            motion: None,
            feet: [
                actor.feet[0] + dir * size * (0.325 * scale - 0.22),
                actor.feet[1] - size * (0.62 + 0.034 * self.beat),
            ],
            size_tiles: (size * scale).min(4.95),
            tint: [r, g, b, 1.],
            ..actor
        }
    }
}

struct Brush<'a, 'b> {
    stage: &'a Stage<'b>,
    actor: StudioOverlay,
}
impl Brush<'_, '_> {
    fn cut(
        &self,
        key: F,
        [l, t, r, b]: [f32; 4],
        [x, y, u, v]: [f32; 4],
        color: [f32; 4],
    ) -> Option<Quad> {
        let a = self.actor;
        let px = a.size_tiles * self.stage.pitch / 32.;
        let cx = self.stage.origin[0] + a.feet[0] * self.stage.pitch;
        let cy = self.stage.origin[1] + a.feet[1] * self.stage.pitch;
        let [left, top, right, bottom] = self.stage.atlas.uv(key);
        let du = (right - left) / 32.;
        let dv = (bottom - top) / 32.;
        let mut uv = [left + l * du, top + t * dv, left + r * du, top + b * dv];
        let (start, end) = if a.facing_left {
            uv.swap(0, 2);
            (16. - u, 16. - x)
        } else {
            (x - 16., u - 16.)
        };
        Drawing {
            bounds: [
                cx + start * px,
                cy + (y - 27.) * px,
                cx + end * px,
                cy + (v - 27.) * px,
            ],
            uv,
            color,
        }
        .clipped(self.stage.pane)
    }
}

/// Reserve one shield per real soldier and one standard per commander first.
/// The 320-slot reserve is shared with the existing equipment pass.
pub(crate) struct Reserve {
    soldiers: usize,
    commanders: usize,
}
impl Reserve {
    pub(crate) fn new(soldiers: usize, commanders: usize) -> Self {
        Self {
            soldiers,
            commanders,
        }
    }

    pub(crate) fn draw(
        &mut self,
        stage: &Stage<'_>,
        actor: StudioOverlay,
        gear: Gear,
        free: &mut usize,
        ground: &mut Vec<Quad>,
        standards: &mut Vec<Quad>,
    ) {
        let Gear::Infantry {
            commander,
            colors: [r, g, b],
            pose,
        } = gear
        else {
            return;
        };
        self.soldiers = self.soldiers.saturating_sub(1);
        let brush = Brush { stage, actor };
        let [weapon, standard] = gear.layers(actor);
        let Some(weapon) = weapon else {
            return;
        };
        let coat = [0.12 + 0.88 * r, 0.12 + 0.88 * g, 0.12 + 0.88 * b, 1.];
        if let Some(flag) = standard {
            self.commanders = self.commanders.saturating_sub(1);
            let banner = Brush { stage, actor: flag };
            if *free > 0 {
                if let Some(q) = banner.cut(
                    flag.frame,
                    [0., 0., 32., 32.],
                    [0., 0., 32., 32.],
                    flag.tint,
                ) {
                    standards.push(q);
                    *free -= 1;
                    if *free > self.commanders + self.soldiers + 1 {
                        let crop = if pose.axe {
                            [8., 0., 16., 9.]
                        } else {
                            [0., 0., 8., 9.]
                        };
                        if let Some(q) = banner.cut(F::Pike, crop, [10., 5., 21., 17.], [1.; 4]) {
                            standards.push(q);
                            *free -= 1;
                        }
                    }
                }
            }
        }
        if *free <= self.commanders {
            return;
        }
        let shield_y = 9.5 + pose.beat * 0.6 + pose.thrust * 1.3 - pose.parry * 2.1;
        let guard = pose.parry * 2.4;
        // Weapon shape is a cultural motif. The colors on the shield
        // and standard always follow the actual sovereign, even after war.
        let (broad, shield_cut, span, height, haft) = match pose.school {
            Some(Culture::Stonekin) => (true, 21., 18., 17., 24.),
            Some(Culture::Mycelial) => (true, 23., 16., 14., 28.),
            Some(Culture::Rivetkin) => (false, 22., 12., 13., 21.),
            Some(Culture::Emberborn) => (false, 24., 15., 15., 22.),
            Some(Culture::Verdant) => (false, 26., 13., 18., 31.),
            _ => (false, 26., 16., 17., 28.),
        };
        let metal = match pose.tier {
            WorkshopTier::None => [0.94, 0.90, 0.84, 1.],
            WorkshopTier::Fieldcraft => [1., 0.78, 0.51, 1.],
            WorkshopTier::Stonewright => [0.79, 0.95, 1., 1.],
            WorkshopTier::Kilnworks => [1., 0.97, 0.72, 1.],
        };
        let shoulder = 8. + guard;
        if let Some(q) = brush.cut(
            weapon.frame,
            [0., 9., 16., shield_cut],
            [
                shoulder - span / 2.,
                shield_y,
                shoulder + span / 2.,
                shield_y + height,
            ],
            coat,
        ) {
            ground.push(q);
            *free -= 1;
        }
        let reserved = self.commanders + self.soldiers;
        if *free <= reserved {
            return;
        }
        let reach = pose.thrust;
        let angle = if pose.bearing[1] != 0 && pose.bearing[0] == 0 {
            pose.bearing[1]
        } else {
            0
        };
        let u = if broad { 16. } else { 24. };
        let width = if broad { 14. } else { 11. };
        let (crop, bounds, tip) = if reach > 0.16 && angle == 0 {
            let extension = if pose.bearing == [0, 0] { 4. } else { 10. } * reach;
            let y = 17. - 4. * reach;
            let edge = 13. + extension + haft;
            let v = if broad { 0. } else { 16. };
            let h = if broad { 10. } else { 6. };
            (
                [v, 26., v + 16., 32.],
                [13. + extension, y - h / 2. + 3., edge, y + h / 2. + 3.],
                [edge - 2., y + if broad { 0. } else { 3. }],
            )
        } else if reach > 0.16 && angle == 1 {
            let end = 31. + 10. * reach;
            (
                [u, 26., u + 8., 0.],
                [20., 12. + 3. * reach, 20. + width, end],
                [20. + width * 0.64, end - 1.],
            )
        } else {
            let carry = if pose.return_home { 3. } else { 0. };
            let y = pose.beat - 9. * reach + carry;
            let x = 20. + pose.beat * 0.7;
            let top = 26. + y - haft;
            (
                [u, 0., u + 8., 26.],
                [x, top, x + width, 26. + y],
                [x + width * 0.64, top + 1.],
            )
        };
        if let Some(q) = brush.cut(weapon.frame, crop, bounds, metal) {
            ground.push(q);
            *free -= 1;
        }
        if *free <= reserved {
            return;
        }
        let strength = reach.max(pose.parry);
        if strength > 0.38 {
            let [x, y] = if reach >= pose.parry {
                tip
            } else {
                [7. + guard, shield_y + 3.]
            };
            let s = 2.5 + strength * 4.;
            if let Some(q) = brush.cut(
                F::Pike,
                [0., 0., 8., 9.],
                [x - s, y - s, x + s, y + s],
                [1., 1., 0.94, strength],
            ) {
                standards.push(q);
                *free -= 1;
            }
        }
        if commander && *free > reserved {
            let insignia = if pose.axe {
                [8., 0., 16., 9.]
            } else {
                [0., 0., 8., 9.]
            };
            if let Some(q) = brush.cut(
                F::Pike,
                insignia,
                [4. + guard, shield_y + 3., 12. + guard, shield_y + 12.],
                [1.; 4],
            ) {
                ground.push(q);
                *free -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::{Command, Journal},
        studio::StudioAtlas,
        view::Camera,
        Preset,
    };
    #[test]
    fn contact_requires_a_recorded_strike_and_pausing_settles_the_formation() {
        let mut world = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            j.commit(&mut world, Command::Found { culture, x, y })
                .unwrap();
        }
        let pane = [960; 2];
        let window = Window::new(Camera::fit(64, pane), pane);
        let mut march = false;
        let mut impact = false;
        let mut home = false;
        for _ in 0..220 {
            j.advance(&mut world).unwrap();
            let civ = world.civilizations();
            if civ.campaigns().is_empty() {
                continue;
            }
            let mut mid = BTreeMap::new();
            marshal(&world, window, 0.5, &mut mid);
            let mut paused = BTreeMap::new();
            marshal(&world, window, 1., &mut paused);
            for (key, g) in mid {
                let Gear::Infantry {
                    commander, pose, ..
                } = g
                else {
                    panic!("unexpected gear")
                };
                let id = key as u32;
                let army = civ
                    .campaigns()
                    .iter()
                    .find(|a| a.roster.contains(&id))
                    .unwrap();
                assert_eq!(commander, army.roster.first() == Some(&id));
                assert_eq!(army.roster[pose.rank], id);
                let home_town = &civ.towns()[(army.origin - 1) as usize];
                assert_eq!(pose.school, Some(home_town.culture));
                assert_eq!(pose.tier, world.industry().tier(army.origin));
                let strike = |a, b| {
                    civ.events().any(|e| {
                        e.tick == world.tick()
                            && e.town == a
                            && e.other == b
                            && e.kind == EventKind::Strike
                            && e.value > 0
                    })
                };
                if pose.thrust > 0. {
                    assert!(strike(army.origin, army.target));
                    assert!(army.first_contact.is_some());
                    assert_ne!(army.phase, CampaignPhase::Return);
                    impact = true;
                }
                if pose.parry > 0. {
                    assert!(strike(army.target, army.origin));
                }
                if army.first_contact.is_none() || army.phase == CampaignPhase::Return {
                    assert_eq!((pose.thrust, pose.parry), (0., 0.));
                    march |= army.phase == CampaignPhase::March;
                    home |= army.phase == CampaignPhase::Return;
                }
                let Gear::Infantry { pose: idle, .. } = paused[&key] else {
                    panic!("missing rank")
                };
                assert_eq!((idle.thrust, idle.parry), (0., 0.));
            }
            if march && impact && home {
                break;
            }
        }
        assert!(march && impact && home);
    }

    #[test]
    fn crowded_packets_reserve_the_last_commander_and_clip_every_weapon() {
        let atlas = StudioAtlas::bake(9181).unwrap();
        let stage = Stage {
            atlas: &atlas,
            pane: [240, 200],
            pitch: 80.,
            origin: [0., 0.],
        };
        let center = StudioOverlay {
            frame: F::LeafCitizen,
            motion: None,
            moving: false,
            phase: 0,
            feet: [1.3, 2.1],
            size_tiles: 0.8,
            facing_left: true,
            tint: [1.; 4],
            stable_id: 3u64 << 60 | 1,
        };
        for count in [0, 1, 2, 320] {
            let mut reserve = Reserve::new(400, 1);
            let mut free = count;
            let mut ground = Vec::new();
            let mut standards = Vec::new();
            for i in 0..400 {
                let gear = Gear::Infantry {
                    commander: i == 399,
                    colors: [1., 0.5, 0.25],
                    pose: Pose {
                        thrust: 0.9,
                        ..Pose::default()
                    },
                };
                reserve.draw(&stage, center, gear, &mut free, &mut ground, &mut standards);
            }
            assert_eq!(count, free + ground.len() + standards.len());
            assert_eq!(standards.len(), usize::from(count > 0));
        }
        for feet in [[0.01, 0.05], [2.9, 2.38]] {
            for facing_left in [false, true] {
                let mut reserve = Reserve::new(1, 1);
                let mut free = 12;
                let mut ground = Vec::new();
                let mut standards = Vec::new();
                reserve.draw(
                    &stage,
                    StudioOverlay {
                        feet,
                        facing_left,
                        ..center
                    },
                    Gear::Infantry {
                        commander: true,
                        colors: [1.; 3],
                        pose: Pose {
                            thrust: 1.,
                            ..Pose::default()
                        },
                    },
                    &mut free,
                    &mut ground,
                    &mut standards,
                );
                for q in ground.iter().chain(&standards) {
                    assert!(
                        0. <= q.x0
                            && q.x0 < q.x1
                            && q.x1 <= 240.
                            && 0. <= q.y0
                            && q.y0 < q.y1
                            && q.y1 <= 200.
                    );
                    assert!([q.u0, q.u1, q.v0, q.v1]
                        .iter()
                        .all(|&v| (0.0..=1.0).contains(&v)));
                }
            }
        }
    }
}
