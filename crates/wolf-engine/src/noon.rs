//! Station 001: static collision and render geometry from one floor plan.
use crate::{
    guntest_map::{Face, HEIGHT, WIDTH},
    Vec2,
};
use std::sync::OnceLock;
#[path = "mine.rs"]
mod mine;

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
    [8, 10, 10, 11],
    [16, 11, 19, 12],
    [9, 14, 11, 16],
    [15, 15, 17, 16],
    [11, 21, 12, 23],
    [16, 21, 18, 22],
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
    [12, 7, 15, 8],
    [4, 12, 6, 13],
    [12, 14, 14, 16],
    [19, 12, 21, 13],
    [6, 17, 9, 18],
    [15, 17, 17, 18],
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
    [8, 9, 9, 11],
    [18, 10, 20, 11],
    [7, 16, 10, 17],
    [18, 17, 20, 18],
    [9, 20, 11, 21],
    [16, 21, 18, 22],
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
    [12, 8, 14, 9],
    [13, 13, 16, 14],
    [11, 16, 13, 17],
    [5, 19, 7, 21],
    [20, 19, 21, 22],
    [12, 21, 14, 22],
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
    [2, 6, 4, 8],
    [23, 5, 24, 8],
    [10, 8, 12, 9],
    [15, 12, 17, 13],
    [10, 16, 12, 17],
    [15, 18, 17, 19],
    [8, 23, 10, 24],
];
// Relay 9. Shielded central transmitter, two offset service loops and
// alternating cuts through the outer ring. The two shutters hide the spawn.
const RELAY: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [9, 1, 10, 5],
    [17, 1, 18, 5],
    [11, 7, 16, 8],
    [2, 4, 6, 5],
    [21, 4, 25, 5],
    [4, 7, 10, 8],
    [17, 7, 23, 8],
    [4, 8, 5, 12],
    [22, 8, 23, 12],
    [7, 10, 9, 13],
    [18, 10, 20, 13],
    [12, 10, 15, 17],
    [11, 11, 16, 16],
    [10, 12, 17, 15],
    [1, 14, 4, 15],
    [23, 14, 26, 15],
    [5, 15, 8, 16],
    [19, 15, 22, 16],
    [7, 16, 8, 20],
    [19, 16, 20, 20],
    [3, 18, 5, 20],
    [22, 18, 24, 20],
    [10, 18, 12, 19],
    [15, 18, 17, 19],
    [12, 20, 15, 21],
    [5, 22, 10, 23],
    [17, 22, 22, 23],
    [10, 23, 11, 25],
    [16, 23, 17, 25],
];
// Vault 17. The front desk shields both disembarkation lanes.
// Through-route between separate seal rooms, parallel stacks, two rear entrances.
const VAULT: &[[usize; 4]] = &[
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [9, 1, 10, 5],
    [17, 1, 18, 5],
    [10, 6, 17, 7],
    [1, 4, 6, 5],
    [21, 4, 26, 5],
    [5, 5, 6, 7],
    [21, 5, 22, 7],
    [7, 7, 8, 11],
    [19, 7, 20, 11],
    [3, 8, 5, 9],
    [22, 8, 24, 9],
    [10, 9, 12, 13],
    [15, 9, 17, 13],
    [3, 11, 5, 15],
    [22, 11, 24, 15],
    [5, 13, 9, 14],
    [18, 13, 22, 14],
    [12, 14, 15, 15],
    [7, 16, 9, 20],
    [18, 16, 20, 20],
    [11, 17, 12, 21],
    [15, 17, 16, 21],
    [1, 17, 5, 18],
    [22, 17, 26, 18],
    [3, 20, 5, 23],
    [22, 20, 24, 23],
    [6, 22, 10, 23],
    [17, 22, 21, 23],
    [12, 21, 15, 22],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Site {
    #[default]
    Noon,
    Cargo,
    Repair,
    Ferry,
    Tanker,
    Relay,
    Vault,
    Mine,
    Pit,
}
impl Site {
    pub const ALL: [Self; 9] = [
        Self::Noon,
        Self::Cargo,
        Self::Repair,
        Self::Ferry,
        Self::Tanker,
        Self::Relay,
        Self::Vault,
        Self::Mine,
        Self::Pit,
    ];
    pub const fn index(self) -> usize {
        match self {
            Self::Noon => 0,
            Self::Cargo => 1,
            Self::Repair => 2,
            Self::Ferry => 3,
            Self::Tanker => 4,
            Self::Relay => 5,
            Self::Mine => 7,
            Self::Pit => 8,
            Self::Vault => 6,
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
            Self::Relay => "RELAY",
            Self::Mine => "VEIN-12",
            Self::Pit => "RED PIT",
            Self::Vault => "VAULT",
        }
    }
    fn walls(self) -> &'static [[usize; 4]] {
        match self {
            Self::Noon => WALLS,
            Self::Cargo => CARGO,
            Self::Repair => REPAIR,
            Self::Ferry => FERRY,
            Self::Tanker => TANKER,
            Self::Relay => RELAY,
            Self::Mine => mine::VEIN,
            Self::Pit => mine::PIT,
            Self::Vault => VAULT,
        }
    }
    pub const fn loot(self) -> [Vec2; 5] {
        match self {
            Self::Mine => mine::BLUE_LOOT,
            Self::Pit => mine::HOT_LOOT,
            Self::Vault => [
                Vec2::new(11.5, 4.5),
                Vec2::new(2.5, 10.5),
                Vec2::new(24.5, 12.5),
                Vec2::new(5.5, 21.5),
                Vec2::new(13.5, 23.5),
            ],
            Self::Relay => [
                Vec2::new(13.5, 6.5),
                Vec2::new(3.5, 10.5),
                Vec2::new(23.5, 13.5),
                Vec2::new(3.5, 22.5),
                Vec2::new(13.5, 23.5),
            ],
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
    pub fn guards(self) -> &'static [Vec2] {
        match self {
            Self::Mine => &mine::BLUE_POSTS,
            Self::Pit => &mine::HOT_POSTS,
            Self::Vault => {
                &const {
                    [
                        Vec2::new(9.5, 9.5),
                        Vec2::new(4.5, 10.5),
                        Vec2::new(17.5, 14.5),
                        Vec2::new(13.5, 18.5),
                        Vec2::new(21.5, 9.5),
                        Vec2::new(6.5, 16.5),
                        Vec2::new(14.5, 23.5),
                        Vec2::new(21.5, 20.5),
                    ]
                }
            }
            Self::Relay => {
                &const {
                    [
                        Vec2::new(10.5, 10.5),
                        Vec2::new(5.5, 11.5),
                        Vec2::new(20.5, 17.5),
                        Vec2::new(14.5, 19.5),
                        Vec2::new(6.5, 19.5),
                        Vec2::new(21.5, 9.5),
                    ]
                }
            }
            Self::Ferry => {
                &const {
                    [
                        Vec2::new(13.5, 11.5),
                        Vec2::new(5.5, 10.5),
                        Vec2::new(23.5, 15.5),
                        Vec2::new(17.5, 22.5),
                    ]
                }
            }
            Self::Tanker => {
                &const {
                    [
                        Vec2::new(13.5, 7.5),
                        Vec2::new(3.5, 12.5),
                        Vec2::new(23.5, 16.5),
                        Vec2::new(12.5, 22.5),
                    ]
                }
            }
            Self::Noon => {
                &const {
                    [
                        Vec2::new(12.5, 12.5),
                        Vec2::new(6.5, 14.5),
                        Vec2::new(20.5, 15.5),
                        Vec2::new(14.5, 22.5),
                    ]
                }
            }
            Self::Cargo => {
                &const {
                    [
                        Vec2::new(13.5, 12.5),
                        Vec2::new(6.5, 13.5),
                        Vec2::new(20.5, 17.5),
                        Vec2::new(14.5, 22.5),
                    ]
                }
            }
            Self::Repair => {
                &const {
                    [
                        Vec2::new(14.5, 11.5),
                        Vec2::new(6.5, 15.5),
                        Vec2::new(20.5, 15.5),
                        Vec2::new(15.5, 22.5),
                    ]
                }
            }
        }
    }
    fn palette(self) -> (C, C, C) {
        match self {
            Self::Mine => ([0.24, 0.30, 0.33, 0.635], TRIM, [0.15, 0.83, 1., 0.641]),
            Self::Pit => ([0.39, 0.22, 0.17, 0.635], GREY, [1., 0.32, 0.07, 0.641]),
            Self::Vault => (
                [0.17, 0.25, 0.24, 0.635],
                [0.65, 0.38, 0.22, 0.635],
                [0.42, 1.0, 0.73, 0.641],
            ),
            Self::Relay => (
                [0.17, 0.19, 0.31, 0.635],
                [0.46, 0.24, 0.58, 0.635],
                [0.38, 0.94, 1., 0.641],
            ),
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
    /// Mount a regulator against a bulkhead with a clear approach from the lock.
    pub fn vent(self) -> Vec2 {
        static VALVES: [OnceLock<Vec2>; Site::ALL.len()] =
            [const { OnceLock::new() }; Site::ALL.len()];
        *VALVES[self.index()].get_or_init(|| {
            let g = self.grid();
            let wanted = if self.index().is_multiple_of(2) {
                8.5
            } else {
                18.5
            };
            (WIDTH * 5..WIDTH * 21)
                .filter(|&i| !g[i] && !g[i - WIDTH] && g[i + WIDTH])
                .map(|i| Vec2::new((i % WIDTH) as f32 + 0.5, (i / WIDTH) as f32 + 0.5))
                .filter(|p| {
                    self.loot().iter().all(|q| q.distance(*p) > 2.4)
                        && self.guide(*p, None).next().is_some()
                })
                .min_by_key(|p| (p.distance(Vec2::new(wanted, 11.5)) * 100.) as i32)
                .expect("pressure valve on every deck")
        })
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
    /// Cull a whole actor only when one full-height bulkhead covers its
    /// entire footprint, including a leaned weapon or a falling body.
    pub fn hides_guard(self, eye: [f32; 2], pos: [f32; 2]) -> bool {
        const R: f32 = 2.1;
        let d = [pos[0] - eye[0], pos[1] - eye[1]];
        // Project the enclosing square onto the near wall face. If the
        // extremal rays both hit this face, all intermediate rays do too.
        self.walls().iter().skip(4).any(|wall| {
            (0..2).any(|axis| {
                let near = d[axis].abs() - R;
                if near <= 0.0 {
                    return false;
                }
                let j = 1 - axis;
                let plane = wall[if d[axis] > 0.0 { axis } else { axis + 2 }] as f32;
                let depth = (plane - eye[axis]) * d[axis].signum();
                if depth < 0.1 || depth >= near {
                    return false;
                }
                let far = d[axis].abs() + R;
                let left = d[j] - R;
                let right = d[j] + R;
                eye[j] + depth * left / if left < 0.0 { near } else { far } > wall[j] as f32 + 0.01
                    && eye[j] + depth * right / if right > 0.0 { near } else { far }
                        < (wall[j + 2] as f32) - 0.01
            })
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
            .get_or_init(|| {
                std::array::from_fn(|i| {
                    if i == 4 && matches!(self, Self::Mine | Self::Pit) {
                        let mut f = Vec::new();
                        mine::seam(&mut f, self.loot()[i], self.palette().2, 1.15);
                        f
                    } else {
                        make_loot(i, self.loot()[i])
                    }
                })
            })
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
// Circular signal guides in the deck and an illuminated choke around the
// antenna. Keep the player's entire walkable volume clear of solid props.
fn relay_faces(f: &mut Vec<Face>, lamp: C) {
    let amber = [1., 0.43, 0.10, 0.641];
    let violet = [0.72, 0.38, 1., 0.641];
    let steel = [0.09, 0.11, 0.17, 0.635];
    for i in 0..48 {
        let p = |j: i32, r: f32, h: f32| {
            let (s, c) = (std::f32::consts::TAU * j as f32 / 48.).sin_cos();
            [13.5 + c * r, 13.5 + s * r, h]
        };
        for (r, z, w, color) in [
            (5., 0.012, 0.08, lamp),
            (5.32, 0.012, 0.18, steel),
            (9.9, 0.012, 0.12, amber),
            (4.35, 3.03, 0.47, steel),
            (4.47, 3.01, 0.09, violet),
        ] {
            let corners = [
                p(i, r, z),
                p(i, r + w, z),
                p(i + 1, r + w, z),
                p(i + 1, r, z),
            ];
            let color = if i % 4 == 0 { steel } else { color };
            f.push(Face { corners, color });
        }
        f.push(Face {
            corners: [
                p(i, 4.82, 3.03),
                p(i + 1, 4.82, 3.03),
                p(i + 1, 4.82, 3.43),
                p(i, 4.82, 3.43),
            ],
            color: if i % 3 == 0 { lamp } else { steel },
        });
    }
    // The feed pipes run along the two sides of the antenna. Stepped
    // collars and alternating cables identify the east and west returns.
    for (x, side, ink) in [(10., -1., lamp), (17., 1., amber)] {
        for y in [12.22, 12.57, 14.43, 14.78] {
            for (z, top, r, color) in [
                (0.0, 3.45, 0.075, steel),
                (0.38, 0.55, 0.106, violet),
                (1.98, 2.14, 0.106, steel),
                (2.03, 2.08, 0.11, ink),
                (2.88, 3.13, 0.103, steel),
            ] {
                let point = |k: i32, h| {
                    let theta = k as f32 * std::f32::consts::PI / 6.;
                    [x + side * r * theta.sin(), y + r * theta.cos(), h]
                };
                for i in 0..6 {
                    f.push(Face {
                        corners: [
                            point(i, z),
                            point(i + 1, z),
                            point(i + 1, top),
                            point(i, top),
                        ],
                        color,
                    });
                }
            }
        }
    }
    // The white pulse symbol identifies the core from either loop. Nested
    // front-facing rings and a segmented amber dial on the spawn shutter.
    for (y, side) in [(7., -1.), (10., -1.), (17., 1.), (21., 1.)] {
        box_faces(f, [12.16, y - 0.015, 0.34], [14.84, y + 0.015, 2.6], steel);
        for i in 0..36 {
            let point = |j: i32, r: f32| {
                let (s, c) = (std::f32::consts::TAU * j as f32 / 36.).sin_cos();
                [13.5 + c * r, y + 0.033 * side, 1.48 + s * r]
            };
            for (r, w, color) in [
                (0.79, 0.09, if i % 3 == 0 { steel } else { amber }),
                (0.64, 0.022, lamp),
            ] {
                f.push(Face {
                    corners: [
                        point(i, r),
                        point(i, r + w),
                        point(i + 1, r + w),
                        point(i + 1, r),
                    ],
                    color,
                });
            }
        }
        for (i, h) in [0.09, 0.23, 0.13, 0.41, 0.32, 0.12, 0.15, 0.07, 0.04]
            .into_iter()
            .enumerate()
        {
            let x = 13.02 + i as f32 * 0.11;
            box_faces(
                f,
                [x, y - 0.032, 1.48 - h],
                [x + 0.06, y + 0.032, 1.48 + h],
                lamp,
            );
        }
    }
    for (x, y) in [
        (4., 7.),
        (7., 7.),
        (18., 7.),
        (22., 7.),
        (5., 15.),
        (7., 15.),
        (19., 15.),
        (21., 15.),
    ] {
        for i in 0..4 {
            let z = 0.5 + i as f32 * 0.47;
            box_faces(
                f,
                [x, y - 0.025, z],
                [x + 1., y + 1.025, z + 0.07],
                if x < 13. { lamp } else { amber },
            );
        }
    }
}
// Pressed steel inspection panels. Four oriented quads make the bevel;
// face strips share the station mesh and do not require extra draw calls.
fn service_panel(f: &mut Vec<Face>, center: Vec2, normal: Vec2, trim: C, lamp: C) {
    let p = |u: f32, v: f32, d: f32| {
        [
            center.x + normal.x * d - normal.y * u,
            center.y + normal.y * d + normal.x * u,
            v,
        ]
    };
    let dark = [0.055, 0.071, 0.09, 0.635];
    let edge = [0.37, 0.39, 0.41, 0.635];
    let ring = |w: f32, z: f32, d: f32| {
        [
            p(-w, 1.42 - z, d),
            p(w, 1.42 - z, d),
            p(w, 1.42 + z, d),
            p(-w, 1.42 + z, d),
        ]
    };
    let base = ring(0.48, 1.08, 0.002);
    let front = ring(0.41, 0.99, 0.046);
    for i in 0..4 {
        let j = (i + 1) % 4;
        f.push(Face {
            corners: [base[i], base[j], front[j], front[i]],
            color: if i == 2 { edge } else { dark },
        });
    }
    f.push(Face {
        corners: front,
        color: [0.10, 0.13, 0.17, 0.635],
    });
    let mut plate = |x, y, w: f32, h: f32, d, color| {
        f.push(Face {
            corners: [
                p(x, y, d),
                p(x + w, y, d),
                p(x + w, y + h, d),
                p(x, y + h, d),
            ],
            color,
        })
    };
    for side in [-0.38, 0.33] {
        plate(side, 0.51, 0.05, 1.84, 0.05, edge);
    }
    plate(-0.29, 0.59, 0.58, 0.69, 0.05, dark);
    for i in 0..7 {
        plate(-0.26, 0.64 + i as f32 * 0.087, 0.52, 0.032, 0.052, edge);
    }
    plate(-0.29, 1.38, 0.58, 0.22, 0.05, trim);
    plate(-0.26, 1.42, 0.52, 0.13, 0.053, dark);
    for i in 0..3 {
        plate(
            -0.21 + i as f32 * 0.11,
            1.46,
            0.063,
            0.055,
            0.057,
            if i == 0 { lamp } else { trim },
        );
    }
    for i in 0..3 {
        plate(-0.24 + i as f32 * 0.18, 1.72, 0.12, 0.53, 0.058, dark);
    }
    plate(-0.25, 2.29, 0.50, 0.047, 0.052, trim);
}

// Seventeen: the reception seal is repeated inside the secure archive.
// The ribs, sealed cold-storage drawers and twin floor circuits stop
// short of the player's collision skin. Build once with the static deck.
fn vault_faces(f: &mut Vec<Face>, mint: C, brass: C) {
    let ink = [0.048, 0.073, 0.095, 0.635];
    let bone = [1., 0.77, 0.43, 0.641];
    let rose = [1., 0.19, 0.32, 0.641];
    let steel = [0.29, 0.35, 0.36, 0.635];
    for (y, sign, w) in [(6., -1., 3.25), (22., 1., 1.36), (25., -1., 2.65)] {
        let mut stripe = |a: [f32; 2], b: [f32; 2], thickness: f32, depth: f32, color| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let k = thickness / d[0].hypot(d[1]);
            let point = |p: [f32; 2], side: f32| {
                [
                    13.5 + p[0] + side * k * d[1],
                    y + sign * depth,
                    1.54 + p[1] - side * k * d[0],
                ]
            };
            f.push(Face {
                corners: [point(a, -1.), point(a, 1.), point(b, 1.), point(b, -1.)],
                color,
            });
        };
        stripe([-w, 0.], [w, 0.], 1.02, 0.026, ink);
        for side in [-1., 1.] {
            stripe([-w, side * 1.], [w, side * 1.], 0.024, 0.03, brass);
            // An hourglass crossed by the register's "live" line.
            stripe([-0.42, side * 0.56], [0.42, side * 0.56], 0.032, 0.05, bone);
            stripe(
                [-0.37, side * 0.51],
                [0.37, -side * 0.51],
                0.035,
                0.054,
                mint,
            );
            stripe([0.69 * side, 0.], [0.81 * side, 0.], 0.034, 0.055, rose);
            if w > 2. {
                for j in 0..14 {
                    let x = side * (1.69 + 0.057 * j as f32);
                    let r = if j % 3 == 0 { 0.021 } else { 0.009 };
                    stripe(
                        [x, -0.52],
                        [x, 0.54],
                        r,
                        0.05,
                        if j == 8 { rose } else { steel },
                    );
                }
            }
        }
        for i in 0..32 {
            let point = |n| {
                let a = std::f32::consts::TAU * n as f32 / 32.;
                [0.88 * a.cos(), 0.88 * a.sin()]
            };
            if i % 8 != 0 {
                stripe(
                    point(i),
                    point(i + 1),
                    0.026,
                    0.047,
                    if i < 16 { mint } else { brass },
                );
            }
        }
        if w > 2. {
            for (a, b) in [
                ([-1.51, 0.24], [-1.31, 0.47]),
                ([-1.31, 0.47], [-1.31, -0.47]),
                ([1.10, 0.43], [1.55, 0.43]),
                ([1.55, 0.43], [1.15, -0.49]),
            ] {
                stripe(a, b, 0.043, 0.047, bone);
            }
        }
    }
    // Loose folios are compressed behind a stamped grille on each reader.
    // Colour, stamp count and end caps distinguish the two seal rooms.
    for (x, y, side, count, ink_light) in [
        (1., 10.5, 1., 1, mint),
        (26., 12.5, -1., 2, bone),
        (9., 17.9, 1., 1, mint),
        (18., 17.9, -1., 2, bone),
        (8., 9., 1., 1, mint),
        (19., 9., -1., 2, bone),
    ] {
        let mut panel = |a: f32, b: f32, c: f32, d: f32, offset: f32, color| {
            let at: f32 = x + offset * side;
            f.push(Face {
                corners: [
                    [at, y + a, b],
                    [at, y + c, b],
                    [at, y + c, d],
                    [at, y + a, d],
                ],
                color,
            });
        };
        panel(-0.97, 0.38, 0.97, 2.57, 0.065, ink);
        panel(-0.94, 0.41, 0.94, 0.47, 0.066, ink_light);
        for sign in [-1., 1.] {
            panel(sign * 0.84, 0.54, sign * 0.77, 2.46, 0.067, brass);
            for row in 0..9 {
                let base = 0.61 + 0.21 * row as f32;
                panel(
                    sign * 0.48,
                    base,
                    sign * 0.7,
                    base + 0.13,
                    0.069,
                    if row == count { rose } else { steel },
                );
            }
        }
        for n in 0..count {
            let shift = (2 * n + 1 - count) as f32 * 0.16;
            panel(shift - 0.06, 1.08, shift + 0.06, 2.11, 0.069, ink_light);
        }
        for i in 0..6 {
            panel(
                -0.35 + i as f32 * 0.12,
                0.68,
                -0.27 + i as f32 * 0.12,
                0.81,
                0.07,
                if i < count { ink_light } else { steel },
            );
        }
        let center = x + side * 1.5;
        for i in 0..16 {
            if i % 4 == 0 {
                continue;
            }
            let point = |j: i32, r: f32| {
                let a = std::f32::consts::TAU * j as f32 / 16.;
                [center + r * a.cos(), y + r * a.sin(), 0.021]
            };
            f.push(Face {
                corners: [
                    point(i, 0.88),
                    point(i, 0.95),
                    point(i + 1, 0.95),
                    point(i + 1, 0.88),
                ],
                color: ink_light,
            });
        }
    }
    // Recessed bays across the ends of the aisles.
    for (x, y, w) in [
        (13.5, 14., 1.5),
        (13.5, 21., 1.5),
        (6., 13., 1.),
        (21., 13., 1.),
        (11., 9., 1.),
        (16., 9., 1.),
    ] {
        for side in [-1., 1.] {
            let edge = x + side * (w - 0.15);
            box_faces(
                f,
                [edge - 0.065, y - 0.102, 0.19],
                [edge + 0.065, y, 2.78],
                ink,
            );
            box_faces(
                f,
                [edge - 0.035, y - 0.108, 1.28],
                [edge + 0.035, y - 0.103, 2.37],
                rose,
            );
        }
        for row in 0..6 {
            let z = 0.55 + 0.33 * row as f32;
            box_faces(
                f,
                [x - w + 0.32, y - 0.072, z],
                [x + w - 0.32, y, z + 0.23],
                ink,
            );
            box_faces(
                f,
                [x - w + 0.33, y - 0.079, z + 0.12],
                [x + w - 0.33, y - 0.073, z + 0.22],
                steel,
            );
            box_faces(
                f,
                [x - 0.14, y - 0.081, z + 0.05],
                [x + 0.14, y - 0.079, z + 0.09],
                brass,
            );
        }
    }
    // Curved cooling ribs span the central corridor.
    for y in [2.1, 3.55, 5.05, 9.4, 10.9, 12.4, 17.4, 18.9, 20.4, 23.1] {
        for i in 0..10 {
            let p = |j, offset: f32, r: f32| {
                let a = std::f32::consts::PI * j as f32 / 10.;
                [13.5 + r * a.cos(), y + offset, 2.45 + 0.49 * r * a.sin()]
            };
            for (offset, thick, r, color) in [
                (0., 0.25, 1.54, ink),
                (0.07, 0.044, 1.52, if i % 5 == 0 { bone } else { mint }),
            ] {
                f.push(Face {
                    corners: [
                        p(i, offset, r),
                        p(i + 1, offset, r),
                        p(i + 1, offset + thick, r),
                        p(i, offset + thick, r),
                    ],
                    color,
                });
            }
            f.push(Face {
                corners: [
                    p(i, 0., 1.54),
                    p(i + 1, 0., 1.54),
                    p(i + 1, 0., 1.78),
                    p(i, 0., 1.78),
                ],
                color: steel,
            });
        }
    }
    for (x, y, side) in [
        (3., 11., -1.),
        (24., 11., 1.),
        (12., 9., 1.),
        (15., 9., -1.),
        (7., 16., -1.),
        (20., 16., 1.),
        (12., 17., 1.),
        (15., 17., -1.),
    ] {
        for n in 0..4 {
            for row in 0..4 {
                let z = 0.43 + row as f32 * 0.53;
                let y = y + n as f32;
                let mut plate = |l, r, b, t, d: f32, color| {
                    let x = x + side * d;
                    f.push(Face {
                        corners: [
                            [x, y + l, z + b],
                            [x, y + r, z + b],
                            [x, y + r, z + t],
                            [x, y + l, z + t],
                        ],
                        color,
                    });
                };
                plate(0.02, 0.98, 0., 0.51, 0.022, ink);
                plate(0.06, 0.94, 0.04, 0.47, 0.028, steel);
                plate(0.32, 0.68, 0.19, 0.29, 0.032, ink);
                plate(0.34, 0.66, 0.26, 0.32, 0.042, brass);
                plate(
                    0.11,
                    0.18,
                    0.33,
                    0.395,
                    0.043,
                    if (row + n) % 5 == 1 { rose } else { mint },
                );
            }
        }
    }
    for (x, dir, color) in [(12.6, -1., mint), (14.4, 1., bone)] {
        let edge = x + dir * 6.4;
        box_faces(f, [x, 1.3, 0.012], [x + 0.08, 5.51, 0.017], color);
        box_faces(
            f,
            [x.min(edge), 5.51, 0.012],
            [x.max(edge) + 0.08, 5.59, 0.017],
            color,
        );
        box_faces(f, [edge, 5.59, 0.012], [edge + 0.08, 12.5, 0.017], color);
        for y in [5.7, 7.1, 10.1, 13.9, 15.2, 19.3, 21.4, 23.5] {
            box_faces(
                f,
                [edge - 0.09, y, 2.94],
                [edge + 0.09, y + 0.70, 3.06],
                color,
            );
        }
    }
}

fn make_faces(site: Site) -> Vec<Face> {
    let (metal, trim, lamp) = site.palette();
    let mut f = Vec::new();
    // Continuous deck and overhead enclosure. Bulkhead blocks use the
    // same rectangles as navigation; details stay within the collision margin.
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
    // Put access panels only on open faces. Stagger them so an empty
    // stretch of bulkhead remains readable around the objective marker.
    let wall = |x: usize, y: usize| site.grid()[y * WIDTH + x];
    for &[x, y, r, b] in site.walls().iter().skip(4) {
        for (px, py, dx, dy) in [
            (x, y, 0, -1),
            (r - 1, b - 1, 0, 1),
            (x, b - 1, -1, 0),
            (r - 1, y, 1, 0),
        ] {
            let test_x = px.wrapping_add_signed(dx);
            let test_y = py.wrapping_add_signed(dy);
            if (px + py + test_y) % 3 != 0 || wall(test_x, test_y) {
                continue;
            }
            if (site == Site::Relay && (12..15).contains(&px) && dy != 0)
                || (site == Site::Vault && dy != 0)
            {
                continue;
            }
            let n = Vec2::new(dx as f32, dy as f32);
            let center = Vec2::new(px as f32 + 0.5, py as f32 + 0.5) + n * 0.5;
            service_panel(&mut f, center, n, trim, lamp);
        }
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
        Site::Mine | Site::Pit => mine::dress(&mut f, site, lamp, trim),
        Site::Vault => vault_faces(&mut f, lamp, trim),
        Site::Relay => relay_faces(&mut f, lamp),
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
    pressure_lobby(&mut f, site, trim, lamp);
    regulator(&mut f, site.vent());
    f
}
fn regulator(f: &mut Vec<Face>, p: Vec2) {
    let (x, y) = (p.x, p.y + 0.5);
    let steel = [0.26, 0.32, 0.36, 0.635];
    let dark = [0.05, 0.09, 0.12, 0.635];
    let cyan = [0.06, 1., 0.83, 0.641];
    for d in [-0.31, 0.31] {
        box_faces(
            f,
            [x + d - 0.05, y - 0.10, 0.],
            [x + d + 0.05, y, 3.35],
            steel,
        );
        for z in [0.3, 0.68, 2.25, 2.65, 3.1] {
            box_faces(
                f,
                [x + d - 0.066, y - 0.12, z],
                [x + d + 0.066, y, z + 0.065],
                dark,
            );
        }
    }
    box_faces(f, [x - 0.43, y - 0.14, 0.84], [x + 0.43, y, 2.08], steel);
    box_faces(
        f,
        [x - 0.39, y - 0.15, 0.88],
        [x + 0.39, y - 0.14, 2.04],
        dark,
    );
    let mut quad = |l: f32, b: f32, r: f32, t: f32, c: C| {
        f.push(Face {
            corners: [
                [x + l, y - 0.16, b],
                [x + r, y - 0.16, b],
                [x + r, y - 0.16, t],
                [x + l, y - 0.16, t],
            ],
            color: c,
        })
    };
    for i in 0..10 {
        let a = i as f32 * 0.07 - 0.34;
        quad(a, 1.81, a + 0.05, 1.95, if i < 7 { cyan } else { steel });
    }
    // Striped kick plate, four spoke handwheel and a recessed hub.
    let brass = [0.94, 0.48, 0.08, 0.641];
    for i in 0..7 {
        let a = i as f32 * 0.1 - 0.325;
        quad(a, 0.915, a + 0.056, 0.966, brass);
    }
    for d in [-0.345, 0.345] {
        for z in [1.04, 1.71] {
            quad(d - 0.016, z, d + 0.016, z + 0.028, LIGHT);
        }
    }
    for (dx, dz) in [(0.3, 0.022), (0.022, 0.3)] {
        box_faces(
            f,
            [x - dx, y - 0.19, 1.38 - dz],
            [x + dx, y - 0.17, 1.38 + dz],
            [0.69, 0.76, 0.75, 0.635],
        );
    }
    box_faces(
        f,
        [x - 0.07, y - 0.22, 1.31],
        [x + 0.07, y - 0.17, 1.45],
        steel,
    );
    box_faces(
        f,
        [x - 0.036, y - 0.228, 1.344],
        [x + 0.036, y - 0.22, 1.416],
        brass,
    );
    let at = |i: usize, r: f32| {
        let a = i as f32 * std::f32::consts::TAU / 20.;
        [x + r * a.cos(), y - 0.205, 1.38 + r * a.sin()]
    };
    for i in 0..20 {
        f.push(Face {
            corners: [at(i, 0.26), at(i, 0.31), at(i + 1, 0.31), at(i + 1, 0.26)],
            color: if i % 5 == 0 {
                LIGHT
            } else {
                [0.11, 0.63, 0.57, 0.641]
            },
        });
        f.push(Face {
            corners: [at(i, 0.231), at(i, 0.26), at(i + 1, 0.26), at(i + 1, 0.231)],
            color: steel,
        });
    }
}

/// Models sit on the deck; the same manifest hides them on CPU and GLES.
pub fn loot_faces(missing: u8) -> impl Iterator<Item = &'static Face> {
    Site::Noon.loot_faces(missing)
}
// Surface of revolution. Each stop gives axial offset, radius and finish of
// the band ending there. Local axes keep round props off the collision grid.
fn turned(f: &mut Vec<Face>, center: V, axis: usize, steps: usize, profile: &[(f32, f32, C)]) {
    let point = |i: usize, (z, r, _): (f32, f32, C)| {
        let (s, c) = (std::f32::consts::TAU * (i % steps) as f32 / steps as f32).sin_cos();
        let mut v = center;
        v[axis] += z;
        v[(axis + 1) % 3] += c * r;
        v[(axis + 2) % 3] += s * r;
        v
    };
    for band in profile.windows(2) {
        for i in 0..steps {
            f.push(Face {
                corners: [
                    point(i, band[0]),
                    point(i + 1, band[0]),
                    point(i + 1, band[1]),
                    point(i, band[1]),
                ],
                color: band[1].2,
            });
        }
    }
}

fn pressure_lobby(f: &mut Vec<Face>, site: Site, trim: C, lamp: C) {
    // The aft wall is y=1 on every deck. Its pressure seal mirrors the
    // docking ring outside. All moving space stays clear under the lintels.
    let steel = [0.46, 0.5, 0.51, 0.635];
    let origin = [13.5, 1., 1.41];
    turned(
        f,
        origin,
        1,
        24,
        &[
            (0.01, 1.37, DARK),
            (0.09, 1.30, steel),
            (0.10, 1.17, trim),
            (0.14, 1.13, lamp),
            (0.09, 1.07, DARK),
            (0.045, 0.94, steel),
            (0.045, 0.005, DARK),
        ],
    );
    for side in [-1., 1.] {
        let x = 13.5 + 1.54 * side;
        box_faces(f, [x - 0.13, 1.01, 0.25], [x + 0.13, 1.10, 2.65], DARK);
        for j in 0..5 {
            let z = 0.45 + j as f32 * 0.42;
            box_faces(f, [x - 0.06, 1.10, z], [x + 0.06, 1.13, z + 0.29], lamp);
        }
        let x = 13.5 + 0.12 * side;
        box_faces(f, [x - 0.041, 1.05, 0.53], [x + 0.041, 1.09, 2.28], steel);
        for j in 0..6 {
            let y = 1.42 + j as f32 * 0.72;
            let x = 13.5 + side * 0.93;
            f.push(Face {
                color: if j % 3 == 0 { lamp } else { trim },
                corners: [
                    [x, y, 0.013],
                    [x + side * 0.41, y + 0.24, 0.013],
                    [x + side * 0.41, y + 0.38, 0.013],
                    [x, y + 0.14, 0.013],
                ],
            });
        }
    }
    turned(
        f,
        origin,
        1,
        12,
        &[
            (0.05, 0.36, DARK),
            (0.11, 0.31, trim),
            (0.13, 0.19, steel),
            (0.14, 0.16, DARK),
            (0.14, 0.005, lamp),
        ],
    );
    // Tool rails over the entrance. Changing the cross-section by trade
    // helps identify the way home even after the guide loses power.
    let (spread, units) = match site {
        Site::Noon | Site::Ferry => (1.65, 3),
        Site::Tanker | Site::Repair => (0.63, 4),
        Site::Relay | Site::Vault => (1.16, 5),
        Site::Cargo | Site::Mine | Site::Pit => (1.83, 6),
    };
    for side in [-1., 1.] {
        let x = 13.5 + spread * side;
        turned(
            f,
            [x, 1., 3.01],
            1,
            8,
            &[(0., 0.10, DARK), (6., 0.10, trim)],
        );
        for i in 0..units {
            let y = 1.66 + 5.1 * i as f32 / units as f32;
            box_faces(f, [x - 0.17, y, 2.86], [x + 0.17, y + 0.21, 3.26], DARK);
            box_faces(f, [x - 0.1, y, 2.84], [x + 0.1, y + 0.2, 2.865], lamp);
        }
    }
}

fn make_loot(i: usize, p: Vec2) -> Vec<Face> {
    let mut out = Vec::with_capacity(180);
    let copper = [0.80, 0.31, 0.11, 0.635];
    let chrome = [0.54, 0.60, 0.62, 0.635];
    let signal = [0.98, 0.66, 0.16, 0.641];
    let origin = |z| [p.x, p.y, z];
    let block = |f: &mut Vec<Face>, lo: V, hi: V, c: C| {
        let off = |v: V| [v[0] + p.x, v[1] + p.y, v[2]];
        box_faces(f, off(lo), off(hi), c);
    };
    match i {
        0 => {
            // Copper bobbin with a hollow central spindle.
            turned(
                &mut out,
                origin(0.),
                2,
                14,
                &[
                    (0.01, 0.076, DARK),
                    (0.01, 0.29, GREY),
                    (0.046, 0.29, chrome),
                    (0.046, 0.22, DARK),
                    (0.29, 0.22, copper),
                    (0.29, 0.29, GREY),
                    (0.33, 0.29, chrome),
                    (0.33, 0.076, TRIM),
                    (0.01, 0.076, DARK),
                ],
            );
            for z in [0.10, 0.165, 0.23] {
                turned(
                    &mut out,
                    origin(z),
                    2,
                    14,
                    &[(-0.007, 0.221, GREY), (0.007, 0.221, TRIM)],
                );
            }
            block(&mut out, [0.14, -0.26, 0.01], [0.30, -0.11, 0.086], copper);
        }
        1 => {
            block(&mut out, [-0.20, -0.12, 0.01], [0.20, 0.12, 0.29], GREY);
            block(&mut out, [-0.21, -0.132, 0.10], [0.21, 0.132, 0.18], TRIM);
            for x in [-0.12, 0.12] {
                block(
                    &mut out,
                    [x - 0.028, -0.03, 0.29],
                    [x + 0.028, 0.03, 0.435],
                    chrome,
                );
            }
            block(
                &mut out,
                [-0.148, -0.03, 0.435],
                [0.148, 0.03, 0.48],
                chrome,
            );
            turned(
                &mut out,
                origin(0.14),
                1,
                10,
                &[
                    (-0.166, 0.003, DARK),
                    (-0.166, 0.062, DARK),
                    (-0.135, 0.081, chrome),
                ],
            );
        }
        2 => {
            block(&mut out, [-0.31, -0.19, 0.01], [0.31, 0.19, 0.065], DARK);
            turned(
                &mut out,
                origin(0.225),
                0,
                12,
                &[
                    (-0.32, 0.003, DARK),
                    (-0.32, 0.152, GREY),
                    (-0.26, 0.20, chrome),
                    (0.23, 0.20, DARK),
                    (0.29, 0.153, TRIM),
                    (0.29, 0.062, GREY),
                    (0.43, 0.062, chrome),
                    (0.43, 0.004, GREY),
                ],
            );
            for x in [-0.22, -0.12, -0.02, 0.08, 0.18] {
                turned(
                    &mut out,
                    [p.x + x, p.y, 0.225],
                    0,
                    12,
                    &[(-0.02, 0.20, DARK), (0., 0.224, chrome), (0.02, 0.20, GREY)],
                );
            }
        }
        3 => {
            turned(
                &mut out,
                origin(0.),
                2,
                14,
                &[
                    (0.01, 0.146, GREY),
                    (0.033, 0.146, chrome),
                    (0.058, 0.136, GREY),
                    (0.118, 0.136, copper),
                    (0.174, 0.136, LIGHT),
                    (0.28, 0.136, RED),
                    (0.30, 0.146, GREY),
                    (0.325, 0.146, chrome),
                    (0.316, 0.125, chrome),
                    (0.316, 0.002, GREY),
                ],
            );
            block(
                &mut out,
                [-0.035, -0.06, 0.317],
                [0.035, 0.037, 0.331],
                chrome,
            );
        }
        _ => {
            block(&mut out, [-0.24, -0.17, 0.015], [0.24, 0.17, 0.20], DARK);
            block(&mut out, [-0.24, -0.17, 0.20], [0.24, 0.17, 0.24], GREY);
            for x in [-0.15, 0., 0.15] {
                turned(
                    &mut out,
                    [p.x + x, p.y, 0.24],
                    2,
                    8,
                    &[
                        (0., 0.054, DARK),
                        (0.08, 0.054, TRIM),
                        (0.08, 0.014, chrome),
                        (0.25, 0.014, GREY),
                        (0.28, 0.014, LIGHT),
                    ],
                );
                block(
                    &mut out,
                    [x - 0.03, -0.18, 0.08],
                    [x + 0.03, -0.17, 0.14],
                    LIGHT,
                );
            }
        }
    }
    // Scanner tag above the part; split the ground marker to keep the silhouette clear.
    turned(
        &mut out,
        origin(0.77),
        2,
        8,
        &[
            (-0.085, 0.001, signal),
            (0., 0.083, signal),
            (0.085, 0.001, signal),
        ],
    );
    for side in [-1., 1.] {
        for j in [-1., 1.] {
            let (x, y) = (0.34 * side, 0.31 * j);
            block(
                &mut out,
                [x - 0.064, y - 0.012, 0.004],
                [x + 0.064, y + 0.012, 0.011],
                signal,
            );
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reception_blocks_whole_guards_but_preserves_corner_peeks() {
        let site = Site::Vault;
        let eye = [13.5, 2.5];
        assert!(site.hides_guard(eye, [13.5, 12.5]));
        assert!(!site.hides_guard(eye, [9.5, 8.5]));
        assert!(!site.hides_guard(eye, [13.5, 5.5]));
        for station in Site::ALL {
            assert!(station.guards().len() <= crate::guntest_weapon::MAX_GUARDS);
        }
    }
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
            for p in site.loot().into_iter().chain(site.guards().iter().copied()) {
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
