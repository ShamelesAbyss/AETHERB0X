//! Read-only scene observation and bounded ORACLE evidence. Presentation
//! metrics stay unavailable without observations from the device itself.
use crate::{
    bestiary::Kind,
    calamities::{Receipt, ReceiptKind},
    civilizations::{
        AccordEvent, AccordEventKind, CaravanEvent, CaravanEventKind, Cargo, EventKind,
        LeadershipEvent, MaritimeEvent, MaritimeKind, VoyagePurpose,
    },
    powers::Age,
    tornadoes::{EndReason, StormReceipt},
    AgeChange, World,
};
use eidolith::boss_engine::BossActionState;
use eidolith::oracle::{MetricValue, OracleFlightRecorder, OracleTickRecord};
use std::{
    collections::VecDeque,
    fmt::{self, Write},
};

const ROWS: usize = 64;
const HISTORY: usize = 24;
const TERRAIN_SIDE: usize = 16;
const MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportError {
    pub required: usize,
    pub limit: usize,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "observatory needs {} bytes; export limit is {}",
            self.required, self.limit
        )
    }
}
impl std::error::Error for ExportError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub tick: u64,
    pub side: u16,
    pub towns: usize,
    pub residents: usize,
    pub creatures: usize,
    pub regular_creatures: usize,
    pub exotic_creatures: usize,
    pub colony_creatures: usize,
    pub field_creatures: usize,
    pub age: Age,
    pub active_voyages: usize,
    pub active_raids: usize,
    pub active_calamities: usize,
    pub terrain_samples: usize,
    pub wet_samples: usize,
    pub fire_samples: usize,
    pub lava_samples: usize,
    pub vegetation_samples: usize,
    /// Visual/evidence fingerprint, not a full world/save hash.
    pub observation_hash: u64,
}

pub fn scene(world: &World) -> Scene {
    let civ = world.civilizations();
    let creatures = world.bestiary().individuals();
    let regular = creatures.len();
    let exotic = world.exotics().map_or(0, |r| r.individuals().len());
    let colony = world.population().map_or(0, |p| p.len());
    let field = world.field().map_or(0, |r| r.individuals().len());
    let raids = civ
        .voyages()
        .iter()
        .filter(|v| v.purpose == VoyagePurpose::Raid)
        .count();
    let mut s = Scene {
        tick: world.tick(),
        side: world.side(),
        towns: civ.towns().iter().filter(|t| t.residents > 0).count(),
        residents: civ.workers().len(),
        creatures: regular + exotic + colony + field,
        regular_creatures: regular,
        exotic_creatures: exotic,
        colony_creatures: colony,
        field_creatures: field,
        age: world.age(),
        active_voyages: civ.voyages().len(),
        active_raids: raids,
        active_calamities: world
            .calamities()
            .encounters()
            .iter()
            .filter(|e| e.boss.action_state != BossActionState::Defeated)
            .count(),
        terrain_samples: 0,
        wet_samples: 0,
        fire_samples: 0,
        lava_samples: 0,
        vegetation_samples: 0,
        observation_hash: 0,
    };
    let mut h = 0xcbf29ce484222325u64;
    let mut mix = |v: u64| {
        h = (h ^ v).wrapping_mul(0x100000001b3);
    };
    mix(s.tick);
    mix(u64::from(s.side));
    mix(civ.state_hash());
    mix(s.age as u64);
    mix(world.calamities().state_hash());
    for &(tick, kind) in world.extinction_events() {
        mix(tick);
        mix(kind as u64);
    }
    for e in creatures {
        mix(e.id);
        mix(e.kind as u64);
        mix(u64::from(e.x));
        mix(u64::from(e.y));
    }
    if let Some(registry) = world.exotics() {
        for specimen in registry.individuals() {
            mix(0xe700_0000 | u64::from(specimen.id));
            mix(specimen.recipe as u64);
            mix(u64::from(specimen.x));
            mix(u64::from(specimen.y));
        }
    }
    if let Some(p) = world.population() {
        mix(0xc010_0000 | colony as u64);
        let stride = (p.assigned_rows().saturating_add(15) / 16).max(1);
        for row in (0..p.assigned_rows()).step_by(stride) {
            if let Some(actor) = p.actor(row as u32 + 1) {
                mix(u64::from(actor.id));
                mix(u64::from(actor.x));
                mix(u64::from(actor.y));
                mix(u64::from(actor.health));
            }
        }
    }
    let bins = usize::from(s.side).min(TERRAIN_SIDE);
    for row in 0..bins {
        let y = ((2 * row + 1) * usize::from(s.side) / (2 * bins)) as u16;
        for col in 0..bins {
            let x = ((2 * col + 1) * usize::from(s.side) / (2 * bins)) as u16;
            if let Some(c) = world.cell(x, y) {
                s.terrain_samples += 1;
                s.wet_samples += usize::from(c.water_mu > 0);
                s.fire_samples += usize::from(c.burning);
                s.lava_samples += usize::from(c.lava_mu > 0);
                s.vegetation_samples += usize::from(c.vegetation_mu > 0);
                for val in [
                    u64::from(c.material as u8),
                    c.elevation_cm as u64,
                    c.water_mu.into(),
                    c.lava_mu.into(),
                    c.vegetation_mu.into(),
                    u64::from(c.burning),
                ] {
                    mix(val);
                }
            }
        }
    }
    s.observation_hash = h;
    s
}

fn label(e: EventKind) -> &'static str {
    match e {
        EventKind::Founded => "founded",
        EventKind::Birth => "birth",
        EventKind::House => "house",
        EventKind::Trade => "trade",
        EventKind::War => "war",
        EventKind::Truce => "truce",
        EventKind::Strike => "strike",
        EventKind::Lost => "lost",
    }
}

