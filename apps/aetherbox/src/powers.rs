//! Original sandbox tools. Effects apply to the authoritative ENTROPY cells;
//! the catalog only describes actions that actually change the simulation.
use super::{Input, Tool, World, WorldError};
use eidolith::{
    entropy::EntropyMaterial, kinetics_v2::sweep_circle_aabb_toi,
    worldforge::cosmogenesis::descriptor::hash_domain,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Power {
    RaiseBench,
    LowerBasin,
    RainHalo,
    QuenchHalo,
    SeedBlessing,
    StoneShelter,
    GuidingStream,
    Faultwake,
    StormArc,
    Starfall,
    RimeVeil,
    Dryspell,
    Mendstone,
    Thawtouch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    North,
    East,
    South,
    West,
}
impl Direction {
    fn vector(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerInfo {
    pub power: Power,
    pub name: &'static str,
    pub effect: &'static str,
    pub directional: bool,
}

pub const CATALOG: &[PowerInfo] = &[
    PowerInfo {
        power: Power::RaiseBench,
        name: "Raise Bench",
        effect: "Raise land in a small disk.",
        directional: false,
    },
    PowerInfo {
        power: Power::LowerBasin,
        name: "Lower Basin",
        effect: "Lower land into a shallow bowl.",
        directional: false,
    },
    PowerInfo {
        power: Power::RainHalo,
        name: "Rain Halo",
        effect: "Add water to nearby tiles.",
        directional: false,
    },
    PowerInfo {
        power: Power::QuenchHalo,
        name: "Quench Halo",
        effect: "Cool and extinguish actively burning tiles.",
        directional: false,
    },
    PowerInfo {
        power: Power::SeedBlessing,
        name: "Seed Blessing",
        effect: "Add a growth influence to dry fertile land.",
        directional: false,
    },
    PowerInfo {
        power: Power::StoneShelter,
        name: "Stone Shelter",
        effect: "Place a compact in-world stone barrier on dry land.",
        directional: false,
    },
    PowerInfo {
        power: Power::GuidingStream,
        name: "Guiding Stream",
        effect: "Send water along an unobstructed lane.",
        directional: true,
    },
    PowerInfo {
        power: Power::Faultwake,
        name: "Faultwake",
        effect: "Lift one side of a fault and sink its other side.",
        directional: true,
    },
    PowerInfo {
        power: Power::StormArc,
        name: "Storm Arc",
        effect: "Start fires on dry fuel and temper dry sand into stone.",
        directional: false,
    },
    PowerInfo {
        power: Power::Starfall,
        name: "Starfall",
        effect: "Carve a bowl and bank its displaced ground at the rim.",
        directional: false,
    },
    PowerInfo {
        power: Power::RimeVeil,
        name: "Rime Veil",
        effect: "Cool wet ground so ENTROPY can freeze water.",
        directional: false,
    },
    PowerInfo {
        power: Power::Dryspell,
        name: "Dryspell",
        effect: "Drain surface water and dry the soil.",
        directional: false,
    },
    PowerInfo {
        power: Power::Mendstone,
        name: "Mendstone",
        effect: "Restore durability on damaged stone before it collapses.",
        directional: false,
    },
    PowerInfo {
        power: Power::Thawtouch,
        name: "Thawtouch",
        effect: "Warm ice so the native solver returns it to surface water.",
        directional: false,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerInput {
    pub tick: u64,
    pub x: u16,
    pub y: u16,
    pub power: Power,
    pub direction: Direction,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PowerReceipt {
    pub changed: u16,
    /// A real stone obstacle truncated the Guiding Stream sweep.
    pub blocked: bool,
}

pub fn apply(world: &mut World, input: PowerInput) -> Result<PowerReceipt, WorldError> {
    if input.tick != world.tick() {
        return Err(WorldError::InvalidTick);
    }
    if world.cell(input.x, input.y).is_none() {
        return Err(WorldError::OutOfBounds);
    }
    if input.power == Power::GuidingStream {
        return stream(world, input);
    }
    if matches!(
        input.power,
        Power::Faultwake
            | Power::StormArc
            | Power::Starfall
            | Power::RimeVeil
            | Power::Dryspell
            | Power::Mendstone
            | Power::Thawtouch
    ) {
        return apply_shaped(world, input, BrushShape::Disk, 3, Intensity::Steady);
    }

    let mut receipt = PowerReceipt::default();
    let radius: i32 = if input.power == Power::StoneShelter {
        1
    } else {
        2
    };
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let (Ok(x), Ok(y)) = (
                u16::try_from(i32::from(input.x) + dx),
                u16::try_from(i32::from(input.y) + dy),
            ) else {
                continue;
            };
            let Some(before) = world.cell(x, y) else {
                continue;
            };
            let tool = match input.power {
                Power::RaiseBench if before.elevation_cm < 6_000 => Tool::Raise,
                Power::LowerBasin if before.elevation_cm > -6_000 => Tool::Lower,
                Power::RainHalo if before.water_mu < 32_000 => Tool::Rain,
                Power::QuenchHalo if before.burning && before.water_mu >= 32_000 => {
                    // Extinguish without truncating a preexisting large reservoir.
                    let mut c = before;
                    c.burning = false;
                    c.temp_d10 = c.temp_d10.min(250);
                    world.surface.set_cell(i32::from(x), i32::from(y), c)?;
                    receipt.changed += 1;
                    continue;
                }
                Power::QuenchHalo if before.burning => Tool::Quench,
                Power::SeedBlessing
                    if before.material.is_flammable()
                        && before.water_mu == 0
                        && before.lava_mu == 0
                        && before.influence_fields[2] < 1000 =>
                {
                    Tool::Bloom
                }
                // Leave an entrance on the southern side; do not reshape
                // already built or submerged land, and keep native ATLAS edits.
                Power::StoneShelter
                    if (dx != 0 || dy != 0)
                        && dy != 1
                        && !before.material.is_foundation()
                        && before.water_mu == 0
                        && before.lava_mu == 0 =>
                {
                    Tool::Paint(EntropyMaterial::Stone)
                }
                _ => continue,
            };
            world.apply(Input {
                tick: input.tick,
                x,
                y,
                tool,
            })?;
            receipt.changed += u16::from(world.cell(x, y) != Some(before));
        }
    }
    Ok(receipt)
}

/// A clipped, bounded brush mask. Scatter is seed/tick-addressed; repeats
/// of the exact command choose the exact same cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BrushShape {
    Point,
    Disk,
    Ring,
    Scatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Intensity {
    Gentle,
    Steady,
    Grand,
}
impl Intensity {
    fn units(self) -> i32 {
        match self {
            Self::Gentle => 1,
            Self::Steady => 2,
            Self::Grand => 3,
        }
    }
}

pub fn apply_shaped(
    world: &mut World,
    input: PowerInput,
    shape: BrushShape,
    radius: u8,
    intensity: Intensity,
) -> Result<PowerReceipt, WorldError> {
    apply_shaped_observed(world, input, shape, radius, intensity, |_, _| {})
}

/// Cast the existing Starfall terrain rule, observing only accepted downward
/// bowl writes. The callback receives the tile and positive applied drop in
/// elevation centimeters, in the original write order. No rim, zero drop,
/// hazard, actor movement or animation is implied by an observation.
pub fn apply_starfall_observed(
    world: &mut World,
    input: PowerInput,
    shape: BrushShape,
    radius: u8,
    intensity: Intensity,
    on_bowl: impl FnMut((u16, u16), i32),
) -> Result<PowerReceipt, WorldError> {
    apply_shaped_observed(
        world,
        PowerInput {
            power: Power::Starfall,
            ..input
        },
        shape,
        radius,
        intensity,
        on_bowl,
    )
}

fn apply_shaped_observed(
    world: &mut World,
    input: PowerInput,
    shape: BrushShape,
    radius: u8,
    intensity: Intensity,
    mut on_bowl: impl FnMut((u16, u16), i32),
) -> Result<PowerReceipt, WorldError> {
    if input.tick != world.tick() {
        return Err(WorldError::InvalidTick);
    }
    if world.cell(input.x, input.y).is_none() {
        return Err(WorldError::OutOfBounds);
    }
    if input.power == Power::GuidingStream {
        return stream(world, input);
    }
    let radius = if shape == BrushShape::Point {
        0
    } else {
        i32::from(radius.min(6))
    };
    // A balanced crater needs at least one ring tile even at Point size.
    let radius = if input.power == Power::Starfall {
        radius.max(1)
    } else {
        radius
    };
    let g = intensity.units();
    let mut changed = 0;
    let (vx, vy) = input.direction.vector();
    // The Starfall receipt balances displaced elevation between eligible bowls
    // and rims. No rim capacity means no cut; water and sediment quantities
    // are not inferred from height.
    let mut bowl = Vec::new();
    let mut rim = Vec::new();
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let d2 = dx * dx + dy * dy;
            if d2 > radius * radius {
                continue;
            }
            if shape == BrushShape::Ring && radius > 0 && d2 < radius.saturating_sub(1).pow(2) {
                continue;
            }
            let x = i32::from(input.x) + dx;
            let y = i32::from(input.y) + dy;
            let (Ok(ux), Ok(uy)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            if shape == BrushShape::Scatter
                && (dx != 0 || dy != 0)
                && hash_domain(
                    world.seed ^ input.tick,
                    0x4142_5850,
                    u64::from(input.x) << 16 | u64::from(input.y),
                    x,
                    y,
                    input.power as u32,
                ) % 4
                    != 0
            {
                continue;
            }
            let Some(old) = world.cell(ux, uy) else {
                continue;
            };
            let mut c = old;
            let fixed = c.material == EntropyMaterial::Bedrock;
            match input.power {
                Power::RaiseBench if !fixed => {
                    c.elevation_cm = c
                        .elevation_cm
                        .max(-6000)
                        .saturating_add(60 * g)
                        .min(6000)
                        .max(c.elevation_cm)
                }
                Power::LowerBasin if !fixed => {
                    c.elevation_cm = c
                        .elevation_cm
                        .min(6000)
                        .saturating_sub(60 * g)
                        .max(-6000)
                        .min(c.elevation_cm)
                }
                Power::RainHalo if c.water_mu < 32_000 => {
                    c.water_mu = (c.water_mu + 240 * g as u32).min(32_000)
                }
                Power::QuenchHalo if c.burning => {
                    if c.water_mu < 32_000 {
                        c.water_mu = (c.water_mu + 350 * g as u32).min(32_000);
                    }
                    c.burning = false;
                    c.temp_d10 = c.temp_d10.min(250);
                }
                Power::SeedBlessing
                    if c.material.is_flammable() && c.water_mu == 0 && c.lava_mu == 0 =>
                {
                    world
                        .surface
                        .inject_field(x, y, 2, (425 * g).min(1000) as u16)?;
                    changed += u16::from(world.cell(ux, uy) != Some(old));
                    continue;
                }
                Power::StoneShelter
                    if !c.material.is_foundation()
                        && c.water_mu == 0
                        && c.lava_mu == 0
                        && (radius == 0 || dy != radius) =>
                {
                    world.apply(Input {
                        tick: input.tick,
                        x: ux,
                        y: uy,
                        tool: Tool::Paint(EntropyMaterial::Stone),
                    })?;
                    changed += u16::from(world.cell(ux, uy) != Some(old));
                    continue;
                }
                Power::Faultwake if !fixed => {
                    let cross = dx * vx + dy * vy;
                    if cross != 0 {
                        let slip = (105 - 12 * cross.abs()).max(24) * g;
                        if cross > 0 {
                            c.elevation_cm = c
                                .elevation_cm
                                .saturating_add(slip)
                                .min(6000)
                                .max(c.elevation_cm);
                        } else {
                            c.elevation_cm = c
                                .elevation_cm
                                .saturating_sub(slip)
                                .max(-6000)
                                .min(c.elevation_cm);
                        }
                    }
                }
                Power::StormArc
                    if !fixed
                        && c.water_mu == 0
                        && c.ice_mu == 0
                        && c.soil_moisture_mu < 650
                        && c.lava_mu == 0 =>
                {
                    if c.material == EntropyMaterial::Sand && g >= 2 {
                        // ENTROPY has no glass material. Stone is its real
                        // load-bearing tempering analog, also mirrored to ATLAS.
                        world.apply(Input {
                            tick: input.tick,
                            x: ux,
                            y: uy,
                            tool: Tool::Paint(EntropyMaterial::Stone),
                        })?;
                        c = world.cell(ux, uy).ok_or(WorldError::OutOfBounds)?;
                        c.erodible_mass_mu = 0;
                    } else if c.material.is_flammable() && c.fuel_mu >= 10 {
                        c.burning = true;
                        c.temp_d10 = c.temp_d10.max((2300 + 200 * g) as i16);
                    }
                }
                Power::Starfall if !fixed && radius > 0 => {
                    let inner = (radius - 1).pow(2);
                    if d2 <= inner {
                        let want = (90 * g * (radius * radius - d2) / (radius * radius)).max(1);
                        bowl.push((
                            x,
                            y,
                            c,
                            want.min(c.elevation_cm.saturating_add(6000).max(0)),
                        ));
                    } else {
                        let room = 6000i32.saturating_sub(c.elevation_cm).clamp(0, 80 * g);
                        rim.push((x, y, c, room));
                    }
                    continue;
                }
                Power::RimeVeil
                    if c.lava_mu == 0
                        && (c.water_mu > 0 || c.ice_mu > 0 || c.soil_moisture_mu > 230) =>
                {
                    c.temp_d10 = c
                        .temp_d10
                        .saturating_sub((95 * g) as i16)
                        .max(-800)
                        .min(c.temp_d10);
                    c.burning = false;
                }
                Power::Dryspell if !fixed => {
                    c.water_mu = c.water_mu.saturating_sub((190 * g) as u32);
                    c.soil_moisture_mu = c.soil_moisture_mu.saturating_sub((60 * g) as u16);
                }
                Power::Mendstone
                    if repairable(c.material) && c.durability < 1000 && c.lava_mu == 0 =>
                {
                    c.durability = c.durability.saturating_add((125 * g) as u16).min(1000);
                }
                Power::Thawtouch if c.ice_mu > 0 && c.lava_mu == 0 => {
                    c.temp_d10 = c.temp_d10.max((60 + 30 * g) as i16);
                }
                _ => continue,
            }
            if c != old {
                c.pressure_head = c
                    .elevation_cm
                    .saturating_mul(10)
                    .saturating_add(c.water_mu.min(i32::MAX as u32) as i32);
                world.surface.set_cell(x, y, c)?;
                changed += 1;
            }
        }
    }
    if input.power == Power::Starfall {
        let displaced = bowl
            .iter()
            .map(|e| e.3)
            .sum::<i32>()
            .min(rim.iter().map(|e| e.3).sum());
        for (patches, sign) in [(bowl, -1), (rim, 1)] {
            let mut remaining = displaced;
            for (x, y, mut cell, capacity) in patches {
                let moved = remaining.min(capacity);
                if moved == 0 {
                    continue;
                }
                remaining -= moved;
                cell.elevation_cm += sign * moved;
                cell.pressure_head = cell
                    .elevation_cm
                    .saturating_mul(10)
                    .saturating_add(cell.water_mu.min(i32::MAX as u32) as i32);
                world.surface.set_cell(x, y, cell)?;
                if sign < 0 {
                    // The immediately preceding native write proved both
                    // coordinates were in bounds in this u16-sided World.
                    on_bowl((x as u16, y as u16), moved);
                }
                changed += 1;
            }
        }
    }
    Ok(PowerReceipt {
        changed,
        blocked: false,
    })
}

fn repairable(material: EntropyMaterial) -> bool {
    matches!(
        material,
        EntropyMaterial::Stone | EntropyMaterial::FirebreakStone
    )
}

fn stream(world: &mut World, input: PowerInput) -> Result<PowerReceipt, WorldError> {
    const REACH: i32 = 5;
    let (vx, vy) = input.direction.vector();
    let (x, y) = (i32::from(input.x), i32::from(input.y));
    let (ox, oy) = (x as f32 + 0.5, y as f32 + 0.5);
    let (travel_x, travel_y) = ((vx * REACH) as f32, (vy * REACH) as f32);
    let mut stop = 1.0_f32;
    let mut blocked = false;
    // Sweep a compact field through the real stone foundation tiles. Only
    // this discrete collision aperture uses f32; ENTROPY edits remain integer.
    for i in 0..=REACH {
        let (tx, ty) = (x + i * vx, y + i * vy);
        let (Ok(u), Ok(v)) = (u16::try_from(tx), u16::try_from(ty)) else {
            break;
        };
        let Some(c) = world.cell(u, v) else {
            break;
        };
        if c.material.is_foundation() {
            if let Some((toi, _, _)) = sweep_circle_aabb_toi(
                ox,
                oy,
                travel_x,
                travel_y,
                0.18,
                tx as f32,
                ty as f32,
                tx as f32 + 1.0,
                ty as f32 + 1.0,
            ) {
                stop = stop.min(toi);
                blocked = true;
            }
        }
    }
    let mut result = PowerReceipt {
        blocked,
        ..PowerReceipt::default()
    };
    for i in 0..=REACH {
        if blocked && i as f32 / REACH as f32 >= stop {
            break;
        }
        let (Ok(u), Ok(v)) = (u16::try_from(x + i * vx), u16::try_from(y + i * vy)) else {
            break;
        };
        let Some(mut c) = world.cell(u, v) else {
            break;
        };
        if c.lava_mu > 0 {
            break;
        }
        if c.water_mu >= 32_000 {
            continue;
        }
        let old = c.water_mu;
        c.water_mu = c.water_mu.saturating_add(400 - 40 * i as u32).min(32_000);
        if c.water_mu != old {
            world.surface.set_cell(i32::from(u), i32::from(v), c)?;
            result.changed += 1;
        }
    }
    Ok(result)
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Age {
    #[default]
    Stillglass,
    Veilrain,
    Amberwane,
    Frostveil,
    Dusktide,
    Seedtide,
    Siltchorus,
    Masonlight,
    Hushfall,
    Thawreach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgeWeather {
    pub temp_bias_d10: i16,
    pub fog_permille: u16,
    pub daylight_permille: u16,
}

impl Age {
    pub const ALL: [Self; 10] = [
        Self::Stillglass,
        Self::Veilrain,
        Self::Amberwane,
        Self::Frostveil,
        Self::Dusktide,
        Self::Seedtide,
        Self::Siltchorus,
        Self::Masonlight,
        Self::Hushfall,
        Self::Thawreach,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Stillglass => "Stillglass",
            Self::Veilrain => "Veilrain",
            Self::Amberwane => "Amberwane",
            Self::Frostveil => "Frostveil",
            Self::Dusktide => "Dusktide",
            Self::Seedtide => "Seedtide",
            Self::Siltchorus => "Siltchorus",
            Self::Masonlight => "Masonlight",
            Self::Hushfall => "Hushfall",
            Self::Thawreach => "Thawreach",
        }
    }
    /// Stable replay/wire IDs and NUL-terminated ASCII for an eventual C host.
    pub fn from_wire(id: u8) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }
    pub fn c_name(self) -> &'static [u8] {
        match self {
            Self::Stillglass => b"Stillglass\0",
            Self::Veilrain => b"Veilrain\0",
            Self::Amberwane => b"Amberwane\0",
            Self::Frostveil => b"Frostveil\0",
            Self::Dusktide => b"Dusktide\0",
            Self::Seedtide => b"Seedtide\0",
            Self::Siltchorus => b"Siltchorus\0",
            Self::Masonlight => b"Masonlight\0",
            Self::Hushfall => b"Hushfall\0",
            Self::Thawreach => b"Thawreach\0",
        }
    }
    pub fn effect(self) -> &'static str {
        match self {
            Self::Stillglass => "Balanced baseline climate with neutral light and no weather bias.",
            Self::Veilrain => "Cool overcast skies; steadily adds water and soil moisture.",
            Self::Amberwane => "Warm amber haze; dries soil and warms surface ground.",
            Self::Frostveil => "Deep chill and icy veil; freezes wet ground through ENTROPY.",
            Self::Dusktide => "Indigo twilight; chills air while holding soil moisture.",
            Self::Seedtide => "Verdant pollen breeze; nudges damp fertile land to grow.",
            Self::Siltchorus => "Ochre mist; stirs settled riverbed silt into suspension.",
            Self::Masonlight => "Clear alabaster light; mends weathered stone durability.",
            Self::Hushfall => "Silver fog blanket; suppresses active surface fires.",
            Self::Thawreach => "Bright warm thaw; heats frozen tiles back toward meltwater.",
        }
    }
    pub fn weather(self) -> AgeWeather {
        let (temp_bias_d10, fog_permille, daylight_permille) = match self {
            Self::Stillglass => (0, 0, 1000),
            Self::Veilrain => (-20, 320, 760),
            Self::Amberwane => (45, 100, 930),
            Self::Frostveil => (-80, 500, 720),
            Self::Dusktide => (-35, 220, 430),
            Self::Seedtide => (15, 150, 870),
            Self::Siltchorus => (-10, 420, 680),
            Self::Masonlight => (20, 20, 970),
            Self::Hushfall => (-15, 610, 520),
            Self::Thawreach => (95, 210, 810),
        };
        AgeWeather {
            temp_bias_d10,
            fog_permille,
            daylight_permille,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PowerState {
    age: Age,
    changed_at: u64,
}

impl PowerState {
    pub fn age(self) -> Age {
        self.age
    }

    pub fn set_age(
        &mut self,
        world: &World,
        expected_tick: u64,
        age: Age,
    ) -> Result<bool, WorldError> {
        if expected_tick != world.tick() {
            return Err(WorldError::InvalidTick);
        }
        if age == self.age {
            return Ok(false);
        }
        self.age = age;
        self.changed_at = expected_tick;
        Ok(true)
    }

    /// Up to four native ENTROPY writes on each eighth relative age tick.
    /// Stillglass leaves baseline solver behavior untouched.
    pub fn apply_age(&self, world: &mut World) -> Result<(), WorldError> {
        if self.age == Age::Stillglass {
            return Ok(());
        }
        let elapsed = world.tick().saturating_sub(self.changed_at);
        if elapsed == 0 || elapsed % 8 != 0 {
            return Ok(());
        }
        let side = u64::from(world.side());
        let start =
            hash_domain(world.seed, 0x4142_5841, elapsed, 0, 0, self.age as u32) % (side * side);
        for offset in 0..4 {
            let i = (start + offset * 17) % (side * side);
            let (x, y) = ((i % side) as u16, (i / side) as u16);
            let Some(mut c) = world.cell(x, y) else {
                continue;
            };
            if (c.material.is_foundation() && self.age != Age::Masonlight) || c.lava_mu > 0 {
                continue;
            }
            match self.age {
                Age::Veilrain => {
                    if c.water_mu < 640 {
                        c.water_mu = c.water_mu.saturating_add(80).min(640);
                        c.soil_moisture_mu = c.soil_moisture_mu.saturating_add(24).min(1000);
                    }
                }
                Age::Amberwane => {
                    c.soil_moisture_mu = c.soil_moisture_mu.saturating_sub(27);
                    if c.temp_d10 < 480 {
                        c.temp_d10 = c
                            .temp_d10
                            .saturating_add(self.age.weather().temp_bias_d10 / 3)
                            .min(480);
                    }
                }
                Age::Frostveil | Age::Dusktide => {
                    if c.temp_d10 > -420 {
                        c.temp_d10 = c
                            .temp_d10
                            .saturating_add(self.age.weather().temp_bias_d10)
                            .max(-420);
                    }
                    if self.age == Age::Dusktide && c.material.is_flammable() && c.water_mu == 0 {
                        c.soil_moisture_mu = c.soil_moisture_mu.saturating_add(16).min(1000);
                    }
                }
                Age::Seedtide
                    if c.material.is_flammable()
                        && !c.burning
                        && c.water_mu == 0
                        && (180..=800).contains(&c.soil_moisture_mu) =>
                {
                    // Input to the real ENTROPY growth influence, not an
                    // instant vegetation overlay.
                    world
                        .surface
                        .inject_field(i32::from(x), i32::from(y), 2, 150)?;
                    continue;
                }
                Age::Siltchorus if c.water_mu > 0 && c.deposited_sediment_mu > 0 => {
                    let entrained = c
                        .deposited_sediment_mu
                        .min(42)
                        .min(u32::MAX - c.sediment_suspended_mu);
                    c.deposited_sediment_mu -= entrained;
                    c.sediment_suspended_mu += entrained;
                }
                Age::Masonlight if repairable(c.material) && c.durability < 1000 => {
                    c.durability = c.durability.saturating_add(44).min(1000);
                }
                Age::Hushfall if c.burning => {
                    c.burning = false;
                    c.temp_d10 = c.temp_d10.min(310);
                }
                Age::Thawreach if c.ice_mu > 0 => {
                    // Heat only: the native phase exchange controls the
                    // exact amount of H2O converted on the following step.
                    c.temp_d10 = c.temp_d10.max(self.age.weather().temp_bias_d10);
                }
                _ => continue,
            }
            world.surface.set_cell(i32::from(x), i32::from(y), c)?;
        }
        Ok(())
    }

    /// Internal checkpoint import for the age clock only. No terrain is
    /// modified here; the next native step uses the original phase.
    pub fn decode(encoded: &[u8], current_tick: u64) -> Option<Self> {
        let row: &[u8; 9] = encoded.try_into().ok()?;
        let age = Age::from_wire(row[0])?;
        let changed_at = u64::from_le_bytes(row[1..].try_into().ok()?);
        (changed_at <= current_tick).then_some(Self { age, changed_at })
    }

    pub fn encode(self) -> [u8; 9] {
        let mut out = [0; 9];
        out[0] = self.age as u8;
        out[1..].copy_from_slice(&self.changed_at.to_le_bytes());
        out
    }
}

/// Pour bounded authoritative lava onto non-Bedrock tiles using a clipped
/// deterministic brush mask. Returns `Err(WorldError::MagmaRejected)` when out
/// of bounds or when zero eligible tiles were modified.
pub fn apply_magma_vent(
    world: &mut World,
    x: u16,
    y: u16,
    shape: BrushShape,
    radius: u8,
    intensity: Intensity,
) -> Result<PowerReceipt, WorldError> {
    if world.cell(x, y).is_none() {
        return Err(WorldError::OutOfBounds);
    }
    let rad = if shape == BrushShape::Point {
        0
    } else {
        i32::from(radius.min(4))
    };
    let lava_add = 180u32 * intensity.units() as u32;
    let mut changed = 0u16;
    for dy in -rad..=rad {
        for dx in -rad..=rad {
            let d2 = dx * dx + dy * dy;
            if d2 > rad * rad {
                continue;
            }
            if shape == BrushShape::Ring && rad > 0 && d2 < rad.saturating_sub(1).pow(2) {
                continue;
            }
            let tx = i32::from(x) + dx;
            let ty = i32::from(y) + dy;
            let (Ok(ux), Ok(uy)) = (u16::try_from(tx), u16::try_from(ty)) else {
                continue;
            };
            if shape == BrushShape::Scatter
                && (dx != 0 || dy != 0)
                && hash_domain(
                    world.seed ^ world.tick(),
                    0x4d41_474d,
                    u64::from(x) << 16 | u64::from(y),
                    tx,
                    ty,
                    intensity as u32,
                ) % 3
                    != 0
            {
                continue;
            }
            let Some(old) = world.cell(ux, uy) else {
                continue;
            };
            if old.material == EntropyMaterial::Bedrock {
                continue;
            }
            let mut next = old;
            next.lava_mu = next.lava_mu.saturating_add(lava_add).min(1600);
            next.temp_d10 = next.temp_d10.max(1150);
            if next != old {
                world.surface.set_cell(tx, ty, next)?;
                changed = changed.saturating_add(1);
            }
        }
    }
    if changed == 0 {
        return Err(WorldError::MagmaRejected);
    }
    world.note_sound(x, crate::soundscape::EventKind::MagmaOpened);
    world.record_fx([x, y], crate::world_fx::FxKind::Cinder, 1, None);
    Ok(PowerReceipt {
        changed,
        blocked: false,
    })
}

/// Deterministic post-ENTROPY lava flow, fuel ignition, and water/ice quench
/// solidification into `EntropyMaterial::Stone` mirrored to ATLAS.
/// Returns the number of quenched/solidified tiles.
pub fn step_magma_reactions(world: &mut World) -> Result<u16, WorldError> {
    let side = world.side();
    let mut active = Vec::new();
    for y in 0..side {
        for x in 0..side {
            if let Some(c) = world.cell(x, y) {
                if c.lava_mu > 0 {
                    active.push((x, y, c));
                }
            }
        }
    }
    if active.is_empty() {
        return Ok(0);
    }
    let mut quenched = 0u16;
    let mut solidified_fx = Vec::new();
    type LavaTransfer = ((u16, u16), (u16, u16), u32);
    let mut transfers: Vec<LavaTransfer> = Vec::new();
    let mut ignitions: Vec<(u16, u16)> = Vec::new();

    for &(x, y, mut c) in &active {
        // 1. Quench reaction: lava meeting water or ice cools and turns into Stone.
        if c.water_mu > 0 || c.ice_mu > 0 {
            let coolant = c.water_mu.saturating_add(c.ice_mu);
            let q = c.lava_mu.min(coolant).max(1);
            c.lava_mu = c.lava_mu.saturating_sub(q);
            let ice_used = c.ice_mu.min(q);
            c.ice_mu = c.ice_mu.saturating_sub(ice_used);
            let water_used = q.saturating_sub(ice_used);
            c.water_mu = c.water_mu.saturating_sub(water_used);
            c.temp_d10 = c.temp_d10.min(320);
            if (c.lava_mu == 0 || q >= 120)
                && !c.material.is_foundation()
                && c.material != EntropyMaterial::Bedrock
            {
                c.material = EntropyMaterial::Stone;
                c.vegetation_mu = 0;
                c.fuel_mu = 0;
                c.burning = false;
                let stone_id = EntropyMaterial::Stone as u16;
                world
                    .atlas
                    .apply_edit(i64::from(x), i64::from(y), stone_id)?;
                world.paint_overrides.insert((x, y), stone_id);
                quenched = quenched.saturating_add(1);
                solidified_fx.push((x, y));
            }
            world.surface.set_cell(i32::from(x), i32::from(y), c)?;
            if c.lava_mu == 0 {
                continue;
            }
        }

        // 2. Plan conserved downhill lava transfer and adjacent dry ignition.
        let mut lowest: Option<(i32, u16, u16)> = None;
        for (dx, dy) in [(0i16, -1i16), (-1, 0), (1, 0), (0, 1)] {
            let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                continue;
            };
            let Some(nc) = world.cell(nx, ny) else {
                continue;
            };
            if nc.material == EntropyMaterial::Bedrock {
                continue;
            }
            if nc.material.is_flammable() && nc.water_mu == 0 && !nc.burning && nc.lava_mu == 0 {
                ignitions.push((nx, ny));
            }
            if c.lava_mu >= 80 && nc.elevation_cm < c.elevation_cm && nc.lava_mu < 1600 {
                let candidate = (nc.elevation_cm, ny, nx);
                if lowest.map_or(true, |best| candidate < best) {
                    lowest = Some(candidate);
                }
            }
        }
        if let Some((_, ny, nx)) = lowest {
            let amount = (c.lava_mu / 4).min(90);
            if amount > 0 {
                transfers.push(((x, y), (nx, ny), amount));
            }
        }
    }

    // Apply conserved integer lava transfers.
    for ((sx, sy), (dx, dy), want) in transfers {
        let (Some(mut src), Some(mut dst)) = (world.cell(sx, sy), world.cell(dx, dy)) else {
            continue;
        };
        let flow = want.min(src.lava_mu).min(1600u32.saturating_sub(dst.lava_mu));
        if flow == 0 {
            continue;
        }
        src.lava_mu -= flow;
        dst.lava_mu += flow;
        dst.temp_d10 = dst.temp_d10.max(1050);
        world.surface.set_cell(i32::from(sx), i32::from(sy), src)?;
        world.surface.set_cell(i32::from(dx), i32::from(dy), dst)?;
    }

    // Apply adjacent dry fuel ignitions.
    for (ix, iy) in ignitions {
        if let Some(mut c) = world.cell(ix, iy) {
            if c.material.is_flammable() && c.water_mu == 0 && !c.burning {
                c.temp_d10 = c.temp_d10.max(520);
                c.burning = true;
                world.surface.set_cell(i32::from(ix), i32::from(iy), c)?;
            }
        }
    }

    for (fx, fy) in solidified_fx.into_iter().take(4) {
        world.record_fx([fx, fy], crate::world_fx::FxKind::Splash, 1, None);
    }
    Ok(quenched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Preset;
    use eidolith::entropy::EntropyCell;

    fn world() -> World {
        let mut w = World::new(91, Preset::BoxWorld, 16).unwrap();
        for y in 4..=12 {
            for x in 4..=12 {
                w.surface
                    .set_cell(
                        x,
                        y,
                        EntropyCell {
                            material: EntropyMaterial::Soil,
                            fuel_mu: 100,
                            ..EntropyCell::default()
                        },
                    )
                    .unwrap();
            }
        }
        w
    }
    fn at(w: &World, power: Power) -> PowerInput {
        PowerInput {
            tick: w.tick(),
            x: 6,
            y: 8,
            power,
            direction: Direction::East,
        }
    }

    #[test]
    fn age_checkpoint_rejects_future_unknown_and_trailing_state() {
        let mut world = World::new(42, crate::Preset::BoxWorld, 16).unwrap();
        world.advance().unwrap();
        let mut age = PowerState::default();
        age.set_age(&world, 1, Age::Veilrain).unwrap();
        let row = age.encode();
        assert_eq!(PowerState::decode(&row, 1), Some(age));
        assert!(PowerState::decode(&row, 0).is_none());
        assert!(PowerState::decode(&row[..8], 1).is_none());
        let mut extra = row.to_vec();
        extra.push(0);
        assert!(PowerState::decode(&extra, 1).is_none());
        let mut bad = row;
        bad[0] = 255;
        assert!(PowerState::decode(&bad, 1).is_none());
    }

    #[test]
    fn stream_stops_on_real_atlas_wall() {
        let mut w = world();
        w.apply(Input {
            tick: 0,
            x: 9,
            y: 8,
            tool: Tool::Paint(EntropyMaterial::Stone),
        })
        .unwrap();
        let cmd = at(&w, Power::GuidingStream);
        assert_eq!(
            apply(&mut w, cmd).unwrap(),
            PowerReceipt {
                changed: 3,
                blocked: true
            }
        );
        assert!(w.cell(6, 8).unwrap().water_mu > w.cell(8, 8).unwrap().water_mu);
        assert_eq!(w.cell(10, 8).unwrap().water_mu, 0);
        assert_eq!(
            w.painted_material(9, 8),
            Some(EntropyMaterial::Stone as u16)
        );
    }

    #[test]
    fn rejected_and_noop_casts_do_not_change_world() {
        let mut w = world();
        let before = w.canonical_bytes().unwrap();
        let cmd = at(&w, Power::QuenchHalo);
        assert_eq!(apply(&mut w, cmd).unwrap(), PowerReceipt::default());
        assert!(matches!(
            apply(&mut w, PowerInput { tick: 9, ..cmd }),
            Err(WorldError::InvalidTick)
        ));
        assert!(matches!(
            apply(&mut w, PowerInput { x: 16, ..cmd }),
            Err(WorldError::OutOfBounds)
        ));
        assert_eq!(before, w.canonical_bytes().unwrap());
        let cmd = at(&w, Power::SeedBlessing);
        assert_eq!(apply(&mut w, cmd).unwrap().changed, 13);
        assert_eq!(w.cell(6, 8).unwrap().influence_fields[2], 850);
        let cmd = at(&w, Power::StoneShelter);
        assert_eq!(apply(&mut w, cmd).unwrap().changed, 3);
        assert_eq!(
            w.painted_material(6, 7),
            Some(EntropyMaterial::Stone as u16)
        );
        assert_eq!(w.cell(6, 9).unwrap().material, EntropyMaterial::Soil);
    }

    #[test]
    fn shaped_disasters_are_real_bounded_and_reproducible() {
        let (mut a, mut b) = (world(), world());
        let cmd = at(&a, Power::Faultwake);
        let left = a.cell(5, 8).unwrap().elevation_cm;
        let right = a.cell(7, 8).unwrap().elevation_cm;
        assert!(
            apply_shaped(&mut a, cmd, BrushShape::Disk, 2, Intensity::Steady)
                .unwrap()
                .changed
                > 0
        );
        assert!(a.cell(5, 8).unwrap().elevation_cm < left);
        assert!(a.cell(7, 8).unwrap().elevation_cm > right);
        apply_shaped(&mut b, cmd, BrushShape::Disk, 2, Intensity::Steady).unwrap();
        assert_eq!(a.canonical_bytes().unwrap(), b.canonical_bytes().unwrap());

        for w in [&mut a, &mut b] {
            let cmd = at(w, Power::StormArc);
            w.apply(Input {
                tick: cmd.tick,
                x: 6,
                y: 8,
                tool: Tool::Paint(EntropyMaterial::Sand),
            })
            .unwrap();
            apply_shaped(w, cmd, BrushShape::Scatter, 6, Intensity::Grand).unwrap();
            assert_eq!(
                w.painted_material(6, 8),
                Some(EntropyMaterial::Stone as u16)
            );
        }
        assert_eq!(a.canonical_bytes().unwrap(), b.canonical_bytes().unwrap());

        let mut w = world();
        let sum = |w: &World| {
            (0..w.side())
                .flat_map(|y| (0..w.side()).map(move |x| w.cell(x, y).unwrap().elevation_cm))
                .sum::<i32>()
        };
        let before = sum(&w);
        let cmd = at(&w, Power::Starfall);
        assert!(
            apply_shaped(&mut w, cmd, BrushShape::Disk, 2, Intensity::Steady)
                .unwrap()
                .changed
                > 0
        );
        assert_eq!(sum(&w), before);
        assert!(w.cell(6, 8).unwrap().elevation_cm < 0);
        assert!([(8, 8), (4, 8), (6, 10), (6, 6)].into_iter().any(|(x, y)| w
            .cell(x, y)
            .unwrap()
            .elevation_cm
            > 0));
    }

    #[test]
    fn bedrock_magma_refusal_leaves_ground_and_cue_queue_untouched() {
        let mut w = World::new_with_ruleset(404, crate::Preset::BoxWorld, 16, crate::Ruleset::V020)
            .unwrap();
        let mut floor = w.cell(8, 8).unwrap();
        floor.material = EntropyMaterial::Bedrock;
        w.surface.set_cell(8, 8, floor).unwrap();
        let before = w.canonical_bytes().unwrap();
        assert!(matches!(
            w.apply_magma_vent(8, 8, BrushShape::Point, 0, Intensity::Steady),
            Err(WorldError::MagmaRejected)
        ));
        assert_eq!(w.canonical_bytes().unwrap(), before);
        assert!(w.take_sound_events().is_empty());
    }

    #[test]
    fn observed_starfall_reports_exact_cuts_without_legacy_terrain_drift() {
        let mut a = world();
        let mut b = world();
        let mut floor = b.cell(6, 8).unwrap();
        floor.material = EntropyMaterial::Bedrock;
        for w in [&mut a, &mut b] {
            w.surface.set_cell(6, 8, floor).unwrap();
        }
        let stock = a.surface.encode_ent1().unwrap();
        let old = eidolith::entropy::EntropyWorld::decode_ent1(&stock).unwrap();
        let input = at(&a, Power::Starfall);
        let legacy = apply_shaped(&mut a, input, BrushShape::Disk, 2, Intensity::Steady).unwrap();
        let mut actual = Vec::new();
        let observed = apply_starfall_observed(
            &mut b,
            input,
            BrushShape::Disk,
            2,
            Intensity::Steady,
            |tile, drop| actual.push((tile, drop)),
        )
        .unwrap();
        assert_eq!(legacy, observed);
        assert_eq!(a.canonical_bytes().unwrap(), b.canonical_bytes().unwrap());
        assert!(!actual.is_empty());
        assert!(!actual.iter().any(|(tile, _)| *tile == (6, 8)));
        let mut expected = Vec::new();
        let mut raised = 0;
        for y in 0..b.side() {
            for x in 0..b.side() {
                let was = old
                    .get_cell(i32::from(x), i32::from(y))
                    .unwrap()
                    .elevation_cm;
                let now = b.cell(x, y).unwrap().elevation_cm;
                if now < was {
                    expected.push(((x, y), was - now));
                } else {
                    raised += now - was;
                }
            }
        }
        assert_eq!(actual, expected);
        assert_eq!(actual.iter().map(|(_, depth)| depth).sum::<i32>(), raised);

        let mut no_room = world();
        for (x, y) in [(5, 8), (7, 8), (6, 7), (6, 9)] {
            no_room.surface.set_cell(x, y, floor).unwrap();
        }
        let input = at(&no_room, Power::Starfall);
        let receipt = apply_starfall_observed(
            &mut no_room,
            input,
            BrushShape::Point,
            0,
            Intensity::Steady,
            |_, _| panic!("a cut cannot occur without rim capacity"),
        )
        .unwrap();
        assert_eq!(receipt.changed, 0);
    }

    #[test]
    fn dryspell_changes_only_its_ring_and_rime_causes_native_ice() {
        let mut w = world();
        for y in 4..=12 {
            for x in 4..=12 {
                let mut c = w.surface.get_cell(x, y).unwrap();
                c.water_mu = 700;
                w.surface.set_cell(x, y, c).unwrap();
            }
        }
        let cmd = at(&w, Power::Dryspell);
        let before = w.surface.total_h2o_mu();
        assert!(
            apply_shaped(&mut w, cmd, BrushShape::Ring, 2, Intensity::Gentle)
                .unwrap()
                .changed
                > 0
        );
        assert_eq!(w.cell(6, 8).unwrap().water_mu, 700);
        assert!(w.cell(8, 8).unwrap().water_mu < 700);
        assert!(w.surface.total_h2o_mu() < before);
        let cold = at(&w, Power::RimeVeil);
        apply_shaped(&mut w, cold, BrushShape::Disk, 2, Intensity::Grand).unwrap();
        assert!(w.cell(6, 8).unwrap().temp_d10 < 0);
        assert_eq!(w.cell(6, 8).unwrap().ice_mu, 0);
        w.advance().unwrap();
        assert!((4..=10).any(|y| (4..=9).any(|x| w.cell(x, y).unwrap().ice_mu > 0)));
    }

    #[test]
    fn ages_have_observable_deterministic_native_changes() {
        let (mut a, mut b) = (world(), world());
        let (mut rain, mut heat) = (PowerState::default(), PowerState::default());
        assert!(rain.set_age(&a, 0, Age::Veilrain).unwrap());
        assert!(heat.set_age(&b, 0, Age::Amberwane).unwrap());
        assert_ne!(rain.encode(), heat.encode());
        for _ in 0..8 {
            a.advance().unwrap();
            b.advance().unwrap();
        }
        let water = a.surface.total_h2o_mu();
        let before = b.canonical_bytes().unwrap();
        rain.apply_age(&mut a).unwrap();
        heat.apply_age(&mut b).unwrap();
        assert!(a.surface.total_h2o_mu() > water);
        assert_ne!(before, b.canonical_bytes().unwrap());
    }
    #[test]
    fn five_new_ages_change_distinct_native_fields_and_keep_wire_ids() {
        for (id, age) in Age::ALL.into_iter().enumerate() {
            assert_eq!(Age::from_wire(id as u8), Some(age));
            assert_eq!(age.c_name().last(), Some(&0));
            assert_eq!(
                &age.c_name()[..age.c_name().len() - 1],
                age.name().as_bytes()
            );
        }
        assert_eq!(Age::from_wire(10), None);
        for age in [
            Age::Seedtide,
            Age::Siltchorus,
            Age::Masonlight,
            Age::Hushfall,
            Age::Thawreach,
        ] {
            let mut w = world();
            let mut state = PowerState::default();
            state.set_age(&w, 0, age).unwrap();
            for _ in 0..8 {
                w.advance().unwrap();
            }
            let cell = match age {
                Age::Seedtide => EntropyCell {
                    material: EntropyMaterial::Soil,
                    soil_moisture_mu: 400,
                    ..EntropyCell::default()
                },
                Age::Siltchorus => EntropyCell {
                    water_mu: 500,
                    deposited_sediment_mu: 80,
                    ..EntropyCell::default()
                },
                Age::Masonlight => EntropyCell {
                    material: EntropyMaterial::Stone,
                    durability: 500,
                    ..EntropyCell::default()
                },
                Age::Hushfall => EntropyCell {
                    material: EntropyMaterial::Timber,
                    burning: true,
                    temp_d10: 2750,
                    fuel_mu: 500,
                    ..EntropyCell::default()
                },
                Age::Thawreach => EntropyCell {
                    ice_mu: 400,
                    temp_d10: -60,
                    ..EntropyCell::default()
                },
                _ => unreachable!(),
            };
            for y in 0..16 {
                for x in 0..16 {
                    w.surface.set_cell(x, y, cell).unwrap();
                }
            }
            state.apply_age(&mut w).unwrap();
            let changed = (0..16)
                .flat_map(|y| (0..16).map(move |x| (x, y)))
                .filter_map(|(x, y)| w.cell(x, y).filter(|after| *after != cell))
                .collect::<Vec<_>>();
            assert_eq!(changed.len(), 4, "{age:?}");
            for c in changed {
                match age {
                    Age::Seedtide => assert_eq!(c.influence_fields, [0, 0, 150, 0]),
                    Age::Siltchorus => {
                        assert_eq!((c.deposited_sediment_mu, c.sediment_suspended_mu), (38, 42));
                        assert_eq!(c.total_sediment(), cell.total_sediment());
                    }
                    Age::Masonlight => assert_eq!(c.durability, 544),
                    Age::Hushfall => {
                        assert!(!c.burning);
                        assert_eq!(c.temp_d10, 310);
                        assert_eq!(c.water_mu, 0);
                    }
                    Age::Thawreach => {
                        assert_eq!(c.temp_d10, 95);
                        assert_eq!(c.ice_mu, 400, "only ENTROPY may thaw");
                    }
                    _ => unreachable!(),
                }
            }
            if age == Age::Thawreach {
                let before = w.surface.total_h2o_mu();
                w.advance().unwrap();
                assert_eq!(w.surface.total_h2o_mu(), before);
                assert!((0..16).any(|y| (0..16).any(|x| w.cell(x, y).unwrap().water_mu > 0)));
            }
        }
    }

    #[test]
    fn shaped_mendstone_and_thawtouch_do_not_fake_native_effects() {
        let mut w = world();
        let mut rock = w.cell(6, 8).unwrap();
        rock.material = EntropyMaterial::Stone;
        rock.durability = 470;
        w.surface.set_cell(6, 8, rock).unwrap();
        let mend = at(&w, Power::Mendstone);
        assert_eq!(
            apply_shaped(&mut w, mend, BrushShape::Point, 0, Intensity::Steady)
                .unwrap()
                .changed,
            1
        );
        assert_eq!(w.cell(6, 8).unwrap().durability, 720);
        let mut ice = w.cell(6, 8).unwrap();
        ice.ice_mu = 120;
        ice.temp_d10 = -60;
        w.surface.set_cell(6, 8, ice).unwrap();
        let thaw = at(&w, Power::Thawtouch);
        assert_eq!(
            apply_shaped(&mut w, thaw, BrushShape::Point, 0, Intensity::Steady)
                .unwrap()
                .changed,
            1
        );
        assert_eq!(w.cell(6, 8).unwrap().ice_mu, 120);
        w.advance().unwrap();
        assert!(w.cell(6, 8).unwrap().ice_mu < 120);
    }
}
