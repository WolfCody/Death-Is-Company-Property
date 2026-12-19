//! Wolf Engine: deterministic, platform-independent FPS simulation primitives.
#![forbid(unsafe_code)]
pub mod ai;
pub mod arena;
pub mod bodycam;
pub mod combat;
pub mod guntest_map;
pub mod guntest_weapon;
pub mod injury;
pub mod math;
pub mod operator;
pub mod operator_models;
pub mod raycast;
pub mod trauma;
pub use ai::{BrainState, HostileBrain};
pub use arena::{Arena, Cell};
pub use combat::{FireResult, Weapon, WeaponSpec};
pub use injury::{BodyPart, InjuryState};
pub use math::Vec2;
pub use operator::{Operator, OperatorId};
pub mod dzek_motion;
pub mod noon;
pub mod wf516;
