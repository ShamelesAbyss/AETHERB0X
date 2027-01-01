// SPDX-License-Identifier: Apache-2.0
//! Optional live observer. Its interventions are ordinary accepted world
//! commands. Replay applies those commands exactly once without running
//! the observer. A new session never inherits permission to intervene.
use crate::{
    calamities::CalamityKind,
    civilizations::{worker_name, EnvironmentalIncident, EventKind, Relation, Town},
    journal::{Command, Journal},
    powers::{Direction, Power},
    World,
};
use std::{
    collections::{BTreeMap, VecDeque},
    fmt::Write,
};

/// A town's current public circle. Names are owned by this snapshot and
/// labels are static. The count excludes its speaker. No forbidden name,
/// private grievance or prediction about an upcoming rite leaves the observer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrayerCircle {
    pub town: u32,
    pub name: String,
    pub speaker: String,
    pub devotees: u32,
    pub domain: &'static str,
    pub sign: &'static str,
}

#[derive(Default)]
pub struct Pantheon {
    listening: bool,
    circles: BTreeMap<u32, Circle>,
    events: VecDeque<String>,
    cursor: usize,
    last: Option<u64>,
    answered_at: Option<u64>,
    breach_at: Option<u64>,
}

struct Circle {
    speaker: u32,
    name: String,
    devotees: Vec<u32>,
    research: u16,
    resentment: u16,
    prayers: u16,
    unanswered: u16,
    last_loss: Option<u32>,
    discovery: bool,
    meeting_due: Option<u64>,
    omen: bool,
    domain: Domain,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Domain {
    Harvest,
    Embers,
    Tides,
    Silence,
}

impl Domain {
    fn sign(self) -> &'static str {
        match self {
            Self::Harvest => "the split ear of grain",
            Self::Embers => "the black lantern",
            Self::Tides => "the drowned bell",
            Self::Silence => "the closed eye",
        }
    }
    fn blessing(self) -> Power {
        match self {
            Self::Harvest => Power::SeedBlessing,
            Self::Embers => Power::QuenchHalo,
            Self::Tides => Power::Dryspell,
            Self::Silence => Power::Mendstone,
        }
    }
}

fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn deity(seed: u64, d: Domain) -> String {
    let n = mix(seed ^ 0xdee5_e1de_9511_f230);
    let root = [
        "Auv", "Bel", "Oss", "Ser", "Vel", "Nim", "Yth", "Eir", "Ael", "Ith", "Mor", "Thal",
    ];
    let end = ["essa", "ath", "eith", "oryn", "iel", "uun", "evra", "anis"];
    format!(
        "{}{}",
        root[(n as usize % 12 + d as usize * 5) % 12],
        end[((n >> 12) as usize + d as usize) % 8]
    )
}

#[derive(Clone, Copy, Default)]
struct Strain {
    deaths: u16,
    mourning: bool,
    hunger: bool,
    war: bool,
    fire: bool,
    flood: bool,
}

