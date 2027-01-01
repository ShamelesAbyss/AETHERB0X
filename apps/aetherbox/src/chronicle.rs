//! Replay-derived, bounded player history. Each complete tick is observed once.
//! No prose, sample or name is part of an ABJ command or authoritative digest.
//! Reading a paused game folds its pending events into a temporary copy.

use crate::{
    civilizations::{
        worker_name, AccordEventKind, CaravanEventKind, DisputeCause, EventKind, MaritimeKind,
        Relation,
    },
    Input, Tool, World,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt::Write,
};

mod place_names;

/// One civic year spans four eight-tick rounds of stores and diplomacy.
pub const TICKS_PER_YEAR: u64 = 32;
const FIRST: usize = 20;
const LATEST: usize = 140;
const SAMPLES: usize = 32;
const TEXT_LIMIT: usize = 24 * 1024;

#[derive(Clone, Default)]
struct TownHistory {
    peak: u8,
    births: usize,
    lost: usize,
    harvests: usize,
    grain: u64,
    famine: bool,
    abandoned: bool,
    flood: bool,
    fire: bool,
    last_warning: Option<u64>,
    landmarks: BTreeSet<(u16, u16, &'static str)>,
    founded: Option<u64>,
}

#[derive(Clone, Default)]
pub(crate) struct Annals {
    last_tick: Option<u64>,
    incomplete: bool,
    first: Vec<(u64, String)>,
    latest: VecDeque<(u64, String)>,
    omitted: usize,
    towns: BTreeMap<u32, TownHistory>,
    contacts: BTreeSet<(u32, u32)>,
    exchanges: BTreeSet<(u32, u32)>,
    wars: usize,
    trades: usize,
    peak: usize,
    peak_tick: u64,
    // Uniform samples over the whole history. Double the stride at capacity.
    census: Vec<(u64, usize)>,
    edits: BTreeMap<&'static str, (u16, u16, usize)>,
}

fn year(tick: u64) -> u64 {
    tick / TICKS_PER_YEAR + 1
}

impl World {
    /// Cumulative births, deaths, contacts, trades and declarations from the
    /// same accepted events the Chronicle uses, independent of camera or UI.
    pub fn civic_totals(&self) -> (usize, usize, usize, usize, usize) {
        if self.is_frontier(){return self.civilizations().live_totals();}
        let a=&self.annals;
        (a.towns.values().map(|t|t.births).sum(), a.towns.values().map(|t|t.lost).sum(),
         a.contacts.len(), a.trades, a.wars)
    }

    pub(crate) fn close_chronicle_tick(&mut self) {
        let mut history = std::mem::take(&mut self.annals);
        history.observe(self);
        self.annals = history;
    }

    /// A legible, bounded view of the same simulation used by replay and play.
    pub fn chronicle_text(&self) -> String {
        let mut view = self.annals.clone();
        view.observe(self);
        view.render(self)
    }

    /// Fast local checkpoints do not include past census samples. Only rebuild
    /// from the matching full journal on demand, keeping ordinary loads fast.
    pub fn chronicle_for_journal(&self, journal: &crate::journal::Journal) -> String {
        if self.annals.incomplete {
            if let Ok((_, replay)) = crate::journal::Journal::reopen(&journal.encode()) {
                if self.tick() == replay.tick()
                    && self.seed() == replay.seed()
                    && self.side() == replay.side()
                    && self.preset == replay.preset
                    && self.ruleset() == replay.ruleset()
                {
                    return replay.chronicle_text();
                }
            }
            return format!(
                "Partial records since the local checkpoint.\n\n{}",
                self.chronicle_text()
            );
        }
        self.chronicle_text()
    }

    /// A stable place name for each settlement, paired with the existing town ID.
    pub fn town_name(&self, id: u32) -> Option<String> {
        let town = self.civilizations().towns().iter().find(|t| t.id == id)?;
        if self.preset.is_forged() {
            // A family or scale change creates a distinct naming tradition.
            // Never include the current population, flag or moving shoreline.
            let coast = (self.preset as u64) << 40 | (u64::from(self.side()) << 24);
            return Some(place_names::homeland(self.seed() ^ coast, id, town.culture as usize));
        }
        Some(place_names::settlement(
            self.seed(),
            id,
            town.culture as usize,
            self.civilizations().dominion_law().is_some(),
        ))
    }
}

impl Annals {
    pub(crate) fn staged() -> Self {
        Self {
            incomplete: true,
            ..Self::default()
        }
    }

