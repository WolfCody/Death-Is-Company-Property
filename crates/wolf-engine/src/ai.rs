use crate::{Arena, Operator, Vec2};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainState {
    Patrol,
    Investigate,
    Engage,
    Disabled,
}
#[derive(Clone, Debug)]
pub struct HostileBrain {
    pub state: BrainState,
    pub patrol_target: Vec2,
    pub last_known: Option<Vec2>,
    pub awareness: f32,
    pub fire_cooldown: f32,
}
impl HostileBrain {
    pub fn new(target: Vec2) -> Self {
        Self {
            state: BrainState::Patrol,
            patrol_target: target,
            last_known: None,
            awareness: 0.0,
            fire_cooldown: 0.0,
        }
    }
    pub fn tick(&mut self, dt: f32, arena: &Arena, unit: &mut Operator, player: Vec2) -> bool {
        let dt = dt.max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        if unit.health <= 0.0 {
            self.state = BrainState::Disabled;
            return false;
        }
        let distance = unit.position.distance(player);
        let sees = distance < 18.0 && arena.line_clear(unit.position, player);
        if sees {
            self.last_known = Some(player);
            self.awareness = (self.awareness + dt * 1.8).min(1.0);
            self.state = BrainState::Engage;
        } else if self.awareness > 0.0 {
            self.awareness = (self.awareness - dt * 0.16).max(0.0);
            self.state = BrainState::Investigate;
        } else {
            self.state = BrainState::Patrol;
        }
        let target = match self.state {
            BrainState::Engage => player,
            BrainState::Investigate => self.last_known.unwrap_or(self.patrol_target),
            _ => self.patrol_target,
        };
        let delta = target - unit.position;
        let direction = delta.normalized();
        if delta.length() > 1.0 {
            let next = unit.position
                + direction
                    * (dt
                        * if self.state == BrainState::Engage {
                            1.45
                        } else {
                            0.9
                        });
            if arena.walkable(next) {
                unit.position = next;
            }
        }
        if sees && distance < 12.0 && self.fire_cooldown == 0.0 {
            self.fire_cooldown = 0.85;
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hostile_acquires_visible_target_and_fires() {
        let a = Arena::default();
        let mut u = Operator::new(7, Vec2::new(17.5, 6.5), true);
        let mut b = HostileBrain::new(Vec2::new(17.5, 6.5));
        assert!(b.tick(0.016, &a, &mut u, Vec2::new(15.5, 6.5)));
        assert_eq!(b.state, BrainState::Engage);
    }
}
