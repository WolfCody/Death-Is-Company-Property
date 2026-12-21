// SPDX-License-Identifier: GPL-3.0-or-later
//! Cold freight on the Meloch. Everything aboard the probe is speculative
//! until it reaches the airlock, then the ship must still dock.
use crate::belt::{Sortie, CONTACTS};
use std::f32::consts::TAU;

pub const FERRY: usize = 3;
pub const REELS: u8 = 8;
pub const BUYOUT: i64 = 600;
pub const DOOR: f32 = 7.3;
pub const TECH: f32 = 4.;
pub const RACK: f32 = 10.6;
pub const PHONE: f32 = 14.6;
pub const CAP: usize = 3;
pub const LABELS: [&str; 3] = ["СЕРДЦЕ", "ЛЁГКОЕ", "ПОЧКА"];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Line {
    #[default]
    Pending,
    Public,
    Sold,
    Cabin,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub kind: usize,
    pub quality: u8,
}
impl Sample {
    pub fn name(self) -> &'static str {
        LABELS[self.kind]
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Market {
    pub stock: [Option<Sample>; CAP],
    pub calls: u8,
    pub helped: u16,
    pub vouchers: u16,
    pub line: Line,
    pub cells: u8,
    pub shift: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    Exchange,
    Clinic,
    Strip,
}
impl Market {
    pub fn ask(&self, next: bool) -> usize {
        (self.shift.wrapping_add(u32::from(next)) % 3) as usize
    }
    pub fn bid(&self, kind: usize) -> i64 {
        let opening = [164, 139, 118][kind];
        let wave = [0, 37, -20, 53, -28, 8, 23];
        opening
            + wave[(self.shift as usize % 7 + kind * 3) % 7]
            + if self.line == Line::Sold { 25 } else { 0 }
    }
    pub fn payout(&self, slot: usize, deal: Deal) -> Option<i64> {
        let s = self.stock.get(slot).copied().flatten()?;
        match deal {
            Deal::Exchange if s.quality > 0 => Some(self.bid(s.kind) * i64::from(s.quality) / 100),
            Deal::Clinic if s.kind == self.ask(false) && s.quality >= 55 => {
                Some(if self.line == Line::Public { 155 } else { 95 })
            }
            Deal::Strip => Some(if self.cells < 3 { 0 } else { 35 }),
            _ => None,
        }
    }
    pub fn can_sign(&self, line: Line) -> bool {
        self.calls == REELS
            && self.line == Line::Pending
            && line != Line::Pending
            && (line != Line::Public || self.helped >= 2)
    }
    pub(crate) fn advance(&mut self) {
        self.shift = self.shift.wrapping_add(1);
        for s in self.stock.iter_mut().flatten() {
            s.quality = s.quality.saturating_sub(12);
        }
    }
    pub(crate) fn receive(&mut self, trip: &Recovery) {
        self.advance();
        if let Some(s) = trip.sample {
            if let Some(slot) = self.stock.iter_mut().find(|v| v.is_none()) {
                *slot = Some(s);
            }
        }
        if trip.tape {
            self.calls = (self.calls + 1).min(REELS);
        }
    }
    pub(crate) fn encode(&self) -> String {
        let packs = self
            .stock
            .map(|x| x.map_or(0, |s| 1 + 101 * s.kind + usize::from(s.quality)));
        format!(
            "{} {} {} {} {} {} {} {} {}",
            self.shift,
            self.calls,
            self.helped,
            self.vouchers,
            self.line as u8,
            self.cells,
            packs[0],
            packs[1],
            packs[2]
        )
    }
    pub(crate) fn decode<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let shift = f.next()?.parse().ok()?;
        let calls = f.next()?.parse().ok()?;
        let helped = f.next()?.parse::<u16>().ok()?;
        let vouchers = f.next()?.parse::<u16>().ok()?;
        if vouchers > helped / 2 {
            return None;
        }
        let line = match f.next()? {
            "0" => Line::Pending,
            "1" => Line::Public,
            "2" => Line::Sold,
            "3" => Line::Cabin,
            _ => return None,
        };
        let cells = f.next()?.parse().ok()?;
        if cells > 3
            || calls > REELS
            || (line != Line::Pending && calls != REELS)
            || (line == Line::Public && helped < 2)
        {
            return None;
        }
        let mut stock = [None; CAP];
        for s in &mut stock {
            let pack = f.next()?.parse::<usize>().ok()?;
            if pack > 101 * LABELS.len() {
                return None;
            }
            if pack > 0 {
                *s = Some(Sample {
                    kind: (pack - 1) / 101,
                    quality: ((pack - 1) % 101) as u8,
                });
            }
        }
        Some(Self {
            stock,
            shift,
            calls,
            helped,
            vouchers,
            line,
            cells,
        })
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Bus {
    #[default]
    Drive,
    Cold,
    Quiet,
}
impl Bus {
    pub fn next(self) -> Self {
        match self {
            Self::Drive => Self::Cold,
            Self::Cold => Self::Quiet,
            Self::Quiet => Self::Drive,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Drive => "ТЯГА",
            Self::Cold => "ХОЛОД",
            Self::Quiet => "ТИШИНА",
        }
    }
    pub(crate) fn thrust(self) -> f32 {
        match self {
            Self::Drive => 1.,
            Self::Cold => 0.66,
            Self::Quiet => 0.53,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station {
    Hatch,
    Fuse,
    Valve,
    Gate,
    Pod(usize),
    Phone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Switch,
    Scanned,
    Found,
    Returned,
    Lost,
    Shock,
    Blocked,
}
#[derive(Debug)]
pub struct Drone {
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub charge: f32,
    pub noise: f32,
    pub sealed: bool,
    pub fuse: bool,
    pub open: bool,
    pub scanned: bool,
    pub samples: [Sample; 2],
    pub picked: Option<usize>,
    pub tape: bool,
    pub shock: f32,
    pub elapsed: f32,
    pub returning: bool,
    pub capacity: f32,
}
impl Drone {
    fn new(shift: u32, cells: u8) -> Self {
        let k = shift.wrapping_add(1) as usize % 3;
        let swap = (shift.wrapping_mul(13) % 7 > 2) as usize;
        let samples = std::array::from_fn(|i| Sample {
            kind: (k + (i ^ swap)) % 3,
            quality: 100 - ((shift % 4) as u8 * 7 + i as u8 * 13) % 26,
        });
        Self {
            x: 0.,
            y: 1.2,
            yaw: 0.,
            pitch: 0.,
            returning: false,
            capacity: 100. + 20. * f32::from(cells),
            charge: 100. + f32::from(cells) * 20.,
            noise: 0.,
            sealed: false,
            fuse: false,
            open: false,
            scanned: false,
            samples,
            picked: None,
            tape: false,
            shock: 0.,
            elapsed: 0.,
        }
    }
    pub fn station(&self) -> Option<Station> {
        // At the aisle centre prefer A unless the camera looks to starboard.
        // Sub-pixel stick drift after a strafe must not silently swap the target.
        let right = self.x > 0.28 || (self.x.abs() <= 0.28 && self.yaw.sin() > 0.34);
        if self.y < 2.1 && self.x.abs() < 1.6 {
            Some(Station::Hatch)
        } else if (self.y - TECH).abs() < 1.33 {
            Some(if right { Station::Valve } else { Station::Fuse })
        } else if !self.open && (self.y - DOOR).abs() < 1.74 && self.x.abs() < 1.65 {
            Some(Station::Gate)
        } else if (self.y - RACK).abs() < 1.38 {
            Some(Station::Pod(usize::from(right)))
        } else if self.y > PHONE - 1.32 && self.x.abs() < 1.65 {
            Some(Station::Phone)
        } else {
            None
        }
    }
    pub fn turn(&mut self, x: f32, y: f32) {
        self.yaw = (self.yaw + x).rem_euclid(TAU);
        self.pitch = (self.pitch - y).clamp(-1.06, 1.06);
    }
    pub fn flags(&self) -> u8 {
        u8::from(self.open)
            | u8::from(self.fuse) << 1
            | u8::from(self.sealed) << 2
            | u8::from(self.picked == Some(0)) << 3
            | u8::from(self.picked == Some(1)) << 4
            | u8::from(self.tape) << 5
    }
    fn tick(&mut self, [right, forward]: [f32; 2], bus: Bus, quiet_line: bool) -> Option<Event> {
        let dt = 1. / 120.;
        self.elapsed += dt;
        self.shock = (self.shock - dt).max(0.);
        let (s, c) = self.yaw.sin_cos();
        // The service rail is straight. Re-centre before crossing the narrow door.
        // Return occupies real ticks, including every hazard and cargo penalty.
        if right.abs() + forward.abs() > 0.02 {
            self.returning = false;
        }
        let (right, forward) = if self.returning {
            let (dx, dy) = if self.x.abs() > 0.05 {
                (-self.x.signum(), 0.)
            } else if self.y > 1.23 {
                (0., -1.)
            } else {
                self.returning = false;
                (0., 0.)
            };
            (dx * c - dy * s, dx * s + dy * c)
        } else {
            (right, forward)
        };
        let speed = if bus == Bus::Drive { 3.45 } else { 2.48 };
        let step = speed * dt / right.hypot(forward).max(1.);
        let pass = |x: f32, y: f32| (y - DOOR).abs() > 0.63 || (self.open && x.abs() < 1.1);
        let x = (self.x + step * (right * c + forward * s)).clamp(-2.13, 2.13);
        let y = (self.y + step * (forward * c - right * s)).clamp(0.76, 14.93);
        if pass(x, self.y) {
            self.x = x;
        }
        if pass(self.x, y) {
            self.y = y;
        }
        let work = right.hypot(forward).min(1.);
        let leak = if self.sealed { 0. } else { 0.38 };
        self.charge -= dt * (1. + leak + 0.42 * work + if bus == Bus::Quiet { 0.42 } else { 0. });
        let signal = if bus == Bus::Quiet {
            -7.
        } else {
            (1.55 + 2.65 * work + leak * 3.) * if quiet_line { 0.55 } else { 1. }
        };
        self.noise = (self.noise + dt * signal).max(0.);
        if self.noise >= 100. {
            self.charge -= 22.;
            self.shock = 1.2;
            self.noise = 22.;
            return Some(Event::Shock);
        }
        None
    }
}

#[derive(Debug, Default)]
pub struct Recovery {
    pub drone: Option<Drone>,
    pub bus: Bus,
    pub sample: Option<Sample>,
    pub tape: bool,
    pub spent: bool,
    pub lost: bool,
    pub storage_full: bool,
    pub all_calls: bool,
    cells: u8,
    shift: u32,
    quiet_line: bool,
    warm: u16,
}
impl Recovery {
    pub(crate) fn new(m: &Market) -> Self {
        Self {
            cells: m.cells,
            shift: m.shift,
            quiet_line: m.line == Line::Cabin,
            storage_full: m.stock.iter().all(Option::is_some),
            all_calls: m.calls == REELS,
            ..Self::default()
        }
    }
    pub fn aboard(&self) -> Option<Sample> {
        if let Some(d) = &self.drone {
            d.picked.map(|i| d.samples[i])
        } else {
            self.sample
        }
    }
    pub(crate) fn tick(&mut self, stick: [f32; 2]) -> Option<Event> {
        if self.bus != Bus::Cold && self.aboard().is_some() {
            self.warm += 1;
            if self.warm >= 180 {
                self.warm = 0;
                let item = if let Some(d) = &mut self.drone {
                    d.picked.map(|i| &mut d.samples[i])
                } else {
                    self.sample.as_mut()
                };
                if let Some(s) = item {
                    s.quality = s.quality.saturating_sub(1);
                }
            }
        }
        let d = self.drone.as_mut()?;
        let event = d.tick(stick, self.bus, self.quiet_line);
        if d.charge <= 0. {
            return Some(self.abort());
        }
        event
    }
    pub fn abort(&mut self) -> Event {
        if self.drone.take().is_none() {
            return Event::Blocked;
        }
        self.lost = true;
        Event::Lost
    }
    pub fn scan(&mut self) -> Event {
        let Some(d) = &mut self.drone else {
            return Event::Blocked;
        };
        if d.scanned || d.charge <= 4. {
            return Event::Blocked;
        }
        d.scanned = true;
        d.charge -= 4.;
        d.noise += if self.bus == Bus::Quiet { 9. } else { 29. };
        Event::Scanned
    }
}

impl Sortie {
    pub fn at_ferry(&self) -> bool {
        self.target == FERRY
            && self.range() <= 1.72
            && self.speed() <= 0.36
            && crate::belt::dot(self.aim(), self.vector(FERRY))
                >= 0.973 * (self.range() + CONTACTS[FERRY].radius)
    }
    pub fn deploy(&mut self) -> bool {
        if self.recovery.spent || !self.at_ferry() {
            return false;
        }
        self.stop();
        self.velocity = [0.; 3];
        self.cutting = false;
        self.recovery.spent = true;
        self.recovery.drone = Some(Drone::new(self.recovery.shift, self.recovery.cells));
        true
    }
    pub fn operate(&mut self) -> Event {
        let full = self.tonnes() >= self.vessel.hold();
        let r = &mut self.recovery;
        let Some(d) = &mut r.drone else {
            return Event::Blocked;
        };
        let event = match d.station() {
            Some(Station::Hatch) => {
                let d = r.drone.take().unwrap();
                r.sample = d.picked.map(|i| d.samples[i]);
                r.tape = d.tape;
                return Event::Returned;
            }
            Some(Station::Fuse) if !d.fuse => {
                d.fuse = true;
                Event::Switch
            }
            Some(Station::Valve) if !d.sealed => {
                d.sealed = true;
                Event::Switch
            }
            Some(Station::Gate) if d.fuse => {
                d.open = true;
                Event::Switch
            }
            Some(Station::Pod(i)) if !full && !r.storage_full && d.picked.is_none() => {
                d.picked = Some(i);
                Event::Found
            }
            Some(Station::Phone) if !d.tape && !r.all_calls => {
                d.tape = true;
                Event::Found
            }
            _ => return Event::Blocked,
        };
        d.noise += if r.bus == Bus::Quiet { 4. } else { 11. };
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        belt::{Vessel, DOCK},
        drill::shift::Payroll,
    };
    fn go(s: &mut Sortie, id: usize) {
        s.select(id);
        if !s.auto {
            s.steer();
        }
        for _ in 0..1050 {
            s.tick([0.; 2], false);
        }
    }
    fn probe(p: &Payroll) -> Sortie {
        let mut s = p.undock(Vessel::Tug).unwrap();
        assert!(!s.deploy());
        go(&mut s, FERRY);
        assert!(s.deploy());
        s
    }
    fn drive(s: &mut Sortie, n: usize) {
        for _ in 0..n {
            s.tick([0., 1.], false);
        }
    }
    fn load(s: &mut Sortie) {
        drive(s, 98);
        assert_eq!(s.operate(), Event::Switch);
        drive(s, 116);
        assert_eq!(s.operate(), Event::Switch);
        drive(s, 138);
        assert_eq!(s.operate(), Event::Found);
        assert_eq!(s.operate(), Event::Blocked);
        drive(s, 133);
        assert_eq!(s.operate(), Event::Found);
    }
    #[test]
    fn aisle_target_survives_round_trip_strafe_and_can_be_aimed() {
        let mut s = probe(&Payroll::default());
        drive(&mut s, 100);
        assert_eq!(s.operate(), Event::Switch);
        for _ in 0..36 {
            s.tick([1., 0.], false);
        }
        assert_eq!(s.operate(), Event::Switch);
        for _ in 0..36 {
            s.tick([-1., 0.], false);
        }
        drive(&mut s, 96);
        assert_eq!(s.operate(), Event::Switch);
        drive(&mut s, 136);
        assert_eq!(
            s.recovery.drone.as_ref().unwrap().station(),
            Some(Station::Pod(0))
        );
        s.turn(0.8, 0.);
        assert_eq!(
            s.recovery.drone.as_ref().unwrap().station(),
            Some(Station::Pod(1))
        );
        s.turn(-0.8, 0.);
        assert_eq!(s.operate(), Event::Found);
        assert_eq!(s.recovery.aboard().unwrap().kind, 1);
    }
    #[test]
    fn radio_blackout_and_failure_never_settle_a_sample() {
        let mut p = Payroll::default();
        let mut s = probe(&p);
        load(&mut s);
        let d = s.recovery.drone.as_mut().unwrap();
        d.noise = 100.;
        d.charge = 20.;
        s.tick([0.; 2], false);
        assert!(s.recovery.lost && !s.deploy());
        go(&mut s, DOCK);
        p.moor(&s).unwrap();
        assert_eq!(p.market.stock, [None; 3]);
        assert_eq!(p.market.calls, 0);
    }
    #[test]
    fn fuse_locks_physical_gate_and_valve_saves_power() {
        let p = Payroll::default();
        let mut s = probe(&p);
        drive(&mut s, 450);
        let d = s.recovery.drone.as_ref().unwrap();
        assert!(d.y < DOOR && d.station() == Some(Station::Gate));
        assert_eq!(s.operate(), Event::Blocked);
        for _ in 0..90 {
            s.tick([0., -1.], false);
        }
        for _ in 0..25 {
            s.tick([1., 0.], false);
        }
        assert_eq!(s.operate(), Event::Switch);
        let d = s.recovery.drone.as_ref().unwrap();
        assert!(d.sealed && !d.fuse);
        let start = d.charge;
        for _ in 0..120 {
            s.tick([0.; 2], false);
        }
        assert!((start - s.recovery.drone.as_ref().unwrap().charge - 1.).abs() < 0.01);
        assert_eq!(s.recovery.scan(), Event::Scanned);
        assert_eq!(s.recovery.scan(), Event::Blocked);
    }
    #[test]
    fn rail_crosses_open_gate_even_facing_away_and_warm_cargo_ages() {
        let mut p = Payroll::default();
        let mut s = probe(&p);
        load(&mut s);
        s.turn(2.1, 0.);
        s.recovery.bus = Bus::Cold;
        let d = s.recovery.drone.as_mut().unwrap();
        d.x = 1.5;
        d.returning = true;
        for _ in 0..810 {
            s.tick([0.; 2], false);
        }
        assert_eq!(s.operate(), Event::Returned);
        assert_eq!(s.tonnes(), 1);
        assert_eq!(s.recovery.sample.unwrap().quality, 100);
        s.recovery.bus = Bus::Quiet;
        for _ in 0..181 {
            s.tick([0.; 2], false);
        }
        assert!(s.recovery.sample.unwrap().quality < 100);
        go(&mut s, DOCK);
        p.moor(&s).unwrap();
        assert_eq!(p.market.calls, 1);
        let mut restored = Payroll::decode(&p.encode()).unwrap();
        assert!(restored.moor(&s).is_none());
        assert_eq!(restored.market.calls, 1);
        assert_eq!(restored.trade(0, Deal::Strip), Some((0, 0)));
        assert_eq!(probe(&restored).recovery.drone.unwrap().charge, 120.);
    }
    #[test]
    fn shipping_clock_and_single_use_clinic_coupons() {
        let mut p = Payroll::default();
        let a = Sample {
            kind: 0,
            quality: 90,
        };
        p.market.stock = [Some(a); 3];
        assert!(probe(&p).recovery.storage_full);
        p.debt = 140;
        assert_eq!(p.trade(0, Deal::Clinic), Some((95, 95)));
        assert!(p.trade(0, Deal::Exchange).is_none());
        assert_eq!(p.trade(1, Deal::Clinic), Some((95, 45)));
        let mut p = Payroll::decode(&p.encode()).unwrap();
        let cash = p.cash;
        assert!(p.buy_meal(None));
        assert_eq!(p.cash, cash);
        assert!(!p.buy_meal(None));
        assert_eq!(p.market.vouchers, 0);
        p.market.advance();
        assert_eq!(p.market.stock[2].unwrap().quality, 78);
        assert!(p.trade(2, Deal::Clinic).is_none());
        for _ in 0..9 {
            p.market.advance();
        }
        assert!(p.trade(2, Deal::Exchange).is_none());
        assert!(p.trade(2, Deal::Strip).is_some());
    }
    #[test]
    fn all_eight_tapes_and_three_permanent_choices() {
        let mut p = Payroll::default();
        for _ in 0..REELS {
            assert!(!p.connect(Line::Sold));
            let mut s = probe(&p);
            load(&mut s);
            s.recovery.drone.as_mut().unwrap().returning = true;
            for _ in 0..530 {
                s.tick([0.; 2], false);
            }
            assert_eq!(s.operate(), Event::Returned);
            go(&mut s, DOCK);
            p.moor(&s).unwrap();
            p.trade(0, Deal::Exchange).unwrap();
            p = Payroll::decode(&p.encode()).unwrap();
        }
        assert!(!p.connect(Line::Public));
        for line in [Line::Public, Line::Sold, Line::Cabin] {
            let mut q = p.clone();
            q.market.helped = 2;
            assert!(q.connect(line));
            assert!(!q.connect(Line::Sold));
            assert_eq!(q.cash - p.cash, if line == Line::Sold { BUYOUT } else { 0 });
            assert_eq!(Payroll::decode(&q.encode()), Some(q));
        }
    }
    #[test]
    fn noon_six_migration_preserves_original_savings() {
        let mut p = Payroll::default();
        p.cash = 499;
        let old = p
            .encode()
            .lines()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON6", 1);
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        assert!(Payroll::decode(&format!("{} 1", p.encode())).is_none());
        p.market.vouchers = 1;
        assert!(Payroll::decode(&p.encode()).is_none());
    }
}
