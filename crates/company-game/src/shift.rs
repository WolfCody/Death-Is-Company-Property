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
#[derive(Default, Debug, Clone, PartialEq, Eq)]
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
    /// Only closed shifts are checkpointed. The live session is kept in RAM.
    pub fn encode(&self) -> String {
        format!(
            "NOON1\n{} {} {} {}\n",
            self.cash, self.debt, self.sold, self.closed
        )
    }
    pub fn decode(raw: &str) -> Option<Self> {
        let mut fields = raw.split_whitespace();
        if fields.next()? != "NOON1" {
            return None;
        }
        let record = Self {
            cash: fields.next()?.parse().ok()?,
            debt: fields.next()?.parse().ok()?,
            sold: fields.next()?.parse().ok()?,
            closed: fields.next()?.parse().ok()?,
        };
        (record.cash >= 0
            && record.debt >= 0
            && record.sold < 32
            && record.closed < u64::MAX
            && fields.next().is_none())
        .then_some(record)
    }
    pub fn launch(&self) -> Drill {
        let mut d = Drill {
            shift: Some(Manifest {
                run: self.closed + 1,
                missing: self.sold,
                bag: 0,
                returned: false,
            }),
            ..Default::default()
        };
        for (i, &wall) in wolf_engine::noon::collision_grid().iter().enumerate() {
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
        d.squad.station = true;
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
        d.player.position = ITEMS[0].pos;
        d.interact();
        d.player.position = SPAWN;
        d.interact();
        pay.settle(&d).unwrap();
        assert_eq!(Payroll::decode(&pay.encode()), Some(pay));
        assert!(Payroll::decode("NOON1 -1 0 0 0").is_none());
        assert!(Payroll::decode("NOON1 1 0 32 0").is_none());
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
