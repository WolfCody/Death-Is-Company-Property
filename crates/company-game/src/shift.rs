//! Contract 001. All distances refer to the live physics body.
use super::{Drill, SPAWN};
use wolf_engine::{noon::Site, Vec2};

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
    sold: [u8; 3],
    pub site: Site,
    closed: u64,
}
#[derive(Clone, Debug)]
pub(super) struct Manifest {
    run: u64,
    site: Site,
    rifle: bool,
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
}
impl Payroll {
    /// Only closed shifts are checkpointed. The live session is kept in RAM.
    pub fn encode(&self) -> String {
        format!(
            "NOON2\n{} {} {} {} {} {} {}\n",
            self.cash,
            self.debt,
            self.sold[0],
            self.sold[1],
            self.sold[2],
            self.closed,
            self.site.index()
        )
    }
    pub fn decode(raw: &str) -> Option<Self> {
        let mut f = raw.split_whitespace();
        let version = f.next()?;
        let cash = f.next()?.parse().ok()?;
        let debt = f.next()?.parse().ok()?;
        let sold0 = f.next()?.parse().ok()?;
        let (sold, closed, site) = match version {
            "NOON1" => ([sold0, 0, 0], f.next()?.parse().ok()?, Site::Noon),
            "NOON2" => (
                [sold0, f.next()?.parse().ok()?, f.next()?.parse().ok()?],
                f.next()?.parse().ok()?,
                *Site::ALL.get(f.next()?.parse::<usize>().ok()?)?,
            ),
            _ => return None,
        };
        (cash >= 0
            && debt >= 0
            && sold.iter().all(|&v| v < 32)
            && closed < u64::MAX
            && f.next().is_none())
        .then_some(Self {
            cash,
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
                missing: self.sold[site.index()],
                rifle: false,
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
        if m.run != self.closed + 1 || !(lost || m.returned) {
            return None;
        }
        self.closed = m.run;
        let gross = if lost {
            self.debt = self.debt.saturating_add(450);
            0
        } else {
            self.sold[m.site.index()] |= m.bag;
            self.site = m.site.next();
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
    Recover(usize),
}
impl Drill {
    pub fn site(&self) -> Option<Site> {
        self.shift.as_ref().map(|m| m.site)
    }
    pub fn pistol(&self) -> bool {
        self.shift.as_ref().is_some_and(|m| !m.rifle)
    }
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
                .sum::<i64>()
                + i64::from(m.recovered.count_ones()) * 180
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
        let site = self.site()?;
        site.loot()
            .into_iter()
            .enumerate()
            .find(|(i, v)| missing & (1 << i) == 0 && near(*v))
            .map(|(i, _)| Action::Take(i))
            .or_else(|| {
                self.squad
                    .team
                    .iter()
                    .enumerate()
                    .find(|(_, a)| a.health == 0 && a.down > 0.9 && !a.looted && near(a.pos))
                    .map(|(i, _)| Action::Recover(i))
            })
    }
    pub fn interact(&mut self) {
        if let (Some(a), Some(m)) = (self.action(), self.shift.as_mut()) {
            match a {
                Action::Dock => m.returned = true,
                Action::Take(i) => m.bag |= 1 << i,
                Action::Recover(i) => {
                    let a = &mut self.squad.team[i];
                    a.looted = true;
                    m.recovered |= 1 << i;
                    let ammo = a.magazine();
                    if !m.rifle {
                        m.rifle = true;
                        self.weapon = wolf_engine::guntest_weapon::WeaponState::new(
                            wolf_engine::guntest_weapon::AK102_GAMEPLAY_PROFILE,
                            ammo,
                            30,
                        )
                        .expect("valid recovered rifle");
                        self.weapon_frame = Default::default();
                        self.visual_bolt_left = 0.;
                    } else {
                        self.weapon.add_reserve(ammo + 30);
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
        assert_eq!(old.cash, 80);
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
