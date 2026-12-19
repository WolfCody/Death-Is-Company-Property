//! Wolf Engine: deterministic, platform-independent FPS simulation primitives.
#![forbid(unsafe_code)]
pub mod ai;
pub mod operator_models;
pub mod arena;
pub mod guntest_map;
pub mod combat;
pub mod injury;
pub mod math;
pub mod operator;
pub mod raycast;
pub use ai::{BrainState, HostileBrain};
pub use arena::{Arena, Cell};
pub use combat::{FireResult, Weapon, WeaponSpec};
pub use injury::{BodyPart, InjuryState};
pub use math::Vec2;
pub use operator::{Operator, OperatorId};
pub mod wf516;
pub mod dzek_motion;