#[derive(Clone, Copy)]
enum TimelineEvent {
    Civic(crate::civilizations::Event),
    Maritime(MaritimeEvent),
    Caravan(CaravanEvent),
    Tornado(StormReceipt),
    Calamity(Receipt),
    Extinction(u64, Kind),
    Age(AgeChange),
    Leadership(LeadershipEvent),
    Accord(AccordEvent),
    Charter(crate::settlers::Receipt, Option<u32>),
    Crop(crate::crop_plots::CropReceipt),
    Front(u64, crate::skyfronts::FrontReceipt),
}
impl TimelineEvent {
    fn tick(self) -> u64 {
        match self {
            Self::Civic(e) => e.tick,
            Self::Maritime(e) => e.tick,
            Self::Caravan(e) => e.tick,
            Self::Tornado(e) => e.tick,
            Self::Calamity(e) => e.tick,
            Self::Extinction(t, _) => t,
            Self::Age(e) => e.tick,
            Self::Leadership(e) => e.tick,
            Self::Accord(e) => e.tick,
            Self::Charter(e, _) => e.tick,
            Self::Crop(e) => e.tick,
            Self::Front(t, _) => t,
        }
    }
    fn source(self) -> &'static str {
        match self {
            Self::Civic(_) => "civilization",
            Self::Maritime(_) => "maritime",
            Self::Caravan(_) => "caravans",
            Self::Tornado(_) => "tornadoes",
            Self::Calamity(_) => "calamity",
            Self::Extinction(..) => "ethelia_bestiary",
            Self::Age(_) => "ages",
            Self::Leadership(_) => "leadership",
            Self::Accord(_) => "diplomacy",
            Self::Charter(..) => "settlers",
            Self::Crop(_) => "crops",
            Self::Front(..) => "skyfronts",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Age(_) => "age_changed",
            Self::Leadership(e) if e.next.is_none() => "leader_vacant",
            Self::Leadership(e) if e.previous.is_none() => "leader_appointed",
            Self::Leadership(_) => "leader_succeeded",
            Self::Accord(e) => match e.kind {
                AccordEventKind::TruceDecreed => "truce_decreed",
                AccordEventKind::AllianceDecreed => "alliance_decreed",
                AccordEventKind::AllianceDissolved => "alliance_dissolved",
                AccordEventKind::TruceExpired => "truce_expired",
                AccordEventKind::AlliedAid => "allied_aid",
            },
            Self::Front(_, e) => match e.kind {
                crate::skyfronts::FrontKind::Rain => "rain_front_pulse",
                crate::skyfronts::FrontKind::Snow => "snow_front_pulse",
            },
            Self::Crop(e) => match e.event {
                crate::crop_plots::CropEvent::Matured => "crop_matured",
                crate::crop_plots::CropEvent::Abandoned => "crop_abandoned",
                crate::crop_plots::CropEvent::Failed => "crop_failed",
                crate::crop_plots::CropEvent::Harvested => "crop_harvested",
            },
            Self::Charter(e, _) => match e.kind {
                crate::settlers::ReceiptKind::Moved => "charter_moved",
                crate::settlers::ReceiptKind::Proposed => "charter_proposed",
                crate::settlers::ReceiptKind::Stranded => "charter_stranded",
                crate::settlers::ReceiptKind::Hazard => "charter_hazard",
                crate::settlers::ReceiptKind::TravelLimit => "charter_travel_limit",
                crate::settlers::ReceiptKind::Cancelled => "charter_cancelled",
                crate::settlers::ReceiptKind::Registered => "charter_registered",
                crate::settlers::ReceiptKind::RejectedByCiv => "charter_declined",
            },
            Self::Civic(e) => label(e.kind),
            Self::Tornado(e) => match e.pulse.end {
                Some(EndReason::Boundary) => "tornado_boundary",
                Some(EndReason::Spent) => "tornado_spent",
                None => "tornado_pulse",
            },
            Self::Caravan(e) => match e.kind {
                CaravanEventKind::Launched => "caravan_launched",
                CaravanEventKind::Blocked => "caravan_blocked",
                CaravanEventKind::TurningBack => "caravan_turning_back",
                CaravanEventKind::Exchanged => "caravan_exchanged",
                CaravanEventKind::Refunded => "caravan_refunded",
                CaravanEventKind::Returned => "caravan_returned",
                CaravanEventKind::CrewUnavailable => "caravan_crew_unavailable",
            },
            Self::Maritime(e) => match (e.purpose, e.kind) {
                (VoyagePurpose::Migration, MaritimeKind::Launched) => "voyage_launched",
                (VoyagePurpose::Raid, MaritimeKind::Launched) => "raid_launched",
                (VoyagePurpose::Siege, MaritimeKind::Launched) => "siege_launched",
                (VoyagePurpose::Migration, MaritimeKind::Blocked) => "voyage_blocked",
                (VoyagePurpose::Raid, MaritimeKind::Blocked) => "raid_blocked",
                (VoyagePurpose::Siege, MaritimeKind::Blocked) => "siege_blocked",
                (VoyagePurpose::Migration, MaritimeKind::TurningBack) => "voyage_turning_back",
                (VoyagePurpose::Raid, MaritimeKind::TurningBack) => "raid_turning_back",
                (VoyagePurpose::Siege, MaritimeKind::TurningBack) => "siege_turning_back",
                (VoyagePurpose::Migration, MaritimeKind::Arrived) => "voyage_arrived",
                (VoyagePurpose::Raid, MaritimeKind::Arrived) => "raid_arrived",
                (VoyagePurpose::Siege, MaritimeKind::Arrived) => "siege_arrived",
                (VoyagePurpose::Migration, MaritimeKind::Returned) => "voyage_returned",
                (VoyagePurpose::Raid, MaritimeKind::Returned) => "raid_returned",
                (VoyagePurpose::Siege, MaritimeKind::Returned) => "siege_returned",
                (VoyagePurpose::Supply, MaritimeKind::Launched) => "supply_launched",
                (VoyagePurpose::Supply, MaritimeKind::Blocked) => "supply_blocked",
                (VoyagePurpose::Supply, MaritimeKind::TurningBack) => "supply_turning_back",
                (VoyagePurpose::Supply, MaritimeKind::Arrived) => "supply_landing",
                (VoyagePurpose::Supply, MaritimeKind::Returned) => "supply_returned",
                (_, MaritimeKind::Delivered) => "supply_delivered",
                (_, MaritimeKind::Reclaimed) => "supply_reclaimed",
                (_, MaritimeKind::FortBreached) => "siege_fort_breached",
                (_, MaritimeKind::Lost) => "voyage_lost",
            },
            Self::Calamity(e) => match e.kind {
                ReceiptKind::Summoned => "calamity_summoned",
                ReceiptKind::Telegraph { .. } => "calamity_telegraph",
                ReceiptKind::Pattern { .. } => "calamity_pattern",
                ReceiptKind::Opening { .. } => "calamity_opening",
                ReceiptKind::Phase { .. } => "calamity_phase",
                ReceiptKind::PartBroken { .. } => "calamity_part_broken",
                ReceiptKind::Ward { .. } => "calamity_ward",
                ReceiptKind::TerrainContact { .. } => "projectile_terrain_contact",
                ReceiptKind::DefenderHit { .. } => "calamity_defender_hit",
                ReceiptKind::Defeated => "calamity_defeated",
            },
            Self::Extinction(..) => "local_extinction",
        }
    }
    fn json(self, out: &mut String) {
        let _ = write!(
            out,
            "{{\"tick\":{},\"source\":\"{}\",\"kind\":\"{}\"",
            self.tick(),
            self.source(),
            self.label()
        );
        match self {
            Self::Age(e) => {
                let _ = write!(
                    out,
                    ",\"from_age\":\"{}\",\"to_age\":\"{}\"",
                    e.previous.name(),
                    e.next.name()
                );
            }
            Self::Leadership(e) => {
                let _ = write!(
                    out,
                    ",\"town\":{},\"previous_worker\":{},\"next_worker\":{}",
                    e.town,
                    e.previous.map_or_else(|| "null".into(), |n| n.to_string()),
                    e.next.map_or_else(|| "null".into(), |n| n.to_string())
                );
            }
            Self::Accord(e) => {
                let _ = write!(
                    out,
                    ",\"town_a\":{},\"town_b\":{},\"value\":{}",
                    e.a, e.b, e.value
                );
            }
            Self::Front(_, e) => {
                let _=write!(out,",\"front\":{},\"center\":[{},{}],\"affected\":{},\"rain_mu\":{},\"chill_d10\":{},\"finished\":{}",e.id,e.center.0,e.center.1,e.changed_cells,e.rain_mu,e.chilled_d10,e.finished);
            }
            Self::Crop(e) => {
                let _ = write!(
                    out,
                    ",\"plot\":\"{:016x}\",\"town\":{},\"site\":[{},{}],\"food_credited\":{}",
                    e.id, e.town, e.tile.0, e.tile.1, e.food
                );
            }
            Self::Charter(e, town) => {
                let _ = write!(
                    out,
                    ",\"charter\":\"{:016x}\",\"culture\":\"{}\",\"site\":[{},{}],\"town\":{}",
                    e.id,
                    e.culture.name(),
                    e.tile.0,
                    e.tile.1,
                    town.map_or_else(|| "null".into(), |id| id.to_string())
                );
            }
            Self::Civic(e) => {
                let _ = write!(
                    out,
                    ",\"town\":{},\"other\":{},\"value\":{}",
                    e.town, e.other, e.value
                );
            }
            Self::Tornado(e) => {
                let _ = write!(
                    out,
                    ",\"storm\":{},\"tile\":[{},{}],\"spin\":\"{}\",\"radius\":{},\"moved\":{},\"stopped\":{},\"damaged_cells\":{},\"vegetation_lost\":{},\"fuel_lost\":{}",
                    e.pulse.id, e.pulse.center.0, e.pulse.center.1, spin_label(e.pulse.spin),
                    e.pulse.radius, e.impact.moved, e.impact.stopped, e.impact.damaged_cells,
                    e.impact.vegetation_lost, e.impact.fuel_lost
                );
            }
            Self::Caravan(e) => {
                let _ = write!(
                    out,
                    ",\"caravan\":{},\"origin\":{},\"destination\":{},\"crew\":{},\"tile\":[{},{}],\"cargo\":\"{}\",\"units\":{}",
                    e.id,e.origin,e.destination,e.crew,e.position.0,e.position.1,cargo_label(e.cargo),e.units
                );
            }
            Self::Maritime(e) => {
                let _ = write!(
                    out,
                    ",\"origin\":{},\"destination\":{},\"passenger\":{},\"cargo_food\":{}",
                    e.origin, e.destination, e.passenger, e.cargo_food
                );
            }
            Self::Extinction(_, kind) => {
                let _ = write!(
                    out,
                    ",\"creature_kind\":\"{}\",\"scope\":\"local_realm\"",
                    kind.label()
                );
            }
            Self::Calamity(e) => {
                if e.boss == 0 {
                    out.push_str(",\"boss\":null");
                } else {
                    let _ = write!(out, ",\"boss\":{}", e.boss);
                }
                match e.kind {
                    ReceiptKind::Telegraph { attack, ticks } => {
                        let _ = write!(out, ",\"attack\":{attack},\"ticks\":{ticks}");
                    }
                    ReceiptKind::Pattern { count } => {
                        let _ = write!(out, ",\"projectile_count\":{count}");
                    }
                    ReceiptKind::Opening { ticks } => {
                        let _ = write!(out, ",\"ticks\":{ticks}");
                    }
                    ReceiptKind::Phase { phase } => {
                        let _ = write!(out, ",\"phase\":{phase}");
                    }
                    ReceiptKind::PartBroken {
                        part,
                        disabled_mask,
                    } => {
                        let _ = write!(
                            out,
                            ",\"part\":{part},\"disabled_attack_mask\":{disabled_mask}"
                        );
                    }
                    ReceiptKind::Ward {
                        part,
                        damage_tenths,
                    } => {
                        let _ = write!(out, ",\"part\":{part},\"damage_tenths\":{damage_tenths}");
                    }
                    ReceiptKind::TerrainContact { projectile, x, y } => {
                        let _ = write!(
                            out,
                            ",\"projectile\":{},\"x\":{x},\"y\":{y}",
                            projectile as u8
                        );
                    }
                    ReceiptKind::DefenderHit {
                        worker_id,
                        damage_tenths,
                    } => {
                        let _ = write!(
                            out,
                            ",\"worker\":{worker_id},\"damage_tenths\":{damage_tenths}"
                        );
                    }
                    ReceiptKind::Summoned | ReceiptKind::Defeated => {}
                }
            }
        }
        out.push('}');
    }
    fn text(self, out: &mut String) {
        let _ = write!(
            out,
            "tick {} | {} | {}",
            self.tick(),
            self.source(),
            self.label()
        );
        match self {
            Self::Age(e) => {
                let _ = write!(out, " | {} to {}", e.previous.name(), e.next.name());
            }
            Self::Leadership(e) => {
                let _ = write!(
                    out,
                    " | town {} | previous {:?} | next {:?}",
                    e.town, e.previous, e.next
                );
            }
            Self::Accord(e) => {
                let _ = write!(out, " | towns {} and {} | value {}", e.a, e.b, e.value);
            }
            Self::Front(_, e) => {
                let _ = write!(
                    out,
                    " | front {} | tile {},{} | water {} | chill {}",
                    e.id, e.center.0, e.center.1, e.rain_mu, e.chilled_d10
                );
            }
            Self::Crop(e) => {
                let _ = write!(
                    out,
                    " | town {} | tile {},{} | food credited {}",
                    e.town, e.tile.0, e.tile.1, e.food
                );
            }
            Self::Charter(e, town) => {
                let _ = write!(
                    out,
                    " | {} charter {:016x} | tile {},{}",
                    e.culture.name(),
                    e.id,
                    e.tile.0,
                    e.tile.1
                );
                if let Some(id) = town {
                    let _ = write!(out, " | town {id}");
                }
            }
            Self::Civic(e) => {
                if e.kind == EventKind::War {
                    if let Some(cause) = crate::civilizations::DisputeCause::from_code(e.value) {
                        let _ = write!(
                            out,
                            " | town {} | other {} | cause {}",
                            e.town,
                            e.other,
                            cause.label()
                        );
                    } else {
                        let _ = write!(
                            out,
                            " | town {} | other {} | value {}",
                            e.town, e.other, e.value
                        );
                    }
                } else {
                    let _ = write!(
                        out,
                        " | town {} | other {} | value {}",
                        e.town, e.other, e.value
                    );
                }
            }
            Self::Tornado(e) => {
                let _ = write!(
                    out,
                    " | storm {} | tile {},{} | {} radius {} | moved {} | stopped {} | damaged cells {} | vegetation lost {} | fuel lost {}",
                    e.pulse.id, e.pulse.center.0, e.pulse.center.1, spin_label(e.pulse.spin),
                    e.pulse.radius, e.impact.moved, e.impact.stopped, e.impact.damaged_cells,
                    e.impact.vegetation_lost, e.impact.fuel_lost
                );
            }
            Self::Caravan(e) => {
                let _ = write!(
                    out,
                    " | caravan {} | town {} → {} | crew {} | tile {},{} | {} units {}",
                    e.id,
                    e.origin,
                    e.destination,
                    e.crew,
                    e.position.0,
                    e.position.1,
                    cargo_label(e.cargo),
                    e.units
                );
            }
            Self::Maritime(e) => {
                let _ = write!(
                    out,
                    " | town {} → {} | passenger {}",
                    e.origin, e.destination, e.passenger
                );
            }
            Self::Extinction(_, kind) => {
                let _ = write!(out, " | {}", kind.label());
            }
            Self::Calamity(e) => {
                if let ReceiptKind::TerrainContact { x, y, .. } = e.kind {
                    let _ = write!(out, " | tile {x},{y}");
                } else {
                    let _ = write!(out, " | boss {}", e.boss);
                }
            }
        }
        out.push('\n');
    }
}

