// SPDX-License-Identifier: GPL-3.0-or-later
//! Structural plan, striped pressure hatches, radiators, rock and the PT-6 aft lock.
use super::*;
use company_game::eva::{plan, Kind, Part, TUG};
use std::f32::consts::TAU;
use wolf_engine::noon::Site;
const BONE: Paint = [182, 188, 187];
const SHALE: Paint = [76, 72, 82];
const BLACK: Paint = [19, 24, 34];

impl Hull {
    fn collar(&mut self, [x, y, z]: Point, num: usize, ink: Paint, reverse: bool) {
        let d = if reverse { 1. } else { -1. };
        let at = |h: f32| [x, y + d * h, z];
        let rim = |r: f32, i: i32, h: f32| {
            let a = i as f32 * TAU / 24.;
            [x + r * a.sin(), y + d * h, z + r * a.cos()]
        };
        self.cylinder(at(0.022), 1, 1.57, 0.08, BLACK, 0);
        self.sleeve(at(0.05), at(0.28), [1.53, 1.34], 24, BONE, 0);
        self.sleeve(at(0.28), at(0.281), [1.34, 1.06], 24, DARK, 0);
        self.sleeve(at(0.28), at(0.08), [1.06, 0.91], 24, IRON, 0);
        self.cylinder(at(0.07), 1, 0.935, 0.042, BLACK, 0);
        for i in 0..24 {
            let c = if (i / 3) % 2 == 0 { ink } else { BLACK };
            self.face(
                [
                    rim(1.275, i, 0.288),
                    rim(1.275, i + 1, 0.288),
                    rim(1.145, i + 1, 0.288),
                    rim(1.145, i, 0.288),
                ],
                c,
                0,
            );
            if i % 3 == 0 {
                self.cylinder(rim(1.323, i, 0.3), 1, 0.047, 0.07, IRON, 0);
                self.pipe(rim(0.89, i, 0.103), rim(0.44, i + 1, 0.103), 0.024, IRON, 0);
            }
            if i % 6 != 0 {
                let m = if reverse { 1 } else { 40 + num as u8 };
                self.face(
                    [
                        rim(1.088, i, 0.29),
                        rim(1.088, i + 1, 0.29),
                        rim(1.035, i + 1, 0.29),
                        rim(1.035, i, 0.29),
                    ],
                    LIME,
                    m,
                );
            }
        }
        for s in [-1., 1.] {
            let sx = x + s * 1.68;
            self.block([sx, y + d * 0.105, z], [0.18, 0.2, 1.12], BLACK, 0);
            for t in [-0.45, 0.45] {
                self.pipe(
                    [sx, y + d * 0.12, z + t],
                    [sx, y + d * 0.41, z + t],
                    0.049,
                    GOLD,
                    0,
                );
            }
            self.pipe(
                [sx, y + d * 0.41, z - 0.45],
                [sx, y + d * 0.41, z + 0.45],
                0.045,
                GOLD,
                0,
            );
            self.block(
                [x + s * 0.84, y + d * 0.2, z + 1.55],
                [0.48, 0.18, 0.14],
                LAMP,
                1,
            );
            self.block(
                [x + s * 0.84, y + d * 0.14, z - 1.55],
                [0.38, 0.11, 0.055],
                LIME,
                if reverse { 1 } else { 40 + num as u8 },
            );
        }
        self.cylinder(at(0.129), 1, 0.48, 0.061, IRON, 0);
        self.cylinder(at(0.17), 1, 0.397, 0.05, BLACK, 0);
        let label = if reverse {
            "ПТ"
        } else {
            ["01", "02", "03"][num]
        };
        self.stencil([x, y + d * 0.201, z], label, 0.037, LAMP, reverse);
    }

