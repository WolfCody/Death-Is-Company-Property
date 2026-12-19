//! Contract 001. All distances refer to the live physics body.
use super::{Drill, SPAWN};
use wolf_engine::Vec2;

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub name: &'static str,
    pub pos: Vec2,
    pub price: i64,
}
pub const ITEMS: [Item; 5] = [
    Item {
        name: "COIL",
        pos: Vec2::new(13.5, 6.5),
        price: 80,
    },
    Item {
        name: "LOCK",
        pos: Vec2::new(22.5, 5.5),
        price: 240,
    },
    Item {
        name: "MOTOR",
        pos: Vec2::new(18.5, 14.5),
        price: 160,
    },
    Item {
        name: "SOUP",
        pos: Vec2::new(7.5, 17.5),
        price: 60,
    },
    Item {
        name: "RELAY",
        pos: Vec2::new(23.5, 22.5),
        price: 110,
    },
];
#[derive(Default, Debug, Clone)]
pub struct Payroll {
    pub cash: i64,
    pub debt: i64,
    sold: u8,
    closed: u64,
}
#[derive(Clone, Debug)]
pub(super) struct Manifest {
    run: u64,
    missing: u8,
    bag: u8,
    returned: bool,
}
#[derive(Debug, PartialEq)]
pub struct Receipt {
    pub lost: bool,
    pub gross: i64,
    pub paid: i64,
}
impl Payroll {
    pub fn launch(&self) -> Drill {
        Drill {
            shift: Some(Manifest {
                run: self.closed + 1,
                missing: self.sold,
                bag: 0,
                returned: false,
            }),
            ..Default::default()
        }
    }
    pub fn settle(&mut self, d: &Drill) -> Option<Receipt> {
        let m = d.shift.as_ref()?;
        let lost = d.health() == 0;
        if m.run != self.closed + 1 || !(lost || m.returned) {
            return None;
        }
        self.closed = m.run;
        let gross = if lost {
            self.debt = self.debt.saturating_add(450);
            0
        } else {
            self.sold |= m.bag;
            d.cargo()
        };
        let paid = self.debt.min(gross);
        self.debt -= paid;
        self.cash = self.cash.saturating_add(gross - paid);
        Some(Receipt { lost, gross, paid })
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Action {
    Take(usize),
    Dock,
}
impl Drill {
    pub fn station(&self) -> Option<(Vec2, u8)> {
        self.shift
            .as_ref()
            .map(|m| (self.player.position, m.missing | m.bag))
    }
    pub fn cargo(&self) -> i64 {
        self.shift.as_ref().map_or(0, |m| {
            ITEMS
                .iter()
                .enumerate()
                .filter(|(i, _)| m.bag & (1 << i) != 0)
                .map(|(_, v)| v.price)
                .sum()
        })
    }
    pub fn action(&self) -> Option<Action> {
        let (p, missing) = self.station()?;
        if self.health() == 0 || self.shift.as_ref()?.returned {
            return None;
        }
        let near = |q| p.distance(q) <= 1.15 && self.arena.line_clear(p, q);
        if near(SPAWN) {
            return Some(Action::Dock);
        }
        ITEMS
            .iter()
            .enumerate()
            .find(|(i, v)| missing & (1 << i) == 0 && near(v.pos))
            .map(|(i, _)| Action::Take(i))
    }
    pub fn interact(&mut self) {
        if let (Some(a), Some(m)) = (self.action(), self.shift.as_mut()) {
            match a {
                Action::Dock => m.returned = true,
                Action::Take(i) => m.bag |= 1 << i,
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
            d.squad.patient.wound(0, 100., 1);
        }
        assert_eq!(d.health(), 0);
        assert!(pay.settle(&d).unwrap().lost);
        assert!(pay.settle(&d).is_none());
        assert_eq!((pay.debt, pay.cash), (450, 0));
        let mut d = pay.launch();
        for v in ITEMS {
            d.player.position = v.pos;
            d.interact();
        }
        d.player.position = SPAWN;
        d.interact();
        assert_eq!(pay.settle(&d).unwrap().paid, 450);
        assert!(pay.settle(&d).is_none());
        assert_eq!((pay.debt, pay.cash), (0, 200));
        let mut d = pay.launch();
        d.player.position = ITEMS[0].pos;
        d.interact();
        assert_eq!(d.cargo(), 0);
    }
}
