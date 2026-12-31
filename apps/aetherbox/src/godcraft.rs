//! Small, authoritative god tools. Neither operation advances the world clock
//! or relies on presentation state; callers record the cast through Journal.
use crate::{
    bestiary::BestiaryError,
    powers::{self, BrushShape, Direction, Intensity, Power, PowerInput},
    World, WorldError,
};
use eidolith::worldforge::cosmogenesis::descriptor::mix64;

pub const SHEPHERD_RANGE: u16 = 4;
const RUNE_DOMAIN: u64 = 0x4348_414e_4345_4142;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullReceipt {
    pub id: u64,
    pub from: (u16, u16),
    pub to: (u16, u16),
}

/// Move exactly one live standard creature one legal cardinal step toward
/// the target. The nearest *movable* creature wins, then the lowest stable ID.
/// A blocked direct route is not bypassed by a hop away from the target.
pub fn shepherd_pull(w: &mut World, x: u16, y: u16) -> Result<PullReceipt, WorldError> {
    w.cell(x, y).ok_or(WorldError::OutOfBounds)?;
    let mut candidates = Vec::new();
    for c in w.bestiary().individuals().filter(|c| c.health > 0) {
        let distance = c.x.abs_diff(x) + c.y.abs_diff(y);
        if (1..=SHEPHERD_RANGE).contains(&distance) {
            candidates.push((distance, c.id, (c.x, c.y)));
        }
    }
    candidates.sort_unstable();
    let mut rejection = BestiaryError::MissingIndividual;
    for (_, id, from) in candidates {
        // First horizontal, then vertical. Nonzero axes alone offer a hop.
        let choices = [
            (from.0 != x).then(|| (toward(from.0, x), from.1)),
            (from.1 != y).then(|| (from.0, toward(from.1, y))),
        ];
        for to in choices.into_iter().flatten() {
            match w.relocate(id, to.0, to.1) {
                Ok(()) => return Ok(PullReceipt { id, from, to }),
                Err(WorldError::TraitRejected(
                    e @ (BestiaryError::Unsuitable | BestiaryError::Occupied),
                )) => {
                    rejection = e;
                }
                Err(other) => return Err(other),
            }
        }
    }
    Err(WorldError::TraitRejected(rejection))
}

