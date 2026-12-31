#![forbid(unsafe_code)]

pub mod bestiary;
pub mod calamities;
pub mod civilizations;
pub mod hud;
pub mod journal;
pub mod observatory;
pub mod political;
pub mod powers;
pub mod presentation;
pub mod soundscape;
pub mod studio;
pub mod studio_view;
pub mod terrain;
pub mod trait_cards;
pub mod view;
pub mod waves;

use eidolith::{
    aegis_governor::{
        AegisBudgetDecision, AegisGovernor, AegisProfile, HostHardwareLimits, HostTelemetryInput,
    },
    atlas::{AtlasError, AtlasStreamer, MemoryAtlasBackend},
    chronos::{ChronosConfig, ChronosError, ChronosWorld},
    entropy::{
        EdgePolicy, EntropyCell, EntropyError, EntropyGeometry, EntropyMaterial, EntropyWorld,
    },
    nexus::{CapabilityFlags, NexusEngine, NexusError, NexusSettingsV1, CAP_ENTROPY},
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};
pub use terrain::Preset;

#[derive(Debug)]
pub enum WorldError {
    InvalidSide,
    InvalidTick,
    OutOfBounds,
    UnsupportedMaterial,
    VoyageRejected(civilizations::VoyageError),
    TraitRejected(bestiary::BestiaryError),
    CalamityRejected(calamities::CalamityError),
    Atlas(AtlasError),
    Entropy(EntropyError),
    Chronos(ChronosError),
    Nexus(NexusError),
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WorldError {}

impl From<AtlasError> for WorldError {
    fn from(value: AtlasError) -> Self {
        Self::Atlas(value)
    }
}
impl From<EntropyError> for WorldError {
    fn from(value: EntropyError) -> Self {
        Self::Entropy(value)
    }
}
impl From<ChronosError> for WorldError {
    fn from(value: ChronosError) -> Self {
        Self::Chronos(value)
    }
}
impl From<NexusError> for WorldError {
    fn from(value: NexusError) -> Self {
        Self::Nexus(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Rain,
    Quench,
    Ignite,
    Lava,
    Bloom,
    Blight,
    Paint(EntropyMaterial),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    /// Apply before advancing this tick, indexed from zero.
    pub tick: u64,
    pub x: u16,
    pub y: u16,
    pub tool: Tool,
}

pub struct World {
    seed: u64,
    preset: Preset,
    side: u16,
    nexus: NexusEngine,
    clock: ChronosWorld,
    surface: EntropyWorld,
    atlas: AtlasStreamer,
    paint_overrides: BTreeMap<(u16, u16), u16>,
    governor: AegisGovernor,
    bestiary: bestiary::Bestiary,
    age: powers::PowerState,
    sounds: VecDeque<soundscape::SoundEvent>,
    next_sound_id: u64,
    civilizations: civilizations::Civilizations,
    previous_animals: BTreeMap<u64, (u16, u16)>,
    calamities: calamities::Calamities,
}

impl World {
    pub fn new(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        if !(16..=128).contains(&side) {
            return Err(WorldError::InvalidSide);
        }
        let dim = i32::from(side);
        let mut settings = NexusSettingsV1::minimal_headless(seed);
        settings.world_width = dim;
        settings.world_height = dim;
        settings.requested_capabilities = settings
            .requested_capabilities
            .union(CapabilityFlags(CAP_ENTROPY));
        let mut nexus = NexusEngine::initialize(settings)?;
        nexus.start()?;
        let mut surface = EntropyWorld::new(
            dim,
            dim,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            256,
        )?;
        let cells = terrain::build(seed, preset, side);
        if cells.len() != usize::from(side).pow(2) {
            return Err(WorldError::InvalidSide);
        }
        for (i, cell) in cells.into_iter().enumerate() {
            surface.set_cell((i as i32) % dim, (i as i32) / dim, cell)?;
        }
        let clock = ChronosWorld::new(ChronosConfig::standard(seed))?;
        let atlas = AtlasStreamer::new(
            seed,
            1,
            0,
            1024 * 1024,
            16,
            Arc::new(MemoryAtlasBackend::new()),
        );
        let governor = AegisGovernor::new(
            AegisProfile::Balanced,
            HostHardwareLimits::detect(settings.max_memory_bytes),
        );
        Ok(Self {
            seed,
            preset,
            side,
            nexus,
            clock,
            surface,
            atlas,
            paint_overrides: BTreeMap::new(),
            governor,
            bestiary: bestiary::Bestiary::new(seed, side),
            age: powers::PowerState::default(),
            sounds: VecDeque::new(),
            next_sound_id: 1,
            civilizations: civilizations::Civilizations::new(seed, side),
            previous_animals: BTreeMap::new(),
            calamities: calamities::Calamities::new(side),
        })
    }

    pub fn age(&self) -> powers::Age {
        self.age.age()
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn breed(
        &mut self,
        parent_a: u64,
        parent_b: u64,
        x: u16,
        y: u16,
    ) -> Result<u64, bestiary::BestiaryError> {
        let cell = self.cell(x, y).ok_or(bestiary::BestiaryError::Bounds)?;
        let id = self.bestiary.breed(parent_a, parent_b, x, y, cell)?;
        if let Some(creature) = self.bestiary.get(id) {
            self.note_sound(
                x,
                soundscape::EventKind::Creature {
                    species: creature.kind as u32,
                    individual: id,
                },
            );
        }
        Ok(id)
    }

    pub fn set_age(&mut self, tick: u64, age: powers::Age) -> Result<bool, WorldError> {
        let mut changed = self.age;
        let applied = changed.set_age(self, tick, age)?;
        self.age = changed;
        Ok(applied)
    }

    pub fn bestiary(&self) -> &bestiary::Bestiary {
        &self.bestiary
    }

    pub fn animal_previous_tile(&self, id: u64) -> Option<(u16, u16)> {
        self.previous_animals.get(&id).copied()
    }

    pub fn calamities(&self) -> &calamities::Calamities {
        &self.calamities
    }

    pub fn summon(
        &mut self,
        kind: calamities::CalamityKind,
        x: u16,
        y: u16,
    ) -> Result<u32, WorldError> {
        let surface = &self.surface;
        let id = self
            .calamities
            .summon(kind, x, y, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::CalamityRejected)?;
        self.note_sound(x, soundscape::EventKind::Conflict);
        Ok(id)
    }

    pub fn ward(&mut self, id: u32, x: u16, y: u16) -> Result<u16, WorldError> {
        let hit = self
            .calamities
            .strike(id, x, y)
            .map_err(WorldError::CalamityRejected)?;
        self.note_sound(x, soundscape::EventKind::Conflict);
        Ok((hit * 10.0).round() as u16)
    }

    pub fn cast_affliction(
        &mut self,
        id: u64,
        effect: bestiary::AfflictionEffect,
    ) -> Result<(), WorldError> {
        let x = self
            .bestiary
            .get(id)
            .ok_or(WorldError::TraitRejected(
                bestiary::BestiaryError::MissingIndividual,
            ))?
            .x;
        self.bestiary
            .cast_affliction(id, effect)
            .map_err(WorldError::TraitRejected)?;
        self.note_sound(x, soundscape::EventKind::Bloom);
        Ok(())
    }

    pub fn civilizations(&self) -> &civilizations::Civilizations {
        &self.civilizations
    }

    pub fn launch_voyage(&mut self, origin: u32, destination: u32) -> Result<(), WorldError> {
        let surface = &self.surface;
        self.civilizations
            .launch_voyage(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::VoyageRejected)
    }

    pub fn edit_trait(&mut self, id: u64, slot: u8, value_permille: u16) -> Result<(), WorldError> {
        self.bestiary
            .edit_trait(id, slot, value_permille)
            .map_err(WorldError::TraitRejected)
    }

    pub fn found(&mut self, culture: civilizations::Culture, x: u16, y: u16) -> Option<u32> {
        let surface = &self.surface;
        let id = self.civilizations.found(culture, x, y, |x, y| {
            surface.get_cell(i32::from(x), i32::from(y))
        })?;
        self.note_sound(x, soundscape::EventKind::FoundSettlement);
        Some(id)
    }

    pub fn spawn(
        &mut self,
        kind: bestiary::Kind,
        x: u16,
        y: u16,
    ) -> Result<u64, bestiary::BestiaryError> {
        let cell = self.cell(x, y).ok_or(bestiary::BestiaryError::Bounds)?;
        let id = self.bestiary.spawn(kind, x, y, cell)?;
        self.note_sound(
            x,
            soundscape::EventKind::Creature {
                species: kind as u32,
                individual: id,
            },
        );
        Ok(id)
    }

    pub fn take_sound_events(&mut self) -> Vec<soundscape::SoundEvent> {
        self.sounds.drain(..).collect()
    }

    fn note_sound(&mut self, x: u16, kind: soundscape::EventKind) {
        let id = self.next_sound_id;
        self.next_sound_id = self.next_sound_id.saturating_add(1);
        if self.sounds.len() >= soundscape::MAX_EVENTS {
            self.sounds.pop_front();
        }
        let pan = (f32::from(x) + 0.5) / f32::from(self.side) * 2.0 - 1.0;
        self.sounds.push_back(soundscape::SoundEvent {
            at_ms: 0,
            id,
            pan,
            kind,
        });
    }

    pub fn side(&self) -> u16 {
        self.side
    }
    pub fn tick(&self) -> u64 {
        self.clock.world_tick()
    }
    pub fn cell(&self, x: u16, y: u16) -> Option<EntropyCell> {
        self.surface.get_cell(i32::from(x), i32::from(y))
    }

    /// Host telemetry affects presentation policy, never simulation ticks or saves.
    pub fn presentation_budget(
        &mut self,
        now_us: u64,
        host: Option<HostTelemetryInput>,
    ) -> AegisBudgetDecision {
        self.governor
            .evaluate(now_us, host, 0, self.surface.tracked_bytes() as u64)
    }

    pub fn apply(&mut self, input: Input) -> Result<(), WorldError> {
        if input.tick != self.tick() {
            return Err(WorldError::InvalidTick);
        }
        let Some(mut c) = self.cell(input.x, input.y) else {
            return Err(WorldError::OutOfBounds);
        };
        let old = c;
        match input.tool {
            Tool::Raise => c.elevation_cm = c.elevation_cm.saturating_add(120).min(6_000),
            Tool::Lower => c.elevation_cm = c.elevation_cm.saturating_sub(120).max(-6_000),
            Tool::Rain => {
                c.water_mu = c.water_mu.saturating_add(480).min(32_000);
            }
            Tool::Quench => {
                c.water_mu = c.water_mu.saturating_add(700).min(32_000);
                c.burning = false;
                c.temp_d10 = c.temp_d10.min(250);
            }
            Tool::Ignite => {
                if c.material.is_flammable() && c.fuel_mu > 0 && c.water_mu < 50 {
                    c.temp_d10 = c.temp_d10.max(2_500);
                    c.burning = true;
                }
            }
            Tool::Lava => {
                c.lava_mu = c.lava_mu.saturating_add(480).min(32_000);
                c.temp_d10 = c.temp_d10.max(11_000);
            }
            Tool::Bloom | Tool::Blight => {
                if c.material.is_flammable() && c.water_mu == 0 && c.lava_mu == 0 {
                    let channel = if input.tool == Tool::Bloom { 2 } else { 3 };
                    self.surface.inject_field(
                        i32::from(input.x),
                        i32::from(input.y),
                        channel,
                        850,
                    )?;
                    if c.influence_fields[channel] < 1000 {
                        let effect = if input.tool == Tool::Bloom {
                            soundscape::EventKind::Bloom
                        } else {
                            soundscape::EventKind::Blight
                        };
                        self.note_sound(input.x, effect);
                    }
                }
                return Ok(());
            }
            Tool::Paint(material) => {
                if material == EntropyMaterial::Air
                    || !matches!(
                        material,
                        EntropyMaterial::Soil
                            | EntropyMaterial::Timber
                            | EntropyMaterial::Sand
                            | EntropyMaterial::Stone
                    )
                {
                    return Err(WorldError::UnsupportedMaterial);
                }
                let id = material as u16;
                self.atlas
                    .apply_edit(i64::from(input.x), i64::from(input.y), id)?;
                self.paint_overrides.insert((input.x, input.y), id);
                c.material = material;
                let fertile = material.is_flammable();
                c.vegetation_mu = if fertile { 150 } else { 0 };
                c.fuel_mu = if fertile { 350 } else { 0 };
                c.burning = false;
            }
        }
        self.surface
            .set_cell(i32::from(input.x), i32::from(input.y), c)?;
        if c != old {
            use soundscape::EventKind as E;
            let effect = match input.tool {
                Tool::Rain | Tool::Quench => E::Water,
                Tool::Ignite => E::Ignite,
                Tool::Lava => E::Eruption,
                _ => E::Terrain,
            };
            self.note_sound(input.x, effect);
        }
        Ok(())
    }

    pub fn painted_material(&self, x: u16, y: u16) -> Option<u16> {
        self.paint_overrides.get(&(x, y))?;
        self.atlas
            .sample_authoritative(i64::from(x), i64::from(y))
            .ok()
    }

    pub fn advance(&mut self) -> Result<(), WorldError> {
        self.nexus.check_thread_affinity()?;
        let age = self.age;
        age.apply_age(self)?;
        self.surface.step_tick(None)?;
        self.clock.step_tick(None)?;
        let tick = self.tick();
        let surface = &self.surface;
        self.previous_animals = self
            .bestiary
            .individuals()
            .map(|a| (a.id, (a.x, a.y)))
            .collect();
        self.bestiary
            .step(tick, |x, y| surface.get_cell(i32::from(x), i32::from(y)));
        self.civilizations
            .step(tick, |x, y| surface.get_cell(i32::from(x), i32::from(y)));
        self.calamities
            .step(tick, |x, y| surface.get_cell(i32::from(x), i32::from(y)));
        // Ignition requests come from the engine's projectile outcome or expiry,
        // not from a guessed render position. Limit max per authoritative tick.
        let effects: Vec<_> = self
            .calamities
            .terrain_reactions()
            .iter()
            .take(16)
            .copied()
            .collect();
        for e in effects {
            use eidolith::projectiles::TerrainReactionKind::{Ignite, ScorchBlast};
            if !matches!(e.kind, Ignite | ScorchBlast) {
                continue;
            }
            if let (Ok(x), Ok(y)) = (u16::try_from(e.tile_x), u16::try_from(e.tile_y)) {
                if self.cell(x, y).is_some() {
                    self.apply(Input {
                        tick,
                        x,
                        y,
                        tool: Tool::Ignite,
                    })?;
                }
            }
        }
        use civilizations::EventKind as C;
        use soundscape::EventKind as E;
        let cues: Vec<_> = self
            .civilizations
            .events()
            .rev()
            .take_while(|e| e.tick == tick)
            .filter_map(|e| {
                let sound = match e.kind {
                    C::Trade => E::Trade,
                    C::War | C::Strike => E::Conflict,
                    _ => return None,
                };
                let place = self.civilizations.towns().iter().find(|t| t.id == e.town)?;
                Some((place.x, sound))
            })
            .take(8)
            .collect();
        for (x, cue) in cues.into_iter().rev() {
            self.note_sound(x, cue);
        }
        self.nexus.advance_tick(
            self.surface.state_hash()
                ^ self.clock.state_hash()
                ^ self.civilizations.state_hash()
                ^ self.calamities.state_hash(),
        )?;
        Ok(())
    }

    /// Canonical replay snapshot. This is not yet a public save/import format.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, WorldError> {
        let mut out = b"ABR2".to_vec();
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.push(match self.preset {
            Preset::Continents => 0,
            Preset::Archipelago => 1,
            Preset::Ring => 2,
            Preset::BoxWorld => 3,
            Preset::Wasteland => 4,
            Preset::Custom => 5,
        });
        out.extend_from_slice(&self.tick().to_le_bytes());
        out.extend_from_slice(&self.age.encode());
        out.extend_from_slice(&self.civilizations.state_hash().to_le_bytes());
        out.extend_from_slice(&self.calamities.state_hash().to_le_bytes());
        for payload in [
            self.surface.encode_ent1()?,
            self.clock.encode_chr1()?,
            self.bestiary.encode(),
        ] {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&payload);
        }
        out.extend_from_slice(&(self.paint_overrides.len() as u32).to_le_bytes());
        for (&(x, y), material) in &self.paint_overrides {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&material.to_le_bytes());
        }
        Ok(out)
    }
}

pub fn replay(
    seed: u64,
    preset: Preset,
    side: u16,
    ticks: u64,
    log: &[Input],
) -> Result<World, WorldError> {
    if ticks > 20_000
        || log.len() > 65_536
        || log.iter().any(|i| i.tick >= ticks)
        || log.windows(2).any(|pair| pair[0].tick > pair[1].tick)
    {
        return Err(WorldError::InvalidTick);
    }
    let mut world = World::new(seed, preset, side)?;
    let mut inputs = log.iter().peekable();
    for tick in 0..ticks {
        while let Some(input) = inputs.next_if(|i| i.tick == tick) {
            world.apply(*input)?;
        }
        world.advance()?;
    }
    Ok(world)
}

pub fn trial_log() -> [Input; 8] {
    use Tool::*;
    [
        Input {
            tick: 0,
            x: 12,
            y: 11,
            tool: Paint(EntropyMaterial::Timber),
        },
        Input {
            tick: 1,
            x: 15,
            y: 16,
            tool: Rain,
        },
        Input {
            tick: 1,
            x: 16,
            y: 16,
            tool: Lower,
        },
        Input {
            tick: 8,
            x: 16,
            y: 15,
            tool: Lava,
        },
        Input {
            tick: 12,
            x: 12,
            y: 11,
            tool: Ignite,
        },
        Input {
            tick: 15,
            x: 12,
            y: 11,
            tool: Quench,
        },
        Input {
            tick: 154,
            x: 14,
            y: 12,
            tool: Raise,
        },
        Input {
            tick: 900,
            x: 24,
            y: 25,
            tool: Paint(EntropyMaterial::Stone),
        },
    ]
}
