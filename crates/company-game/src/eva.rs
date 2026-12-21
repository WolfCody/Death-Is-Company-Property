// SPDX-License-Identifier: GPL-3.0-or-later
//! Free flight between the PT-6 and an unpressurised hull. Coordinates in metres.
//! Forward is +Y, starboard +X, dorsal +Z. Rendering consumes the same plan.
#[path = "eva_salvage.rs"]
mod salvage;
pub use salvage::{cassette, Cassette, Rig, ICE_AIR, RACK_A, RACK_B};
use std::sync::OnceLock;
use wolf_engine::noon::Site;
pub type Point = [f32; 3];
pub const TUG: Point = [0., -5., 0.];
const LOW: Point = [-26., -16., -15.];
const HIGH: Point = [26., 40., 16.];
pub fn diff(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn length(v: Point) -> f32 {
    dot(v, v).sqrt()
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: Point, b: Point, s: f32) -> Point {
    std::array::from_fn(|i| a[i] + s * b[i])
}
fn limit(v: Point, top: f32) -> Point {
    let m = length(v);
    if m <= top {
        v
    } else {
        v.map(|x| x * top / m)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Berth(usize),
    Spine,
    Tank,
    Container,
    Fin,
    Array,
    Dish,
    Rack(usize),
    Rock,
    Mast,
    Tug,
    Engine,
}
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub center: Point,
    pub half: Point,
    /// A round pressure vessel runs along this axis. Other solids use a box.
    pub axis: Option<usize>,
    pub kind: Kind,
}
impl Part {
    fn contains(self, p: Point, margin: f32) -> bool {
        let q = diff(p, self.center);
        if let Some(a) = self.axis {
            let b = (a + 1) % 3;
            let c = (a + 2) % 3;
            q[a].abs() < self.half[a] + margin
                && q[b] * q[b] + q[c] * q[c] < (self.half[b] + margin).powi(2)
        } else {
            (0..3).all(|j| q[j].abs() < self.half[j] + margin)
        }
    }
}
pub struct Plan {
    pub doors: [Point; 3],
    pub racks: [Point; 2],
    pub parts: Vec<Part>,
    pub tint: [u8; 3],
    pub title: &'static str,
}
pub fn plan(site: Site) -> &'static Plan {
    static PLANS: [OnceLock<Plan>; Site::ALL.len()] = [const { OnceLock::new() }; Site::ALL.len()];
    PLANS[site.index()].get_or_init(|| Plan::new(site))
}
impl Plan {
    fn tube(&mut self, kind: Kind, center: Point, axis: usize, r: f32, half_len: f32) {
        let mut half = [r; 3];
        half[axis] = half_len;
        self.parts.push(Part {
            center,
            half,
            axis: Some(axis),
            kind,
        })
    }
    fn slab(&mut self, kind: Kind, center: Point, half: Point) {
        self.parts.push(Part {
            center,
            half,
            axis: None,
            kind,
        })
    }
    fn new(site: Site) -> Self {
        use Kind::*;
        let (title, tint, doors) = match site {
            Site::Noon => (
                "ПОЛДЕНЬ",
                [235, 129, 51],
                [[-9., 19., -1.], [0., 16., 1.], [9., 21., 2.]],
            ),
            Site::Cargo => (
                "СКЛАД 06",
                [248, 165, 47],
                [[-11., 16., 2.], [0., 20., 0.], [11., 18., -2.]],
            ),
            Site::Repair => (
                "РЕМДОК",
                [55, 204, 176],
                [[-10., 16., -2.], [0., 23., 3.], [10., 16., -2.]],
            ),
            Site::Ferry => (
                "ПАРОМ",
                [90, 184, 253],
                [[-8., 20., 1.], [0., 15., -1.], [8., 20., 1.]],
            ),
            Site::Tanker => (
                "ТАНКЕР",
                [241, 80, 36],
                [[-9., 16., -2.], [0., 21., 2.], [9., 16., -2.]],
            ),
            Site::Relay => (
                "РЕТРАНСЛЯТОР",
                [170, 126, 255],
                [[-8., 21., 3.], [0., 16., -2.], [8., 21., 3.]],
            ),
            Site::Vault => (
                "АРХИВ 17",
                [240, 79, 83],
                [[-9., 19., 1.], [0., 17., -3.], [9., 19., 1.]],
            ),
            Site::Mine => (
                "ЖИЛА 12",
                [50, 196, 255],
                [[-10., 17., -2.], [0., 21., 2.], [10., 18., -1.]],
            ),
            Site::Pit => (
                "РАЗЛОМ",
                [255, 100, 32],
                [[-9., 20., 3.], [0., 15., 0.], [9., 19., -3.]],
            ),
        };
        let mut p = Self {
            doors,
            racks: salvage::racks(site, doors),
            tint,
            title,
            parts: Vec::with_capacity(32),
        };
        for (i, [x, y, z]) in p.racks.into_iter().enumerate() {
            p.slab(Rack(i), [x, y + 0.5, z], [1.03, 0.5, 0.97]);
            let end = doors[i * 2][1] + 1.6;
            p.tube(Mast, [x, (y + end) * 0.5, z], 1, 0.25, (end - y) * 0.5);
            p.tube(Mast, [x - x.signum() * 1.58, end, z], 0, 0.24, 1.58);
        }
        p.tube(Tug, [0., -9., 0.], 1, 2.85, 4.);
        for s in [-1., 1.] {
            p.tube(Engine, [s * 3.5, -9.8, -0.45], 1, 1.22, 3.);
            p.slab(Fin, [s * 3.45, -10.7, 1.28], [0.22, 1.9, 1.59]);
        }
        for (i, [x, y, z]) in doors.into_iter().enumerate() {
            let r = if i == 1 { 3.28 } else { 2.56 };
            p.tube(Berth(i), [x, (y + 30.) * 0.5, z], 1, r, (30. - y) * 0.5);
            p.tube(Mast, [x, 27., z * 0.5], 2, 1.16, 1.5 + z.abs() * 0.5);
        }
        p.tube(Spine, [0., 27., 0.], 0, 2.28, doors[2][0] + 1.5);
        for s in [-1., 1.] {
            match site {
                Site::Noon => {
                    p.slab(Array, [s * 16., 25., 2.], [4.6, 0.21, 2.18]);
                    p.tube(Mast, [s * 11.7, 26., 1.5], 1, 0.4, 1.85);
                    p.tube(Tank, [s * 4.3, 24., -1.], 2, 1.28, 4.6);
                }
                Site::Cargo => {
                    for i in 0..3 {
                        for k in 0..3 {
                            p.slab(
                                Container,
                                [s * (4.72 + i as f32 * 1.9), 24.5, k as f32 * 2.42 - 2.42],
                                [0.87, 4., 1.12],
                            );
                        }
                    }
                    p.tube(Mast, [s * 13.6, 26., 0.], 2, 0.42, 5.0);
                }
                Site::Repair => {
                    p.tube(Spine, [s * 10., 24., 3.], 2, 1.02, 5.35);
                    p.slab(Fin, [s * 10., 19., 8.], [0.86, 6.2, 0.55]);
                    p.slab(Array, [s * 14.1, 26., 3.6], [3.36, 0.35, 1.46]);
                }
                Site::Ferry => {
                    p.tube(Engine, [s * 4.6, 24.5, -1.35], 1, 1.36, 6.);
                    p.slab(Fin, [s * 12., 26., 1.], [2.15, 3.24, 0.31]);
                    p.slab(Fin, [s * 14., 26., 2.72], [0.24, 3., 1.93]);
                    p.tube(Tank, [s * 2.1, 25., 2.2], 1, 1.25, 7.);
                }
                Site::Tanker => {
                    for i in 0..3 {
                        p.tube(
                            Tank,
                            [s * (4.6 + i as f32 * 4.22), 23., 1.86],
                            1,
                            1.94,
                            5.46,
                        );
                    }
                    p.tube(Mast, [s * 11.5, 27., 1.], 0, 0.51, 3.1);
                }
                Site::Relay => {
                    p.slab(Array, [s * 14.7, 24., 2.3], [4.84, 0.18, 3.93]);
                    p.tube(Mast, [s * 7.97, 24., 6.4], 2, 0.19, 4.84);
                    p.tube(Tank, [s * 4.6, 24., 0.], 2, 1.15, 3.3);
                }
                Site::Vault => {
                    for i in 0..3 {
                        p.slab(
                            Fin,
                            [s * (4.35 + i as f32 * 1.15), 23.5, 0.],
                            [0.45, 4.4, 6.3 - i as f32 * 0.87],
                        );
                    }
                    p.tube(Tank, [s * 11.8, 26., 0.], 2, 1.44, 4.15);
                }
                Site::Mine | Site::Pit => {
                    p.tube(Rock, [s * 10., 29., 0.], 1, 7.4, 5.5);
                    p.tube(
                        Rock,
                        [s * 5.9, 26., if site == Site::Pit { -3.9 } else { 3.9 }],
                        1,
                        4.5,
                        2.5,
                    );
                    p.tube(Mast, [s * 6.2, 21., 0.], 2, 0.57, 6.7);
                    p.slab(Fin, [s * 7.2, 22.7, 6.23], [3., 1.98, 0.39]);
                }
            }
        }
        if site == Site::Relay {
            // Include the reflector and the feed cage in suit clearance.
            p.tube(Dish, [0., 22.2, 7.4], 1, 3.48, 1.8);
        }
        if matches!(site, Site::Noon | Site::Vault | Site::Relay | Site::Repair) {
            p.tube(Mast, [0., 26., 5.8], 2, 0.64, 5.3);
            p.tube(Tank, [0., 26., 6.8], 2, 2.1, 1.66);
        }
        p
    }
    pub fn blocked(&self, p: Point) -> bool {
        self.parts.iter().any(|b| b.contains(p, 0.55))
    }
    fn clear(&self, a: Point, b: Point) -> bool {
        let delta = diff(b, a);
        let n = (length(delta) * 3.).ceil() as usize;
        (1..=n).all(|i| !self.blocked(add(a, delta, i as f32 / n as f32)))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub strafe: f32,
    pub forward: f32,
    pub lift: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub brake: bool,
    pub cut: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Scan,
    Next,
    Approach,
    Salvage,
    Use,
    Home,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Unknown,
    Crushed,
    Vacuum,
    Green,
    Home,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Enter(usize),
    Dock,
}
#[derive(Clone, Debug)]
pub struct Eva {
    pub site: Site,
    pub position: Point,
    pub velocity: Point,
    pub yaw: f32,
    pub pitch: f32,
    pub selected: usize,
    pub returning: bool,
    pub pulse: f32,
    pub cycle: f32,
    pub assist: bool,
    pub brake: bool,
    pub blocked: bool,
    pub thrust: f32,
    pub age: f32,
    pub rig: Rig,
    before_rack: usize,
    open: usize,
    known: u8,
    via: Vec<Point>,
}
impl Eva {
    pub fn launch(site: Site, serial: u64) -> Self {
        let open = ([2, 2, 0, 0, 2, 1, 2, 0, 2][site.index()] + (serial % 3) as usize) % 3;
        Self {
            site,
            position: [-4.2, 0., 3.],
            velocity: [0.; 3],
            yaw: 0.22,
            pitch: -0.16,
            selected: 1,
            returning: false,
            pulse: 0.,
            cycle: 0.,
            assist: false,
            brake: false,
            blocked: false,
            thrust: 0.,
            age: 0.,
            rig: Rig::default(),
            before_rack: 1,
            open,
            known: 0,
            via: Vec::new(),
        }
    }
    pub fn outbound_from(site: Site, entry: usize) -> Self {
        let mut e = Self::launch(site, 0);
        e.open = entry;
        e.known = 1 << entry;
        e.position = e.standoff(entry);
        let [x, y, z] = diff(TUG, e.position);
        e.yaw = x.atan2(y);
        e.pitch = z.atan2(x.hypot(y));
        e.returning = true;
        e.selected = 3;
        e
    }
    pub fn target(&self, i: usize) -> Point {
        let plan = plan(self.site);
        match i {
            0..=2 => plan.doors[i],
            RACK_A | RACK_B => plan.racks[i - RACK_A],
            _ => TUG,
        }
    }
    pub fn standoff(&self, i: usize) -> Point {
        let mut p = self.target(i);
        p[1] += if i == 3 { 2.55 } else { -2.55 };
        p
    }
    pub fn distance(&self, i: usize) -> f32 {
        length(diff(self.target(i), self.position))
    }
    pub fn previous_home(&self) -> bool {
        self.before_rack == 3
    }
    pub fn speed(&self) -> f32 {
        length(self.velocity)
    }
    pub fn status(&self, i: usize) -> Status {
        if i > 3 {
            Status::Unknown
        } else if i == 3 {
            Status::Home
        } else if self.known & (1 << i) == 0 {
            Status::Unknown
        } else {
            self.hatches()[i]
        }
    }
    /// Actual metalwork is visible before the transponder confirms pressure.
    pub fn hatches(&self) -> [Status; 3] {
        std::array::from_fn(|i| {
            if i == self.open {
                Status::Green
            } else if (i + 1) % 3 == self.open {
                Status::Vacuum
            } else {
                Status::Crushed
            }
        })
    }
    pub fn ready(&self) -> bool {
        let i = self.selected;
        let [x, y, z] = diff(self.target(i), self.position);
        self.speed() < 0.86
            && x * x + z * z < 2.25
            && y.abs() < 3.45
            && (if i == 3 { y < 0. } else { y > 0. })
            && matches!(self.status(i), Status::Green | Status::Home)
    }
    fn sense(&mut self, range: f32) {
        for i in 0..3 {
            let v = diff(self.target(i), self.position);
            if v[1] > 0.
                && length(v) < range
                && plan(self.site).clear(self.position, self.standoff(i))
            {
                self.known |= 1 << i;
            }
        }
    }
    pub fn command(&mut self, c: Command) {
        if self.cycle > 0. {
            return;
        }
        if matches!(c, Command::Next | Command::Home | Command::Salvage) {
            self.rig.active = false;
        }
        match c {
            Command::Salvage => {
                if self.rack().is_some() {
                    self.selected = self.before_rack;
                } else {
                    self.before_rack = self.selected;
                    self.selected = if self.rig.removed(0) && !self.rig.removed(1) {
                        RACK_B
                    } else {
                        RACK_A
                    };
                }
                self.assist = false;
                self.blocked = false;
            }
            Command::Next if self.rack().is_some() => {
                self.selected = if self.selected == RACK_A {
                    RACK_B
                } else {
                    RACK_A
                };
                self.assist = false;
                self.blocked = false;
            }
            Command::Scan => {
                self.pulse = 1.65;
                self.sense(10.5);
                if self.selected < 3
                    && self.distance(self.selected) < 5.8
                    && matches!(self.status(self.selected), Status::Crushed | Status::Vacuum)
                    && plan(self.site).clear(self.position, self.standoff(self.selected))
                {
                    self.known |= 1 << self.open;
                }
            }
            Command::Use if self.ready() => {
                self.cycle = 0.001;
                self.assist = false;
                self.velocity = [0.; 3];
            }
            Command::Use => {}
            Command::Next if !self.returning => {
                self.selected = if self.selected >= 2 {
                    0
                } else {
                    self.selected + 1
                };
                self.assist = false;
                self.blocked = false;
            }
            Command::Next => {}
            Command::Home => {
                self.selected = 3;
                self.assist = false;
                self.command(Command::Approach);
            }
            Command::Approach => {
                self.assist = !self.assist;
                self.blocked = false;
                self.via.clear();
                // Back off before crossing between pressure collars. Never cut through a module.
                if self.assist {
                    let a = self.position;
                    let b = self.standoff(self.selected);
                    let hull = plan(self.site);
                    // A rack and the adjacent collar are only 3.95 m apart.
                    // A diagonal can graze a rack corner between clearance
                    // samples, especially with per-axis collision resolution.
                    if !hull.clear(a, b) || (a[1] > 11. && (b[0] - a[0]).abs() > 3.) {
                        let first = [a[0], 9., a[2]];
                        let second = [b[0], 9., b[2]];
                        if hull.clear(a, first)
                            && hull.clear(first, second)
                            && hull.clear(second, b)
                        {
                            // Reverse stack, with a wide turn clear of the bow.
                            self.via.extend([second, first]);
                        } else {
                            self.blocked = true;
                            self.assist = false;
                        }
                    }
                }
            }
        }
    }
    pub fn step(&mut self, input: Input, dt: f32) -> Option<Transition> {
        if !dt.is_finite() || dt <= 0. {
            return None;
        }
        let dt = dt.min(0.05);
        self.age += dt;
        self.pulse = (self.pulse - dt).max(0.);
        if self.cycle > 0. {
            self.cycle += dt;
            return (self.cycle >= 1.2).then_some(if self.selected == 3 {
                Transition::Dock
            } else {
                Transition::Enter(self.selected)
            });
        }
        let axis = |x: f32| if x.is_finite() { x.clamp(-1., 1.) } else { 0. };
        self.yaw = (self.yaw + axis(input.yaw)).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + axis(input.pitch)).clamp(-1.47, 1.47);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let side = axis(input.strafe);
        let f = axis(input.forward);
        let acc = limit(
            [
                side * cy + f * sy * cp,
                -side * sy + f * cy * cp,
                f * sp + axis(input.lift),
            ],
            1.,
        );
        self.thrust = length(acc);
        self.brake = input.brake;
        if self.thrust > 0.03 || self.brake {
            self.assist = false;
            self.blocked = false;
        }
        if self.assist {
            if self
                .via
                .last()
                .is_some_and(|v| length(diff(*v, self.position)) < 0.35)
            {
                self.via.pop();
            }
            let target = self
                .via
                .last()
                .copied()
                .unwrap_or_else(|| self.standoff(self.selected));
            let delta = diff(target, self.position);
            let desired = limit(delta.map(|x| x * 2.45), 6.4);
            let accel = limit(diff(desired, self.velocity), 12. * dt);
            self.velocity = add(self.velocity, accel, 1.);
            self.thrust = (length(accel) / dt / 12.).min(1.);
            let [x, y, z] = diff(self.target(self.selected), self.position);
            let angle = x.atan2(y) - self.yaw;
            self.yaw += angle.sin().atan2(angle.cos()).clamp(-dt * 3.4, dt * 3.4);
            self.pitch += (z.atan2(x.hypot(y)) - self.pitch).clamp(-dt * 2.1, dt * 2.1);
            if length(delta) < 0.10 && self.speed() < 0.35 {
                self.velocity = [0.; 3];
                self.assist = false;
            }
        } else {
            self.velocity = if input.brake {
                self.velocity.map(|x| x * (1. - dt * 10.))
            } else {
                limit(
                    add(self.velocity, acc, dt * 7.6).map(|x| x * (1. - dt * 0.12)),
                    8.,
                )
            };
        }
        let previous = self.position;
        let mut contact = false;
        for a in 0..3 {
            let mut p = self.position;
            p[a] += self.velocity[a] * dt;
            if p[a] < LOW[a] || p[a] > HIGH[a] || plan(self.site).blocked(p) {
                self.velocity[a] = 0.;
                contact = true;
            } else {
                self.position = p;
            }
        }
        if contact {
            self.blocked = true;
            self.assist = false;
        }
        self.sense(5.8);
        // Latch only when entering the approach bubble, so a deliberate
        // target change during a slow drift is not immediately undone.
        if !self.assist && self.selected != 3 {
            let targets = if self.rack().is_some() {
                RACK_A..RACK_B + 1
            } else {
                0..3
            };
            for i in targets {
                if self.distance(i) < 3.8 && length(diff(self.target(i), previous)) >= 3.8 {
                    self.selected = i;
                }
            }
        }
        self.cut_step(input.cut, dt);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        drill::{
            shift::{Action, Payroll},
            DrillInput,
        },
        story::Flight,
    };
    fn fly(e: &mut Eva) {
        e.command(Command::Approach);
        for _ in 0..1600 {
            e.step(Input::default(), 1. / 120.);
            if !e.assist {
                break;
            }
        }
        assert!(
            e.distance(e.selected) < 3.2,
            "{:?} port {} at {:?} blocked {}",
            e.site,
            e.selected,
            e.position,
            e.blocked
        );
    }
    #[test]
    fn all_geometry_permits_each_search_and_return() {
        for s in Site::ALL {
            for i in 0..3 {
                for j in 0..3 {
                    let mut e = Eva::launch(s, i);
                    assert_eq!(e.status(j), Status::Unknown);
                    e.selected = j;
                    fly(&mut e);
                    assert_eq!(e.ready(), j == e.open);
                    if j != e.open {
                        e.command(Command::Use);
                        assert_eq!(e.cycle, 0.);
                        e.selected = e.open;
                        fly(&mut e);
                    }
                    assert!(e.ready());
                    let mut r = Eva::outbound_from(s, e.open);
                    assert_eq!(r.hatches(), e.hatches());
                    assert_eq!(r.status(e.open), Status::Green);
                    fly(&mut r);
                    assert!(r.ready());
                }
            }
        }
    }
    #[test]
    fn scan_requires_proximity_to_read_the_pressure_bus() {
        let mut e = Eva::launch(Site::Noon, 0);
        e.command(Command::Scan);
        assert_eq!(e.known, 0);
        fly(&mut e);
        assert!(!e.ready());
        assert_eq!(e.status(2), Status::Unknown);
        e.command(Command::Scan);
        assert_eq!(e.status(2), Status::Green);
        e.command(Command::Next);
        fly(&mut e);
        assert!(e.ready());
    }
    #[test]
    fn dish_and_tug_are_solid_from_the_back() {
        let hull = plan(Site::Relay);
        assert!(hull.blocked([3., 22.7, 7.4]));
        assert!(hull.blocked([0., -12., 0.]));
        assert!(!hull.blocked([0., -14., 0.]));
    }
    #[test]
    fn manual_drift_into_a_green_lock_still_requires_braking_and_consent() {
        let mut e = Eva::launch(Site::Ferry, 0);
        e.position = [-8., 14., 1.];
        e.velocity = [0., 4., 0.];
        e.step(
            Input {
                forward: 0.12,
                ..Default::default()
            },
            0.01,
        );
        for _ in 0..75 {
            e.step(Input::default(), 0.01);
        }
        assert_eq!(e.status(0), Status::Green);
        assert!(!e.ready());
        e.command(Command::Use);
        assert_eq!(e.cycle, 0.);
        for _ in 0..60 {
            e.step(
                Input {
                    brake: true,
                    ..Default::default()
                },
                0.01,
            );
        }
        assert!(e.ready());
        e.command(Command::Use);
        for _ in 0..119 {
            assert_eq!(e.step(Input::default(), 0.01), None);
        }
        assert_eq!(e.step(Input::default(), 0.01), Some(Transition::Enter(0)));
    }
    #[test]
    fn coast_brake_and_wall_contact() {
        let mut e = Eva::launch(Site::Noon, 0);
        e.position = [0.; 3];
        e.yaw = 0.;
        e.pitch = 0.;
        let go = Input {
            forward: 1.,
            ..Input::default()
        };
        for _ in 0..100 {
            e.step(go, 0.01);
        }
        let speed = e.speed();
        e.step(Input::default(), 0.01);
        assert!(e.speed() > speed * 0.98);
        for _ in 0..65 {
            e.step(
                Input {
                    brake: true,
                    ..Input::default()
                },
                0.01,
            );
        }
        assert!(e.speed() < 0.02);
        for _ in 0..700 {
            e.step(go, 0.01);
        }
        assert!(e.position[1] < 16. && e.position[1] > 15.);
        assert!(e.blocked);
    }
    #[test]
    fn two_airlocks_one_receipt() {
        let mut p = Payroll::default();
        let mut d = p.deploy(Flight::Ferry, None).unwrap();
        assert!(d.action().is_none());
        let travel = |d: &mut crate::drill::Drill| {
            d.eva_command(Command::Approach);
            for _ in 0..900 {
                d.eva_step(Input::default(), 0.01);
            }
            assert!(d.eva().unwrap().ready());
            d.eva_command(Command::Use);
            for _ in 0..130 {
                d.eva_step(Input::default(), 0.01);
            }
        };
        d.eva_command(Command::Next);
        d.eva_command(Command::Next);
        travel(&mut d);
        assert_eq!(d.action(), Some(Action::Dock));
        assert!(d.air().unwrap().left < 110.);
        d.interact();
        assert!(d.eva().unwrap().returning);
        assert!(p.settle(&d).is_none());
        travel(&mut d);
        assert!(!p.settle(&d).unwrap().lost);
        assert!(p.settle(&d).is_none());
    }
    #[test]
    fn outside_is_not_the_lock_and_enemies_are_asleep() {
        let mut p = Payroll::default();
        let mut d = p.deploy(Flight::Mine, None).unwrap();
        for _ in 0..3800 {
            d.step(
                DrillInput {
                    fire: true,
                    ..Default::default()
                },
                0.05,
            );
            d.eva_step(Input::default(), 0.05);
        }
        assert_eq!(d.elapsed(), 0.);
        assert_eq!(d.health(), 0);
        assert!(p.settle(&d).unwrap().lost);
    }
}
