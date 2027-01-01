// SPDX-License-Identifier: Apache-2.0
use super::*;
use std::time::Instant;

// Keep the previous tree search here as a replay oracle for old saves.
fn original(
    side: u16,
    start: Tile,
    end: Tile,
    traits: Traits,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<Vec<Tile>> {
    let mut parent = BTreeMap::from([(start, start)]);
    let mut open = VecDeque::from([start]);
    while let Some(p) = open.pop_front() {
        if p == end {
            let mut back = vec![p];
            let mut at = p;
            while at != start {
                at = parent[&at];
                back.push(at);
            }
            back.reverse();
            return Some(back);
        }
        if parent.len() >= 1024 {
            break;
        }
        for (dx, dy) in [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)] {
            let (Some(x), Some(y)) = (p.0.checked_add_signed(dx), p.1.checked_add_signed(dy))
            else {
                continue;
            };
            if x >= side
                || y >= side
                || parent.contains_key(&(x, y))
                || !terrain(x, y).is_some_and(|c| safe(&c, traits) && !c.is_pillar && c.ice_mu == 0)
            {
                continue;
            }
            parent.insert((x, y), p);
            open.push_back((x, y));
        }
    }
    None
}

#[test]
fn preserve_military_paths_and_search_limits() {
    let mut original_us = 0;
    let mut new_us = 0;
    for side in [64u16, 96, 128, 256] {
        let world = crate::World::new_frontier(9181, crate::Preset::Watershed, side).unwrap();
        let meadow = world.cell(31, 33).unwrap();
        for sample in 0..72u16 {
            let start = (sample * 19 % side, sample * 23 % side);
            let end = (
                (start.0 + sample % 23) % side,
                (start.1 + sample % 31) % side,
            );
            let traits = Culture::Verdant.traits();
            let terrain = |x: u16, y: u16| {
                if sample % 3 == 0 {
                    return world.cell(x, y);
                }
                if sample % 3 == 1 && x % 7 == 0 && y % 9 != 0 {
                    return None;
                }
                Some(meadow)
            };
            let before = Instant::now();
            let old = original(side, start, end, traits, &terrain);
            original_us += before.elapsed().as_micros();
            let before = Instant::now();
            let new = route(side, start, end, traits, &terrain);
            new_us += before.elapsed().as_micros();
            assert_eq!(new, old, "side={side} sample={sample}");
        }
    }
    eprintln!("288 exact route comparisons, old {original_us} us, new {new_us} us");
}