impl Strain {
    fn read(w: &World, t: &Town, id: u32) -> Self {
        let c = w.civilizations();
        let mut s = Self {
            deaths: c
                .events()
                .rev()
                .take_while(|e| w.tick().saturating_sub(e.tick) <= 64)
                .filter(|e| e.town == t.id && e.kind == EventKind::Lost)
                .count()
                .min(5) as u16,
            hunger: t.hungry_ticks > 0 || usize::from(t.food) < c.population(t.id) as usize,
            war: c
                .towns()
                .iter()
                .any(|o| o.id != t.id && c.relation(t.id, o.id) == Some(Relation::War)),
            ..Default::default()
        };
        for m in c
            .environment_memories(id)
            .filter(|m| w.tick().saturating_sub(m.tick) <= 128)
        {
            match m.kind {
                EnvironmentalIncident::Fire => s.fire = true,
                EnvironmentalIncident::Flood => s.flood = true,
            }
        }
        s
    }
    fn pain(self) -> u16 {
        self.deaths * 3
            + u16::from(self.mourning) * 5
            + u16::from(self.hunger) * 2
            + u16::from(self.war) * 2
            + u16::from(self.fire || self.flood) * 4
    }
    fn motive(self) -> &'static str {
        if self.mourning {
            "for someone lost at home"
        } else if self.fire {
            "after witnessing fire"
        } else if self.flood {
            "after a flood"
        } else if self.deaths != 0 {
            "in mourning"
        } else if self.hunger {
            "as food runs low"
        } else if self.war {
            "during the war"
        } else {
            "to protect the harvest"
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Outcome {
    Study,
    Silence,
    Discover,
    Warning,
    Reconcile,
    Bless,
    Breach,
}

/// Witnesses act on their own dispositions. A brave skeptic can appeal
/// to a leader, but grief, loyalty and a busy wartime council change the odds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Petition {
    Ignored,
    Hearing,
    Seizure,
}

fn challenge(witness: u64, leader: u64, danger: Strain) -> Option<Petition> {
    let courage = (witness >> 12) % 8;
    let doubt = (witness >> 32) % 8;
    let loyalty = (witness >> 40) % 8;
    if courage + doubt <= loyalty + 5 + u64::from(danger.mourning) * 2 {
        return None;
    }
    let compassion = ((leader >> 8) & 255) % 7;
    let authority = ((leader >> 24) & 255) % 7;
    let pressure = u64::from(danger.war) * 3 + u64::from(danger.hunger) * 2;
    Some(if compassion >= 4 && compassion >= pressure {
        Petition::Hearing
    } else if authority >= 4 + pressure / 3 {
        Petition::Seizure
    } else {
        Petition::Ignored
    })
}

fn forbidden_name(seed: u64, speaker: u32, domain: Domain) -> String {
    let code = mix(seed ^ u64::from(speaker).rotate_left(35) ^ ((domain as u64) << 6));
    let root = ["Elun", "Veh", "Ul", "Sael", "Ara", "Moro", "Vath", "Naer"];
    let end = ["vyr", "hess", "oath", "weth", "lyr", "dren", "senn", "kesh"];
    format!(
        "{}{} the {}",
        root[(code & 7) as usize],
        end[((code >> 8) & 7) as usize],
        match domain {
            Domain::Harvest => "Hollow Seed",
            Domain::Tides => "Breath Below",
            Domain::Silence => "Last Witness",
            Domain::Embers => "Cold Flame",
        }
    )
}

impl Circle {
    fn deliberate(
        &mut self,
        strain: Strain,
        mind: u64,
        wisdom: u16,
        answer: u64,
        restrained: bool,
    ) -> Outcome {
        let curiosity = 1 + (mind % 5) as u16;
        let mercy = ((mind >> 8) % 7) as u16;
        let fervour = ((mind >> 16) % 6) as u16;
        self.research = self.research.saturating_add(curiosity + wisdom);
        let pain = strain.pain();
        self.resentment = self
            .resentment
            .saturating_add(pain)
            .saturating_sub(if pain == 0 { 4 + mercy } else { mercy / 3 });
        if self.omen && (restrained || pain == 0 || self.devotees.len() < 2 || mercy > fervour + 2)
        {
            self.omen = false;
            self.resentment /= 3;
            self.unanswered = 0;
            return Outcome::Reconcile;
        }
        if self.devotees.len() < 2 || self.research < 10 {
            return Outcome::Study;
        }
        self.prayers = self.prayers.saturating_add(1);
        if self.omen {
            self.omen = false;
            self.research = 0;
            self.resentment = 0;
            self.unanswered = 0;
            return Outcome::Breach;
        }
        if !self.discovery && self.unanswered > 0 && self.resentment >= 12 && self.research >= 16 {
            self.discovery = true;
            return Outcome::Discover;
        }
        if self.discovery
            && self.unanswered > 0
            && !restrained
            && self.resentment >= 20
            && self.research >= 18
            && self.prayers >= 2
            && fervour >= mercy
        {
            self.omen = true;
            return Outcome::Warning;
        }
        if answer % 10 < u64::from(2 + mercy / 2) {
            self.unanswered = 0;
            self.resentment = self.resentment.saturating_sub(8);
            self.research = 0;
            Outcome::Bless
        } else {
            self.unanswered = self.unanswered.saturating_add(1);
            self.resentment = self.resentment.saturating_add(fervour);
            Outcome::Silence
        }
    }
}

impl Pantheon {
    pub fn set_listening(&mut self, w: &World, enabled: bool) -> bool {
        if !w.is_frontier() || w.civilizations().peaceful() {
            return false;
        }
        self.listening = enabled;
        true
    }
    fn note(&mut self, tick: u64, s: String) {
        if self.events.len() >= 24 {
            self.events.pop_front();
        }
        self.events.push_back(format!("Tick {tick} · {s}"));
    }
    pub fn observe(&mut self, w: &mut World, j: &mut Journal) {
        let tick = w.tick();
        if !self.listening
            || !w.is_frontier()
            || w.civilizations().peaceful()
            || tick == 0
            || tick % 4 != 0
            || self.last == Some(tick)
        {
            return;
        }
        self.last = Some(tick);
        if let Some(response) = crate::common_defense::respond(w, j) {
            self.note(tick, response.describe(w));
        }
        if let Some(recovery) = crate::reclamation::respond(w, j) {
            self.note(tick, recovery.describe(w));
        }
        if let Some(appeal) = crate::renown::respond(w, j) {
            self.note(tick, appeal.describe(w));
        }
        let civ = w.civilizations();
        let towns = civ.towns();
        if towns.is_empty() {
            return;
        }
        // The player has at least twelve ticks to respond to an omen.
        // Alternate hearings with ordinary meetings, preserving the turn
        // of every town even if several circles find new names together.
        let due = if tick % 8 == 0 {
            self.circles
                .iter()
                .filter_map(|(&id, c)| {
                    c.meeting_due
                        .filter(|&when| when <= tick)
                        .map(|when| (when, id))
                })
                .min()
        } else {
            None
        };
        let t = if let Some((_, id)) = due {
            let Some(t) = towns
                .iter()
                .find(|t| t.id == id && civ.population(t.id) > 0)
            else {
                self.circles.remove(&id);
                return;
            };
            t
        } else {
            let Some(t) = (0..towns.len())
                .map(|i| &towns[(self.cursor + i) % towns.len()])
                .find(|t| {
                    self.circles
                        .get(&t.id)
                        .map_or(true, |c| c.meeting_due.is_none())
                        && civ.population(t.id) > 0
                })
            else {
                return;
            };
            self.cursor = t.id as usize % towns.len();
            t
        };
        if let Some(c) = self.circles.get_mut(&t.id) {
            c.meeting_due = None;
        }
        let ids: Vec<_> = civ
            .workers()
            .iter()
            .filter(|a| a.hp > 0 && a.town == t.id)
            .take(48)
            .map(|a| a.id)
            .collect();
        let seed = w.seed();
        let trait_key = |id: u32| mix(seed ^ 0x6094_d2cc_eb38_93da ^ u64::from(id));
        let Some(&speaker) = ids.iter().max_by_key(|&&id| trait_key(id)) else {
            return;
        };
        let city = w
            .town_name(t.id)
            .unwrap_or_else(|| format!("Town {}", t.id));
        if !self
            .circles
            .get(&t.id)
            .is_some_and(|c| ids.contains(&c.speaker))
        {
            let strain = Strain::read(w, t, speaker);
            let d = if strain.fire {
                Domain::Embers
            } else if strain.flood {
                Domain::Tides
            } else if strain.deaths > 0 || strain.war {
                Domain::Silence
            } else {
                Domain::Harvest
            };
            let name = worker_name(speaker, t.culture);
            self.note(
                tick,
                format!(
                    "{name} began copying the signs of {} in {city}, {}.",
                    deity(seed, d),
                    strain.motive()
                ),
            );
            self.circles.insert(
                t.id,
                Circle {
                    speaker,
                    name,
                    devotees: Vec::new(),
                    research: 0,
                    resentment: 0,
                    prayers: 0,
                    unanswered: 0,
                    last_loss: None,
                    discovery: false,
                    meeting_due: None,
                    omen: false,
                    domain: d,
                },
            );
        }
        let c = self.circles.get_mut(&t.id).unwrap();
        let mut strain = Strain::read(w, t, c.speaker);
        if let Some((lost, role, person)) = w.mourning(c.speaker) {
            strain.mourning = true;
            if c.last_loss != Some(lost) {
                c.last_loss = Some(lost);
                let name = c.name.clone();
                if c.omen || c.discovery {
                    c.meeting_due = Some(tick.saturating_add(12));
                }
                self.note(
                    tick,
                    format!("{name} left a lamp in {city} for their {role}, {person}."),
                );
                return;
            }
        }
        let memories = civ
            .neural_snapshot(c.speaker)
            .map_or(0, |b| b.memory_total_records.min(4) as u16);
        c.devotees.retain(|id| ids.contains(id));
        if let Some(&id) = ids.iter().find(|&&i| {
            i != c.speaker
                && !c.devotees.contains(&i)
                && (trait_key(i) >> 24) % 9 < u64::from(4 + strain.pain().min(5))
        }) {
            c.devotees.push(id);
        }
        let mind = trait_key(c.speaker);
        let oracle = mix(seed ^ tick.rotate_left(22) ^ mind);
        let sheltered = civ.is_fortified(t.id) && t.food > 20;
        let forbidden = forbidden_name(seed, c.speaker, c.domain);
        let mut report = None;
        if c.omen && !sheltered && strain.pain() > 0 && c.devotees.len() >= 2 {
            if let Some(leader) = civ
                .leader(t.id)
                .map(|l| l.worker_id)
                .filter(|&id| id != c.speaker)
            {
                let objector = c
                    .devotees
                    .iter()
                    .filter(|&&id| id != leader)
                    .find_map(|&id| {
                        challenge(trait_key(id), trait_key(leader), strain)
                            .map(|decision| (id, decision))
                    });
                if let Some((id, decision)) = objector {
                    let witness = worker_name(id, t.culture);
                    let ruler = worker_name(leader, t.culture);
                    let name = c.name.clone();
                    match decision {
                        Petition::Ignored => {
                            report = Some(format!(
                            "{ruler} dismissed {witness}’s warning about {forbidden} in {city}."
                        ))
                        }
                        Petition::Hearing | Petition::Seizure => {
                            c.omen = false;
                            c.unanswered = 0;
                            let response = if decision == Petition::Hearing {
                                c.resentment = 0;
                                format!("{ruler} heard {name} before the council. The circle put away the seal of {forbidden}.")
                            } else {
                                c.research = 0;
                                c.discovery = false;
                                c.resentment = c.resentment.saturating_add(6);
                                c.devotees.clear();
                                format!("{ruler} seized {name}’s pages. The circle scattered, but the anger remains.")
                            };
                            self.note(tick, format!("{witness} spoke out in {city}. {response}"));
                            return;
                        }
                    }
                }
            }
        }
        let result = c.deliberate(strain, mind, 1 + memories, oracle, sheltered);
        if matches!(result, Outcome::Discover | Outcome::Warning) {
            c.meeting_due = Some(tick.saturating_add(12));
        }
        let god = deity(seed, c.domain);
        let name = c.name.clone();
        let (x, y) = (t.x, t.y);
        let kind = c.domain;
        // A blessing in another district cannot silently dissolve a
        // dangerous local rite. Keep a separate limit on actual breaches.
        let within_truce = if result == Outcome::Breach {
            self.breach_at.is_some_and(|p| tick.saturating_sub(p) < 192)
        } else {
            self.answered_at
                .is_some_and(|p| tick.saturating_sub(p) < 96)
        };
        let msg=match result{
            Outcome::Study=>return,
            Outcome::Discover=>{
                let missed=if c.unanswered==1 {"one unanswered petition".to_owned()}else{format!("{} unanswered petitions",c.unanswered)};
                format!("After {missed}, {name} found the name of {forbidden} beneath a prayer to {god} in {city}.")
            },
            Outcome::Warning=>format!("{name} gathered {} followers in {city}. A forbidden rite for {forbidden} is forming. Peace, food or a stocked fort can turn them back.",c.devotees.len()),
            Outcome::Reconcile=>format!("{name} abandoned the rite. The circle in {city} reconciled."),
            Outcome::Silence=>format!("{name} prayed {}. {god} stayed silent.",strain.motive()),
            Outcome::Breach if within_truce=>format!("The last breach left the seal cold. {name} could not call {forbidden} into {city}."),
            Outcome::Bless if within_truce=>format!("The last answer still echoes. {god} passed over {city}."),
            Outcome::Bless=>{
                let power=kind.blessing();
                let command=Command::Power{x,y,power,direction:Direction::North,brush:None};
                if j.commit(w,command).is_err(){return;}
                self.answered_at=Some(tick);
                format!("{god} answered {name} in {city} with {}.",crate::powers::CATALOG.iter().find(|i|i.power==power).unwrap().name)
            }
            Outcome::Breach=>{
                let beast=if mind&1==0{CalamityKind::Cindercoil}else{CalamityKind::Flintskitter};
                // Use only real surveyed native anchors. Never move the breach
                // into another town when local conditions cannot support it.
                let mut landed=false;
                for (dx,dy) in [(0,0),(2,0),(0,2),(-2,0),(0,-2),(3,3),(-3,-3)]{
                    let (Some(x),Some(y))=(x.checked_add_signed(dx),y.checked_add_signed(dy))else{continue;};
                    if j.commit(w,Command::Summon{kind:beast,x,y}).is_ok(){landed=true;break;}
                }
                if landed{
                    self.breach_at=Some(tick);
                    format!("{} emerged in {city} after {name} broke the seal of {forbidden}.",beast.label())
                }else{format!("The ground in {city} rejected {name}’s rite.")}
            }
        };
        if let Some(warning) = report {
            self.note(tick, warning);
        }
        self.note(tick, msg);
    }

