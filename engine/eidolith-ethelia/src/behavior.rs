//! CORTEX & MNEMOSYNE Integration — 16-trait personality vectors, 3-tier
//! intelligence (`Tier0ReflexSwarm`, `Tier1UtilityAgent`, `Tier2CortexCognitive`),
//! bounded persistent agent memories, and emergent visitor trust/companionship arcs.

use crate::blueprint::ExpressedOrganism;
use crate::taxonomy::StreamDomain;
use eidolith::cortex::{
    ActivationKind, ControllerMode, CortexRuntime, FallbackPolicy, NetworkDescriptor,
};
use eidolith::mnemosyne::{
    EpisodeRecord, MemoryBudgetConfig, MemoryStore, Provenance, SpatialRecord,
};
use eidolith_prometheus::math::{clamp, SeedRng};

/// Sixteen independent `[0, 1]` personality traits (Section IX).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonalityVector {
    pub curiosity: f32,
    pub confidence: f32,
    pub caution: f32,
    pub playfulness: f32,
    pub sociability: f32,
    pub independence: f32,
    pub aggression: f32,
    pub patience: f32,
    pub territoriality: f32,
    pub loyalty: f32,
    pub fear: f32,
    pub boldness: f32,
    pub intelligence: f32,
    pub adaptability: f32,
    pub exploration: f32,
    pub resource_focus: f32,
}

impl PersonalityVector {
    pub fn from_organism(org: &ExpressedOrganism) -> Self {
        let mut rng = SeedRng::new(org.blueprint.key.domain_seed(StreamDomain::BehaviorCortex) ^ 0xBE4A);
        let jitter = |r: &mut SeedRng, base: f32| clamp(base + r.signed() * 0.14, 0.0, 1.0);
        let confidence = clamp(0.5 + (org.aggression + org.sociability - org.caution) * 0.35 + rng.signed() * 0.1, 0.0, 1.0);
        let fear = clamp(org.caution * 0.72 + (1.0 - confidence) * 0.28, 0.0, 1.0);
        let boldness = clamp(1.0 - fear * 0.75, 0.0, 1.0);
        Self {
            curiosity: org.curiosity,
            confidence,
            caution: org.caution,
            playfulness: org.playfulness,
            sociability: org.sociability,
            independence: clamp(1.0 - org.sociability * 0.65 + rng.signed() * 0.15, 0.0, 1.0),
            aggression: org.aggression,
            patience: jitter(&mut rng, 0.55 - org.aggression * 0.25),
            territoriality: org.territoriality,
            loyalty: jitter(&mut rng, org.sociability * 0.7 + 0.15),
            fear,
            boldness,
            intelligence: clamp((org.intelligence_tier as f32 + 0.5) / 3.0 + rng.signed() * 0.08, 0.0, 1.0),
            adaptability: jitter(&mut rng, 0.55),
            exploration: jitter(&mut rng, org.curiosity * 0.72 + 0.15),
            resource_focus: jitter(&mut rng, 0.55),
        }
    }

    pub fn labels_and_values(&self) -> [(&'static str, f32); 16] {
        [
            ("CURIOSITY", self.curiosity),
            ("CONFIDENCE", self.confidence),
            ("CAUTION", self.caution),
            ("PLAYFUL", self.playfulness),
            ("SOCIABLE", self.sociability),
            ("INDEPEND", self.independence),
            ("AGGRESS", self.aggression),
            ("PATIENCE", self.patience),
            ("TERRITOR", self.territoriality),
            ("LOYALTY", self.loyalty),
            ("FEAR", self.fear),
            ("BOLDNESS", self.boldness),
            ("INTEL", self.intelligence),
            ("ADAPT", self.adaptability),
            ("EXPLORE", self.exploration),
            ("FORAGE", self.resource_focus),
        ]
    }
}

/// Three intelligence execution tiers scaled by organism cognitive capacity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntelligenceTier {
    Tier0ReflexSwarm,
    Tier1UtilityAgent,
    Tier2CortexCognitive,
}

impl IntelligenceTier {
    pub const fn from_org(org: &ExpressedOrganism) -> Self {
        match org.intelligence_tier {
            0 => Self::Tier0ReflexSwarm,
            1 => Self::Tier1UtilityAgent,
            _ => Self::Tier2CortexCognitive,
        }
    }
}

/// High-level autonomous actions chosen by utility or CORTEX neural scoring.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum CreatureAction {
    Forage = 0,
    Pollinate = 1,
    CultivateFungi = 2,
    Explore = 3,
    Socialize = 4,
    Rest = 5,
    SeekShelter = 6,
    Hide = 7,
    InvestigateVisitor = 8,
    FollowCompanion = 9,
    DefendTerritory = 10,
    Flee = 11,
}