    fn rock_shell(&mut self, p: Part, accent: Paint) {
        let [x, y, z] = p.center;
        let point = |a: i32, b: i32| {
            let (s, c) = (TAU * a as f32 / 24.).sin_cos();
            let v = b as f32 / 8.;
            let t = 1. - (v - 0.48).abs() * 0.55;
            let r = if b == 0 || b == 8 {
                0.
            } else {
                p.half[0] * (t + 0.095 * (s * 12. + v * 23.).sin())
            };
            [x + r * c, y + (v * 2. - 1.) * p.half[1], z + r * s]
        };
        for j in 0..8 {
            for i in 0..24 {
                let pl = point(i, j);
                let c = SHALE.map(|v| v + (i * 7 + j * 13) as u8 % 33);
                self.face(
                    [pl, point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)],
                    c,
                    8,
                );
                if j > 0 && j < 7 && (i + 2 * j) % 7 == 0 {
                    let dir = [pl[0] - x, pl[1] - y, pl[2] - z];
                    self.sleeve(
                        std::array::from_fn(|k| pl[k] - dir[k] * 0.27),
                        std::array::from_fn(|k| pl[k] + dir[k] * 0.11),
                        [0.38, 0.015],
                        5,
                        accent,
                        1,
                    );
                }
            }
        }
    }
    fn pressure_module(&mut self, p: Part, ink: Paint, site: Site) {
        let axis = p.axis.unwrap();
        let r = p.half[(axis + 1) % 3];
        let len = p.half[axis];
        let at = |t: f32| {
            let mut v = p.center;
            v[axis] += len * t;
            v
        };
        let paint = match p.kind {
            Kind::Berth(1) | Kind::Tug => BONE,
            Kind::Tank => ink,
            Kind::Spine | Kind::Engine => IRON,
            _ => [103, 118, 137],
        };
        self.cylinder(p.center, axis, r * 0.95, len * 2., paint, 0);
        if p.kind == Kind::Mast {
            return;
        }
        for t in [-0.92, -0.71, -0.16, 0.33, 0.88] {
            let w = 0.115 * r;
            self.sleeve(at(t), at(t + w / len), [r, r], 16, BLACK, 0);
            self.sleeve(
                at(t),
                at(t + 0.044 * r / len),
                [r * 1.012, r * 1.012],
                16,
                if t < -0.65 { ink } else { IRON },
                0,
            );
            for end in [t, t + w / len] {
                self.sleeve(at(end), at(end), [r * 0.947, r], 16, IRON, 0);
            }
        }
        if let Kind::Berth(n) = p.kind {
            let [x, y, z] = at(-1.);
            self.collar([x, y, z], n, ink, false);
            for s in [-1., 1.] {
                let xc = x + s * r * 0.84;
                self.block([xc, y - 0.04, z], [0.23, 0.12, 1.44], DARK, 0);
                for k in -2..=2 {
                    self.panel(
                        [xc, y - 0.11, z + k as f32 * 0.26],
                        [0.128, 0.145],
                        if k == 0 { LAMP } else { ink },
                        1,
                    );
                }
                self.pipe(
                    [xc, y + 0.14, z + r * 0.495],
                    [xc, y + 2. * len - 0.14, z + r * 0.495],
                    0.085,
                    BRASS,
                    0,
                );
            }
            if n == 1 {
                self.panel([x, y - 0.022, z + 2.02], [3.65, 0.56], BLACK, 0);
                self.stencil(
                    [x, y - 0.039, z + 2.02],
                    plan(site).title,
                    0.032,
                    LAMP,
                    false,
                );
                for k in -4..=4 {
                    self.panel(
                        [x + k as f32 * 0.32, y - 0.03, z - 2.04],
                        [0.25, 0.15],
                        ink,
                        1,
                    );
                }
            } else {
                for j in 0..6 {
                    let v = y + 0.55 + j as f32 * (2. * len - 1.) / 6.;
                    self.block([x, v, z + r * 0.946], [0.82, 0.55, 0.08], DARK, 0);
                    self.block(
                        [x, v, z + r * 0.965],
                        [0.7, 0.36, 0.046],
                        if j % 3 == 0 { ink } else { LAMP },
                        1,
                    );
                }
            }
        } else if p.kind == Kind::Tug {
            self.collar(TUG, 0, GOLD, true);
            self.panel([0., -4.94, 1.965], [2.98, 0.44], DARK, 0);
            self.stencil([0., -4.92, 1.965], "ПТ-6", 0.049, GOLD, true);
        } else if p.kind == Kind::Engine {
            let [x, y, z] = at(1.);
            for (i, rad) in [0.84, 0.71, 0.52].into_iter().enumerate() {
                self.cylinder(
                    [x, y + 0.02 + i as f32 * 0.04, z],
                    1,
                    rad,
                    0.05,
                    [BLACK, ink, DARK][i],
                    if i == 1 { 1 } else { 0 },
                );
            }
        }
    }
    pub fn exterior(site: Site) -> Self {
        let plan = plan(site);
        let mut h = Self {
            faces: Vec::with_capacity(5200),
        };
        let ink = plan.tint;
        for &part in &plan.parts {
            let [x, y, z] = part.center;
            let [w, d, l] = part.half;
            match part.kind {
                Kind::Rock => h.rock_shell(part, ink),
                Kind::Container | Kind::Array | Kind::Fin => {
                    let c = match part.kind {
                        Kind::Array => [33, 60, 129],
                        Kind::Container if z > 0. => BRASS,
                        Kind::Container if z < 0. => [123, 57, 43],
                        _ => IRON,
                    };
                    h.block(part.center, part.half.map(|a| 2. * a), c, 0);
                    let front = y - d - 0.02;
                    if part.kind == Kind::Array {
                        for j in 0..=16 {
                            h.panel(
                                [x + w * (j as f32 / 8. - 1.), front, z],
                                [if j % 4 == 0 { 0.092 } else { 0.022 }, l * 2.],
                                BONE,
                                0,
                            );
                        }
                        for j in 0..=8 {
                            h.panel(
                                [x, front - 0.016, z + l * (j as f32 / 4. - 1.)],
                                [w * 2., 0.034],
                                IRON,
                                0,
                            );
                        }
                    } else {
                        for s in [-1., 1.] {
                            h.panel([x, front, z + s * l * 0.8], [w * 1.92, 0.063], ink, 1);
                        }
                        if part.kind == Kind::Container {
                            for j in -3..=3 {
                                h.panel([x + j as f32 * 0.23, front, z], [0.074, 1.53], BLACK, 0);
                            }
                        }
                    }
                }
                _ => h.pressure_module(part, ink, site),
            }
        }
        if site == Site::Relay {
            for i in 0..24 {
                let at = |a: i32, r: f32, y: f32| {
                    let t = a as f32 * TAU / 24.;
                    [r * t.cos(), y, 7.4 + r * t.sin()]
                };
                h.face(
                    [
                        at(i, 0.32, 24.),
                        at(i, 3.48, 22.6),
                        at(i + 1, 3.48, 22.6),
                        at(i + 1, 0.32, 24.),
                    ],
                    if i % 2 == 0 { BONE } else { IRON },
                    0,
                );
                h.pipe(at(i, 3.48, 22.6), at(i + 1, 3.48, 22.6), 0.078, ink, 1);
                if i % 6 == 0 {
                    h.pipe(at(i, 3.48, 22.6), [0., 20.4, 7.4], 0.049, BLACK, 0);
                }
            }
        }
        // Skybox is last to take advantage of early depth rejection on mobile.
        h.block([0., 12., 0.], [72., 72., 72.], [8, 14, 26], 4);
        h
    }
}
