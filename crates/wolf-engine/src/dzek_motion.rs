// SPDX-License-Identifier: GPL-3.0-or-later
//! Wolf Operator mass for the Company test scene. Held-weapon spring profiles,
//! gait and WF516 impulses adapted from Dungeon commit 67b76d4:
//! dungeon-render/src/viewmodel.rs and viewmodel/black_wolf_dzek.rs.
use crate::Vec2;
use std::f32::consts::{PI, TAU};
pub const WALK_SPEED: f32 = 3.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub velocity: Vec2,
    phase: f32,
    lift: f32,
    bank: f32,
    side: f32,
}
impl Body {
    /// Velocity in world space; changing aim neither rotates this momentum nor
    /// introduces hidden aim smoothing. Target magnitude uses actual injuries.
    pub fn drive(&mut self, target: Vec2, dt: f32) -> Vec2 {
        let difference = target - self.velocity;
        let length = difference.length();
        let opposing = target.x * self.velocity.x + target.y * self.velocity.y < 0.0;
        let rate = if target.length() < 0.01 {
            20.0
        } else if opposing {
            23.0
        } else {
            15.0
        };
        self.velocity = self.velocity + difference * (rate * dt / length.max(rate * dt));
        self.velocity * dt
    }

    pub fn settle(&mut self, wanted: Vec2, moved: Vec2, side: Vec2, dt: f32) -> f32 {
        if (wanted.x - moved.x).abs() > 0.0001 {
            self.velocity.x = 0.0;
        }
        if (wanted.y - moved.y).abs() > 0.0001 {
            self.velocity.y = 0.0;
        }
        let speed = (moved.length() / dt / 6.5).clamp(0., 1.);
        self.phase = (self.phase + dt * speed * 8.2).rem_euclid(TAU);
        let lateral = (moved.x * side.x + moved.y * side.y) / dt;
        self.lift = (self.phase * 2.).sin().abs() * speed * 0.0055;
        self.side = self.phase.sin() * speed * 0.0032;
        self.bank = lateral * 0.010;
        speed
    }
    pub fn camera_offsets(&self) -> (f32, f32) {
        (self.lift, self.bank)
    }
    pub fn lateral_offset(&self) -> f32 {
        self.side
    }
    pub fn phase(&self) -> f32 {
        self.phase
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    position: f32,
    velocity: f32,
}
impl Spring {
    fn advance(&mut self, target: f32, dt: f32, stiffness: f32, damping: f32, limit: f32) {
        let acceleration = (target - self.position) * stiffness - self.velocity * damping;
        self.velocity += acceleration * dt;
        self.position += self.velocity * dt;
        if self.position.abs() > limit {
            self.position = self.position.clamp(-limit, limit);
            self.velocity = 0.;
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Offsets {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub lateral: f32,
    pub vertical: f32,
    pub rearward: f32,
    pub kick: f32,
    pub bob_phase: f32,
    pub yaw_sway: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DzekMotion {
    previous: Option<[f32; 2]>,
    yaw: Spring,
    pitch: Spring,
    roll: Spring,
    lateral: Spring,
    vertical: Spring,
    gait_lateral: Spring,
    gait_vertical: Spring,
    gait_roll: Spring,
    rearward: Spring,
    kick: Spring,
    phase: f32,
}
impl DzekMotion {
    pub fn prime(&mut self, yaw: f32, pitch: f32) {
        self.previous = Some([yaw, pitch]);
    }

    pub fn advance(&mut self, yaw: f32, pitch: f32, dt: f32, speed: f32) {
        self.advance_rig(yaw, pitch, dt, speed, true);
    }

    /// Field Wolf uses the normal springs and the weapon's own kick.
    pub fn advance_field(&mut self, yaw: f32, pitch: f32, dt: f32) {
        self.advance_rig(yaw, pitch, dt, 0., false);
    }

    fn advance_rig(&mut self, yaw: f32, pitch: f32, dt: f32, speed: f32, heavy: bool) {
        if ![yaw, pitch, dt, speed].into_iter().all(f32::is_finite)
            || !(0.0001..=0.05).contains(&dt)
        {
            return;
        }
        let [old_yaw, old_pitch] = self.previous.replace([yaw, pitch]).unwrap_or([yaw, pitch]);
        let arc = (yaw - old_yaw + PI).rem_euclid(TAU) - PI;
        let yaw_rate = arc / dt;
        let pitch_rate = (pitch - old_pitch) / dt;
        // Same heavy rig as the original. Camera-space yaw is signed so the
        // foreground trails touch motion instead of pulling the view with it.
        let (w, k, d) = if heavy {
            (1.28, 0.58, 0.76)
        } else {
            (1., 1., 1.)
        };
        self.yaw.advance(
            (-yaw_rate * 0.028 * w).clamp(-0.105, 0.105),
            dt,
            118. * k,
            21. * d,
            0.105,
        );
        self.pitch.advance(
            (-pitch_rate * 0.024 * w).clamp(-0.075, 0.075),
            dt,
            108. * k,
            19. * d,
            0.075,
        );
        self.roll.advance(
            (-yaw_rate * 0.014 * w).clamp(-0.055, 0.055),
            dt,
            92. * k,
            17. * d,
            0.055,
        );
        self.lateral.advance(
            (-yaw_rate * 0.0045 * w).clamp(-0.035, 0.035),
            dt,
            96. * k,
            18. * d,
            0.035,
        );
        self.vertical.advance(
            (-pitch_rate * 0.0035 * w).clamp(-0.025, 0.025),
            dt,
            96. * k,
            18. * d,
            0.025,
        );
        if !heavy {
            return;
        }
        let movement = speed.clamp(0., 1.);
        self.phase = (self.phase + dt * movement * 9.0).rem_euclid(TAU);
        let gait = movement * 0.8;
        self.gait_lateral
            .advance(self.phase.sin() * gait * 0.045, dt, 95., 15., 0.085);
        self.gait_vertical
            .advance((self.phase * 2.).sin() * gait * 0.035, dt, 135., 17., 0.07);
        self.gait_roll
            .advance(self.phase.cos() * gait * 0.032, dt, 85., 13., 0.065);
        self.rearward.advance(0., dt, 190., 21., 0.20);
        self.kick.advance(0., dt, 155., 17., 0.24);
    }

    /// Original WF516 rig impulse. Presentation only; never affects aim or damage.
    pub fn shot(&mut self) {
        self.rearward.velocity = (self.rearward.velocity + 2.9).min(6.);
        self.kick.velocity = (self.kick.velocity + 1.25).min(7.);
    }
    pub fn offsets(self) -> Offsets {
        Offsets {
            yaw: self.yaw.position,
            pitch: self.pitch.position + self.kick.position,
            roll: self.roll.position + self.gait_roll.position,
            lateral: self.lateral.position + self.gait_lateral.position,
            vertical: self.vertical.position + self.gait_vertical.position,
            rearward: self.rearward.position.max(0.),
            ..Default::default()
        }
    }
}

type V3 = [f32; 3];
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(a: V3) -> V3 {
    let scale = dot(a, a).sqrt().max(1.0e-5).recip();
    a.map(|v| v * scale)
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

const RIGHT: V3 = [1., 0., 0.];
const UP: V3 = [0., 1., 0.];
const FORWARD: V3 = [0., 0., 1.];
const SCALE: f32 = 0.78;
fn scale(v: V3, a: f32) -> V3 {
    v.map(|x| x * a)
}
fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn rotate(v: V3, axis: V3, angle: f32) -> V3 {
    let (s, c) = angle.sin_cos();
    // Reversed cross product because the camera basis is left-handed.
    add(
        add(scale(v, c), scale(cross(v, axis), s)),
        scale(axis, dot(axis, v) * (1. - c)),
    )
}

/// Dungeon bodycam_viewmodel_transform_for, in the already rolled camera
/// basis [right, up, forward]. The motion controller stores screen-right yaw,
/// opposite to rotation about the world up axis. Do not roll a second time.
pub struct Wf516Rig {
    origin: V3,
    axes: [V3; 3],
}
impl Wf516Rig {
    pub fn new(m: Offsets, roll: f32) -> Self {
        Self::with_sight(m, roll, 0.)
    }
    pub fn with_sight(m: Offsets, _roll: f32, sight: f32) -> Self {
        let sight = sight.clamp(0., 1.);
        let sight = sight * sight * (3. - 2. * sight);
        let free = 1. - sight;
        let kick = m.kick.clamp(0., 1.);
        let [lateral, vertical, rearward] = [m.lateral, m.vertical, m.rearward];
        let hip = [
            0.32 + m.bob_phase.sin() * 0.027 + m.yaw_sway * 0.10 + lateral,
            -0.384 + (2. * m.bob_phase).sin() * 0.022 - kick * 0.070 + vertical,
            1.04 - kick * 0.16 - rearward,
        ];
        let shoulder = [
            0.,
            -SCALE * crate::wf516::SIGHT_HEIGHT,
            0.43 - rearward * 0.32 - kick * 0.07,
        ];
        let origin = add(scale(hip, free), scale(shoulder, sight));
        let bore = normalize(add(scale(FORWARD, 30.), scale(origin, -1.)));
        let aim = add(scale(bore, free), scale(FORWARD, sight));
        let [yaw, pitch, roll] = [-m.yaw, m.pitch, m.roll].map(|v| v * free);
        let forward = normalize(rotate(rotate(aim, UP, yaw), RIGHT, pitch));
        let up = rotate(rotate(UP, RIGHT, pitch), forward, roll);
        let up = normalize(add(up, scale(forward, -dot(up, forward))));
        let (s, c) = (kick * 0.47 * free).sin_cos();
        let x = scale(add(scale(forward, c), scale(up, s)), SCALE);
        let y = scale(add(scale(up, c), scale(forward, -s)), SCALE);
        let z = scale(normalize(cross(y, x)), SCALE);
        Self {
            origin,
            axes: [x, y, z],
        }
    }
    pub fn basis(&self) -> [V3; 4] {
        [self.origin, self.axes[0], self.axes[1], self.axes[2]]
    }
    pub fn point(&self, p: V3) -> V3 {
        let [x, y, z] = self.axes;
        add(
            self.origin,
            add(add(scale(x, p[0]), scale(y, p[1])), scale(z, p[2])),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fully_shouldered_original_sight_is_aligned_and_ignores_angular_lag() {
        let lens = [0.35, (277. - 149.) * 0.00256, 0.];
        let m = Offsets {
            yaw: 0.12,
            pitch: -0.1,
            roll: 0.03,
            lateral: 0.04,
            vertical: 0.02,
            rearward: 0.03,
            ..Default::default()
        };
        let ads = Wf516Rig::with_sight(m, 0.1, 1.).point(lens);
        assert!(ads[0].abs() < 1e-6 && ads[1].abs() < 1e-6);
        assert!(ads[2] > 0.43);
        assert!(Wf516Rig::new(m, 0.1).point(lens)[0] > 0.2);
    }
    #[test]
    fn momentum_builds_brakes_and_loses_wall_normal() {
        let mut b = Body::default();
        let right = Vec2::new(0., 1.);
        let dt = 1. / 60.;
        let first = b.drive(Vec2::new(WALK_SPEED, 0.), dt);
        assert!(first.x > 0.0 && first.x < 0.01);
        for _ in 0..20 {
            let m = b.drive(Vec2::new(WALK_SPEED, 0.), dt);
            b.settle(m, m, right, dt);
        }
        assert!(b.velocity.x > 2.8);
        let coast = b.drive(Vec2::new(0., 0.), dt);
        assert!(coast.x > 0.03);
        b.settle(coast, Vec2::new(0., 0.), right, dt);
        assert_eq!(b.velocity.x, 0.);
        assert!(b.camera_offsets().0.abs() <= 0.026);
    }

    #[test]
    fn original_rifle_springs_lag_and_settle() {
        let mut d = DzekMotion::default();
        let dt = 1. / 60.;
        d.prime(TAU - 0.025, 0.0);
        d.advance(0.02, 0.0, dt, 0.0);
        assert!(d.offsets().yaw < 0.0 && d.offsets().yaw > -0.02);
        d.shot();
        d.advance(0.02, 0.0, dt, 0.0);
        assert!(d.offsets().rearward > 0.016 && d.offsets().pitch > 0.);
        for _ in 0..180 {
            d.advance(0.02, 0.0, dt, 0.0);
        }
        let m = d.offsets();
        assert!(m.rearward < 0.00001 && m.pitch.abs() < 0.00001 && m.yaw.abs() < 0.00001);
    }
}
