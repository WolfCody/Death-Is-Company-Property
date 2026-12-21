// SPDX-License-Identifier: GPL-3.0-or-later
//! Two excavations. All solid rock uses the navigation footprint. Edge
//! dressing stays under the collision radius or above the player.
use super::*;

pub(super) const VEIN: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 7],
    [16, 1, 17, 7],
    [11, 7, 12, 9],
    [15, 7, 16, 9],
    [5, 1, 7, 5],
    [3, 7, 8, 8],
    [1, 11, 5, 13],
    [7, 10, 9, 16],
    [10, 11, 16, 13],
    [18, 8, 23, 10],
    [21, 3, 24, 5],
    [18, 12, 20, 17],
    [22, 13, 26, 15],
    [3, 15, 6, 18],
    [1, 20, 9, 21],
    [9, 18, 11, 21],
    [11, 16, 15, 18],
    [14, 20, 16, 24],
    [18, 19, 23, 21],
    [22, 16, 24, 17],
    [6, 23, 10, 24],
];
pub(super) const PIT: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [7, 1, 9, 6],
    [18, 1, 20, 6],
    [11, 6, 16, 8],
    [3, 5, 5, 11],
    [6, 9, 11, 11],
    [16, 9, 22, 11],
    [22, 4, 24, 8],
    [1, 14, 7, 16],
    [20, 13, 26, 15],
    [9, 13, 11, 18],
    [12, 10, 15, 15],
    [16, 13, 18, 19],
    [11, 17, 14, 19],
    [5, 18, 7, 23],
    [1, 19, 3, 21],
    [20, 17, 22, 21],
    [23, 20, 26, 22],
    [9, 21, 12, 23],
    [14, 22, 18, 23],
];
const fn points<const N: usize>(p: [[u8; 2]; N]) -> [Vec2; N] {
    let mut a = [Vec2::ZERO; N];
    let mut i = 0;
    while i < N {
        a[i] = Vec2::new(p[i][0] as f32 + 0.5, p[i][1] as f32 + 0.5);
        i += 1;
    }
    a
}
pub(super) const BLUE_LOOT: [Vec2; 5] = points([[8, 3], [5, 10], [20, 6], [12, 19], [22, 23]]);
pub(super) const HOT_LOOT: [Vec2; 5] = points([[3, 17], [2, 7], [24, 12], [23, 18], [13, 16]]);
pub(super) const BLUE_POSTS: [Vec2; 6] =
    points([[9, 9], [6, 13], [19, 6], [15, 15], [6, 19], [21, 22]]);
pub(super) const HOT_POSTS: [Vec2; 8] = points([
    [6, 7],
    [19, 8],
    [8, 14],
    [4, 12],
    [23, 16],
    [15, 17],
    [12, 20],
    [19, 23],
]);

