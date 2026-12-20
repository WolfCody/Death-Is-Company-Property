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
// Different salvage sites have different sight lines, cover, and utility networks.
const CARGO: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 5],
    [16, 1, 17, 5],
    [2, 4, 7, 6],
    [20, 4, 25, 6],
    [3, 9, 7, 11],
    [9, 9, 12, 11],
    [15, 9, 18, 11],
    [20, 9, 24, 11],
    [2, 14, 5, 16],
    [8, 14, 11, 16],
    [16, 14, 19, 16],
    [22, 14, 25, 16],
    [3, 19, 7, 21],
    [9, 19, 12, 21],
    [15, 19, 18, 21],
    [20, 19, 24, 21],
    [11, 23, 16, 25],
];
const REPAIR: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 6],
    [16, 1, 17, 6],
    [1, 6, 9, 7],
    [18, 6, 26, 7],
    [5, 7, 6, 12],
    [21, 7, 22, 12],
    [10, 8, 17, 9],
    [1, 13, 9, 14],
    [12, 12, 13, 16],
    [16, 12, 17, 16],
    [18, 13, 26, 14],
    [5, 16, 6, 20],
    [21, 16, 22, 20],
    [10, 18, 17, 19],
    [1, 21, 7, 22],
    [19, 21, 26, 22],
    [12, 23, 15, 25],
];
// Evacuation ferry. Paired cabins sit either side of a central aisle.
// The continuous aft wall forces a detour through the luggage bays.
const FERRY: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [1, 1, 6, 4],
    [21, 1, 26, 4],
    [9, 1, 10, 6],
    [17, 1, 18, 6],
    [3, 7, 11, 8],
    [16, 7, 24, 8],
    [7, 8, 8, 11],
    [19, 8, 20, 11],
    [3, 12, 11, 13],
    [16, 12, 24, 13],
    [7, 13, 8, 16],
    [19, 13, 20, 16],
    [3, 17, 11, 18],
    [16, 17, 24, 18],
    [9, 19, 18, 20],
    [1, 22, 6, 25],
    [21, 22, 26, 25],
    [11, 22, 16, 23],
];
// An ice carrier with two cylindrical tank banks and a split return line.
const TANKER: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [1, 1, 8, 4],
    [19, 1, 26, 4],
    [11, 5, 16, 6],
    [5, 7, 9, 13],
    [4, 8, 10, 12],
    [18, 7, 22, 13],
    [17, 8, 23, 12],
    [12, 9, 15, 16],
    [1, 14, 6, 15],
    [21, 14, 26, 15],
    [5, 16, 9, 22],
    [4, 17, 10, 21],
    [18, 16, 22, 22],
    [17, 17, 23, 21],
    [12, 19, 15, 21],
    [1, 23, 5, 25],
    [22, 23, 26, 25],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Site {
    #[default]
    Noon,
    Cargo,
    Repair,
    Ferry,
    Tanker,
}
impl Site {
    pub const ALL: [Self; 5] = [
        Self::Noon,
        Self::Cargo,
        Self::Repair,
        Self::Ferry,
        Self::Tanker,
    ];
    pub const fn index(self) -> usize {
        match self {
            Self::Noon => 0,
            Self::Cargo => 1,
            Self::Repair => 2,
            Self::Ferry => 3,
            Self::Tanker => 4,
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % 3]
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Noon => "NOON",
            Self::Cargo => "HOLD 06",
            Self::Repair => "DRYDOCK",
            Self::Ferry => "FERRY",
            Self::Tanker => "TANKER",
        }
    }
    fn walls(self) -> &'static [[usize; 4]] {
        match self {
            Self::Noon => WALLS,
            Self::Cargo => CARGO,
            Self::Repair => REPAIR,
            Self::Ferry => FERRY,
            Self::Tanker => TANKER,
        }
    }
    pub const fn loot(self) -> [Vec2; 5] {
        match self {
            Self::Ferry => [
                Vec2::new(13.5, 6.5),
                Vec2::new(22.5, 10.5),
                Vec2::new(4.5, 15.5),
                Vec2::new(8.5, 22.5),
                Vec2::new(18.5, 23.5),
            ],
            Self::Tanker => [
                Vec2::new(10.5, 5.5),
                Vec2::new(24.5, 10.5),
                Vec2::new(7.5, 14.5),
                Vec2::new(2.5, 20.5),
                Vec2::new(13.5, 23.5),
            ],
            Self::Noon => LOOT,
            Self::Cargo => [
                Vec2::new(13.5, 6.5),
                Vec2::new(19.5, 7.5),
                Vec2::new(14.5, 13.5),
                Vec2::new(5.5, 17.5),
                Vec2::new(23.5, 23.5),
            ],
            Self::Repair => [
                Vec2::new(13.5, 6.5),
                Vec2::new(23.5, 5.5),
                Vec2::new(14.5, 15.5),
                Vec2::new(7.5, 18.5),
                Vec2::new(23.5, 23.5),
            ],
        }
    }
    pub const fn guards(self) -> [Vec2; 4] {
        match self {
            Self::Ferry => [
                Vec2::new(13.5, 11.5),
                Vec2::new(5.5, 10.5),
                Vec2::new(23.5, 15.5),
                Vec2::new(17.5, 22.5),
            ],
            Self::Tanker => [
                Vec2::new(13.5, 7.5),
                Vec2::new(3.5, 12.5),
                Vec2::new(23.5, 16.5),
                Vec2::new(12.5, 22.5),
            ],
            Self::Noon => [
                Vec2::new(12.5, 12.5),
                Vec2::new(6.5, 14.5),
                Vec2::new(20.5, 15.5),
                Vec2::new(14.5, 22.5),
            ],
            Self::Cargo => [
                Vec2::new(13.5, 12.5),
                Vec2::new(6.5, 13.5),
                Vec2::new(20.5, 17.5),
                Vec2::new(14.5, 22.5),
            ],
            Self::Repair => [
                Vec2::new(14.5, 11.5),
                Vec2::new(6.5, 15.5),
                Vec2::new(20.5, 15.5),
                Vec2::new(15.5, 22.5),
            ],
        }
    }
    fn palette(self) -> (C, C, C) {
        match self {
            Self::Noon => (GREY, TRIM, LIGHT),
            Self::Ferry => (
                [0.29, 0.32, 0.28, 0.635],
                [0.16, 0.6, 0.42, 0.635],
                [0.53, 1., 0.78, 0.641],
            ),
            Self::Tanker => (
                [0.21, 0.17, 0.22, 0.635],
                [0.72, 0.24, 0.16, 0.635],
                [1., 0.37, 0.22, 0.641],
            ),
            Self::Cargo => (
                [0.26, 0.22, 0.18, 0.635],
                [0.72, 0.54, 0.15, 0.635],
                [1., 0.74, 0.39, 0.641],
            ),
            Self::Repair => (
                [0.15, 0.26, 0.29, 0.635],
                [0.18, 0.56, 0.63, 0.635],
                [0.42, 0.76, 1., 0.641],
            ),
        }
    }
    pub fn grid(self) -> &'static [bool] {
        static GRIDS: [OnceLock<Vec<bool>>; Site::ALL.len()] =
            [const { OnceLock::new() }; Site::ALL.len()];
        GRIDS[self.index()].get_or_init(|| {
            let mut v = vec![false; WIDTH * HEIGHT];
            for &[x, y, r, b] in self.walls() {
                for row in y..b {
                    v[row * WIDTH + x..row * WIDTH + r].fill(true);
                }
            }
            v
        })
    }
    /// Cell-centre guide for the wrist display. Flood once from each of the
    /// five work points and the dock, never allocate per rendered frame.
    pub fn guide(self, from: Vec2, target: Option<usize>) -> impl Iterator<Item = (usize, usize)> {
        use crate::guntest_map::SPAWN;
        use std::collections::VecDeque;
        type Field = OnceLock<Vec<usize>>;
        static ROUTES: [[Field; 6]; Site::ALL.len()] =
            [const { [const { OnceLock::new() }; 6] }; Site::ALL.len()];
        let target = target.filter(|&i| i < 5);
        let field = ROUTES[self.index()][target.unwrap_or(5)].get_or_init(|| {
            let grid = self.grid();
            let mut next = vec![usize::MAX; grid.len()];
            let origin = target.map_or(SPAWN.1 * WIDTH + SPAWN.0, |i| {
                let v = self.loot()[i];
                v.y as usize * WIDTH + v.x as usize
            });
            let mut queue = VecDeque::from([origin]);
            next[origin] = origin;
            // Every deck is enclosed by solid edge cells.
            while let Some(i) = queue.pop_front() {
                for j in [i - 1, i + 1, i - WIDTH, i + WIDTH] {
                    if !grid[j] && next[j] == usize::MAX {
                        next[j] = i;
                        queue.push_back(j);
                    }
                }
            }
            next
        });
        let mut cell = (from.y as usize)
            .saturating_mul(WIDTH)
            .saturating_add(from.x as usize);
        std::iter::from_fn(move || {
            let n = *field.get(cell)?;
            if n == cell || n == usize::MAX {
                return None;
            }
            cell = n;
            Some((n % WIDTH, n / WIDTH))
        })
    }
    pub fn faces(self) -> &'static [Face] {
        static FACES: [OnceLock<Vec<Face>>; Site::ALL.len()] =
            [const { OnceLock::new() }; Site::ALL.len()];
        FACES[self.index()].get_or_init(|| make_faces(self))
    }
    pub fn loot_faces(self, missing: u8) -> impl Iterator<Item = &'static Face> {
        static MODELS: [OnceLock<[Vec<Face>; 5]>; Site::ALL.len()] =
            [const { OnceLock::new() }; Site::ALL.len()];
        MODELS[self.index()]
            .get_or_init(|| std::array::from_fn(|i| make_loot(i, self.loot()[i])))
            .iter()
            .enumerate()
            .filter(move |(i, _)| missing & (1 << i) == 0)
            .flat_map(|(_, faces)| faces)
    }
}
pub const LOOT: [Vec2; 5] = [
    Vec2::new(13.5, 6.5),
    Vec2::new(22.5, 5.5),
    Vec2::new(18.5, 14.5),
    Vec2::new(7.5, 17.5),
    Vec2::new(23.5, 22.5),
];
pub fn collision_grid() -> &'static [bool] {
    Site::Noon.grid()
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
    Site::Noon.faces()
}
fn make_faces(site: Site) -> Vec<Face> {
    let (metal, trim, lamp) = site.palette();
    let mut f = Vec::new();
    // Continuous deck and overhead enclosure. Bulkhead blocks use the
    // same rectangles as navigation; all detailing is recessed overhead.
    box_faces(&mut f, [0., 0., -0.2], [27., 26., 0.], FLOOR);
    box_faces(&mut f, [0., 0., 3.45], [27., 26., 3.65], DARK);
    for &[x, y, r, b] in site.walls() {
        let (x, y, r, b) = (x as f32, y as f32, r as f32, b as f32);
        box_faces(&mut f, [x, y, 0.], [r, b, 3.45], metal);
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
            trim,
        );
    }
    // Repeating exposed beams, utility conduits and emergency luminaires.
    for y in [2., 6., 10., 14., 18., 22.] {
        box_faces(&mut f, [1., y, 3.20], [26., y + 0.23, 3.45], DARK);
        for x in [3., 9., 13., 18., 24.] {
            let color = if y == 18. || x == 24. { RED } else { lamp };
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
    match site {
        Site::Noon => {}
        Site::Ferry => {
            for y in (4..19).step_by(2) {
                let y = y as f32;
                for x in [11.8, 14.8] {
                    box_faces(&mut f, [x, y, 0.003], [x + 0.4, y + 1.3, 0.01], lamp);
                }
            }
            for y in [7., 12., 17.] {
                for x in [4., 8., 17., 21.] {
                    box_faces(&mut f, [x, y - 0.02, 1.1], [x + 2., y + 1.02, 1.6], DARK);
                    box_faces(&mut f, [x, y - 0.03, 1.58], [x + 2., y + 1.03, 1.62], trim);
                }
            }
        }
        Site::Tanker => {
            for x in [7., 20.] {
                for y in [10., 19.] {
                    for z in [0.65, 1.9, 2.22] {
                        box_faces(
                            &mut f,
                            [x - 3.02, y - 2.02, z],
                            [x + 3.02, y + 2.02, z + 0.12],
                            trim,
                        );
                        box_faces(
                            &mut f,
                            [x - 2.02, y - 3.02, z],
                            [x + 2.02, y + 3.02, z + 0.12],
                            trim,
                        );
                    }
                }
                box_faces(&mut f, [x - 0.3, 1., 2.94], [x + 0.3, 25., 3.18], trim);
            }
        }
        Site::Cargo => {
            // Cargo racks are the tall collision blocks; labels and lanes differ.
            for y in [8., 13., 18., 22.] {
                box_faces(&mut f, [1., y, 0.003], [26., y + 0.08, 0.009], trim);
                for x in [2., 8., 16., 22.] {
                    box_faces(&mut f, [x, y, 2.96], [x + 1.7, y + 0.16, 3.12], lamp);
                }
            }
        }
        Site::Repair => {
            // Overhead coolant pipes and blue service strips.
            for x in [3., 7., 19., 23.] {
                box_faces(&mut f, [x, 1., 2.96], [x + 0.28, 25., 3.18], trim);
                box_faces(&mut f, [x + 0.4, 1., 3.18], [x + 0.52, 25., 3.32], metal);
            }
        }
    }
    f
}

/// Models sit on the deck; the same manifest hides them on CPU and GLES.
pub fn loot_faces(missing: u8) -> impl Iterator<Item = &'static Face> {
    Site::Noon.loot_faces(missing)
}
fn make_loot(i: usize, p: Vec2) -> Vec<Face> {
    let mut out = Vec::with_capacity(48);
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
    block(
        [-0.085, -0.06, 0.79],
        [0.085, 0.06, 0.96],
        [0.98, 0.66, 0.16, 0.641],
    );
    // Raised scanner tag with a narrow pointer to the actual salvage.
    block(
        [-0.014, -0.014, 0.38],
        [0.014, 0.014, 0.79],
        [0.82, 0.50, 0.09, 0.641],
    );
    block(
        [-0.32, -0.32, 0.004],
        [0.32, -0.28, 0.009],
        [0.98, 0.66, 0.16, 0.641],
    );
    block(
        [-0.32, 0.28, 0.004],
        [0.32, 0.32, 0.009],
        [0.98, 0.66, 0.16, 0.641],
    );
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_loot_has_a_connected_route_and_disappears() {
        for site in Site::ALL {
            let g = site.grid();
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
            for p in site.loot().into_iter().chain(site.guards()) {
                assert!(visited[p.y as usize * WIDTH + p.x as usize]);
            }
            for (i, p) in site.loot().into_iter().enumerate() {
                let start = Vec2::new(13.5, 2.5);
                assert_eq!(
                    site.guide(start, Some(i)).last(),
                    Some((p.x as usize, p.y as usize))
                );
                assert_eq!(site.guide(p, None).last(), Some(crate::guntest_map::SPAWN));
                assert!(site.guide(start, Some(i)).all(|(x, y)| !g[y * WIDTH + x]));
            }
            assert!(site.faces().len() > 100);
            assert_eq!(site.loot_faces(31).count(), 0);
            assert!(site.loot_faces(0).count() > site.loot_faces(1).count());
        }
        assert_ne!(Site::Noon.grid(), Site::Cargo.grid());
        assert_ne!(Site::Cargo.grid(), Site::Repair.grid());
    }
}
