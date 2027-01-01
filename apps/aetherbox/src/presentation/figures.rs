// SPDX-License-Identifier: Apache-2.0
//! Frontier clothing and articulated boots. All layers reference a single
//! resident. Brushes and the renderer share the same packed 8 × 16 cutouts.
use crate::{
    civilizations::{CivicRole, Culture, Job, Worker},
    industry::WorkshopTier,
    lineage::Lineage,
    studio::{StudioAtlas, StudioFrame as F},
    studio_view::{Drawing, StudioOverlay},
    World,
};
use eidolith::lumen_aion::LumenQuadInstance;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub(super) enum Piece {
    Axe,
    Pick,
    Hammer,
    Sickle,
    Basket,
    Dawn,
    Slate,
    Leaf,
    Ember,
    Lantern,
    Hide,
    Leather,
    Scale,
    Plate,
    Hood,
    Cap,
    Helm,
    Sallet,
    Wrap,
    Satchel,
    Rivet,
}
impl Piece {
    pub(super) const ALL: [Self; 21] = [
        Self::Axe,
        Self::Pick,
        Self::Hammer,
        Self::Sickle,
        Self::Basket,
        Self::Dawn,
        Self::Slate,
        Self::Leaf,
        Self::Ember,
        Self::Lantern,
        Self::Hide,
        Self::Leather,
        Self::Scale,
        Self::Plate,
        Self::Hood,
        Self::Cap,
        Self::Helm,
        Self::Sallet,
        Self::Wrap,
        Self::Satchel,
        Self::Rivet,
    ];

    fn garment(self) -> (F, [f32; 4]) {
        let (frame, mut rect) = self.region();
        if matches!(
            self,
            Self::Hood | Self::Cap | Self::Helm | Self::Sallet | Self::Wrap
        ) {
            rect[1] += 7.;
        }
        (frame, rect)
    }

    fn crest(self) -> (F, [f32; 4]) {
        let slot = match self {
            Self::Dawn => Self::Hood,
            Self::Slate => Self::Cap,
            Self::Leaf => Self::Helm,
            Self::Ember => Self::Sallet,
            Self::Lantern => Self::Wrap,
            Self::Rivet => return (F::RivetCitizen, [0., 16., 8., 23.]),
            _ => unreachable!("culture insignia"),
        };
        let (frame, mut rect) = slot.region();
        rect[3] = rect[1] + 7.;
        (frame, rect)
    }

    fn region(self) -> (F, [f32; 4]) {
        if self == Self::Rivet {
            return (F::RivetCitizen, [0., 0., 8., 16.]);
        }
        let n = self as usize;
        let y = (16 * (n % 2)) as f32;
        (
            F::ALL[F::DawnCitizen as usize + n / 2],
            [0., y, 8., y + 16.],
        )
    }
}

pub(crate) fn body(frame: F) -> bool {
    (F::DawnCitizen as usize..=F::LanternStride as usize).contains(&(frame as usize))
        || matches!(frame, F::RivetCitizen | F::RivetStride)
}

fn body_index(frame: F) -> usize {
    if matches!(frame, F::RivetCitizen | F::RivetStride) {
        10 + frame as usize - F::RivetCitizen as usize
    } else {
        frame as usize - F::DawnCitizen as usize
    }
}

pub(super) fn facing_away(frame: F) -> F {
    if body_index(frame) % 2 == 1 {
        frame
    } else {
        F::ALL[frame as usize + 1]
    }
}

pub(super) fn frame(lineage: Option<Lineage>, back: bool) -> F {
    let start = match lineage {
        Some(Lineage::Human) => F::DawnCitizen,
        Some(Lineage::Dwarf) => F::SlateCitizen,
        Some(Lineage::Elf) => F::LeafCitizen,
        Some(Lineage::Orc) => F::EmberCitizen,
        Some(Lineage::Mycelial) | None => F::LanternCitizen,
        Some(Lineage::Goblin) => F::RivetCitizen,
    };
    F::ALL[start as usize + usize::from(back)]
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    badge: Piece,
    tool: Option<Piece>,
    armor: Option<(Piece, Piece)>,
    hurt: bool,
    leader: bool,
    commander: bool,
    style: usize,
    complexion: usize,
}