fn spin_label(spin: crate::gales::Spin) -> &'static str {
    match spin {
        crate::gales::Spin::Clockwise => "clockwise",
        crate::gales::Spin::CounterClockwise => "counterclockwise",
    }
}

fn cargo_label(cargo: Cargo) -> &'static str {
    match cargo {
        Cargo::Timber => "timber",
        Cargo::Stone => "stone",
    }
}

// Fixed source order breaks same-tick ties without claiming an unobserved
// cross-system sequence. Within each source newest inserted receipt wins.
fn history(world: &World) -> impl Iterator<Item = TimelineEvent> {
    let mut rows = Vec::with_capacity(HISTORY * 12);
    let mut append = |rank, iter: &mut dyn Iterator<Item = TimelineEvent>| {
        rows.extend(
            iter.take(HISTORY)
                .enumerate()
                .map(|(index, e)| (e.tick(), rank, index, e)),
        );
    };
    append(
        0,
        &mut world
            .civilizations()
            .events()
            .rev()
            .copied()
            .map(TimelineEvent::Civic),
    );
    append(
        1,
        &mut world
            .civilizations()
            .maritime_events()
            .rev()
            .copied()
            .map(TimelineEvent::Maritime),
    );
    append(
        2,
        &mut world
            .calamities()
            .receipts()
            .rev()
            .copied()
            .map(TimelineEvent::Calamity),
    );
    append(
        3,
        &mut world
            .extinction_events()
            .rev()
            .map(|&(t, k)| TimelineEvent::Extinction(t, k)),
    );
    append(
        4,
        &mut world.age_changes().rev().copied().map(TimelineEvent::Age),
    );
    append(
        5,
        &mut world
            .civilizations()
            .leadership_events()
            .rev()
            .copied()
            .map(TimelineEvent::Leadership),
    );
    append(
        6,
        &mut world
            .civilizations()
            .accord_events()
            .rev()
            .copied()
            .map(TimelineEvent::Accord),
    );
    append(
        7,
        &mut world
            .settler_receipts()
            .rev()
            .filter(|(r, _)| r.kind != crate::settlers::ReceiptKind::Moved)
            .map(|(r, town)| TimelineEvent::Charter(*r, *town)),
    );
    append(
        8,
        &mut world
            .crop_receipts()
            .rev()
            .copied()
            .map(TimelineEvent::Crop),
    );
    append(
        9,
        &mut world
            .skyfront_receipts()
            .rev()
            .filter(|(_, r)| r.changed_cells > 0 || r.finished)
            .map(|(tick, r)| TimelineEvent::Front(*tick, *r)),
    );
    append(
        10,
        &mut world
            .civilizations()
            .caravan_events()
            .rev()
            .copied()
            .map(TimelineEvent::Caravan),
    );
    let receipts = world.tornado_receipts();
    let recent = receipts.len().saturating_sub(HISTORY);
    let tornadoes: Vec<_> = receipts.skip(recent).copied().collect();
    append(
        11,
        &mut tornadoes.into_iter().rev().map(TimelineEvent::Tornado),
    );
    rows.sort_unstable_by_key(|(tick, source, index, _)| {
        (std::cmp::Reverse(*tick), *source, *index)
    });
    rows.into_iter().take(HISTORY).map(|(_, _, _, e)| e)
}

