// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent suit loop. All times run on simulation steps, never wall time.
use super::{Drill, Flight, SPAWN};

#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    pub left: f32,
    pub capacity: f32,
    pub reserve: bool,
    pub spent: bool,
    pub leaking: bool,
    pub sealed: bool,
    pub lock: bool,
    pub closing: Option<f32>,
    outside: f32,
    /// Seconds to the next audible locator pulse, only while the grid is live.
    pub beacon: Option<f32>,
}

impl Air {
    pub fn capacity_for(flight: Flight, done: usize, bonus: u8) -> u16 {
        let start = match flight {
            Flight::Story if done < 3 => 155,
            Flight::Story if done >= 9 => 100,
            Flight::Mine | Flight::Pit => 135,
            Flight::Ferry => 110,
            _ => 120,
        };
        start + u16::from(bonus)
    }
    pub(super) fn new(flight: Flight, done: usize, bonus: u8, reserve: bool) -> Self {
        let capacity = Self::capacity_for(flight, done, bonus) as f32;
        Self {
            left: capacity,
            capacity,
            reserve,
            lock: true,
            ..Self::default()
        }
    }
    pub(super) fn consume(&mut self, amount: f32) -> bool {
        let before = self.left;
        self.left = (before - amount).max(0.);
        if self.left <= 18. && self.reserve {
            self.left += 45.;
            self.reserve = false;
            self.spent = true;
            return true;
        }
        before > 25. && self.left <= 25.
    }
    pub fn warning(self) -> f32 {
        if self.lock {
            0.
        } else if self.left <= 25. {
            1.
        } else if self.leaking {
            0.48
        } else {
            0.
        }
    }
}

impl Drill {
    pub fn air(&self) -> Option<Air> {
        self.shift
            .as_ref()
            .filter(|m| m.assignment.is_some())
            .map(|m| m.air)
    }
    pub(in crate::drill) fn breathe(&mut self, dt: f32, sprint: bool, interrupted: bool) {
        let Some(m) = self
            .shift
            .as_mut()
            .filter(|m| m.assignment.is_some() && !m.returned)
        else {
            return;
        };
        let air = &mut m.air;
        let p = self.player.position;
        air.lock = p.distance(SPAWN) <= 1.15 && self.arena.line_clear(p, SPAWN);
        if air.lock {
            air.left = (air.left + dt * 14.).min(air.capacity);
            air.closing = None;
            return;
        }
        air.outside += dt;
        if !air.sealed
            && !air.leaking
            && (air.outside >= 35. || m.step > 0 || m.bag != 0 || self.bore.is_some())
        {
            air.leaking = true;
            if (m.bag | m.missing) & 1 == 0 {
                self.audio.alarm = true;
            }
        }
        if let Some(t) = air.closing.take() {
            let v = m.site.vent();
            if !interrupted && p.distance(v) <= 1.15 && self.arena.line_clear(p, v) {
                if t + dt >= 2. {
                    air.sealed = true;
                    air.leaking = false;
                    air.left = (air.left + 35.).min(air.capacity);
                    self.alarm = Some(v);
                } else {
                    air.closing = Some(t + dt)
                }
            }
        }
        // Company locator reports via hearing, never gives an agent sight through a wall.
        // Power down the coil to trade guidance and filtration for radio silence.
        if air.leaking && (m.bag | m.missing) & 1 == 0 {
            let next = air.beacon.unwrap_or(18.) - dt;
            air.beacon = Some(if next <= 0. {
                self.alarm = Some(p);
                22.
            } else {
                next
            });
        } else {
            air.beacon = None;
        }
        let load = (m.bag.count_ones() + m.recovered.count_ones()) as f32;
        // Pulling the coil disables auxiliary pressure regulation.
        let leak = if !air.leaking {
            0.
        } else if (m.bag | m.missing) & 1 != 0 {
            1.05
        } else {
            0.55
        };
        let demand = 1. + leak + load * 0.065 + if sprint { 0.55 } else { 0. };
        self.audio.alarm |= air.consume(dt * demand);
        if air.left <= 0. {
            self.squad.patient.hypoxia(dt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Action, Payroll, Site};
    use super::*;
    #[test]
    fn service_panel_accessible_on_every_deck() {
        for site in Site::ALL {
            let p = site.vent();
            assert!(site.guide(p, None).next().is_some());
            assert!(site.loot().iter().all(|v| p.distance(*v) > 2.3));
        }
    }
    #[test]
    fn lock_refills_and_service_interrupts_and_restores_pressure() {
        let mut d = Payroll::default().depart(Flight::Ferry, None).unwrap();
        for _ in 0..4000 {
            d.breathe(0.05, false, false)
        }
        assert_eq!(d.air().unwrap().left, 110.);
        d.player.position = d.site().unwrap().vent();
        for _ in 0..750 {
            d.breathe(0.05, false, false)
        }
        assert!(d.air().unwrap().leaking);
        assert_eq!(d.action(), Some(Action::Valve));
        d.interact();
        d.breathe(0.05, false, true);
        assert!(d.air().unwrap().closing.is_none());
        d.interact();
        for _ in 0..42 {
            d.breathe(0.05, false, false)
        }
        let a = d.air().unwrap();
        assert!(a.sealed && !a.leaking && a.left > 97.);
        d.player.position = SPAWN;
        d.breathe(0.05, false, false);
        assert!(d.air().unwrap().left > a.left);
    }
    #[test]
    fn locator_is_a_noise_event_and_cutting_power_trades_air_for_silence() {
        let p = Payroll::default();
        let mut powered = p.depart(Flight::Ferry, None).unwrap();
        let mut cut = p.depart(Flight::Ferry, None).unwrap();
        for (d, bag) in [(&mut powered, 2), (&mut cut, 1)] {
            d.player.position = d.site().unwrap().vent();
            d.shift.as_mut().unwrap().bag = bag;
            for _ in 0..370 {
                d.breathe(0.05, false, false);
            }
        }
        assert_eq!(powered.alarm, Some(powered.player.position));
        assert_eq!(cut.alarm, None);
        assert!(powered.air().unwrap().left > cut.air().unwrap().left);
    }
    #[test]
    fn only_opened_cylinder_is_charged_even_on_death() {
        let mut p = Payroll::default();
        p.freight.cylinders = 2;
        let mut d = p.depart(Flight::Ferry, None).unwrap();
        d.interact();
        p.settle(&d).unwrap();
        assert_eq!(p.freight.cylinders, 2);
        let mut d = p.depart(Flight::Ferry, None).unwrap();
        d.player.position = d.site().unwrap().vent();
        for _ in 0..4000 {
            d.step(Default::default(), 0.05);
        }
        assert_eq!(d.health(), 0);
        assert!(d.air().unwrap().spent);
        assert!(p.settle(&d).unwrap().lost);
        assert!(p.settle(&d).is_none());
        assert_eq!(p.freight.cylinders, 1);
    }
}
