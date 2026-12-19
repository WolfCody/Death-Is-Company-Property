// SPDX-License-Identifier: GPL-3.0-or-later
//! Stand-alone GuNTest reproduction. Occupancy is ported from Dungeon
//! 67b76d483e4ad699a2cfa793d67c8b5344999dcd; never edits a salvage contract.
use wolf_engine::dzek_motion::{Body, DzekMotion, Offsets, Wf516Rig, WALK_SPEED};
use wolf_engine::{raycast, Arena, BodyPart, Cell, FireResult, HostileBrain, Operator, Vec2};

pub const WIDTH: usize = 27;
pub const HEIGHT: usize = 26;
pub const CEILING: f32 = 3.45;
pub const TARGET_HEIGHT: f32 = 1.80;
pub const TARGET_RADIUS: f32 = 0.30;
pub const SPAWN: Vec2 = Vec2::new(13.5, 2.5);
const EYE: f32 = 1.65;
const BODY_RADIUS: f32 = 0.25;
const EYE_RADIUS: f32 = 0.09;
const LEAN_MAX: f32 = 0.39;
const SPAWNS: [Vec2; 4] = [
    Vec2::new(12.5, 12.5),
    Vec2::new(6.5, 14.5),
    Vec2::new(20.5, 15.5),
    Vec2::new(14.5, 22.5),
];
// Half-open rectangles from Dungeon world_mesh/gun_test.rs. Both the new
// test renderer and the simulation consume this same cell map.
const WALLS: [[usize; 4]; 27] = [
    [0, 0, 27, 1],
    [0, 25, 27, 26],
    [0, 1, 1, 25],
    [26, 1, 27, 25],
    [10, 1, 11, 8],
    [16, 1, 17, 8],
    [12, 9, 15, 10],
    [3, 7, 8, 8],
    [19, 7, 24, 8],
    [4, 3, 6, 4],
    [21, 3, 23, 4],
    [8, 11, 10, 14],
    [17, 11, 19, 14],
    [3, 12, 5, 13],
    [22, 12, 24, 13],
    [1, 16, 4, 17],
    [23, 16, 26, 17],
    [12, 15, 15, 18],
    [6, 18, 9, 19],
    [18, 18, 21, 19],
    [10, 19, 11, 21],
    [16, 19, 17, 21],
    [2, 21, 5, 22],
    [22, 21, 25, 22],
    [7, 22, 8, 25],
    [19, 22, 20, 25],
    [12, 20, 15, 21],
];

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
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DrillAudio {
    pub shot: bool,
    /// Release = 1, insert = 2, bolt = 4.
    pub reload: u8,
    pub footsteps: u8,
}
impl DrillAudio {
    pub fn is_empty(self) -> bool {
        !self.shot && self.reload == 0 && self.footsteps == 0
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
struct Target {
    actor: Operator,
    brain: HostileBrain,
}

#[derive(Clone, Debug)]
pub struct Drill {
    arena: Arena,
    player: Operator,
    targets: [Target; SPAWNS.len()],
    yaw: f32,
    pitch: f32,
    lean: f32,
    reload_remaining: f32,
    visual_bolt_left: f32,
    audio: DrillAudio,
    gait_distance: f32,
    traces: [Option<DrillTrace>; 4],
    mass: Body,
    held_weapon: DzekMotion,
    next_trace: usize,
}

impl Default for Drill {
    fn default() -> Self {
        let mut arena = Arena::default();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                arena.set(x, y, Cell::Floor);
            }
        }
        for [l, t, r, b] in WALLS {
            for y in t..b {
                for x in l..r {
                    arena.set(x, y, Cell::Wall);
                }
            }
        }
        Self {
            arena,
            player: Operator::new(1, SPAWN, false),
            targets: std::array::from_fn(|i| {
                let mut brain = HostileBrain::new(SPAWNS[i]);
                brain.fire_cooldown = 0.7 + 0.2 * i as f32;
                Target {
                    actor: Operator::new(301 + i as u32, SPAWNS[i], true),
                    brain,
                }
            }),
            yaw: core::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            lean: 0.0,
            reload_remaining: 0.0,
            visual_bolt_left: 0.0,
            audio: DrillAudio::default(),
            gait_distance: 0.0,
            traces: [None; 4],
            mass: Body::default(),
            held_weapon: {
                let mut m = DzekMotion::default();
                m.prime(core::f32::consts::FRAC_PI_2, 0.0);
                m
            },
            next_trace: 0,
        }
    }
}

