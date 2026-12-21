// SPDX-License-Identifier: GPL-3.0-or-later
//! Dock 06. Cargo is moved once from a live flight into a bonded warehouse.
//! A dispatch ticket commits only against the exact stock and rates quoted.
use super::{Payroll, ITEMS};
use crate::belt::{price, Case};
pub const GOODS: [&str; 10] = [
    "ОБМОТКА",
    "ЗАМОК",
    "МОТОР",
    "КОНСЕРВЫ",
    "РЕЛЕ",
    "ТРОФЕИ",
    "ЖЕЛЕЗО",
    "ЛЁД",
    "КОБАЛЬТ",
    "УТИЛЬ",
];
pub const CUSTOMERS: [&str; 3] = ["ДОК 06", "ВЕРФЬ", "АРТЕЛЬ"];
pub const RESERVE_COST: i64 = 75;
pub const MAX_RESERVES: u8 = 3;
type Load = [u32; GOODS.len()];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Clear,
    Lot { item: usize, buyer: usize },
    Rush,
    Recycle(usize),
    Buy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub order: Order,
    pub units: u64,
    pub gross: i64,
    pub debt: i64,
    pub net: i64,
    contents: Load,
    serial: u64,
}

impl Quote {
    pub fn first_item(self) -> Option<usize> {
        self.contents.iter().position(|&n| n != 0)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Freight {
    stock: Load,
    // Waybill history is deliberately separate from sellable quantities.
    pub intake: [u8; 10],
    pub cylinders: u8,
    pub orders: u32,
    pub batches: u32,
    demand: Option<usize>,
    serial: u64,
}
impl Freight {
    pub fn count(&self, i: usize) -> u32 {
        self.stock.get(i).copied().unwrap_or_default()
    }
    pub fn total(&self) -> u64 {
        self.stock.iter().map(|&q| u64::from(q)).sum()
    }
    pub fn incoming(&self) -> u32 {
        self.intake.iter().map(|&x| u32::from(x)).sum()
    }
    pub fn rush(&self) -> Option<usize> {
        self.demand
    }
    pub fn rank(&self) -> u8 {
        match self.orders {
            0..=1 => 0,
            2..=4 => 1,
            _ => 2,
        }
    }
    pub fn bonus_seconds(&self) -> u8 {
        self.rank() * 10
    }
    pub(super) fn receive(&mut self, load: [u8; 10]) {
        self.intake = load;
        if self.incoming() == 0 {
            return;
        }
        for (n, q) in self.stock.iter_mut().zip(load) {
            *n = n.saturating_add(u32::from(q));
        }
        let start = (self.batches % 10) as usize;
        self.demand = (0..10).map(|i| (i + start) % 10).find(|&i| load[i] > 0);
        self.batches = self.batches.saturating_add(1);
        self.serial = self.serial.wrapping_add(1);
    }
    pub(super) fn encode(&self) -> String {
        let mut s = format!(
            "{} {} {} {} {}",
            self.serial,
            self.batches,
            self.orders,
            self.cylinders,
            self.demand.unwrap_or(10)
        );
        for q in self.stock.into_iter().chain(self.intake.map(u32::from)) {
            s.push(' ');
            s.push_str(&q.to_string());
        }
        s
    }
    pub(super) fn decode<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let mut c = Self {
            serial: f.next()?.parse().ok()?,
            batches: f.next()?.parse().ok()?,
            orders: f.next()?.parse().ok()?,
            cylinders: f.next()?.parse().ok()?,
            demand: match f.next()?.parse::<usize>().ok()? {
                10 => None,
                n if n < 10 => Some(n),
                _ => return None,
            },
            ..Self::default()
        };
        for n in &mut c.stock {
            *n = f.next()?.parse().ok()?;
        }
        for q in &mut c.intake {
            *q = f.next()?.parse().ok()?;
        }
        // A belt shipment can contain up to 13 loose units. Deck loot
        // travels with at most one material rack and one ice canister.
        let valid_load = if c.intake[..6].iter().any(|&n| n != 0) {
            let [iron, ice, cobalt, scrap] = [c.intake[6], c.intake[7], c.intake[8], c.intake[9]];
            ice <= 1
                && matches!(
                    (iron, cobalt, scrap),
                    (0..=3, 0, 0) | (0, 1..=2, 0) | (0, 0, 1..=2)
                )
        } else {
            c.incoming() <= 13
        };
        (c.cylinders <= MAX_RESERVES
            && c.orders <= c.batches
            && valid_load
            && c.intake[..5].iter().all(|&v| v <= 1)
            && c.intake[5] <= 8
            && c.demand.is_none_or(|i| c.count(i) > 0)
            && (c.batches != 0 || (c.total() == 0 && c.incoming() == 0)))
            .then_some(c)
    }
}
impl Payroll {
    pub fn bid(&self, item: usize, buyer: usize) -> Option<i64> {
        let base = match item {
            0..=4 => ITEMS[item].price,
            5 => 180,
            6..=9 => price(item - 6, self.belt.ruling == Case::Passenger),
            _ => return None,
        };
        // Guaranteed local floor. Remote bids trade off distance and shortages.
        let phase = (self.freight.batches as usize % 6 + item * 5) % 6;
        let pct = match buyer {
            0 => 100,
            1 => [138, 115, 89, 127, 95, 108][phase],
            2 => [93, 121, 144, 101, 130, 96][phase],
            _ => return None,
        };
        Some((base * pct + 50) / 100)
    }
    pub fn waybill(&self, order: Order) -> Option<Quote> {
        let c = &self.freight;
        let mut contents = [0; 10];
        let gross = match order {
            Order::Clear if c.total() != 0 => {
                contents = c.stock;
                contents
                    .iter()
                    .enumerate()
                    .map(|(i, &n)| self.bid(i, 0).unwrap() * i64::from(n))
                    .sum()
            }
            Order::Lot { item, buyer } if c.count(item) > 0 => {
                contents[item] = c.count(item);
                self.bid(item, buyer)? * i64::from(c.count(item))
            }
            Order::Rush => {
                let i = c.rush()?;
                if c.count(i) == 0 {
                    return None;
                }
                contents[i] = 1;
                self.bid(i, 0)? + 100
            }
            Order::Recycle(i @ (0 | 6 | 7)) if c.cylinders < MAX_RESERVES && c.count(i) > 0 => {
                contents[i] = 1;
                0
            }
            Order::Buy if c.cylinders < MAX_RESERVES && self.cash >= RESERVE_COST => -RESERVE_COST,
            _ => return None,
        };
        let debt = self.debt.min(gross.max(0));
        Some(Quote {
            order,
            contents,
            units: contents.iter().map(|&n| u64::from(n)).sum(),
            gross,
            debt,
            net: gross - debt,
            serial: c.serial,
        })
    }
    pub fn dispatch(&mut self, ticket: Quote) -> bool {
        if self.waybill(ticket.order) != Some(ticket) {
            return false;
        }
        let c = &mut self.freight;
        for (q, n) in c.stock.iter_mut().zip(ticket.contents) {
            *q -= n;
        }
        if ticket.order == Order::Rush {
            c.orders = c.orders.saturating_add(1);
            c.demand = None;
        }
        if c.demand.is_some_and(|i| c.count(i) == 0) {
            c.demand = None;
        }
        if matches!(ticket.order, Order::Buy | Order::Recycle(_)) {
            c.cylinders += 1;
        }
        c.serial = c.serial.wrapping_add(1);
        if ticket.gross < 0 {
            self.cash += ticket.gross;
        } else {
            self.credit(ticket.gross);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sealed_quote_cannot_pay_twice_and_changed_orders_are_refused() {
        let mut p = Payroll {
            debt: 75,
            ..Payroll::default()
        };
        p.freight.receive([1, 0, 0, 0, 0, 2, 0, 0, 0, 0]);
        let all = p.waybill(Order::Clear).unwrap();
        let rush = p.waybill(Order::Rush).unwrap();
        assert_eq!((rush.gross, rush.debt, rush.net), (180, 75, 105));
        assert!(p.dispatch(rush));
        assert!(!p.dispatch(rush));
        assert!(!p.dispatch(all));
        assert_eq!(p.freight.count(5), 2);
        assert_eq!(p.freight.orders, 1);
        assert!(p.waybill(Order::Rush).is_none());
        let mut q = p.waybill(Order::Lot { item: 5, buyer: 2 }).unwrap();
        q.gross += 1;
        assert!(!p.dispatch(q));
        let saved = Payroll::decode(&p.encode()).unwrap();
        assert_eq!(p, saved);
        assert_eq!(p.cash, 345);
        assert!(p.dispatch(p.waybill(Order::Clear).unwrap()));
        assert_eq!(p.cash, 705);
        assert_eq!(p.freight.total(), 0);
    }
    #[test]
    fn supplies_use_real_materials_and_never_overdraw() {
        let mut p = Payroll::default();
        p.freight.receive([0, 0, 0, 0, 0, 0, 2, 1, 0, 0]);
        for i in [7, 6, 6] {
            assert!(p.dispatch(p.waybill(Order::Recycle(i)).unwrap()));
        }
        assert_eq!(p.freight.total(), 0);
        assert!(p.waybill(Order::Buy).is_none());
        assert_eq!(p.freight.cylinders, 3);
        assert_eq!(p.cash, 240);
        assert!(p.waybill(Order::Recycle(usize::MAX)).is_none());
        assert_eq!(Payroll::decode(&p.encode()), Some(p));
    }
    #[test]
    fn mixed_shipments_respect_rack_capacity_without_limiting_belt_ice() {
        let mut p = Payroll::default();
        for load in [
            [1, 1, 1, 1, 1, 8, 3, 1, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 13, 0, 0],
        ] {
            p.freight.receive(load);
            assert_eq!(Payroll::decode(&p.encode()).as_ref(), Some(&p));
        }
        for load in [
            [0, 0, 1, 0, 0, 0, 0, 2, 0, 0],
            [0, 0, 0, 0, 0, 1, 1, 1, 1, 0],
        ] {
            p.freight.receive(load);
            assert!(Payroll::decode(&p.encode()).is_none());
        }
    }
    #[test]
    fn old_paid_shipments_do_not_reappear_and_new_reserves_persist() {
        let mut p = Payroll::default();
        let encoded = p.encode();
        let old = encoded
            .lines()
            .take(10)
            .collect::<Vec<_>>()
            .join("\n")
            .replacen("NOON12", "NOON10", 1);
        assert_eq!(Payroll::decode(&old), Some(p.clone()));
        assert!(p.dispatch(p.waybill(Order::Buy).unwrap()));
        assert_eq!(p.cash, 165);
        assert_eq!(p.freight.cylinders, 1);
        assert_eq!(Payroll::decode(&p.encode()), Some(p));
    }
    #[test]
    fn back_to_back_intakes_rotate_prices_without_farming_empty_docks() {
        let mut p = Payroll::default();
        let before = p.bid(1, 2);
        p.freight.receive([0; 10]);
        assert_eq!(p.bid(1, 2), before);
        for _ in 0..5 {
            p.freight.receive([0, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
            let q = p.waybill(Order::Rush).unwrap();
            assert!(p.dispatch(q));
        }
        assert_eq!(p.freight.bonus_seconds(), 20);
        assert_ne!(p.bid(1, 2), before);
        assert!(Payroll::decode(p.encode().trim_end().rsplit_once(' ').unwrap().0).is_none());
    }
}
