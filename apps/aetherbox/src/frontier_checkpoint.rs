//! AFP1 is disposable, paired with exactly one locally authenticated ABJF.
//! A corrupt frame, unsupported owner or mismatched journal falls back to
//! portable replay. No untrusted import is admitted by this module.
use crate::{
    aethermire::Aethermire,
    atlas_projection::AtlasProjection,
    bestiary::Bestiary,
    biome_creep::BiomeCreep,
    calamity_tape::CalamityTape,
    civilizations::{
        freezer::{fields, variants, Reader, Wire},
        Civilizations,
    },
    crop_plots::{CropEvent, CropPlots, CropReceipt},
    era_checkpoint::EraCheckpoint,
    exotics::ExtraFauna,
    field_specimens::FieldSpecimens,
    footbridges::Footbridges,
    ground_checkpoint::{decode_ground, encode_ground},
    industry::{CraftReceipt, Industry, Stores, WorkshopTier},
    journal::Journal,
    nexus_cursor::NexusCursor,
    population::{Population, PopulationReport},
    road_traffic::RoadTraffic,
    runic_patterns::RunicPatterns,
    settlers::{Receipt, ReceiptKind, Settlers},
    skyfronts::{FrontKind, FrontReceipt, Skyfronts},
    staged_presentation_cursors::PresentationCursors,
    tornadoes::Tornadoes,
    AegisGovernor, AegisProfile, CivicRendezvous, FarmhandOrder, HostHardwareLimits, Ruleset,
    World,
};
use eidolith::nexus::crc32_ieee;

pub(crate) const MAX: usize = 32 * 1024 * 1024;
const MAGIC: &[u8; 4] = b"AFP1";

// A portable Dominion replay now uses different land, birth and harvest
// rules from early development snapshots. A valid signature authenticates
// those bytes, but cannot tell us which rules produced them. Record that
// revision before the cursor (where an old reader expects a bounded length).
// AFB1 is an authoritative private anchor with no full journal to replay.
// Never invalidate it through this optional ABJF cache policy.
fn disposable_revision(binding: &[u8]) -> Option<&'static [u8; 4]> {
    // New landscapes have a separate disposable revision. A portable
    // pre-release preview can be replayed even after its terrain changes.
    // Private AFB1 histories remain authoritative, with no invalidation.
    if binding.starts_with(b"ABJF") && matches!(binding.get(14), Some(7..=13)) {
        // WFG2 adds staffed harbor signals. A WFG1 cache must replay its
        // portable commands before these councils can take another turn.
        return Some(b"WFG2");
    }
    // Bit 5 is the Dominion flag in lineage::frontier_flags, in both modes.
    (binding.starts_with(b"ABJF") && binding.get(15).is_some_and(|flags| flags & 0x20 != 0))
        .then_some(b"DOM1")
}

fields!(FarmhandOrder { plot, worker });
fields!(CivicRendezvous {
    source,
    worker,
    last_tick
});
fields!(PopulationReport {
    probed,
    advanced,
    moved,
    fed,
    hunted,
    died
});
fields!(CropReceipt {
    id,
    tick,
    town,
    tile,
    event,
    food
});
variants!(CropEvent{0=>Matured,1=>Abandoned,2=>Failed,3=>Harvested});
fields!(FrontReceipt {
    id,
    kind,
    center,
    changed_cells,
    rain_mu,
    chilled_d10,
    finished
});
variants!(FrontKind{0=>Rain,1=>Snow});
fields!(Receipt {
    id,
    tick,
    culture,
    tile,
    kind
});
variants!(ReceiptKind{0=>Moved,1=>Proposed,2=>Stranded,3=>Hazard,4=>TravelLimit,5=>Cancelled,6=>Registered,7=>RejectedByCiv});
fields!(CraftReceipt {
    town_id,
    tick,
    culture,
    tier,
    spent
});
fields!(Stores { food, wood, stone });
variants!(WorkshopTier{0=>None,1=>Fieldcraft,2=>Stonewright,3=>Kilnworks});

impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        blob(out, self.as_bytes());
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Some(std::str::from_utf8(r.blob(24 * 1024)?).ok()?.to_owned())
    }
}
impl Wire for &'static str {
    fn put(&self, out: &mut Vec<u8>) {
        blob(out, self.as_bytes());
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let s = std::str::from_utf8(r.blob(64)?).ok()?;
        [
            "Terrain lowered",
            "Terrain raised",
            "Water added",
            "Fire kindled",
            "Lava released",
            "fire",
            "flood",
        ]
        .into_iter()
        .find(|&v| v == s)
    }
}

fn blob(out: &mut Vec<u8>, b: &[u8]) {
    (b.len() as u32).put(out);
    out.extend_from_slice(b);
}

pub(crate) fn freeze(w: &World, portable: &[u8]) -> Option<Vec<u8>> {
    if !portable.starts_with(b"ABJF") { return None; }
    freeze_bound(w, portable, Journal::describe(portable).ok()?)
}

// A rolling AFB1 identity is restricted to the externally authenticated
// AFR1 lane. The ordinary cache still requires a complete ABJF above.
pub(crate) fn freeze_bound(
    w: &World, portable: &[u8], info: crate::journal::JournalDescriptor,
) -> Option<Vec<u8>> {
    if !w.is_frontier()
        || w.ruleset() != Ruleset::V020
        || portable.get(15).copied() != Some(w.civilizations.frontier_flags())
        || (info.seed, info.side, info.terminal_tick, info.preset)
            != (w.seed, w.side, w.tick(), w.preset)
        || w.civilizations.frontier_binding() != (w.seed, w.side, w.tick())
    {
        return None;
    }
    let scene = w.calamities.freeze_frontier(w.side, w.tick())?;
    if Industry::from_paid_frontier(&w.craft_receipts, w.tick())? != w.industry {
        return None;
    }
    let mut out = MAGIC.to_vec();
    blob(&mut out, portable);
    if let Some(revision) = disposable_revision(portable) {
        out.extend_from_slice(revision);
    }
    macro_rules! section {
        ($b:expr) => {
            blob(&mut out, &$b)
        };
    }
    macro_rules! optional {
        ($owner:expr) => {
            section!($owner.as_ref().map(|v| v.encode()).unwrap_or_default())
        };
    }
    let cursor = if portable.starts_with(b"AFB1") {
        NexusCursor::capture_private(&w.nexus,w.seed,w.side,w.tick(),w.last_nexus_digest).ok()?
    } else { w.staged_nexus_cursor().ok()? };
    section!(cursor.encode());
    section!(encode_ground(w.side, w.seed, &w.surface, &w.clock).ok()?);
    section!(AtlasProjection::capture(w).ok()?.encode());
    section!(w.civilizations.freeze_frontier()?);
    section!(
        EraCheckpoint::capture(w.tick(), w.age, w.age_cycle, w.age_changes.iter().copied())
            .ok()?
            .encode()
    );
    section!(PresentationCursors::capture(w).ok()?.encode());
    section!(w.bestiary.encode());
    blob(&mut out, w.biome_creep.checkpoint_substrate());
    section!(w.runes.encode());
    section!(w.mire.encode());
    optional!(w.population);
    optional!(w.exotics);
    optional!(w.trails);
    optional!(w.bridges);
    section!(match &w.tornadoes {
        Some(t) => t.checkpoint(w.tornado_receipts.iter().copied()).ok()?,
        None if w.tornado_receipts.is_empty() => Vec::new(),
        _ => return None,
    });
    optional!(w.skyfronts);
    optional!(w.field);
    optional!(w.settlers);
    optional!(w.crops);
    macro_rules! save{($($field:ident),+)=>{$(w.$field.put(&mut out);)+}}
    save!(
        annals,
        previous_animals,
        previous_exotics,
        previous_boats,
        previous_workers,
        charters,
        craft_receipts,
        population_report,
        bridged_caravans,
        skyfront_receipts,
        field_previous,
        farmhands,
        farmhand_history,
        civic_expansion,
        civic_expansion_history,
        realms,
        civic_rendezvous,
        crop_receipts,
        settler_receipts,
        fx,
        fx_serial
    );
    // Pristine owners retain the original AFP1 representation. Older
    // readers reject the extension as trailing data and replay ABJF.
    if !scene.is_empty() {
        blob(&mut out, &scene);
    }
    if out.len() > MAX - 4 {
        return None;
    }
    crc32_ieee(&out).put(&mut out);
    Some(out)
}