    pub(crate) fn note_edit(&mut self, input: Input) {
        let action = match input.tool {
            Tool::Lower => "Terrain lowered",
            Tool::Raise => "Terrain raised",
            Tool::Rain | Tool::Quench => "Water added",
            Tool::Ignite => "Fire kindled",
            Tool::Lava => "Lava released",
            _ => return,
        };
        self.edits.entry(action).or_insert((input.x, input.y, 0)).2 += 1;
    }

    fn record(&mut self, tick: u64, text: String) {
        if self.first.len() < FIRST {
            self.first.push((tick, text));
        } else {
            if self.latest.len() == LATEST {
                self.latest.pop_front();
                self.omitted += 1;
            }
            self.latest.push_back((tick, text));
        }
    }

    fn observe(&mut self, world: &World) {
        let tick = world.tick();
        if self.last_tick == Some(tick) {
            return;
        }
        self.last_tick = Some(tick);
        let civ = world.civilizations();
        let towns = civ.towns();
        let place = |id| world.town_name(id).unwrap_or_else(|| format!("Town {id}"));
        let person = |id, town| {
            towns
                .iter()
                .find(|t| t.id == town)
                .map_or_else(|| format!("Worker {id}"), |t| worker_name(id, t.culture))
        };
        let residents = civ.workers().iter().filter(|w| w.hp > 0).count();
        if residents > self.peak {
            self.peak = residents;
            self.peak_tick = tick;
        }
        let step = self
            .census
            .get(1)
            .map_or(TICKS_PER_YEAR, |s| s.0 - self.census[0].0);
        if tick % step == 0 {
            if self.census.len() == SAMPLES {
                self.census.retain(|(time, _)| time % (step * 2) == 0);
            }
            self.census.push((tick, residents));
        }

        for (action, (x, y, count)) in std::mem::take(&mut self.edits) {
            let detail = if count > 1 {
                format!(" · {count} changes")
            } else {
                String::new()
            };
            self.record(tick, format!("{action} at {x}, {y}{detail}."));
        }
        for age in world.age_changes().rev().take_while(|e| e.tick == tick) {
            self.record(
                tick,
                format!("{} gave way to {}.", age.previous.name(), age.next.name()),
            );
        }
        for (_, kind) in world.extinction_events().rev().take_while(|e| e.0 == tick) {
            self.record(tick, format!("The last {} vanished.", kind.label()));
        }
        for r in world.crop_receipts().rev().take_while(|e| e.tick == tick) {
            if r.event != crate::crop_plots::CropEvent::Harvested {
                continue;
            }
            let h = self.towns.entry(r.town).or_default();
            h.harvests += 1;
            h.grain += u64::from(r.food);
            if h.harvests == 1 {
                self.record(
                    tick,
                    format!(
                        "{} brought in its first harvest at {}, {} for {} food.",
                        place(r.town),
                        r.tile.0,
                        r.tile.1,
                        r.food
                    ),
                );
            }
        }
        for s in world.tornado_receipts() {
            if s.tick == tick && s.pulse.end.is_some() {
                let (x, y) = s.pulse.center;
                self.record(
                    tick,
                    format!(
                        "A tornado ended at {x}, {y}. Its last gust damaged {} {}.",
                        s.impact.damaged_cells,
                        if s.impact.damaged_cells == 1 {
                            "tile"
                        } else {
                            "tiles"
                        }
                    ),
                );
            }
        }
        for e in world
            .calamities()
            .receipts()
            .rev()
            .take_while(|r| r.tick == tick)
        {
            let verb = match e.kind {
                crate::calamities::ReceiptKind::Summoned => "appeared",
                crate::calamities::ReceiptKind::Defeated => "fell",
                _ => continue,
            };
            let name = world
                .calamities()
                .encounters()
                .iter()
                .find(|a| a.boss.id == e.boss)
                .map_or("A great beast", |a| a.kind.label());
            self.record(tick, format!("{name} {verb}."));
        }

        let mut losses: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for e in civ.events().rev().take_while(|e| e.tick == tick) {
            let id = e.town;
            let message = match e.kind {
                EventKind::Founded => {
                    self.towns.entry(id).or_default().founded = Some(tick);
                    let Some(t) = towns.iter().find(|t| t.id == id) else {
                        continue;
                    };
                    format!(
                        "{} founded {} at {}, {} with {} {}.",
                        t.culture.name(),
                        place(id),
                        t.x,
                        t.y,
                        e.value,
                        if e.value == 1 { "settler" } else { "settlers" }
                    )
                }
                EventKind::Birth => {
                    self.towns.entry(id).or_default().births += 1;
                    format!("{} was born in {}.", person(e.value, id), place(id))
                }
                EventKind::Lost => {
                    self.towns.entry(id).or_default().lost += 1;
                    losses.entry(id).or_default().push(e.value);
                    continue;
                }
                EventKind::House => format!("{} completed house {}.", place(id), e.value),
                EventKind::War => {
                    self.wars += 1;
                    let reason = match DisputeCause::from_code(e.value) {
                        Some(DisputeCause::ContestedBorder) => " over a contested border",
                        Some(DisputeCause::SupplyShortage) => " over a supply shortage",
                        Some(DisputeCause::RaidRetaliation) => " in retaliation for a raid",
                        None => "",
                    };
                    format!("{} and {} went to war{reason}.", place(id), place(e.other))
                }
                EventKind::Trade => {
                    self.trades += 1;
                    let pair = (id.min(e.other), id.max(e.other));
                    if !self.exchanges.insert(pair) {
                        continue;
                    }
                    format!(
                        "First exchange. {} sent timber to {} for stone.",
                        place(id),
                        place(e.other)
                    )
                }
                EventKind::Truce => format!("{} and {} made peace.", place(id), place(e.other)),
                EventKind::Strike => continue,
            };
            self.record(tick, message);
        }
        for (town, ids) in losses {
            let names = ids
                .iter()
                .rev()
                .take(2)
                .map(|&id| person(id, town))
                .collect::<Vec<_>>()
                .join(" and ");
            let detail = if ids.len() <= 2 {
                names
            } else {
                format!("{} people, including {names}", ids.len())
            };
            self.record(tick, format!("{} lost {detail}.", place(town)));
        }
        for e in civ.caravan_events().rev().take_while(|e| e.tick == tick) {
            if e.kind == CaravanEventKind::Exchanged {
                self.trades += 1;
                self.record(
                    tick,
                    format!(
                        "{} traded timber for stone in {}.",
                        person(e.crew, e.origin),
                        place(e.destination)
                    ),
                );
            }
        }
        for e in civ.leadership_events().rev().take_while(|e| e.tick == tick) {
            let Some(id) = e.next else { continue };
            let n = person(id, e.town);
            let home = place(e.town);
            let message = match e.previous {
                Some(previous) => format!("{n} succeeded {} in {home}.", person(previous, e.town)),
                None => format!("{n} took charge of {home}."),
            };
            self.record(tick, message);
        }
        for e in world
            .craft_receipts()
            .iter()
            .rev()
            .take_while(|e| e.tick == tick)
        {
            self.record(
                tick,
                format!("{} opened {}.", place(e.town_id), e.tier.title(e.culture)),
            );
        }
        for e in civ.accord_events().rev().take_while(|e| e.tick == tick) {
            let (a, b) = (place(e.a), place(e.b));
            let message = match e.kind {
                AccordEventKind::TruceDecreed => {
                    format!("A truce bound {a} and {b} until tick {}.", e.value)
                }
                AccordEventKind::AllianceDecreed => format!("{a} and {b} became allies."),
                AccordEventKind::AllianceDissolved => {
                    format!("{a} and {b} dissolved their alliance.")
                }
                AccordEventKind::TruceExpired => format!("The truce between {a} and {b} expired."),
                AccordEventKind::AlliedAid => format!(
                    "{a} sent {} {} to {b}.",
                    e.value,
                    if e.value == 1 { "ration" } else { "rations" }
                ),
            };
            self.record(tick, message);
        }
        for e in civ.maritime_events().rev().take_while(|e| e.tick == tick) {
            let sailor = person(e.passenger, e.origin);
            let to = place(e.destination);
            let message = match e.kind {
                MaritimeKind::Launched => {
                    format!("{sailor} sailed from {} for {to}.", place(e.origin))
                }
                MaritimeKind::Delivered => {
                    format!("{sailor} delivered {} food to {to}.", e.cargo_food)
                }
                MaritimeKind::FortBreached => format!("The fort at {to} was breached."),
                MaritimeKind::TurningBack => format!("{sailor} turned back from {to}."),
                MaritimeKind::Arrived => format!("{sailor} reached {to}."),
                _ => continue,
            };
            self.record(tick, message);
        }

        for (i, t) in towns.iter().enumerate() {
            let id = t.id;
            let history = self.towns.entry(id).or_default();
            history.peak = history.peak.max(t.residents);
            let abandoned = t.residents == 0;
            let famine = t.hungry_ticks >= 16;
            let site = world.cell(t.x, t.y);
            let flood = site.is_some_and(|c| c.water_mu > 32);
            let fire = site.is_some_and(|c| c.burning);
            let fell = abandoned && !history.abandoned;
            let famine_change = famine != history.famine;
            let inundated = flood && !history.flood;
            let burned = fire && !history.fire;
            history.abandoned = abandoned;
            history.famine = famine;
            history.flood = flood;
            history.fire = fire;
            if inundated && !abandoned {
                self.record(tick, format!("Water covered the heart of {}.", place(id)));
            }
            if burned && !abandoned {
                self.record(tick, format!("Fire reached the heart of {}.", place(id)));
            }
            if famine_change && !abandoned {
                let detail = if famine {
                    "ran short of food for two harvests"
                } else {
                    "fed its people again"
                };
                self.record(tick, format!("{} {detail}.", place(id)));
            }
            if fell {
                let detail = if famine {
                    " after a food shortage"
                } else if flood {
                    " under floodwater"
                } else if fire {
                    " amid fire"
                } else {
                    ""
                };
                self.record(
                    tick,
                    format!("{} fell silent{detail}. No residents remained.", place(id)),
                );
            }
            if abandoned {
                continue;
            }
            for u in &towns[i + 1..] {
                if u.residents == 0 || self.contacts.contains(&(id, u.id)) {
                    continue;
                }
                let status = match civ.relation(id, u.id) {
                    Some(Relation::Trade) => "opened trade relations",
                    Some(Relation::War) => "first met as enemies",
                    _ => continue,
                };
                self.contacts.insert((id, u.id));
                self.record(tick, format!("{} and {} {status}.", place(id), place(u.id)));
            }
        }

        // Preserve firsthand reports without retelling the same riverbank
        // warning every time someone walks past it. One new site per year.
        for w in civ.workers() {
            let Some(h) = self.towns.get_mut(&w.town) else {
                continue;
            };
            if h.landmarks.len() >= 16
                || h.last_warning
                    .is_some_and(|last| tick.saturating_sub(last) < TICKS_PER_YEAR)
            {
                continue;
            }
            if let Some(m) = civ
                .environment_memories(w.id)
                .next_back()
                .filter(|m| m.tick == tick)
            {
                if !h.landmarks.insert((m.x, m.y, m.kind.label())) {
                    continue;
                }
                h.last_warning = Some(tick);
                self.record(
                    tick,
                    format!(
                        "{} of {} reported {} at {}, {}.",
                        person(w.id, w.town),
                        place(w.town),
                        match m.kind {
                            crate::civilizations::EnvironmentalIncident::Flood => "high water",
                            crate::civilizations::EnvironmentalIncident::Fire => "fire",
                        },
                        m.x,
                        m.y
                    ),
                );
            }
        }
    }

