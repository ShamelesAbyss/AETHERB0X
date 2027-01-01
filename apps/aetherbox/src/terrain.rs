//! AETHERB0X's top-down preset policy. The immutable source is the pinned
//! EIDOLITH Cosmogenesis descriptor fingerprint and integer lattice sampler;
//! the original engine WorldPlan is side-view and is not used as a map grid.

mod forge;
mod watershed;

use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    genesis::Size,
    worldforge::cosmogenesis::descriptor::{
        hash_domain, lattice_noise, ModifierFlags, WorldDescriptor, DOMAIN_CLIMATE, DOMAIN_DECOR,
        DOMAIN_PROVINCES, DOMAIN_UPLIFT,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Continents,
    Archipelago,
    Ring,
    BoxWorld,
    Wasteland,
    Custom,
    Watershed,
    // Worldforge v1. Append only. These indices are stored in journals.
    ShatteredSeas,
    DrownedCrown,
    WanderingContinents,
    RiverKingdoms,
    RiftCoast,
    Emberlands,
    BlankCanvas,
}

impl Preset {
    pub const fn is_forged(self) -> bool {
        matches!(
            self,
            Self::ShatteredSeas
                | Self::DrownedCrown
                | Self::WanderingContinents
                | Self::RiverKingdoms
                | Self::RiftCoast
                | Self::Emberlands
                | Self::BlankCanvas
        )
    }

    // Explicit seed-domain labels, unaffected by adding or reordering variants.
    fn domain(self) -> u64 {
        match self {
            Self::Continents => 1,
            Self::Archipelago => 2,
            Self::Ring => 3,
            Self::BoxWorld => 4,
            Self::Wasteland => 5,
            Self::Custom => 6,
            Self::Watershed => 7,
            Self::ShatteredSeas => 8,
            Self::DrownedCrown => 9,
            Self::WanderingContinents => 10,
            Self::RiverKingdoms => 11,
            Self::RiftCoast => 12,
            Self::Emberlands => 13,
            Self::BlankCanvas => 14,
        }
    }
}

#[derive(Clone, Copy)]
struct Island {
    x: i32,
    y: i32,
    radius: i32,
}

fn archipelago(fingerprint: u64) -> [Island; 9] {
    std::array::from_fn(|i| {
        let ix = (i % 3) as i32;
        let iy = (i / 3) as i32;
        let jitter = hash_domain(fingerprint, DOMAIN_PROVINCES, 2, ix, iy, 0);
        Island {
            x: -640 + ix * 640 + ((jitter & 255) as i32 % 151 - 75),
            y: -640 + iy * 640 + (((jitter >> 8) & 255) as i32 % 151 - 75),
            radius: 164 + ((jitter >> 16) & 63) as i32,
        }
    })
}

