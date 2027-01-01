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

#[derive(Default)]
pub struct Pantheon {
    listening: bool,
    circles: BTreeMap<u32, Circle>,
    events: VecDeque<String>,
    cursor: usize,
    last: Option<u64>,
    answered_at: Option<u64>,
}

struct Circle {
    speaker: u32,
    name: String,
    devotees: Vec<u32>,
    research: u16,
    resentment: u16,
    prayers: u16,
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
            + u16::from(self.hunger) * 2
            + u16::from(self.war) * 2
            + u16::from(self.fire || self.flood) * 4
    }
    fn motive(self) -> &'static str {
        if self.fire {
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
    Warning,
    Reconcile,
    Bless,
    Breach,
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
            return Outcome::Breach;
        }
        if !restrained
            && self.resentment >= 20
            && self.research >= 18
            && self.prayers >= 2
            && fervour >= mercy
        {
            self.omen = true;
            return Outcome::Warning;
        }
        if answer % 10 < u64::from(2 + mercy / 2) {
            self.resentment = self.resentment.saturating_sub(8);
            self.research = 0;
            Outcome::Bless
        } else {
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
        let civ = w.civilizations();
        let towns = civ.towns();
        if towns.is_empty() {
            return;
        }
        // Rotate work and cap the community sample. A treaty, death or
        // departure can break an existing circle on its next meeting.
        let Some(t) = (0..towns.len())
            .map(|i| &towns[(self.cursor + i) % towns.len()])
            .find(|t| civ.population(t.id) > 0)
        else {
            return;
        };
        self.cursor = t.id as usize % towns.len();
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
                    omen: false,
                    domain: d,
                },
            );
        }
        let c = self.circles.get_mut(&t.id).unwrap();
        let strain = Strain::read(w, t, c.speaker);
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
        let result = c.deliberate(strain, mind, 1 + memories, oracle, sheltered);
        let god = deity(seed, c.domain);
        let name = c.name.clone();
        let (x, y) = (t.x, t.y);
        let kind = c.domain;
        let within_truce = self
            .answered_at
            .is_some_and(|prev| tick.saturating_sub(prev) < 96);
        let msg=match result{
            Outcome::Study=>return,
            Outcome::Warning=>format!("{name} gathered {} followers in {city}. A forbidden rite is forming. Peace, food or a stocked fort can turn them back.",c.devotees.len()),
            Outcome::Reconcile=>format!("{name} abandoned the rite. The circle in {city} reconciled."),
            Outcome::Silence=>format!("{name} prayed {}. {god} stayed silent.",strain.motive()),
            Outcome::Breach|Outcome::Bless if within_truce=>format!("The last answer still echoes. {god} passed over {city}."),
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
                    self.answered_at=Some(tick);
                    format!("{} emerged in {city} after {name} broke the seal of {god}.",beast.label())
                }else{format!("The ground in {city} rejected {name}’s rite.")}
            }
        };
        self.note(tick, msg);
    }

    pub fn listening(&self) -> bool {
        self.listening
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
                omen: false,
                domain: Domain::Silence,
            };
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Study);
            c.devotees.push(3);
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Silence);
            assert_eq!(c.deliberate(strain, mind, 3, 9, false), Outcome::Warning);
            assert_eq!(c.deliberate(strain, mind, 3, 9, defended), result);
        }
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
            p.observe(&mut w, &mut j);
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
