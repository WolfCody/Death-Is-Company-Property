use crate::{InjuryState, Vec2, Weapon};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OperatorId(pub u32);
#[derive(Clone, Debug)]
pub struct Operator {
    pub id: OperatorId,
    pub position: Vec2,
    pub velocity: Vec2,
    pub health: f32,
    pub injuries: InjuryState,
    pub weapon: Weapon,
    pub hostile: bool,
}
impl Operator {
    pub fn new(id: u32, position: Vec2, hostile: bool) -> Self {
        Self {
            id: OperatorId(id),
            position,
            velocity: Vec2::ZERO,
            health: 100.0,
            injuries: InjuryState::default(),
            weapon: Weapon::default(),
            hostile,
        }
    }
    pub fn tick(&mut self, dt: f32) {
        self.weapon.tick(dt);
        self.injuries.tick(dt);
        self.health = self.health.min(self.injuries.blood);
    }
}