fn implement(role: Option<CivicRole>, job: Job) -> Option<Piece> {
    match role {
        Some(CivicRole::Build) => Some(Piece::Hammer),
        Some(CivicRole::Tend) => Some(Piece::Sickle),
        Some(CivicRole::Deliver | CivicRole::Rest) => None,
        _ => match job {
            Job::Forage => Some(Piece::Basket),
            Job::Fell => Some(Piece::Axe),
            Job::Quarry => Some(Piece::Pick),
            Job::Patrol | Job::Rest => None,
        },
    }
}

// A visual convention for the town's paid workshop tier. Campaign assignment
// still exclusively controls spears, shields and command standards.
fn kit(tier: WorkshopTier) -> (Piece, Piece) {
    match tier {
        WorkshopTier::None => (Piece::Hide, Piece::Hood),
        WorkshopTier::Fieldcraft => (Piece::Leather, Piece::Cap),
        WorkshopTier::Stonewright => (Piece::Scale, Piece::Helm),
        WorkshopTier::Kilnworks => (Piece::Plate, Piece::Sallet),
    }
}

impl Look {
    pub(crate) fn distinguished(self) -> bool {
        self.leader || self.commander || self.armor.is_some()
    }

    pub(super) fn new(state: &World, w: &Worker, culture: Culture, marching: bool) -> Self {
        let civ = state.civilizations();
        let task = civ.task(w.id);
        let armored = marching || w.job == Job::Patrol;
        let tool = if armored || civ.build_load(w.id).is_some() {
            None
        } else {
            implement(task.map(|t| t.role), task.map_or(w.job, |t| t.job))
        };
        let badge = match culture {
            Culture::Dawnfolk => Piece::Dawn,
            Culture::Stonekin => Piece::Slate,
            Culture::Verdant => Piece::Leaf,
            Culture::Emberborn => Piece::Ember,
            Culture::Mycelial => Piece::Lantern,
            Culture::Rivetkin => Piece::Rivet,
        };
        Self {
            badge,
            tool,
            armor: armored.then(|| kit(state.industry().tier(w.town))),
            hurt: w.hp < 100,
            leader: civ.leader(w.town).is_some_and(|l| l.worker_id == w.id),
            commander: marching && civ.campaign_role(w.id).is_some_and(|(_, command)| command),
            style: (w.id as usize ^ state.seed() as usize) & 3,
            complexion: ((w.id.wrapping_mul(0x9e37_79b9) >> 29) as usize) % 5,
        }
    }
}