    pub fn listening(&self) -> bool {
        self.listening
    }
    /// Snapshot for the current world and listening session, in town order.
    /// A speaker reveals the public deity when copying its signs. Discovery
    /// refers to a separate forbidden name, which stays off this map. The
    /// caller must refresh after a roster change or an observer reset.
    pub fn map_circles(&self, w: &World) -> Vec<PrayerCircle> {
        let civ = w.civilizations();
        if !self.listening
            || !w.is_frontier()
            || civ.peaceful()
            || self.last.is_none_or(|t| t > w.tick())
        {
            return Vec::new();
        }
        let roster = civ.workers();
        // This is a read between meetings. Recheck residents rather than
        // waiting for the council to notice a death or a change of town.
        self.circles
            .iter()
            .filter_map(|(&town, circle)| {
                let t = civ.towns().get(town.checked_sub(1)? as usize)?;
                if t.id != town || t.residents == 0 {
                    return None;
                }
                let resident = |id| {
                    roster
                        .binary_search_by_key(&id, |a| a.id)
                        .ok()
                        .is_some_and(|i| roster[i].hp > 0 && roster[i].town == town)
                };
                if !resident(circle.speaker) {
                    return None;
                }
                // Enrollment already guarantees unique IDs. Suppress solitary
                // researchers and circles scattered by a seizure.
                let devotees = circle
                    .devotees
                    .iter()
                    .filter(|&&id| id != circle.speaker && resident(id))
                    .count() as u32;
                if devotees == 0 {
                    return None;
                }
                Some(PrayerCircle {
                    town,
                    name: deity(w.seed(), circle.domain),
                    speaker: circle.name.clone(),
                    devotees,
                    domain: match circle.domain {
                        Domain::Harvest => "Harvest",
                        Domain::Embers => "Embers",
                        Domain::Tides => "Tides",
                        Domain::Silence => "Silence",
                    },
                    sign: circle.domain.sign(),
                })
            })
            .collect()
    }

