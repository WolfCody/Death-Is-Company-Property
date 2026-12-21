//! Contract 001. All distances refer to the live physics body.
use super::{Drill, SPAWN};
use crate::belt::{Belt, Case, Lock, Sortie, Ticket, Vessel, BUYOUT, RESERVES};
use crate::eva::{self, Eva, Transition};
use crate::night::{Deal, Line, Market, Recovery};
use crate::story::{Decision, Ending, Flight, Logbook, Order};
use wolf_engine::{noon::Site, Vec2};
#[path = "air.rs"]
mod air;
#[path = "armory.rs"]
mod armory;
pub use air::Air;
#[path = "freight.rs"]
pub mod freight;
pub use armory::{Armory, Refusal, Title};
use freight::Freight;
pub const MEAL_PRICE: i64 = 120;
pub const ADVANCE: i64 = 240;

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub name: &'static str,
    pub pos: Vec2,
    pub price: i64,
}
pub const ITEMS: [Item; 5] = [
    Item {
        name: "COIL",
        pos: wolf_engine::noon::LOOT[0],
        price: 80,
    },
    Item {
        name: "LOCK",
        pos: wolf_engine::noon::LOOT[1],
        price: 240,
    },
    Item {
        name: "MOTOR",
        pos: wolf_engine::noon::LOOT[2],
        price: 160,
    },
    Item {
        name: "SOUP",
        pos: wolf_engine::noon::LOOT[3],
        price: 60,
    },
    Item {
        name: "RELAY",
        pos: wolf_engine::noon::LOOT[4],
        price: 110,
    },
];
/// A read-only itemisation of the last settled flight. Never a source of credit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Appraisal {
    pub ore: bool,
    pub bag: u8,
    pub trophies: u8,
    pub premium: i64,
    pub live_seal: bool,
    pub paid: i64,
    pub expenses: i64,
    pub lost: bool,
}
impl Appraisal {
    pub fn gross(self) -> i64 {
        self.items().map(|i| ITEMS[i].price).sum::<i64>()
            + i64::from(self.trophies) * 180
            + self.premium
            + if self.live_seal {
                crate::story::LIVE_BONUS
            } else {
                0
            }
    }
    pub fn items(self) -> impl Iterator<Item = usize> {
        (0..ITEMS.len()).filter(move |i| self.bag & (1 << i) != 0)
    }
    fn encode(self) -> String {
        format!(
            "{} {} {} {} {} {} {}",
            if self.ore {
                3
            } else if self.live_seal {
                2
            } else {
                1
            },
            self.bag,
            self.trophies,
            self.premium,
            self.paid,
            self.expenses,
            u8::from(self.lost)
        )
    }
    fn decode<'a>(
        f: &mut impl Iterator<Item = &'a str>,
        live_seal: bool,
        ore: bool,
    ) -> Option<Self> {
        let a = Self {
            ore,
            live_seal,
            bag: f.next()?.parse().ok()?,
            trophies: f.next()?.parse().ok()?,
            premium: f.next()?.parse().ok()?,
            paid: f.next()?.parse().ok()?,
            expenses: f.next()?.parse().ok()?,
            lost: match f.next()? {
                "0" => false,
                "1" => true,
                _ => return None,
            },
        };
        (a.bag < 32
            && (!a.ore || (a.bag & 16 != 0 && matches!(a.premium, 480 | 760)))
            && (!a.live_seal || (a.bag & 17 == 16 && a.premium == crate::story::VAULT_PREMIUM))
            && a.trophies <= 8
            && (0..=999999).contains(&a.premium)
            && (0..=a.gross()).contains(&a.paid)
            && (0..=999999).contains(&a.expenses)
            && (!a.lost || a.gross() == 0))
            .then_some(a)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payroll {
    pub freight: Freight,
    // Two spent cassette bits per flight, reset when that wreck is replaced.
    stripped: u16,
    pub cash: i64,
    armory: Armory,
    pub debt: i64,
    sold: [u8; 3],
    pub site: Site,
    closed: u64,
    pub book: Logbook,
    pub last: Option<Appraisal>,
    pub belt: Belt,
    pub market: Market,
    pub returns: u64,
    pub meal: bool,
}
#[derive(Clone, Debug)]
pub(super) struct Manifest {
    eva: Option<Eva>,
    entry: Option<usize>,
    rig: eva::Rig,
    pub(super) air: Air,
    run: u64,
    assignment: Option<(Flight, Order)>,
    signal_until: f32,
    canteen_call: bool,
    step: u8,
    worked: u8,
    site: Site,
    rifle: Option<usize>,
    armory: Armory,
    opening_cash: i64,
    balance: i64,
    bought: u8,
    recovered: u8,
    missing: u8,
    bag: u8,
    returned: bool,
}
#[derive(Debug, PartialEq)]
pub struct Receipt {
    pub lost: bool,
    pub gross: i64,
    pub paid: i64,
    pub expenses: i64,
    pub fulfilled: bool,
}
impl Default for Payroll {
    fn default() -> Self {
        Self {
            cash: ADVANCE,
            freight: Freight::default(),
            stripped: 0,
            armory: Armory::default(),
            debt: 0,
            sold: [0; 3],
            site: Site::Noon,
            closed: 0,
            book: Logbook::default(),
            last: None,
            belt: Belt::default(),
            market: Market::default(),
            returns: 0,
            meal: false,
        }
    }
}
impl Payroll {
    pub fn buy_meal(&mut self, reserved: Option<Supply>) -> bool {
        let voucher = self.market.vouchers > 0;
        let price = if voucher { 0 } else { MEAL_PRICE };
        if self.meal
            || self.book.pending()
            || self.cash < price + reserved.map_or(0, |gun| self.armory.issue_cost(gun))
        {
            return false;
        }
        self.cash -= price;
        self.market.vouchers -= u16::from(voucher);
        self.meal = true;
        true
    }
    pub fn stripped_mounts(&self, flight: Flight) -> u8 {
        ((self.stripped >> (2 * flight as u16)) & 3) as u8
    }
    /// Live contracts start outside. Keep the deck-only constructor for simulations.
    pub fn deploy(&self, flight: Flight, gun: Option<Supply>) -> Option<Drill> {
        let mut d = self.depart(flight, gun)?;
        let m = d.shift.as_mut()?;
        let mut e = Eva::launch(
            m.site,
            u64::from(self.book.serial(flight).saturating_sub(1)),
        );
        e.rig.stripped = self.stripped_mounts(flight);
        m.eva = Some(e);
        m.air.lock = false;
        Some(d)
    }
    pub fn depart(&self, flight: Flight, gun: Option<Supply>) -> Option<Drill> {
        if self.book.pending() {
            return None;
        }
        let order = self.book.order(flight)?;
        let mut d = self.launch_site(order.site);
        if self.meal {
            d.squad.patient.feed();
        }
        if order.guards > d.squad.active {
            return None;
        }
        d.squad.active = order.guards;
        let m = d.shift.as_mut()?;
        m.assignment = Some((flight, order));
        m.air = Air::new(
            flight,
            self.book.done(),
            self.freight.bonus_seconds(),
            self.freight.cylinders > 0,
        );
        m.canteen_call = flight == Flight::Story && self.book.done() == 0;
        m.missing = self.book.sold[flight as usize];
        if let Some(gun) = gun.or(self.armory.selected()) {
            if !Supply::GUNS.contains(&gun) || !d.buy(gun) {
                return None;
            }
        }
        Some(d)
    }
    fn credit(&mut self, gross: i64) -> i64 {
        let paid = self.debt.min(gross);
        self.debt -= paid;
        self.cash = self.cash.saturating_add(gross - paid);
        paid
    }
    pub fn decide(&mut self, choice: Decision) -> Option<Receipt> {
        let gross = self.book.decide(choice)?;
        if choice == Decision::Sign(Ending::Weight) {
            self.debt = 0;
        }
        let paid = self.credit(gross);
        let slip = self.last.get_or_insert_with(Appraisal::default);
        slip.premium += gross;
        slip.paid += paid;
        Some(Receipt {
            lost: false,
            gross,
            paid,
            expenses: 0,
            fulfilled: true,
        })
    }

    pub fn undock(&self, vessel: Vessel) -> Option<Sortie> {
        (!self.book.pending() && self.closed < u64::MAX - 1).then(|| {
            let mut sortie = Sortie::launch(vessel, self.closed + 1, self.belt.left);
            sortie.recovery = Recovery::new(&self.market);
            sortie
        })
    }
    pub fn moor(&mut self, s: &Sortie) -> Option<Ticket> {
        if s.run != self.closed + 1
            || self.book.pending()
            || s.recovery.drone.is_some()
            || (s.recovery.sample.is_some() && self.market.stock.iter().all(Option::is_some))
            || s.lock() != Lock::Berth
        {
            return None;
        }
        let ticket = Ticket {
            cargo: s.cargo(),
            paid: 0,
            union: self.belt.ruling == Case::Passenger,
        };
        if s.left()
            .iter()
            .zip(ticket.cargo)
            .zip(self.belt.left)
            .any(|((&n, load), total)| n + load != total)
        {
            return None;
        }
        self.closed = s.run;
        self.market.receive(&s.recovery);
        self.last = None;
        self.belt.left = s.left();
        for (i, n) in ticket.cargo.iter().enumerate() {
            if *n > 0 {
                self.belt.clues |= 1 << i;
            }
        }
        if self.belt.left == [0; 4] {
            self.belt.sector = self.belt.sector.saturating_add(1);
            self.belt.left = RESERVES;
        }
        let mut incoming = [0; 10];
        incoming[6..].copy_from_slice(&ticket.cargo);
        self.freight.receive(incoming);
        self.belt.ticket = Some(ticket);
        Some(ticket)
    }
    /// A slot is consumed exactly once. Use the same debt priority as the scales.
    pub fn trade(&mut self, slot: usize, deal: Deal) -> Option<(i64, i64)> {
        let gross = self.market.payout(slot, deal)?;
        self.market.stock[slot] = None;
        match deal {
            Deal::Clinic => {
                self.market.helped = self.market.helped.saturating_add(1);
                if self.market.helped.is_multiple_of(2) {
                    self.market.vouchers += 1;
                }
            }
            Deal::Strip => self.market.cells = (self.market.cells + 1).min(3),
            Deal::Exchange => (),
        }
        Some((gross, self.credit(gross)))
    }
    pub fn connect(&mut self, line: Line) -> bool {
        if !self.market.can_sign(line) {
            return false;
        }
        self.market.line = line;
        if line == Line::Sold {
            self.credit(crate::night::BUYOUT);
        }
        true
    }
    pub fn file_case(&mut self, ruling: Case) -> bool {
        if !self.belt.ready() || ruling == Case::Open {
            return false;
        }
        self.belt.ruling = ruling;
        if ruling == Case::Company {
            self.credit(BUYOUT);
        }
        true
    }
    /// Only closed shifts are checkpointed. The live session is kept in RAM.
    pub fn encode(&self) -> String {
        format!(
            "NOON12\n{} {} {} {} {} {} {} {} {}\n{}\n{}\n{}\n{}\n{} {}\n{} {}\n{}\n{} {} {} {}\n{}\n{}\n",
            self.cash,
            self.debt,
            self.sold[0],
            self.sold[1],
            self.sold[2],
            self.closed,
            self.site.index(),
            self.returns,
            u8::from(self.meal),
            self.book.encode(),
            self.last.map_or_else(|| "0".into(), Appraisal::encode),
            self.belt.encode(),
            self.market.encode(),
            self.book.free_save(Flight::Relay).0,
            self.book.free_save(Flight::Relay).1,
            self.book.free_save(Flight::Vault).0,
            self.book.free_save(Flight::Vault).1,
            self.armory.encode(),
            self.book.free_save(Flight::Mine).0,
            self.book.free_save(Flight::Mine).1,
            self.book.free_save(Flight::Pit).0,
            self.book.free_save(Flight::Pit).1,self.freight.encode(),self.stripped,
        )
    }
    pub fn decode(raw: &str) -> Option<Self> {
        let mut f = raw.split_whitespace();
        let version = match f.next()?.as_bytes() {
            b"NOON12" => 12,
            b"NOON11" => 11,
            b"NOON10" => 10,
            [b'N', b'O', b'O', b'N', v @ b'1'..=b'9'] => *v - b'0',
            _ => return None,
        };
        let cash = f.next()?.parse::<i64>().ok()?;
        let debt = f.next()?.parse().ok()?;
        let sold0 = f.next()?.parse().ok()?;
        let (sold, closed, site) = match version {
            1 => ([sold0, 0, 0], f.next()?.parse().ok()?, Site::Noon),
            2..=12 => (
                [sold0, f.next()?.parse().ok()?, f.next()?.parse().ok()?],
                f.next()?.parse().ok()?,
                *Site::ALL.get(f.next()?.parse::<usize>().ok()?)?,
            ),
            _ => return None,
        };
        let (returns, meal) = if version >= 4 {
            (
                f.next()?.parse::<u64>().ok()?,
                match f.next()? {
                    "1" => true,
                    "0" => false,
                    _ => return None,
                },
            )
        } else {
            (0, false)
        };
        let has_book = version >= 3;
        let mut book = if has_book {
            Logbook::decode(&mut f)?
        } else {
            Logbook::default()
        };
        let last = if version >= 5 {
            match f.next()? {
                "0" => None,
                "1" if closed > 0 => Some(Appraisal::decode(&mut f, false, false)?),
                "2" if version >= 9 && closed > 0 => Some(Appraisal::decode(&mut f, true, false)?),
                "3" if version >= 10 && closed > 0 => Some(Appraisal::decode(&mut f, false, true)?),
                _ => return None,
            }
        } else {
            None
        };
        let belt = if version >= 6 {
            Belt::decode(&mut f)?
        } else {
            Belt::default()
        };
        let market = if version >= 7 {
            Market::decode(&mut f)?
        } else {
            Market::default()
        };
        if version >= 8 {
            book.restore_free(
                Flight::Relay,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            )?;
        }
        let armory = if version >= 9 {
            book.restore_free(
                Flight::Vault,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            )?;
            Armory::decode(&mut f)?
        } else {
            Armory::default()
        };
        if version >= 10 {
            for flight in [Flight::Mine, Flight::Pit] {
                book.restore_free(flight, f.next()?.parse().ok()?, f.next()?.parse().ok()?)?;
            }
        }
        let freight = if version >= 11 {
            Freight::decode(&mut f)?
        } else {
            Freight::default()
        };
        let stripped = if version >= 12 {
            f.next()?.parse::<u16>().ok()?
        } else {
            0
        };
        (cash >= 0
            && stripped < (1 << 14)
            && !(belt.ticket.is_some() && (last.is_some() || book.pending() || closed == 0))
            && !(book.pending() && last.is_some_and(|a| a.lost || a.premium != 0))
            && site.index() < 3
            && debt >= 0
            && sold.iter().all(|&v| v < 32)
            && returns <= closed
            && !(meal && book.pending())
            && closed < u64::MAX
            && f.next().is_none())
        .then_some(Self {
            stripped,
            freight,
            armory,
            last,
            belt,
            market,
            returns,
            meal,
            cash: if has_book {
                cash
            } else {
                cash.saturating_add(ADVANCE)
            },
            book,
            debt,
            sold,
            closed,
            site,
        })
    }
    pub fn launch(&self) -> Drill {
        self.launch_site(Site::Noon)
    }
    pub fn launch_site(&self, site: Site) -> Drill {
        let mut d = Drill {
            shift: Some(Manifest {
                run: self.closed + 1,
                site,
                missing: self.sold.get(site.index()).copied().unwrap_or_default(),
                assignment: None,
                eva: None,
                entry: None,
                rig: eva::Rig::default(),
                air: Air::default(),
                signal_until: 0.,
                canteen_call: false,
                step: 0,
                worked: 0,
                rifle: None,
                armory: self.armory,
                opening_cash: self.cash,
                balance: self.cash,
                bought: 0,
                recovered: 0,
                bag: 0,
                returned: false,
            }),
            ..Default::default()
        };
        for (i, &wall) in site.grid().iter().enumerate() {
            d.arena.set(
                i % super::WIDTH,
                i / super::WIDTH,
                if wall {
                    wolf_engine::Cell::Wall
                } else {
                    wolf_engine::Cell::Floor
                },
            );
        }
        d.squad.configure_station(site);
        d.weapon = wolf_engine::guntest_weapon::WeaponState::new(
            wolf_engine::guntest_weapon::MAKAROV_GAMEPLAY_PROFILE,
            8,
            24,
        )
        .expect("valid PM profile");
        d
    }
    pub fn settle(&mut self, d: &Drill) -> Option<Receipt> {
        let m = d.shift.as_ref()?;
        let lost = d.health() == 0;
        if m.run != self.closed + 1
            || m.opening_cash != self.cash
            || m.armory != self.armory
            || !(lost || m.returned)
        {
            return None;
        }
        if m.air.spent {
            self.freight.cylinders = self.freight.cylinders.saturating_sub(1);
        }
        self.closed = m.run;
        self.market.advance();
        if m.assignment.is_some() {
            self.meal = false;
        }
        if lost {
            self.returns += 1;
        }
        let expenses = self.cash - m.balance;
        let fulfilled = !lost && d.fulfilled();
        self.cash = m.balance;
        // Only commissioned goods go straight to the client. All optional
        // salvage and recovered weapons go to cargo. Standalone fixtures
        // launched without payroll retain their old direct settlement.
        let mut incoming = [0u8; 10];
        let mut commissioned = m.bag;
        if let Some((_, order)) = m.assignment.filter(|_| !lost) {
            commissioned = if fulfilled {
                m.bag & order.task.mask()
            } else {
                0
            };
            for (i, n) in incoming[..5].iter_mut().enumerate() {
                *n = u8::from((m.bag & !commissioned) & (1 << i) != 0);
            }
            incoming[5] = m.recovered.count_ones() as u8;
        }
        // Exterior lots never form part of the immediate contract payout.
        // Flight progression replaces a wreck only on success.
        if let Some((flight, _)) = m.assignment {
            let shift = 2 * flight as u16;
            if fulfilled {
                self.stripped &= !(3 << shift);
            } else {
                self.stripped |= u16::from(d.rig().taken) << shift;
            }
            if !lost {
                incoming[6..].copy_from_slice(&d.rig().cargo(m.site));
            }
        }
        self.freight.receive(incoming);
        let gross = if lost {
            self.debt = self.debt.saturating_add(450);
            0
        } else {
            if let Some((flight, _)) = m.assignment {
                self.book.finish(flight, m.bag, fulfilled);
            } else if let Some(slot) = self.sold.get_mut(m.site.index()) {
                *slot |= m.bag;
                self.site = m.site.next();
            }
            d.cargo()
                - incoming[..6]
                    .iter()
                    .enumerate()
                    .map(|(i, &n)| i64::from(n) * self.bid(i, 0).unwrap())
                    .sum::<i64>()
        };
        let paid = self.credit(gross);
        let mut slip = Appraisal {
            lost,
            paid,
            expenses,
            ..Default::default()
        };
        if !lost {
            slip.bag = commissioned;
            slip.ore = fulfilled && matches!(m.site, Site::Mine | Site::Pit);
            slip.trophies = m.recovered.count_ones() as u8 - incoming[5];
            slip.live_seal = d.live_bonus() > 0;
            slip.premium = gross - slip.gross();
        }
        self.belt.ticket = None;
        self.last = Some(slip);
        Some(Receipt {
            lost,
            gross,
            paid,
            expenses,
            fulfilled,
        })
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Action {
    Valve,
    Take(usize),
    Work(usize, bool),
    Locked,
    Dock,
    Recover(usize),
}

use wolf_engine::guntest_weapon::{WeaponSpec, WeaponState, AK102_GAMEPLAY_PROFILE as WF};
pub const ARMS: [(&str, WeaponSpec, u16); 5] = [
    ("WF516", WF, 18),
    (
        "C24",
        WeaponSpec {
            magazine_capacity: 24,
            rounds_per_minute: 800,
            reload_seconds: 1.65,
            recoil_per_shot: 0.052,
            ..WF
        },
        13,
    ),
    (
        "H45",
        WeaponSpec {
            magazine_capacity: 45,
            rounds_per_minute: 480,
            reload_seconds: 2.45,
            recoil_per_shot: 0.095,
            ..WF
        },
        21,
    ),
    (
        "L12",
        WeaponSpec {
            magazine_capacity: 12,
            rounds_per_minute: 200,
            reload_seconds: 2.25,
            recoil_per_shot: 0.14,
            semi_automatic: true,
            ..WF
        },
        34,
    ),
    (
        "VK8",
        wolf_engine::guntest_weapon::SAIGA12_GAMEPLAY_PROFILE,
        13,
    ),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    Rifle,
    Carbine,
    Marksman,
    Plates,
    Ammo,
    Breaker,
    Wraps,
    Splints,
    Relief,
    Epinephrine,
    Tranexamic,
}
impl Supply {
    pub const GUNS: [Self; 4] = [Self::Rifle, Self::Carbine, Self::Marksman, Self::Breaker];
    pub const ALL: [Self; 11] = [
        Self::Rifle,
        Self::Carbine,
        Self::Marksman,
        Self::Plates,
        Self::Ammo,
        Self::Breaker,
        Self::Wraps,
        Self::Splints,
        Self::Relief,
        Self::Epinephrine,
        Self::Tranexamic,
    ];
    pub const fn medical_pack(self) -> Option<(usize, u8)> {
        match self {
            Self::Wraps => Some((0, 2)),
            Self::Splints => Some((1, 2)),
            Self::Relief => Some((2, 2)),
            Self::Epinephrine => Some((3, 1)),
            Self::Tranexamic => Some((4, 1)),
            _ => None,
        }
    }
    pub fn offer(self) -> (&'static str, i64) {
        match self {
            Self::Rifle => ("WF516", 160),
            Self::Carbine => ("C24", 110),
            Self::Marksman => ("L12", 210),
            Self::Plates => ("ARMOR", 90),
            Self::Ammo => ("AMMO", 35),
            Self::Breaker => ("VK8", 185),
            Self::Wraps => ("WRAP", 16),
            Self::Splints => ("SPLINT", 24),
            Self::Relief => ("RELIEF", 22),
            Self::Epinephrine => ("EPI", 30),
            Self::Tranexamic => ("TXA", 35),
        }
    }
}
impl Drill {
    pub fn eva(&self) -> Option<&Eva> {
        self.shift.as_ref()?.eva.as_ref()
    }
    pub fn rig(&self) -> eva::Rig {
        self.shift.as_ref().map_or_else(eva::Rig::default, |m| {
            m.eva.as_ref().map_or(m.rig, |e| e.rig)
        })
    }
    /// Feed this flight's freshly recovered ice into the suit electrolyser.
    pub fn melt_ice(&mut self) -> bool {
        if self.health() == 0 {
            return false;
        }
        let Some(m) = self.shift.as_mut().filter(|m| !m.returned) else {
            return false;
        };
        let Some(e) = m.eva.as_mut() else {
            return false;
        };
        if !e.rig.has_ice() || e.cycle > 0. || m.air.capacity - m.air.left < 1. {
            return false;
        }
        e.rig.melted = true;
        m.air.left = (m.air.left + eva::ICE_AIR).min(m.air.capacity);
        true
    }
    pub fn eva_command(&mut self, c: eva::Command) {
        if let Some(e) = self.shift.as_mut().and_then(|m| m.eva.as_mut()) {
            e.command(c);
        }
    }
    pub fn returned(&self) -> bool {
        self.shift.as_ref().is_some_and(|m| m.returned)
    }
    pub fn eva_step(&mut self, input: eva::Input, dt: f32) {
        if !dt.is_finite() || dt <= 0. || self.health() == 0 {
            return;
        }
        let dt = dt.min(0.05);
        let Some(m) = self.shift.as_mut().filter(|m| !m.returned) else {
            return;
        };
        let Some(e) = &mut m.eva else { return };
        let trans = e.step(input, dt);
        let burden =
            (m.bag.count_ones() + m.recovered.count_ones()) as f32 + f32::from(e.rig.units(m.site));
        self.audio.alarm |= m.air.consume(
            dt * (1. + e.thrust * 0.45 + burden * 0.065 + if e.rig.active { 0.55 } else { 0. }),
        );
        self.squad.patient.step(dt, false);
        if m.air.left <= 0. {
            self.squad.patient.hypoxia(dt);
        }
        match trans {
            Some(Transition::Enter(i)) => {
                m.rig = e.rig;
                m.entry = Some(i);
                m.eva = None;
                m.air.lock = true;
            }
            Some(Transition::Dock) => m.returned = true,
            None => {}
        }
    }
    pub fn weapon_name(&self) -> &'static str {
        self.shift
            .as_ref()
            .map_or("WF516", |m| m.rifle.map_or("PM", |i| ARMS[i].0))
    }
    pub(super) fn shot_damage(&self) -> u16 {
        self.shift
            .as_ref()
            .map_or(18, |m| m.rifle.map_or(14, |i| ARMS[i].2))
    }
    pub fn dock_balance(&self) -> Option<i64> {
        (self.action() == Some(Action::Dock)).then(|| self.shift.as_ref().unwrap().balance)
    }
    pub fn supplied(&self, item: Supply) -> bool {
        if let Some((kit, count)) = item.medical_pack() {
            return self.squad.patient.restock_room(kit) < count;
        }
        self.shift.as_ref().is_some_and(|m| {
            m.bought & (1 << item as u8) != 0
                || (matches!(
                    item,
                    Supply::Rifle | Supply::Carbine | Supply::Marksman | Supply::Breaker
                ) && m.rifle.is_some())
        })
    }
    pub fn medical_stock(&self, item: Supply) -> Option<u8> {
        item.medical_pack()
            .map(|(kit, _)| self.squad.patient.stock(kit))
    }
    pub fn issue_cost(&self, item: Supply) -> i64 {
        self.shift
            .as_ref()
            .map_or(item.offer().1, |m| m.armory.issue_cost(item))
    }
    pub fn buy(&mut self, item: Supply) -> bool {
        let price = self.issue_cost(item);
        if self.dock_balance().is_none_or(|v| v < price) || self.supplied(item) {
            return false;
        }
        let m = self.shift.as_mut().unwrap();
        m.balance -= price;
        if let Some((kit, count)) = item.medical_pack() {
            self.squad.patient.restock(kit, count);
            return true;
        }
        m.bought |= 1 << item as u8;
        match item {
            Supply::Rifle | Supply::Carbine | Supply::Marksman | Supply::Breaker => {
                let i = match item {
                    Supply::Carbine => 1,
                    Supply::Marksman => 3,
                    Supply::Breaker => 4,
                    _ => 0,
                };
                m.rifle = Some(i);
                self.equip(i, ARMS[i].1.magazine_capacity);
            }
            Supply::Plates => self.squad.patient.reinforce(),
            Supply::Ammo => self
                .weapon
                .add_reserve(m.rifle.map_or(16, |i| 2 * ARMS[i].1.magazine_capacity)),
            _ => unreachable!("medical orders are handled before one-time gear"),
        }
        true
    }
    fn equip(&mut self, i: usize, ammo: u16) {
        // A new weapon accepts a fresh supply order.
        self.shift.as_mut().unwrap().bought &= !(1 << Supply::Ammo as u8);
        self.hold = Default::default();
        self.sight = 0.;
        let spec = ARMS[i].1;
        self.weapon =
            WeaponState::new(spec, ammo, if i == 4 { 16 } else { spec.magazine_capacity })
                .expect("station weapon");
        self.weapon_frame = Default::default();
        self.visual_bolt_left = 0.;
    }

    pub fn site(&self) -> Option<Site> {
        self.shift.as_ref().map(|m| m.site)
    }
    pub fn shotgun(&self) -> bool {
        self.shift.as_ref().is_some_and(|m| m.rifle == Some(4))
    }
    pub fn pistol(&self) -> bool {
        self.shift.as_ref().is_some_and(|m| m.rifle.is_none())
    }
    pub fn station(&self) -> Option<(Vec2, u8)> {
        self.shift
            .as_ref()
            .map(|m| (self.player.position, m.missing | m.bag | m.worked))
    }
    pub fn guide_powered(&self) -> bool {
        self.shift
            .as_ref()
            .is_some_and(|m| (m.bag | m.missing) & 1 == 0)
    }
    pub fn completed_steps(&self) -> u8 {
        self.shift.as_ref().map_or(0, |m| m.step)
    }
    pub fn objective(&self) -> Option<(usize, bool)> {
        let m = self.shift.as_ref()?;
        m.assignment?.1.task.next(m.step)
    }
    pub fn signal(&self) -> Option<[&'static str; 2]> {
        let m = self.shift.as_ref()?;
        if self.elapsed() >= m.signal_until {
            return None;
        }
        let (_, order) = m.assignment?;
        if m.site == Site::Vault {
            Some(match (self.fulfilled(), self.guide_powered()) {
                (true, true) => order.signal,
                (true, false) => ["ЗАПИСЬ БЕЗ ПЕЧАТИ.", "К ШЛЮЗУ. БЕЗ ДОПЛАТЫ."],
                (false, _) if m.step == 2 => ["ОБЕ ПЕЧАТИ СНЯТЫ.", "РЕЛЕ В АРХИВЕ."],
                (false, true) => ["СИРЕНА / ВЫЗОВ ПОСТА", "ИЩИ ВТОРУЮ ПЕЧАТЬ."],
                (false, false) if m.step == 0 => ["СИРЕНА ОБЕСТОЧЕНА.", "БЕЗ ПУТИ И ДОПЛАТЫ."],
                (false, false) => ["СИРЕНА ОБЕСТОЧЕНА.", "ИЩИ ВТОРУЮ ПЕЧАТЬ."],
            })
        } else if self.fulfilled() {
            Some(order.signal)
        } else if m.site == Site::Relay {
            Some(["СИРЕНА / СИГНАЛ УШЁЛ", "РЕЛЕ В ДАЛЬНЕМ ОТСЕКЕ."])
        } else if m.canteen_call {
            Some(["РАЯ: КТО ВКЛЮЧИЛ СВЕТ?", "ПОДОЙДИ К РАЗДАЧЕ."])
        } else {
            Some(["УЗЕЛ ПРОВЕРЕН.", "СЛЕДУЙ К РАМКЕ."])
        }
    }
    pub fn fulfilled(&self) -> bool {
        self.shift
            .as_ref()
            .is_some_and(|m| m.assignment.is_some() && self.objective().is_none())
    }
    pub fn live_bonus(&self) -> i64 {
        if self.site() == Some(Site::Vault) && self.guide_powered() && self.fulfilled() {
            crate::story::LIVE_BONUS
        } else {
            0
        }
    }
    pub fn cargo(&self) -> i64 {
        self.shift.as_ref().map_or(0, |m| {
            ITEMS
                .iter()
                .enumerate()
                .filter(|(i, _)| m.bag & (1 << i) != 0)
                .map(|(_, v)| v.price)
                .sum::<i64>()
                + i64::from(m.recovered.count_ones()) * 180
                + match m.assignment {
                    Some((
                        Flight::Ferry
                        | Flight::Tanker
                        | Flight::Relay
                        | Flight::Vault
                        | Flight::Mine
                        | Flight::Pit,
                        order,
                    )) if self.fulfilled() => order.price + self.live_bonus(),
                    _ => 0,
                }
        })
    }
    pub fn action(&self) -> Option<Action> {
        let (p, missing) = self.station()?;
        let manifest = self.shift.as_ref()?;
        if self.health() == 0 || manifest.returned || manifest.eva.is_some() {
            return None;
        }
        let near = |q| p.distance(q) <= 1.15 && self.arena.line_clear(p, q);
        if near(SPAWN) {
            return Some(Action::Dock);
        }
        let site = self.site()?;
        if manifest.assignment.is_some() && !manifest.air.sealed && near(site.vent()) {
            return Some(Action::Valve);
        }
        site.loot()
            .into_iter()
            .enumerate()
            .find(|(i, v)| missing & (1 << i) == 0 && near(*v))
            .map(|(i, _)| {
                if let Some((next, scan)) = self.objective() {
                    if i == next {
                        return Action::Work(i, scan);
                    }
                    if manifest
                        .assignment
                        .is_some_and(|(_, order)| order.task.mask() & (1 << i) != 0)
                    {
                        return Action::Locked;
                    }
                }
                Action::Take(i)
            })
            .or_else(|| {
                self.enemy_frames()
                    .enumerate()
                    .find(|(_, a)| a.health == 0 && a.down > 0.9 && !a.looted && near(a.pos))
                    .map(|(i, _)| Action::Recover(i))
            })
    }
    /// Starts on a deliberate use. Stepping away, shooting or opening care interrupts the tool.
    pub fn bore_progress(&self) -> Option<f32> {
        self.bore.map(|seconds| seconds / self.bore_duration())
    }
    fn bore_duration(&self) -> f32 {
        if self.site() == Some(Site::Pit) {
            4.
        } else {
            2.5
        }
    }
    pub(super) fn advance_bore(&mut self, dt: f32, interrupt: bool) -> bool {
        let Some(seconds) = self.bore.take() else {
            return false;
        };
        if interrupt || self.action() != Some(Action::Work(4, false)) {
            return false;
        }
        // A pulse overlaps the tail of the previous motor grain.
        if seconds == 0. || (seconds * 3.75).floor() != ((seconds + dt) * 3.75).floor() {
            self.audio.drill_motor = true;
            let p = self.site().unwrap().loot()[4];
            self.puff([p.x, p.y, 0.57], true);
        }
        if seconds + dt >= self.bore_duration() {
            let m = self.shift.as_mut().unwrap();
            m.bag |= 16;
            m.step += 1;
            m.signal_until = self.squad.time + 6.;
        } else {
            self.bore = Some(seconds + dt);
        }
        true
    }
    pub fn interact(&mut self) {
        if let (Some(a), Some(m)) = (self.action(), self.shift.as_mut()) {
            match a {
                Action::Dock if m.entry.is_some() => {
                    self.squad.patient.cancel();
                    m.air.lock = false;
                    let mut e = Eva::outbound_from(m.site, m.entry.unwrap());
                    e.rig = m.rig;
                    e.rig.active = false;
                    e.rig.heat = 0.;
                    e.rig.tripped = false;
                    m.eva = Some(e);
                }
                Action::Dock => m.returned = true,
                Action::Valve => {
                    if m.air.closing.is_none()
                        && !self.squad.patient.treating()
                        && !self.weapon_frame.reloading
                    {
                        m.air.closing = Some(0.);
                    } else {
                        m.air.closing = None;
                    }
                }
                Action::Locked => {}
                Action::Work(4, false) if matches!(m.site, Site::Mine | Site::Pit) => {
                    if self.bore.is_some() {
                        self.bore = None;
                    } else if !self.squad.patient.treating() && !self.weapon_frame.reloading {
                        self.bore = Some(0.);
                        self.alarm = Some(m.site.loot()[4]);
                        m.signal_until = 0.;
                    }
                }
                Action::Work(i, scan) => {
                    m.signal_until = self.squad.time + 6.;
                    m.step += 1;
                    if scan
                        && (m.site == Site::Relay
                            || (m.site == Site::Vault && (m.bag | m.missing) & 1 == 0))
                    {
                        self.alarm = Some(m.site.loot()[i]);
                    }
                    if scan || matches!(m.assignment, Some((Flight::Story, _))) {
                        m.worked |= 1 << i;
                    } else {
                        m.bag |= 1 << i;
                    }
                }
                Action::Take(i) => {
                    m.bag |= 1 << i;
                    if m.site == Site::Vault && i == 0 {
                        m.signal_until = self.squad.time + 4.;
                    }
                }
                Action::Recover(i) => {
                    let a = &mut self.squad.team[i];
                    a.looted = true;
                    m.recovered |= 1 << i;
                    let ammo = a.magazine();
                    let i = wolf_engine::guntest_weapon::guard_role(i);
                    if m.rifle.is_none() {
                        m.rifle = Some(i);
                        self.equip(i, ammo);
                    } else if m.rifle != Some(4) {
                        // Recovered rifle ammunition cannot replenish VK8 shells.
                        self.weapon.add_reserve(ammo + ARMS[i].1.magazine_capacity);
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choose_one_long_gun_without_reselling_company_gear() {
        for (item, i) in [
            (Supply::Rifle, 0),
            (Supply::Carbine, 1),
            (Supply::Marksman, 3),
            (Supply::Breaker, 4),
        ] {
            let mut pay = Payroll {
                cash: 500,
                ..Default::default()
            };
            let mut d = pay.launch();
            assert!(d.buy(item));
            assert!(!d.buy(Supply::Carbine));
            assert_eq!(d.weapon_name(), ARMS[i].0);
            assert_eq!(d.ammo().0, ARMS[i].1.magazine_capacity);
            d.interact();
            assert_eq!(pay.settle(&d).unwrap().gross, 0);
            assert_eq!(pay.cash, 500 - item.offer().1);
        }
    }
    #[test]
    fn dock_medicine_is_repeatable_but_capped_and_charged_only_on_success() {
        let mut pay = Payroll {
            cash: 200,
            ..Default::default()
        };
        let mut d = pay.launch();
        assert!(d.buy(Supply::Tranexamic));
        assert_eq!(d.dock_balance(), Some(165));
        for stock in [6, 8, 10, 12] {
            assert!(d.buy(Supply::Wraps));
            assert_eq!(d.medical_stock(Supply::Wraps), Some(stock));
        }
        assert!(!d.buy(Supply::Wraps));
        for stock in [1, 2, 3] {
            assert!(d.buy(Supply::Epinephrine));
            assert_eq!(d.medical_stock(Supply::Epinephrine), Some(stock));
        }
        assert!(!d.buy(Supply::Epinephrine));
        assert_eq!(d.dock_balance(), Some(11));
        d.player.position = ITEMS[0].pos;
        assert!(!d.buy(Supply::Tranexamic));
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().expenses, 189);
        assert_eq!(pay.cash, 11);
    }
    #[test]
    fn dock_issues_once_and_settles_on_death() {
        let mut pay = Payroll {
            cash: 285,
            ..Default::default()
        };
        let mut d = pay.launch();
        d.player.position = ITEMS[0].pos;
        assert!(!d.buy(Supply::Ammo));
        d.player.position = SPAWN;
        let old = d.medical_telemetry();
        assert!(d.buy(Supply::Plates));
        assert!(d.medical_telemetry()[21] > old[21]);
        assert!(!d.buy(Supply::Plates));
        assert!(d.buy(Supply::Rifle));
        assert!(d.buy(Supply::Ammo));
        assert_eq!(d.ammo(), (30, 90));
        assert_eq!(d.dock_balance(), Some(0));
        assert!(pay.settle(&d).is_none());
        d.squad.patient.impact_at(0, None, 1000., 1);
        assert!(!d.buy(Supply::Ammo));
        assert!(pay.settle(&d).unwrap().lost);
        assert_eq!((pay.cash, pay.debt), (0, 450));
        assert!(pay.settle(&d).is_none());
        assert!(!pay.launch().buy(Supply::Ammo));
    }
    #[test]
    fn each_guard_drops_its_own_profile() {
        for (i, (name, spec, damage)) in ARMS.into_iter().take(4).enumerate() {
            let mut d = Payroll::default().launch();
            let a = &mut d.squad.team[i];
            a.health = 0;
            a.down = 1.;
            d.player.position = a.pos;
            d.interact();
            assert_eq!(d.weapon_name(), name);
            assert_eq!(d.shot_damage(), damage);
            assert_eq!(d.ammo(), (spec.magazine_capacity, spec.magazine_capacity));
        }
    }
    #[test]
    fn pm_only_in_station_and_checkpoint_round_trip() {
        let mut pay = Payroll::default();
        let mut d = pay.launch();
        assert_eq!(d.ammo(), (8, 24));
        assert_eq!(Drill::default().ammo(), (30, u16::MAX));
        for _ in 0..240 {
            d.step(
                super::super::DrillInput {
                    fire: true,
                    ..Default::default()
                },
                1. / 120.,
            );
        }
        assert_eq!(d.ammo(), (7, 24), "one press, one shot");
        assert!(d.smoke().all(|p| p.age <= 0.72));
        d.player.position = ITEMS[0].pos;
        d.interact();
        d.player.position = SPAWN;
        d.interact();
        pay.settle(&d).unwrap();
        assert_eq!(Payroll::decode(&pay.encode()), Some(pay));
        assert!(Payroll::decode("NOON1 -1 0 0 0").is_none());
        assert!(Payroll::decode("NOON1 1 0 32 0").is_none());
        let old = Payroll::decode("NOON1 80 0 1 1").unwrap();
        assert_eq!(old.cash, 80 + ADVANCE);
        assert_eq!(old.sold, [1, 0, 0]);
    }
    #[test]
    fn muzzle_smoke_expires_and_is_bounded() {
        let mut d = Payroll::default().launch();
        d.step(
            super::super::DrillInput {
                fire: true,
                ..Default::default()
            },
            1. / 120.,
        );
        assert!(d.smoke().count() > 0);
        for _ in 0..100 {
            d.step(Default::default(), 1. / 120.);
        }
        assert_eq!(d.smoke().count(), 0);
    }
    #[test]
    fn site_rotation_and_rifle_recovery_are_authoritative() {
        let mut pay = Payroll::default();
        let mut d = pay.launch_site(Site::Cargo);
        let pos = d.squad.team[0].pos;
        d.squad.team[0].health = 0;
        d.squad.team[0].down = 1.;
        d.player.position = pos;
        assert_eq!(d.action(), Some(Action::Recover(0)));
        d.interact();
        assert!(!d.pistol());
        assert!(d.squad.team[0].looted);
        assert_eq!(d.cargo(), 180);
        assert_eq!(d.ammo(), (30, 30));
        d.interact();
        assert_eq!(d.cargo(), 180);
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().gross, 180);
        assert_eq!(pay.site, Site::Repair);
        assert!(pay.launch_site(pay.site).pistol());
    }
    #[test]
    fn payroll_is_once_only_and_the_lab_cannot_collect() {
        let mut pay = Payroll::default();
        let mut d = Drill::default();
        d.interact();
        assert!(pay.settle(&d).is_none());
        let mut d = pay.launch();
        assert!(pay.settle(&d).is_none());
        for v in ITEMS {
            assert!(d.arena.walkable(v.pos));
            d.player.position = v.pos;
            d.interact();
            d.interact();
        }
        assert_eq!(d.cargo(), 650);
        assert!(pay.settle(&d).is_none());
        for _ in 0..20 {
            d.squad.patient.impact_at(0, None, 100., 1);
        }
        assert_eq!(d.health(), 0);
        assert!(pay.settle(&d).unwrap().lost);
        assert!(pay.settle(&d).is_none());
        assert_eq!((pay.debt, pay.cash), (450, ADVANCE));
        assert_eq!(pay.last.unwrap().gross(), 0);
        assert!(pay.last.unwrap().lost);
        let mut d = pay.launch();
        for v in ITEMS {
            d.player.position = v.pos;
            d.interact();
        }
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().paid, 450);
        assert!(pay.settle(&d).is_none());
        assert_eq!((pay.debt, pay.cash), (0, ADVANCE + 200));
        let mut d = pay.launch();
        d.player.position = ITEMS[0].pos;
        d.interact();
        assert_eq!(d.cargo(), 0);
    }
}

#[cfg(test)]
mod voyage_tests {
    use super::*;
    use crate::story::JOBS;

    #[test]
    fn soul_register_charges_once_and_reissues_even_after_death_and_restart() {
        let mut p = Payroll::default();
        let untouched = p.clone();
        assert_eq!(
            p.purchase(Title::Weapon(Supply::Breaker)),
            Err(Refusal::Unlicensed)
        );
        assert_eq!(p.purchase(Title::Permit), Err(Refusal::Short(720)));
        assert_eq!(
            p.purchase(Title::Weapon(Supply::Ammo)),
            Err(Refusal::Invalid)
        );
        assert!(!p.select_owned(Some(Supply::Marksman)));
        assert_eq!(p, untouched);
        // The unguarded ferry can finance a permit with the free PM.
        for _ in 0..4 {
            complete(&mut p, Flight::Ferry);
        }
        let saved = p.cash;
        p.purchase(Title::Permit).unwrap();
        assert_eq!(p.purchase(Title::Permit), Err(Refusal::Owned));
        assert!(p.armory().licensed());
        assert_eq!(p.cash, saved - 960);
        assert!(!p.armory().owns(Supply::Breaker));
        let balance = p.cash;
        assert!(matches!(
            p.purchase(Title::Weapon(Supply::Breaker)),
            Err(Refusal::Short(_))
        ));
        assert_eq!(p.cash, balance);
        for gun in Supply::GUNS {
            let title = Title::Weapon(gun);
            let price = title.price().unwrap();
            assert_eq!(price, gun.offer().1 * 12);
            p.cash = price;
            p.purchase(title).unwrap();
            assert_eq!(p.cash, 0);
            assert_eq!(p.purchase(title), Err(Refusal::Owned));
            assert_eq!(p.armory().selected(), Some(gun));
            let mut d = p.depart(Flight::Vault, None).unwrap();
            assert_eq!(d.dock_balance(), Some(0));
            assert_eq!(d.weapon_name(), gun.offer().0);
            assert!(!d.buy(gun));
            assert!(!d.buy(Supply::Plates));
            d.squad.patient.impact_at(0, None, 1000., 1);
            let receipt = p.settle(&d).unwrap();
            assert!(receipt.lost);
            assert_eq!(receipt.expenses, 0);
            assert!(p.settle(&d).is_none());
            p = Payroll::decode(&p.encode()).unwrap();
            let next = p.depart(Flight::Ferry, None).unwrap();
            assert_eq!(next.weapon_name(), gun.offer().0);
            assert_eq!(next.ammo(), d.ammo());
            assert_eq!(p.cash, 0);
        }
        assert_eq!(p.debt, 1800);
        assert!(Supply::GUNS.into_iter().all(|gun| p.armory().owns(gun)));
        assert!(p.select_owned(None));
        let mut d = p.depart(Flight::Tanker, None).unwrap();
        assert!(d.pistol());
        assert!(d.buy(Supply::Rifle));
        assert_eq!(d.dock_balance(), Some(0));
        assert!(p.select_owned(Some(Supply::Carbine)));
        assert_eq!(p.depart(Flight::Story, None).unwrap().weapon_name(), "C24");
    }

    #[test]
    fn rental_does_not_overwrite_a_locker_or_allow_double_spending() {
        let mut p = Payroll {
            cash: 960 + 1920 + 185 + 120,
            ..Default::default()
        };
        let mut old = p.launch();
        old.interact();
        p.purchase(Title::Permit).unwrap();
        p.purchase(Title::Weapon(Supply::Rifle)).unwrap();
        assert!(p.settle(&old).is_none());
        assert!(p.buy_meal(Some(Supply::Breaker)));
        let mut d = p.depart(Flight::Relay, Some(Supply::Breaker)).unwrap();
        assert!(d.shotgun());
        assert_eq!(d.dock_balance(), Some(0));
        d.interact();
        assert_eq!(p.settle(&d).unwrap().expenses, 185);
        assert_eq!(p.cash, 0);
        assert_eq!(
            p.depart(Flight::Vault, None).unwrap().weapon_name(),
            "WF516"
        );
        assert!(!p.armory().owns(Supply::Breaker));
        p.cash = 120;
        assert!(p.buy_meal(Some(Supply::Rifle)));
        assert_eq!(p.cash, 0);
    }

    #[test]
    fn previous_checkpoint_preserves_relay_and_never_implies_a_title() {
        let mut p = Payroll::default();
        complete(&mut p, Flight::Relay);
        let old = p
            .encode()
            .lines()
            .take(7)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON8", 1);
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        let base = old.replacen("NOON8", "NOON9", 1);
        for tail in [
            "",
            "0 0",
            "0 0 0 1 1",
            "0 0 1 16 0",
            "0 0 1 1 2",
            "0 0 1 3 3",
            "0 0 2 0 0",
            "0 0 1 0 0 0",
            "16 0 1 0 0",
        ] {
            assert!(
                Payroll::decode(&format!("{base} {tail}")).is_none(),
                "{tail}"
            );
        }
    }

    #[test]
    fn vault_requires_both_seals_and_pays_only_at_the_airlock() {
        let mut p = Payroll::default();
        let mut d = p.depart(Flight::Vault, None).unwrap();
        assert_eq!(d.hostile_count(), 8);
        for a in d.enemy_frames() {
            assert!(!d.arena.line_clear(SPAWN, a.pos), "{:?}", a.pos);
        }
        let sites = Site::Vault.loot();
        for i in [4, 2] {
            d.player.position = sites[i];
            assert_eq!(d.action(), Some(Action::Locked));
            d.interact();
            assert_eq!(d.objective(), Some((1, true)));
        }
        for i in [1, 2] {
            d.player.position = sites[i];
            d.interact();
            d.step(Default::default(), 1. / 120.);
            assert!(d.take_audio().alarm);
            d.step(Default::default(), 1. / 120.);
            assert!(!d.take_audio().alarm);
            assert_eq!(d.cargo(), 0);
        }
        d.player.position = sites[4];
        d.interact();
        assert_eq!(d.cargo(), 860);
        assert!(p.settle(&d).is_none());
        d.squad.patient.impact_at(0, None, 1000., 1);
        assert_eq!(p.settle(&d).unwrap().gross, 0);
        assert_eq!(p.book.serial(Flight::Vault), 1);
        let r = complete(&mut p, Flight::Vault);
        assert_eq!((r.gross, r.paid), (860, 450));
        assert!(p.last.unwrap().live_seal);
        assert_eq!(p.last.unwrap().premium, 510);
        assert_eq!(p.book.serial(Flight::Vault), 2);
        assert_eq!(
            p.book.order(Flight::Vault).unwrap().task.next(0),
            Some((2, true))
        );
        assert_eq!(p.book.serial(Flight::Relay), 1);
        assert_eq!(p.book.done(), 0);
    }

    #[test]
    fn cut_power_silences_both_seals_and_stays_cut_until_a_new_contract() {
        let mut pay = Payroll::default();
        let mut d = pay.depart(Flight::Vault, None).unwrap();
        d.player.position = Site::Vault.loot()[0];
        d.interact();
        assert!(!d.guide_powered());
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().gross, 0);
        assert_eq!(pay.freight.count(0), 1);
        assert!(pay.dispatch(pay.waybill(freight::Order::Clear).unwrap()));
        assert_eq!(pay.cash, ADVANCE + 80);
        pay = Payroll::decode(&pay.encode()).unwrap();
        assert!(!pay.book.vault_powered());
        let mut d = pay.depart(Flight::Vault, None).unwrap();
        for i in [1, 2, 4] {
            d.player.position = Site::Vault.loot()[i];
            d.interact();
            d.step(Default::default(), 1. / 120.);
            assert!(!d.take_audio().alarm);
        }
        assert!(d.fulfilled());
        assert_eq!(d.live_bonus(), 0);
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().gross, 620);
        assert!(pay.book.vault_powered());
        assert_eq!(complete(&mut pay, Flight::Vault).gross, 860);
    }

    #[test]
    fn recovered_gear_uses_each_guards_role_and_counts_each_identity_once() {
        let mut p = Payroll::default();
        let mut d = p.depart(Flight::Vault, None).unwrap();
        for i in (0..8).rev() {
            let a = &mut d.squad.team[i];
            a.health = 0;
            a.down = 1.;
            d.player.position = Vec2::new(13.5, 4.5);
            a.pos = d.player.position;
            assert_eq!(d.action(), Some(Action::Recover(i)));
            d.interact();
            assert!(d.action().is_none());
        }
        assert_eq!(d.weapon_name(), "C24");
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(p.settle(&d).unwrap().gross, 0);
        assert_eq!(p.freight.count(5), 8);
        let ticket = p.waybill(freight::Order::Clear).unwrap();
        assert_eq!(ticket.gross, 8 * 180);
        assert!(p.dispatch(ticket));
        assert!(!p.dispatch(ticket));
        assert_eq!(p.last.unwrap().trophies, 0);
        assert_eq!(Payroll::decode(&p.encode()), Some(p));
    }

    #[test]
    fn relay_alarm_and_payout_survive_independent_checkpoints() {
        let mut p = Payroll::default();
        let old = p
            .encode()
            .lines()
            .take(6)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON7", 1);
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        let mut d = p.depart(Flight::Relay, None).unwrap();
        assert_eq!(d.objective(), Some((1, true)));
        assert_eq!(d.hostile_count(), 6);
        for a in d.enemy_frames() {
            assert!(!d.arena.line_clear(super::SPAWN, a.pos));
        }
        d.player.position = Site::Relay.loot()[1];
        d.interact();
        d.step(Default::default(), 1. / 120.);
        assert!(d.take_audio().alarm);
        d.step(Default::default(), 1. / 120.);
        assert!(!d.take_audio().alarm);
        assert_eq!(d.objective(), Some((4, false)));
        assert_eq!(d.cargo(), 0);
        d.player.position = super::SPAWN;
        d.interact();
        assert_eq!(p.settle(&d).unwrap().gross, 0);
        let mut p = Payroll::decode(&p.encode()).unwrap();
        assert_eq!(complete(&mut p, Flight::Relay).gross, 470);
        assert_eq!(p.book.serial(Flight::Relay), 2);
        assert_eq!(p.book.serial(Flight::Tanker), 1);
        assert_eq!(
            p.book.order(Flight::Relay).unwrap().task.next(0),
            Some((2, true))
        );
        assert_eq!(p.book.done(), 0);
        assert!(Payroll::decode(&p.encode().replace("\n0 1\n", "\n16 1\n")).is_none());
    }
    fn complete(pay: &mut Payroll, flight: Flight) -> Receipt {
        let mut d = pay.depart(flight, None).unwrap();
        let order = pay.book.order(flight).unwrap();
        assert_eq!(d.enemy_frames().count(), order.guards);
        assert_eq!(d.kills(), 0);
        for step in 0..3 {
            let Some((i, scan)) = order.task.next(step) else {
                break;
            };
            d.player.position = order.site.loot()[i];
            assert!(d.arena.walkable(d.player.position));
            assert_eq!(d.action(), Some(Action::Work(i, scan)));
            d.interact();
            assert!(d.action().is_none());
        }
        assert!(d.fulfilled());
        assert_eq!(d.signal(), Some(order.signal));
        assert!(pay.settle(&d).is_none());
        d.player.position = SPAWN;
        d.interact();
        let receipt = pay.settle(&d).unwrap();
        assert!(receipt.fulfilled);
        assert!(pay.settle(&d).is_none());
        *pay = Payroll::decode(&pay.encode()).unwrap();
        receipt
    }

    #[test]
    fn dock_slip_is_itemised_persisted_and_never_spendable_twice() {
        let mut p = Payroll::default();
        let old = format!("NOON4 240 0 0 0 0 0 0 0 0 {}", p.book.encode());
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        let mut d = p.launch();
        let m = d.shift.as_mut().unwrap();
        m.bag = 9;
        m.recovered = 0b101;
        m.returned = true;
        let receipt = p.settle(&d).unwrap();
        let slip = p.last.unwrap();
        assert_eq!(slip.items().collect::<Vec<_>>(), vec![0, 3]);
        assert_eq!(slip.trophies, 2);
        assert_eq!(slip.gross(), 80 + 60 + 360);
        assert_eq!(slip.gross(), receipt.gross);
        let mut saved = Payroll::decode(&p.encode()).unwrap();
        assert_eq!(saved, p);
        assert!(saved.settle(&d).is_none());
        assert_eq!(saved, p);
        complete(&mut p, Flight::Story);
        assert!(p.book.pending());
        assert_eq!(p.last.unwrap().gross(), 0);
        p.decide(Decision::Sell).unwrap();
        assert_eq!(p.last.unwrap().premium, 240);
        let before = p.clone();
        assert!(p.decide(Decision::Sell).is_none());
        assert_eq!(Payroll::decode(&p.encode()), Some(before));
    }
    #[test]
    fn all_orders_survive_restart_and_each_final_deed_requires_its_own_evidence() {
        for ending in Ending::ALL {
            let mut pay = Payroll::default();
            for n in 1..=JOBS.len() {
                assert_eq!(pay.book.done(), n - 1);
                let keep = match ending {
                    Ending::Weight => false,
                    Ending::Relief => n == 4,
                    Ending::Port => true,
                    Ending::Freedom => n == 16,
                };
                if matches!(n, 21 | 23) {
                    assert_eq!(
                        pay.book.order(Flight::Story).unwrap().guards == 0,
                        ending == Ending::Port
                    );
                }
                if n == 22 {
                    assert_eq!(
                        pay.book.order(Flight::Story).unwrap().guards,
                        if ending == Ending::Port { 2 } else { 4 }
                    );
                }
                let before = pay.cash;
                assert_eq!(complete(&mut pay, Flight::Story).gross, 0);
                assert!(pay.book.pending());
                assert!(pay.depart(Flight::Ferry, None).is_none());
                let choice = if n == JOBS.len() {
                    assert!(pay.decide(Decision::Sell).is_none());
                    if ending != Ending::Port {
                        assert!(pay.decide(Decision::Sign(Ending::Port)).is_none());
                    }
                    if ending != Ending::Freedom {
                        assert!(pay.decide(Decision::Sign(Ending::Freedom)).is_none());
                    }
                    if ending == Ending::Weight {
                        assert!(pay.decide(Decision::Sign(Ending::Relief)).is_none());
                    }
                    Decision::Sign(ending)
                } else if keep {
                    Decision::Keep
                } else {
                    Decision::Sell
                };
                pay.decide(choice).unwrap();
                assert!(pay.decide(choice).is_none());
                assert_eq!(pay.cash, before + if keep { 0 } else { JOBS[n - 1].price });
                pay = Payroll::decode(&pay.encode()).unwrap();
            }
            assert_eq!(pay.book.ending(), Some(ending));
            assert!(pay.depart(Flight::Story, None).is_none());
            assert!(complete(&mut pay, Flight::Ferry).gross > 0);
        }
    }

    #[test]
    fn wreck_remembers_partial_salvage_and_only_replaces_its_own_signal() {
        let mut pay = Payroll::default();
        let mut d = pay.depart(Flight::Ferry, None).unwrap();
        for _ in 0..120 {
            d.step(Default::default(), 1. / 120.);
        }
        assert_eq!(d.hostile_count(), 0);
        d.player.position = Site::Ferry.loot()[0];
        d.interact();
        d.player.position = SPAWN;
        d.interact();
        assert!(!d.guide_powered());
        assert_eq!(pay.settle(&d).unwrap().gross, 0);
        assert_eq!(pay.freight.count(0), 1);
        assert!(pay.dispatch(pay.waybill(freight::Order::Clear).unwrap()));
        assert_eq!(pay.cash, ADVANCE + 80);
        pay = Payroll::decode(&pay.encode()).unwrap();
        assert_eq!(
            pay.depart(Flight::Ferry, None)
                .unwrap()
                .station()
                .unwrap()
                .1,
            1
        );
        assert_eq!(
            pay.depart(Flight::Story, None)
                .unwrap()
                .station()
                .unwrap()
                .1,
            0
        );
        assert_eq!(complete(&mut pay, Flight::Ferry).gross, 160 + 70);
        assert_eq!(pay.book.serial(Flight::Ferry), 2);
        assert_eq!(pay.book.serial(Flight::Tanker), 1);
        assert_eq!(pay.book.done(), 0);
        assert_eq!(
            pay.depart(Flight::Ferry, None)
                .unwrap()
                .station()
                .unwrap()
                .1,
            0
        );
        assert_eq!(complete(&mut pay, Flight::Tanker).gross, 110 + 190);
    }

    #[test]
    fn death_after_scan_or_pickup_drops_evidence_and_charges_supplies_once() {
        let mut pay = Payroll::default();
        let mut d = pay.depart(Flight::Story, Some(Supply::Marksman)).unwrap();
        assert_eq!(d.weapon_name(), "L12");
        d.player.position = ITEMS[1].pos;
        assert_eq!(d.action(), Some(Action::Locked));
        d.interact();
        assert_eq!(d.cargo(), 0);
        for i in [0, 1] {
            d.player.position = ITEMS[i].pos;
            d.interact();
        }
        assert!(d.fulfilled());
        d.squad.patient.impact_at(0, None, 1000., 1);
        let r = pay.settle(&d).unwrap();
        assert!(r.lost && !r.fulfilled && r.expenses == 210);
        assert_eq!((pay.cash, pay.debt), (30, 450));
        assert!(!pay.book.pending());
        assert!(pay.depart(Flight::Story, Some(Supply::Carbine)).is_none());
        complete(&mut pay, Flight::Story);
        assert_eq!(pay.decide(Decision::Sell).unwrap().paid, 240);
        assert_eq!((pay.cash, pay.debt), (30, 210));
    }

    #[test]
    fn meal_reserves_the_loadout_and_lasts_for_exactly_one_settlement() {
        let mut p = Payroll::default();
        let old = format!("NOON3 240 0 0 0 0 0 0 {}", p.book.encode());
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        assert!(!p.buy_meal(Some(Supply::Rifle)));
        assert!(p.buy_meal(Some(Supply::Carbine)));
        assert!(!p.buy_meal(None));
        let mut p = Payroll::decode(&p.encode()).unwrap();
        assert_eq!(p.cash, 120);
        let mut d = p.depart(Flight::Story, Some(Supply::Carbine)).unwrap();
        let mut fasted = Drill::default();
        for test in [&mut d, &mut fasted] {
            test.squad.patient.step(1., true);
            test.squad.patient.step(1., false);
        }
        assert!((d.medical_telemetry()[26] - fasted.medical_telemetry()[26] - 2.5).abs() < 0.001);
        assert!(p.settle(&d).is_none() && p.meal);
        d.squad.patient.impact_at(0, None, 1000., 1);
        assert!(p.settle(&d).unwrap().lost);
        assert!(p.settle(&d).is_none());
        let p = Payroll::decode(&p.encode()).unwrap();
        assert_eq!((p.cash, p.debt, p.meal, p.returns), (10, 450, false, 1));
    }
    #[test]
    fn migration_pays_one_advance_and_rejects_impossible_logbooks() {
        let p = Payroll::decode("NOON2 15 80 31 31 31 15 2").unwrap();
        assert_eq!((p.cash, p.debt), (255, 80));
        assert_eq!(
            p.depart(Flight::Story, None).unwrap().objective(),
            Some((0, true))
        );
        assert_eq!(Payroll::decode(&p.encode()), Some(p));
        for tail in [
            "25 0 0 0 0 0 0 0 0",
            "0 1 0 0 0 0 0 0 0",
            "0 0 0 0 2 0 0 0 0",
            "0 0 1 3 0 0 0 0 0",
        ] {
            assert!(Payroll::decode(&format!("NOON3 1 0 0 0 0 0 0 {tail}")).is_none());
        }
    }

    #[test]
    fn shaft_ore_requires_an_uninterrupted_cut_and_a_return() {
        let mut p = Payroll::default();
        let legacy = p
            .encode()
            .lines()
            .take(9)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON9", 1);
        assert_eq!(Payroll::decode(&legacy), Some(p.clone()));
        for (flight, expected) in [(Flight::Mine, 590), (Flight::Pit, 870)] {
            let mut d = p.depart(flight, None).unwrap();
            let nodes = d.site().unwrap().loot();
            d.player.position = nodes[4];
            assert_eq!(d.action(), Some(Action::Locked));
            while let Some((i, true)) = d.objective() {
                d.player.position = nodes[i];
                d.interact();
            }
            d.player.position = nodes[4];
            d.interact();
            assert!(d.advance_bore(0.02, false));
            let motor = d.take_audio();
            assert!(motor.drill_motor && !motor.is_empty());
            assert!(!d.advance_bore(0.02, true));
            assert!(!d.fulfilled());
            d.interact();
            d.player.position = SPAWN;
            assert!(!d.advance_bore(0.02, false));
            d.player.position = nodes[4];
            d.interact();
            for _ in 0..490 {
                d.advance_bore(1. / 120., false);
            }
            assert!(d.fulfilled());
            assert_eq!(d.cargo(), expected);
            let mut fatal = d.clone();
            let mut alternate = p.clone();
            fatal.squad.patient.impact_at(0, None, 1000., 1);
            assert_eq!(alternate.settle(&fatal).unwrap().gross, 0);
            assert_eq!(alternate.debt, p.debt + 450);
            assert!(!alternate.last.unwrap().ore);
            assert_eq!(alternate.book.serial(flight), 1);
            assert_eq!(Payroll::decode(&alternate.encode()), Some(alternate));
            assert_eq!(d.action(), None);
            assert!(p.settle(&d).is_none());
            d.player.position = SPAWN;
            d.interact();
            assert_eq!(p.settle(&d).unwrap().gross, expected);
            assert!(p.settle(&d).is_none());
            assert!(p.last.unwrap().ore);
            assert_eq!(p.book.serial(flight), 2);
            assert_eq!(Payroll::decode(&p.encode()), Some(p.clone()));
        }
    }
}