/// Compact local sensory input fed to decision functions.
#[derive(Clone, Copy, Debug)]
pub struct SensoryContext {
    pub energy: f32,
    pub fatigue: f32,
    pub food_nearby: f32,
    pub threat_nearby: f32,
    pub ally_nearby: f32,
    pub visitor_nearby: f32,
    pub visitor_trust: f32, // -1..+1 from MNEMOSYNE
    pub night_factor: f32,
    pub shelter_nearby: f32,
}

/// Compute personality-weighted utility action (Tier 1).
pub fn choose_utility_action(p: &PersonalityVector, s: &SensoryContext) -> CreatureAction {
    let scores = [
        (CreatureAction::Forage, (1.0 - s.energy) * (0.55 + p.resource_focus * 0.65) + s.food_nearby * 0.4),
        (CreatureAction::Pollinate, s.food_nearby * 0.45 * (1.0 - s.night_factor * 0.6)),
        (CreatureAction::CultivateFungi, s.night_factor * 0.35 + (1.0 - s.threat_nearby) * p.patience * 0.35),
        (CreatureAction::Explore, p.exploration * 0.65 * (1.0 - s.fatigue * 0.6) * (1.0 - s.threat_nearby)),
        (CreatureAction::Socialize, s.ally_nearby * p.sociability * 0.90),
        (CreatureAction::Rest, s.fatigue * 1.15),
        (CreatureAction::SeekShelter, s.threat_nearby * s.shelter_nearby * p.caution * 0.95),
        (CreatureAction::Hide, s.visitor_nearby * (1.0 - s.visitor_trust).max(0.0) * p.caution * 1.05),
        (CreatureAction::InvestigateVisitor, s.visitor_nearby * p.curiosity * (0.5 + s.visitor_trust * 0.5) * (1.0 - p.fear * 0.5)),
        (CreatureAction::FollowCompanion, s.visitor_nearby * (s.visitor_trust - 0.35).max(0.0) * (0.7 + p.loyalty * 0.8) * 1.4),
        (CreatureAction::DefendTerritory, s.threat_nearby * p.territoriality * p.aggression * 1.1),
        (CreatureAction::Flee, s.threat_nearby * p.fear * (1.35 - p.boldness * 0.55)),
    ];
    let mut best = CreatureAction::Rest;
    let mut best_s = f32::NEG_INFINITY;
    for (act, val) in scores {
        if val > best_s {
            best_s = val;
            best = act;
        }
    }
    best
}

/// Trust relationship milestones with a recurring visitor (Section X).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum RelationshipStage {
    ShyHiding,
    WaryObserver,
    CuriousPeeking,
    Approaching,
    TrustedCompanion,
}

impl RelationshipStage {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ShyHiding => "Shy/Hiding",
            Self::WaryObserver => "Wary Observer",
            Self::CuriousPeeking => "Curious/Peeking",
            Self::Approaching => "Approaching",
            Self::TrustedCompanion => "Trusted Companion",
        }
    }
}

/// Stateful cognitive agent wrapping a real `eidolith::cortex::CortexRuntime`
/// recurrent neural controller AND bounded `eidolith::mnemosyne::MemoryStore` slot.
pub struct CognitiveCompanionSim {
    pub world_id: u64,
    pub cortex: CortexRuntime,
    pub memories: MemoryStore,
    template: eidolith::cortex::TemplateHandle,
    agents: Vec<(u64, eidolith::cortex::AgentHandle, PersonalityVector, RelationshipStage, f32)>,
}

impl CognitiveCompanionSim {
    pub fn new(world_seed: u64) -> Self {
        let mut cortex = CortexRuntime::new(world_seed, 128);
        let desc = NetworkDescriptor::dense_seeded(
            0xE74E_11A0,
            12,
            16,
            8,
            true,
            ActivationKind::Tanh,
            ActivationKind::Tanh,
            world_seed,
            0.22,
        )
        .expect("valid CORTEX descriptor");
        let template = cortex.register_template(&desc).expect("register template");
        let memories = MemoryStore::new(MemoryBudgetConfig::compact());
        Self { world_id: world_seed, cortex, memories, template, agents: Vec::new() }
    }

