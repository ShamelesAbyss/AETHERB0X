//! Optional paused Three Hearths living-civilizations scenario, built
//! entirely from ordinary accepted ABJ commands. Grants no free stock and
//! fabricates no Chronicle events.
use crate::{
    calamities::CalamityKind,
    civilizations::Culture,
    journal::{Command, Journal, JournalError, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

pub const SEED: u64 = 7433;
pub const SIDE: u16 = 64;
pub const PRESET: Preset = Preset::BoxWorld;
pub const VERDANT_HOME: (u16, u16) = (20, 32);
pub const STONEKIN_HOME: (u16, u16) = (20, 24);
pub const EMBERBORN_HOME: (u16, u16) = (27, 32);
pub const VERDANT_TOWN: u32 = 1;
pub const STONEKIN_TOWN: u32 = 2;
pub const EMBERBORN_TOWN: u32 = 3;
pub const CALAMITY_SITE: (u16, u16) = (36, 32);
pub const MAX_SETUP_TICK: u64 = 64;

#[derive(Debug)]
pub enum ThreeHearthsError {
    Journal(JournalError),
    UnexpectedReceipt,
    MissingTown,
    MissingCalamity,
}
impl std::fmt::Display for ThreeHearthsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Three Hearths setup: {self:?}")
    }
}
impl std::error::Error for ThreeHearthsError {}
impl From<JournalError> for ThreeHearthsError {
    fn from(value: JournalError) -> Self {
        Self::Journal(value)
    }
}

fn edit(
    j: &mut Journal,
    w: &mut World,
    (x, y): (u16, u16),
    tool: Tool,
) -> Result<(), ThreeHearthsError> {
    if j.commit(w, Command::Terrain { x, y, tool })? != Receipt::Terrain {
        return Err(ThreeHearthsError::UnexpectedReceipt);
    }
    Ok(())
}

fn found(
    j: &mut Journal,
    w: &mut World,
    (x, y): (u16, u16),
    culture: Culture,
    expected_id: u32,
) -> Result<(), ThreeHearthsError> {
    if j.commit(w, Command::Found { x, y, culture })? != Receipt::Found(expected_id) {
        return Err(ThreeHearthsError::UnexpectedReceipt);
    }
    Ok(())
}

/// Assemble the paused Three Hearths scenario using only public accepted
/// journal commands. All resources come from worker gathering; the strait and
/// active Flintskitter encounter are ready for live observation or player play.
pub fn prepare() -> Result<(Journal, World), ThreeHearthsError> {
    let mut j = Journal::new_with_ruleset(SEED, PRESET, SIDE, crate::Ruleset::V020)?;
    let mut w = World::new_with_ruleset(SEED, PRESET, SIDE, crate::Ruleset::V020)
        .map_err(JournalError::from)?;

    // Elevate the three settlement sites so harbors and foundations stay dry.
    for tile in [VERDANT_HOME, STONEKIN_HOME, EMBERBORN_HOME] {
        for _ in 0..3 {
            edit(&mut j, &mut w, tile, Tool::Raise)?;
        }
    }

    // Western timberland around Verdant Harbor (wood-rich culture) plus a small
    // natural stone outcrop so residents can gather both wood and stone on Play.
    for y in 29..=35 {
        for x in 17..=20 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber))?;
        }
    }
    for y in 31..=33 {
        for x in 17..=19 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone))?;
        }
    }

    // Northern highland quarry around Stonekin Citadel (stone-rich culture) plus
    // a small natural timber grove for real paid expansion.
    for y in 21..=26 {
        for x in 18..=22 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone))?;
        }
    }
    for y in 25..=26 {
        for x in 18..=19 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber))?;
        }
    }

    // Dry road corridor linking Verdant and Stonekin for land caravans.
    for y in 25..=31 {
        edit(&mut j, &mut w, (20, y), Tool::Paint(EntropyMaterial::Soil))?;
    }

    // Eastern rocky shore for Emberborn Bastion (scarce forage creates real
    // pressure) with a small timber patch so Emberborn can legitimately fortify.
    for y in 29..=35 {
        for x in 27..=31 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone))?;
        }
    }
    for y in 29..=30 {
        for x in 28..=29 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber))?;
        }
    }

    // Keep the Flintskitter frontier solid and dry for swept chain motion.
    for y in 30..=34 {
        for x in 34..=38 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Soil))?;
        }
    }

    // Found all three distinct cultures.
    found(&mut j, &mut w, VERDANT_HOME, Culture::Verdant, VERDANT_TOWN)?;
    found(&mut j, &mut w, STONEKIN_HOME, Culture::Stonekin, STONEKIN_TOWN)?;
    found(
        &mut j,
        &mut w,
        EMBERBORN_HOME,
        Culture::Emberborn,
        EMBERBORN_TOWN,
    )?;

    // Let real workers gather, patrol, and build early experience before opening
    // the strait. No treasury values or diplomatic treaties are injected.
    for _ in 0..8 {
        j.advance(&mut w)?;
    }

    // Carve and flood the navigable strait between Verdant (20,32) and Emberborn (27,32).
    for x in 21..=26 {
        for _ in 0..4 {
            edit(&mut j, &mut w, (x, 32), Tool::Lower)?;
        }
        for _ in 0..5 {
            edit(&mut j, &mut w, (x, 32), Tool::Rain)?;
        }
    }

    // Summon an articulated Flintskitter (7-segment chain + destructible parts)
    // on the eastern frontier beyond Emberborn's harbor.
    if !matches!(
        j.commit(
            &mut w,
            Command::Summon {
                kind: CalamityKind::Flintskitter,
                x: CALAMITY_SITE.0,
                y: CALAMITY_SITE.1,
            },
        )?,
        Receipt::Summoned(_)
    ) {
        return Err(ThreeHearthsError::MissingCalamity);
    }

    if w.civilizations().towns().len() != 3 {
        return Err(ThreeHearthsError::MissingTown);
    }
    w.take_sound_events();
    Ok((j, w))
}
