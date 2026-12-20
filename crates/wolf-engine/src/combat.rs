#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponSpec {
    pub magazine: u16,
    pub reserve: u16,
    pub rounds_per_second: f32,
    pub reload_seconds: f32,
    pub damage: f32,
}
impl Default for WeaponSpec {
    fn default() -> Self {
        Self {
            magazine: 30,
            reserve: 90,
            rounds_per_second: 10.0,
            reload_seconds: 1.8,
            damage: 24.0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireResult {
    Fired,
    Empty,
    CoolingDown,
    Reloading,
}
#[derive(Clone, Debug)]
pub struct Weapon {
    pub spec: WeaponSpec,
    pub loaded: u16,
    pub reserve: u16,
    cooldown: f32,
    reload: f32,
}
impl Default for Weapon {
    fn default() -> Self {
        let s = WeaponSpec::default();
        Self {
            spec: s,
            loaded: s.magazine,
            reserve: s.reserve,
            cooldown: 0.0,
            reload: 0.0,
        }
    }
}
impl Weapon {
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        self.cooldown = (self.cooldown - dt).max(0.0);
        if self.reload > 0.0 {
            self.reload = (self.reload - dt).max(0.0);
            if self.reload == 0.0 {
                let n = (self.spec.magazine - self.loaded).min(self.reserve);
                self.loaded += n;
                self.reserve -= n;
            }
        }
    }
    pub fn fire(&mut self) -> FireResult {
        if self.reload > 0.0 {
            return FireResult::Reloading;
        }
        if self.cooldown > 0.0 {
            return FireResult::CoolingDown;
        }
        if self.loaded == 0 {
            return FireResult::Empty;
        }
        self.loaded -= 1;
        self.cooldown = 1.0 / self.spec.rounds_per_second.max(0.1);
        FireResult::Fired
    }
    pub fn start_reload(&mut self) {
        if self.reload == 0.0 && self.loaded < self.spec.magazine && self.reserve > 0 {
            self.reload = self.spec.reload_seconds;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reload_uses_reserve() {
        let mut w = Weapon::default();
        assert_eq!(w.fire(), FireResult::Fired);
        w.start_reload();
        w.tick(2.0);
        assert_eq!(w.loaded, 30);
        assert_eq!(w.reserve, 89);
    }
}