/// Seed-stable integer recipe, row-major. Accepts existing 16..=128 maps and
/// the stock 256-square ground qualification size; this is not a playable-world
/// size policy. `Custom` is a starter basin, not a separate editor/save.
/// Determinism is for identical inputs and the pinned engine/recipe; changing
/// the engine descriptor or any recipe constant may change a fresh world.
pub fn build(seed: u64, preset: Preset, side: u16) -> Vec<EntropyCell> {
    if !(16..=128).contains(&side) && side != 256 {
        return Vec::new();
    }
    let capacity = usize::from(side).pow(2);
    let side = i32::from(side);
    // Retain the complete u64 bit pattern in the signed engine descriptor.
    let descriptor = WorldDescriptor::new(Size::Tiny, seed as i64, ModifierFlags::NONE);
    let fp = descriptor.fingerprint();
    let domain = preset.domain();
    if preset.is_forged() {
        return forge::build(fp, preset, side as usize);
    }
    if preset == Preset::Watershed {
        return watershed::build(fp, side as usize);
    }
    let islands = archipelago(fp);
    let shape = hash_domain(fp, DOMAIN_PROVINCES, domain, 0, 0, 0);
    let major_dx = (shape & 127) as i32 - 63;
    let major_dy = ((shape >> 7) & 127) as i32 - 63;
    let mut cells = Vec::with_capacity(capacity);
    for row in 0..side {
        for col in 0..side {
            // Cell centers mapped onto the same fixed-point square for each size.
            let x = ((2 * col + 1) * 1024) / side - 1024;
            let y = ((2 * row + 1) * 1024) / side - 1024;
            let square = x.abs().max(y.abs());
            let r2 = x * x + y * y;
            let broad = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 435, 385, domain as u32) - 2048;
            let fine = lattice_noise(fp, DOMAIN_DECOR, x, y, 196, 161, domain as u32) - 2048;
            let climate = lattice_noise(fp, DOMAIN_CLIMATE, x, y, 370, 410, domain as u32);
            let elevation = match preset {
                Preset::Continents => {
                    let (u, v) = if shape & (1 << 15) == 0 {
                        (x, y)
                    } else {
                        (y, x)
                    };
                    let lobe = |center: i32| {
                        let (dx, dy) = (u - center, v - major_dy);
                        131 - dx * dx / 1850 - dy * dy / 4750
                    };
                    lobe(-444 + major_dx).max(lobe(444 + major_dx)) + broad / 29 + fine / 88
                }
                Preset::Archipelago => {
                    islands
                        .iter()
                        .map(|i| {
                            let (dx, dy) = (x - i.x, y - i.y);
                            (i.radius * i.radius - dx * dx - dy * dy) / 420
                        })
                        .max()
                        .unwrap_or(-100)
                        + broad / 62
                        + fine / 120
                }
                Preset::Ring => {
                    let radius = 665 + major_dx / 2;
                    let deviation = (r2 - radius * radius).abs();
                    120 - deviation / 1650 + broad / 47 + fine / 100
                }
                Preset::BoxWorld => {
                    // Readable rectilinear island. Its interior is an open canvas.
                    (800 - square) / 5 + broad / 108 + fine / 215
                }
                Preset::Wasteland => 62 + broad / 38 + fine / 51 - r2 / 26000,
                Preset::Custom => 95 - r2 / 9400 + broad / 54 + fine / 115,
                Preset::Watershed => unreachable!("whole-map drainage is generated first"),
                _ => unreachable!("Worldforge builds its own drainage network"),
            }
            .clamp(-360, 440);
            let water = if elevation < 0 && preset != Preset::Wasteland {
                // Flat initial sea surface under ENTROPY's exact head equation.
                (-elevation * 10) as u32
            } else if elevation < -22 && climate > 1950 {
                // Only a few isolated water pockets in Wasteland lows.
                ((-22 - elevation) * 10) as u32
            } else {
                0
            };
            let wet = water != 0;
            let rocky =
                elevation > 150 || (preset == Preset::Wasteland && broad > 600 && elevation > 58);
            let arid = preset == Preset::Wasteland || climate < 1150;
            let material = if rocky {
                EntropyMaterial::Stone
            } else if wet || elevation < 15 || arid {
                EntropyMaterial::Sand
            } else {
                EntropyMaterial::Soil
            };
            let lush = material == EntropyMaterial::Soil && !arid;
            let moisture = if wet {
                800
            } else if arid {
                85
            } else {
                (170 + climate / 8) as u16
            };
            let vegetation = if lush {
                (120 + climate / 7).min(800) as u16
            } else {
                0
            };
            let fuel = if lush { vegetation / 2 } else { 0 };
            cells.push(EntropyCell {
                elevation_cm: elevation,
                water_mu: water,
                pressure_head: elevation * 10 + water as i32,
                temp_d10: (if arid { 290 } else { 215 })
                    - (y.abs() / 28) as i16
                    - elevation.max(0) as i16 / 4,
                erodible_mass_mu: if material.is_erodible() {
                    300 + (fine + 2048) as u32 / 5
                } else {
                    0
                },
                soil_moisture_mu: moisture,
                fuel_mu: fuel,
                vegetation_mu: vegetation,
                material,
                ..EntropyCell::default()
            });
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forged_indices_preserve_history_and_resolve_to_playable_cells() {
        use Preset::*;
        for (i, preset) in [
            Continents,
            Archipelago,
            Ring,
            BoxWorld,
            Wasteland,
            Custom,
            Watershed,
            ShatteredSeas,
            DrownedCrown,
            WanderingContinents,
            RiverKingdoms,
            RiftCoast,
            Emberlands,
            BlankCanvas,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(preset as usize, i);
            assert_eq!(preset.is_forged(), i >= 7);
            if !preset.is_forged() {
                continue;
            }
            let seed = 13_762_283_057_876_645_407;
            let cells = build(seed, preset, 64);
            assert_eq!(cells, build(seed, preset, 64));
            assert_eq!(cells.len(), 4096);
            assert!(cells
                .iter()
                .all(|c| c.pressure_head == c.elevation_cm * 10 + c.water_mu as i32));
            if preset == BlankCanvas {
                assert!(cells
                    .iter()
                    .all(|c| *c == cells[0] && c.water_mu == 0 && c.vegetation_mu == 0));
            } else {
                assert_ne!(cells, build(seed ^ (1u64 << 63), preset, 64));
                assert!(cells.iter().any(|c| c.water_mu >= 200));
                assert!(cells
                    .iter()
                    .any(|c| c.water_mu > 0 && c.vegetation_mu > 100));
                assert!(cells.iter().all(|c| c.water_mu == 0 || c.fuel_mu == 0));
                assert!(cells
                    .iter()
                    .all(|c| c.water_mu < 760 || c.vegetation_mu == 0));
                assert!(cells
                    .iter()
                    .any(|c| c.vegetation_mu >= 100 && c.water_mu == 0));
                assert_eq!(cells.iter().any(|c| c.lava_mu > 0), preset == Emberlands);
            }
        }
    }

    #[test]
    fn validates_size_and_reproduces_full_seed_bits() {
        assert!(build(8, Preset::Ring, 15).is_empty());
        assert!(build(8, Preset::Ring, 129).is_empty());
        assert!(build(8, Preset::Ring, 255).is_empty());
        assert!(build(8, Preset::Ring, 257).is_empty());
        assert_eq!(build(8, Preset::Ring, 16).len(), 256);
        assert_eq!(build(8, Preset::Ring, 128).len(), 16384);
        let a = build(8, Preset::Continents, 47);
        assert_eq!(a, build(8, Preset::Continents, 47));
        assert_ne!(a, build((1 << 63) | 8, Preset::Continents, 47));
        assert!(a.iter().any(|c| c.water_mu > 0) && a.iter().any(|c| c.vegetation_mu > 0));
        assert!(a
            .iter()
            .all(|c| c.pressure_head == c.elevation_cm * 10 + c.water_mu as i32));
    }

    #[test]
    fn geography_matches_real_presets_not_just_color() {
        let maps = [
            Preset::Continents,
            Preset::Archipelago,
            Preset::Ring,
            Preset::BoxWorld,
            Preset::Wasteland,
            Preset::Custom,
        ]
        .map(|p| build(31, p, 64));
        let at = |m: usize, x: usize, y: usize| maps[m][y * 64 + x];
        for a in 0..maps.len() {
            for b in a + 1..maps.len() {
                assert_ne!(maps[a], maps[b]);
            }
        }
        assert!(
            at(2, 32, 32).water_mu > 0,
            "ring center must be a wet caldera"
        );
        assert_eq!(at(2, 52, 32).water_mu, 0, "ring land arc");
        assert!(at(2, 0, 32).water_mu > 0, "ring has exterior ocean as well");
        assert_eq!(at(3, 32, 32).water_mu, 0, "box center is dry");
        assert!(at(3, 0, 32).water_mu > 0);
        let dry = |m: usize| maps[m].iter().filter(|c| c.water_mu == 0).count();
        assert!(
            dry(1) < dry(0),
            "archipelago has much more sea than continents"
        );
        assert!(dry(4) > dry(3) && maps[4].iter().all(|c| c.vegetation_mu == 0));
    }
}
