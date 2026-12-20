// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed mesh shared by both renderers. The seam material carries a contact ID.
use super::*;
use company_game::belt::{offset, CONTACTS, DOCK};
use std::f32::consts::{PI, TAU};

fn noise(n: u32) -> f32 {
    let a = n.wrapping_mul(0x9e37_79b1);
    let b = (a ^ (a >> 15)).wrapping_mul(0x85eb_ca6b);
    (b >> 8) as f32 / 16_777_216.
}
fn direction(u: f32, v: f32) -> Point {
    let (a, b) = u.sin_cos();
    let (s, c) = v.sin_cos();
    [a * c, b * c, s]
}

impl Hull {
    fn boulder(&mut self, p: Point, r: f32, seed: u32, ore: Option<usize>) {
        let (cols, rows) = if ore.is_some() { (21, 12) } else { (7, 4) };
        let vertex = |i: u32, j: u32| {
            let i = if j == 0 || j == rows { 0 } else { i % cols };
            let k = seed + j * cols + i;
            let a = TAU * (i as f32 + 0.45 * (j % 2) as f32) / cols as f32;
            let b = PI * (j as f32 / rows as f32 - 0.5);
            let radius = r * (0.73 + 0.25 * noise(k) + 0.07 * (3. * a + b * 4.).sin());
            offset(p, direction(a, b), radius)
        };
        let base = match ore {
            Some(1) => [131, 170, 198],
            Some(2) => [105, 92, 136],
            Some(_) => [134, 102, 85],
            None => [91, 85, 96],
        };
        for i in 0..cols {
            for j in 0..rows {
                let tint = noise(seed + i * 31 + j);
                let c = base.map(|v| (v as f32 * (0.65 + tint * 0.48)) as u8);
                let [a, b, d, e] = [
                    vertex(i, j),
                    vertex(i + 1, j),
                    vertex(i + 1, j + 1),
                    vertex(i, j + 1),
                ];
                self.face([a, b, d, d], c, 8);
                self.face([a, d, e, e], c, 8);
            }
        }
        if let Some(id) = ore {
            let color = CONTACTS[id].tint;
            // Broken bands of crystals. Each column is rooted below the regolith.
            for i in 0..42 {
                let u = i as f32 * TAU / 42.;
                let v = 0.34 * (u * 3. + seed as f32).sin() + 0.24 * noise(seed + i) - 0.12;
                for j in 0..3 {
                    let n = noise(seed + 4 * i + j);
                    let dir = direction(u + 0.065 * j as f32, v + 0.22 * (n - 0.5));
                    let middle = offset(p, dir, r * (0.88 + n * 0.13));
                    self.sleeve(
                        offset(p, dir, 0.59 * r),
                        middle,
                        [r * 0.08, r * 0.036],
                        5,
                        color,
                        20 + id as u8,
                    );
                    self.sleeve(
                        middle,
                        offset(middle, dir, 0.09 * r),
                        [r * 0.036, 0.],
                        5,
                        color,
                        20 + id as u8,
                    );
                }
            }
        }
    }

    fn customs(&mut self) {
        let [x, y, z] = CONTACTS[DOCK].position;
        self.cylinder([x, y, z], 1, 1.27, 1.06, IRON, 9);
        for side in [-1., 1.] {
            self.arch([x, y + side * 0.53, z], 1.21, 0.17, WHITE, 9, [0., TAU]);
            self.arch([x, y + side * 0.71, z], 1., 0.037, LIME, 1, [0., TAU]);
            self.stencil([x, y + side * 0.55, z], "ДОК 06", 0.031, LAMP, side > 0.);
            for i in 0..12 {
                let a = i as f32 * TAU / 12.;
                let (s, c) = a.sin_cos();
                self.pipe(
                    [s * 1.32, y, c * 1.32],
                    [s * 1.68, y, c * 1.68],
                    0.081,
                    IRON,
                    9,
                );
                self.cylinder(
                    [s * 1.61, y, c * 1.61],
                    1,
                    0.16,
                    1.24,
                    if i % 3 == 0 { BRASS } else { WHITE },
                    9,
                );
                self.cylinder(
                    [s * 1.61, y + side * 0.63, c * 1.61],
                    1,
                    0.074,
                    0.024,
                    LIME,
                    1,
                );
            }
        }
    }
    fn wreck(&mut self) {
        let origin = CONTACTS[3].position;
        let first = self.faces.len();
        for i in 0..6 {
            let x = i as f32 * 0.4 - 1.;
            self.cylinder([x, 0., 0.], 0, 0.39, 0.39, IRON, 9);
            self.cylinder([x + 0.14, 0., 0.], 0, 0.43, 0.07, BRASS, 9);
            if i < 3 {
                self.block([x, 0., 0.4], [0.37, 0.63, 0.26], WHITE, 9);
            }
            for side in [-1., 1.] {
                self.pipe(
                    [x, side * 0.41, 0.],
                    [x - 0.16, side * 0.52, -0.62],
                    0.035,
                    DARK,
                    9,
                );
                if i % 2 == 0 {
                    self.block([x, side * 0.36, -0.4], [0.32, 0.52, 0.41], GOLD, 23);
                }
                if i > 3 {
                    self.pipe([x, 0., 0.], [x + 0.23, side * 0.7, 0.7], 0.036, BRASS, 9);
                }
            }
        }
        self.stencil([0.41, -0.412, 0.], "МЕЛОЧЬ", 0.017, LAMP, false);
        for z in [-0.28, 0.28] {
            self.sleeve([-1., 0., z], [-1.38, 0., z], [0.16, 0.26], 12, IRON, 9);
            self.cylinder([-1.34, 0., z], 0, 0.18, 0.03, ALERT, 1);
        }
        for q in &mut self.faces[first..] {
            for pt in &mut q.corners {
                let [x, y, z] = *pt;
                *pt = offset(origin, [0.93 * x - 0.37 * z, y, 0.37 * x + 0.93 * z], 1.);
            }
        }
    }
    pub fn belt() -> Self {
        let mut h = Self {
            faces: Vec::with_capacity(13000),
        };
        for (i, c) in CONTACTS[..3].iter().enumerate() {
            h.boulder(c.position, c.radius, 91 + i as u32 * 53, Some(i));
        }
        h.customs();
        h.wreck();
        // The small distant fragments stay beyond the playable navigation volume.
        for i in 0..138 {
            let a = i as f32 * 2.39996;
            let v = 0.19 * (a * 2.).cos() + 0.45 * (noise(150 + i) - 0.5);
            let p = direction(a, v).map(|x| x * (12.8 + noise(i + 700) * 1.4));
            h.boulder(p, 0.04 + noise(i + 130).powi(3) * 0.73, i * 79, None)
        }
        h.block([0.; 3], [31.; 3], [8, 14, 26], 4);
        h
    }
}