impl Drill {
    pub fn step(&mut self, input: DrillInput, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.05);
        self.visual_bolt_left = (self.visual_bolt_left - dt).max(0.0);
        for trace in &mut self.traces {
            if let Some(t) = trace {
                t.age += dt;
                if t.age >= 0.18 {
                    *trace = None;
                }
            }
        }
        if self.health() == 0 {
            return;
        }
        let (view_x, view_y) = (finite(input.look_x), finite(input.look_y));
        self.yaw = (self.yaw + view_x.clamp(-1.0, 1.0)).rem_euclid(core::f32::consts::TAU);
        self.pitch = (self.pitch + view_y.clamp(-1.0, 1.0)).clamp(-1.38, 1.38);
        let (right, forward) = basis(self.yaw);
        let dir = forward * axis(input.forward) + right * axis(input.strafe);
        let target =
            dir * (WALK_SPEED * self.player.injuries.movement_scale() / dir.length().max(1.0));
        let delta = self.mass.drive(target, dt);
        let old_position = self.player.position;
        self.player.position = slide(&self.arena, old_position, delta);
        let moved = self.player.position - old_position;
        let speed = self.mass.settle(delta, moved, right, dt);
        self.held_weapon.advance(self.yaw, self.pitch, dt, speed);
        // Use actual metres travelled, not stick motion against a wall.
        self.gait_distance += moved.length();
        if self.gait_distance >= 1.06 {
            self.gait_distance -= 1.06;
            self.audio.footsteps = self.audio.footsteps.saturating_add(1);
        }
        let take = axis(input.lean) * LEAN_MAX;
        self.lean += (take - self.lean).clamp(-2.8 * dt, 2.8 * dt);

