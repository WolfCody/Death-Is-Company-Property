//! First contract loop: enter, scavenge, fight, extract, or accrue debt on death.
pub mod belt;
pub mod drill;
mod drill_navigation;
mod drill_squad;
pub mod eva;
pub mod night;
pub mod ship;
pub mod story;
use wolf_engine::{Arena, BodyPart, BrainState, Cell, HostileBrain, Operator, Vec2};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractState {
    Briefing,
    Infiltrating,
    Extracted,
    Failed,
}
#[derive(Clone, Debug)]
pub struct Hostile {
    pub operator: Operator,
    pub brain: HostileBrain,
}
#[derive(Clone, Debug)]
pub struct Contract {
    pub state: ContractState,
    pub arena: Arena,
    pub player: Operator,
    pub hostiles: Vec<Hostile>,
    pub salvage: u32,
    pub debt: i64,
    pub soup_cost: i64,
}
impl Default for Contract {
    fn default() -> Self {
        let spawns = [
            Vec2::new(17.5, 6.5),
            Vec2::new(8.5, 18.5),
            Vec2::new(22.5, 16.5),
        ];
        Self {
            state: ContractState::Infiltrating,
            arena: Arena::default(),
            player: Operator::new(1, Vec2::new(13.5, 3.5), false),
            hostiles: spawns
                .into_iter()
                .enumerate()
                .map(|(i, p)| Hostile {
                    operator: Operator::new(100 + i as u32, p, true),
                    brain: HostileBrain::new(p),
                })
                .collect(),
            salvage: 0,
            debt: 0,
            soup_cost: 120,
        }
    }
}
impl Contract {
    pub fn move_player(&mut self, delta: Vec2) {
        let scale = self.player.injuries.movement_scale();
        let next = self.player.position + delta * scale;
        if self.arena.walkable(next) {
            self.player.position = next;
        }
    }
    pub fn collect_salvage(&mut self, x: usize, y: usize) -> bool {
        if self.arena.cell(x as i32, y as i32) == Cell::Salvage {
            self.arena.set(x, y, Cell::Floor);
            self.salvage += 1;
            true
        } else {
            false
        }
    }
    pub fn tick(&mut self, dt: f32) {
        self.player.tick(dt);
        for h in &mut self.hostiles {
            let fired = h
                .brain
                .tick(dt, &self.arena, &mut h.operator, self.player.position);
            h.operator.tick(dt);
            if fired {
                self.player.injuries.wound(BodyPart::Chest, 12.0);
            }
        }
        if self.player.health <= 0.0 {
            self.state = ContractState::Failed;
        }
        if self
            .hostiles
            .iter()
            .all(|h| h.brain.state == BrainState::Disabled)
        { /* cleared contract remains extractable */
        }
    }
    pub fn extract(&mut self) {
        if self.state == ContractState::Infiltrating {
            self.state = ContractState::Extracted;
        }
    }
    pub fn die_and_redeploy(&mut self, lost_gear_value: i64) {
        self.debt = self.debt.saturating_add(lost_gear_value.max(0));
        self.player.health = 100.0;
        self.player.injuries = Default::default();
        self.player.position = Vec2::new(13.5, 3.5);
        self.state = ContractState::Infiltrating;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn death_becomes_corporate_debt() {
        let mut c = Contract::default();
        c.die_and_redeploy(450);
        assert_eq!(c.debt, 450);
        assert_eq!(c.player.health, 100.0);
    }
    #[test]
    fn salvage_is_not_duplicated() {
        let mut c = Contract::default();
        assert!(c.collect_salvage(3, 3));
        assert!(!c.collect_salvage(3, 3));
    }
    #[test]
    fn contract_spawns_hostile_squad() {
        let c = Contract::default();
        assert_eq!(c.hostiles.len(), 3);
    }
}
