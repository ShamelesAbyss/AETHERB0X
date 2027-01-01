// SPDX-License-Identifier: Apache-2.0
//! Shallow layers within a building's own depth order. A paid workshop is an
//! annex of the real town hall, never a second simulated building or lot.
use super::settlement::hash;
use crate::{
    civilizations::{
        BuildStage, CivicBuilding, CivicBuildingKind, CivicSupply, Culture, SettlementStage,
    },
    industry::WorkshopTier,
    studio::StudioFrame as F,
    studio_view::{Drawing, StudioOverlay},
    World,
};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};

pub(super) fn style(seed: u64, x: u16, y: u16) -> u32 {
    let folded = (seed as u32) ^ ((seed >> 32) as u32);
    hash(x ^ (folded as u16), y ^ ((folded >> 16) as u16))
}

pub(super) fn climate(c: Option<EntropyCell>, style: u32, occupied: bool) -> [f32; 4] {
    let warmth = ((style >> 16) & 31) as f32 / 31.;
    let mut tint = [
        0.89 + 0.11 * warmth,
        0.92 + 0.08 * warmth,
        1. - 0.16 * warmth,
        1.,
    ];
    if let Some(c) = c {
        if c.burning {
            tint = [1., 0.65, 0.5, 1.];
        } else if c.ice_mu > 0 || c.temp_d10 < 0 {
            tint = [0.82, 0.93, 1., 1.];
        } else if c.water_mu > 32 {
            tint = [0.64, 0.81, 0.95, 1.];
        } else if c.material == EntropyMaterial::Sand {
            tint[2] *= 0.84;
        }
    }
    if !occupied {
        tint[0] *= 0.76;
        tint[1] *= 0.85;
    }
    tint
}

// Local limewash and tile glaze come from the founding site. A change of
// sovereign does not repaint existing houses or move a chimney.
pub(super) fn regional(mut tint: [f32; 4], origin: u32) -> [f32; 4] {
    let glaze = match origin & 3 {
        0 => [1., 0.94, 0.83],
        1 => [0.84, 0.94, 1.],
        2 => [1., 0.85, 0.94],
        _ => [0.92, 1., 0.91],
    };
    for (channel, scale) in tint.iter_mut().zip(glaze) {
        *channel *= scale;
    }
    tint
}

