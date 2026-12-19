//! Station 001: static collision and render geometry from one floor plan.
use crate::{
    guntest_map::{Face, HEIGHT, WIDTH},
    Vec2,
};
use std::sync::OnceLock;

const WALLS: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 7],
    [16, 1, 17, 7], // docking passage
    [1, 7, 8, 8],
    [9, 7, 12, 8],
    [15, 7, 18, 8],
    [20, 7, 26, 8],
    [5, 1, 6, 4],
    [21, 1, 22, 4], // stores
    [12, 9, 15, 10],
    [1, 12, 4, 13],
    [5, 12, 9, 13],
    [18, 12, 19, 13],
    [21, 12, 26, 13],
    [1, 18, 4, 19],
    [5, 18, 10, 19],
    [12, 17, 15, 20],
    [17, 18, 22, 19],
    [24, 18, 26, 19],
    [8, 21, 9, 25],
    [19, 21, 20, 25],
    [2, 4, 4, 5],
    [23, 4, 25, 5],
    [2, 10, 4, 11],
    [22, 10, 24, 11],
    [2, 15, 4, 16],
    [22, 15, 24, 16],
    [2, 22, 5, 23],
    [22, 23, 25, 24],
];
pub const LOOT: [Vec2; 5] = [
    Vec2::new(13.5, 6.5),
    Vec2::new(22.5, 5.5),
    Vec2::new(18.5, 14.5),
    Vec2::new(7.5, 17.5),
    Vec2::new(23.5, 22.5),
];
pub fn collision_grid() -> &'static [bool] {
    static GRID: OnceLock<Vec<bool>> = OnceLock::new();
    GRID.get_or_init(|| {
        let mut v = vec![false; WIDTH * HEIGHT];
        for &[x, y, r, b] in WALLS {
            for row in y..b {
                v[row * WIDTH + x..row * WIDTH + r].fill(true);
            }
        }
        v
    })
}
type V = [f32; 3];
type C = [f32; 4];
const DARK: C = [0.15, 0.19, 0.21, 0.635];
const GREY: C = [0.27, 0.31, 0.32, 0.635];
const FLOOR: C = [0.15, 0.17, 0.17, 0.635];
const TRIM: C = [0.60, 0.40, 0.12, 0.635];
const LIGHT: C = [0.70, 0.93, 0.88, 0.641];
const RED: C = [0.64, 0.12, 0.07, 0.641];
fn box_faces(out: &mut Vec<Face>, [x, y, z]: V, [a, b, c]: V, color: C) {
    for corners in [
        [[x, y, z], [x, y, c], [x, b, c], [x, b, z]],
        [[a, y, z], [a, b, z], [a, b, c], [a, y, c]],
        [[x, y, z], [a, y, z], [a, y, c], [x, y, c]],
        [[x, b, z], [x, b, c], [a, b, c], [a, b, z]],
        [[x, y, z], [x, b, z], [a, b, z], [a, y, z]],
        [[x, y, c], [a, y, c], [a, b, c], [x, b, c]],
    ] {
        out.push(Face { corners, color });
    }
}
pub fn faces() -> &'static [Face] {
    static FACES: OnceLock<Vec<Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        let mut f = Vec::new();
        // Continuous deck and overhead enclosure. Bulkhead blocks use the
        // same rectangles as navigation; all detailing is recessed overhead.
        box_faces(&mut f, [0., 0., -0.2], [27., 26., 0.], FLOOR);
        box_faces(&mut f, [0., 0., 3.45], [27., 26., 3.65], DARK);
        for &[x, y, r, b] in WALLS {
            let (x, y, r, b) = (x as f32, y as f32, r as f32, b as f32);
            box_faces(&mut f, [x, y, 0.], [r, b, 3.45], GREY);
            box_faces(
                &mut f,
                [x - 0.008, y - 0.008, 0.18],
                [r + 0.008, b + 0.008, 0.32],
                DARK,
            );
            box_faces(
                &mut f,
                [x - 0.008, y - 0.008, 2.62],
                [r + 0.008, b + 0.008, 2.78],
                TRIM,
            );
        }
        // Repeating exposed beams, utility conduits and emergency luminaires.
        for y in [2., 6., 10., 14., 18., 22.] {
            box_faces(&mut f, [1., y, 3.20], [26., y + 0.23, 3.45], DARK);
            for x in [3., 9., 13., 18., 24.] {
                let color = if y == 18. || x == 24. { RED } else { LIGHT };
                box_faces(
                    &mut f,
                    [x, y + 0.02, 3.12],
                    [x + 0.65, y + 0.21, 3.20],
                    color,
                );
            }
        }
        for x in [11.15, 15.75] {
            box_faces(&mut f, [x, 1., 0.002], [x + 0.10, 7., 0.008], TRIM);
        }
        // Dock threshold with cyan status strips.
        box_faces(&mut f, [12., 1.02, 0.002], [15., 1.22, 0.01], LIGHT);
        box_faces(&mut f, [12., 1.03, 2.90], [15., 1.12, 3.05], LIGHT);
        f
    })
}

