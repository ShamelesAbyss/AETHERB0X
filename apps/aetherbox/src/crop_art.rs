//! Presentation only: draw a tended bed where the native crop owner has a live plot.
use crate::{view::Camera, World};
use eidolith::{entropy::EntropyMaterial, lumen_aion::LumenQuadInstance};

const LIMIT: usize = 80;

pub(crate) fn append(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    let Some(plots) = state.crops() else { return };
    let pitch = camera.pitch();
    if pitch < 7.0 || pane.contains(&0) {
        return;
    }
    let start = out.len();
    let stop = start
        .saturating_add(LIMIT)
        .min(crate::view::MAX_FRAME_QUADS);
    let origin = camera.origin(pane);
    let [w, h] = pane.map(f32::from);
    for plot in plots.plots() {
        let (x, y) = plot.tile();
        let [px, py] = [
            origin[0] + f32::from(x) * pitch,
            origin[1] + f32::from(y) * pitch,
        ];
        if px >= w || py >= h || px + pitch <= 0.0 || py + pitch <= 0.0 {
            continue;
        }
        let Some(cell) = state.cell(x, y) else {
            continue;
        };
        if cell.material != EntropyMaterial::Soil
            || cell.burning
            || cell.water_mu >= 32
            || cell.lava_mu != 0
            || cell.ice_mu != 0
        {
            continue;
        }
        let tint = if cell.soil_moisture_mu >= 260 {
            [0.32, 0.21, 0.13]
        } else {
            [0.43, 0.28, 0.17]
        };
        let mut bed = Bed {
            px,
            py,
            pitch,
            w,
            h,
            stop,
            out,
        };
        bed.draw(
            plot.growth(),
            plot.stress(),
            plot.is_mature(),
            (x ^ y) % 2 != 0,
            tint,
        );
        if bed.out.len() == stop {
            break;
        }
    }
}

struct Bed<'a> {
    px: f32,
    py: f32,
    pitch: f32,
    w: f32,
    h: f32,
    stop: usize,
    out: &'a mut Vec<LumenQuadInstance>,
}

impl Bed<'_> {
    fn ink(&mut self, [x0, y0, x1, y1]: [f32; 4], top: [f32; 3], bottom: [f32; 3]) {
        if self.out.len() >= self.stop {
            return;
        }
        let x0 = (self.px + x0 * self.pitch).max(0.0);
        let y0 = (self.py + y0 * self.pitch).max(0.0);
        let x1 = (self.px + x1 * self.pitch).min(self.w);
        let y1 = (self.py + y1 * self.pitch).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let [tr, tg, tb] = top;
        let [br, bg, bb] = bottom;
        self.out.push(LumenQuadInstance {
            x0,
            y0,
            x1,
            y1,
            u0: 0.0,
            v0: 0.0,
            u1: 0.0,
            v1: 0.0,
            tr,
            tg,
            tb,
            ta: 0.97,
            br,
            bg,
            bb,
            ba: 0.94,
            flags: 0,
        });
    }

    fn draw(&mut self, growth: u8, stress: u8, mature: bool, stagger: bool, soil: [f32; 3]) {
        let shadow = [0.19, 0.15, 0.10];
        self.ink([0.13, 0.49, 0.87, 0.84], soil, shadow);
        self.ink([0.08, 0.57, 0.92, 0.76], soil, soil.map(|v| v * 0.76));
        self.ink([0.18, 0.69, 0.82, 0.73], shadow, soil);
        let stressed = stress > 0;
        let leaf = if stressed {
            [0.43, 0.40, 0.20]
        } else {
            [0.44, 0.62, 0.24]
        };
        let stem = if stressed {
            [0.34, 0.31, 0.15]
        } else {
            [0.26, 0.43, 0.19]
        };
        let gold = [0.88, 0.67, 0.29];
        if self.pitch < 15.0 {
            let y = if mature {
                0.26
            } else {
                0.56 - f32::from(growth.min(12)) * 0.018
            };
            self.ink(
                [0.26, y, 0.74, 0.64],
                if mature { gold } else { leaf },
                stem,
            );
            return;
        }
        for (i, x) in [0.26, 0.49, 0.72].into_iter().enumerate() {
            let root = 0.65 + if (i % 2 == 0) == stagger { 0.06 } else { 0.0 };
            let height =
                (0.11 + f32::from(growth.min(12)) * 0.026) * if stressed { 0.76 } else { 1.0 };
            let tip = root - height;
            let narrow = if growth < 4 { 0.029 } else { 0.040 };
            self.ink([x - narrow, tip, x + narrow, root], leaf, stem);
            let arm = if i == 1 { -1.0 } else { 1.0 };
            let a = x + arm * 0.10;
            self.ink(
                [x.min(a), tip + height * 0.48, x.max(a), tip + height * 0.73],
                leaf,
                stem,
            );
            if mature {
                self.ink(
                    [x - 0.061, tip - 0.038, x + 0.061, tip + 0.090],
                    gold,
                    [0.62, 0.41, 0.17],
                );
                self.ink(
                    [x - 0.030, tip - 0.074, x + 0.030, tip + 0.003],
                    [0.97, 0.77, 0.40],
                    gold,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_visual_stages_stay_on_the_bed_and_fit_caps() {
        let draw = |growth, stress, mature, stop| {
            let mut out = Vec::new();
            Bed {
                px: 3.0,
                py: 7.0,
                pitch: 32.0,
                w: 100.0,
                h: 100.0,
                stop,
                out: &mut out,
            }
            .draw(growth, stress, mature, false, [0.32, 0.21, 0.13]);
            out
        };
        let shoot = draw(0, 0, false, LIMIT);
        let young = draw(7, 0, false, LIMIT);
        let wilt = draw(7, 2, false, LIMIT);
        let ripe = draw(12, 0, true, LIMIT);
        assert_eq!(
            (shoot.len(), young.len(), wilt.len(), ripe.len()),
            (9, 9, 9, 15)
        );
        assert!(shoot[3].y0 > young[3].y0 && wilt[3].y0 > young[3].y0);
        assert!(ripe.iter().any(|q| q.tr > 0.8 && q.tg > 0.6));
        assert!(ripe.iter().all(|q| q.flags == 0
            && q.x0 > 3.0
            && q.x1 < 35.0
            && q.y0 > 7.0
            && q.y1 < 39.0));
        assert_eq!(draw(12, 0, true, 5).len(), 5);
    }
}