pub(crate) fn paving(
    frame: F,
    alpha: f32,
    cell: Option<EntropyCell>,
    culture: Option<Culture>,
) -> [f32; 4] {
    if !(F::Lane1 as usize..=F::Lane15 as usize).contains(&(frame as usize)) {
        return [1., 1., 1., alpha];
    }
    let mut color = match cell {
        Some(c) if c.water_mu > 0 || c.soil_moisture_mu >= 160 => [0.72, 0.81, 0.9, alpha],
        Some(c)
            if matches!(
                c.material,
                EntropyMaterial::Stone | EntropyMaterial::Rubble | EntropyMaterial::Bedrock
            ) =>
        {
            [0.81, 0.91, 1., alpha]
        }
        Some(c) if c.material == EntropyMaterial::Sand => [1., 0.94, 0.8, alpha],
        _ => [1., 1., 1., alpha],
    };
    // Lane stone retains its wetness, wear and exact traffic connections.
    let surface = match culture {
        Some(Culture::Dawnfolk) => [1., 0.92, 0.74],
        Some(Culture::Stonekin) => [0.57, 0.85, 1.],
        Some(Culture::Verdant) => [0.56, 1., 0.79],
        Some(Culture::Emberborn) => [0.93, 0.58, 0.48],
        Some(Culture::Mycelial) => [0.94, 0.71, 1.],
        Some(Culture::Rivetkin) => [0.65, 0.98, 0.93],
        None => return color,
    };
    for (channel, scale) in color.iter_mut().zip(surface) {
        *channel *= scale;
    }
    color
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Detail {
    Dormer {
        culture: Culture,
    },
    Hall {
        stage: SettlementStage,
        tier: WorkshopTier,
        culture: Culture,
        fortified: bool,
    },
    Work {
        stage: BuildStage,
        culture: Culture,
        timber: bool,
        stone: bool,
    },
}
impl Detail {
    pub(super) fn at(state: &World, b: CivicBuilding) -> Option<Self> {
        let civ = state.civilizations();
        let town = civ
            .towns()
            .get(b.town.checked_sub(1)? as usize)
            .filter(|t| t.id == b.town && t.residents > 0)?;
        let culture = town.culture;
        if let Some(stage) = b.stage {
            let paid = civ.construction(b.town).filter(|s| {
                s.stage() == stage && civ.build_supply(b.town) == Some(CivicSupply::OnSite)
            });
            return Some(Self::Work {
                stage,
                culture,
                timber: paid.is_some_and(|s| s.wood_paid > 0),
                stone: paid.is_some_and(|s| s.stone_paid > 0),
            });
        }
        if b.kind == CivicBuildingKind::House {
            // A lived-in attic is a projection of the household roster.
            // Travellers retain their beds, so a trade trip cannot unbuild it.
            let (residents, _) = civ.occupancy(b.town, b.ordinal)?;
            let cell = state.cell(b.x, b.y)?;
            return (residents >= 3 && !cell.burning && cell.lava_mu == 0 && cell.water_mu <= 32)
                .then_some(Self::Dormer { culture });
        }
        let tier = state.industry().tier(b.town);
        let stage = civ.town_stage(b.town, tier)?;
        let fortified = civ.is_fortified(b.town);
        if stage == SettlementStage::Camp && tier == WorkshopTier::None && !fortified {
            return None;
        }
        Some(Self::Hall {
            stage,
            tier,
            culture,
            fortified,
        })
    }

    fn layers(self, mut add: impl FnMut(F, [f32; 4], [f32; 4])) {
        let frame = super::settlement::regional_frame;
        match self {
            Detail::Dormer { culture } => {
                // Crop one 16 px quadrant and tuck its sill into the roof.
                // Keep the existing flue and the worker's feet unobstructed.
                let (sheet, x, y, left, top) = match culture {
                    Culture::Dawnfolk => (F::TownDormers, 0., 0., 4., -8.),
                    Culture::Stonekin => (F::TownDormers, 16., 0., 5., -6.),
                    Culture::Emberborn => (F::TownDormers, 0., 16., 5., -8.),
                    Culture::Verdant => (F::GroveDormers, 0., 0., 6., -8.),
                    Culture::Mycelial => (F::GroveDormers, 16., 0., 6., -7.),
                    Culture::Rivetkin => (F::GroveDormers, 0., 16., 5., -7.),
                };
                add(
                    sheet,
                    [x, y, x + 16., y + 16.],
                    [left, top, left + 20., top + 20.],
                );
            }
            Detail::Hall {
                stage,
                culture,
                tier,
                fortified,
            } => {
                if fortified {
                    // Keep the actual keep, with enough of the founding
                    // roofline to see its spires, horns or stepped stone.
                    let crest = match culture {
                        Culture::Dawnfolk => [8., 0., 24., 15.],
                        Culture::Stonekin => [3., 1., 29., 14.],
                        Culture::Verdant => [1., 0., 31., 14.],
                        Culture::Emberborn => [2., 0., 30., 18.],
                        Culture::Mycelial => [3., 1., 29., 15.],
                        Culture::Rivetkin => [2., 1., 30., 16.],
                    };
                    add(frame(culture, 0), crest, [7., -4., 25., 10.]);
                } else if stage != SettlementStage::Camp {
                    // A porch on one side of a hamlet hall, a second gallery
                    // on the upper floor of a town. No additional building.
                    let wing = match culture {
                        Culture::Dawnfolk | Culture::Stonekin | Culture::Verdant => 3,
                        Culture::Emberborn | Culture::Mycelial => 2,
                        Culture::Rivetkin => 1,
                    };
                    add(
                        frame(culture, wing),
                        [1., 1., 31., 23.],
                        [0., 13., 13., 24.],
                    );
                    if stage == SettlementStage::Town {
                        add(frame(culture, 1), [2., 5., 30., 20.], [19., 4., 32., 13.]);
                    }
                }
                let x = match tier {
                    WorkshopTier::None => return,
                    WorkshopTier::Fieldcraft => 0.,
                    WorkshopTier::Stonewright => 10.,
                    WorkshopTier::Kilnworks => 20.,
                };
                add(F::StonePad, [x, 0., x + 10., 14.], [21., 12., 32., 27.]);
            }
            Detail::Work {
                stage,
                culture,
                timber,
                stone,
            } => {
                if stage == BuildStage::Finishing {
                    // This is the final staged roof, leaving the ladder,
                    // braced deck and allocated supplies visible below.
                    add(frame(culture, 1), [4., 7., 29., 19.], [4., 3., 27., 14.]);
                }
                if timber {
                    add(F::TimberWagon, [3., 7., 23., 16.], [13., 21., 27., 28.]);
                }
                if stone {
                    add(F::StoneWagon, [3., 6., 23., 16.], [1., 21., 13., 27.]);
                }
            }
        }
    }

    pub(crate) fn draw(
        self,
        actor: StudioOverlay,
        stage: &super::figures::Stage<'_>,
        out: &mut Vec<LumenQuadInstance>,
    ) {
        let px = actor.size_tiles * stage.pitch / 32.;
        let x = stage.origin[0] + actor.feet[0] * stage.pitch - 16. * px;
        let y = stage.origin[1] + actor.feet[1] * stage.pitch - 27. * px;
        self.layers(|key, [l, t, r, b], [left, top, right, bottom]| {
            let [u, v, s, d] = stage.atlas.uv(key);
            let du = (s - u) / 32.;
            let dv = (d - v) / 32.;
            if let Some(q) = (Drawing {
                bounds: [x + left * px, y + top * px, x + right * px, y + bottom * px],
                uv: [u + l * du, v + t * dv, u + r * du, v + b * dv],
                color: actor.tint,
            })
            .clipped(stage.pane)
            {
                out.push(q);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal},
        presentation::woodcut,
        Preset,
    };

    #[test]
    fn each_culture_has_a_distinct_roof_at_half_size_without_colour() {
        for pose in 0..4 {
            let mut profiles = std::collections::BTreeSet::new();
            for culture in Culture::PEOPLES {
                let key = super::super::settlement::regional_frame(culture, pose);
                let image = woodcut::paint(key);
                // Match nearest sampling at each of the possible phases.
                for dy in 0..2 {
                    for dx in 0..2 {
                        let mut mask = [0u16; 16];
                        for (y, bits) in mask.iter_mut().enumerate() {
                            for x in 0..16 {
                                if image.get(2 * x + dx, 2 * y + dy)[3] != 0 {
                                    *bits |= 1 << x;
                                }
                            }
                        }
                        assert!(
                            profiles.insert((dx, dy, mask)),
                            "same silhouette for {key:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn dormers_are_guttered_distinct_at_half_size_and_attached_to_every_roof() {
        let mut profiles = std::collections::BTreeSet::new();
        for culture in Culture::PEOPLES {
            let mut layers = Vec::new();
            Detail::Dormer { culture }.layers(|k, src, dst| layers.push((k, src, dst)));
            let &[(key, src, dst)] = layers.as_slice() else {
                panic!("expected one attic quad for {culture:?}")
            };
            let [l, t, r, b] = src.map(|v| v as usize);
            assert_eq!((r - l, b - t), (16, 16));
            let sheet = woodcut::paint(key);
            let solid = |x, y| sheet.get(l + x, t + y)[3] != 0;
            for i in 0..16 {
                assert!(!solid(i, 0) && !solid(i, 15) && !solid(0, i) && !solid(15, i));
            }
            for dx in 0..2 {
                for dy in 0..2 {
                    let mut mask = 0u64;
                    for y in 0..8 {
                        for x in 0..8 {
                            if solid(x * 2 + dx, y * 2 + dy) {
                                mask |= 1 << (8 * y + x);
                            }
                        }
                    }
                    assert!(profiles.insert((dx, dy, mask)), "duplicate {culture:?}");
                }
            }
            let [left, top, right, bottom] = dst.map(|v| v as i32);
            for variant in 1..=3 {
                let base =
                    woodcut::paint(super::super::settlement::regional_frame(culture, variant));
                let mut overlap = 0;
                for y in 0..bottom {
                    for x in left..right {
                        let u = ((x - left) * 16 / (right - left)) as usize;
                        let v = ((y - top) * 16 / (bottom - top)) as usize;
                        if solid(u, v) && base.get(x as usize, y as usize)[3] != 0 {
                            overlap += 1;
                        }
                    }
                }
                assert!(
                    overlap >= 4,
                    "floating {culture:?} dormer on roof {variant}"
                );
            }
        }
    }

    #[test]
    fn occupied_attics_follow_real_beds_and_only_appear_nearby() {
        use super::super::settlement::Streets;
        use crate::view::Camera;

        let mut w = World::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
        let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
        j.commit(
            &mut w,
            Command::Found {
                x: 31,
                y: 33,
                culture: Culture::Rivetkin,
            },
        )
        .unwrap();
        let mut small = false;
        for _ in 0..128 {
            j.advance(&mut w).unwrap();
            let civ = w.civilizations();
            for &house in civ
                .buildings()
                .iter()
                .filter(|b| b.kind == CivicBuildingKind::House)
            {
                let detail = Detail::at(&w, house);
                if house.stage.is_some() {
                    assert!(matches!(detail, Some(Detail::Work { .. })));
                    continue;
                }
                if civ.occupancy(house.town, house.ordinal).unwrap().0 < 3 {
                    assert!(detail.is_none());
                    small = true;
                    continue;
                }
                assert!(matches!(
                    detail,
                    Some(Detail::Dormer {
                        culture: Culture::Rivetkin
                    })
                ));
                let before = w.canonical_bytes().unwrap();
                let pane = [540, 960];
                let mut cam = Camera::explore(w.side(), pane);
                for (span, near) in [(64., false), (12., true)] {
                    cam.focus(w.side(), pane, [house.x, house.y], Some(span));
                    let streets = Streets::project(&w, cam, pane);
                    let count = streets
                        .architecture
                        .values()
                        .filter(|d| matches!(d, Detail::Dormer { .. }))
                        .count();
                    assert_eq!(count > 0, near);
                    assert!(count <= 24);
                }
                assert_eq!(before, w.canonical_bytes().unwrap());
                assert!(small);
                return;
            }
        }
        panic!("no three-person household");
    }

    #[test]
    fn regional_materials_preserve_wear_and_never_recolour_crops() {
        let mut pavers = std::collections::BTreeSet::new();
        for culture in [
            Culture::Dawnfolk,
            Culture::Stonekin,
            Culture::Verdant,
            Culture::Emberborn,
            Culture::Mycelial,
            Culture::Rivetkin,
        ] {
            let color = paving(F::Lane1, 0.43, None, Some(culture));
            assert_eq!(color[3], 0.43);
            assert!(pavers.insert(color.map(f32::to_bits)));
            assert_eq!(paving(F::Barley, 1., None, Some(culture)), [1.; 4]);
        }
        assert_eq!(paving(F::Lane1, 0.43, None, None), [1., 1., 1., 0.43]);
        let finishes: std::collections::BTreeSet<_> = (0..4)
            .map(|offset| regional([1.; 4], offset).map(f32::to_bits))
            .collect();
        assert_eq!(finishes.len(), 4);
    }

    #[test]
    fn real_deliveries_and_paid_hall_upgrades_gate_the_artwork() {
        let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
        }
        let at = |w: &World, x, y| {
            let site = *w
                .civilizations()
                .buildings()
                .iter()
                .find(|s| s.x == x && s.y == y)
                .unwrap();
            Detail::at(w, site)
        };
        assert!(at(&w, 31, 33).is_none());
        // Check the sequence against live supply records. Timing and the
        // exact resources collected can vary as the economy evolves.
        let mut reserved = false;
        let mut delivered = false;
        let mut upgraded = false;
        for _ in 0..96 {
            j.advance(&mut w).unwrap();
            let civ = w.civilizations();
            for &b in civ.buildings().iter().filter(|b| b.stage.is_some()) {
                let Some(Detail::Work { timber, stone, .. }) = Detail::at(&w, b) else {
                    panic!("missing worksite")
                };
                let supply = civ.build_supply(b.town);
                let arrived = supply == Some(CivicSupply::OnSite);
                let paid = civ.construction(b.town).unwrap();
                assert_eq!(timber, arrived && paid.wood_paid > 0);
                assert_eq!(stone, arrived && paid.stone_paid > 0);
                reserved |= matches!(supply, Some(CivicSupply::Reserved { .. }));
                delivered |= arrived && (timber || stone);
            }
            if let Some(Detail::Hall { stage, tier, .. }) = at(&w, 31, 33) {
                assert_eq!(tier, w.industry().tier(1));
                assert_eq!(Some(stage), civ.town_stage(1, tier));
                upgraded |= tier != WorkshopTier::None;
            }
            if reserved && delivered && upgraded {
                break;
            }
        }
        assert!(reserved && delivered && upgraded);
    }

    #[test]
    fn the_three_workshops_fit_inside_their_own_pad_crops() {
        let source = woodcut::paint(F::StonePad);
        let mut crops = std::collections::BTreeSet::new();
        for tier in [
            WorkshopTier::None,
            WorkshopTier::Fieldcraft,
            WorkshopTier::Stonewright,
            WorkshopTier::Kilnworks,
        ] {
            let hall = Detail::Hall {
                stage: SettlementStage::Camp,
                tier,
                culture: Culture::Dawnfolk,
                fortified: false,
            };
            let mut count = 0;
            hall.layers(|key, [l, t, r, b], _| {
                assert_eq!(key, F::StonePad);
                assert_eq!([t, b], [0., 14.]);
                let mut pixels = Vec::new();
                for y in t as usize..b as usize {
                    for x in l as usize..r as usize {
                        pixels.push(source.get(x, y));
                    }
                }
                assert!(pixels.iter().filter(|p| p[3] > 0).count() > 25);
                assert!(crops.insert(pixels));
                count += 1;
            });
            assert_eq!(count, usize::from(tier != WorkshopTier::None));
        }
        assert_eq!(crops.len(), 3);
        for x in 0..32 {
            assert_eq!(source.get(x, 14)[3], 0);
        }
    }

    #[test]
    fn only_passed_arms_connect_to_neighboring_pavers() {
        for mask in 1..=15 {
            let road = woodcut::paint(F::ALL[F::Lane1 as usize + mask - 1]);
            for a in 10..=21 {
                for (x, y, bit) in [(a, 0, 1), (31, a, 2), (a, 31, 4), (0, a, 8)] {
                    assert_eq!(
                        road.get(x, y)[3] > 0,
                        mask & bit != 0,
                        "mask={mask} edge={bit}"
                    );
                }
            }
        }
        assert_ne!(style(0, 17, 2), style(9181, 17, 2));
        assert_ne!(style(0, 17, 2), style(1u64 << 40, 17, 2));
    }
}
