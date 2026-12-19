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
    lift: Spring,
    bank: Spring,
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
        let speed = (moved.length() / dt / WALK_SPEED).clamp(0., 1.);
        self.phase = (self.phase + dt * speed * 10.1).rem_euclid(TAU);
        let side_speed = ((moved.x * side.x + moved.y * side.y) / dt / WALK_SPEED).clamp(-1.0, 1.0);
        self.lift.advance(
            (self.phase * 2.).sin() * speed * 0.019,
            dt,
            120.,
            19.,
            0.026,
        );
        self.bank.advance(
            self.phase.cos() * speed * 0.007 + side_speed * 0.007,
            dt,
            103.,
            17.,
            0.019,
        );
        speed
    }

    pub fn camera_offsets(&self) -> (f32, f32) {
        (self.lift.position, self.bank.position)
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
        let w = 1.28;
        let k = 0.58;
        let d = 0.76;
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

/// Shared camera-space transform; image, flash and tracer use the same socket.
pub struct Wf516Rig {
    origin: V3,
    x: V3,
    y: V3,
    z: V3,
    sin: f32,
    cos: f32,
}
impl Wf516Rig {
    pub fn new(m: Offsets, roll: f32) -> Self {
        Self::with_sight(m, roll, 0.)
    }

    pub fn with_sight(m: Offsets, roll: f32, sight: f32) -> Self {
        // Dungeon WF516 shoulder transform: lens height from the original
        // model, original 0.43 m shoulder offset and smoothstep blend.
        let sight = sight.clamp(0., 1.);
        let sight = sight * sight * (3. - 2. * sight);
        let free = 1. - sight;
        let hip = [0.32 + m.lateral, -0.384 + m.vertical, 1.04 - m.rearward];
        let shoulder = [
            0.,
            -0.78 * (277. - 149.) * 0.00256,
            0.43 - m.rearward * 0.32,
        ];
        let origin = std::array::from_fn(|i| hip[i] * free + shoulder[i] * sight);
        let bore = normalize([-origin[0], -origin[1], 30.0 - origin[2]]);
        let forward = [bore[0] * free, bore[1] * free, bore[2] * free + sight];
        let (sy, cy) = (m.yaw * free).sin_cos();
        let (sp, cp) = (m.pitch * free).sin_cos();
        let turned = [
            forward[0] * cy + forward[2] * sy,
            forward[1],
            forward[2] * cy - forward[0] * sy,
        ];
        let x = normalize([
            turned[0],
            turned[1] * cp + turned[2] * sp,
            turned[2] * cp - turned[1] * sp,
        ]);
        let up = normalize(std::array::from_fn(|i| {
            (if i == 1 { 1.0 } else { 0.0 }) - x[i] * x[1]
        }));
        let side = cross(up, x);
        let (sr, cr) = (m.roll * free).sin_cos();
        let y = std::array::from_fn(|i| up[i] * cr + side[i] * sr);
        let z = cross(y, x);
        let (sin, cos) = (roll * 0.55 * free).sin_cos();
        Self {
            origin,
            x,
            y,
            z,
            sin,
            cos,
        }
    }
    pub fn point(&self, [x, y, z]: V3) -> V3 {
        let p: V3 = std::array::from_fn(|i| {
            self.origin[i] + 0.78 * (self.x[i] * x + self.y[i] * y + self.z[i] * z)
        });
        [
            p[0] * self.cos + p[1] * self.sin,
            p[1] * self.cos - p[0] * self.sin,
            p[2],
        ]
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
