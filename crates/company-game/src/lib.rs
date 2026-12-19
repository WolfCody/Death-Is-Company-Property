//! First playable contract loop: enter, scavenge, extract, or accrue debt on death.
use wolf_engine::{Arena,Cell,Operator,Vec2};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ContractState {Briefing,Infiltrating,Extracted,Failed}
#[derive(Clone,Debug)]
pub struct Contract {pub state:ContractState,pub arena:Arena,pub player:Operator,pub salvage:u32,pub debt:i64,pub soup_cost:i64}
impl Default for Contract {fn default()->Self{Self{state:ContractState::Infiltrating,arena:Arena::default(),player:Operator::new(1,Vec2::new(13.5,3.5),false),salvage:0,debt:0,soup_cost:120}}}
impl Contract {
 pub fn collect_salvage(&mut self,x:usize,y:usize)->bool{if self.arena.cell(x as i32,y as i32)==Cell::Salvage{self.arena.set(x,y,Cell::Floor);self.salvage+=1;true}else{false}}
 pub fn extract(&mut self){if self.state==ContractState::Infiltrating{self.state=ContractState::Extracted;}}
 pub fn die_and_redeploy(&mut self,lost_gear_value:i64){self.debt=self.debt.saturating_add(lost_gear_value.max(0));self.player.health=100.0;self.player.position=Vec2::new(13.5,3.5);self.state=ContractState::Infiltrating;}
}
#[cfg(test)]mod tests{use super::*;#[test]fn death_becomes_corporate_debt(){let mut c=Contract::default();c.die_and_redeploy(450);assert_eq!(c.debt,450);assert_eq!(c.player.health,100.0);}#[test]fn salvage_is_not_duplicated(){let mut c=Contract::default();assert!(c.collect_salvage(3,3));assert!(!c.collect_salvage(3,3));}}