/// Latest real receipts from each enabled subsystem, newest tick first.
pub fn chronicle(world: &World) -> String {
    let mut out = String::new();
    for event in history(world) {
        event.text(&mut out);
    }
    out
}

/// Chronicle CSV is separate from the sampling/telemetry CSV. Detail is
/// escaped as one field; only bounded, genuinely observed receipts are used.
pub fn chronicle_csv(world: &World, max_bytes: usize) -> Result<String, ExportError> {
    let mut out = String::from("tick,source,kind,receipt\n");
    for event in history(world) {
        let mut detail = String::new();
        event.json(&mut detail);
        let _ = writeln!(
            out,
            "{},{},{},\"{}\"",
            event.tick(),
            event.source(),
            event.label(),
            detail.replace('"', "\"\"")
        );
    }
    fit(out, max_bytes)
}

pub struct Observatory {
    oracle: OracleFlightRecorder,
    facts: VecDeque<(Scene, Option<u64>)>,
}
impl Default for Observatory {
    fn default() -> Self {
        Self::new()
    }
}
impl Observatory {
    pub fn new() -> Self {
        Self {
            oracle: OracleFlightRecorder::new(ROWS).expect("validated fixed ORACLE capacity"),
            facts: VecDeque::with_capacity(ROWS),
        }
    }

