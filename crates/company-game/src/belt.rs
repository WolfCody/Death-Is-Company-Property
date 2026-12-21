// SPDX-License-Identifier: GPL-3.0-or-later
//! A ten-metre world unit, +Y ahead, +Z above. Physics runs at 120 Hz.
//! A live sortie owns a copy of the ore reserves until the dock accepts it.
use std::f32::consts::{PI, TAU};

pub type Point = [f32; 3];
pub fn offset(a: Point, b: Point, k: f32) -> Point {
    std::array::from_fn(|i| a[i] + k * b[i])
}
pub fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn length(a: Point) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: Point) -> Point {
    let d = length(a).max(0.00001);
    a.map(|x| x / d)
}
fn limit(a: Point, max: f32) -> Point {
    if length(a) > max {
        unit(a).map(|v| v * max)
    } else {
        a
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vessel {
    #[default]
    Tug,
    Cutter,
}
impl Vessel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tug => "ПТ-6",
            Self::Cutter => "СК-2",
        }
    }
    pub fn hold(self) -> u8 {
        match self {
            Self::Tug => 12,
            Self::Cutter => 6,
        }
    }
    fn speed(self) -> f32 {
        match self {
            Self::Tug => 2.32,
            Self::Cutter => 3.62,
        }
    }
    fn thrust(self) -> f32 {
        match self {
            Self::Tug => 1.6,
            Self::Cutter => 3.15,
        }
    }
}
pub const DOCK: usize = 4;
#[derive(Clone, Copy)]
pub struct Contact {
    pub name: &'static str,
    pub position: Point,
    pub radius: f32,
    pub tint: [u8; 3],
    pub mass: u8,
    pub price: i64,
}
pub const CONTACTS: [Contact; 5] = [
    Contact {
        name: "ЖЕЛЕЗО",
        position: [0., 5.8, 0.1],
        radius: 1.42,
        tint: [255, 153, 65],
        mass: 2,
        price: 48,
    },
    Contact {
        name: "ЛЁД",
        position: [-5.9, 0.2, 1.75],
        radius: 1.18,
        tint: [94, 221, 255],
        mass: 1,
        price: 32,
    },
    Contact {
        name: "КОБАЛЬТ",
        position: [5.8, 2.8, -1.62],
        radius: 1.12,
        tint: [146, 133, 255],
        mass: 3,
        price: 119,
    },
    Contact {
        name: "ПАРОМ",
        position: [5.2, -4., 1.8],
        radius: 1.64,
        tint: [255, 208, 100],
        mass: 2,
        price: 82,
    },
    Contact {
        name: "ДОК 06",
        position: [0., -7., 0.],
        radius: 1.92,
        tint: [99, 248, 205],
        mass: 0,
        price: 0,
    },
];
pub const RESERVES: [u8; 4] = [5, 6, 3, 3];
pub const BUYOUT: i64 = 320;
pub const fn price(i: usize, union: bool) -> i64 {
    if union && i == 1 {
        55
    } else {
        CONTACTS[i].price
    }
}
fn total(cargo: [u8; 4], union: bool) -> i64 {
    cargo
        .into_iter()
        .enumerate()
        .map(|(i, n)| price(i, union) * i64::from(n))
        .sum()
}
fn tonnes(cargo: [u8; 4]) -> u8 {
    cargo
        .into_iter()
        .zip(CONTACTS)
        .map(|(n, c)| n * c.mass)
        .sum()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Case {
    #[default]
    Open,
    Passenger,
    Company,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticket {
    pub cargo: [u8; 4],
    pub paid: i64,
    pub union: bool,
}
impl Ticket {
    pub fn gross(self) -> i64 {
        total(self.cargo, self.union)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Belt {
    pub left: [u8; 4],
    pub sector: u32,
    pub clues: u8,
    pub ruling: Case,
    pub ticket: Option<Ticket>,
}
impl Default for Belt {
    fn default() -> Self {
        Self {
            left: RESERVES,
            sector: 1,
            clues: 0,
            ruling: Case::Open,
            ticket: None,
        }
    }
}
impl Belt {
    pub fn ready(&self) -> bool {
        self.clues == 15 && self.ruling == Case::Open
    }
    pub(crate) fn encode(&self) -> String {
        let mut values = vec![
            self.sector.to_string(),
            self.clues.to_string(),
            (self.ruling as u8).to_string(),
        ];
        values.extend(self.left.map(|n| n.to_string()));
        if let Some(t) = self.ticket {
            values.push("1".to_owned());
            values.extend(t.cargo.map(|n| n.to_string()));
            values.push(t.paid.to_string());
            values.push(u8::from(t.union).to_string());
        } else {
            values.push("0".to_owned());
        }
        values.join(" ")
    }
    pub(crate) fn decode<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let sector = f.next()?.parse().ok()?;
        let clues = f.next()?.parse().ok()?;
        let ruling = match f.next()? {
            "0" => Case::Open,
            "1" => Case::Passenger,
            "2" => Case::Company,
            _ => return None,
        };
        if sector == 0 || clues > 15 || (ruling != Case::Open && clues != 15) {
            return None;
        }
        fn slots<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<[u8; 4]> {
            let mut a = [0; 4];
            for (v, max) in a.iter_mut().zip(RESERVES) {
                *v = f.next()?.parse().ok()?;
                if *v > max {
                    return None;
                }
            }
            Some(a)
        }
        let left = slots(f)?;
        if left == [0; 4] {
            return None;
        }
        let ticket = match f.next()? {
            "0" => None,
            "1" => {
                let cargo = slots(f)?;
                let paid = f.next()?.parse().ok()?;
                let union = match f.next()? {
                    "0" => false,
                    "1" if ruling == Case::Passenger => true,
                    _ => return None,
                };
                let t = Ticket { cargo, paid, union };
                if tonnes(cargo) > 12 || !(0..=t.gross()).contains(&paid) {
                    return None;
                }
                Some(t)
            }
            _ => return None,
        };
        Some(Self {
            left,
            sector,
            clues,
            ruling,
            ticket,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    Far,
    Aim,
    Fast,
    Empty,
    Full,
    Hot,
    Ready,
    Berth,
}

pub struct Sortie {
    pub recovery: crate::night::Recovery,
    pub(crate) run: u64,
    pub vessel: Vessel,
    pub position: Point,
    pub velocity: Point,
    pub yaw: f32,
    pub pitch: f32,
    pub target: usize,
    pub auto: bool,
    pub brake: bool,
    pub heat: f32,
    pub progress: f32,
    pub cutting: bool,
    pub flash: f32,
    pub time: f32,
    pub bump: f32,
    cooling: bool,
    cargo: [u8; 4],
    left: [u8; 4],
}
impl Sortie {
    pub(crate) fn launch(vessel: Vessel, run: u64, left: [u8; 4]) -> Self {
        Self {
            run,
            recovery: Default::default(),
            vessel,
            position: [0., -3.6, 0.],
            velocity: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            target: left.iter().position(|n| *n > 0).unwrap_or(DOCK),
            auto: false,
            brake: false,
            heat: 0.,
            progress: 0.,
            cutting: false,
            cooling: false,
            flash: 0.,
            time: 0.,
            bump: 0.,
            cargo: [0; 4],
            left,
        }
    }
    pub fn cargo(&self) -> [u8; 4] {
        self.cargo
    }
    pub fn left(&self) -> [u8; 4] {
        self.left
    }
    pub fn tonnes(&self) -> u8 {
        tonnes(self.cargo) + u8::from(self.recovery.sample.is_some())
    }
    pub fn speed(&self) -> f32 {
        length(self.velocity)
    }
    pub fn vector(&self, id: usize) -> Point {
        offset(CONTACTS[id].position, self.position, -1.)
    }
    pub fn range(&self) -> f32 {
        length(self.vector(self.target)) - CONTACTS[self.target].radius
    }
    pub fn aim(&self) -> Point {
        let (s, c) = self.yaw.sin_cos();
        let (h, v) = self.pitch.sin_cos();
        [s * v, c * v, h]
    }
    pub fn select(&mut self, id: usize) {
        if id >= CONTACTS.len() || self.target == id {
            return;
        }
        self.target = id;
        self.progress = 0.;
        self.cutting = false;
        self.auto = false;
    }
    pub fn turn(&mut self, dx: f32, dy: f32) {
        if let Some(d) = &mut self.recovery.drone {
            d.turn(dx, dy);
            return;
        }
        self.yaw = (self.yaw + dx).rem_euclid(TAU);
        self.pitch = (self.pitch - dy).clamp(-1.56, 1.56);
        self.auto = false;
    }
    pub fn lock(&self) -> Lock {
        let i = self.target;
        if i != DOCK {
            if self.left[i] == 0 {
                return Lock::Empty;
            }
            if self.tonnes() + CONTACTS[i].mass > self.vessel.hold() {
                return Lock::Full;
            }
        }
        if self.range() > 1.72 {
            return Lock::Far;
        }
        if self.speed() > 0.36 {
            return Lock::Fast;
        }
        if dot(unit(self.vector(i)), self.aim()) < 0.973 {
            return Lock::Aim;
        }
        if i == DOCK {
            return Lock::Berth;
        }
        if self.cooling {
            return Lock::Hot;
        }
        Lock::Ready
    }
    pub fn stop(&mut self) {
        self.auto = false;
        self.brake = true;
    }
    pub fn steer(&mut self) {
        self.auto = !self.auto;
        self.brake = !self.auto;
    }
    pub fn tick(&mut self, [right, forward]: [f32; 2], fire: bool) {
        let probing = self.recovery.drone.is_some();
        self.recovery.tick([right, forward]);
        if probing {
            return;
        }
        const DT: f32 = 1. / 120.;
        self.time += DT;
        self.bump = (self.bump - DT).max(0.);
        self.flash = (self.flash - DT).max(0.);
        let acc = self.vessel.thrust() * self.recovery.bus.thrust()
            / (1. + 0.038 * f32::from(self.tonnes()));
        let max = self.vessel.speed();
        if right.abs() + forward.abs() > 0.02 {
            self.auto = false;
            self.brake = false;
        }
        let approach = if self.auto {
            let [x, y, z] = self.vector(self.target);
            let dy = (x.atan2(y) - self.yaw + PI).rem_euclid(TAU) - PI;
            let dp = z.atan2(x.hypot(y)) - self.pitch;
            self.yaw += dy.clamp(-2.15 * DT, 2.15 * DT);
            self.pitch += dp.clamp(-1.55 * DT, 1.55 * DT);
            // Cap speed by stopping distance. Shed lateral drift before accelerating.
            let gap = self.range() - 1.26;
            let speed = (gap.abs() * 1.45)
                .min((1.42 * acc * gap.abs()).sqrt())
                .min(max);
            let desired = unit([x, y, z]).map(|v| v * gap.signum() * speed);
            limit(offset(desired, self.velocity, -1.), acc * DT)
        } else if self.brake {
            limit(self.velocity.map(|v| -v), acc * DT)
        } else {
            let (s, c) = self.yaw.sin_cos();
            let a = offset(self.aim().map(|v| v * forward), [c, -s, 0.], right);
            limit(a, 1.).map(|v| v * acc * DT)
        };
        self.velocity = limit(offset(self.velocity, approach, 1.), max);
        self.position = offset(self.position, self.velocity, DT);
        for c in CONTACTS {
            let away = offset(self.position, c.position, -1.);
            if length(away) < c.radius + 0.35 {
                let n = unit(away);
                self.position = offset(c.position, n, c.radius + 0.35);
                let impact = dot(n, self.velocity).min(0.);
                self.velocity = offset(self.velocity, n, -1.18 * impact);
                if impact < -0.6 {
                    self.bump = 0.7;
                }
            }
        }
        if length(self.position) > 11.6 {
            self.position = limit(self.position, 11.6);
            self.stop();
            self.velocity = [0.; 3];
            self.bump = 1.;
        }
        self.cutting = fire && self.lock() == Lock::Ready;
        if self.cutting {
            let salvage = self.target == 3;
            let rate = match (self.vessel, salvage) {
                (Vessel::Tug, true) => 1.32,
                (Vessel::Tug, false) => 0.95,
                (Vessel::Cutter, _) => 1.55,
            };
            self.progress += rate * DT;
            self.heat += DT * rate * 0.415;
            if self.progress >= 1. {
                self.left[self.target] -= 1;
                self.cargo[self.target] += 1;
                self.flash = 0.43;
                self.progress = 0.;
            }
            if self.heat >= 1. {
                self.cooling = true;
                self.cutting = false;
            }
        } else {
            self.heat = (self.heat - 0.51 * DT).max(0.);
            if self.heat < 0.22 {
                self.cooling = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drill::shift::Payroll;
    fn go(s: &mut Sortie, i: usize) {
        s.select(i);
        if !s.auto {
            s.steer();
        }
        for _ in 0..2100 {
            s.tick([0., 0.], false);
            if s.range() <= 1.43 && s.speed() < 0.1 && dot(s.aim(), unit(s.vector(i))) > 0.995 {
                return;
            }
        }
        panic!("missed {} from {:?} range {}", i, s.position, s.range())
    }
    #[test]
    fn every_pair_has_a_clear_approach() {
        for v in [Vessel::Tug, Vessel::Cutter] {
            for a in 0..=DOCK {
                for b in 0..=DOCK {
                    let mut s = Payroll::default().undock(v).unwrap();
                    go(&mut s, a);
                    go(&mut s, b);
                }
            }
        }
    }
    #[test]
    fn inertia_braking_range_alignment_and_collision() {
        let mut s = Payroll::default().undock(Vessel::Tug).unwrap();
        for _ in 0..100 {
            s.tick([0., 1.], true)
        }
        let speed = s.speed();
        assert_eq!(s.tonnes(), 0);
        s.tick([0., 0.], false);
        assert_eq!(speed, s.speed());
        s.stop();
        for _ in 0..130 {
            s.tick([0., 0.], false)
        }
        assert!(s.speed() < 0.001);
        for _ in 0..500 {
            s.tick([0., 1.], false);
            assert!(s.range() >= 0.349);
        }
        assert!(s.bump > 0. || s.range() < 0.4);
        go(&mut s, 0);
        s.turn(PI, 0.);
        assert_eq!(s.lock(), Lock::Aim);
    }
    #[test]
    fn mined_ore_is_finite_and_credited_only_at_port() {
        let mut p = Payroll::default();
        p.debt = 50;
        let mut s = p.undock(Vessel::Cutter).unwrap();
        go(&mut s, 0);
        for _ in 0..800 {
            s.tick([0., 0.], true);
        }
        assert_eq!(s.tonnes(), 6);
        assert_eq!(s.lock(), Lock::Full);
        assert!(p.moor(&s).is_none());
        go(&mut s, DOCK);
        let ticket = p.moor(&s).unwrap();
        assert_eq!(
            (ticket.gross(), ticket.paid, p.cash, p.debt),
            (144, 0, 240, 50)
        );
        assert_eq!(p.freight.count(6), 3);
        let quote = p
            .waybill(crate::drill::shift::freight::Order::Clear)
            .unwrap();
        assert!(p.dispatch(quote));
        assert_eq!((quote.debt, p.cash, p.debt), (50, 334, 0));
        let mut p = Payroll::decode(&p.encode()).unwrap();
        assert!(p.moor(&s).is_none());
        assert_eq!(p.belt.left, [2, 6, 3, 3]);
        assert_eq!(p.belt.ticket, Some(ticket));
        assert!(!p.file_case(Case::Company));
    }
    #[test]
    fn old_ledger_opens_without_a_second_advance() {
        let p = Payroll::default();
        let old = p
            .encode()
            .lines()
            .take(4)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON5", 1);
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        assert!(Payroll::decode(&p.encode().replace("5 6 3 3", "9 6 3 3")).is_none());
    }
    #[test]
    fn cutter_needs_a_cooling_interval_and_cannot_mine_while_moving_fast() {
        let mut s = Payroll::default().undock(Vessel::Tug).unwrap();
        go(&mut s, 1);
        for _ in 0..320 {
            s.tick([0., 0.], true);
        }
        assert_eq!(s.lock(), Lock::Hot);
        let load = s.cargo();
        for _ in 0..60 {
            s.tick([0., 0.], true);
        }
        assert_eq!(s.cargo(), load);
        for _ in 0..200 {
            s.tick([0., 0.], false);
        }
        assert_eq!(s.lock(), Lock::Ready);
        for _ in 0..38 {
            s.tick([1., 0.], false);
        }
        assert_eq!(s.lock(), Lock::Fast);
        assert!(!s.auto);
    }

    #[test]
    fn four_clues_and_choice_survive_a_new_sector() {
        let mut p = Payroll::default();
        for id in [2, 1, 0, 3] {
            let mut s = p.undock(Vessel::Tug).unwrap();
            go(&mut s, id);
            for _ in 0..2100 {
                s.tick([0., 0.], true);
            }
            assert_eq!(s.lock(), Lock::Empty);
            go(&mut s, DOCK);
            p.moor(&s).unwrap();
            p = Payroll::decode(&p.encode()).unwrap();
        }
        assert_eq!(p.belt.sector, 2);
        assert!(p.belt.ready());
        let mut copy = p.clone();
        assert!(p.file_case(Case::Company));
        assert!(!p.file_case(Case::Passenger));
        assert!(copy.file_case(Case::Passenger));
        assert_eq!(p.cash, copy.cash + BUYOUT);
        assert_eq!(Payroll::decode(&copy.encode()), Some(copy));
    }
}