fn toward(value: u16, target: u16) -> u16 {
    match value.cmp(&target) {
        std::cmp::Ordering::Less => value + 1,
        std::cmp::Ordering::Greater => value - 1,
        std::cmp::Ordering::Equal => value,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChanceKind {
    Sprout,
    Drizzle,
    Thaw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChanceReceipt {
    pub kind: ChanceKind,
    pub changed: bool,
}

/// Selection uses the pinned engine mixer and a separate domain. Resource
/// state does not reroll a quiet cast; repeats at the same world/tick/tile
/// choose the same event, including when the selected effect is inapplicable.
pub fn chance_kind(seed: u64, tick: u64, x: u16, y: u16) -> ChanceKind {
    match mix64(mix64(seed ^ RUNE_DOMAIN) ^ mix64(tick) ^ ((u64::from(x) << 16) | u64::from(y))) % 3
    {
        0 => ChanceKind::Sprout,
        1 => ChanceKind::Drizzle,
        _ => ChanceKind::Thaw,
    }
}

/// Apply one small effect to one tile through native power/ENTROPY rules.
/// Thaw warms existing ice; ENTROPY decides subsequent melt during its step.
pub fn rune_of_chance(w: &mut World, x: u16, y: u16) -> Result<ChanceReceipt, WorldError> {
    let cell = w.cell(x, y).ok_or(WorldError::OutOfBounds)?;
    let tick = w.tick();
    let kind = chance_kind(w.seed(), tick, x, y);
    if !cell.material.is_solid() || cell.burning || cell.lava_mu > 0 {
        return Ok(ChanceReceipt {
            kind,
            changed: false,
        });
    }
    let power = match kind {
        ChanceKind::Sprout => Power::SeedBlessing,
        ChanceKind::Drizzle => Power::RainHalo,
        ChanceKind::Thaw => Power::Thawtouch,
    };
    let receipt = powers::apply_shaped(
        w,
        PowerInput {
            tick,
            x,
            y,
            power,
            direction: Direction::North,
        },
        BrushShape::Point,
        0,
        Intensity::Gentle,
    )?;
    Ok(ChanceReceipt {
        kind,
        changed: receipt.changed == 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bestiary::Kind, Input, Preset, Tool};
    const SEED: u64 = 9181;
    fn world() -> World {
        World::new(SEED, Preset::Continents, 32).unwrap()
    }

    fn land_line(w: &World) -> (u16, u16) {
        (1..30)
            .flat_map(|y| (1..27).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (x..x + 5).all(|x| {
                    w.cell(x, y)
                        .is_some_and(|c| c.water_mu == 0 && Kind::AetherDrift.suitable(c))
                })
            })
            .unwrap()
    }

    #[test]
    fn shepherd_moves_one_existing_identity_or_rejects_before_mutation() {
        let mut w = world();
        let (x, y) = land_line(&w);
        let id = w.spawn(Kind::AetherDrift, x, y).unwrap();
        let original = w.bestiary().get(id).unwrap().organism().blueprint.clone();
        let before = w.canonical_bytes().unwrap();
        assert!(shepherd_pull(&mut w, x + 5, y).is_err());
        assert!(matches!(
            shepherd_pull(&mut w, 32, y),
            Err(WorldError::OutOfBounds)
        ));
        assert_eq!(w.canonical_bytes().unwrap(), before);
        assert_eq!(
            shepherd_pull(&mut w, x + 4, y).unwrap(),
            PullReceipt {
                id,
                from: (x, y),
                to: (x + 1, y)
            }
        );
        let c = w.bestiary().get(id).unwrap();
        assert_eq!((c.x, c.y), (x + 1, y));
        assert_eq!(&c.organism().blueprint, &original);
        assert_eq!(w.bestiary().individuals().len(), 1);

        let tick = w.tick();
        w.apply(Input {
            tick,
            x: x + 2,
            y,
            tool: Tool::Rain,
        })
        .unwrap();
        let before = w.canonical_bytes().unwrap();
        assert!(matches!(
            shepherd_pull(&mut w, x + 4, y),
            Err(WorldError::TraitRejected(BestiaryError::Unsuitable))
        ));
        assert_eq!(w.canonical_bytes().unwrap(), before);
    }

    #[test]
    fn rune_is_reproducible_one_tile_native_sprout_drizzle_or_quiet_thaw() {
        let (mut w, mut same) = (world(), world());
        for kind in [ChanceKind::Sprout, ChanceKind::Drizzle, ChanceKind::Thaw] {
            let (x, y) = (1..31)
                .flat_map(|y| (1..31).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    chance_kind(SEED, 0, x, y) == kind
                        && w.cell(x, y).is_some_and(|c| {
                            c.material.is_flammable()
                                && !c.burning
                                && c.water_mu == 0
                                && c.ice_mu == 0
                                && c.lava_mu == 0
                                && c.influence_fields[2] == 0
                        })
                })
                .unwrap();
            let before = w.cell(x, y).unwrap();
            let control = w.cell(x + 1, y);
            let r = rune_of_chance(&mut w, x, y).unwrap();
            assert_eq!(r, rune_of_chance(&mut same, x, y).unwrap());
            assert_eq!(r.kind, kind);
            let after = w.cell(x, y).unwrap();
            match kind {
                ChanceKind::Sprout => {
                    assert!(r.changed);
                    assert_eq!(after.influence_fields[2], 425);
                }
                ChanceKind::Drizzle => {
                    assert!(r.changed);
                    assert_eq!(after.water_mu, before.water_mu + 240);
                }
                ChanceKind::Thaw => {
                    assert!(!r.changed);
                    assert_eq!(before, after);
                }
            }
            assert_eq!(w.cell(x + 1, y), control);
            assert_eq!(
                w.canonical_bytes().unwrap(),
                same.canonical_bytes().unwrap()
            );
        }
    }

    #[test]
    fn thaw_warms_real_ice_and_entropy_then_melts_it() {
        let mut w = world();
        let (x, y) = (1..31)
            .flat_map(|y| (1..31).map(move |x| (x, y)))
            .find(|&(x, y)| {
                chance_kind(SEED, 1, x, y) == ChanceKind::Thaw
                    && w.cell(x, y)
                        .is_some_and(|c| c.material.is_solid() && c.lava_mu == 0)
            })
            .unwrap();
        w.apply(Input {
            tick: 0,
            x,
            y,
            tool: Tool::Rain,
        })
        .unwrap();
        for _ in 0..4 {
            powers::apply_shaped(
                &mut w,
                PowerInput {
                    tick: 0,
                    x,
                    y,
                    power: Power::RimeVeil,
                    direction: Direction::North,
                },
                BrushShape::Point,
                0,
                Intensity::Grand,
            )
            .unwrap();
        }
        w.advance().unwrap();
        let ice_before = w.cell(x, y).unwrap().ice_mu;
        assert!(ice_before > 0);
        let r = rune_of_chance(&mut w, x, y).unwrap();
        assert_eq!(
            r,
            ChanceReceipt {
                kind: ChanceKind::Thaw,
                changed: true
            }
        );
        assert_eq!(w.cell(x, y).unwrap().ice_mu, ice_before);
        assert!(w.cell(x, y).unwrap().temp_d10 >= 90);
        w.advance().unwrap();
        assert!(w.cell(x, y).unwrap().ice_mu < ice_before);
    }
}