    /// Record a completed tick. Pass only measured CPU tick duration, if present.
    /// The first receipt for a tick is authoritative; duplicates/rewinds are skipped.
    pub fn record(&mut self, world: &World, cpu_tick_us: Option<u64>) {
        if world.tick() == 0 || self.oracle.latest().is_some_and(|r| r.tick >= world.tick()) {
            return;
        }
        let s = scene(world);
        let mut rec = OracleTickRecord {
            tick: s.tick,
            state_hash: s.observation_hash,
            ..Default::default()
        };
        if let Some(us) = cpu_tick_us {
            rec.timings.total_tick_us = us;
        }
        rec.gpu_timestamp_us = MetricValue::Unavailable("no_gpu_timestamp_query");
        rec.present_fps = MetricValue::Unavailable("no_swapchain_present_timestamps");
        self.oracle.push(rec);
        if self.facts.len() == ROWS {
            self.facts.pop_front();
        }
        self.facts.push_back((s, cpu_tick_us));
    }

    pub fn json(&self, world: &World, max_bytes: usize) -> Result<String, ExportError> {
        let s = scene(world);
        let mut out=format!(
            "{{\"schema\":\"aetherbox-observatory.v1\",\"scene\":{{\"tick\":{},\"side\":{},\"live_towns\":{},\"residents\":{},\"creatures\":{},\"creature_registries\":{{\"standard\":{},\"exotic\":{},\"colony\":{},\"field\":{}}},\"observation_hash\":\"{:016x}\",\"age\":\"{}\",\"active_voyages\":{},\"active_raids\":{},\"active_calamities\":{},\"terrain_sample\":{{\"method\":\"fixed_evenly_spaced_centers\",\"count\":{},\"wet\":{},\"fire\":{},\"lava\":{},\"vegetation\":{}}}}},\"oracle\":{{\"retained_rows\":{},\"total_records\":{},\"latest_completed_tick\":",
            s.tick,s.side,s.towns,s.residents,s.creatures,s.regular_creatures,s.exotic_creatures,s.colony_creatures,s.field_creatures,s.observation_hash,s.age.name(),s.active_voyages,s.active_raids,s.active_calamities,s.terrain_samples,s.wet_samples,
            s.fire_samples,s.lava_samples,s.vegetation_samples,self.oracle.len(),self.oracle.total_recorded());
        if let Some(latest) = self.oracle.latest() {
            let _ = write!(out, "{}", latest.tick);
        } else {
            out.push_str("null");
        }
        out.push_str(",\"latest_observed_age\":");
        if let Some((record, _)) = self.facts.back() {
            let _ = write!(out, "\"{}\"", record.age.name());
        } else {
            out.push_str("null");
        }
        out.push_str(",\"latest_cpu_tick_us\":");
        if let Some(us) = self.facts.back().and_then(|(_, us)| *us) {
            let _ = write!(out, "{{\"status\":\"OBSERVED\",\"value\":{us}}}");
        } else {
            out.push_str("{\"status\":\"UNMEASURED\",\"value\":null}");
        }
        out.push_str(",\"gpu_timestamp_us\":{\"status\":\"UNMEASURED\",\"value\":null},\"present_fps\":{\"status\":\"UNMEASURED\",\"value\":null},\"panel_scanout\":{\"status\":\"UNMEASURED\",\"value\":null}},\"chronicle\":[");
        for (i, e) in world
            .civilizations()
            .events()
            .rev()
            .take(HISTORY)
            .enumerate()
        {
            if i != 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"tick\":{},\"kind\":\"{}\",\"town\":{},\"other\":{},\"value\":{}}}",
                e.tick,
                label(e.kind),
                e.town,
                e.other,
                e.value
            );
        }
        out.push_str("],\"timeline_order\":\"newest_tick_then_source_civilization_maritime_calamity_ethelia_bestiary_ages_leadership_diplomacy_settlers_crops_skyfronts\",\"timeline\":[");
        for (i, event) in history(world).enumerate() {
            if i != 0 {
                out.push(',');
            }
            event.json(&mut out);
        }
        out.push_str("]}");
        fit(out, max_bytes)
    }

    pub fn csv(&self, max_bytes: usize) -> Result<String, ExportError> {
        let mut out=String::from("tick,observation_hash,live_towns,residents,creatures,terrain_samples,wet_samples,fire_samples,lava_samples,vegetation_samples,cpu_tick_status,cpu_tick_us,gpu_status,present_fps_status,panel_scanout_status\n");
        for (oracle, (s, cpu)) in self.oracle.iter_chronological().zip(&self.facts) {
            let (status, value) = cpu.map_or(("UNMEASURED", String::new()), |us| {
                ("OBSERVED", us.to_string())
            });
            let _ = writeln!(
                out,
                "{},{:016x},{},{},{},{},{},{},{},{},{},{},UNMEASURED,UNMEASURED,UNMEASURED",
                oracle.tick,
                oracle.state_hash,
                s.towns,
                s.residents,
                s.creatures,
                s.terrain_samples,
                s.wet_samples,
                s.fire_samples,
                s.lava_samples,
                s.vegetation_samples,
                status,
                value
            );
        }
        fit(out, max_bytes)
    }
}