    /// Return the most urgent living speakers first. Resolve identity
    /// against the current roster, since flight or death can end a circle
    /// between meetings. The Android player rechecks the ID on selection.
    pub fn speakers(&self, w: &World) -> String {
        if !w.is_frontier() || w.civilizations().peaceful() || self.circles.is_empty() {
            return String::new();
        }
        let mut circles = self.circles.iter().collect::<Vec<_>>();
        circles
            .sort_by_key(|(id, c)| (!c.omen, !c.discovery, std::cmp::Reverse(c.resentment), **id));
        let mut text = String::new();
        let civ = w.civilizations();
        let mut count = 0;
        for (&town, c) in circles {
            let Ok(index) = civ.workers().binary_search_by_key(&c.speaker, |a| a.id) else {
                continue;
            };
            let resident = &civ.workers()[index];
            if resident.hp == 0 || resident.town != town || c.speaker == 0 || c.speaker > 16_777_215
            {
                continue;
            }
            let Some(t) = civ.towns().iter().find(|t| t.id == town) else {
                continue;
            };
            let mut strain = Strain::read(w, t, c.speaker);
            strain.mourning = w.mourning(c.speaker).is_some();
            let city = w.town_name(town).unwrap_or_else(|| format!("Town {town}"));
            let activity = if c.omen {
                format!("Rite from tick {}", c.meeting_due.unwrap_or(w.tick()))
            } else if c.discovery {
                format!("Studying {}", forbidden_name(w.seed(), c.speaker, c.domain))
            } else {
                format!("Petitioning {}", deity(w.seed(), c.domain))
            };
            let line = format!(
                "{}|{}|{} · {} {} · {}",
                c.speaker,
                c.name,
                city,
                c.devotees.len(),
                if c.devotees.len() == 1 {
                    "witness"
                } else {
                    "witnesses"
                },
                activity
            );
            let row = format!("{line} {}\n", strain.motive());
            if text.len() + row.len() > 30 * 1024 {
                break;
            }
            text.push_str(&row);
            count += 1;
            if count == 48 {
                break;
            }
        }
        text
    }

