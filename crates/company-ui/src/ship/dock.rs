// SPDX-License-Identifier: GPL-3.0-or-later
//! Olovo berth 06. All dimensions in metres. The same mesh serves GLES and CPU.
use super::*;
use company_game::ship::dock_fittings;
use std::f32::consts::{PI, TAU};

const HULL: Paint = [158, 162, 168];
const CARBON: Paint = [29, 32, 41];
const HOT: Paint = [255, 73, 63];
const WINE: Paint = [168, 37, 43];
const SKY: Paint = [107, 203, 255];

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: Point) -> Point {
    let len = a[0].hypot(a[1]).hypot(a[2]).max(0.00001);
    a.map(|x| x / len)
}
impl Hull {
    // Sweep a tapered profile along any strut. A single face ring also makes
    // a good hollow structural tube, without drawing any hidden end caps.
    pub(super) fn sleeve(
        &mut self,
        a: Point,
        b: Point,
        r: [f32; 2],
        sides: usize,
        c: Paint,
        m: u8,
    ) {
        let d = unit(std::array::from_fn(|i| b[i] - a[i]));
        let u = unit(cross(
            d,
            if d[2].abs() > 0.95 {
                [0., 1., 0.]
            } else {
                [0., 0., 1.]
            },
        ));
        let v = cross(d, u);
        let pair = |i: usize| {
            let (s, t) = (TAU * i as f32 / sides as f32).sin_cos();
            let point =
                |p: Point, k: f32| std::array::from_fn(|j| p[j] + k * (u[j] * t + v[j] * s));
            [point(a, r[0]), point(b, r[1])]
        };
        let mut head = pair(0);
        for i in 1..=sides {
            let tail = pair(i);
            self.face([head[0], tail[0], tail[1], head[1]], c, m);
            head = tail;
        }
    }
    pub(super) fn pipe(&mut self, a: Point, b: Point, r: f32, c: Paint, m: u8) {
        self.sleeve(a, b, [r, r], 6, c, m);
    }
    fn oval(&mut self, p: Point, r: Point, c: Paint, m: u8) {
        let pt = |i: usize, j: usize| {
            let (a, b) = (i as f32 * TAU / 12.).sin_cos();
            let (h, w) = (j as f32 * PI / 7. - PI * 0.5).sin_cos();
            [p[0] + r[0] * w * b, p[1] + r[1] * w * a, p[2] + r[2] * h]
        };
        for i in 0..12 {
            for j in 0..7 {
                self.face(
                    [pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1)],
                    c,
                    m,
                );
            }
        }
    }
    pub(super) fn arch(
        &mut self,
        [x, y, z]: Point,
        r: f32,
        thick: f32,
        c: Paint,
        m: u8,
        span: [f32; 2],
    ) {
        let point = |a: f32| [x + r * a.cos(), y, z + r * a.sin()];
        let mut prev = point(span[0]);
        for i in 1..=30 {
            let next = point(span[0] + (span[1] - span[0]) * i as f32 / 30.);
            self.pipe(prev, next, thick, c, m);
            prev = next;
        }
    }
    // An eight-sided cross section, with a separate lip and beveled shoulder.
    fn plinth(&mut self, [x, y, z]: Point, [w, d, h]: Point, col: Paint, m: u8) {
        let vertex = |i: usize, k: f32, dz: f32| {
            let (u, v) = [
                (-0.77, -1.),
                (0.77, -1.),
                (1., -0.65),
                (1., 0.65),
                (0.77, 1.),
                (-0.77, 1.),
                (-1., 0.65),
                (-1., -0.65),
            ][i % 8];
            [x + w * 0.5 * k * u, y + d * 0.5 * k * v, z + dz * h]
        };
        for i in 0..8 {
            let j = i + 1;
            for (a, b, u, v) in [
                (0., 0.12, 0.89, 1.),
                (0.12, 0.88, 1., 1.),
                (0.88, 1., 1., 0.89),
            ] {
                self.face(
                    [
                        vertex(i, u, a),
                        vertex(j, u, a),
                        vertex(j, v, b),
                        vertex(i, v, b),
                    ],
                    col,
                    m,
                );
            }
            let mid = [x, y, z + h];
            self.face([vertex(i, 0.89, 1.), vertex(j, 0.89, 1.), mid, mid], col, m);
        }
    }
    fn clerk(&mut self, x: f32, y: f32) {
        // Nika leans across the scale with one hand on its reader.
        self.oval([x, y, 1.27], [0.272, 0.192, 0.426], WINE, 0);
        self.cylinder([x, y, 1.565], 2, 0.202, 0.095, DARK, 0);
        self.oval([x, y - 0.042, 1.787], [0.234, 0.227, 0.25], WHITE, 0);
        self.oval([x, y - 0.126, 1.805], [0.224, 0.22, 0.164], [9, 19, 28], 7);
        for s in [-1., 1.] {
            self.cylinder([x + s * 0.228, y - 0.057, 1.78], 0, 0.118, 0.067, CARBON, 0);
            self.cylinder([x + s * 0.266, y - 0.057, 1.78], 0, 0.074, 0.019, BRASS, 0);
            self.oval(
                [x + 0.073 * s, y - 0.332, 1.796],
                [0.015, 0.012, 0.037],
                GOLD,
                1,
            );
            let shoulder = [x + 0.254 * s, y, 1.458];
            let elbow = [x + 0.35 * s, y - 0.108, 1.176];
            let wrist = [x + 0.222 * s, y - 0.427, 1.125];
            self.sleeve(shoulder, elbow, [0.122, 0.091], 10, WINE, 0);
            self.oval(shoulder, [0.135, 0.152, 0.118], WHITE, 0);
            self.oval(elbow, [0.101, 0.107, 0.103], DARK, 0);
            self.sleeve(elbow, wrist, [0.11, 0.075], 9, WHITE, 0);
            self.oval(wrist, [0.097, 0.123, 0.06], DARK, 0);
            self.pipe(
                [x + s * 0.18, y - 0.123, 1.52],
                [x + s * 0.11, y - 0.2, 1.12],
                0.028,
                DARK,
                0,
            );
        }
        self.panel([x, y - 0.197, 1.375], [0.14, 0.1], WHITE, 0);
        self.panel([x, y - 0.202, 1.391], [0.09, 0.027], HOT, 1);
        self.pipe(
            [x - 0.235, y - 0.116, 1.743],
            [x - 0.1, y - 0.33, 1.67],
            0.011,
            IRON,
            0,
        );
        self.oval(
            [x - 0.105, y - 0.329, 1.67],
            [0.045, 0.025, 0.022],
            CARBON,
            0,
        );
    }

    fn booth(&mut self, port: Port, x: f32, y: f32, w: f32, d: f32) {
        let accent = match port {
            Port::Weigh | Port::Gear => GOLD,
            Port::Link | Port::Scan => SKY,
            _ => HOT,
        };
        let front = y - d * 0.5;
        self.plinth([x, y, 0.], [w, d, 0.17], CARBON, 0);
        self.plinth([x, y, 0.165], [w * 0.84, d * 0.81, 0.69], IRON, 0);
        self.plinth([x, y, 0.82], [w, d, 0.16], DARK, 0);
        self.plinth([x, y, 0.971], [w, d, 0.033], accent, 1);
        self.plinth([x, y, 1.], [w, d, 0.07], HULL, 0);
        for i in -4..=4 {
            let dx = i as f32 * 0.086;
            self.pipe(
                [x + dx, y - d * 0.411, 0.31],
                [x + dx, y - d * 0.411, 0.63],
                0.025,
                DARK,
                0,
            );
        }
        for s in [-1., 1.] {
            let xc = x + s * w * 0.405;
            self.pipe([xc, y + 0.22, 0.36], [xc, y + 0.22, 2.48], 0.049, IRON, 0);
            self.pipe([xc, y + 0.22, 2.18], [xc, y + 0.22, 2.52], 0.06, accent, 1);
        }
        self.plinth([x, y + 0.22, 2.176], [w, 0.234, 0.404], CARBON, 0);
        self.stencil([x, y + 0.095, 2.38], port.name(), 0.019, accent, false);
        self.pipe(
            [x - w * 0.378, y + 0.097, 2.23],
            [x + w * 0.378, y + 0.097, 2.23],
            0.012,
            accent,
            1,
        );
        // Front service fascia, illuminated tray and angled scanner glass.
        self.panel([x, y - d * 0.51, 0.9], [w * 0.56, 0.074], CARBON, 0);
        for i in -4..=4 {
            self.panel(
                [x + 0.09 * i as f32, y - d * 0.512, 0.9],
                [0.061, 0.025],
                if i > 2 { IRON } else { accent },
                1,
            );
        }
        if port == Port::Weigh {
            let s = x + 0.61;
            self.block([s, front + 0.22, 1.185], [0.46, 0.26, 0.23], DARK, 0);
            self.panel([s, front + 0.086, 1.183], [0.39, 0.054], CARBON, 0);
            self.panel([s, front + 0.082, 1.217], [0.34, 0.01], GOLD, 1);
            self.face(
                [
                    [s - 0.18, front + 0.084, 1.181],
                    [s + 0.18, front + 0.084, 1.181],
                    [s + 0.18, front + 0.024, 1.1],
                    [s - 0.18, front + 0.024, 1.1],
                ],
                WHITE,
                0,
            );
            self.face(
                [
                    [s - 0.21, front + 0.089, 1.30],
                    [s + 0.21, front + 0.089, 1.30],
                    [s + 0.21, front + 0.25, 1.56],
                    [s - 0.21, front + 0.25, 1.56],
                ],
                LIME,
                3,
            );
            self.stencil([s, front + 0.246, 1.625], "КАРГО", 0.011, GOLD, false);
            self.clerk(x + 0.08, y + 0.016);
            self.cylinder([x - 0.56, y - 0.147, 1.094], 2, 0.266, 0.05, CARBON, 0);
            self.cylinder([x - 0.56, y - 0.147, 1.129], 2, 0.221, 0.024, LIME, 3);
        } else {
            self.plinth([x, y + 0.06, 1.07], [w * 0.77, 0.36, 0.88], CARBON, 0);
            self.panel([x, y - 0.126, 1.552], [w * 0.54, 0.49], accent, 3);
            for dir in [-1., 1.] {
                self.panel(
                    [x + dir * w * 0.302, y - 0.127, 1.55],
                    [0.067, 0.506],
                    IRON,
                    0,
                );
                for i in 0..7 {
                    self.panel(
                        [x + dir * w * 0.302, y - 0.129, 1.35 + 0.067 * i as f32],
                        [0.044, 0.035],
                        if i < 5 { accent } else { DARK },
                        1,
                    );
                }
            }
            self.stencil([x, y - 0.128, 1.872], "06 / NET", 0.011, WHITE, false);
            for i in 0..9 {
                let dx = (i as f32 - 4.) * 0.09;
                self.cylinder(
                    [x + dx, front + 0.185, 1.09],
                    2,
                    0.035,
                    0.04,
                    if i % 3 == 0 { accent } else { DARK },
                    u8::from(i % 3 == 0),
                );
            }
        }
    }

    fn skiff(&mut self) {
        // Long axis runs across the gallery so we see the complete silhouette.
        let y = 16.4;
        let z = 2.16;
        let mut ring = |a, b, r1, r2, c| self.sleeve([a, y, z], [b, y, z], [r1, r2], 16, c, 0);
        for (a, b, r1, r2, c) in [
            (-6.6, -5.8, 1.28, 1.88, CARBON),
            (-5.8, -5.46, 1.94, 1.94, BRASS),
            (-5.46, -4.63, 1.89, 1.89, IRON),
            (-4.63, -4.43, 1.98, 1.98, HULL),
            (-4.43, -2.7, 1.92, 2.05, BRASS),
            (-2.7, -2.42, 2.12, 2.12, CARBON),
            (-2.42, 2.6, 2.07, 2.07, HULL),
            (2.6, 2.86, 2.12, 2.12, BRASS),
            (2.86, 4.1, 2.06, 1.94, IRON),
            (4.1, 5.4, 1.94, 1.91, BRASS),
            (5.4, 6.84, 1.91, 1.2, HULL),
            (6.84, 7.42, 1.2, 0.23, IRON),
        ] {
            ring(a, b, r1, r2, c);
        }
        for i in -3..=3 {
            let x = i as f32 * 0.586;
            self.cylinder([x, 14.61, 3.29], 1, 0.21, 0.16, CARBON, 0);
            self.cylinder(
                [x, 14.51, 3.29],
                1,
                0.155,
                0.055,
                if i == -2 { GOLD } else { SKY },
                1,
            );
        }
        self.plinth([4.27, y, 3.48], [4.1, 3.04, 1.01], CARBON, 0);
        self.plinth([4.1, y, 4.42], [3.6, 2.98, 0.23], HULL, 0);
        for i in 0..4 {
            let x = 2.91 + i as f32 * 0.79;
            self.face(
                [
                    [x - 0.37, 14.855, 3.84],
                    [x + 0.37, 14.855, 3.84],
                    [x + 0.28, 14.855, 4.349],
                    [x - 0.26, 14.855, 4.349],
                ],
                [85, 186, 201],
                1,
            );
        }
        self.stencil([4.67, 14.32, 2.17], "ПТ-6", 0.067, LAMP, false);
        for (j, h) in [0.93, 3.15].into_iter().enumerate() {
            let v = y - 0.85 - j as f32 * 0.14;
            self.sleeve([-8.43, v, h], [-7.04, v, h], [1.05, 0.69], 14, CARBON, 0);
            self.cylinder([-8.4, v, h], 0, 1.07, 0.105, SKY, 1);
            self.cylinder([-6.66, v, h], 0, 0.83, 0.84, BRASS, 0);
            for i in 0..6 {
                self.cylinder(
                    [-7.98 + i as f32 * 0.234, v, h],
                    0,
                    0.996 - i as f32 * 0.037,
                    0.073,
                    IRON,
                    0,
                );
            }
        }
        self.plinth([-2.88, y, 3.59], [3.15, 1.95, 1.22], CARBON, 0);
        for i in 0..8 {
            let x = -4.02 + i as f32 * 0.31;
            self.pipe([x, 15.38, 4.02], [x, 15.38, 4.64], 0.064, HULL, 0);
        }
        self.pipe([-2., y, 4.63], [-2., y, 6.29], 0.047, HULL, 0);
        self.pipe([-2., y, 5.62], [-3.04, y, 5.62], 0.04, HULL, 0);
        self.oval([-2., y, 6.29], [0.1; 3], HOT, 1);
        // Retractable collar and the pressure door.
        for i in 0..10 {
            self.cylinder(
                [0., 12.45 + i as f32 * 0.22, 1.48],
                1,
                1.917,
                0.21,
                if i % 2 == 0 { DARK } else { IRON },
                0,
            );
        }
        self.cylinder([0., 12.19, 1.48], 1, 2., 0.34, CARBON, 0);
        self.arch([0., 11.96, 1.48], 1.82, 0.076, GOLD, 1, [-0.91, PI + 0.91]);
        self.arch([0., 11.98, 1.48], 1.59, 0.12, HULL, 0, [-1.12, PI + 1.12]);
        self.stencil([0., 11.98, 2.14], "ПТ-6", 0.05, LAMP, false);
        self.stencil([0., 11.98, 1.76], "ПОЛСТАВКИ", 0.027, GOLD, false);
        for side in [-1., 1.] {
            self.pipe(
                [0.4 * side, 11.97, 0.61],
                [0.4 * side, 11.97, 1.38],
                0.034,
                BRASS,
                0,
            );
        }
    }

    fn rail(&mut self, a: [f32; 2], b: [f32; 2]) {
        let [x, y] = a;
        let [u, v] = b;
        let count = ((u - x).hypot(v - y) / 1.5).ceil() as usize;
        for i in 0..=count {
            let t = i as f32 / count as f32;
            let (x, y) = (x + t * (u - x), y + t * (v - y));
            self.pipe([x, y, 0.], [x, y, 1.09], 0.047, IRON, 0);
            self.pipe([x, y, 1.08], [x, y, 1.15], 0.055, GOLD, 1);
        }
        for (h, r, c) in [
            (0.14, 0.14, IRON),
            (0.55, 0.028, CARBON),
            (1.05, 0.04, BRASS),
        ] {
            self.pipe([x, y, h], [u, v, h], r, c, 0);
        }
    }
    fn port_hall(&mut self) {
        let rim = [
            [-4.9, -3.85],
            [4.9, -3.85],
            [6.99, -1.76],
            [6.99, 6.06],
            [4.9, 8.15],
            [-4.9, 8.15],
            [-6.99, 6.06],
            [-6.99, -1.76],
        ];
        for i in 0..8 {
            let a = rim[i];
            let b = rim[(i + 1) % 8];
            let center = [0., 2., 0.];
            self.face(
                [center, [a[0], a[1], 0.], [b[0], b[1], 0.], center],
                IRON,
                5,
            );
            if i != 4 {
                self.rail(a, b);
            }
        }
        for s in [-1., 1.] {
            self.rail([1.985 * s, 8.15], [4.9 * s, 8.15]);
            self.rail([1.985 * s, 8.15], [1.985 * s, 12.24]);
            for i in -2..=11 {
                let y = i as f32;
                self.pipe(
                    [s * 0.866, y, 0.007],
                    [s * 0.866, y + 0.862, 0.007],
                    0.022,
                    if i % 3 == 0 { WHITE } else { GOLD },
                    1,
                );
            }
            for i in 0..4 {
                let y = 1.27 + 2.64 * i as f32;
                self.face(
                    [
                        [0., y, 0.016],
                        [s * 0.33, y - 0.2, 0.016],
                        [s * 0.33, y - 0.29, 0.016],
                        [0., y - 0.09, 0.016],
                    ],
                    GOLD,
                    1,
                );
            }
            // Moored freighters, tether lights, antennae and trusses beyond the rail.
            for j in 0..3 {
                let x = s * (10. + j as f32 * 4.8);
                let y = 10. + j as f32 * 1.7;
                for dx in [0., 0.64] {
                    self.pipe([x + dx, y, -6.], [x + dx, y, 8.3], 0.064, IRON, 0);
                }
                for i in 0..13 {
                    let z = i as f32 * 1.1 - 6.;
                    let a = (i % 2) as f32 * 0.64;
                    self.pipe([x + a, y, z], [x + 0.64 - a, y, z + 1.1], 0.039, HULL, 0);
                }
                self.cylinder([x + 0.31, y, 8.36], 2, 0.13, 0.28, HOT, 1);
                self.cylinder([x, y, -1.4], 2, 1.97, 3.16, IRON, 0);
                self.cylinder([x, y, -0.4], 2, 2., 0.12, SKY, 1);
            }
            for i in 0..2 {
                let x = s * (13.48 + i as f32 * 5.72);
                self.cylinder([x, -0.36, 1.46], 1, 2.61, 12.5, IRON, 0);
                for j in 0..12 {
                    self.cylinder(
                        [x, j as f32 - 6., 1.46],
                        1,
                        2.81,
                        0.154,
                        if j % 4 == 0 { LAMP } else { CARBON },
                        u8::from(j % 4 == 0),
                    );
                }
            }
            for x in [4.3, 5.91] {
                self.pipe([s * x, 0., 6.5], [s * x, 6., 6.5], 0.053, CARBON, 0);
            }
        }
        self.face(
            [
                [-2., 8.14, 0.],
                [2., 8.14, 0.],
                [2., 12.4, 0.],
                [-2., 12.4, 0.],
            ],
            HULL,
            5,
        );
        for y in [-2.12, 2.98, 6.16] {
            for s in [-1., 1.] {
                let x = 6.98 * s;
                self.pipe([x, y, 0.], [x, y, 2.12], 0.174, IRON, 0);
                self.pipe([x, y, 0.28], [x, y, 1.46], 0.185, BRASS, 0);
                self.pipe([x, y - 0.19, 1.51], [x, y - 0.19, 2.13], 0.041, LAMP, 1);
            }
            for (dy, r, c) in [
                (-0.21, 0.092, HULL),
                (0., 0.19, CARBON),
                (0.21, 0.092, IRON),
            ] {
                self.arch([0., y + dy, 2.13], 6.98, r, c, 0, [0., PI]);
            }
            self.arch(
                [0., y - 0.21, 2.13],
                6.82,
                0.037,
                if y > 5. { SKY } else { LAMP },
                1,
                [0., PI],
            );
        }
        self.plinth([0., -4.81, -0.16], [9.8, 2., 5.22], IRON, 0);
        self.arch([0., -3.72, 1.18], 2.05, 0.18, CARBON, 0, [-0.62, PI + 0.62]);
        self.arch([0., -3.61, 1.18], 1.81, 0.023, HOT, 1, [-0.68, PI + 0.68]);
        self.stencil([0., -3.779, 1.85], "ДОК 06", 0.041, LAMP, true);
        self.stencil([0., -3.779, 1.28], "ПРОДЛЕНИЕ", 0.026, HOT, true);
    }
    pub fn dock() -> Self {
        let mut h = Self {
            faces: Vec::with_capacity(12500),
        };
        for f in dock_fittings() {
            if let Some(port) = f.port.filter(|p| *p != Port::Board) {
                let start = h.faces.len();
                h.booth(port, f.center.x, f.center.y, f.size.x, f.size.y);
                // Turn counters inwards. Text and the attendant rotate with the desk.
                let angle = match port {
                    Port::Link | Port::Logs => 1.37,
                    Port::Scan | Port::Gear => 0.43,
                    _ => 0.31,
                } * (-f.center.x.signum());
                let (s, c) = angle.sin_cos();
                for face in &mut h.faces[start..] {
                    for p in &mut face.corners {
                        let x = p[0] - f.center.x;
                        let y = p[1] - f.center.y;
                        p[0] = f.center.x + x * c - y * s;
                        p[1] = f.center.y + x * s + y * c;
                    }
                }
            }
        }
        h.port_hall();
        h.skiff();
        // Distant sky, drawn last to reject occluded pixels early.
        h.block([0., 4., 0.], [45., 38., 38.], [9, 16, 29], 4);
        h
    }
}
