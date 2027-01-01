//! Repeatable playable Bestiary Sanctuary scenario built strictly through
//! ordinary portable `ABJ8` commands (`Ruleset::V020`).
//!
//! # Manual Player Steps
//! 1. Launch or open seed `6209`, preset `Box World`, size `64x64`, `V020` ruleset.
//! 2. Inspect the three contrasting habitats in the central sanctuary (`x: 16..48, y: 16..44`):
//!    - **West (Woodland Grove, x=17..26, y=20..30)**: two adult `VerdantStag`s plus a bred
//!      `Hatchling` fawn beside rich woodland forage. Step time to watch the fawn grow and
//!      hungry stags move toward higher-vegetation tiles and graze.
//!    - **Center-South (Shore & Cove, x=26..37, y=31..40)**: temperate open water bordered by
//!      sand with two adult `AbyssShoal`s plus a bred `Hatchling` fry. Step time to watch them
//!      swim strictly inside viable water and avoid dry land or ice.
//!    - **East (Volcanic Basalt Ridge, x=36..47, y=20..31)**: warm rubble/stone shelf heated
//!      by a nearby `MagmaVent` edge, holding two adult `CrystalGrazer`s, a bred `Hatchling`
//!      crystal bud, and a volcanic `CinderShell` exotic.
//! 3. Zoom out (`Fit`) and zoom close (`pinch` or `zoom_at`) over each habitat to inspect
//!    silhouette differences across families, idle breathing/fin beats, two-phase locomotion,
//!    persistent facing flips, and adult vs young/elder morphology.
//! 4. Cast `Rain` or `Frost` along one edge of the volcanic ridge and step ticks to watch
//!    `CinderShell` and `CrystalGrazer` migrate toward the warmer mineral side.
//! 5. Save and reopen (`ABJ8`): confirm every named actor ID, species, lineage, life stage,
//!    position, and vital survives identically and produces the same continuation.

