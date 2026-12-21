// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated live-fire lab. Only observations, never hidden player coordinates,
//! survive a decision tick. Movement and fire still use the live collision grid.
use crate::drill::shift::ARMS;
use crate::drill_navigation::find_navigation_path;

use wolf_engine::{guntest_map, noon::Site, trauma::Condition, Vec2};

/// Collision adapter for the donor's flat GuNTest level (no stairs).
#[derive(Clone, Copy)]
pub(super) struct GridCollision<'a> {
    width: usize,
    height: usize,
    solid: &'a [bool],
}
impl<'a> GridCollision<'a> {
    pub(super) fn new(width: usize, height: usize, solid: &'a [bool]) -> Option<Self> {
        (width.checked_mul(height) == Some(solid.len()) && width > 0 && height > 0).then_some(
            Self {
                width,
                height,
                solid,
            },
        )
    }
    fn arena() -> Self {
        Self::new(
            guntest_map::WIDTH,
            guntest_map::HEIGHT,
            guntest_map::collision_grid(),
        )
        .unwrap()
    }
    pub(super) fn width(self) -> usize {
        self.width
    }
    pub(super) fn height(self) -> usize {
        self.height
    }
    fn solid(self, x: i32, y: i32) -> bool {
        x < 0
            || y < 0
            || x as usize >= self.width
            || y as usize >= self.height
            || self.solid[y as usize * self.width + x as usize]
    }
    pub(super) fn can_occupy(self, p: Vec2, radius: f32) -> bool {
        if !p.x.is_finite() || !p.y.is_finite() || !radius.is_finite() || radius <= 0. {
            return false;
        }
        for y in (p.y - radius).floor() as i32..=(p.y + radius).floor() as i32 {
            for x in (p.x - radius).floor() as i32..=(p.x + radius).floor() as i32 {
                let fx = x as f32;
                let fy = y as f32;
                let dx = p.x - p.x.clamp(fx, fx + 1.);
                let dy = p.y - p.y.clamp(fy, fy + 1.);
                if self.solid(x, y) && dx * dx + dy * dy < radius * radius {
                    return false;
                }
            }
        }
        true
    }
    pub(super) fn can_traverse(self, from: Vec2, to: Vec2, radius: f32) -> bool {
        let travel = diff(to, from);
        let count = (travel.length() / 0.05).ceil().max(1.) as usize;
        (1..=count).all(|i| self.can_occupy(offset(from, travel, i as f32 / count as f32), radius))
    }
    fn clear(self, from: Vec2, to: Vec2) -> bool {
        // Cross each grid boundary once, including both neighbours at a
        // corner. A diagonal crack is too narrow to see or fire through.
        let axis = |a: f32, b: f32| {
            let d = b - a;
            if d == 0. {
                return (0, f32::INFINITY, f32::INFINITY);
            }
            let step = if d > 0. { 1 } else { -1 };
            let next = if step > 0 { a.floor() + 1. } else { a.floor() };
            (step, (next - a) / d, d.abs().recip())
        };
        let (sx, mut tx, dx) = axis(from.x, to.x);
        let (sy, mut ty, dy) = axis(from.y, to.y);
        let (mut x, mut y) = (from.x.floor() as i32, from.y.floor() as i32);
        let (end_x, end_y) = (to.x.floor() as i32, to.y.floor() as i32);
        for _ in 0..=self.width + self.height {
            if self.solid(x, y) {
                return false;
            }
            if x == end_x && y == end_y {
                return true;
            }
            if x == end_x || (y != end_y && ty < tx) {
                y += sy;
                ty += dy;
            } else if y == end_y || tx < ty {
                x += sx;
                tx += dx;
            } else {
                if self.solid(x + sx, y) || self.solid(x, y + sy) {
                    return false;
                }
                x += sx;
                y += sy;
                tx += dx;
                ty += dy;
            }
        }
        false
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NoiseStimulus {
    pub position: Vec2,
    pub intensity: f32,
}

use wolf_engine::guntest_weapon::{guard_role, MAX_GUARDS as COUNT};
pub const FIRST: u64 = 301;
pub const SPAWNS: [Vec2; 4] = [
    Vec2::new(12.5, 12.5),
    Vec2::new(6.5, 14.5),
    Vec2::new(20.5, 15.5),
    Vec2::new(14.5, 22.5),
];
const POSTS: [Vec2; 12] = [
    Vec2::new(11.5, 11.5),
    Vec2::new(15.5, 11.5),
    Vec2::new(7.5, 9.5),
    Vec2::new(19.5, 9.5),
    Vec2::new(5.5, 17.5),
    Vec2::new(21.5, 17.5),
    Vec2::new(10.5, 16.5),
    Vec2::new(16.5, 16.5),
    Vec2::new(10.5, 21.5),
    Vec2::new(16.5, 21.5),
    Vec2::new(4.5, 5.5),
    Vec2::new(22.5, 5.5),
];
fn diff(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new(a.x - b.x, a.y - b.y)
}
fn offset(a: Vec2, b: Vec2, k: f32) -> Vec2 {
    Vec2::new(a.x + b.x * k, a.y + b.y * k)
}
fn unit(a: Vec2) -> Vec2 {
    let d = a.length().max(0.0001);
    Vec2::new(a.x / d, a.y / d)
}
fn dot(a: Vec2, b: Vec2) -> f32 {
    a.x * b.x + a.y * b.y
}
fn side(a: Vec2) -> Vec2 {
    Vec2::new(-a.y, a.x)
}
fn clear(grid: GridCollision<'_>, a: Vec2, b: Vec2) -> bool {
    grid.clear(a, b)
}
fn heard(grid: GridCollision<'_>, a: Vec2, n: NoiseStimulus) -> bool {
    let distance = diff(n.position, a).length();
    let reach = n.intensity * 20.;
    if distance > reach {
        return false;
    }
    let mut walls = 0;
    let mut inside = false;
    let count = (distance * 3.).ceil() as usize;
    for i in 1..count {
        let solid = !grid.can_occupy(
            offset(a, diff(n.position, a), i as f32 / count as f32),
            0.015,
        );
        if solid && !inside {
            walls += 1
        }
        inside = solid;
    }
    distance + walls as f32 * 4.5 <= reach
}
// Search the four shoulders of nearby wall ends. No per-frame allocation.
// Positions sit just far enough behind a corner to deliberately lean out.
fn shoulders(g: GridCollision<'_>, p: Vec2) -> impl Iterator<Item = Vec2> + '_ {
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    (-3..=3)
        .flat_map(move |dy| (-3..=3).map(move |dx| (x + dx, y + dy)))
        .filter(move |&(a, b)| !g.solid(a, b))
        .flat_map(move |(a, b)| {
            [(1, 0), (0, 1), (-1, 0), (0, -1)]
                .into_iter()
                .flat_map(move |(u, v)| {
                    [-1, 1].into_iter().filter_map(move |sign| {
                        if !g.solid(a + u, b + v) || g.solid(a + u + v * sign, b + v - u * sign) {
                            return None;
                        }
                        Some(Vec2::new(
                            a as f32 + 0.5 + (u + v * sign) as f32 * 0.24,
                            b as f32 + 0.5 + (v - u * sign) as f32 * 0.24,
                        ))
                    })
                })
        })
}
fn peek(grid: GridCollision<'_>, p: Vec2, t: Vec2) -> f32 {
    if clear(grid, p, t) {
        return 0.;
    }
    let right = side(unit(diff(t, p)));
    for lean in [-0.39, 0.39] {
        let eye = offset(p, right, lean);
        if grid.can_occupy(eye, 0.085) && clear(grid, p, eye) && clear(grid, eye, t) {
            return lean;
        }
    }
    0.
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agent {
    pub pos: Vec2,
    pub face: Vec2,
    pub lean: f32,
    pub stride: f32,
    pub flash: f32,
    pub reload: f32,
    pub plates: [f32; 3],
    pub health: u16,
    pub down: f32,
    pub looted: bool,
    goal: Vec2,
    waypoint: Vec2,
    memory: Option<Vec2>,
    seen: f32,
    think: f32,
    route: f32,
    track: f32,
    cooldown: f32,
    burst: u8,
    mag: u8,
    duck: f32,
    radio: f32,
    seed: u32,
    patrol: usize,
    post: Option<Vec2>,
}
impl Agent {
    fn new(i: usize) -> Self {
        let pos = SPAWNS[i % SPAWNS.len()];
        Self {
            pos,
            face: Vec2::new(0., -1.),
            lean: 0.,
            stride: 0.,
            flash: 0.,
            reload: 0.,
            plates: [19., 36., 36.],
            health: 65,
            down: 0.,
            looted: false,
            goal: pos,
            waypoint: pos,
            memory: None,
            seen: 0.,
            think: i as f32 * 0.13,
            route: 0.,
            track: 0.,
            cooldown: 0.4,
            burst: 0,
            mag: 12,
            duck: 0.,
            radio: 0.,
            seed: 771 + i as u32 * 307,
            patrol: i * 3,
            post: None,
        }
    }
    pub fn magazine(&self) -> u16 {
        u16::from(self.mag)
    }
    pub fn eye(&self) -> Vec2 {
        offset(self.pos, side(self.face), self.lean)
    }
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    fn interrupted(&self) -> bool {
        self.duck > 0. || self.reload > 0.
    }
    fn receive(&mut self, raw: u16, plate: Option<usize>) -> u16 {
        self.duck = 0.32;
        self.track = 0.;
        self.burst = 0;
        let Some(plate) = plate else {
            return raw;
        };
        let plate = &mut self.plates[plate];
        let stopped = (*plate).min(raw as f32 * 0.57);
        *plate -= stopped;
        raw.saturating_sub(stopped.round() as u16).max(1)
    }
    fn choose(
        &mut self,
        i: usize,
        g: GridCollision<'_>,
        posts: &[Agent],
        visible: bool,
        station: bool,
    ) {
        // Archive watch can react to a call across the deck without
        // abandoning the seal or the extraction corridor to chase it.
        let post = self.post;
        let local = |p: Vec2| post.is_none_or(|base| p.distance(base) <= 5.2);
        let Some(t) = self.memory else {
            if diff(self.goal, self.pos).length() < 0.45 {
                self.patrol = (self.patrol + 5) % POSTS.len();
                for _ in 0..POSTS.len() {
                    if local(POSTS[self.patrol]) && g.can_occupy(POSTS[self.patrol], 0.23) {
                        self.goal = POSTS[self.patrol];
                        break;
                    }
                    self.patrol = (self.patrol + 1) % POSTS.len();
                }
            }
            return;
        };
        let hide = self.interrupted();
        let flanking = (guard_role(i) == 1 || (!station && i == 2)) && self.seen > 1.;
        let preferred = if station {
            [7., 3., 5., 13.][guard_role(i)]
        } else {
            7.
        };
        let mut best = f32::NEG_INFINITY;
        if visible
            && !hide
            && diff(t, self.pos).length() > (if station { preferred * 0.7 } else { 3. })
            && self.lean.abs() > 0.15
        {
            self.goal = self.pos;
            return;
        }
        let flank_axis = side(unit(diff(t, self.pos)));
        let wing = if i < 4 { -1. } else { 1. };
        let nearby = shoulders(g, self.pos).take(if station { 32 } else { 0 });
        for p in POSTS
            .into_iter()
            .chain([t, self.pos])
            .chain(post)
            .chain(nearby)
        {
            if !local(p)
                || !g.can_occupy(p, 0.23)
                || posts
                    .iter()
                    .enumerate()
                    .any(|(j, a)| j != i && a.down == 0. && diff(a.goal, p).length() < 0.8)
            {
                continue;
            }
            let dist = diff(t, p).length();
            let travel = diff(p, self.pos).length();
            let exposed = clear(g, p, t);
            let cover = (!exposed && peek(g, p, t) != 0.) as u8 as f32;
            let mut score = -0.67 * travel;
            if hide {
                score += if exposed { -12. } else { 3. };
                if station && !exposed && !clear(g, self.pos, p) {
                    score -= 3.;
                }
            } else if !visible && !flanking {
                score -= dist * 1.6;
            } else {
                let lane = if i == 1 { t.x - 5. } else { t.x + 5. };
                score += cover * 9. + if exposed { 2. } else { 0. }
                    - (dist - preferred).abs() * if station { 1.18 } else { 0.56 };
                if flanking {
                    score -= if station {
                        let flank = dot(diff(p, t), flank_axis);
                        (flank - wing * 4.2).abs() * 1.15
                    } else {
                        (p.x - lane).abs() * 0.88
                    };
                }
            }
            if station && !hide {
                // Stay out of a covering partner's line to our last contact.
                for (j, b) in posts.iter().enumerate() {
                    if i == j || b.health == 0 || b.track < 0.1 || b.interrupted() {
                        continue;
                    }
                    let ray = diff(t, b.pos);
                    let v = diff(p, b.pos);
                    let k = dot(ray, v) / dot(ray, ray).max(0.01);
                    if (0.03..1.).contains(&k) && diff(v, ray * k).length() < 0.72 {
                        score -= 7.;
                    }
                }
            }
            if score > best {
                best = score;
                self.goal = p
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GuardShot {
    pub from: [f32; 3],
    pub aim: [f32; 3],
    pub damage: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Squad {
    pub shots: [Option<GuardShot>; COUNT],
    pub team: [Agent; COUNT],
    pub active: usize,
    pub patient: Condition,
    pub(super) station: Option<Site>,
    pub time: f32,
    pub cleared: bool,
    pub reports: u32,
    pub shooter: usize,
    pub fire_origin: Vec2,
    pub aim_offset: Vec2,
    last_noise: f32,
    contact: Option<(Vec2, f32)>,
}
impl Default for Squad {
    fn default() -> Self {
        Self {
            shots: [None; COUNT],
            team: std::array::from_fn(Agent::new),
            active: SPAWNS.len(),
            patient: Condition::default(),
            station: None,
            time: 0.,
            cleared: false,
            reports: 0,
            shooter: 0,
            fire_origin: Vec2::default(),
            aim_offset: Vec2::default(),
            last_noise: 0.,
            contact: None,
        }
    }
}
impl Squad {
    pub(super) fn configure_station(&mut self, site: Site) {
        self.station = Some(site);
        self.active = site.guards().len();
        for (i, a) in self.team[..self.active].iter_mut().enumerate() {
            a.pos = site.guards()[i];
            a.post = ((site == Site::Vault && i >= 4)
                || (matches!(site, Site::Mine | Site::Pit) && i >= self.active - 2))
                .then_some(a.pos);
            let i = guard_role(i);
            a.goal = a.pos;
            a.waypoint = a.pos;
            a.mag = ARMS[i].1.magazine_capacity as u8;
            let (health, plates) = match i {
                0 => (72, [19., 32., 32.]),
                1 => (48, [4., 12., 12.]),
                2 => (105, [32., 55., 55.]),
                _ => (65, [14., 24., 24.]),
            };
            a.health = health;
            a.plates = plates;
        }
    }

    pub(super) fn hit(&mut self, i: usize, amount: u16, point: [f32; 3], dir: [f32; 3]) {
        let guard = &mut self.team[i];
        let head = point[2] >= 0.77 + 0.75 * 0.72;
        let flat = Vec2::new(dir[0], dir[1]);
        let axis = flat * (1. / flat.length().max(1e-6));
        let side_offset = dot(diff(guard.eye(), Vec2::new(point[0], point[1])), side(axis)).abs();
        let facing = dot(axis, guard.face);
        let plate = if head && point[2] >= 1.405 && side_offset < 0.17 {
            Some(0)
        } else if (0.85..1.20).contains(&point[2]) && side_offset < 0.167 && facing.abs() >= 0.55 {
            Some(if facing < 0. { 1 } else { 2 })
        } else {
            None
        };
        let damage = guard.receive(
            if head {
                amount.saturating_mul(2)
            } else {
                amount
            },
            plate,
        );
        guard.health = guard.health.saturating_sub(damage);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick(
        &mut self,
        dt: f32,
        hero: Vec2,
        speed: f32,
        sprint: bool,
        sound: Option<NoiseStimulus>,
    ) {
        let grid = if let Some(site) = self.station {
            GridCollision::new(guntest_map::WIDTH, guntest_map::HEIGHT, site.grid()).unwrap()
        } else {
            GridCollision::arena()
        };
        if (!self.cleared || self.station.is_some()) && self.patient.vitality() > 0 {
            self.time += dt;
        }
        let hard = self.station.is_some();
        self.shots.fill(None);
        let mut snapshot = self.team;
        let target = offset(hero, self.aim_offset, 1.);
        let radio = self
            .contact
            .filter(|&(_, t)| self.time - t < 1.35 && self.time - t > 0.37);
        if !self.cleared || self.station.is_some() {
            self.patient.step(dt, sprint && speed > 1.);
        }
        let noise = sound.filter(|n| n.intensity > 0.85 || self.time >= self.last_noise);
        if noise.is_some() {
            self.last_noise = self.time + 0.37;
        }
        let mut standing = 0;
        for (i, a) in self.team[..self.active].iter_mut().enumerate() {
            let role = guard_role(i);
            let peers = &snapshot[..self.active];
            a.flash = (a.flash - dt).max(0.);
            let alive = a.health > 0;
            let old = a.pos;
            if !alive {
                a.down = (a.down + dt * 3.5).min(1.);
                a.flash = 0.;
            } else if self.patient.vitality() > 0 {
                standing += 1;
                a.duck = (a.duck - dt).max(0.);
                a.cooldown -= dt;
                a.radio -= dt;
                if a.reload > 0. {
                    a.reload = (a.reload - dt).max(0.);
                    if a.reload == 0. {
                        a.mag = if hard {
                            ARMS[role].1.magazine_capacity as u8
                        } else {
                            12
                        };
                    }
                }
                a.seen = (a.seen - dt).max(0.);
                if a.seen == 0. {
                    a.memory = None;
                }
                let delta = diff(target, a.eye());
                let dist = delta.length();
                let sees = dist < (if hard { 24. } else { 19. })
                    && (dist < 2.1 || dot(unit(delta), a.face) > (if hard { 0.15 } else { 0.32 }))
                    && clear(grid, a.eye(), target);
                if sees {
                    a.memory = Some(target);
                    a.seen = if hard { 9. } else { 5.4 };
                    if a.radio <= 0.
                        && a.track > 0.24
                        && self.contact.is_none_or(|(_, t)| self.time - t > 1.35)
                    {
                        self.contact = Some((target, self.time));
                        a.radio = 3.;
                    }
                } else if let Some(n) = noise.filter(|n| heard(grid, a.pos, *n)) {
                    // A sound indicates a tile, not the target's exact subcell coordinates.
                    let cell = Vec2::new(n.position.x.floor() + 0.5, n.position.y.floor() + 0.5);
                    if !hard || a.memory.is_none_or(|p| p.distance(cell) > 0.9) {
                        a.think = 0.;
                    }
                    a.memory = Some(cell);
                    a.seen = 3.8;
                } else if let Some((last, _)) = radio.filter(|_| a.seen < 1.) {
                    a.memory = Some(last);
                    a.seen = 2.8;
                    a.think = 0.;
                }
                a.think -= dt;
                if a.think <= 0. {
                    let previous = a.goal;
                    a.choose(i, grid, peers, sees, hard);
                    a.think = if hard {
                        0.23 + a.dice() * 0.20
                    } else {
                        0.55 + a.dice() * 0.33
                    };
                    if !hard || a.goal.distance(previous) > 0.15 {
                        a.route = 0.;
                    }
                }
                let goal = a.memory.unwrap_or(a.goal);
                let mut bearing = diff(goal, a.pos);
                if bearing.length() < 0.45 {
                    bearing = Vec2::new((self.time * 1.9).cos(), (self.time * 1.9).sin());
                }
                let angle = a.face.y.atan2(a.face.x);
                let change = bearing.y.atan2(bearing.x) - angle;
                let angle = angle
                    + change.sin().atan2(change.cos()).clamp(
                        -dt * if hard { 7.5 } else { 4.7 },
                        dt * if hard { 7.5 } else { 4.7 },
                    );
                a.face = Vec2::new(angle.cos(), angle.sin());
                let wanted = if a.memory.is_some()
                    && !a.interrupted()
                    && dot(a.face, unit(bearing)) > 0.95
                {
                    peek(grid, a.pos, goal)
                } else {
                    0.
                };
                a.lean += (wanted - a.lean).clamp(-dt * 1.95, dt * 1.95);
                if !grid.can_occupy(a.eye(), 0.08) || !clear(grid, a.pos, a.eye()) {
                    a.lean = 0.;
                }
                let crossing = hard
                    && peers
                        .iter()
                        .enumerate()
                        .any(|(j, b)| j != i && b.health > 0 && b.burst > 0 && b.track > 0.15);
                let changing_side =
                    hard && role == 1 && crossing && a.burst == 0 && a.cooldown > 0.;
                let hold =
                    !a.interrupted() && !changing_side && (wanted != 0. || (sees && a.burst > 0));
                if !hold && diff(a.goal, a.pos).length() > 0.21 {
                    a.route -= dt;
                    if a.route <= 0. || diff(a.waypoint, a.pos).length() < 0.08 {
                        a.route = 0.37;
                        a.waypoint = if grid.can_traverse(a.pos, a.goal, 0.23)
                            && clear(grid, a.pos, a.goal)
                        {
                            a.goal
                        } else {
                            find_navigation_path(grid, a.pos, a.goal, 0.23)
                                .ok()
                                .flatten()
                                .and_then(|p| p.first().copied())
                                .unwrap_or(a.goal)
                        };
                    }
                    let dir = unit(diff(a.waypoint, a.pos));
                    let step = dt
                        * if hard && a.memory.is_some() && !sees {
                            [2.6, 3.2, 1.9, 2.9][role]
                        } else if a.memory.is_none() {
                            0.81
                        } else if sees {
                            1.36
                        } else {
                            2.18
                        };
                    for v in [dir, side(dir), offset(Vec2::default(), side(dir), -1.)] {
                        let next = offset(a.pos, v, step);
                        if grid.can_occupy(next, 0.23)
                            && diff(next, hero).length() > 0.72
                            && peers.iter().enumerate().all(|(j, b)| {
                                j == i || b.down > 0. || diff(next, b.pos).length() > 0.65
                            })
                        {
                            a.pos = next;
                            a.stride += step * 6.;
                            break;
                        }
                    }
                }
                if a.lean != 0. && (!grid.can_occupy(a.eye(), 0.08) || !clear(grid, a.pos, a.eye()))
                {
                    a.lean = 0.;
                }
                let eye = a.eye();
                let line = diff(target, eye);
                let facing = unit(line);
                let lane_free = peers.iter().enumerate().all(|(j, b)| {
                    let v = diff(b.eye(), eye);
                    let d = dot(v, facing);
                    j == i
                        || b.down > 0.
                        || d < 0.
                        || d > line.length()
                        || dot(v, side(facing)).abs() > 0.43
                });
                let [reach, lateral, height] =
                    wolf_engine::guntest_weapon::guard_socket(role, hard);
                let muzzle =
                    eye + a.face * reach.min(line.length() * 0.68) + side(a.face) * lateral;
                if sees
                    && lane_free
                    && clear(grid, eye, muzzle)
                    && clear(grid, muzzle, target)
                    && !a.interrupted()
                    && dot(facing, a.face) > 0.987
                    && clear(grid, eye, target)
                {
                    a.track += dt;
                    if a.cooldown <= 0.
                        && a.track
                            > (if hard {
                                0.16 + 0.012 * dist
                            } else {
                                0.36 + 0.018 * dist
                            })
                    {
                        if a.burst == 0 {
                            a.burst = if hard {
                                // Staggered bursts leave a gap for breaking contact on crowded decks.
                                if self.active > 4 {
                                    a.mag.min([4, 5, 6, 2][role])
                                } else {
                                    a.mag
                                }
                            } else if dist > 10. {
                                2
                            } else {
                                3
                            };
                        }
                        a.flash = 0.084;
                        self.reports = self.reports.wrapping_add(1);
                        self.shooter = i;
                        self.fire_origin = muzzle;
                        let moving = diff(old, a.pos).length() / dt.max(0.001);
                        let cone = if hard {
                            [0.24, 0.34, 0.29, 0.19][role]
                                + 0.027 * dist
                                + speed * 0.062
                                + moving * 0.08
                        } else {
                            0.31 + 0.038 * dist + speed * 0.065 + moving * 0.085
                        };
                        let x = (a.dice() * 2. - 1.) * cone;
                        let z = 1.06 + (a.dice() * 2. - 1.) * (0.6 + cone * 0.54);
                        let aim = target + side(facing) * x;
                        self.shots[i] = Some(GuardShot {
                            from: [muzzle.x, muzzle.y, height],
                            aim: [aim.x, aim.y, z],
                            damage: (if hard { ARMS[role].2 as f32 - 2. } else { 16. })
                                + a.dice() * 8.,
                        });
                        a.burst -= 1;
                        a.mag -= 1;
                        a.cooldown = if a.burst > 0 {
                            if hard {
                                60. / ARMS[role].1.rounds_per_minute as f32
                            } else {
                                0.119
                            }
                        } else {
                            0.72 + a.dice() * 0.52
                        };
                        if hard && self.active > 4 && a.burst == 0 && a.lean.abs() > 0.15 {
                            // Retract behind the corner between bursts.
                            a.duck = 0.35 + a.dice() * 0.22;
                            a.think = 0.;
                        }
                        if a.mag == 0 {
                            a.reload = if hard {
                                ARMS[role].1.reload_seconds
                            } else {
                                2.45
                            };
                            a.burst = 0;
                            a.think = 0.;
                        }
                    }
                } else {
                    a.track = 0.;
                    a.burst = 0;
                }
            }
            // Reserve decisions immediately. Perception still uses start-of-tick poses.
            if hard {
                snapshot[i].goal = a.goal;
            }
        }
        self.cleared = standing == 0 && self.patient.vitality() > 0;
        if self.cleared && self.station.is_none() {
            self.patient.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expedition_guard_sustains_full_magazine_with_cover() {
        let mut s = Squad::default();
        s.configure_station(Site::Noon);
        for a in &mut s.team[1..] {
            a.health = 0;
        }
        let hero = Vec2::new(13.5, 3.5);
        let a = &mut s.team[0];
        a.pos = Vec2::new(13.5, 6.5);
        a.goal = a.pos;
        a.waypoint = a.pos;
        a.face = Vec2::new(0., -1.);
        a.think = 100.;
        for _ in 0..1200 {
            s.patient = Condition::default();
            s.tick(1. / 120., hero, 0., false, None);
            if s.team[0].reload > 0. {
                break;
            }
        }
        assert_eq!(s.reports, 30);
        assert_eq!(s.team[0].magazine(), 0);
        assert!(s.team[0].reload > 0.);
        let a = &mut s.team[0];
        a.pos = Vec2::new(11.5, 3.5);
        a.goal = a.pos;
        a.waypoint = a.pos;
        a.think = 100.;
        for _ in 0..500 {
            s.patient = Condition::default();
            s.tick(1. / 120., Vec2::new(9.5, 3.5), 0., false, None);
        }
        assert_eq!(s.reports, 30, "bulkhead blocks shooting");
        assert_eq!(s.team[0].magazine(), 30);
    }
    #[test]
    fn walls_dampen_steps_but_not_a_nearby_report() {
        let mut solid = [false; 64];
        solid[3 * 8 + 4] = true;
        let grid = GridCollision::new(8, 8, &solid).unwrap();
        let ear = Vec2::new(2.5, 3.5);
        let mut sound = NoiseStimulus {
            position: Vec2::new(6.5, 3.5),
            intensity: 0.32,
        };
        assert!(!clear(grid, ear, sound.position));
        assert!(!heard(grid, ear, sound));
        sound.intensity = 1.;
        assert!(heard(grid, ear, sound));
        assert_eq!(peek(grid, ear, sound.position), 0.);
        assert_eq!(peek(grid, ear, Vec2::new(2.5, 6.5)), 0.);
    }
    #[test]
    fn depleted_plate_exposes_body_and_preserves_helmet() {
        let mut drill = Squad::default();
        let protected = drill.team[0].receive(25, Some(1));
        for _ in 0..5 {
            drill.team[0].receive(25, Some(1));
        }
        assert!(drill.team[0].receive(25, Some(1)) > protected);
        assert_eq!(drill.team[0].plates, [19., 0., 36.]);
        assert_eq!(drill.team[1].plates[1], 36.);
    }

    #[test]
    fn guard_gear_does_not_cover_side_or_low_hits() {
        let mut squad = Squad::default();
        let g = &mut squad.team[0];
        g.face = Vec2::new(0., 1.);
        let eye = g.eye();
        let initial = g.plates;
        for (z, dir, worn) in [
            (1.11, [0., -1., 0.], Some(1)),
            (1.11, [0., 1., 0.], Some(2)),
            (1.11, [1., 0., 0.], None),
            (0.81, [0., -1., 0.], None),
            (1.47, [0., -1., 0.], Some(0)),
        ] {
            let mut test = squad;
            test.hit(0, 12, [eye.x, eye.y, z], dir);
            for (i, &value) in test.team[0].plates.iter().enumerate() {
                assert_eq!(value < initial[i], worn == Some(i));
            }
        }
    }

    #[test]
    fn corner_gaps_and_station_cover() {
        let mut solid = [false; 64];
        solid[3 * 8 + 3] = true;
        solid[4 * 8 + 4] = true;
        let g = GridCollision::new(8, 8, &solid).unwrap();
        assert!(!g.clear(Vec2::new(3.5, 4.5), Vec2::new(4.5, 3.5)));
        let p = Vec2::new(1.5, 3.5);
        let t = Vec2::new(6.5, 3.5);
        assert!(shoulders(g, p).any(|q| g.can_occupy(q, 0.23) && !g.clear(q, t)));
        let mut a = Agent::new(0);
        a.pos = Vec2::new(1.5, 2.5);
        a.memory = Some(t);
        a.reload = 1.;
        a.choose(0, g, &[], true, true);
        assert!(!g.clear(a.goal, t));
    }
    #[test]
    fn continuous_bore_only_updates_a_tile_and_does_not_force_a_new_route_each_tick() {
        let mut s = Squad::default();
        s.configure_station(Site::Mine);
        let noise = NoiseStimulus {
            position: Vec2::new(13.12, 2.71),
            intensity: 1.25,
        };
        s.team[0].pos = Vec2::new(9.5, 3.5);
        s.team[0].goal = s.team[0].pos;
        s.tick(1. / 120., noise.position, 0., false, Some(noise));
        assert_eq!(s.team[0].memory, Some(Vec2::new(13.5, 2.5)));
        let think = s.team[0].think;
        s.tick(1. / 120., noise.position, 0., false, Some(noise));
        assert!(s.team[0].think < think && s.team[0].track == 0.);
    }
}