/// Models sit on the deck; the same manifest hides them on CPU and GLES.
pub fn loot_faces(missing: u8) -> impl Iterator<Item = &'static Face> {
    static MODELS: OnceLock<[Vec<Face>; 5]> = OnceLock::new();
    MODELS
        .get_or_init(|| std::array::from_fn(make_loot))
        .iter()
        .enumerate()
        .filter(move |(i, _)| missing & (1 << i) == 0)
        .flat_map(|(_, faces)| faces)
}
fn make_loot(i: usize) -> Vec<Face> {
    let mut out = Vec::with_capacity(36);
    let p = LOOT[i];

    let mut block = |lo: V, hi: V, c: C| {
        let off = |v: V| [v[0] + p.x, v[1] + p.y, v[2]];
        box_faces(&mut out, off(lo), off(hi), c);
    };
    match i {
        0 => {
            block([-0.27, -0.21, 0.04], [0.27, 0.21, 0.28], TRIM);
            block([-0.12, -0.23, 0.11], [0.12, 0.23, 0.22], DARK);
        }
        1 => {
            block([-0.20, -0.10, 0.03], [0.20, 0.10, 0.30], GREY);
            block([-0.08, -0.12, 0.14], [0.08, 0.12, 0.20], TRIM);
        }
        2 => {
            block([-0.32, -0.20, 0.02], [0.32, 0.20, 0.29], DARK);
            for x in [-0.24, -0.12, 0., 0.12, 0.24] {
                block([x, -0.23, 0.04], [x + 0.045, 0.23, 0.32], GREY);
            }
            block([0.32, -0.06, 0.10], [0.43, 0.06, 0.2], TRIM);
        }
        3 => {
            block([-0.12, -0.12, 0.02], [0.12, 0.12, 0.24], RED);
            block([-0.13, -0.13, 0.23], [0.13, 0.13, 0.26], GREY);
        }
        _ => {
            block([-0.22, -0.17, 0.02], [0.22, 0.17, 0.18], DARK);
            for x in [-0.12, 0.08] {
                block([x, -0.09, 0.18], [x + 0.07, 0.09, 0.27], TRIM);
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_loot_has_a_connected_route_and_disappears() {
        let g = collision_grid();
        let mut visited = [false; WIDTH * HEIGHT];
        let mut q = vec![2 * WIDTH + 13];
        visited[q[0]] = true;
        while let Some(i) = q.pop() {
            for j in [i - 1, i + 1, i - WIDTH, i + WIDTH] {
                if !g[j] && !visited[j] {
                    visited[j] = true;
                    q.push(j);
                }
            }
        }
        for p in LOOT {
            assert!(visited[p.y as usize * WIDTH + p.x as usize]);
        }
        assert!(faces().len() > 100);
        assert_eq!(loot_faces(31).count(), 0);
        assert!(loot_faces(0).count() > loot_faces(1).count());
    }
}