pub(crate) struct Stage<'a> {
    pub atlas: &'a StudioAtlas,
    pub pane: [u16; 2],
    pub pitch: f32,
    pub origin: [f32; 2],
}
impl Stage<'_> {
    // At most eight pieces including the original body. Source and destination
    // are both in logical pixels, measured from the body's upper left.
    pub(crate) fn draw(&self, actor: StudioOverlay, look: Look, out: &mut Vec<LumenQuadInstance>) {
        let px = actor.size_tiles * self.pitch / 32.;
        let x = self.origin[0] + self.pitch * actor.feet[0];
        let y = self.origin[1] + self.pitch * actor.feet[1];
        let mut layer = |frame: F,
                         [l, t, r, b]: [f32; 4],
                         [left, top, right, bottom]: [f32; 4],
                         color: [f32; 4]| {
            let [u, v, s, d] = self.atlas.uv(frame);
            let du = (s - u) / 32.;
            let dv = (d - v) / 32.;
            let mut uv = [u + l * du, v + t * dv, u + r * du, v + b * dv];
            let (a, z) = if actor.facing_left {
                uv.swap(0, 2);
                (20. - right, 20. - left)
            } else {
                (left - 20., right - 20.)
            };
            if let Some(q) = (Drawing {
                bounds: [
                    x + a * px,
                    y + (top - 27.) * px,
                    x + z * px,
                    y + (bottom - 27.) * px,
                ],
                uv,
                color,
            })
            .clipped(self.pane)
            {
                out.push(q)
            }
        };
        let index = body_index(actor.frame);
        let body = index / 2;
        let width = [5., 8., 4., 8., 5., 5.][body];
        let shoulder = [14., 16., 13., 13., 15., 17.][body];
        let gait = if actor.moving {
            let p = f32::from(actor.phase) / 255.;
            (p * std::f32::consts::TAU).sin()
        } else {
            0.
        };
        let lift = gait.abs();
        if actor.moving {
            // The split is below the cloak hem. Keep a planted sole on one
            // side while the opposite foot clears the ground and steps ahead.
            for (lo, hi, side) in [(8., 20., -1.), (20., 32., 1.)] {
                let step = gait * side;
                let dx = step * 1.8;
                layer(
                    actor.frame,
                    [lo, 23., hi, 27.],
                    [lo + dx, 22., hi + dx, 27. - step.max(0.) * 1.8],
                    actor.tint,
                );
            }
        }
        // A common brow line allows the four hairstyles to be recut for any
        // skull. Garments, complexion and ancestry are selected independently.
        let brow = if body == 1 || body == 5 { 10. } else { 6. };
        let shade = [
            [1., 1., 1., 1.],
            [0.87, 0.70, 0.68, 1.],
            [0.72, 0.62, 0.67, 1.],
            [0.99, 0.86, 0.93, 1.],
            [0.93, 0.91, 0.85, 1.],
        ][look.complexion];
        let hem = if actor.moving { 23. } else { 27. };
        let crown = if look.armor.is_some() || body == 5 {
            0.
        } else {
            brow
        };
        layer(
            actor.frame,
            [8., crown, 32., hem],
            [8., crown - lift, 32., hem - lift],
            shade,
        );
        if look.armor.is_none() && body != 5 {
            let (hair, crop, top, dye) = match look.style {
                0 => (
                    F::DawnCitizen,
                    [12., 0., 28., 7.],
                    brow - 8.,
                    [0.65, 0.61, 0.77, 1.],
                ),
                1 => (
                    F::LeafCitizen,
                    [12., 0., 27., 6.],
                    brow - 7.,
                    [1., 1., 0.9, 1.],
                ),
                2 => (
                    F::EmberCitizen,
                    [12., 0., 27., 7.],
                    brow - 11.,
                    [0.8, 0.7, 0.72, 1.],
                ),
                _ => (
                    F::SlateCitizen,
                    [12., 4., 28., 10.],
                    brow - 5.,
                    [1., 0.88, 0.76, 1.],
                ),
            };
            let radius = if body == 1 || body == 3 { 8. } else { 7. };
            layer(
                hair,
                crop,
                [20. - radius, top - lift, 20. + radius, brow + 1. - lift],
                dye,
            );
        }
        let mut dress = |p: Piece, a: f32, b: f32, w: f32, h: f32| {
            let (frame, crop) = p.garment();
            layer(frame, crop, [a, b - lift, a + w, b + h - lift], actor.tint);
        };
        if let Some((armor, helm)) = look.armor {
            dress(armor, 17. - width, shoulder - 1., 2. * width + 6., 11.);
            let top = if body == 1 || body == 5 { 4. } else { 0. };
            dress(helm, 9.5, top - 2., 21., 11.);
        } else if index % 2 == 1 && !look.leader {
            dress(Piece::Satchel, 16., shoulder - 2., 9., 10.);
        }
        // The town badge is always visible, even on a soldier's shoulder.
        let officer = look.leader || look.commander;
        if officer {
            dress(look.badge, 15. - width, shoulder - 3., 10., 13.);
        } else {
            dress(look.badge, 18. - width, shoulder - 1., 6., 9.);
        }
        if let Some(tool) = look.tool {
            let x = 19. + width;
            let dy = if body == 3 { 2. } else { 0. };
            if tool == Piece::Basket {
                dress(tool, x - 2., 13. + dy + gait, 10., 12.);
            } else {
                dress(tool, x - 1. + gait, 9. + dy - gait, 9., 16.);
            }
        }
        if look.hurt {
            dress(Piece::Wrap, 20. + width - 2., shoulder + 1., 6., 6.);
        }
        if look.distinguished() {
            // The living town leader wears the full crest even when off duty.
            // On patrol a shorter brush leaves the commander easy to spot.
            let (frame, crop) = look.badge.crest();
            let (radius, height) = if officer { (9., 11.) } else { (7., 7.) };
            let seat = brow - 2. - lift;
            layer(
                frame,
                crop,
                [20. - radius, seat - height, 20. + radius, seat],
                [1.; 4],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal},
        presentation::{phased_overlays, settlement::Streets, woodcut},
        view::Camera,
        Preset,
    };

    #[test]
    fn bodies_and_equipment_have_independent_padded_source_regions() {
        let mut bodies = std::collections::BTreeSet::new();
        for (n, piece) in Piece::ALL.into_iter().enumerate() {
            assert_eq!(n, piece as usize);
            let (key, [_, t, _, _]) = piece.region();
            let image = woodcut::paint(key);
            let mut solid = 0;
            for y in 0..16 {
                for x in 0..8 {
                    let alpha = image.get(x, t as usize + y)[3];
                    if x == 0 || x == 7 || y == 0 || y == 15 {
                        assert_eq!(alpha, 0, "{piece:?} {x},{y}");
                    }
                    solid += usize::from(alpha > 0);
                }
            }
            assert!(solid > 15, "{piece:?}");
            if n % 2 == 0 {
                let pixels: Vec<_> = image
                    .data
                    .chunks_exact(32 * 4)
                    .flat_map(|row| row[8 * 4..].iter().copied())
                    .collect();
                assert!(bodies.insert(pixels), "{key:?}");
            }
        }
        assert_eq!(bodies.len(), 11);
    }

    #[test]
    fn distinct_crest_shapes_are_isolated_from_headgear() {
        let mut shapes = std::collections::BTreeSet::new();
        for badge in [
            Piece::Dawn,
            Piece::Slate,
            Piece::Leaf,
            Piece::Ember,
            Piece::Lantern,
            Piece::Rivet,
        ] {
            let (frame, [_, top, _, bottom]) = badge.crest();
            let art = woodcut::paint(frame);
            let mut mask = Vec::new();
            for y in top as usize..bottom as usize {
                for x in 0..8 {
                    mask.push(art.get(x, y)[3]);
                }
            }
            for x in 0..8 {
                assert_eq!(art.get(x, bottom as usize)[3], 0);
            }
            assert!(mask.iter().filter(|&&a| a > 0).count() >= 12);
            assert!(shapes.insert(mask));
        }
    }

    #[test]
    fn activity_and_workshop_choose_distinct_tools_and_protection() {
        use CivicRole::*;
        for (role, job, piece) in [
            (Gather, Job::Fell, Piece::Axe),
            (Gather, Job::Forage, Piece::Basket),
            (Gather, Job::Quarry, Piece::Pick),
            (Tend, Job::Rest, Piece::Sickle),
            (Build, Job::Rest, Piece::Hammer),
        ] {
            assert_eq!(implement(Some(role), job), Some(piece));
            assert_eq!(implement(Some(Deliver), job), None);
            assert_eq!(implement(Some(Rest), job), None);
        }
        let materials = [
            WorkshopTier::None,
            WorkshopTier::Fieldcraft,
            WorkshopTier::Stonewright,
            WorkshopTier::Kilnworks,
        ]
        .map(kit);
        for (i, value) in materials.iter().enumerate() {
            assert!(!materials[..i].contains(value));
        }
    }

    #[test]
    fn founding_bands_share_insignia_and_retain_their_individual_lineage() {
        let mut world = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut journal = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            journal
                .commit(&mut world, Command::Found { culture, x, y })
                .unwrap();
        }
        let before = world.canonical_bytes().unwrap();
        let pane = [960; 2];
        let mut camera = Camera::explore(64, pane);
        camera.focus(64, pane, [31, 29], Some(15.));
        let streets = Streets::project(&world, camera, pane);
        let people: Vec<_> = phased_overlays(&world, 1.)
            .into_iter()
            .filter(|o| o.stable_id >> 60 == 3)
            .collect();
        assert_eq!(people.len(), 20);
        assert_eq!(streets.uniforms.len(), 20);
        let atlas = StudioAtlas::bake(9181).unwrap();
        let stage = Stage {
            atlas: &atlas,
            pane,
            pitch: 120.,
            origin: [0.; 2],
        };
        let mut shapes = std::collections::BTreeSet::new();
        let mut rulers = Vec::new();
        for person in &people {
            let look = streets.uniforms[&person.stable_id];
            if look.leader {
                rulers.push(person.stable_id as u32);
            }
            assert!(!look.commander);
            // Exercise the fullest possible walking kit from both sides.
            for armed in [true, false] {
                for back in [true, false] {
                    let mut out = Vec::new();
                    stage.draw(
                        StudioOverlay {
                            frame: frame(world.lineage(person.stable_id as u32), back),
                            feet: [4., 4.],
                            moving: true,
                            facing_left: back,
                            phase: 63,
                            ..*person
                        },
                        Look {
                            leader: true,
                            hurt: true,
                            commander: armed,
                            armor: armed.then(|| kit(WorkshopTier::Kilnworks)),
                            tool: (!armed).then_some(Piece::Hammer),
                            ..look
                        },
                        &mut out,
                    );
                    assert_eq!(out.len(), 8);
                }
            }
            let body = world.lineage(person.stable_id as u32).unwrap();
            assert_eq!(person.frame, frame(Some(body), false));
            shapes.insert(body);
            assert!(!person.moving);
        }
        assert_eq!(rulers, [1, 6, 11, 16]);
        assert_eq!(shapes.len(), 4);
        let mark = |n| streets.uniforms[&people[n as usize].stable_id].badge;
        let hair: std::collections::BTreeSet<_> = people[..4]
            .iter()
            .map(|a| streets.uniforms[&a.stable_id].style)
            .collect();
        assert_eq!(hair.len(), 4);
        assert_eq!(mark(0), Piece::Leaf);
        assert_eq!(mark(0), mark(4));
        assert_ne!(people[0].frame, people[4].frame);
        assert_eq!(before, world.canonical_bytes().unwrap());

        // Playback changes pose only on real travel. Northbound residents
        // show the back sprite even when the walk reaches its final pose.
        let mut north = false;
        for _ in 0..8 {
            journal.advance(&mut world).unwrap();
            let middle = phased_overlays(&world, 0.25);
            let paused = phased_overlays(&world, 1.);
            for person in middle.iter().filter(|o| o.stable_id >> 60 == 3) {
                let id = person.stable_id as u32;
                let now = world
                    .civilizations()
                    .workers()
                    .iter()
                    .find(|w| w.id == id)
                    .unwrap();
                let Some((x, y)) = world.previous_worker_tile(id) else {
                    continue;
                };
                if !person.moving {
                    continue;
                }
                assert_eq!(person.phase, 63);
                assert_eq!(person.facing_left, x > now.x);
                let back = y > now.y;
                north |= back;
                assert_eq!(person.frame, frame(world.lineage(id), back));
                let end = paused
                    .iter()
                    .find(|p| p.stable_id == person.stable_id)
                    .unwrap();
                assert!(!end.moving && end.phase == 0);
                assert_eq!(end.frame, person.frame);
            }
        }
        assert!(north);
    }
}
