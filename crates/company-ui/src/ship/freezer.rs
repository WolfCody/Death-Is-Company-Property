// SPDX-License-Identifier: GPL-3.0-or-later
//! A service bay and refrigerated annex, seen through the crawler's camera.
//! Materials 30..35 disappear as the probe interacts with each fixture.
use super::*;
use company_game::night::{DOOR, PHONE, RACK, TECH};
use std::f32::consts::TAU;
const RED: Paint = [241, 61, 40];
const BLUE: Paint = [71, 211, 255];
const PLATE: Paint = [83, 101, 119];
const ENAMEL: Paint = [192, 211, 215];
const FUEL: Paint = [227, 119, 40];
impl Hull {
    pub fn freezer() -> Self {
        let mut h = Self {
            faces: Vec::with_capacity(9100),
        };
        h.block([0., 8., -0.12], [7.4, 16., 0.24], PLATE, 5);
        h.block([0., 8., 3.77], [7.4, 16., 0.24], DARK, 0);
        for y in [0., 16.] {
            h.block([0., y, 1.8], [7.4, 0.25, 3.6], IRON, 0);
        }
        for side in [-1., 1.] {
            h.block([3.68 * side, 8., 1.82], [0.2, 16., 3.65], PLATE, 0);
            h.pipe(
                [2.69 * side, 0., 3.16],
                [2.69 * side, 16., 3.16],
                0.23,
                IRON,
                0,
            );
            for i in 0..3 {
                let x = (1.28 + i as f32 * 0.29) * side;
                h.pipe(
                    [x, 0., 3.28],
                    [x, 16., 3.28],
                    0.107,
                    if i == 1 { BRASS } else { PLATE },
                    0,
                );
            }
            for j in 0..8 {
                let y = j as f32 * 2. + 0.62;
                let color = if y < DOOR { GOLD } else { BLUE };
                let x = side * 3.22;
                h.block([x, y, 1.52], [0.4, 0.22, 2.97], IRON, 0);
                h.pipe([x, y, 2.58], [side * 2.4, y, 3.41], 0.18, PLATE, 0);
                h.block([side * 1.69, y, 3.49], [3.38, 0.16, 0.28], PLATE, 0);
                h.block([side * 0.61, y, 3.29], [1.16, 0.39, 0.13], IRON, 0);
                h.block(
                    [side * 0.61, y, 3.214],
                    [1.03, 0.16, 0.024],
                    if j % 3 == 0 { color } else { LAMP },
                    1,
                );
                h.block([side * 1.14, y, 0.025], [0.073, 1.51, 0.02], color, 1);
                h.block([side * 1.29, y, 0.028], [0.11, 1.96, 0.023], IRON, 0);
                h.block([x, y, 2.19], [0.45, 0.24, 0.083], color, 1);
                if !(2.9..5.1).contains(&y) && !(9.6..11.7).contains(&y) {
                    h.cylinder([side * 3., y + 0.64, 1.22], 2, 0.35, 2.17, PLATE, 0);
                    for z in [0.26, 0.49, 1.99, 2.22] {
                        h.cylinder([side * 3., y + 0.64, z], 2, 0.39, 0.09, IRON, 0);
                    }
                }
            }
            // An armoured sliding door, with a hard stop on each side.
            h.block([side * 2.48, DOOR, 1.8], [2.16, 0.55, 3.6], PLATE, 0);
            h.block([side * 1.54, DOOR, 1.43], [0.32, 0.77, 2.86], DARK, 0);
            for face in [-1., 1.] {
                h.block(
                    [side * 1.52, DOOR + 0.397 * face, 1.52],
                    [0.075, 0.023, 2.24],
                    if face < 0. { RED } else { BLUE },
                    1,
                );
            }
            h.block([side * 0.68, DOOR, 1.4], [1.36, 0.25, 2.8], PLATE, 30);
            for j in 0..8 {
                h.block(
                    [side * 0.69, DOOR - 0.14, 0.25 + j as f32 * 0.31],
                    [1.15, 0.06, 0.06],
                    IRON,
                    30,
                );
            }
            h.block(
                [side * 0.066, DOOR - 0.15, 1.34],
                [0.1, 0.11, 2.67],
                FUEL,
                30,
            );
            for (y, ink, tag) in [
                (
                    TECH,
                    if side < 0. { GOLD } else { RED },
                    if side < 0. { 31 } else { 32 },
                ),
                (RACK, BLUE, if side < 0. { 33 } else { 34 }),
            ] {
                let x = side * 2.85;
                h.block([x, y, 1.16], [0.81, 1.69, 2.32], IRON, 0);
                for z in [0.23, 2.24] {
                    h.block([x, y, z], [1.01, 1.78, 0.2], ENAMEL, 0);
                    h.block([x, y, z + 0.12], [0.98, 1.75, 0.036], ink, 1);
                }
                for dy in [-0.67, 0.67] {
                    h.pipe(
                        [side * 2.38, y + dy, 0.36],
                        [side * 2.38, y + dy, 2.15],
                        0.062,
                        PLATE,
                        0,
                    );
                }
                h.side_label(
                    [side * 2.321, y, 2.231],
                    if y == RACK {
                        if side < 0. {
                            "А"
                        } else {
                            "Б"
                        }
                    } else if side < 0. {
                        "СЕТЬ"
                    } else {
                        "ГАЗ"
                    },
                    0.022,
                    DARK,
                );
                if y == TECH && side > 0. {
                    h.cylinder([2.52, y, 1.21], 0, 0.21, 0.59, BRASS, 0);
                    for j in 0..12 {
                        let point = |a: f32| [2.31, y + a.cos() * 0.49, 1.21 + a.sin() * 0.49];
                        let a = TAU * j as f32 / 12.;
                        h.pipe(point(a), point(a + TAU / 12.), 0.056, RED, 0);
                        if j % 3 == 0 {
                            h.pipe([2.31, y, 1.21], point(a), 0.056, RED, 0);
                        }
                    }
                    h.cylinder([2.197, y, 1.21], 0, 0.1, 0.04, RED, tag);
                } else {
                    h.cylinder([side * 2.54, y, 1.23], 2, 0.303, 1.29, ink, tag);
                    for z in [0.58, 0.73, 1.77, 1.9] {
                        h.cylinder([side * 2.54, y, z], 2, 0.314, 0.09, ENAMEL, tag);
                    }
                    h.block([side * 2.23, y, 1.25], [0.06, 0.23, 0.44], LAMP, tag);
                }
            }
        }
        h.block([0., DOOR, 3.135], [3.41, 0.68, 0.74], DARK, 0);
        h.stencil([0., DOOR - 0.355, 3.06], "ХОЛОД / 02", 0.031, BLUE, false);
        h.stencil([0., DOOR + 0.355, 3.06], "ШЛЮЗ", 0.041, GOLD, true);
        for (text, x, ink) in [("СЕТЬ", -2.52, GOLD), ("ГАЗ", 2.52, RED)] {
            h.stencil([x, DOOR - 0.284, 2.18], text, 0.039, ink, false);
        }
        h.arch([0., 0.33, 1.39], 1.3, 0.19, IRON, 0, [0., TAU]);
        h.arch([0., 0.5, 1.39], 1.16, 0.041, LIME, 1, [0., TAU]);
        h.stencil([0., 0.21, 1.56], "ШЛЮЗ", 0.042, LIME, true);
        h.stencil([0., 15.85, 2.67], "ЛИНИЯ 00", 0.046, GOLD, false);
        let y = PHONE + 0.85;
        h.block([0., y, 1.06], [1.55, 0.6, 2.12], IRON, 0);
        h.block([0., y - 0.32, 1.31], [1.27, 0.13, 1.35], FUEL, 0);
        h.block([0.18, y - 0.4, 1.57], [0.64, 0.06, 0.28], DARK, 0);
        h.block([0.18, y - 0.44, 1.57], [0.52, 0.035, 0.1], LIME, 35);
        for i in 0..12 {
            h.block(
                [
                    0.04 + 0.15 * (i % 3) as f32,
                    y - 0.41,
                    1.32 - 0.14 * (i / 3) as f32,
                ],
                [0.108, 0.065, 0.083],
                ENAMEL,
                0,
            );
        }
        h.pipe(
            [-0.34, y - 0.5, 0.93],
            [-0.34, y - 0.5, 1.68],
            0.078,
            DARK,
            0,
        );
        for z in [0.93, 1.68] {
            h.cylinder([-0.34, y - 0.51, z], 1, 0.131, 0.24, DARK, 0);
        }
        h
    }
}
