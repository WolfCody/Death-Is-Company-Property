#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPart {
    Head,
    Chest,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}
#[derive(Clone, Debug)]
pub struct InjuryState {
    pub health: [f32; 6],
    pub bleeding: [f32; 6],
    pub fractured: [bool; 6],
    pub blood: f32,
}
impl Default for InjuryState {
    fn default() -> Self {
        Self {
            health: [100.0; 6],
            bleeding: [0.0; 6],
            fractured: [false; 6],
            blood: 100.0,
        }
    }
}
impl InjuryState {
    fn index(p: BodyPart) -> usize {
        match p {
            BodyPart::Head => 0,
            BodyPart::Chest => 1,
            BodyPart::LeftArm => 2,
            BodyPart::RightArm => 3,
            BodyPart::LeftLeg => 4,
            BodyPart::RightLeg => 5,
        }
    }
    pub fn wound(&mut self, p: BodyPart, damage: f32) {
        if !damage.is_finite() || damage <= 0.0 {
            return;
        }
        let i = Self::index(p);
        self.health[i] = (self.health[i] - damage).max(0.0);
        if damage >= 18.0
            && matches!(
                p,
                BodyPart::LeftLeg | BodyPart::RightLeg | BodyPart::LeftArm | BodyPart::RightArm
            )
        {
            self.fractured[i] = true;
        }
        if damage > 8.0 {
            self.bleeding[i] = (self.bleeding[i] + damage * 0.018).min(1.5);
        }
    }
    pub fn movement_scale(&self) -> f32 {
        let legs = (self.health[4] + self.health[5]) * 0.005;
        let fracture = if self.fractured[4] || self.fractured[5] {
            0.35
        } else {
            0.0
        };
        (legs - fracture).clamp(0.2, 1.0)
    }
    pub fn tick(&mut self, dt: f32) {
        self.blood = (self.blood - self.bleeding.iter().sum::<f32>() * dt.max(0.0)).max(0.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leg_trauma_affects_movement() {
        let mut i = InjuryState::default();
        i.wound(BodyPart::LeftLeg, 35.0);
        assert!(i.movement_scale() < 1.0);
        assert!(i.fractured[4]);
    }
}