use crate::{
    bestiary::Kind,
    exotics::Recipe,
    journal::{Brush, Command, Journal, JournalError, Receipt},
    powers::{BrushShape, Intensity},
    Preset, Ruleset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

pub const SEED: u64 = 6209;
pub const SIDE: u16 = 64;
pub const PRESET: Preset = Preset::BoxWorld;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SanctuaryRoster {
    pub stag_adults: [u64; 2],
    pub stag_young: u64,
    pub shoal_adults: [u64; 2],
    pub shoal_young: u64,
    pub crystal_adults: [u64; 2],
    pub crystal_young: u64,
    pub cinder_shell: u32,
}

/// Build the paused Bestiary Sanctuary scenario purely via portable journal commands.
pub fn prepare() -> Result<(Journal, World, SanctuaryRoster), JournalError> {
    let mut j = Journal::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020)?;
    let mut w = World::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020)?;

    // 1. Woodland Grove (West: x=17..=26, y=20..=30) with rich vegetation beside sparse soil.
    for y in 20..=30u16 {
        for x in 17..=26u16 {
            let mat = if x >= 22 && (22..=28).contains(&y) {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Soil
            };
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(mat),
                },
            )?;
            if x >= 23 && (22..=28).contains(&y) {
                j.commit(
                    &mut w,
                    Command::Terrain {
                        x,
                        y,
                        tool: Tool::Bloom,
                    },
                )?;
            }
        }
    }

    // 2. Shore & Cove (Center-South: x=26..=37, y=31..=40) with sandy rim and deep clear water.
    for y in 31..=40u16 {
        for x in 26..=37u16 {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Sand),
                },
            )?;
            if (28..=35).contains(&x) && (33..=38).contains(&y) {
                for _ in 0..8 {
                    if w.cell(x, y).is_some_and(|c| c.water_mu >= 280) {
                        break;
                    }
                    j.commit(
                        &mut w,
                        Command::Terrain {
                            x,
                            y,
                            tool: Tool::Rain,
                        },
                    )?;
                }
            }
        }
    }

    // 3. Volcanic Basalt Ridge (East: x=36..=47, y=20..=31) warmed by Cinderwash + MagmaVent.
    for y in 20..=31u16 {
        for x in 36..=47u16 {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Stone),
                },
            )?;
        }
    }
    for y in 24..=26u16 {
        for x in 42..=44u16 {
            j.commit(
                &mut w,
                Command::Biome {
                    x,
                    y,
                    profile: crate::biome_brush::Profile::Cinderwash,
                },
            )?;
        }
    }
    j.commit(
        &mut w,
        Command::MagmaVent {
            x: 45,
            y: 25,
            brush: Brush {
                shape: BrushShape::Disk,
                radius: 1,
                intensity: Intensity::Steady,
            },
        },
    )?;

    let Receipt::Spawn(stag_a) = j.commit(
        &mut w,
        Command::Spawn {
            x: 20,
            y: 24,
            kind: Kind::VerdantStag,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Spawn(stag_b) = j.commit(
        &mut w,
        Command::Spawn {
            x: 21,
            y: 24,
            kind: Kind::VerdantStag,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Breed(stag_young) = j.commit(
        &mut w,
        Command::Breed {
            x: 21,
            y: 25,
            parent_a: stag_a,
            parent_b: stag_b,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };

    let Receipt::Spawn(shoal_a) = j.commit(
        &mut w,
        Command::Spawn {
            x: 30,
            y: 35,
            kind: Kind::AbyssShoal,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Spawn(shoal_b) = j.commit(
        &mut w,
        Command::Spawn {
            x: 31,
            y: 35,
            kind: Kind::AbyssShoal,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Breed(shoal_young) = j.commit(
        &mut w,
        Command::Breed {
            x: 31,
            y: 36,
            parent_a: shoal_a,
            parent_b: shoal_b,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };

    let Receipt::Spawn(crystal_a) = j.commit(
        &mut w,
        Command::Spawn {
            x: 39,
            y: 25,
            kind: Kind::CrystalGrazer,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Spawn(crystal_b) = j.commit(
        &mut w,
        Command::Spawn {
            x: 40,
            y: 25,
            kind: Kind::CrystalGrazer,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };
    let Receipt::Breed(crystal_young) = j.commit(
        &mut w,
        Command::Breed {
            x: 40,
            y: 26,
            parent_a: crystal_a,
            parent_b: crystal_b,
        },
    )?
    else {
        return Err(JournalError::CommandRejected);
    };

    // Find the warmest dry cooled-volcanic rubble/stone cell on the Cinderwash shelf for CinderShell.
    let cinder_site = (36u16..=47)
        .flat_map(|y| (20u16..=31).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            w.cell(x, y).is_some_and(|c| Recipe::CinderShell.admits(c))
                && w.bestiary()
                    .individuals()
                    .all(|a| (a.x, a.y) != (x, y))
        })
        .max_by_key(|&(x, y)| {
            let t = w.cell(x, y).map_or(0, |c| c.temp_d10);
            (t, std::cmp::Reverse(x.abs_diff(43) + y.abs_diff(25)))
        })
        .unwrap_or((43, 25));
    let Receipt::ExoticSpawned(cinder_shell) = j.commit(
        &mut w,
        Command::SpawnExotic {
            recipe: Recipe::CinderShell,
            x: cinder_site.0,
            y: cinder_site.1,
        },
    ).unwrap_or_else(|e| panic!("cinder_shell spawn failed at {cinder_site:?} cell={:?}: {e:?}", w.cell(cinder_site.0, cinder_site.1)))
    else {
        return Err(JournalError::CommandRejected);
    };

    Ok((
        j,
        w,
        SanctuaryRoster {
            stag_adults: [stag_a, stag_b],
            stag_young,
            shoal_adults: [shoal_a, shoal_b],
            shoal_young,
            crystal_adults: [crystal_a, crystal_b],
            crystal_young,
            cinder_shell,
        },
    ))
}
