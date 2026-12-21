// SPDX-License-Identifier: GPL-3.0-or-later
//! PT-6 hull kit. Use the same quads on the portable depth rasterizer and GLES.
use company_game::ship::{fixtures, Port};
#[path = "dock.rs"]
mod dock;
#[path = "exterior.rs"]
mod exterior;
#[path = "field.rs"]
mod field;
#[path = "freezer.rs"]
mod freezer;
type Point = [f32; 3];
type Paint = [u8; 3];
pub struct Quad {
    pub corners: [Point; 4],
    pub color: Paint,
    pub material: u8,
}
pub struct Hull {
    pub faces: Vec<Quad>,
}
const IRON: Paint = [63, 75, 79];
const DARK: Paint = [22, 28, 33];
const WHITE: Paint = [194, 193, 166];
const BRASS: Paint = [189, 109, 49];
const LIME: Paint = [112, 245, 217];
const GOLD: Paint = [255, 160, 55];
const LAMP: Paint = [255, 238, 197];
const ALERT: Paint = [255, 60, 35];
impl Hull {
    fn face(&mut self, corners: [Point; 4], color: Paint, material: u8) {
        self.faces.push(Quad {
            corners,
            color,
            material,
        });
    }
    fn panel(&mut self, [x, y, z]: Point, [w, h]: [f32; 2], c: Paint, m: u8) {
        let (a, b) = (w * 0.5, h * 0.5);
        self.face(
            [
                [x - a, y, z - b],
                [x + a, y, z - b],
                [x + a, y, z + b],
                [x - a, y, z + b],
            ],
            c,
            m,
        );
    }
    fn block(&mut self, p: Point, size: Point, c: Paint, m: u8) {
        let mut v = [[0.; 3]; 8];
        for (i, corner) in v.iter_mut().enumerate() {
            *corner = std::array::from_fn(|j| {
                p[j] + size[j] * if i & (1 << j) == 0 { -0.5 } else { 0.5 }
            });
        }
        for indices in [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ] {
            self.face(indices.map(|i| v[i]), c, m);
        }
    }
    fn cylinder(&mut self, position: Point, axis: usize, r: f32, len: f32, c: Paint, m: u8) {
        let point = |along: f32, u: f32, v: f32| {
            let mut p = position;
            p[axis] += along * len;
            p[(axis + 1) % 3] += u;
            p[(axis + 2) % 3] += v;
            p
        };
        let ring = |i: usize, d: f32| {
            let (s, t) = (std::f32::consts::TAU * i as f32 / 16.).sin_cos();
            point(d, r * t, r * s)
        };
        for i in 0..16 {
            self.face(
                [
                    ring(i, -0.5),
                    ring(i + 1, -0.5),
                    ring(i + 1, 0.5),
                    ring(i, 0.5),
                ],
                c,
                m,
            );
            for a in [-0.5, 0.5] {
                let center = point(a, 0., 0.);
                self.face([ring(i, a), ring(i + 1, a), center, center], c, m);
            }
        }
    }
    fn side_label(&mut self, [x, y, z]: Point, text: &str, scale: f32, c: Paint) {
        let start = self.faces.len();
        self.stencil([0., 0., z], text, scale, c, false);
        for face in &mut self.faces[start..] {
            for v in &mut face.corners {
                *v = [x, y - x.signum() * v[0], v[2]];
            }
        }
    }
    fn stencil(&mut self, [x, y, z]: Point, text: &str, scale: f32, c: Paint, reverse: bool) {
        let x = x - 4. * scale * text.chars().count() as f32;
        for (i, ch) in text.chars().enumerate() {
            let Some(g) = crate::lettering::glyph(ch) else {
                continue;
            };
            for (r, bits) in g.into_iter().enumerate() {
                let mut k = 0;
                while k < 8 {
                    if bits & (1 << k) == 0 {
                        k += 1;
                        continue;
                    }
                    let first = k;
                    while k < 8 && bits & (1 << k) != 0 {
                        k += 1;
                    }
                    let cx = x + scale * ((8 * i + first) as f32 + 0.5 * (k - first) as f32);
                    self.panel(
                        [
                            if reverse { -cx } else { cx },
                            y,
                            z + (3. - r as f32) * scale,
                        ],
                        [scale * (k - first) as f32, scale],
                        c,
                        1,
                    );
                }
            }
        }
    }
}
impl Default for Hull {
    fn default() -> Self {
        let mut h = Self {
            faces: Vec::with_capacity(6000),
        };
        let accent = BRASS;
        h.block([0., 9., -0.08], [7.6, 18., 0.16], IRON, 5);
        h.block([0., 9., 3.27], [7.6, 18., 0.16], DARK, 0);
        h.block([0., -0.07, 1.6], [7.6, 0.14, 3.2], IRON, 0);
        // Space is drawn on the inside of the bridge glass with a world-space ray.
        h.panel([0., 18.05, 1.6], [7.8, 3.5], [17, 33, 52], 4);
        for x in [-3.6, -1.78, 1.78, 3.6] {
            h.block([x, 17.92, 1.6], [0.13, 0.23, 3.2], DARK, 0);
            h.block([x, 17.796, 1.6], [0.04, 0.03, 3.2], IRON, 0);
        }
        for z in [0.33, 3.01] {
            h.block([0., 17.85, z], [7.6, 0.34, 0.74], IRON, 0);
            h.block([0., 17.65, z], [7.6, 0.11, 0.15], accent, 0);
        }
        for s in [-1., 1.] {
            h.block([3.87 * s, 9., 1.6], [0.16, 18., 3.2], IRON, 0);
            h.block([3.76 * s, 9., 1.05], [0.09, 18., 0.4], accent, 0);
            h.block([3.74 * s, 9., 0.23], [0.11, 18., 0.42], DARK, 0);
            for i in 0..12 {
                let y = 0.75 + i as f32 * 1.5;
                h.block([3.69 * s, y, 1.66], [0.18, 0.13, 3.1], DARK, 0);
                h.block([3.65 * s, y, 1.66], [0.17, 0.052, 2.9], IRON, 0);
                h.block([3.64 * s, y + 0.69, 2.28], [0.22, 1.09, 0.7], DARK, 0);
                h.block([3.6 * s, y + 0.69, 2.28], [0.24, 1.01, 0.59], IRON, 0);
                h.block([3.46 * s, y + 0.43, 2.21], [0.05, 0.23, 0.07], WHITE, 0);
                h.block([1.14 * s, y, 0.009], [0.065, 1.31, 0.016], accent, 0);
                h.block([1.0 * s, y, 0.013], [0.16, 0.06, 0.014], WHITE, 0);
                h.block([1.61 * s, y, 3.04], [0.22, 0.13, 0.3], IRON, 0);
                if i % 2 == 0 {
                    h.block([2.94 * s, y, 0.12], [1.58, 0.085, 0.24], accent, 0);
                    h.block([1.29 * s, y, 0.032], [0.11, 0.27, 0.04], LIME, 1);
                }
            }
            for j in 0..3 {
                h.block(
                    [s * (1.61 + 0.25 * j as f32), 9., 2.99],
                    [0.14, 18., 0.17],
                    if j == 1 { accent } else { IRON },
                    0,
                );
            }
            for i in 0..6 {
                let y = 1.5 + i as f32 * 3.;
                h.block([s * 0.96, y, 3.11], [0.52, 1.93, 0.21], DARK, 0);
                h.block(
                    [s * 0.96, y, 2.997],
                    [0.34, 1.65, 0.036],
                    if i == 2 || i == 4 { LIME } else { LAMP },
                    1,
                );
                for dy in [-0.5, 0., 0.5] {
                    h.block([s * 0.96, y + dy, 2.968], [0.42, 0.035, 0.03], IRON, 0);
                }
            }
        }
        for f in fixtures() {
            use Port::*;
            let (x, y, w, d) = (f.center.x, f.center.y, f.size.x, f.size.y);
            let s = x.signum();
            match f.port {
                None if y == 6. || y == 12. => {
                    h.block([x, y, 1.6], [w, d, 3.2], IRON, 0);
                    h.block([1.38 * s, y, 1.6], [0.25, 0.66, 3.2], DARK, 0);
                    h.block([1.52 * s, y, 1.6], [0.13, 0.6, 2.8], GOLD, 2);
                    h.block([1.30 * s, y, 1.57], [0.18, 0.76, 0.81], LAMP, 1);
                    for n in -2..=2 {
                        h.block(
                            [1.30 * s, y, 1.57 + n as f32 * 0.17],
                            [0.2, 0.79, 0.035],
                            IRON,
                            0,
                        );
                    }
                    h.block([x, y, 1.12], [w, 0.49, 0.47], accent, 0);
                    if x > 0. {
                        h.block([0., y, 2.88], [2.75, 0.6, 0.69], DARK, 0);
                        for offset in [-0.306, 0.306] {
                            let label = match (y == 6., offset > 0.) {
                                (true, true) => "03 / ШЛЮЗ",
                                (false, false) => "01 / РУБКА",
                                _ => "02 / БЫТ",
                            };
                            h.stencil([0., y + offset, 2.83], label, 0.026, LAMP, offset > 0.);
                        }
                    }
                }
                Some(Hatch) => {
                    h.block([0., y, 1.37], [w, d, 2.74], DARK, 0);
                    for sign in [-1., 1.] {
                        h.block([0.53 * sign, 0.5, 1.28], [1., 0.06, 2.5], IRON, 0);
                        h.block([0.92 * sign, 0.55, 1.35], [0.18, 0.06, 2.41], GOLD, 2);
                        h.block([0.34 * sign, 0.56, 1.74], [0.46, 0.1, 0.48], DARK, 0);
                        h.block([0.34 * sign, 0.62, 1.74], [0.36, 0.025, 0.37], LIME, 3);
                    }
                    h.block([0., 0.565, 2.7], [1.96, 0.04, 0.06], GOLD, 1);
                    h.stencil([0., 0.56, 2.3], "ШЛЮЗ", 0.033, LAMP, true);
                }
                Some(Bridge) => {
                    h.block([0., y, 0.46], [w, d, 0.92], DARK, 0);
                    h.block([0., y, 0.87], [w + 0.12, d + 0.08, 0.18], IRON, 0);
                    h.block([0., y - 0.55, 0.66], [w, 0.06, 0.095], accent, 0);
                    for i in -1..=1 {
                        let cx = i as f32 * 1.11;
                        let c = if i == 0 { LIME } else { GOLD };
                        h.block([cx, y + 0.18, 1.164], [1.08, 0.36, 0.54], DARK, 0);
                        h.panel([cx, y - 0.004, 1.17], [0.96, 0.416], c, 3);
                        h.panel([cx, y - 0.008, 1.321], [0.96, 0.10], DARK, 0);
                        let label = match i {
                            -1 => "ДВИГАТЕЛЬ",
                            0 => "КУРС / 06",
                            _ => "КИСЛОРОД",
                        };
                        h.stencil([cx, y - 0.011, 1.32], label, 0.008, c, false);
                        h.block([cx, y + 0.037, 1.453], [1.08, 0.23, 0.042], IRON, 0);
                        for side in [-1., 1.] {
                            h.panel([cx + side * 0.51, y - 0.007, 1.12], [0.013, 0.271], c, 1);
                        }
                        for j in 0..7 {
                            let k = cx - 0.43 + j as f32 * 0.133;
                            h.block([k, y - 0.29, 0.983], [0.095, 0.19, 0.05], DARK, 0);
                            h.block(
                                [k, y - 0.3, 1.017],
                                [0.066, 0.098, 0.023],
                                if j % 3 == 0 { c } else { IRON },
                                if j % 3 == 0 { 1 } else { 0 },
                            );
                        }
                    }
                    h.stencil([0., 15.428, 0.785], "ПОЛСТАВКИ", 0.016, WHITE, false);
                }
                Some(Winch) => {
                    h.block([x, y, 0.21], [w, d, 0.42], IRON, 0);
                    h.cylinder([x, y, 1.], 1, 0.55, 1.42, DARK, 0);
                    for i in 0..12 {
                        h.cylinder(
                            [x, y - 0.605 + i as f32 * 0.11, 1.],
                            1,
                            0.59,
                            0.073,
                            IRON,
                            0,
                        );
                    }
                    for sign in [-1., 1.] {
                        h.cylinder([x, y + sign * 0.72, 1.], 1, 0.77, 0.131, BRASS, 0);
                        h.cylinder([x, y + sign * 0.78, 1.], 1, 0.32, 0.17, DARK, 0);
                        h.block([x, y + sign * 0.92, 0.79], [0.83, 0.17, 1.2], IRON, 0);
                        h.block(
                            [x + 0.44, y + sign * 0.92, 0.85],
                            [0.073, 0.18, 1.13],
                            GOLD,
                            2,
                        );
                    }
                    h.block([x + 0.68, y, 0.72], [0.21, 2.17, 0.13], BRASS, 0);
                    h.block([x + 0.71, y, 1.28], [0.17, 1.02, 0.57], DARK, 0);
                    h.block([x + 0.81, y, 1.32], [0.047, 0.93, 0.21], LIME, 3);
                    h.side_label([x + 0.81, y, 1.13], "СДАТЬ ГРУЗ", 0.011, LAMP);
                }
                Some(Bath) => {
                    h.block([x, y, 0.36], [w, d, 0.72], WHITE, 0);
                    h.block([x, y, 0.737], [w - 0.22, d - 0.24, 0.08], LIME, 6);
                    for dy in [-1.36, 1.36] {
                        h.block([x, y + dy, 1.1], [w, 0.21, 0.88], IRON, 0);
                        h.block([x, y + dy, 1.56], [w, 0.18, 0.07], LIME, 1);
                    }
                    h.block([x - 0.49, y + 0.83, 1.88], [0.23, 0.92, 0.67], DARK, 0);
                    h.block([x - 0.36, y + 0.83, 1.92], [0.05, 0.83, 0.41], LIME, 3);
                    h.side_label([x - 0.363, y + 0.83, 1.64], "ПУЛЬС", 0.013, LIME);
                    for dy in [-1.14, 1.14] {
                        for dx in [-0.55, 0.55] {
                            h.cylinder([x + dx, y + dy, 0.94], 2, 0.033, 0.4, IRON, 0);
                        }
                        h.cylinder([x, y + dy, 1.14], 0, 0.039, 1.16, IRON, 0);
                    }
                    h.side_label([x - 0.507, y - 0.54, 1.43], "ВОЗВРАТ / 0 КР", 0.015, LAMP);
                    h.block([x - 0.6, y, 1.42], [0.17, d, 0.22], DARK, 0);
                    h.block([x + 0.82, y, 0.44], [0.03, 0.46, 0.13], ALERT, 1);
                    h.block([x + 0.82, y, 0.44], [0.03, 0.13, 0.46], ALERT, 1);
                }
                Some(Mess) => {
                    h.block([x, y, 0.45], [w, d, 0.9], IRON, 0);
                    h.block([x, y, 0.94], [w, d, 0.09], WHITE, 0);
                    h.block([x + 0.4, y + 0.32, 1.62], [0.55, 1.79, 1.27], accent, 0);
                    h.block([x + 0.1, y + 0.32, 1.58], [0.08, 1.47, 0.86], DARK, 0);
                    h.side_label([x + 0.05, y + 0.32, 1.805], "СУП / 120", 0.017, GOLD);
                    for i in 0..5 {
                        h.block(
                            [x + 0.045, y - 0.11 + i as f32 * 0.217, 1.59],
                            [0.1, 0.15, 0.09],
                            if i == 0 { LIME } else { IRON },
                            1,
                        );
                    }
                    h.block([x - 0.679, y, 1.09], [0.036, 2.84, 0.072], BRASS, 0);
                    for n in 0..5 {
                        let y = y + n as f32 * 0.27 - 0.23;
                        let x = x - 0.31;
                        h.cylinder(
                            [x, y, 1.15],
                            2,
                            0.106,
                            0.33,
                            if n == 0 { GOLD } else { BRASS },
                            0,
                        );
                        h.cylinder([x, y, 1.16], 2, 0.108, 0.12, WHITE, 0);
                        for z in [1., 1.31] {
                            h.cylinder([x, y, z], 2, 0.115, 0.017, IRON, 0);
                        }
                    }
                }
                Some(Rack) => {
                    h.block([x, y, 1.15], [w, d, 2.3], DARK, 0);
                    h.side_label([x - 0.73, y, 2.216], "ЛИНИИ / 06", 0.019, LAMP);
                    for i in 0..6 {
                        let cy = y + (i as f32 - 2.5) * 0.51;
                        h.block([x - 0.69, cy, 1.24], [0.14, 0.44, 1.74], IRON, 0);
                        h.block([x - 0.77, cy, 1.33], [0.05, 0.26, 1.03], DARK, 0);
                        h.block([x - 0.80, cy, 1.62], [0.035, 0.23, 0.27], LIME, 10 + i);
                        h.block([x - 0.80, cy, 0.68], [0.05, 0.38, 0.08], accent, 0);
                    }
                }
                Some(Radio) => {
                    h.block([x, y, 0.96], [w, d, 1.92], IRON, 0);
                    h.block([x, y, 1.83], [w + 0.026, d + 0.03, 0.26], accent, 0);
                    h.block([x - s * w * 0.5, y, 1.28], [0.08, d - 0.2, 0.83], DARK, 0);
                    h.block(
                        [x - s * (w * 0.5 + 0.056), y, 1.35],
                        [0.046, d - 0.39, 0.47],
                        LIME,
                        3,
                    );
                    for j in -2..=2 {
                        h.block(
                            [x - s * (w * 0.5 + 0.04), y + j as f32 * 0.27, 0.71],
                            [0.09, 0.17, 0.16],
                            if j == 0 { GOLD } else { DARK },
                            if j == 0 { 1 } else { 0 },
                        );
                    }
                    h.side_label([x - 0.57, y, 1.84], "СВЯЗЬ", 0.021, LAMP);
                    h.cylinder([x, y, 2.3], 0, 0.36, w, DARK, 0);
                    for i in -3..=3 {
                        h.block(
                            [x - 0.56, y + i as f32 * 0.073, 2.3],
                            [0.04, 0.035, 0.39],
                            IRON,
                            0,
                        );
                    }
                }
                Some(_) => unreachable!("dock-only fitting"),
                None => {
                    h.block([x, y, 0.57], [w, d, 1.14], IRON, 0);
                    h.block([x, y, 1.13], [w + 0.03, d + 0.03, 0.16], accent, 0);
                    for dy in [-d * 0.35, d * 0.35] {
                        h.block([x, y + dy, 0.63], [w + 0.06, 0.16, 1.21], DARK, 0);
                    }
                }
            }
        }
        h
    }
}
