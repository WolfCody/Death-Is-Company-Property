// SPDX-License-Identifier: GPL-3.0-or-later
//! The register belongs to the worker's soul. A rental belongs to one manifest.
use super::{Payroll, Supply};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Title {
    Permit,
    Weapon(Supply),
}

impl Title {
    pub fn price(self) -> Option<i64> {
        use Supply::*;
        Some(match self {
            Self::Permit => 960,
            Self::Weapon(Carbine) => 1320,
            Self::Weapon(Rifle) => 1920,
            Self::Weapon(Breaker) => 2220,
            Self::Weapon(Marksman) => 2520,
            Self::Weapon(Plates | Ammo) => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Invalid,
    Pending,
    Owned,
    Unlicensed,
    Short(i64),
}

// Permanent save IDs are independent of the supply panel order.
fn bit(gun: Supply) -> u8 {
    match gun {
        Supply::Rifle => 1,
        Supply::Carbine => 2,
        Supply::Marksman => 4,
        Supply::Breaker => 8,
        Supply::Plates | Supply::Ammo => 0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Armory {
    licensed: bool,
    registered: u8,
    selected: Option<Supply>,
}
impl Armory {
    pub fn licensed(self) -> bool {
        self.licensed
    }
    pub fn owns(self, gun: Supply) -> bool {
        self.registered & bit(gun) != 0
    }
    pub fn selected(self) -> Option<Supply> {
        self.selected
    }
    pub fn issue_cost(self, item: Supply) -> i64 {
        if self.owns(item) {
            0
        } else {
            item.offer().1
        }
    }
    pub(super) fn encode(self) -> String {
        format!(
            "{} {} {}",
            u8::from(self.licensed),
            self.registered,
            self.selected.map_or(0, bit)
        )
    }
    pub(super) fn decode<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let licensed = match f.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let registered: u8 = f.next()?.parse().ok()?;
        let id: u8 = f.next()?.parse().ok()?;
        let selected = if id == 0 {
            None
        } else {
            Some(
                Supply::GUNS
                    .into_iter()
                    .find(|&s| bit(s) == id && registered & id != 0)?,
            )
        };
        (registered < 16 && (licensed || registered == 0)).then_some(Self {
            licensed,
            registered,
            selected,
        })
    }
}

impl Payroll {
    pub fn armory(&self) -> Armory {
        self.armory
    }
    pub fn select_owned(&mut self, gun: Option<Supply>) -> bool {
        if gun.is_some_and(|g| !self.armory.owns(g)) {
            return false;
        }
        self.armory.selected = gun;
        true
    }
    /// Quote the balance after signing. No partial purchases or credit.
    pub fn quote(&self, title: Title) -> Result<i64, Refusal> {
        let price = title.price().ok_or(Refusal::Invalid)?;
        if self.book.pending() {
            return Err(Refusal::Pending);
        }
        let a = self.armory;
        match title {
            Title::Weapon(_) if !a.licensed => return Err(Refusal::Unlicensed),
            Title::Weapon(g) if a.owns(g) => return Err(Refusal::Owned),
            Title::Permit if a.licensed => return Err(Refusal::Owned),
            _ => {}
        }
        if self.cash < price {
            return Err(Refusal::Short(price - self.cash));
        }
        Ok(self.cash - price)
    }
    pub fn purchase(&mut self, title: Title) -> Result<(), Refusal> {
        self.cash = self.quote(title)?;
        match title {
            Title::Permit => self.armory.licensed = true,
            Title::Weapon(gun) => {
                self.armory.registered |= bit(gun);
                self.armory.selected = Some(gun);
            }
        }
        Ok(())
    }
}
