#![forbid(unsafe_code)]

pub mod terrain;
pub mod view;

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
use std::{collections::BTreeMap, sync::Arc};
pub use terrain::Preset;

#[derive(Debug)]
pub enum WorldError {
    InvalidSide,
    InvalidTick,
    OutOfBounds,
    UnsupportedMaterial,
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
        })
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
        self.surface.step_tick(None)?;
        self.clock.step_tick(None)?;
        self.nexus
            .advance_tick(self.surface.state_hash() ^ self.clock.state_hash())?;
        Ok(())
    }

    /// Canonical replay snapshot. This is not yet a public save/import format.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, WorldError> {
        let mut out = b"ABR1".to_vec();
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
        for payload in [self.surface.encode_ent1()?, self.clock.encode_chr1()?] {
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