        self.player.tick(dt);
        let old = self.reload_remaining;
        self.reload_remaining = (old - dt).max(0.0);
        let weapon = &mut self.player.weapon;
        if old > 0.0 {
            let insert_at = weapon.spec.reload_seconds * (1.0 - 0.52);
            if old > insert_at && self.reload_remaining <= insert_at {
                self.audio.reload |= 2;
            }
            if self.reload_remaining == 0.0 {
                self.audio.reload |= 4;
            }
        }
        if input.reload
            && self.reload_remaining == 0.0
            && weapon.loaded < weapon.spec.magazine
            && weapon.reserve > 0
        {
            weapon.start_reload();
            self.reload_remaining = weapon.spec.reload_seconds;
            self.audio.reload |= 1;
        }
        if input.fire && weapon.fire() == FireResult::Fired {
            self.visual_bolt_left = 0.050;
            self.audio.shot = true;
            self.held_weapon.shot();
            self.fire();
        }
        let eye = self.eye().0;
        for target in &mut self.targets {
            // Cover, target locomotion and visible-only response use the existing
            // game's basic AI. Dungeon-specific squad tactics are not coupled in.
            let from = target.actor.position;
            let fired = target.brain.tick(dt, &self.arena, &mut target.actor, eye);
            target.actor.position = slide(&self.arena, from, target.actor.position - from);
            target.actor.tick(dt);
            if fired && clear(&self.arena, target.actor.position, eye) {
                self.player.injuries.wound(BodyPart::Chest, 10.0);
                self.player.health = (self.player.health - 7.0).max(0.0);
            }
        }
    }

    pub fn view(&self) -> DrillView {
        let (p, reach) = self.eye();
        let (lift, bank) = self.mass.camera_offsets();
        DrillView {
            x: p.x,
            y: p.y,
            z: EYE - reach.abs() * 0.08 + lift,
            yaw: self.yaw,
            pitch: self.pitch,
            roll: reach * (0.145 / LEAN_MAX) + bank,
        }
    }

    pub fn weapon_motion(&self) -> Offsets {
        self.held_weapon.offsets()
    }

    pub fn suspend_motion(&mut self) {
        self.mass = Body::default();
        self.held_weapon = DzekMotion::default();
        self.held_weapon.prime(self.yaw, self.pitch);
        self.lean = 0.0;
        self.visual_bolt_left = 0.0;
        self.traces.fill(None);
        self.audio = DrillAudio::default();
    }

    pub fn cell(&self, x: i32, y: i32) -> Cell {
        self.arena.cell(x, y)
    }

    pub fn targets(&self) -> impl Iterator<Item = (f32, f32, bool)> + '_ {
        self.targets
            .iter()
            .map(|t| (t.actor.position.x, t.actor.position.y, t.actor.health > 0.0))
    }

    pub fn health(&self) -> u8 {
        self.player.health.clamp(0.0, 100.0).ceil() as u8
    }

    pub fn ammo(&self) -> (u16, u16) {
        (self.player.weapon.loaded, self.player.weapon.reserve)
    }

    /// Normalized in-progress pose for the model; zero also represents idle.
    pub fn reload_progress(&self) -> f32 {
        if self.reload_remaining > 0.0 {
            (1.0 - self.reload_remaining / self.player.weapon.spec.reload_seconds).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn traces(&self) -> impl Iterator<Item = DrillTrace> + '_ {
        self.traces.iter().flatten().copied()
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

    fn eye(&self) -> (Vec2, f32) {
        let p = self.player.position;
        let (right, _) = basis(self.yaw);
        let mut reach = 0.0;
        // Walk the short sweep in <= 2.5 cm substeps. Center-to-end testing
        // alone would allow the camera to jump through a thin corner chord.
        let steps = (self.lean.abs() / 0.025).ceil() as usize;
        for i in 1..=steps {
            let next = self.lean * i as f32 / steps as f32;
            if !disc_clear(&self.arena, p + right * next, EYE_RADIUS) {
                break;
            }
            reach = next;
        }
        (p + right * reach, reach)
    }

    fn fire(&mut self) {
        let view = self.view();
        let eye = Vec2::new(view.x, view.y);
        let (right, forward) = basis(view.yaw);
        let wall = raycast::cast(&self.arena, eye, forward, 40.0);
        let limit = wall.as_ref().map_or(40.0, |hit| hit.distance);
        let pitch = view.pitch.tan();
        let mut nearest = None;
        let mut best = limit;
        for (i, target) in self.targets.iter().enumerate() {
            if target.actor.health <= 0.0 {
                continue;
            }
            let rel = target.actor.position - eye;
            let d = dot(rel, forward);
            let perpendicular = rel - forward * d;
            let radius_sq = TARGET_RADIUS.powi(2) - dot(perpendicular, perpendicular);
            if d <= 0.0 || radius_sq < 0.0 {
                continue;
            }
            let chord = radius_sq.sqrt();
            let mut entry = (d - chord).max(0.01);
            let mut exit = (d + chord).min(best);
            if pitch.abs() > 1.0e-6 {
                let a = (0.12 - view.z) / pitch;
                let b = (TARGET_HEIGHT - view.z) / pitch;
                entry = entry.max(a.min(b));
                exit = exit.min(a.max(b));
            }
            if entry < exit {
                best = entry;
                nearest = Some(i);
            }
        }
        // View-only packet. The existing hit result stays unchanged; floor
        // and ceiling simply prevent a cosmetic trail continuing out of view.
        let ceiling_or_floor = if pitch > 0.0001 {
            (CEILING - view.z) / pitch
        } else if pitch < -0.0001 {
            -view.z / pitch
        } else {
            f32::INFINITY
        };
        let d = best.min(ceiling_or_floor).max(0.0);
        let end = eye + forward * d;
        // Use the same transform as the rendered model. If the muzzle
        // would protrude through cover, pull the cosmetic trail inside it.
        let socket = wolf_engine::wf516::mesh()
            .map(|m| m.muzzle_socket)
            .unwrap_or([2.5856, 0.0, 0.0]);
        let local = Wf516Rig::new(self.weapon_motion(), view.roll).point(socket);
        let (sp, cp) = view.pitch.sin_cos();
        let (sr, cr) = view.roll.sin_cos();
        let side = local[0] * cr - local[1] * sr;
        let up = local[0] * sr + local[1] * cr;
        let along = local[2] * cp - up * sp;
        let vertical = local[2] * sp + up * cp;
        let clip = (d * 0.82 / along.max(0.01)).clamp(0.0, 1.0);
        let start = eye + (forward * along + right * side) * clip;
        self.traces[self.next_trace] = Some(DrillTrace {
            from: [start.x, start.y, view.z + vertical * clip],
            to: [end.x, end.y, (view.z + pitch * d).clamp(0.0, CEILING)],
            age: 0.0,
            impact: nearest.is_some() || wall.is_some() || ceiling_or_floor <= 40.0,
            struck_target: nearest.is_some() && best <= ceiling_or_floor,
        });
        self.next_trace = (self.next_trace + 1) % self.traces.len();
        if let Some(i) = nearest {
            let target = &mut self.targets[i].actor;
            let damage = self.player.weapon.spec.damage;
            target.injuries.wound(BodyPart::Chest, damage);
            target.health = (target.health - damage).max(0.0);
        }
    }
}

fn clear(arena: &Arena, a: Vec2, b: Vec2) -> bool {
    let delta = b - a;
    raycast::cast(arena, a, delta, delta.length()).is_none()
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
    (Vec2::new(-sin, cos), Vec2::new(cos, sin))
}

fn slide(arena: &Arena, mut p: Vec2, delta: Vec2) -> Vec2 {
    for v in [Vec2::new(delta.x, 0.0), Vec2::new(0.0, delta.y)] {
        let next = p + v;
        if disc_clear(arena, next, BODY_RADIUS) {
            p = next;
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
            24,
        );
        assert_eq!(drill.player.position, SPAWN);
        assert!((drill.view().x - (SPAWN.x - LEAN_MAX)).abs() < 1.0e-5);
        assert!(drill.view().roll > 0.13);
        run(
            &mut drill,
            DrillInput {
                lean: -1.0,
                ..DrillInput::default()
            },
            30,
        );
        assert!((drill.view().x - (SPAWN.x + LEAN_MAX)).abs() < 1.0e-5);
        assert!(drill.view().roll < -0.13);
        run(&mut drill, DrillInput::default(), 20);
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
                lean: 1.0,
                strafe: 1.0,
                forward: 1.0,
                ..DrillInput::default()
            },
            48,
        );
        let view = drill.view();
        assert!(view.x >= 11.0 + EYE_RADIUS);
        assert!(view.roll < 0.10);
        assert!(drill.player.position.x > 11.0 + BODY_RADIUS);
        assert!(drill.player.position.y > 5.0);
        assert!(disc_clear(
            &drill.arena,
            Vec2::new(view.x, view.y),
            EYE_RADIUS
        ));
    }

    #[test]
    fn firing_consumes_rounds_and_respects_vertical_aim_and_wall() {
        let mut drill = Drill::default();
        drill.targets[0].actor.position = Vec2::new(13.5, 6.0);
        drill.pitch = 0.9;
        drill.fire();
        assert_eq!(drill.targets[0].actor.health, 100.0);
        drill.pitch = 0.0;
        drill.fire();
        assert!(drill.targets[0].actor.health < 100.0);
        let health = drill.targets[0].actor.health;
        drill.targets[0].actor.position = Vec2::new(13.5, 12.0);
        drill.fire();
        assert_eq!(drill.targets[0].actor.health, health);
        drill.step(
            DrillInput {
                fire: true,
                ..DrillInput::default()
            },
            0.02,
        );
        assert_eq!(drill.ammo(), (29, 90));
        run(
            &mut drill,
            DrillInput {
                reload: true,
                ..DrillInput::default()
            },
            12,
        );
        assert!(drill.reload_progress() > 0.0);
        run(&mut drill, DrillInput::default(), 110);
        assert_eq!(drill.ammo(), (30, 89));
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
        let trace = drill.traces().next().unwrap();
        assert!(trace.impact && !trace.struck_target);
        assert!((trace.to[1] - 9.0).abs() < 0.02);
        for _ in 0..15 {
            drill.step(DrillInput::default(), 1. / 60.);
        }
        assert!(drill.traces().next().is_none());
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
}