fn tint(mut c: C, k: f32) -> C {
    for v in &mut c[..3] {
        *v *= k;
    }
    c
}
// Hexagonal shards, two rings with sloping facets and an asymmetric tip.
pub(super) fn seam(f: &mut Vec<Face>, p: Vec2, lamp: C, scale: f32) {
    for j in 0..7 {
        let angle = 2.4 * j as f32;
        let (s, c) = angle.sin_cos();
        let h = scale * (1.17 - j as f32 * 0.103);
        let radius = 0.13 * h;
        let point = |k: usize, r: f32, z: f32| {
            let (a, b) = (k as f32 * std::f32::consts::FRAC_PI_3 + angle).sin_cos();
            let d = (if j == 0 { 0. } else { 0.21 * scale }) + 0.19 * h * z;
            [
                p.x + c * d + a * r * radius,
                p.y + s * d + b * r * radius,
                z * h,
            ]
        };
        for i in 0..6 {
            let a = point(i, 1., 0.);
            let b = point(i + 1, 1., 0.);
            let u = point(i, 0.82, 0.76);
            let v = point(i + 1, 0.82, 0.76);
            let k = [0.31, 0.65, 0.42, 0.85, 0.51, 0.24][i];
            f.push(Face {
                corners: [a, b, v, u],
                color: tint(lamp, k),
            });
            let tip = point(0, 0., 1.);
            f.push(Face {
                corners: [u, v, tip, tip],
                color: tint(lamp, 0.58 + 0.56 * k),
            });
        }
    }
}
pub(super) fn dress(f: &mut Vec<Face>, site: Site, lamp: C, trim: C) {
    let hot = site == Site::Pit;
    // Faceted split strata anchored to exposed cell edges, no repeating tiles.
    for y in 1..25 {
        for x in 1..26 {
            let g = site.grid();
            if g[y * WIDTH + x] {
                continue;
            }
            for (dx, dy) in [(0isize, -1isize), (1, 0), (0, 1), (-1, 0)] {
                if !g[y.wrapping_add_signed(dy) * WIDTH + x.wrapping_add_signed(dx)] {
                    continue;
                }
                let (u, v) = (dx as f32, dy as f32);
                let seed = x * 47 + y * 31 + (dx + dy + 2) as usize * 17;
                let at = |d: f32, r: f32, h: f32| {
                    [
                        x as f32 + 0.5 + u * (0.5 - r) - v * d,
                        y as f32 + 0.5 + v * (0.5 - r) + u * d,
                        h,
                    ]
                };
                let offset = (seed % 9) as f32 * 0.035;
                let mid = at(offset - 0.14, 0.08 + offset * 0.3, 0.81 + offset * 5.);
                let rim = [
                    at(-0.5, 0.02, 0.),
                    at(0.5, 0.02, 0.),
                    at(0.5, 0.02, 3.45),
                    at(-0.5, 0.02, 3.45),
                ];
                for i in 0..4 {
                    let rock = if hot {
                        [0.41, 0.255, 0.21, 0.61]
                    } else {
                        [0.25, 0.335, 0.395, 0.61]
                    };
                    f.push(Face {
                        corners: [rim[i], rim[(i + 1) % 4], mid, mid],
                        color: tint(rock, 0.72 + ((seed + i * 7) % 16) as f32 * 0.032),
                    });
                }
                if seed.is_multiple_of(17) {
                    let [a, b, _] = at(0., 0.06, 0.);
                    seam(f, Vec2::new(a, b), lamp, 0.65);
                }
            }
        }
    }
    // Sleepers and rail heads. The return line in the furnace crosses the entry.
    for lane in if hot {
        &[3.5, 12.0, 20.0][..]
    } else {
        &[13.5, 5.5, 21.5][..]
    } {
        let xyz = |s: f32, t: f32, z: f32| {
            if hot {
                [s, lane + t, z]
            } else {
                [lane + t, s, z]
            }
        };
        for j in 0..37 {
            let d = 1.02 + j as f32 * 0.64;
            f.push(Face {
                corners: [
                    xyz(d, -0.81, 0.012),
                    xyz(d + 0.18, -0.81, 0.012),
                    xyz(d + 0.18, 0.81, 0.012),
                    xyz(d, 0.81, 0.012),
                ],
                color: [0.24, 0.185, 0.15, 0.635],
            });
        }
        for t in [-0.53, 0.53] {
            box_faces(
                f,
                xyz(1., t - 0.045, 0.015),
                xyz(25., t + 0.045, 0.058),
                [0.44, 0.45, 0.46, 0.635],
            );
        }
    }
    // Cantilevered hoist arches and suspended signal strips.
    for (x, y, w) in if hot {
        [
            (13.5, 4.9, 4.48),
            (6., 6.7, 0.98),
            (21., 6.7, 0.98),
            (13.5, 20., 6.48),
        ]
    } else {
        [
            (13.5, 3.7, 2.48),
            (13.5, 6.6, 2.48),
            (13.5, 8.4, 1.48),
            (13.5, 14.4, 4.48),
        ]
    } {
        box_faces(f, [x - w, y, 2.97], [x + w, y + 0.28, 3.34], GREY);
        box_faces(
            f,
            [x - w + 0.12, y - 0.01, 3.05],
            [x + w - 0.12, y + 0.29, 3.12],
            trim,
        );
        for side in [-1., 1.] {
            let end = x + side * w;
            let q = |d: f32, z: f32| [end - side * d, y - 0.03, z];
            for k in 0..2 {
                let d = 0.15 * k as f32;
                f.push(Face {
                    corners: [
                        q(0., 2.21 + d),
                        q(0.72, 2.93 + d),
                        q(0.72, 3.06 + d),
                        q(0., 2.34 + d),
                    ],
                    color: if k == 0 { trim } else { DARK },
                });
            }
            box_faces(f, [end - 0.08, y, 0.], [end + 0.08, y + 0.24, 3.25], GREY);
            for i in 0..5 {
                let z = 0.42 + i as f32 * 0.16;
                box_faces(
                    f,
                    [end - 0.085, y - 0.015, z],
                    [end + 0.085, y + 0.25, z + 0.07],
                    trim,
                );
            }
        }
        box_faces(
            f,
            [x - 0.58, y + 0.02, 2.90],
            [x + 0.58, y + 0.26, 2.97],
            lamp,
        );
    }
    // Sagging segmented power cables. Steel clips sit at the supports.
    let cable = [0.082, 0.077, 0.068, 0.635];
    for x in [4.5, 12.58, 14.42, 22.5] {
        for bay in 0..6 {
            let y = 1. + 4. * bay as f32;
            for j in 0..8 {
                let q = |i: usize, side: f32, dz: f32| {
                    let t = i as f32 * 0.125;
                    [x + side, y + t * 4., 3.13 + dz - t * (1. - t) * 1.64]
                };
                for (a, b, h) in [
                    (-0.035, 0.035, 0.),
                    (0.035, 0.035, 0.074),
                    (-0.035, -0.035, 0.074),
                ] {
                    f.push(Face {
                        corners: [q(j, a, 0.), q(j + 1, a, 0.), q(j + 1, b, h), q(j, b, h)],
                        color: cable,
                    });
                }
            }
            box_faces(f, [x - 0.08, y, 2.96], [x + 0.08, y + 0.16, 3.45], trim);
            box_faces(f, [x - 0.08, y, 2.88], [x + 0.08, y + 0.16, 2.96], lamp);
        }
    }
    // Banded drum on the central crusher, sunk into its collision wall.
    let (x, y) = if hot { (13.5, 6.) } else { (13., 11.) };
    for j in 0..16 {
        let ring = |k: usize, z: f32, r: f32| {
            let (s, c) = (k as f32 * std::f32::consts::PI / 16.).sin_cos();
            [x + 1.41 * c, y - r * s, z]
        };
        for (z, b, r, col) in [
            (0., 3.45, 0.15, GREY),
            (0.23, 0.45, 0.18, trim),
            (0.51, 0.58, 0.18, lamp),
            (2.41, 2.76, 0.18, trim),
            (2.29, 2.35, 0.18, lamp),
        ] {
            f.push(Face {
                corners: [
                    ring(j, z, r),
                    ring(j + 1, z, r),
                    ring(j + 1, b, r),
                    ring(j, b, r),
                ],
                color: if j % 2 == 0 { col } else { tint(col, 0.67) },
            });
        }
    }
    for i in -2i32..=2 {
        let a = x + i as f32 * 0.38;
        box_faces(
            f,
            [a - 0.08, y - 0.19, 0.8],
            [a + 0.08, y - 0.17, 2.12],
            DARK,
        );
        box_faces(
            f,
            [a - 0.037, y - 0.20, 0.88],
            [a + 0.037, y - 0.19, 1.97 - i.abs() as f32 * 0.23],
            lamp,
        );
    }
}
