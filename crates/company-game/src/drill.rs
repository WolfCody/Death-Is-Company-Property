// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared 3D simulation. Only a shift launched from payroll has a manifest.
#[path = "ballistics.rs"]
mod ballistics;
#[path = "shift.rs"]
pub mod shift;
pub use crate::drill_squad::Agent as EnemyFrame;
#[cfg(test)]
use crate::drill_squad::SPAWNS;
use crate::drill_squad::{NoiseStimulus, Squad};
use wolf_engine::bodycam::BodycamOptics;
use wolf_engine::dzek_motion::{Body, DzekMotion, Offsets, Wf516Rig};
use wolf_engine::guntest_weapon::{WeaponFrame, WeaponInput, WeaponState, AK102_GAMEPLAY_PROFILE};
use wolf_engine::{raycast, Arena, Cell, Operator, Vec2};

use wolf_engine::guntest_map;
pub use wolf_engine::guntest_map::{HEIGHT, WIDTH};
pub const CEILING: f32 = 3.45;
pub const TARGET_HEIGHT: f32 = 1.52;
pub const TARGET_RADIUS: f32 = 0.275;
pub const SPAWN: Vec2 = Vec2::new(
    guntest_map::SPAWN.0 as f32 + 0.5,
    guntest_map::SPAWN.1 as f32 + 0.5,
);
// Critically damped return in camera space. The camera follows touch directly.
// Only the gun carries angular momentum between steps.
#[derive(Clone, Debug, Default)]
struct Hold {
    displacement: [f32; 3],
    velocity: [f32; 3],
    previous_side: f32,
}
impl Hold {
    fn advance(&mut self, turn: [f32; 2], side: f32, weight: f32, dt: f32) {
        let accel = side - self.previous_side;
        self.previous_side = side;
        let frequency = 23. / weight;
        let decay = (-frequency * dt).exp();
        for (i, impulse) in [-turn[0] * 0.41 - accel * 0.0025, -turn[1] * 0.35, 0.]
            .into_iter()
            .enumerate()
        {
            let bound = [0.091, 0.064, 0.108][i];
            let x = (self.displacement[i] + impulse * weight).clamp(-bound, bound);
            let k = (self.velocity[i] + frequency * x) * dt;
            self.displacement[i] = ((x + k) * decay).clamp(-bound, bound);
            self.velocity[i] = (self.velocity[i] - frequency * k) * decay;
        }
    }
}
const EYE: f32 = 1.18;
const BODY_RADIUS: f32 = 0.25;
const EYE_RADIUS: f32 = 0.09;
// Donor GuNTest bodycam lean: 2.6 cm of lateral travel and 0.13 rad of roll.
const LEAN_MAX: f32 = 0.026;
const LEAN_ROLL: f32 = 0.13;
#[derive(Clone, Copy, Debug, Default)]
pub struct DrillInput {
    pub forward: f32,
    pub strafe: f32,
    /// Per-step mouse/touch delta in radians, increasing towards screen-right.
    pub look_x: f32,
    /// Per-step pitch delta in radians, increasing on an upward gesture.
    pub look_y: f32,
    /// Hold either side in [-1, 1]; 0 returns the camera toward the body.
    pub lean: f32,
    pub fire: bool,
    pub reload: bool,
    pub sprint: bool,
    pub jump: bool,
    /// Donor medical action encoding: 1 + kit * 7 + zone, -1 cancels.
    pub treatment: i32,
    pub ads: bool,
    pub light: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostileReport {
    pub distance: f32,
    pub pan: f32,
    pub voice: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrillAudio {
    pub shot: bool,
    pub alarm: bool,
    pub drill_motor: bool,
    /// Release = 1, insert = 2, bolt = 4.
    pub reload: u8,
    pub footsteps: u8,
    pub hostile: Option<HostileReport>,
}
impl DrillAudio {
    pub fn is_empty(self) -> bool {
        !self.alarm
            && !self.drill_motor
            && !self.shot
            && self.reload == 0
            && self.footsteps == 0
            && self.hostile.is_none()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillTrace {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub age: f32,
    pub impact: bool,
    pub struck_target: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoke {
    pub center: [f32; 3],
    pub age: f32,
    pub dust: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct DrillView {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

#[derive(Clone, Debug)]
pub struct Drill {
    shift: Option<shift::Manifest>,
    arena: Arena,
    player: Operator,
    squad: Squad,
    jump_height: f32,
    care_interrupt_left: f32,
    vertical_speed: f32,
    yaw: f32,
    pitch: f32,
    sight: f32,
    sway: f32,
    impact: f32,
    recoil: [f32; 2],
    movement: f32,
    light: bool,
    lean: f32,
    weapon: WeaponState,
    weapon_frame: WeaponFrame,
    visual_bolt_left: f32,
    audio: DrillAudio,
    alarm: Option<Vec2>,
    gait_distance: f32,
    rounds: [Option<ballistics::Round>; ballistics::CAPACITY],
    traces: [Option<DrillTrace>; 12],
    mass: Body,
    bore: Option<f32>,
    hold: Hold,
    held_weapon: DzekMotion,
    next_trace: usize,
    smoke: [Option<Smoke>; 32],
    next_smoke: usize,
}

impl Default for Drill {
    fn default() -> Self {
        let mut arena = Arena::default();
        for (i, &wall) in guntest_map::collision_grid().iter().enumerate() {
            arena.set(
                i % WIDTH,
                i / WIDTH,
                if wall { Cell::Wall } else { Cell::Floor },
            );
        }
        Self {
            arena,
            shift: None,
            player: Operator::new(1, SPAWN, false),
            squad: Squad::default(),
            jump_height: 0.,
            care_interrupt_left: 0.,
            vertical_speed: 0.,
            yaw: 0.0,
            pitch: 0.0,
            sight: 0.,
            sway: 0.,
            impact: 0.,
            recoil: [0.; 2],
            movement: 0.,
            light: false,
            lean: 0.0,
            weapon: WeaponState::new(AK102_GAMEPLAY_PROFILE, 30, u16::MAX)
                .expect("valid GuNTest WF516 profile"),
            weapon_frame: WeaponFrame::default(),
            visual_bolt_left: 0.0,
            audio: DrillAudio::default(),
            alarm: None,
            gait_distance: 0.0,
            rounds: [None; ballistics::CAPACITY],
            traces: [None; 12],
            mass: Body::default(),
            bore: None,
            hold: Hold::default(),
            held_weapon: {
                let mut m = DzekMotion::default();
                m.prime(0.0, 0.0);
                m
            },
            next_trace: 0,
            smoke: [None; 32],
            next_smoke: 0,
        }
    }
}

impl Drill {
    pub fn step(&mut self, input: DrillInput, dt: f32) {
        if self.eva().is_some() || self.returned() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.05);
        self.care_interrupt_left = (self.care_interrupt_left - dt).max(0.);
        self.visual_bolt_left = (self.visual_bolt_left - dt).max(0.0);
        for trace in &mut self.traces {
            if let Some(t) = trace {
                t.age += dt;
                if t.age >= 0.18 {
                    *trace = None;
                }
            }
        }
        for s in &mut self.smoke {
            if let Some(p) = s {
                p.age += dt;
                if p.age >= 0.72 {
                    *s = None;
                }
            }
        }
        if self.health() == 0 {
            return;
        }
        if input.treatment == -1
            || ((!self.squad.cleared || self.shift.is_some()) && !self.weapon.is_reloading())
        {
            let already_treating = self.squad.patient.treating();
            self.squad.patient.request(input.treatment);
            if !already_treating && self.squad.patient.treating() {
                self.care_interrupt_left = 0.;
            }
        }
        let t = self.squad.time;
        let tremor = self.squad.patient.tremor();
        let ads_look = 1. - 0.28 * self.sight;
        let (view_x, view_y) = (
            finite(input.look_x) * ads_look
                + 0.004 * tremor * 0.58 * ((t * 9.3).sin() - ((t - dt) * 9.3).sin()),
            finite(input.look_y) * ads_look
                + 0.004 * tremor * 0.47 * ((t * 13.7).sin() - ((t - dt) * 13.7).sin()),
        );
        self.yaw = (self.yaw + view_x).rem_euclid(core::f32::consts::TAU);
        self.pitch = (self.pitch + view_y).clamp(-1.45, 1.45);
        self.impact *= (-14. * dt).exp();
        self.recoil[0] *= (-9. * dt).exp();
        self.recoil[1] *= (-6.5 * dt).exp();
        let target = (-finite(input.look_x) * 0.36).clamp(-0.075, 0.075);
        self.sway += (target - self.sway) * (1. - (-18. * dt).exp());
        let (right, forward) = basis(self.yaw);
        let dir = forward * axis(input.forward) + right * axis(input.strafe);
        let sprint = input.sprint && self.squad.patient.can_run();
        let pace = if sprint { 6.5 } else { 4.5 };
        let was_airborne = self.jump_height > 0. || self.vertical_speed > 0.;
        if input.jump && self.squad.patient.can_run() && self.jump_height == 0. {
            self.vertical_speed = 4.7;
        }
        let airborne = self.jump_height > 0. || self.vertical_speed > 0.;
        if airborne {
            self.jump_height =
                (self.jump_height + self.vertical_speed * dt - 0.5 * 14.5 * dt * dt).max(0.);
            self.vertical_speed = if self.jump_height == 0. {
                0.
            } else {
                self.vertical_speed - 14.5 * dt
            };
        }
        if was_airborne && self.jump_height == 0. {
            self.impact = self.impact.max(0.35);
        }
        let target = dir * (pace * self.squad.patient.movement() / dir.length().max(1.));
        let delta = if airborne {
            self.mass.velocity * dt
        } else {
            self.mass.drive(target, dt)
        };
        let old_position = self.player.position;
        self.player.position = slide(&self.arena, old_position, delta);
        let moved = self.player.position - old_position;
        self.movement = if airborne {
            0.
        } else {
            self.mass.settle(delta, moved, right, dt)
        };
        let speed = moved.length() / dt;

        // Use actual metres travelled, not stick motion against a wall.
        self.gait_distance += moved.length();
        if self.gait_distance >= 1.06 {
            self.gait_distance -= 1.06;
            self.audio.footsteps = self.audio.footsteps.saturating_add(1);
        }
        let take = axis(input.lean) * LEAN_MAX;
        self.lean += (take - self.lean) * (1. - (-13.5 * dt).exp());
        if (self.lean - take).abs() < 0.0001 {
            self.lean = take;
        }

        let busy = self.squad.patient.treating() || (self.squad.cleared && self.shift.is_none());
        self.light = input.light;
        let old = self.weapon_frame.reload_progress;
        if input.reload && !busy && self.weapon.start_reload().is_ok() {
            self.audio.reload |= 1;
        }
        self.weapon_frame = self
            .weapon
            .advance(
                dt,
                WeaponInput {
                    trigger_held: input.fire && !busy,
                },
            )
            .expect("fixed dt is finite and positive");
        let aiming = input.ads && !sprint && !busy && !self.weapon_frame.reloading;
        let mass = match self.weapon_name() {
            "PM" => 0.66,
            "C24" => 0.86,
            "H45" => 1.32,
            "L12" => 1.42,
            "VK8" => 1.20,
            _ => 1.,
        };
        if self.shift.is_some() {
            let side = (right.x * moved.x + right.y * moved.y) / dt;
            self.hold.advance([view_x, view_y], side, mass, dt);
        }
        self.sight = (self.sight + dt * if aiming { 5. / mass } else { -7.5 }).clamp(0., 1.);
        let progress = self.weapon_frame.reload_progress;
        if old < 0.52 && progress >= 0.52 {
            self.audio.reload |= 2;
        }
        if self.weapon_frame.reload_finished {
            self.audio.reload |= 4;
        }
        let interrupted = busy
            || input.fire
            || input.reload
            || input.jump
            || input.treatment != 0
            || self.weapon_frame.reloading;
        self.breathe(dt, sprint && speed > 0.6, interrupted || speed > 0.35);
        if self.health() == 0 {
            return;
        }
        let cutting = self.advance_bore(dt, interrupted);
        let firing_view = self.weapon_frame.shot.map(|_| self.view());
        if let Some(shot) = self.weapon_frame.shot {
            self.visual_bolt_left = 0.050;
            self.audio.shot = true;
            self.impact = 1.;
            // Support at the shoulder damps the rise. Short bursts stay
            // predictable while a long burst walks further up the target.
            let lift = match self.weapon_name() {
                "PM" => 1.25,
                "C24" => 2.35,
                "L12" => 1.90,
                "H45" => 3.35,
                "VK8" => 2.70,
                _ => 3.0,
            } * (1. - 0.52 * self.sight)
                * (1. + 0.12 * self.movement);
            self.recoil[0] =
                (self.recoil[0] + shot.camera_yaw_kick * lift.sqrt()).clamp(-0.12, 0.12);
            self.recoil[1] = (self.recoil[1] + shot.camera_pitch_kick * lift).clamp(-0.22, 0.42);
            self.sway = (self.sway + shot.camera_yaw_kick * 1.8).clamp(-0.085, 0.085);
        }
        let (yaw, pitch) = self.angles();
        self.held_weapon.advance_field(yaw, pitch, dt);
        let sound = if let Some(view) = firing_view {
            self.fire(view);
            if self.shift.is_some() {
                // Recoil follows departure of the projectile, never steers that shot.
                self.hold.velocity[2] =
                    (self.hold.velocity[2] + 3.1 * mass * (1. - 0.42 * self.sight)).min(6.);
            }
            Some(NoiseStimulus {
                position: self.player.position,
                intensity: self.weapon.report_loudness(),
            })
        } else if cutting && self.audio.drill_motor {
            Some(NoiseStimulus {
                position: self.player.position,
                intensity: 1.18,
            })
        } else if speed >= 0.6 {
            let stance = if sprint { 0.78 } else { 0.42 };
            Some(NoiseStimulus {
                position: self.player.position,
                intensity: stance * (0.45 + 0.55 * (speed / 4.5).clamp(0., 1.)),
            })
        } else {
            None
        };
        let sound = if let Some(position) = self.alarm.take() {
            self.audio.alarm = true;
            Some(NoiseStimulus {
                position,
                intensity: 1.35,
            })
        } else {
            sound
        };
        let view = self.view();
        self.squad.aim_offset = Vec2::new(view.x, view.y) - self.player.position;
        let reports = self.squad.reports;
        let care_stock = self
            .squad
            .patient
            .treating()
            .then(|| self.total_care_stock());
        self.advance_rounds(dt);
        self.squad
            .tick(dt, self.player.position, speed, sprint, sound);
        // At the donor's injury interruption no kit is consumed. A manual
        // cancel occurs before this tick; completion spends exactly one kit.
        if let Some(stock) = care_stock {
            if !self.squad.patient.treating()
                && !self.squad.cleared
                && self.health() > 0
                && stock == self.total_care_stock()
            {
                self.care_interrupt_left = 1.6;
            }
        }
        if reports != self.squad.reports {
            for (id, shot) in self.squad.shots.into_iter().enumerate() {
                if let Some(shot) = shot {
                    self.guard_fire(id, shot);
                }
            }
            let offset = self.squad.fire_origin - self.player.position;
            let distance = offset.length();
            self.audio.hostile = Some(HostileReport {
                distance,
                pan: (dot(offset, right) / distance.max(0.01)).clamp(-1., 1.),
                voice: wolf_engine::guntest_weapon::guard_role(self.squad.shooter) as u8,
            });
        }
    }

    fn angles(&self) -> (f32, f32) {
        (
            (self.yaw + self.recoil[0]).rem_euclid(core::f32::consts::TAU),
            (self.pitch + self.recoil[1]).clamp(-1.45, 1.45),
        )
    }

    /// Dungeon bodycam_camera_pose: shift along the rolled camera-right
    /// axis. Keep Company's collision sweep for close corners.
    pub fn view(&self) -> DrillView {
        let (yaw, pitch) = self.angles();
        let (lift, bank) = self.mass.camera_offsets();
        let roll =
            (self.lean * (LEAN_ROLL / LEAN_MAX) - bank + self.sway * 0.34 + self.impact * 0.034)
                .clamp(-0.17, 0.17);
        let (sr, cr) = roll.sin_cos();
        let (right, forward) = basis(yaw);
        let side = right * cr + forward * (sr * pitch.sin());
        let shift =
            self.lean + self.mass.lateral_offset() + self.sway * 0.015 + self.impact * 0.0012;
        let (p, reach) = self.eye(side, shift);
        DrillView {
            x: p.x,
            y: p.y,
            z: EYE + self.jump_height + lift - (self.lean / LEAN_MAX).abs() * 0.0035
                + self.impact * 0.006
                - reach * sr * pitch.cos(),
            yaw,
            pitch,
            roll,
        }
    }

    pub fn bodycam_optics(&self) -> BodycamOptics {
        BodycamOptics::from_motion(self.movement, self.impact, self.health())
    }

    pub fn aim_offset(&self) -> [f32; 2] {
        let free = 1. - self.sight * self.sight * (3. - 2. * self.sight);
        [
            self.hold.displacement[0] * free,
            self.hold.displacement[1] * free,
        ]
    }

    pub fn weapon_motion(&self) -> Offsets {
        let mut motion = Offsets {
            kick: self.weapon.viewmodel_kick(),
            bob_phase: self.mass.phase(),
            yaw_sway: self.sway,
            ..self.held_weapon.offsets()
        };
        if self.shift.is_some() {
            let [yaw, pitch, pull] = self.hold.displacement;
            motion.yaw = yaw;
            motion.pitch = pitch + pull * 0.24;
            motion.rearward += pull;
            motion.roll += yaw * 0.29;
            motion.lateral += yaw * 0.33;
        }
        motion
    }

    pub fn suspend_motion(&mut self) {
        if let Some(m) = self.shift.as_mut() {
            m.air.closing = None;
        }
        self.bore = None;
        self.mass = Body::default();
        self.hold = Hold::default();
        self.held_weapon = DzekMotion::default();
        self.held_weapon.prime(self.yaw, self.pitch);
        self.sway = 0.;
        self.impact = 0.;
        self.recoil = [0.; 2];
        self.movement = 0.;
        self.sight = 0.;
        self.lean = 0.0;
        self.visual_bolt_left = 0.0;
        self.traces.fill(None);
        self.smoke.fill(None);
        self.audio = DrillAudio::default();
    }

    pub fn cell(&self, x: i32, y: i32) -> Cell {
        self.arena.cell(x, y)
    }

    pub fn targets(&self) -> impl Iterator<Item = (f32, f32, bool)> + '_ {
        self.enemy_frames()
            .map(|a| (a.pos.x, a.pos.y, a.health > 0))
    }

    pub fn enemy_frames(&self) -> impl Iterator<Item = EnemyFrame> + '_ {
        self.squad.team[..self.squad.active].iter().copied()
    }

    pub fn health(&self) -> u8 {
        self.squad.patient.vitality() as u8
    }

    pub fn medical_telemetry(&self) -> [f32; wolf_engine::trauma::MED_FIELDS] {
        let mut out = [0.; wolf_engine::trauma::MED_FIELDS];
        self.squad.patient.write(&mut out);
        out
    }

    fn total_care_stock(&self) -> u16 {
        (0..wolf_engine::trauma::KITS)
            .map(|i| u16::from(self.squad.patient.stock(i)))
            .sum()
    }

    pub fn care_interrupted(&self) -> bool {
        self.care_interrupt_left > 0.
    }

    pub fn medical_monitor(&self) -> [f32; 4] {
        self.squad.patient.monitor()
    }

    pub fn elapsed(&self) -> f32 {
        self.squad.time
    }

    pub fn status(&self) -> (u32, bool, bool) {
        (self.squad.reports, self.squad.cleared, self.health() == 0)
    }

    pub fn ammo(&self) -> (u16, u16) {
        (self.weapon.magazine(), self.weapon.reserve())
    }

    /// Normalized in-progress pose for the model; zero also represents idle.
    pub fn reload_progress(&self) -> f32 {
        if self.weapon_frame.reloading {
            self.weapon_frame.reload_progress
        } else {
            0.
        }
    }

    pub fn sight(&self) -> f32 {
        self.sight
    }

    pub fn flashlight(&self) -> bool {
        self.light
    }

    pub fn nearest_hostile(&self) -> Option<(f32, u16)> {
        let view = self.view();
        let eye = Vec2::new(view.x, view.y);
        self.enemy_frames()
            .filter(|a| a.health > 0)
            .map(|a| ((a.eye() - eye).length(), a.health))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn kills(&self) -> u8 {
        self.squad.active as u8 - self.hostile_count()
    }

    pub fn weapon_warnings(&self) -> (bool, bool) {
        (self.weapon_frame.overheated, self.weapon_frame.jammed)
    }

    fn puff(&mut self, center: [f32; 3], dust: bool) {
        self.smoke[self.next_smoke] = Some(Smoke {
            center,
            age: 0.,
            dust,
        });
        self.next_smoke = (self.next_smoke + 1) % self.smoke.len();
    }
    pub fn smoke(&self) -> impl Iterator<Item = Smoke> + '_ {
        self.smoke.iter().flatten().copied()
    }
    pub fn traces(&self) -> impl Iterator<Item = DrillTrace> + '_ {
        self.rounds
            .iter()
            .flatten()
            .map(|r| r.trace)
            .chain(self.traces.iter().flatten().copied())
    }

    pub fn take_audio(&mut self) -> DrillAudio {
        std::mem::take(&mut self.audio)
    }

    pub fn bolt_progress(&self) -> f32 {
        self.visual_bolt_left / 0.050
    }

    pub fn hostile_count(&self) -> u8 {
        self.targets().filter(|(_, _, alive)| *alive).count() as u8
    }

    fn eye(&self, right: Vec2, shift: f32) -> (Vec2, f32) {
        let p = self.player.position;
        let mut reach = 0.0;
        // Walk the short sweep in <= 2.5 cm substeps. Center-to-end testing
        // alone would allow the camera to jump through a thin corner chord.
        let steps = (shift.abs() / 0.025).ceil() as usize;
        for i in 1..=steps {
            let next = shift * i as f32 / steps as f32;
            if !disc_clear(&self.arena, p + right * next, EYE_RADIUS) {
                break;
            }
            reach = next;
        }
        (p + right * reach, reach)
    }
}

fn dot(a: Vec2, b: Vec2) -> f32 {
    a.x * b.x + a.y * b.y
}

fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

fn axis(x: f32) -> f32 {
    finite(x).clamp(-1.0, 1.0)
}

fn basis(yaw: f32) -> (Vec2, Vec2) {
    let (sin, cos) = yaw.sin_cos();
    (Vec2::new(cos, -sin), Vec2::new(sin, cos))
}

fn slide(arena: &Arena, mut p: Vec2, delta: Vec2) -> Vec2 {
    let count = (delta.length() / 0.05).ceil().max(1.) as usize;
    let d = delta * (1. / count as f32);
    for _ in 0..count {
        for v in [Vec2::new(d.x, 0.0), Vec2::new(0.0, d.y)] {
            let next = p + v;
            if disc_clear(arena, next, BODY_RADIUS) {
                p = next;
            }
        }
    }
    p
}

fn disc_clear(arena: &Arena, p: Vec2, radius: f32) -> bool {
    for y in (p.y - radius).floor() as i32..=(p.y + radius).floor() as i32 {
        for x in (p.x - radius).floor() as i32..=(p.x + radius).floor() as i32 {
            if !matches!(arena.cell(x, y), Cell::Wall | Cell::Void) {
                continue;
            }
            let x = x as f32;
            let y = y as f32;
            let closest = Vec2::new(p.x.clamp(x, x + 1.0), p.y.clamp(y, y + 1.0));
            let delta = p - closest;
            if dot(delta, delta) <= radius * radius {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(drill: &mut Drill, input: DrillInput, frames: usize) {
        for _ in 0..frames {
            drill.step(input, 1.0 / 60.0);
        }
    }

    #[test]
    fn gu_n_test_geometry_and_spawn_stay_separate_from_contract() {
        let drill = Drill::default();
        assert_eq!(drill.hostile_count(), 4);
        let cells = guntest_map::collision_grid();
        assert_eq!(cells.len(), 702);
        assert_eq!(cells.iter().filter(|&&wall| wall).count(), 189);
        for (i, &wall) in cells.iter().enumerate() {
            assert_eq!(
                drill.cell((i % WIDTH) as i32, (i / WIDTH) as i32) == Cell::Wall,
                wall,
                "collision tile {i}"
            );
        }
        assert_eq!(drill.cell(12, 9), Cell::Wall);
        assert_eq!(drill.cell(10, 1), Cell::Wall);
        assert_eq!(drill.cell(13, 2), Cell::Floor);
        assert_eq!(drill.cell(27, 15), Cell::Wall);
        assert_eq!(
            drill.targets().collect::<Vec<_>>(),
            SPAWNS.map(|p| (p.x, p.y, true))
        );
        assert_ne!(
            crate::Contract::default().arena.cell(13, 2),
            drill.cell(13, 2)
        );
    }

    #[test]
    fn lean_pivots_at_stationary_hips_and_unwinds() {
        let mut drill = Drill::default();
        run(
            &mut drill,
            DrillInput {
                lean: 1.0,
                ..DrillInput::default()
            },
            36,
        );
        assert_eq!(drill.player.position, SPAWN);
        assert!((drill.view().x - (SPAWN.x + LEAN_MAX * LEAN_ROLL.cos())).abs() < 1.0e-5);
        assert!(drill.view().roll > 0.125);
        run(
            &mut drill,
            DrillInput {
                lean: -1.0,
                ..DrillInput::default()
            },
            40,
        );
        assert!((drill.view().x - (SPAWN.x - LEAN_MAX * LEAN_ROLL.cos())).abs() < 1.0e-5);
        assert!(drill.view().roll < -0.125);
        run(&mut drill, DrillInput::default(), 45);
        assert_eq!(drill.view().x, SPAWN.x);
        assert_eq!(drill.view().roll, 0.0);
    }

    #[test]
    fn lean_and_diagonal_movement_cannot_cross_cover() {
        let mut drill = Drill::default();
        drill.player.position = Vec2::new(11.26, 4.5);
        run(
            &mut drill,
            DrillInput {
                lean: -1.0,
                strafe: -1.0,
                forward: 1.0,
                ..DrillInput::default()
            },
            48,
        );
        let view = drill.view();
        assert!(view.x >= 11.0 + EYE_RADIUS);
        assert!(view.roll.abs() <= 0.17);
        assert!(drill.player.position.x > 11.0 + BODY_RADIUS);
        assert!(drill.player.position.y > 5.0);
        assert!(disc_clear(
            &drill.arena,
            Vec2::new(view.x, view.y),
            EYE_RADIUS
        ));
    }

    #[test]
    fn lean_sweep_does_not_put_camera_inside_the_wall() {
        let mut drill = Drill::default();
        drill.player.position = Vec2::new(11.093, 4.5);
        let original = drill.player.position;
        run(
            &mut drill,
            DrillInput {
                lean: -1.0,
                ..DrillInput::default()
            },
            30,
        );
        assert_eq!(drill.player.position, original);
        assert!(drill.view().x >= 11.0 + EYE_RADIUS);
    }

    #[test]
    fn firing_consumes_rounds_and_respects_vertical_aim_and_wall() {
        let mut drill = Drill::default();
        drill.squad.team[0].pos = Vec2::new(13.5, 6.0);
        drill.pitch = 0.9;
        drill.fire(drill.view());
        drill.advance_rounds(0.05);
        assert_eq!(drill.squad.team[0].health, 65);
        drill.pitch = 0.0;
        drill.fire(drill.view());
        drill.advance_rounds(0.05);
        assert!(drill.squad.team[0].health < 65);
        let health = drill.squad.team[0].health;
        drill.squad.team[0].pos = Vec2::new(13.5, 12.0);
        drill.fire(drill.view());
        drill.advance_rounds(0.05);
        assert_eq!(drill.squad.team[0].health, health);
        drill.step(
            DrillInput {
                fire: true,
                ..DrillInput::default()
            },
            0.02,
        );
        assert_eq!(drill.ammo(), (29, u16::MAX));
        run(
            &mut drill,
            DrillInput {
                reload: true,
                ..DrillInput::default()
            },
            12,
        );
        assert!(drill.reload_progress() > 0.0);
        run(&mut drill, DrillInput::default(), 130);
        assert_eq!(drill.ammo(), (30, u16::MAX));
        assert_eq!(drill.reload_progress(), 0.0);
    }

    #[test]
    fn invalid_input_keeps_simulation_finite() {
        let mut drill = Drill::default();
        drill.step(
            DrillInput {
                look_x: f32::NAN,
                look_y: f32::INFINITY,
                lean: f32::NAN,
                strafe: f32::INFINITY,
                ..DrillInput::default()
            },
            0.016,
        );
        let v = drill.view();
        assert_eq!((v.x, v.y), (SPAWN.x, SPAWN.y));
        assert!(v.pitch.is_finite() && v.yaw.is_finite());
    }

    #[test]
    fn audio_is_once_per_confirmed_action_and_cannot_walk_against_a_wall() {
        let mut drill = Drill::default();
        let dt = 1.0 / 60.0;
        drill.step(
            DrillInput {
                reload: true,
                ..Default::default()
            },
            dt,
        );
        assert!(drill.take_audio().is_empty()); // Full magazine.
        drill.step(
            DrillInput {
                fire: true,
                ..Default::default()
            },
            dt,
        );
        assert!(drill.take_audio().shot);
        assert!(drill.take_audio().is_empty());
        drill.step(
            DrillInput {
                reload: true,
                ..Default::default()
            },
            dt,
        );
        assert_eq!(drill.take_audio().reload, 1);
        let mut actual = Vec::new();
        for _ in 0..180 {
            drill.step(DrillInput::default(), dt);
            let a = drill.take_audio();
            if a.reload != 0 {
                actual.push(a.reload);
            }
        }
        assert_eq!(actual, [2, 4]);
        for _ in 0..240 {
            drill.step(
                DrillInput {
                    forward: -1.0,
                    ..Default::default()
                },
                dt,
            );
            drill.take_audio();
        }
        let start = drill.view();
        for _ in 0..120 {
            drill.step(
                DrillInput {
                    forward: -1.0,
                    ..Default::default()
                },
                dt,
            );
        }
        let end = drill.view();
        assert_eq!(start.y, end.y);
        assert_eq!(drill.take_audio().footsteps, 0);
    }

    #[test]
    fn trace_is_only_generated_on_fire_and_hits_wall_before_expiring() {
        let mut drill = Drill::default();
        assert!(drill.traces().next().is_none());
        drill.step(
            DrillInput {
                fire: true,
                ..Default::default()
            },
            1. / 60.,
        );
        assert!(!drill.traces().next().unwrap().impact);
        drill.step(DrillInput::default(), 1. / 60.);
        let trace = drill.traces().next().unwrap();
        assert!(trace.impact && !trace.struck_target);
        assert!((trace.to[1] - 9.0).abs() < 0.02);
        for _ in 0..15 {
            drill.step(DrillInput::default(), 1. / 60.);
        }
        assert!(drill.traces().next().is_none());
    }

    #[test]
    fn live_gu_n_test_uses_trauma_and_locks_hands_until_care_finishes() {
        let mut d = Drill::default();
        d.squad.patient.impact_at(3, None, 24., 301);
        let before = d.medical_telemetry();
        assert!(before[10] > 0.);
        d.step(
            DrillInput {
                treatment: 4,
                fire: true,
                ..Default::default()
            },
            1. / 60.,
        );
        assert_eq!(d.ammo().0, 30);
        assert_eq!(d.medical_telemetry()[31], 0.);
        run(&mut d, DrillInput::default(), 160);
        let after = d.medical_telemetry();
        assert_eq!(after[31], -1.);
        assert_eq!(after[10], 0.);
        assert_eq!(after[28], before[28] - 1.);
        assert!(after[3] < 1. && after[23] < 100.);
    }

    #[test]
    fn sprint_uses_real_collision_speed_and_causes_breath_cost() {
        let mut sprint = Drill::default();
        run(
            &mut sprint,
            DrillInput {
                forward: 1.,
                sprint: true,
                ..Default::default()
            },
            45,
        );
        let med = sprint.medical_telemetry();
        assert!(med[26] < 96.);
        assert!(sprint.medical_monitor()[0] > 68.);
        let mut grounded = Drill::default();
        grounded.step(
            DrillInput {
                jump: true,
                ..Default::default()
            },
            1. / 60.,
        );
        assert!(grounded.view().z > EYE);
        grounded.squad.patient.impact_at(5, None, 80., 301);
        let mut injured = Drill::default();
        injured.squad.patient = grounded.squad.patient;
        run(
            &mut injured,
            DrillInput {
                jump: true,
                ..Default::default()
            },
            10,
        );
        assert_eq!(injured.view().z, EYE);
    }

    #[test]
    fn squad_reports_and_wounds_come_from_real_visible_encounter() {
        let mut d = Drill::default();
        // In the unobstructed center entry lane; the other agents are removed.
        d.squad.team[0].pos = Vec2::new(13.5, 6.5);
        d.squad.team[0].face = Vec2::new(0., -1.);
        for a in &mut d.squad.team[1..] {
            a.health = 0;
        }
        let mut heard = false;
        for _ in 0..240 {
            d.step(DrillInput::default(), 1. / 60.);
            heard |= d.take_audio().hostile.is_some();
        }
        assert!(heard && d.status().0 > 0);
        assert!(d.medical_telemetry()[25] > 0. || d.health() < 100);
        d.squad.team[0].health = 0;
        run(&mut d, DrillInput::default(), 20);
        assert!(d.status().1 && d.enemy_frames().all(|a| a.down > 0.));
    }

    #[test]
    fn last_confirmed_hit_clears_the_range_and_disables_fire() {
        let mut d = Drill::default();
        // Last standing target in an unobstructed lane, with low HP.
        d.squad.team[0].pos = Vec2::new(13.5, 4.5);
        d.squad.team[0].health = 1;
        for guard in &mut d.squad.team[1..] {
            guard.health = 0;
        }
        d.step(
            DrillInput {
                fire: true,
                ..Default::default()
            },
            1. / 60.,
        );
        assert!(d.take_audio().shot);
        assert_eq!(d.hostile_count(), 0);
        assert!(d.status().1 && !d.status().2);
        assert!(d.traces().last().unwrap().struck_target);
        let ammo = d.ammo();
        for _ in 0..30 {
            d.step(
                DrillInput {
                    fire: true,
                    reload: true,
                    ..Default::default()
                },
                1. / 60.,
            );
            assert!(!d.take_audio().shot);
        }
        assert_eq!(d.ammo(), ammo);
    }

    #[test]
    fn gun_lags_but_aim_turns_immediately_and_pause_clears_momentum() {
        let mut d = Drill::default();
        let before = d.view();
        let dt = 1. / 60.;
        d.step(
            DrillInput {
                look_x: 0.24,
                forward: 1.,
                ..Default::default()
            },
            dt,
        );
        assert!((d.view().yaw - before.yaw - 0.24).abs() < 1.0e-6);
        assert!(d.weapon_motion().yaw < 0.);
        assert!(
            d.view().x > before.x,
            "turning right from spawn moves toward +X"
        );
        for _ in 0..10 {
            d.step(
                DrillInput {
                    forward: 1.,
                    ..Default::default()
                },
                dt,
            );
        }
        let moving = d.view();
        d.step(DrillInput::default(), dt);
        assert!(d.view().y > moving.y);
        d.suspend_motion();
        let still = d.view();
        d.step(DrillInput::default(), dt);
        assert_eq!(d.view().y, still.y);
        assert_eq!(d.view().yaw, still.yaw);
        assert_eq!(d.weapon_motion().yaw, 0.0);
    }

    #[test]
    fn flight_starts_at_rendered_socket_and_converges_on_pre_kick_aim() {
        for ads in [false, true] {
            let mut drill = Drill::default();
            let dt = 1. / 120.;
            let input = DrillInput {
                lean: 1.,
                ads,
                ..Default::default()
            };
            for _ in 0..96 {
                drill.step(input, dt);
            }
            let before = drill.view();
            drill.step(
                DrillInput {
                    fire: true,
                    ..input
                },
                dt,
            );
            let camera = drill.view();
            assert!(camera.pitch > before.pitch);
            assert!(drill.weapon_motion().kick > 0.);
            let t = drill.traces().next().unwrap();
            assert!(!t.impact);
            drill.advance_rounds(0.04);
            let t = drill.traces().next().unwrap();
            assert!(t.impact);
            assert!((t.to[0] - before.x).abs() < 1e-5);
            assert!((t.to[2] - before.z).abs() < 1e-5);
            let rig = Wf516Rig::with_sight(drill.weapon_motion(), camera.roll, drill.sight());
            let p = rig.point(wolf_engine::wf516::field_mesh().unwrap().muzzle_socket);
            let delta = Vec2::new(t.from[0] - camera.x, t.from[1] - camera.y);
            let (right, forward) = basis(camera.yaw);
            let (sp, cp) = camera.pitch.sin_cos();
            let (sr, cr) = camera.roll.sin_cos();
            let side = dot(delta, right);
            let along = dot(delta, forward);
            let height = t.from[2] - camera.z;
            let up = height * cp - along * sp;
            let depth = along * cp + height * sp;
            assert!(depth > 0.);
            assert!(((side * cr - up * sr) / depth - p[0] / p[2]).abs() < 1e-5);
            assert!(((side * sr + up * cr) / depth - p[1] / p[2]).abs() < 1e-5);
            for _ in 0..120 {
                drill.step(input, dt);
            }
            assert!(drill.view().pitch.abs() < 0.0001);
        }
    }

    #[test]
    fn mass_trails_input_and_returns_without_frame_rate_drift() {
        fn lag(mass: f32, hz: u16) -> f32 {
            let mut hold = Hold::default();
            hold.advance([0.14, 0.], 0., mass, 1. / f32::from(hz));
            for _ in 1..hz / 10 {
                hold.advance([0.; 2], 0., mass, 1. / f32::from(hz));
            }
            -hold.displacement[0]
        }
        assert!(lag(1.32, 120) > 3. * lag(0.66, 120));
        assert!((lag(1., 30) - lag(1., 120)).abs() < 0.00001);
    }

    #[test]
    fn station_shot_tracks_lagging_reticle_and_not_the_camera_centre() {
        let mut d = shift::Payroll::default()
            .depart(crate::story::Flight::Pit, Some(shift::Supply::Rifle))
            .unwrap();
        let dt = 1. / 120.;
        d.step(
            DrillInput {
                look_x: 0.21,
                ..Default::default()
            },
            dt,
        );
        let v = d.view();
        d.step(
            DrillInput {
                fire: true,
                ..Default::default()
            },
            dt,
        );
        let lag = d.aim_offset()[0];
        assert!(lag < -0.05);
        d.advance_rounds(0.04);
        let hit = d.traces().next().unwrap();
        assert!(hit.impact);
        let heading = (hit.to[0] - v.x).atan2(hit.to[1] - v.y);
        assert!((heading - v.yaw - lag.atan()).abs() < 0.015);
        d.suspend_motion();
        assert_eq!(d.aim_offset(), [0.; 2]);
    }
}