    pub fn add_individual(&mut self, agent_id: u64, p: PersonalityVector) {
        let h = self
            .cortex
            .create_agent(self.template, agent_id, ControllerMode::ActiveLearning, true, self.world_id, 0.05)
            .expect("create CORTEX agent");
        let _ = self.cortex.set_fallback_policy(h, FallbackPolicy::FixedAction(0));
        self.memories.ensure_agent(agent_id).expect("ensure MNEMOSYNE memory");
        let init_trust = -0.15 + p.curiosity * 0.18 - p.caution * 0.22;
        let stage = if p.caution > 0.65 {
            RelationshipStage::ShyHiding
        } else {
            RelationshipStage::WaryObserver
        };
        self.agents.push((agent_id, h, p, stage, init_trust));
    }

    /// Deliver one visitor encounter (`peaceful = true` or startling + optional gift)
    /// and advance both `MNEMOSYNE` social/episodic memory and `CORTEX` learning!
    pub fn record_visitor_encounter(
        &mut self,
        tick: u64,
        visitor_id: u64,
        peaceful: bool,
        brought_gift: bool,
    ) -> Vec<(u64, f32, RelationshipStage, CreatureAction)> {
        let mut results = Vec::with_capacity(self.agents.len());
        let mask = [true; 8];

        for (agent_id, handle, p, stage, trust_state) in &mut self.agents {
            let delta = if peaceful {
                let gift_bonus = if brought_gift { 0.24 } else { 0.0 };
                (0.11 + p.curiosity * 0.14 + p.playfulness * 0.10 + gift_bonus) * (1.15 - p.caution * 0.55)
            } else {
                -(0.28 + p.fear * 0.18)
            };

            let new_trust = clamp(*trust_state + delta, -1.0, 1.0);
            *trust_state = new_trust;

            self.memories
                .record_social_interaction(*agent_id, visitor_id, peaceful, tick)
                .expect("record social");

            self.memories
                .record_episode(
                    *agent_id,
                    EpisodeRecord {
                        tick,
                        kind_id: if brought_gift { 3 } else if peaceful { 1 } else { 2 },
                        cell_x: 0,
                        cell_y: 0,
                        other_actor: visitor_id,
                        valence: delta,
                        significance: if brought_gift { 9 } else { 5 },
                    },
                )
                .expect("record episode");

            if peaceful && new_trust > 0.2 {
                self.memories
                    .record_spatial(
                        *agent_id,
                        SpatialRecord {
                            cell_x: 4,
                            cell_y: 2,
                            tag_id: 7,
                            confidence: clamp(new_trust, 0.2, 1.0),
                            observed_tick: tick,
                            expiry_tick: tick + 500,
                            provenance: Provenance::ObservedFact,
                            priority: 6,
                        },
                    )
                    .expect("record spatial");
            }

            // Update CORTEX recurrent brain & reward-modulated Hebbian trace
            let obs = [
                new_trust,
                p.curiosity,
                p.caution,
                p.playfulness,
                p.loyalty,
                if peaceful { 1.0 } else { -1.0 },
                if brought_gift { 1.0 } else { 0.0 },
                0.5,
                0.6,
                0.2,
                0.3,
                clamp((tick as f32) / 500.0, 0.0, 1.0),
            ];
            let _ = self.cortex.observe_snapshot(*handle, &obs);
            let exec = self
                .cortex
                .infer_single(*handle, tick, &mask)
                .map(|prop| prop.selected_action)
                .unwrap_or(0);
            let _ = self.cortex.record_outcome(*handle, exec, if peaceful { 0.6 } else { -0.7 }, tick);
            let _ = self.cortex.apply_learning_budgeted(*handle, tick);

            *stage = if new_trust < -0.10 {
                RelationshipStage::ShyHiding
            } else if new_trust < 0.14 {
                RelationshipStage::WaryObserver
            } else if new_trust < 0.36 {
                RelationshipStage::CuriousPeeking
            } else if new_trust < 0.62 {
                RelationshipStage::Approaching
            } else {
                RelationshipStage::TrustedCompanion
            };

            let act = choose_utility_action(
                p,
                &SensoryContext {
                    energy: 0.72,
                    fatigue: 0.20,
                    food_nearby: 0.35,
                    threat_nearby: if peaceful { 0.0 } else { 0.85 },
                    ally_nearby: 0.30,
                    visitor_nearby: 1.0,
                    visitor_trust: new_trust,
                    night_factor: 0.35,
                    shelter_nearby: 0.65,
                },
            );
            results.push((*agent_id, new_trust, *stage, act));
        }
        results
    }

    pub fn tracked_memory_bytes(&self) -> usize {
        self.memories.tracked_bytes()
    }
}