    fn render(&self, world: &World) -> String {
        let tick = world.tick();
        let civ = world.civilizations();
        let now = civ.workers().iter().filter(|w| w.hp > 0).count();
        let unit = if tick == 1 { "tick" } else { "ticks" };
        let people = if now == 1 { "resident" } else { "residents" };
        let mut text = format!(
            "Year {}  ·  {}\n{TICKS_PER_YEAR} ticks per civic year  ·  {tick} {unit} elapsed\n\nPopulation\n{now} living {people}  ·  Peak {} in year {}\nTrade exchanges {}  ·  Wars {}\n",
            year(tick), world.age().name(), self.peak, year(self.peak_tick), self.trades, self.wars);
        if self.census.len() > 1 && self.peak > 0 {
            let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            let bars: String = self
                .census
                .iter()
                .map(|&(_, count)| {
                    if count == 0 {
                        '·'
                    } else {
                        blocks[(count * 8 - 1) / self.peak]
                    }
                })
                .collect();
            let end = self.census.last().map_or(0, |s| s.0);
            let _ = writeln!(
                text,
                "{bars}\nCensus from year {} to {}",
                year(self.census[0].0),
                year(end)
            );
        }
        text.push_str("\nSettlements\n");
        if civ.towns().is_empty() {
            text.push_str("No settlements yet. Found one with the Towns tools.\n");
        }
        for t in civ.towns() {
            let place = world.town_name(t.id).unwrap_or_default();
            let h = &self.towns[&t.id];
            let tier = world.industry().tier(t.id);
            let stage = civ.town_stage(t.id, tier).map_or("Ruins", |s| s.label());
            let _ = writeln!(
                text,
                "{place}  ·  {} {stage}  ·  {}, {}",
                t.culture.name(),
                t.x,
                t.y
            );
            if let Some(since) = h.founded {
                let _ = write!(text, "Founded Y{}  ·  ", year(since));
            }
            let people = if t.residents == 1 {
                "resident"
            } else {
                "residents"
            };
            let _ = writeln!(text, "{} {people}  ·  Peak {}", t.residents, h.peak);
            let _ = writeln!(
                text,
                "Births {}  ·  Lost {}  ·  Houses {}",
                h.births, h.lost, t.houses
            );
            if h.harvests > 0 {
                let _ = writeln!(
                    text,
                    "Harvests {}  ·  {} food gathered",
                    h.harvests, h.grain
                );
            }
            if t.residents > 0 {
                if let Some(leader) = civ.leader(t.id) {
                    let _ = writeln!(
                        text,
                        "Led by {} since Y{}",
                        worker_name(leader.worker_id, t.culture),
                        year(leader.since_tick)
                    );
                }
                let _ = writeln!(
                    text,
                    "{} food  ·  {} timber  ·  {} stone",
                    t.food, t.wood, t.stone
                );
                if tier != crate::industry::WorkshopTier::None {
                    let _ = writeln!(text, "{}", tier.title(t.culture));
                }
            }
            text.push('\n');
        }
        if civ.towns().is_empty() {
            text.push('\n');
        }
        text.push_str("Annals\n");
        if self.first.is_empty() {
            text.push_str("The first page awaits an event.\n");
        }
        for (i, (time, body)) in self
            .latest
            .iter()
            .rev()
            .chain(self.first.iter().rev())
            .enumerate()
        {
            if i == self.latest.len() && self.omitted > 0 {
                let term = if self.omitted == 1 {
                    "entry"
                } else {
                    "entries"
                };
                let _ = writeln!(text, "… {} intervening {term} omitted …", self.omitted);
            }
            let entry = format!("Y{}  ·  {body}\n", year(*time));
            if text.len() + entry.len() + 8 > TEXT_LIMIT {
                text.push_str("…\n");
                return text;
            }
            text.push_str(&entry);
        }
        text
    }
}

crate::civilizations::freezer::fields!(TownHistory {
    peak, births, lost, harvests, grain, famine, abandoned, flood, fire, last_warning, landmarks, founded
});
crate::civilizations::freezer::fields!(Annals {
    last_tick, incomplete, first, latest, omitted, towns, contacts, exchanges, wars, trades,
    peak, peak_tick, census, edits
});