pub(crate) fn thaw(portable: &[u8], frame: &[u8]) -> Option<(Journal, World)> {
    if !portable.starts_with(b"ABJF") { return None; }
    let (journal, d) = Journal::parse_for_local_cache(portable).ok()?;
    Some((journal, thaw_bound(portable, frame, d)?))
}

pub(crate) fn thaw_bound(
    portable: &[u8], frame: &[u8], d: crate::journal::JournalDescriptor,
) -> Option<World> {
    let (seed, side, tick) = (d.seed, d.side, d.terminal_tick);
    if !(12..=MAX).contains(&frame.len()) {
        return None;
    }
    let (body, check) = frame.split_at(frame.len() - 4);
    if crc32_ieee(body).to_le_bytes() != check {
        return None;
    }
    let mut r = Reader::new(body);
    if r.take(4)? != MAGIC || r.blob(MAX)? != portable {
        return None;
    }
    if let Some(revision) = disposable_revision(portable) {
        if r.take(revision.len())? != revision {
            return None;
        }
    }
    let rolling=portable.starts_with(b"AFB1");
    let cursor = if rolling {
        NexusCursor::decode_private(r.blob(MAX)?, seed, side, tick).ok()?
    } else { NexusCursor::decode(r.blob(MAX)?, seed, side, tick).ok()? };
    let ground = decode_ground(r.blob(MAX)?, side, seed).ok()?;
    if ground.surface.tick() != tick {
        return None;
    }
    let projection = AtlasProjection::decode(r.blob(MAX)?).ok()?;
    let atlas = projection.restore(seed, side).ok()?;
    let forged = d.preset.is_forged();
    let civilizations = Civilizations::thaw_frontier_for_world(r.blob(MAX)?, forged)?;
    if civilizations.frontier_binding() != (seed, side, tick) || !civilizations.is_frontier()
        || portable.get(15).copied() != Some(civilizations.frontier_flags())
    {
        return None;
    }
    let era = EraCheckpoint::decode(r.blob(MAX)?, tick).ok()?;
    let p = PresentationCursors::decode(r.blob(MAX)?, tick, side).ok()?;
    let bestiary = Bestiary::decode_world(r.blob(MAX)?, seed, side, forged).ok()?;
    let biome_creep = BiomeCreep::decode_substrate(r.blob(MAX)?)?;
    let runes = RunicPatterns::decode(r.blob(MAX)?, &ground.surface).ok()?;
    let mire = Aethermire::decode(r.blob(MAX)?).ok()?;
    macro_rules! maybe {
        ($b:ident,$expr:expr) => {{
            let $b = r.blob(MAX)?;
            if $b.is_empty() {
                None
            } else {
                Some($expr.ok()?)
            }
        }};
    }
    let population = maybe!(b, Population::decode(b, seed, side));
    let exotics = maybe!(b, ExtraFauna::decode(b, seed, side));
    let trails = maybe!(b, RoadTraffic::decode(side, b));
    let bridges = maybe!(b, Footbridges::decode(side, b));
    let (tornadoes, tornado_receipts) =
        match maybe!(b, Tornadoes::restore_checkpoint(b, side, tick)) {
            Some((owner, receipts)) => (Some(owner), receipts),
            None => Default::default(),
        };
    let skyfronts = maybe!(b, Skyfronts::decode(b));
    let field = maybe!(b, FieldSpecimens::decode(b, side, tick));
    let settlers = maybe!(b, Settlers::decode(b, side, tick));
    let crops = maybe!(b, CropPlots::decode(b, side, tick));
    let mut calamities = CalamityTape::new_with_ruleset(side, Ruleset::V020).ok()?;
    calamities.step(tick, |_, _| None);
    let nexus = if rolling { cursor.reopen_private().ok()? } else { cursor.reopen().ok()? };
    let governor = AegisGovernor::new(
        AegisProfile::Balanced,
        HostHardwareLimits::detect(nexus.settings().max_memory_bytes),
    );
    let mut w = World {
        seed,
        side,
        preset: d.preset,
        ruleset: Ruleset::V020,
        nexus,
        last_nexus_digest: cursor.consumed_digest(),
        clock: ground.clock,
        surface: ground.surface,
        atlas,
        paint_overrides: projection.overrides().clone(),
        governor,
        bestiary,
        age: era.power(),
        age_changes: era.history().iter().copied().collect(),
        age_cycle: era.cycle_due(),
        sounds: p.sound_events().iter().copied().collect(),
        next_sound_id: p.next_sound_id(),
        civilizations,
        calamities,
        extinctions: p.extinctions().iter().copied().collect(),
        industry: Industry::frontier(),
        population,
        biome_creep,
        geology: Default::default(),
        exotics,
        runes,
        mire,
        trails,
        bridges,
        tornadoes,
        tornado_receipts,
        skyfronts,
        field,
        settlers,
        crops,
        annals: Wire::get(&mut r)?,
        previous_animals: Wire::get(&mut r)?,
        previous_exotics: Wire::get(&mut r)?,
        previous_boats: Wire::get(&mut r)?,
        previous_workers: Wire::get(&mut r)?,
        charters: Wire::get(&mut r)?,
        craft_receipts: Wire::get(&mut r)?,
        population_report: Wire::get(&mut r)?,
        bridged_caravans: Wire::get(&mut r)?,
        skyfront_receipts: Wire::get(&mut r)?,
        field_previous: Wire::get(&mut r)?,
        farmhands: Wire::get(&mut r)?,
        farmhand_history: Wire::get(&mut r)?,
        civic_expansion: Wire::get(&mut r)?,
        civic_expansion_history: Wire::get(&mut r)?,
        realms: Wire::get(&mut r)?,
        civic_rendezvous: Wire::get(&mut r)?,
        crop_receipts: Wire::get(&mut r)?,
        settler_receipts: Wire::get(&mut r)?,
        fx: Wire::get(&mut r)?,
        fx_serial: Wire::get(&mut r)?,
    };
    if !r.finished() {
        let scene = r.blob(crate::calamities::MAX_SCENE_BYTES)?;
        w.calamities = CalamityTape::thaw_frontier(scene, side, tick)?;
    }
    if !r.finished() || w.tick() != tick {
        return None;
    }
    w.industry = Industry::from_paid_frontier(&w.craft_receipts, tick)?;
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::Command,
        local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
        Preset,
    };
    use std::time::Instant;

    fn check(w: &World, j: &Journal) {
        let bytes = j.encode();
        let start = Instant::now();
        let frame = capture_local_payload(w, j).unwrap();
        let save = start.elapsed();
        assert!(reopen_local_payload(&bytes, &frame, |_, _| false).is_err());
        let start = Instant::now();
        let (mut restored, mut after) = reopen_local_payload(&bytes, &frame, |_, _| true).unwrap();
        let restore = start.elapsed();
        eprintln!(
            "Frontier side={} tick={} bytes={} freeze_us={} thaw_us={}",
            w.side,
            w.tick(),
            frame.len(),
            save.as_micros(),
            restore.as_micros()
        );
        assert_eq!(w.families(), after.families());
        assert!(w.canonical_bytes().unwrap() == after.canonical_bytes().unwrap());
        assert!(capture_local_payload(&after, &restored).unwrap() == frame);
        let (mut replay, mut control) = Journal::reopen(&bytes).unwrap();
        for _ in 0..3 {
            restored.advance(&mut after).unwrap();
            replay.advance(&mut control).unwrap();
            assert_eq!(restored.encode(), replay.encode());
            assert!(control.canonical_bytes().unwrap() == after.canonical_bytes().unwrap());
            assert!(
                capture_local_payload(&control, &replay).unwrap()
                    == capture_local_payload(&after, &restored).unwrap()
            );
        }
        let mut bad = frame;
        bad[9] ^= 1;
        assert!(reopen_local_payload(&bytes, &bad, |_, _| true).is_err());
    }
    #[test]
    fn frontier_checkpoint_matches_uninterrupted_world() {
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
        for tick in 0..=160 {
            if matches!(tick, 0 | 8 | 64 | 160) {
                w.take_sound_events();
                check(&w, &j);
            }
            if tick < 160 {
                j.advance(&mut w).unwrap();
            }
        }
    }
}
