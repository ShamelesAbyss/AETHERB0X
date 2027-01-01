// SPDX-License-Identifier: Apache-2.0
use super::*;
use std::time::{Duration, Instant};

// Preserve the original bounded search as a journal compatibility oracle.
fn previous_step(
    side: u16,
    t: Town,
    here: Tile,
    goal: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<Tile> {
    if here == goal {
        return None;
    }
    let pass = |q: Tile| terrain(q.0, q.1).is_some_and(|c| ground(&c, t.culture.traits()));
    if !pass(goal) {
        return None;
    }
    // A step that merely decreases the distance can bounce indefinitely
    // against a wall. Verify a complete Manhattan path or find a detour.
    let straight = |mut p: Tile, horizontal: bool| {
        while p != goal {
            if p.0 != goal.0 && (p.1 == goal.1 || horizontal) {
                if p.0 < goal.0 {
                    p.0 += 1;
                } else {
                    p.0 -= 1;
                }
            } else if p.1 < goal.1 {
                p.1 += 1;
            } else {
                p.1 -= 1;
            }
            if !pass(p) {
                return false;
            }
        }
        true
    };
    if let Some(q) = neighbors(here, side)
        .filter(|&q| distance(q, goal) < distance(here, goal) && pass(q))
        .filter(|&q| straight(q, true) || straight(q, false))
        .min_by_key(|&(x, y)| (x.abs_diff(t.x) % 4 != 0 && y.abs_diff(t.y) % 4 != 0, x, y))
    {
        return Some(q);
    }
    // Prefer cells pointing back towards the destination. A wide riverbend
    // can exhaust an unweighted search even in a small district.
    use std::{cmp::Reverse, collections::BinaryHeap};
    let mut cost = BTreeMap::from([(here, 0u32)]);
    let mut queue = BinaryHeap::from([Reverse((
        distance(here, goal),
        distance(here, goal),
        here,
        here,
    ))]);
    while let Some(Reverse((total, left, point, first))) = queue.pop() {
        let steps = total - left;
        if cost[&point] != steps {
            continue;
        }
        if point == goal {
            return Some(first);
        }
        if cost.len() >= 192 {
            break;
        }
        for q in neighbors(point, side) {
            if cost.get(&q).is_some_and(|&n| n <= steps + 1) || !pass(q) {
                continue;
            }
            let step = if point == here { q } else { first };
            let remaining = distance(q, goal);
            cost.insert(q, steps + 1);
            queue.push(Reverse((steps + 1 + remaining, remaining, q, step)));
        }
    }
    None
}

#[test]
fn walking_preserves_detours_ties_and_tile_edits() {
    let mut scratch = Walking::default();
    let mut before = Duration::ZERO;
    let mut after = Duration::ZERO;
    let mut checked = 0;
    let mut stopped = 0;
    for side in [32u16, 64, 128, 256, 64, 32] {
        let mut c = Civilizations::new_with_frontier(17, side, crate::Ruleset::V020, true);
        let ground = |_x, _y| {
            Some(EntropyCell {
                material: eidolith::entropy::EntropyMaterial::Soil,
                vegetation_mu: 420,
                soil_moisture_mu: 180,
                durability: 1000,
                ..Default::default()
            })
        };
        c.found(Culture::Dawnfolk, 16, 16, ground).unwrap();
        for seed in 0..192u16 {
            let a = (seed * 17 % side, seed * 7 % side);
            let b = ((seed * 13 + 1) % side, (seed * 23 + 3) % side);
            let terrain = |x: u16, y: u16| {
                if (x, y) != b
                    && ((seed % 7 == 0 && x == side / 2)
                        || (u32::from(x) * 37 + u32::from(y) * 61 + u32::from(seed) * 11) % 23
                            < u32::from(seed % 9))
                {
                    None
                } else {
                    ground(x, y)
                }
            };
            let start = Instant::now();
            let expected = previous_step(side, c.towns[0], a, b, &terrain);
            before += start.elapsed();
            let start = Instant::now();
            let actual = scratch.move_to(side, c.towns[0], a, b, &terrain);
            after += start.elapsed();
            assert_eq!(actual, expected, "side {side} trial {seed}");
            stopped += usize::from(actual.is_none());
            checked += 1;
        }
    }
    assert!(stopped > 0 && stopped < checked);
    println!(
        "{checked} exact first steps, {stopped} stopped, original {before:?}, reused {after:?}"
    );
}