    pub fn account(&self, w: &World) -> String {
        if !w.is_frontier() || w.civilizations().peaceful() {
            return "Unavailable\nChoose a standard Frontier world. Peaceful worlds and historical saves remain undisturbed.".to_owned();
        }
        let mut out = if self.listening {
            "Awake\n".to_owned()
        } else {
            "Quiet\n".to_owned()
        };
        for d in [
            Domain::Harvest,
            Domain::Embers,
            Domain::Tides,
            Domain::Silence,
        ] {
            let _ = writeln!(out, "{} · {}", deity(w.seed(), d), d.sign());
        }
        if !self.circles.is_empty() {
            out.push_str("\nLocal circles\n");
            for (&id, c) in self.circles.iter().take(12) {
                let city = w.town_name(id).unwrap_or_else(|| format!("Town {id}"));
                let _ = writeln!(
                    out,
                    "{} · {} · Witnesses {} · {}{}",
                    city,
                    c.name,
                    c.devotees.len(),
                    deity(w.seed(), c.domain),
                    if c.omen { " · forbidden rite" } else { "" }
                );
            }
        }
        // Keep dangerous circles discoverable even when the town list is full.
        let mut notices = self
            .circles
            .iter()
            .filter(|(_, c)| c.omen || c.discovery)
            .collect::<Vec<_>>();
        notices.sort_by_key(|(id, c)| (!c.omen, std::cmp::Reverse(c.resentment), **id));
        if !notices.is_empty() {
            let _ = writeln!(
                out,
                "\nHidden names · {} {}",
                notices.len(),
                if notices.len() == 1 {
                    "circle"
                } else {
                    "circles"
                }
            );
            for (&id, c) in notices.into_iter().take(4) {
                let city = w.town_name(id).unwrap_or_else(|| format!("Town {id}"));
                let _ = writeln!(
                    out,
                    "{city} · {} · {} · {} unanswered · {}",
                    c.name,
                    forbidden_name(w.seed(), c.speaker, c.domain),
                    c.unanswered,
                    if c.omen {
                        format!("rite from tick {}", c.meeting_due.unwrap_or(w.tick()))
                    } else {
                        "studying".into()
                    }
                );
            }
        }
        for event in self.events.iter().rev().take(8) {
            let _ = write!(out, "\n{event}\n");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{civilizations::Culture, Preset};

    #[test]
    fn danger_needs_recruits_and_can_be_prevented() {
        for (defended, result) in [(false, Outcome::Breach), (true, Outcome::Reconcile)] {
            let strain = Strain {
                deaths: 3,
                war: true,
                ..Default::default()
            };
            let mind = 4 << 16;
            let mut c = Circle {
                speaker: 1,
                name: "Scholar".into(),
                devotees: vec![2],
                research: 24,
                resentment: 22,
                prayers: 0,
                unanswered: 0,
                last_loss: None,
                discovery: false,
                meeting_due: None,
                omen: false,
                domain: Domain::Silence,
            };
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Study);
            c.devotees.push(3);
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Silence);
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Discover);
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Warning);
            assert_eq!(c.deliberate(strain, mind, 3, 9, defended), result);
        }
    }

    #[test]
    fn a_witness_needs_a_voice_and_the_leader_can_refuse() {
        let doubt = (7 << 32) | (6 << 12);
        assert_eq!(challenge(0, 6 << 8, Strain::default()), None);
        assert_eq!(
            challenge(doubt, 6 << 8, Strain::default()),
            Some(Petition::Hearing)
        );
        assert_eq!(
            challenge(doubt, 6 << 24, Strain::default()),
            Some(Petition::Seizure)
        );
        assert_eq!(
            challenge(doubt, 0, Strain::default()),
            Some(Petition::Ignored)
        );
        let marginal = (4 << 32) | (3 << 12);
        assert_eq!(
            challenge(marginal, 6 << 8, Strain::default()),
            Some(Petition::Hearing)
        );
        assert_eq!(
            challenge(
                marginal,
                6 << 8,
                Strain {
                    mourning: true,
                    ..Default::default()
                }
            ),
            None
        );
    }

    // Use ordinary Landfall positions and the same observer as the Android host.
    fn observed_settlements() -> (Pantheon, World, Journal) {
        let mut w = World::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        for (culture, x, y) in [(Culture::Verdant, 16, 19), (Culture::Stonekin, 48, 48)] {
            j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
        }
        let mut p = Pantheon::default();
        assert!(p.map_circles(&w).is_empty());
        assert!(!p.listening());
        assert!(p.set_listening(&w, true));
        assert!(p.map_circles(&w).is_empty());
        for _ in 0..8 {
            j.advance(&mut w).unwrap();
            p.observe(&mut w, &mut j);
        }
        (p, w, j)
    }

    #[test]
    fn circle_map_shows_only_public_current_prayers_and_never_reawakens_them() {
        let (mut p, w, j) = observed_settlements();
        let history = p.account(&w);
        let saved = j.encode();
        let state = w.canonical_bytes().unwrap();
        let circles = p.map_circles(&w);
        assert_eq!(circles.len(), 2);
        assert_eq!(circles[0].town, 1);
        assert_eq!(circles[1].town, 2);
        for row in &circles {
            let c = &p.circles[&row.town];
            assert!(!c.discovery);
            assert_eq!(row.devotees, 1);
            assert_eq!(row.speaker, c.name);
            assert_eq!(row.domain, "Harvest");
            assert_eq!(row.sign, "the split ear of grain");
            assert_eq!(row.name, deity(w.seed(), c.domain));
            assert!(history.contains(&format!("{} · {}", row.name, row.sign)));
            assert!(!format!("{row:?}").contains(&forbidden_name(w.seed(), c.speaker, c.domain)));
        }
        assert_eq!(p.map_circles(&w), circles);
        assert_eq!(p.account(&w), history);
        assert_eq!(j.encode(), saved);
        assert_eq!(w.canonical_bytes().unwrap(), state);
        assert!(p.set_listening(&w, false));
        assert!(p.map_circles(&w).is_empty());
        assert!(!p.listening());
        let (_, reopened) = Journal::reopen(&saved).unwrap();
        let mut reset = Pantheon::default();
        assert!(reset.set_listening(&reopened, true));
        assert!(reset.map_circles(&reopened).is_empty());
        assert_eq!(reopened.canonical_bytes().unwrap(), state);
    }

    #[test]
    fn map_filters_stale_rosters_between_turns_and_suppresses_scattered_circles() {
        let (mut p, w, _) = observed_settlements();
        let first = p.map_circles(&w)[0].clone();
        let other = p.circles[&2].speaker;
        // Simulate stale meeting records without editing the world's residents.
        let old = p.circles.get_mut(&1).unwrap();
        old.devotees.extend([other, old.speaker, u32::MAX]);
        assert_eq!(p.map_circles(&w)[0], first);
        p.circles.get_mut(&2).unwrap().speaker = u32::MAX;
        assert_eq!(p.map_circles(&w), vec![first]);
        p.circles.get_mut(&1).unwrap().devotees.clear();
        assert!(p.map_circles(&w).is_empty());
        p.circles.get_mut(&1).unwrap().devotees.push(other);
        assert!(p.map_circles(&w).is_empty());
    }

    #[test]
    fn prayer_effects_use_portable_replay() {
        let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut p = Pantheon::default();
        assert!(!p.set_listening(
            &World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
            true
        ));
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
        }
        let start = j.encode().len();
        assert!(p.set_listening(&w, true));
        for _ in 0..512 {
            j.advance(&mut w).unwrap();
            let prior = p.events.back().cloned();
            p.observe(&mut w, &mut j);
            if p.events.back() != prior.as_ref() {
                eprintln!("{}", p.events.back().unwrap());
            }
            let n = p.events.len();
            p.observe(&mut w, &mut j);
            assert_eq!(n, p.events.len());
        }
        eprintln!("{}", p.account(&w));
        assert!(p.answered_at.is_some() && j.encode().len() > start);
        let (log, restored) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(j.encode(), log.encode());
        assert!(w.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
    }
}
