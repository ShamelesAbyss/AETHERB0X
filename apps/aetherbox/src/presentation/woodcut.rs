// SPDX-License-Identifier: Apache-2.0
//! Original 32-pixel silhouettes baked once in the shared, guttered studio sheet.
//! One sun direction for roofs, stone, leaves, ships and people. No frame-time
//! rasterization, draw-time randomness or additional texture bindings.
use crate::studio::{StudioFrame as F, INNER};
use eidolith_prometheus::png::ImageRgba;
mod armory;
mod dormers;
mod folk;
mod hedgerow;
mod heraldry;
mod landscape;
mod masonry;
mod rivetkin;
mod rotation;
mod scales;
mod sea;

type Color = u32;
const INK: Color = 0x252037;
const DARK: Color = 0x493043;
const BEAM: Color = 0x884533;
const WOOD: Color = 0xcb7850;
const HONEY: Color = 0xf1ab56;
const CREAM: Color = 0xffe6ab;
const LIGHT: Color = 0xfff6cd;
const STONE: Color = 0x807884;
const SHALE: Color = 0x4c5066;

// Culture order is Dawnfolk, Stonekin, Verdant, Emberborn and Lantern Kin.
const ROOFS: [[Color; 4]; 5] = [
    [0x7e343a, 0xc95334, 0xf48339, 0xffcf6d],
    [0x343451, 0x375184, 0x5588b2, 0x9fe2e4],
    [0x143d48, 0x127063, 0x37ab73, 0xb7e67a],
    [0x5e203f, 0xac2648, 0xe84b50, 0xff9964],
    [0x462358, 0x793981, 0xb169bd, 0xffb2be],
];
struct Pen(ImageRgba);
impl Pen {
    fn dot(&mut self, x: i32, y: i32, c: Color) {
        if (0..32).contains(&x) && (0..32).contains(&y) {
            self.0.set(
                x as usize,
                y as usize,
                [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255],
            );
        }
    }
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32, c: Color) {
        for y in t..=b {
            for x in l..=r {
                self.dot(x, y, c)
            }
        }
    }
    fn line(&mut self, x: i32, y: i32, u: i32, v: i32, c: Color) {
        let n = (u - x).abs().max((v - y).abs()).max(1);
        for i in 0..=n {
            self.dot(
                (x * (n - i) + u * i + n / 2) / n,
                (y * (n - i) + v * i + n / 2) / n,
                c,
            )
        }
    }
    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for j in -h..=h {
            for i in -w..=w {
                if i * i * h * h + j * j * w * w <= w * w * h * h {
                    self.dot(x + i, y + j, c);
                }
            }
        }
    }
    fn pane(&mut self, x: i32, y: i32) {
        self.rect(x - 1, y - 1, x + 2, y + 3, DARK);
        self.rect(x, y, x + 1, y + 2, 0xff972d);
        self.rect(x, y, x, y + 1, LIGHT);
        self.line(x - 1, y + 3, x + 2, y + 3, WOOD);
    }
    fn post(&mut self, x: i32, t: i32, b: i32) {
        self.rect(x, t, x + 1, b, DARK);
        self.line(x, t, x, b, WOOD);
    }
    fn wagon(&mut self, k: F) {
        self.rect(4, 16, 25, 22, DARK);
        self.rect(5, 17, 24, 20, WOOD);
        self.line(5, 18, 24, 18, CREAM);
        if k == F::TimberWagon {
            for (x, y) in [(5, 14), (10, 14), (7, 10)] {
                self.rect(x, y - 2, x + 14, y + 2, BEAM);
                self.line(x, y - 1, x + 13, y - 1, WOOD);
                self.oval(x, y, 2, 2, HONEY);
                self.dot(x, y, BEAM)
            }
        } else {
            for (x, y) in [(7, 13), (14, 13), (18, 12), (12, 10)] {
                self.oval(x, y, 4, 3, SHALE);
                self.oval(x - 1, y - 1, 3, 2, 0xb0afae);
                self.line(x - 2, y - 2, x, y - 2, LIGHT);
            }
        }
        for x in [9, 21] {
            self.oval(x, 23, 4, 4, INK);
            self.oval(x, 23, 3, 3, WOOD);
            self.oval(x, 23, 2, 2, DARK);
            self.dot(x, 23, CREAM);
        }
        self.post(24, 6, 20);
        self.rect(25, 6, 29, 9, 0xde414a);
        self.line(25, 6, 29, 6, HONEY);
    }
    fn field(&mut self, k: F) {
        self.rect(1, 6, 30, 29, DARK);
        self.rect(2, 6, 29, 27, BEAM);
        for row in 0..4 {
            let y = 10 + row * 5;
            self.line(2, y, 29, y, 0x623d31);
            self.line(2, y - 1, 29, y - 1, 0xc57c48);
            for x in (3..29).step_by(3) {
                let (h, stem, top) = match k {
                    F::Sprouts => (3, 0x55702f, 0xb0da4f),
                    F::Barley => (6, 0xb67522, 0xffda5a),
                    F::Wilt => (2, 0x914431, 0xcb9542),
                    _ => {
                        self.dot(x, y - 2, HONEY);
                        continue;
                    }
                };
                let h = h + (x + row) % 2;
                self.line(x, y, x - 1, y - h, stem);
                self.line(x, y - h + 2, x + 1, y - h, top);
                self.dot(x - 1, y - h, top);
                if k == F::Barley {
                    self.dot(x, y - h - 1, LIGHT)
                }
            }
        }
        for x in [3, 16, 27] {
            self.post(x, 23, 29)
        }
        self.line(3, 25, 28, 25, CREAM);
        self.line(3, 26, 28, 26, WOOD);
    }
    fn accent(&mut self, k: F) {
        match k {
            F::SunStar => {
                self.line(16, 6, 16, 26, LIGHT);
                self.line(5, 16, 27, 16, LIGHT);
                self.oval(16, 16, 3, 2, 0xffffff);
                self.oval(16, 16, 2, 3, 0xffffff);
            }
            F::Puff => {
                self.oval(17, 14, 8, 7, LIGHT);
                self.oval(11, 20, 5, 4, LIGHT);
                self.oval(23, 7, 3, 3, LIGHT);
            }
            F::Pike => self.pike(),
            F::Standard => self.standard(),
            F::Ripple => {
                for (x, y, w) in [
                    (4, 16, 6),
                    (12, 15, 12),
                    (21, 13, 6),
                    (10, 20, 8),
                    (20, 19, 3),
                ] {
                    self.line(x, y, x + w, y, 0xe4ffff)
                }
            }
            F::Tuft => self.wings(),
            _ => {
                let (stem, high) = (0xae7a40, 0xffdc83);
                for x in [5i32, 9, 12, 15, 18, 22, 25] {
                    let y = 20 + (x * 11) % 7;
                    self.line(x + 1, 26, x - 2, y, stem);
                    self.line(x, 25, x + 2, y - 2, high);
                }
            }
        }
    }
}

