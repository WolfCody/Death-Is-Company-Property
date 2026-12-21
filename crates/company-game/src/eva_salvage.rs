// SPDX-License-Identifier: GPL-3.0-or-later
//! The two external cassettes stay on this wreck until cut free. Only a
//! returned, living operator can transfer them to the freight warehouse.
use super::{diff, length, plan, Eva, Point};
use wolf_engine::noon::Site;

pub const RACK_A: usize = 4;
pub const RACK_B: usize = 5;
pub const ICE_AIR: f32 = 45.;
#[derive(Clone, Copy, Debug, Default)]
pub struct Rig {
    pub(crate) stripped: u8,
    pub(crate) taken: u8,
    pub(crate) melted: bool,
    pub heat: f32,
    pub tripped: bool,
    pub active: bool,
    progress: [f32; 2],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cassette {
    pub label: &'static str,
    pub goods: usize,
    pub units: u8,
    pub seconds: f32,
}
pub fn cassette(site: Site, slot: usize) -> Cassette {
    let (label, goods, units, seconds) = if slot == 1 {
        ("ЛЁД", 7, 1, 1.6)
    } else {
        match site {
            Site::Noon | Site::Repair => ("ЖЕЛЕЗО", 6, 2, 2.8),
            Site::Cargo | Site::Vault => ("УТИЛЬ", 9, 2, 3.2),
            Site::Ferry => ("УТИЛЬ", 9, 1, 2.4),
            Site::Tanker => ("ЖЕЛЕЗО", 6, 3, 3.4),
            Site::Relay => ("КОБАЛЬТ", 8, 1, 3.2),
            Site::Mine => ("ЖЕЛЕЗО", 6, 3, 3.0),
            Site::Pit => ("КОБАЛЬТ", 8, 2, 4.0),
        }
    };
    Cassette {
        label,
        goods,
        units,
        seconds,
    }
}
impl Rig {
    pub fn empty_mask(self) -> u8 {
        self.stripped | self.taken
    }
    pub fn has_ice(self) -> bool {
        self.taken & 2 != 0 && !self.melted
    }
    pub fn cargo(self, site: Site) -> [u8; 4] {
        let mut load = [0; 4];
        if self.taken & 1 != 0 {
            let c = cassette(site, 0);
            load[c.goods - 6] = c.units;
        }
        load[1] = u8::from(self.has_ice());
        load
    }
    pub fn units(self, site: Site) -> u8 {
        self.cargo(site).into_iter().sum()
    }
    pub fn progress(self, i: usize) -> f32 {
        self.progress[i]
    }
    pub fn removed(self, i: usize) -> bool {
        self.empty_mask() & (1 << i) != 0
    }
    pub fn secured(self, i: usize) -> bool {
        self.taken & (1 << i) != 0
    }
}
// Attached outside the two side collars, facing the approach corridor.
pub(super) fn racks(site: Site, doors: [Point; 3]) -> [Point; 2] {
    std::array::from_fn(|i| {
        let [x, y, z] = doors[i * 2];
        let side = if i == 0 { -1. } else { 1. };
        let dy = match site {
            Site::Tanker | Site::Relay | Site::Vault => 15.,
            _ => 16.,
        };
        [
            x + side * 3.95,
            y.min(dy) - 0.65,
            z + side
                * if site.index().is_multiple_of(2) {
                    1.65
                } else {
                    -1.2
                },
        ]
    })
}
impl Eva {
    pub fn rack(&self) -> Option<usize> {
        match self.selected {
            RACK_A => Some(0),
            RACK_B => Some(1),
            _ => None,
        }
    }
    pub fn facing_rack(&self) -> bool {
        let [x, y, z] = diff(self.target(self.selected), self.position);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let range = length([x, y, z]);
        y > 0.
            && range <= 3.65
            && x * x + z * z < 2.25
            && (x * sy + y * cy) * cp + z * sp > 0.94 * range
            && plan(self.site).clear(self.position, self.standoff(self.selected))
    }
    pub fn can_cut(&self) -> bool {
        self.rack().is_some_and(|i| !self.rig.removed(i))
            && self.speed() < 0.52
            && self.facing_rack()
            && !self.rig.tripped
            && self.cycle == 0.
    }
    pub(super) fn cut_step(&mut self, held: bool, dt: f32) {
        self.rig.active = held && self.can_cut();
        if !self.rig.active {
            let speed = if self.rig.tripped { 0.36 } else { 0.86 };
            self.rig.heat = (self.rig.heat - speed * dt).max(0.);
            if self.rig.heat <= 0.20 {
                self.rig.tripped = false;
            }
            return;
        }
        let i = self.rack().unwrap();
        let r = &mut self.rig;
        r.heat = (r.heat + dt * 0.5).min(1.);
        r.progress[i] = (r.progress[i] + dt / cassette(self.site, i).seconds).min(1.);
        if r.progress[i] >= 1. {
            r.taken |= 1 << i;
            r.active = false;
        } else if r.heat >= 1. {
            r.tripped = true;
            r.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        drill::{
            shift::{freight::Order, Payroll},
            Drill,
        },
        eva::{Command, Input},
        story::Flight,
    };

    fn approach(e: &mut Eva) {
        approach_at(e, 120);
    }
    fn approach_at(e: &mut Eva, hz: u32) {
        e.command(Command::Approach);
        for _ in 0..15 * hz {
            e.step(Input::default(), 1. / hz as f32);
            if !e.assist {
                break;
            }
        }
        assert!(
            e.distance(e.selected) < 3.1 && !e.assist,
            "{:?} to {} at {:?}, blocked {}",
            e.site,
            e.selected,
            e.position,
            e.blocked
        );
    }
    #[test]
    fn both_racks_accessible_from_every_hatch_and_from_each_other() {
        for site in Site::ALL {
            for entry in 0..3 {
                for rack in [RACK_A, RACK_B] {
                    let mut e = Eva::outbound_from(site, entry);
                    e.command(Command::Salvage);
                    e.selected = rack;
                    approach(&mut e);
                    assert!(e.can_cut());
                    e.command(Command::Next);
                    approach(&mut e);
                    assert!(e.can_cut());
                    e.command(Command::Salvage);
                    assert_eq!(e.selected, 3);
                    approach(&mut e);
                    assert!(e.ready());
                    let mut b = Eva::launch(site, 0);
                    b.selected = rack;
                    approach(&mut b);
                    assert!(b.can_cut());
                    b.selected = entry;
                    approach(&mut b);
                }
            }
        }
    }
    #[test]
    fn adjacent_rack_corners_clear_both_ways_at_mobile_frame_rates() {
        for hz in [20, 25, 30, 60, 90, 120] {
            for site in Site::ALL {
                for (door, rack) in [(0, RACK_A), (2, RACK_B)] {
                    // Leave the far rack first. Even a small residual offset at
                    // the near rack can change which corner the suit grazes.
                    let mut e = Eva::launch(site, 0);
                    e.selected = if rack == RACK_A { RACK_B } else { RACK_A };
                    approach_at(&mut e, hz);
                    e.command(Command::Next);
                    approach_at(&mut e, hz);
                    assert!(e.can_cut());
                    e.selected = door;
                    approach_at(&mut e, hz);
                    let mut back = Eva::outbound_from(site, door);
                    back.selected = rack;
                    approach_at(&mut back, hz);
                    assert!(back.can_cut());
                }
            }
        }
    }

    fn tick(d: &mut Drill, n: usize, cut: bool) {
        for _ in 0..n {
            d.eva_step(
                Input {
                    cut,
                    ..Default::default()
                },
                0.01,
            );
        }
    }
    fn collect(d: &mut Drill) {
        d.eva_command(Command::Approach);
        tick(d, 1300, false);
        assert!(d.eva().unwrap().can_cut());
        let slot = d.eva().unwrap().rack().unwrap();
        tick(d, 800, true);
        assert!(d.rig().secured(slot));
    }
    fn dock(d: &mut Drill) {
        d.eva_command(Command::Home);
        tick(d, 1500, false);
        assert!(d.eva().unwrap().ready());
        d.eva_command(Command::Use);
        tick(d, 140, false);
        assert!(d.returned());
    }
    #[test]
    fn no_cut_at_distance_or_while_looking_away_and_heat_has_hysteresis() {
        let mut e = Eva::launch(Site::Pit, 0);
        e.command(Command::Salvage);
        let cut = Input {
            cut: true,
            ..Default::default()
        };
        for _ in 0..80 {
            e.step(cut, 0.05);
        }
        assert_eq!(e.rig.progress(0), 0.);
        approach(&mut e);
        let yaw = e.yaw;
        e.yaw += std::f32::consts::PI;
        e.step(cut, 0.05);
        assert_eq!(e.rig.progress(0), 0.);
        e.yaw = yaw;
        for _ in 0..41 {
            e.step(cut, 0.05);
        }
        assert!(e.rig.tripped);
        let before = e.rig.progress(0);
        for _ in 0..20 {
            e.step(cut, 0.05);
        }
        assert_eq!(e.rig.progress(0), before);
        for _ in 0..27 {
            e.step(Input::default(), 0.05);
        }
        assert!(e.can_cut());
        e.step(cut, 0.05);
        assert!(e.rig.progress(0) > before);
    }
    #[test]
    fn extraction_is_once_only_ice_or_air_and_partial_haul_persists() {
        let mut p = Payroll::default();
        let mut d = p.deploy(Flight::Ferry, None).unwrap();
        d.eva_command(Command::Salvage);
        collect(&mut d);
        d.eva_command(Command::Next);
        collect(&mut d);
        assert_eq!(d.rig().units(Site::Ferry), 2);
        assert!(p.settle(&d).is_none());
        let before = d.air().unwrap().left;
        assert!(d.melt_ice());
        assert!(d.air().unwrap().left > before);
        assert!(!d.melt_ice());
        dock(&mut d);
        let receipt = p.settle(&d).unwrap();
        assert!(!receipt.fulfilled);
        assert_eq!(
            (
                receipt.gross,
                p.cash,
                p.freight.count(9),
                p.freight.count(7)
            ),
            (0, 240, 1, 0)
        );
        assert!(p.settle(&d).is_none());
        let mut p = Payroll::decode(&p.encode()).unwrap();
        assert_eq!(p.deploy(Flight::Ferry, None).unwrap().rig().empty_mask(), 3);
        assert_eq!(p.deploy(Flight::Story, None).unwrap().rig().empty_mask(), 0);
        let q = p.waybill(Order::Rush).unwrap();
        assert_eq!(q.gross, 182);
        assert!(p.dispatch(q));
        assert_eq!(p.cash, 422);
        assert!(!p.dispatch(q));
    }
    #[test]
    fn ice_survives_the_deck_and_is_sold_only_by_cargo() {
        let mut p = Payroll::default();
        let mut d = p.deploy(Flight::Ferry, None).unwrap();
        d.eva_command(Command::Salvage);
        d.eva_command(Command::Next);
        collect(&mut d);
        d.eva_command(Command::Salvage);
        d.eva_command(Command::Next);
        d.eva_command(Command::Next);
        d.eva_command(Command::Approach);
        tick(&mut d, 1450, false);
        d.eva_command(Command::Use);
        tick(&mut d, 151, false);
        assert!(d.eva().is_none() && d.rig().has_ice());
        assert!(!d.melt_ice());
        d.interact();
        assert!(d.rig().has_ice());
        dock(&mut d);
        assert_eq!(p.settle(&d).unwrap().gross, 0);
        assert_eq!(p.freight.count(7), 1);
        assert_eq!(p.freight.count(9), 0);
        assert!(p.dispatch(p.waybill(Order::Recycle(7)).unwrap()));
        assert_eq!(p.freight.cylinders, 1);
    }
    #[test]
    fn death_discards_loot_and_its_mount_stays_empty() {
        let mut p = Payroll::default();
        let mut d = p.deploy(Flight::Mine, None).unwrap();
        d.eva_command(Command::Salvage);
        collect(&mut d);
        tick(&mut d, 18000, false);
        assert!(p.settle(&d).unwrap().lost);
        assert_eq!(p.freight.total(), 0);
        assert_eq!(p.deploy(Flight::Mine, None).unwrap().rig().empty_mask(), 1);
    }
    #[test]
    fn old_warehouse_migrates_without_a_stripped_mask() {
        let mut p = Payroll::default();
        assert!(p.dispatch(p.waybill(Order::Buy).unwrap()));
        let encoded = p.encode();
        let previous = encoded
            .trim_end()
            .rsplit_once('\n')
            .unwrap()
            .0
            .replacen("NOON12", "NOON11", 1);
        assert_eq!(Payroll::decode(&previous), Some(p));
        assert!(Payroll::decode(&encoded.replacen("NOON12", "NOON11", 1)).is_none());
        assert!(Payroll::decode(&format!(
            "{} 16384",
            encoded.trim_end().rsplit_once('\n').unwrap().0
        ))
        .is_none());
    }
}
