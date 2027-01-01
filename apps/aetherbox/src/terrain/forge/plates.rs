// SPDX-License-Identifier: Apache-2.0
//! Signed distance fields in a common 2048-unit chart. A family specifies
//! processes and ranges, never reserved island or settlement positions.
use super::*;

struct Stream(u64, u32);
impl Stream {
    fn pick(&mut self, low: i32, high: i32) -> i32 {
        let v = hash_domain(self.0, DOMAIN_PROVINCES, 0, 0, 0, self.1);
        self.1 += 1;
        low + (v % (high - low + 1) as u64) as i32
    }
}

// Twenty-four bearings, with a fixed unit of 256. No platform trig calls.
fn axis(a: i32) -> (i32, i32) {
    let i = a.rem_euclid(24);
    let (c, s) = [
        (256, 0),
        (247, 66),
        (222, 128),
        (181, 181),
        (128, 222),
        (66, 247),
    ][(i % 6) as usize];
    match i / 6 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

fn shift((x, y): (i32, i32), a: i32, distance: i32) -> (i32, i32) {
    let (c, s) = axis(a);
    (x + c * distance / 256, y + s * distance / 256)
}

struct Plate {
    center: (i32, i32),
    axis: (i32, i32),
    width: i32,
    squash: i32,
}

impl Plate {
    fn new(center: (i32, i32), bearing: i32, length: i32, width: i32) -> Self {
        Self {
            center,
            axis: axis(bearing),
            width,
            squash: width * 256 / length,
        }
    }
    fn sample(&self, x: i32, y: i32) -> i32 {
        let (dx, dy) = (x - self.center.0, y - self.center.1);
        let (c, s) = self.axis;
        let u = ((dx * c + dy * s) / 256).abs() * self.squash / 256;
        let v = ((dy * c - dx * s) / 256).abs();
        self.width - u.max(v) - u.min(v) * 3 / 8
    }
}

#[derive(Default)]
struct Crust {
    blocks: Vec<Plate>,
    cuts: Vec<Plate>,
    islands: Vec<Plate>,
    plates: Vec<(i32, i32)>,
    strait: Option<Plate>,
}

impl Crust {
    /// A divergent margin remains submerged even when the sampled tide is low.
    /// Signed squared distances avoid a floating-point Voronoi construction.
    fn fissure(&self, x: i32, y: i32, width: i32) -> i32 {
        if let Some(fault) = &self.strait {
            return (-fault.sample(x, y) * 2).max(
                self.islands
                    .iter()
                    .map(|p| p.sample(x, y))
                    .max()
                    .unwrap_or(-4096),
            );
        }
        if self.plates.len() < 2 {
            return 4096;
        }
        let mut first = i32::MAX;
        let mut second = i32::MAX;
        let mut length = 0;
        let mut next = 0;
        for &(cx, cy) in &self.plates {
            let (u, v) = ((x - cx).abs(), (y - cy).abs());
            let d = u * u + v * v;
            let len = u.max(v) + 3 * u.min(v) / 8;
            if d < first {
                (second, first) = (first, d);
                (next, length) = (length, len);
            } else if d < second {
                second = d;
                next = len;
            }
        }
        (second - first) / (length + next).max(1) - width
    }

    fn sample(&self, x: i32, y: i32) -> i32 {
        let envelope =
            |items: &[Plate]| items.iter().map(|m| m.sample(x, y)).max().unwrap_or(-4096);
        envelope(&self.blocks)
            .min(-envelope(&self.cuts) * 2)
            .max(envelope(&self.islands))
    }
    // Try several well-spaced origins. Distance from coast, rather than a
    // fixed grid, determines where the next slab or island arc can emerge.
    fn origin(&self, r: &mut Stream, range: i32) -> (i32, i32) {
        (0..7)
            .map(|_| {
                let point = (r.pick(-range, range), r.pick(-range, range));
                (r.pick(-210, 210) - self.sample(point.0, point.1), point)
            })
            .max()
            .unwrap()
            .1
    }
}

fn structure(r: &mut Stream, family: Preset) -> (Crust, usize) {
    let mut crust = Crust::default();
    let bearing = r.pick(0, 23);
    let center = (r.pick(-185, 185), r.pick(-185, 185));
    let cover = match family {
        Preset::ShatteredSeas => {
            let clusters = r.pick(3, 6);
            for j in 0..clusters {
                let o = crust.origin(r, if j == 0 { 422 } else { 697 });
                let heading = r.pick(0, 23);
                let span = if j == 0 && clusters < 5 {
                    r.pick(310, 470)
                } else {
                    r.pick(155, 324)
                };
                crust
                    .blocks
                    .push(Plate::new(o, heading, span, span * r.pick(54, 95) / 100));
                // Bent volcanic chains run beyond asymmetric larger islands.
                let mut tip = shift(o, heading, span);
                for k in 0..r.pick(2, 5) {
                    let a = heading + k * r.pick(-2, 2);
                    tip = shift(tip, a, r.pick(145, 279));
                    if tip.0.abs().max(tip.1.abs()) > 860 {
                        break;
                    }
                    crust
                        .blocks
                        .push(Plate::new(tip, a, r.pick(87, 179), r.pick(53, 130)));
                }
                if r.pick(0, 2) != 0 {
                    crust.cuts.push(Plate::new(
                        shift(o, heading, span / 2),
                        heading + 5,
                        span,
                        r.pick(22, 50),
                    ));
                }
            }
            for p in &crust.blocks {
                if crust
                    .plates
                    .iter()
                    .all(|&(x, y)| (x - p.center.0).abs() + (y - p.center.1).abs() > 179)
                {
                    crust.plates.push(p.center);
                }
            }
            r.pick(280, 438)
        }
        Preset::DrownedCrown => {
            let basin = shift(center, bearing + 5, r.pick(74, 210));
            crust.blocks.push(Plate::new(
                center,
                bearing,
                r.pick(788, 984),
                r.pick(635, 808),
            ));
            for _ in 0..r.pick(3, 7) {
                let a = r.pick(0, 23);
                crust.blocks.push(Plate::new(
                    shift(center, a, r.pick(404, 674)),
                    a + r.pick(2, 8),
                    r.pick(240, 560),
                    r.pick(164, 359),
                ));
            }
            crust.cuts.push(Plate::new(
                basin,
                bearing + r.pick(-4, 4),
                r.pick(392, 542),
                r.pick(284, 399),
            ));
            let breaches = r.pick(0, 3);
            for j in 0..r.pick(4, 8) {
                let a = r.pick(0, 23);
                let reach = if j < breaches {
                    r.pick(349, 550)
                } else {
                    r.pick(152, 257)
                };
                crust.cuts.push(Plate::new(
                    shift(basin, a, reach + 105),
                    a,
                    reach + 70,
                    r.pick(46, 135),
                ));
            }
            for _ in 0..r.pick(0, 3) {
                let a = r.pick(0, 23);
                crust.islands.push(Plate::new(
                    shift(basin, a, r.pick(35, 225)),
                    a + 7,
                    r.pick(66, 182),
                    r.pick(49, 109),
                ));
            }
            r.pick(376, 514)
        }
        Preset::WanderingContinents => {
            let count = r.pick(2, 5);
            for j in 0..count {
                let o = crust.origin(r, if j == 0 { 454 } else { 617 });
                crust.plates.push(o);
                let a = r.pick(0, 23);
                let radius = if j == 0 {
                    r.pick(416, 645)
                } else {
                    r.pick(260, 537)
                };
                crust.blocks.push(Plate::new(
                    o,
                    a,
                    radius + 149,
                    radius * r.pick(58, 95) / 100,
                ));
                for _ in 0..r.pick(1, 4) {
                    let heading = r.pick(0, 23);
                    crust.blocks.push(Plate::new(
                        shift(o, heading, radius),
                        heading + 3,
                        r.pick(165, 396),
                        r.pick(95, 246),
                    ));
                }
                if j == 0 && r.pick(0, 2) == 0 {
                    crust
                        .cuts
                        .push(Plate::new(o, a + 3, r.pick(129, 272), r.pick(95, 170)));
                }
            }
            r.pick(418, 593)
        }
        Preset::RiftCoast => {
            let gap = r.pick(56, 222);
            crust.strait = Some(Plate::new(center, bearing, 3000, gap / 2 + 24));
            for sign in [-1, 1] {
                let width = r.pick(220, 453);
                let offset = shift(center, bearing + 6, sign * (width + gap / 2));
                let o = shift(offset, bearing, r.pick(-250, 250));
                crust
                    .blocks
                    .push(Plate::new(o, bearing, r.pick(820, 1469), width));
                for _ in 0..r.pick(3, 8) {
                    let foot = shift(
                        shift(o, bearing, r.pick(-812, 812)),
                        bearing + 6,
                        -sign * width,
                    );
                    crust.cuts.push(Plate::new(
                        foot,
                        bearing + r.pick(3, 9),
                        r.pick(168, 458),
                        r.pick(23, 61),
                    ));
                }
            }
            for _ in 0..r.pick(1, 5) {
                crust.islands.push(Plate::new(
                    shift(center, bearing, r.pick(-636, 636)),
                    bearing,
                    r.pick(96, 210),
                    r.pick(40, 119),
                ));
            }
            r.pick(364, 529)
        }
        Preset::Emberlands => {
            // Overlapping volcanic shields trace a wandering hot spot.
            // Earlier cones can collapse into lakes or break to open water.
            let mut cone = shift(center, bearing, -r.pick(285, 640));
            let mut heading = bearing;
            let broken = r.pick(0, 2) != 0;
            for k in 0..r.pick(3, 6) {
                let radius = r.pick(260, 529);
                if broken && (k % 2 == 0 || r.pick(0, 1) == 0) {
                    crust.plates.push(cone);
                }
                crust
                    .blocks
                    .push(Plate::new(cone, heading, radius + r.pick(38, 283), radius));
                if k == 0 || r.pick(0, 2) == 0 {
                    let mouth = shift(cone, heading + 5, r.pick(-radius, radius));
                    let pit = radius * r.pick(30, 56) / 100;
                    crust
                        .cuts
                        .push(Plate::new(mouth, heading + 4, pit + 45, pit));
                }
                heading += r.pick(-4, 4);
                let next = shift(cone, heading, r.pick(340, 606));
                cone = if next.0.abs().max(next.1.abs()) > 752 {
                    crust.origin(r, 645)
                } else {
                    next
                };
            }
            r.pick(395, 587)
        }
        Preset::RiverKingdoms => {
            crust.blocks.push(Plate::new(
                center,
                bearing,
                r.pick(717, 1090),
                r.pick(449, 699),
            ));
            for _ in 0..r.pick(4, 8) {
                let a = r.pick(0, 23);
                crust.blocks.push(Plate::new(
                    shift(center, a, r.pick(305, 690)),
                    a + r.pick(-5, 5),
                    r.pick(258, 615),
                    r.pick(224, 434),
                ));
            }
            for _ in 0..r.pick(1, 4) {
                let a = r.pick(0, 23);
                let reach = r.pick(186, 464);
                let base = r.pick(575, 947);
                crust.cuts.push(Plate::new(
                    shift(center, a, base),
                    a + r.pick(-3, 3),
                    reach,
                    r.pick(63, 174),
                ));
            }
            r.pick(536, 692)
        }
        _ => unreachable!("only evolved terrain families have plates"),
    };
    (crust, cover as usize)
}

pub(super) fn uplift(key: u64, family: Preset, n: usize) -> Vec<Site> {
    let (crust, cover) = structure(&mut Stream(key, 0), family);
    let mut land = Vec::with_capacity(n * n);
    let mut heights = Vec::with_capacity(n * n);
    let mut margins = Vec::with_capacity(n * n);
    let opening = match family {
        Preset::ShatteredSeas => 49 + (key % 63) as i32,
        Preset::Emberlands => 30 + (key % 81) as i32,
        Preset::WanderingContinents => {
            if key % 5 == 0 {
                6
            } else {
                49 + (key % 124) as i32
            }
        }
        _ => 0,
    };
    let detail = (2048 / n as i32).max(16);
    for i in 0..n * n {
        let (x, y) = (coord(i % n, n), coord(i / n, n));
        let noise = |ns, s, o| lattice_noise(key, ns, x, y, s, s, o) - 2048;
        let u = x + noise(DOMAIN_PROVINCES, 431, 1) / 11 + noise(DOMAIN_PROVINCES, 134, 2) / 32;
        let v = y + noise(DOMAIN_PROVINCES, 379, 3) / 11 + noise(DOMAIN_PROVINCES, 155, 4) / 32;
        let cut = noise(DOMAIN_PROVINCES, 238, 5) / 20
            + noise(DOMAIN_PROVINCES, 94, 6) / 40
            + noise(DOMAIN_PROVINCES, detail * 2, 7) / 100;
        let edge = |v: i32| (v.abs() - 762).max(0).pow(2) / 167;
        let h = crust.sample(u, v) + cut - edge(x) - edge(y);
        heights.push(h);
        margins.push(crust.fissure(u, v, opening) + cut / 4);
        let grain = noise(DOMAIN_DECOR, 83, 0);
        let rain = if family == Preset::Emberlands {
            325
        } else {
            410
        } + noise(DOMAIN_CLIMATE, 370, 0) / 7
            + noise(DOMAIN_CLIMATE, 164, 1) / 19;
        // A folded fault line, broken by broad saddles, cuts across plate
        // margins. The grain adds detail at a finer scale than the divides.
        let mut fault =
            (980 - (lattice_noise(key, DOMAIN_UPLIFT, u, v, 434, 356, 3) - 2048).abs()).max(0);
        if let Some(scarp) = &crust.strait {
            // Uplift parallel to the strait. The same wind-cut saddles that
            // break the inland spine also leave gaps in the escarpment.
            fault = fault.max(1200 - (scarp.sample(u, v) + 147).abs() * 7);
        }
        let pass = (noise(DOMAIN_UPLIFT, 240, 4) + 960).clamp(0, 1950);
        land.push(Site {
            bed: h,
            rain,
            grain,
            ridge: fault * pass / 4250,
            ..Site::default()
        });
    }
    // Sea level is a percentile, not a constant height or a candidate retry.
    // This bounds habitable area even when several plates overlap.
    let rank = heights.len() * (1000 - cover) / 1000;
    let sea = *heights.select_nth_unstable(rank).1;
    let raw: Vec<_> = land
        .iter()
        .zip(margins)
        .map(|(p, gap)| (p.bed - sea).min(gap))
        .collect();
    for (i, p) in land.iter_mut().enumerate() {
        let h = raw[i];
        let dry = neighbors(i, n).filter(|&j| raw[j] > 0).count();
        let rim = i < n || i >= n * n - n || i % n == 0 || i % n == n - 1;
        let h = if rim {
            h.min(-24)
        } else if dry == 0 {
            h.min(-6)
        } else if dry == 4 {
            h.max(4)
        } else {
            h
        };
        p.bed = if h <= 0 {
            (h / 3 - (-h - 86).max(0) / 2).clamp(-412, -1)
        } else {
            let gain = match family {
                Preset::ShatteredSeas => 75,
                Preset::RiftCoast | Preset::Emberlands => 145,
                Preset::RiverKingdoms => 90,
                _ => 112,
            };
            let rise = if family == Preset::ShatteredSeas {
                h * 3 / 4
            } else {
                h * 2 / 5
            };
            let crest = rise.min(182) + p.ridge * (h - 19).clamp(0, gain) / gain;
            (crest + (crest - 350).max(0) * 4).clamp(1, 1090)
        };
    }
    land
}