pub(crate) fn paint(k: F) -> ImageRgba {
    paint_seeded(k, 0)
}

pub(crate) fn paint_seeded(k: F, seed: u64) -> ImageRgba {
    let salt = ((seed as u32) ^ (seed >> 32) as u32)
        .wrapping_mul(0x85eb_ca77) ^ (k as u32).wrapping_mul(0x7feb_352d);
    let mut p = Pen(ImageRgba::new(INNER, INNER, [0; 4]));
    let i = k as usize;
    if (F::DawnHall as usize..=F::LanternLodge as usize).contains(&i) {
        let off = i - F::DawnHall as usize;
        p.home(off / 4, off % 4);
    } else if (F::DawnCitizen as usize..=F::LanternStride as usize).contains(&i) {
        let off = i - F::DawnCitizen as usize;
        p.person(off / 2, off % 2 == 1);
    } else if (F::Lane1 as usize..=F::Lane15 as usize).contains(&i) {
        p.lane(i - F::Lane1 as usize + 1, seed);
    } else if (F::Bank1 as usize..=F::Bank15 as usize).contains(&i) {
        p.bank((i - F::Bank1 as usize + 1) as u32, salt);
    } else if (F::Barley20 as usize..=F::Pea100 as usize).contains(&i) {
        use crate::civilizations::CivicCrop::*;
        let at = i - F::Barley20 as usize;
        p.rotation([Barley, Sunflower, Squash, Pea][at / 5], (at % 5) as i32);
    } else {
        match k {
            F::RivetHall | F::RivetCottage | F::RivetLoft | F::RivetLodge => p.rivet_home(i - F::RivetHall as usize),
            F::RivetCitizen | F::RivetStride => p.goblin(k == F::RivetStride),
            F::TownDormers | F::GroveDormers => p.dormers(k),
            F::Cindercoil => p.dragon(),
            F::Flintskitter => p.skitter(),
            F::FoamCorner => p.bank(0, salt),
            F::Bloom => p.clusters(salt),
            F::CurrentEast | F::CurrentSouth | F::SwellA | F::SwellB => p.swell(k),
            F::Summit | F::Glacier | F::Scree | F::Crag => p.mountain(k, salt),
            F::DuneGrass => p.grasses(salt),
            F::Timberline | F::OldOak | F::FirGroup | F::Mangrove | F::RedMaple => p.tree(k, salt),
            F::StonePad | F::TimberFrame | F::RoofFrame | F::Ruin | F::Citadel => p.site(k),
            F::Clinker => p.sail(),
            F::TimberWagon | F::StoneWagon => p.wagon(k),
            F::Furrows | F::Sprouts | F::Barley | F::Wilt => p.field(k),
            F::Crown | F::Cedar | F::Cherry | F::CopperBeech | F::Osier | F::Cypress => p.tree(k, salt),
            _ => p.accent(k),
        }
    }
    p.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "exports original atlas artwork into a fresh ASTRA_EVIDENCE folder"]
    fn settlement_sheet() {
        use eidolith_prometheus::png::encode_rgba_png;
        use std::io::Write;
        let folder = std::path::PathBuf::from(std::env::var_os("ASTRA_EVIDENCE").unwrap());
        let mut out = ImageRgba::new(
            8 * 108,
            (F::ALL.len() - F::DawnHall as usize).div_ceil(8) * 108,
            [161, 188, 110, 255],
        );
        for (i, &key) in F::ALL[F::DawnHall as usize..].iter().enumerate() {
            let image = paint(key);
            for y in 0..96 {
                for x in 0..96 {
                    let pixel = image.get(x / 3, y / 3);
                    if pixel[3] != 0 {
                        out.set(i % 8 * 108 + 6 + x, i / 8 * 108 + 6 + y, pixel);
                    }
                }
            }
        }
        let png = encode_rgba_png(out.width as u32, out.height as u32, &out.data);
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(folder.join("settlement-atlas.png"))
            .unwrap()
            .write_all(&png)
            .unwrap();
    }
    #[test]
    fn every_settlement_pose_is_distinct_and_set_inside_its_gutter() {
        let mut images = std::collections::BTreeSet::new();
        for &key in &F::ALL[F::DawnHall as usize..] {
            let img = paint(key);
            let solid = img.data.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert!(solid > 12 && solid < INNER * INNER, "{key:?} {solid}");
            if !key.edge_to_edge() {
                for x in 0..INNER {
                    for (a, b) in [(x, 0), (0, x), (31, x), (x, 31)] {
                        assert_eq!(img.get(a, b)[3], 0, "{key:?} touches {a},{b}");
                    }
                }
            }
            assert!(images.insert(img.data), "{key:?} repeats an earlier sprite");
        }
    }
}
