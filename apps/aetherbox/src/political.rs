// SPDX-License-Identifier: Apache-2.0
//! Read-only political map: dotted relationship symbols are not troop or trade routes.
use crate::{
    civilizations::{Accord, Civilizations, Culture, Relation, Town},
    view::{Camera, MAX_FRAME_QUADS},
};
use eidolith::lumen_aion::LumenQuadInstance;
const CLAIM_QUOTA: usize = 512;
const LINK_QUOTA: usize = 160;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PoliticalLayer {
    #[default]
    Off,
    Claims,
    Diplomacy,
    Combined,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiplomaticLink {
    pub a: u32,
    pub b: u32,
    pub relation: Relation,
    pub accord: Accord,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerSnapshot {
    pub layer: PoliticalLayer,
    pub selection: Option<u32>,
    pub visible_tiles: usize,
    pub claim_quads: usize,
    pub link_quads: usize,
    pub links: Vec<DiplomaticLink>,
    pub truncated: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoliticalSelection {
    pub id: u32,
    pub culture: Culture,
    pub tile: [u16; 2],
    pub residents: u8,
    pub radius: u8,
    pub links: Vec<DiplomaticLink>,
}

pub fn select_town(
    civ: &Civilizations,
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    cursor: [f32; 2],
) -> Option<PoliticalSelection> {
    let [x, y] = camera.hit(side, pane, cursor)?;
    let id = civ.owner_at(x, y)?;
    let t = civ.towns().iter().find(|t| t.id == id && t.residents > 0)?;
    Some(PoliticalSelection {
        id,
        culture: t.culture,
        tile: [t.x, t.y],
        residents: t.residents,
        radius: t.radius,
        links: links(civ)
            .into_iter()
            .filter(|l| l.a == id || l.b == id)
            .collect(),
    })
}

fn links(civ: &Civilizations) -> Vec<DiplomaticLink> {
    let mut out = Vec::new();
    for (i, a) in civ
        .towns()
        .iter()
        .enumerate()
        .filter(|(_, t)| t.residents > 0)
    {
        for b in civ.towns()[i + 1..].iter().filter(|t| t.residents > 0) {
            let Some(relation) = civ.relation(a.id, b.id) else {
                continue;
            };
            let accord = civ.accord(a.id, b.id).unwrap_or_default();
            if relation != Relation::Neutral || accord != Accord::None {
                out.push(DiplomaticLink {
                    a: a.id,
                    b: b.id,
                    relation,
                    accord,
                });
            }
        }
    }
    out.sort_by_key(|l| {
        let rank = match (l.relation, l.accord) {
            (Relation::War, _) => 0,
            (_, Accord::Alliance) => 1,
            (_, Accord::Truce { .. }) => 2,
            _ => 3,
        };
        (rank, l.a, l.b)
    });
    out
}

fn color(t: &Town, selected: bool) -> [f32; 4] {
    const RGB: [[f32; 3]; 6] = [
        [0.97, 0.71, 0.31],
        [0.43, 0.73, 0.96],
        [0.30, 0.81, 0.43],
        [0.94, 0.41, 0.33],
        [0.74, 0.58, 0.97],
        [0.12, 0.87, 0.85],
    ];
    let f = 0.81 + 0.19 * ((t.id.wrapping_mul(0x9e37_79b1) >> 28) as f32 / 15.);
    let [r, g, b] = RGB[t.culture as usize].map(|s| s * f);
    [r, g, b, if selected { 0.43 } else { 0.26 }]
}

fn quad(
    [l, t, r, b]: [f32; 4],
    pane: [u16; 2],
    [tr, tg, tb, ta]: [f32; 4],
) -> Option<LumenQuadInstance> {
    let (x0, y0, x1, y1) = (
        l.max(0.),
        t.max(0.),
        r.min(f32::from(pane[0])),
        b.min(f32::from(pane[1])),
    );
    (x1 > x0 && y1 > y0).then_some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.,
        v0: 0.,
        u1: 1.,
        v1: 1.,
        tr,
        tg,
        tb,
        ta,
        br: tr,
        bg: tg,
        bb: tb,
        ba: ta,
        flags: 0,
    })
}

/// Append after terrain, before actors/UI. Limit is the total inclusive frame budget,
/// not an increment. Claim intervals never bridge unowned or differently owned cells.
#[allow(clippy::too_many_arguments)]
pub fn append_politics(
    layer: PoliticalLayer,
    selected: Option<u32>,
    civ: &Civilizations,
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    limit: usize,
    quads: &mut Vec<LumenQuadInstance>,
) -> LayerSnapshot {
    let mut out = LayerSnapshot {
        layer,
        ..Default::default()
    };
    let pitch = camera.pitch();
    if layer == PoliticalLayer::Off
        || pane.contains(&0)
        || (!(1..=128).contains(&side) && side != 256)
        || !(0.001..=4096.).contains(&pitch)
    {
        return out;
    }
    let origin = camera.origin(pane);
    let xy = |x: f32, y: f32| [origin[0] + x * pitch, origin[1] + y * pitch];
    let town = |id| civ.towns().iter().find(|t| t.id == id && t.residents > 0);
    out.selection = selected.filter(|&id| town(id).is_some());
    out.links = links(civ);
    let left = MAX_FRAME_QUADS.min(limit).saturating_sub(quads.len());
    let draw_links = matches!(layer, PoliticalLayer::Diplomacy | PoliticalLayer::Combined);
    let link_cap = if draw_links {
        LINK_QUOTA.min(if layer == PoliticalLayer::Combined {
            left / 3
        } else {
            left
        })
    } else {
        0
    };
    let claim_cap = CLAIM_QUOTA.min(left.saturating_sub(link_cap));
    if matches!(layer, PoliticalLayer::Claims | PoliticalLayer::Combined) {
        let axis = |i: usize| {
            let s = f32::from(side);
            (
                (-origin[i] / pitch).floor().clamp(0., s) as u16,
                ((f32::from(pane[i]) - origin[i]) / pitch)
                    .ceil()
                    .clamp(0., s) as u16,
            )
        };
        let (l, r) = axis(0);
        let (t, b) = axis(1);
        for y in t..b {
            let mut x = l;
            while x < r {
                let Some(id) = civ.owner_at(x, y) else {
                    x += 1;
                    continue;
                };
                let start = x;
                x += 1;
                while x < r && civ.owner_at(x, y) == Some(id) {
                    x += 1;
                }
                let Some(t) = town(id) else {
                    continue;
                };
                out.visible_tiles += usize::from(x - start);
                if out.claim_quads == claim_cap {
                    out.truncated = true;
                    continue;
                }
                let [a, b] = xy(f32::from(start), f32::from(y));
                let [c, d] = xy(f32::from(x), f32::from(y) + 1.);
                if let Some(q) = quad([a, b, c, d], pane, color(t, Some(id) == out.selection)) {
                    quads.push(q);
                    out.claim_quads += 1;
                }
            }
        }
    }
    if draw_links {
        'outer: for l in &out.links {
            let (Some(a), Some(b)) = (town(l.a), town(l.b)) else {
                continue;
            };
            let p0 = xy(f32::from(a.x) + 0.5, f32::from(a.y) + 0.5);
            let p1 = xy(f32::from(b.x) + 0.5, f32::from(b.y) + 0.5);
            let d = [p1[0] - p0[0], p1[1] - p0[1]];
            let len = d[0].hypot(d[1]);
            if len < 6. {
                continue;
            }
            let s = (pitch * 0.13).clamp(1.3, 3.0);
            let active = Some(l.a) == out.selection || Some(l.b) == out.selection;
            let rgba = match (l.relation, l.accord) {
                (Relation::War, _) => [0.97, 0.34, 0.29, 0.94],
                (_, Accord::Alliance) => [0.38, 0.91, 0.61, 0.90],
                (_, Accord::Truce { .. }) => [0.98, 0.81, 0.53, 0.91],
                _ => [0.43, 0.76, 0.98, 0.88],
            };
            let n = ((len / 18.).round() as usize).clamp(2, 7);
            for i in 0..=n + 1 {
                let p = i as f32 / (n + 1) as f32;
                let [x, y] = [p0[0] + d[0] * p, p0[1] + d[1] * p];
                let size = if i == 0 || i == n + 1 {
                    s * 1.7
                } else if l.accord == Accord::Alliance && i % 2 == 0 {
                    s * 1.5
                } else if matches!(l.accord, Accord::Truce { .. }) && i % 2 == 0 {
                    s * 0.58
                } else if active {
                    s * 1.3
                } else {
                    s
                };
                if let Some(q) = quad([x - size, y - size, x + size, y + size], pane, rgba) {
                    if out.link_quads == link_cap {
                        out.truncated = true;
                        break 'outer;
                    }
                    quads.push(q);
                    out.link_quads += 1;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::{EntropyCell, EntropyMaterial};
    fn land(_: u16, _: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 500,
            ..Default::default()
        })
    }
    #[test]
    fn actual_owner_masks_and_budgets() {
        let mut c = Civilizations::new(91, 32);
        assert_eq!(c.found(Culture::Dawnfolk, 4, 6, land), Some(1));
        assert_eq!(c.found(Culture::Stonekin, 10, 6, land), Some(2));
        let camera = Camera::fit(32, [320, 320]);
        let mut q = Vec::new();
        let s = append_politics(
            PoliticalLayer::Claims,
            Some(1),
            &c,
            32,
            camera,
            [320, 320],
            200,
            &mut q,
        );
        let expected = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y)))
            .filter(|&(x, y)| c.owner_at(x, y).is_some())
            .count();
        assert_eq!(s.visible_tiles, expected);
        assert_eq!(s.selection, Some(1));
        assert_eq!(s.claim_quads, q.len());
        assert!(!q.is_empty());
        for q in &q {
            assert!(q.flags == 0 && q.y1 - q.y0 == 10.);
            let y = (q.y0 / 10.) as u16;
            let id = c.owner_at((q.x0 / 10.) as u16, y);
            assert!(id.is_some());
            for x in (q.x0 / 10.) as u16..(q.x1 / 10.) as u16 {
                assert_eq!(c.owner_at(x, y), id);
            }
        }
        assert_eq!(
            select_town(&c, 32, camera, [320, 320], [45., 65.])
                .unwrap()
                .id,
            1
        );
        assert!(select_town(&c, 32, camera, [320, 320], [315., 315.]).is_none());
        let mut tiny = vec![];
        let s = append_politics(
            PoliticalLayer::Combined,
            None,
            &c,
            32,
            camera,
            [320, 320],
            1,
            &mut tiny,
        );
        assert!(s.truncated && tiny.len() <= 1);
    }
    #[test]
    fn active_accords_are_visible_distinct_and_dissolution_removes_alliance_mark() {
        use crate::civilizations::{Decree, DECREE_COOLDOWN_TICKS};
        let mut c = Civilizations::new(7, 32);
        let a = c.found(Culture::Dawnfolk, 5, 10, land).unwrap();
        let b = c.found(Culture::Stonekin, 14, 10, land).unwrap();
        let d = c.found(Culture::Verdant, 25, 10, land).unwrap();
        c.decree(a, b, Decree::Alliance).unwrap();
        c.decree(b, d, Decree::Truce).unwrap();
        let pane = [320, 320];
        let camera = Camera::fit(32, pane);
        let mut quads = vec![];
        let snap = append_politics(
            PoliticalLayer::Diplomacy,
            None,
            &c,
            32,
            camera,
            pane,
            128,
            &mut quads,
        );
        assert!(snap.links.iter().any(|l| l.accord == Accord::Alliance));
        assert!(snap
            .links
            .iter()
            .any(|l| matches!(l.accord, Accord::Truce { .. })));
        assert!(quads.iter().any(|q| q.tr == 0.38 && q.tg == 0.91));
        assert!(quads.iter().any(|q| q.tr == 0.98 && q.tg == 0.81));
        for tick in 1..=DECREE_COOLDOWN_TICKS {
            c.step(tick, land);
        }
        c.decree(a, b, Decree::Dissolve).unwrap();
        assert!(!links(&c)
            .iter()
            .any(|l| l.a == a && l.b == b && l.accord == Accord::Alliance));
    }

    #[test]
    fn live_relationship_links_only() {
        let mut c = Civilizations::new(5, 32);
        assert_eq!(c.found(Culture::Dawnfolk, 4, 6, land), Some(1));
        assert_eq!(c.found(Culture::Dawnfolk, 10, 6, land), Some(2));
        let camera = Camera::fit(32, [320, 320]);
        let mut q = Vec::new();
        let initial = append_politics(
            PoliticalLayer::Diplomacy,
            None,
            &c,
            32,
            camera,
            [320, 320],
            300,
            &mut q,
        );
        assert!(initial.links.is_empty() && q.is_empty());
        for tick in 1..=48 {
            if c.relation(1, 2) != Some(Relation::Neutral) {
                break;
            }
            c.step(tick, land);
        }
        let proven = append_politics(
            PoliticalLayer::Diplomacy,
            None,
            &c,
            32,
            camera,
            [320, 320],
            300,
            &mut q,
        );
        let relation = c.relation(1, 2).unwrap();
        assert_ne!(relation, Relation::Neutral);
        assert_eq!(
            proven.links,
            [DiplomaticLink {
                a: 1,
                b: 2,
                relation,
                accord: Accord::None,
            }]
        );
        assert!(
            proven.link_quads > 0 && q.iter().all(|q| q.flags == 0 && q.x0 >= 0. && q.x1 <= 320.)
        );
    }
}