fn fit(out: String, max_bytes: usize) -> Result<String, ExportError> {
    let limit = max_bytes.min(MAX_BYTES);
    if out.len() > limit {
        Err(ExportError {
            required: out.len(),
            limit,
        })
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bestiary::Kind, civilizations::Culture, Preset};

    #[test]
    fn actual_caravan_receipts_are_exported_without_affecting_authority() {
        use crate::civilizations::Decree;
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let csv = chronicle_csv(&w, MAX_BYTES).unwrap();
        assert_eq!(csv, "tick,source,kind,receipt\n");
        assert_eq!(chronicle(&w), "");
        let (x, y) = (8..23)
            .flat_map(|y| (8..18).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (x..=x + 6).all(|xx| {
                    w.cell(xx, y).is_some_and(|c| {
                        c.material.is_solid()
                            && c.water_mu <= 32
                            && c.ice_mu == 0
                            && c.lava_mu == 0
                            && !c.burning
                            && !c.is_pillar
                            && c.temp_d10 <= 420
                    })
                }) && (x..x + 6).all(|xx| {
                    w.cell(xx, y)
                        .unwrap()
                        .elevation_cm
                        .abs_diff(w.cell(xx + 1, y).unwrap().elevation_cm)
                        <= 145
                })
            })
            .unwrap();
        assert_eq!(w.found(Culture::Dawnfolk, x, y), Some(1));
        assert_eq!(w.found(Culture::Stonekin, x + 6, y), Some(2));
        w.decree(1, 2, Decree::Alliance).unwrap();
        let id = w.launch_caravan(1, 2).unwrap();
        for _ in 0..14 {
            w.advance().unwrap();
            if w.civilizations()
                .caravan_events()
                .any(|e| e.id == id && e.kind == CaravanEventKind::Returned)
            {
                break;
            }
        }
        let before = w.canonical_bytes().unwrap();
        let native: Vec<_> = w
            .civilizations()
            .caravan_events()
            .rev()
            .filter(|e| e.id == id)
            .copied()
            .collect();
        assert_eq!(
            native.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [
                CaravanEventKind::Returned,
                CaravanEventKind::Exchanged,
                CaravanEventKind::Launched
            ]
        );
        let csv = chronicle_csv(&w, MAX_BYTES).unwrap();
        let text = chronicle(&w);
        let seen: Vec<_> = history(&w)
            .filter_map(|event| {
                if let TimelineEvent::Caravan(event) = event {
                    Some(event)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(seen, native);
        for event in native {
            let row = TimelineEvent::Caravan(event);
            assert!(csv.contains(&format!("{},caravans,{},", event.tick, row.label())));
            assert!(text.contains(&format!(
                "tick {} | caravans | {} | caravan {id}",
                event.tick,
                row.label()
            )));
            let mut detail = String::new();
            row.json(&mut detail);
            assert!(detail.contains(&format!("\"crew\":{}", event.crew)));
            assert!(detail.contains(&format!(
                "\"cargo\":\"{}\",\"units\":{}",
                cargo_label(event.cargo),
                event.units
            )));
        }
        assert_eq!(before, w.canonical_bytes().unwrap());
    }

    #[test]
    fn caravan_receipt_names_distinguish_blocks_returns_and_refunds() {
        for (kind, expected) in [
            (CaravanEventKind::Launched, "caravan_launched"),
            (CaravanEventKind::Blocked, "caravan_blocked"),
            (CaravanEventKind::TurningBack, "caravan_turning_back"),
            (CaravanEventKind::Exchanged, "caravan_exchanged"),
            (CaravanEventKind::Refunded, "caravan_refunded"),
            (CaravanEventKind::Returned, "caravan_returned"),
            (
                CaravanEventKind::CrewUnavailable,
                "caravan_crew_unavailable",
            ),
        ] {
            // Serialization coverage only; no such gameplay outcome is inferred here.
            let ev = TimelineEvent::Caravan(CaravanEvent {
                id: 2,
                tick: 9,
                origin: 3,
                destination: 4,
                crew: 91,
                position: (7, 8),
                kind,
                cargo: Cargo::Timber,
                units: if kind == CaravanEventKind::Blocked {
                    0
                } else {
                    2
                },
            });
            assert_eq!(ev.source(), "caravans");
            assert_eq!(ev.label(), expected);
            let mut text = String::new();
            ev.text(&mut text);
            assert!(text.contains(&format!("tick 9 | caravans | {expected}")));
            assert!(text.ends_with(if kind == CaravanEventKind::Blocked {
                " | timber units 0\n"
            } else {
                " | timber units 2\n"
            }));
        }
    }

    #[test]
    fn native_tornado_pulses_and_boundaries_export_without_inventing_impacts() {
        use crate::{
            gales::Spin,
            journal::{Command, Journal, Receipt},
            powers::Direction,
            tornadoes::StormSpec,
        };
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut j = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        assert!(!chronicle_csv(&w, MAX_BYTES).unwrap().contains("tornado"));
        for (id, center) in [(1, (15, 15)), (2, (30, 8))] {
            assert_eq!(
                j.commit(
                    &mut w,
                    Command::Tornado(StormSpec {
                        center,
                        direction: Direction::East,
                        spin: Spin::Clockwise,
                        radius: 3,
                        steps: 4,
                    })
                )
                .unwrap(),
                Receipt::Tornado(id)
            );
        }
        assert!(
            !chronicle_csv(&w, MAX_BYTES).unwrap().contains("tornado"),
            "cast is not a measured pulse"
        );
        for _ in 0..4 {
            j.advance(&mut w).unwrap();
        }
        let actual: Vec<_> = w.tornado_receipts().copied().collect();
        let csv = chronicle_csv(&w, MAX_BYTES).unwrap();
        let text = chronicle(&w);
        for event in actual.iter().rev() {
            let observed = TimelineEvent::Tornado(*event);
            let mut detail = String::new();
            observed.json(&mut detail);
            assert!(csv.contains(&format!("{},tornadoes,{},", event.tick, observed.label())));
            assert!(text.contains(&format!(
                "tick {} | tornadoes | {} | storm {} | tile {},{}",
                event.tick,
                observed.label(),
                event.pulse.id,
                event.pulse.center.0,
                event.pulse.center.1
            )));
            assert!(detail.contains(&format!("\"moved\":{},\"stopped\":{},\"damaged_cells\":{},\"vegetation_lost\":{},\"fuel_lost\":{}",event.impact.moved,event.impact.stopped,event.impact.damaged_cells,event.impact.vegetation_lost,event.impact.fuel_lost)));
        }
        assert!(csv.contains("2,tornadoes,tornado_boundary,"));
        assert!(csv.contains("4,tornadoes,tornado_spent,"));
        assert!(csv.contains("1,tornadoes,tornado_pulse,"));
        let exported: Vec<_> = history(&w)
            .filter_map(|e| {
                if let TimelineEvent::Tornado(r) = e {
                    Some(r)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(exported, actual.into_iter().rev().collect::<Vec<_>>());
        let (_, cold) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(csv, chronicle_csv(&cold, MAX_BYTES).unwrap());
        assert_eq!(text, chronicle(&cold));
    }

    fn game() -> World {
        let mut w = World::new(42, Preset::Continents, 32).unwrap();
        let town = (0..w.side())
            .flat_map(|x| (0..w.side()).map(move |y| (x, y)))
            .find(|&(x, y)| {
                w.cell(x, y).is_some_and(|c| {
                    c.water_mu <= 32
                        && c.lava_mu == 0
                        && c.material.is_solid()
                        && !c.burning
                        && c.temp_d10 <= Culture::Dawnfolk.traits().heat_limit
                })
            })
            .unwrap();
        assert_eq!(w.found(Culture::Dawnfolk, town.0, town.1), Some(1));
        let spawn = (0..w.side())
            .flat_map(|x| (0..w.side()).map(move |y| (x, y)))
            .find_map(|(x, y)| {
                Kind::ALL
                    .into_iter()
                    .find(|k| w.cell(x, y).is_some_and(|c| k.suitable(c)))
                    .map(|k| (k, x, y))
            })
            .unwrap();
        assert!(w.spawn(spawn.0, spawn.1, spawn.2).is_ok());
        w
    }

    #[test]
    fn colony_counts_are_real_without_charging_an_actor_scan_per_tick() {
        let mut world = World::new(4507, crate::Preset::BoxWorld, 64).unwrap();
        let before = scene(&world);
        assert_eq!(before.creatures, 0);
        assert_eq!(world.populate(128).unwrap(), 128);
        let scene = scene(&world);
        assert_eq!(
            (
                scene.creatures,
                scene.colony_creatures,
                scene.exotic_creatures,
                scene.regular_creatures
            ),
            (128, 128, 0, 0)
        );
        assert_ne!(before.observation_hash, scene.observation_hash);
        assert!(Observatory::new()
            .json(&world, MAX_BYTES)
            .unwrap()
            .contains("\"colony\":128"));
    }

    #[test]
    fn live_counts_and_chronicle_do_not_mutate_world_or_conflate_hardware() {
        let mut w = game();
        let mut a = Observatory::new();
        a.record(&w, Some(47)); // tick zero is not a completed simulation observation.
        w.advance().unwrap();
        a.record(&w, None);
        a.record(&w, Some(12)); // no duplicate or later measurement rewriting.
        let before = w.canonical_bytes().unwrap();
        let sample = scene(&w);
        assert_eq!(
            (
                sample.towns,
                sample.residents,
                sample.creatures,
                sample.terrain_samples
            ),
            (1, 3, 1, 256)
        );
        let json = a.json(&w, 64 * 1024).unwrap();
        assert!(json.contains("\"kind\":\"founded\"") && json.contains("\"total_records\":1"));
        assert!(json.contains("\"latest_cpu_tick_us\":{\"status\":\"UNMEASURED\",\"value\":null}"));
        assert!(json.contains("\"panel_scanout\":{\"status\":\"UNMEASURED\",\"value\":null}"));
        assert!(chronicle(&w).contains("founded | town 1"));
        assert_eq!(before, w.canonical_bytes().unwrap());
        assert!(a.json(&w, 12).is_err());
        assert!(a.csv(12).is_err());
    }

    #[test]
    fn mixed_native_history_orders_true_extinction_and_respects_output_cap() {
        use crate::calamities::CalamityKind;
        use eidolith::entropy::{EntropyCell, EntropyMaterial};
        let mut w = World::new(44, Preset::BoxWorld, 32).unwrap();
        let ground = EntropyCell {
            material: EntropyMaterial::Soil,
            temp_d10: 200,
            ..Default::default()
        };
        for y in 0..32 {
            for x in 0..32 {
                w.surface.set_cell(x, y, ground).unwrap();
            }
        }
        assert_eq!(w.found(Culture::Dawnfolk, 7, 7), Some(1));
        assert_eq!(w.summon(CalamityKind::Cindercoil, 16, 16).unwrap(), 1);
        assert!(w.set_age(0, Age::Amberwane).unwrap());
        let tied = chronicle(&w);
        assert!(
            tied.find("civilization | founded").unwrap()
                < tied.find("calamity | calamity_summoned").unwrap()
        );
        w.surface
            .set_cell(
                9,
                9,
                EntropyCell {
                    water_mu: 600,
                    ..ground
                },
            )
            .unwrap();
        w.spawn(Kind::AbyssShoal, 9, 9).unwrap();
        w.surface.set_cell(9, 9, ground).unwrap();
        let mut observer = Observatory::new();
        for _ in 0..20 {
            w.advance().unwrap();
            observer.record(&w, None);
        }
        assert_eq!(w.extinction_events().count(), 1);
        let before = w.canonical_bytes().unwrap();
        let json = observer.json(&w, MAX_BYTES).unwrap();
        assert!(json.contains("\"age\":\"Amberwane\""));
        assert!(json.contains("\"latest_observed_age\":\"Amberwane\""));
        assert!(json.contains("\"kind\":\"local_extinction\",\"creature_kind\":\"Abyss Shoal\""));
        assert!(json.contains("\"chronicle\":["));
        assert!(json.contains("\"tick\":0,\"kind\":\"founded\""));
        let rows: Vec<_> = history(&w).map(TimelineEvent::tick).collect();
        assert!(rows.windows(2).all(|pair| pair[0] >= pair[1]));
        let receipt = format!(
            "tick {} | ethelia_bestiary | local_extinction",
            w.extinction_events().last().unwrap().0
        );
        assert!(chronicle(&w).contains(&receipt));
        assert_eq!(before, w.canonical_bytes().unwrap());
        for _ in 0..1000 {
            w.advance().unwrap();
        }
        assert_eq!(history(&w).count(), HISTORY);
        let before = w.canonical_bytes().unwrap();
        let export = observer.json(&w, MAX_BYTES).unwrap();
        assert_eq!(export, observer.json(&w, MAX_BYTES).unwrap());
        assert_eq!(before, w.canonical_bytes().unwrap());
        assert!(observer.json(&w, export.len() - 1).is_err());
    }

    #[test]
    fn record_wrap_is_bounded_chronological_and_observed_zero_is_distinct() {
        let mut w = game();
        let mut a = Observatory::new();
        let mut b = Observatory::new();
        for _ in 0..=ROWS {
            w.advance().unwrap();
            a.record(&w, Some(0));
            b.record(&w, Some(0));
        }
        let csv = a.csv(MAX_BYTES).unwrap();
        assert_eq!(csv.lines().count(), ROWS + 1);
        assert!(csv.lines().nth(1).unwrap().starts_with("2,"));
        assert!(csv
            .lines()
            .last()
            .unwrap()
            .contains(",OBSERVED,0,UNMEASURED,UNMEASURED,UNMEASURED"));
        assert_eq!(csv, b.csv(MAX_BYTES).unwrap());
        assert_eq!(
            a.json(&w, MAX_BYTES).unwrap(),
            b.json(&w, MAX_BYTES).unwrap()
        );
    }
}
