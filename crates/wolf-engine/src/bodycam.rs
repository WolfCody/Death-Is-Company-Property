// SPDX-License-Identifier: GPL-3.0-or-later
//! GuNTest presentation equations from Dungeon 7402c2765 (fps_runtime.rs,
//! camera.rs, FpsGpuRenderer.java). These values never change simulation input.

#[derive(Clone, Copy, Debug, Default)]
pub struct BodycamMotion {
    phase: f32,
    sway: f32,
    impact: f32,
    strength: f32,
    lateral_speed: f32,
}

impl BodycamMotion {
    pub fn tick(&mut self, dt: f32, speed: f32, lateral_speed: f32, look: f32, grounded: bool) {
        self.strength = (speed / 6.5).clamp(0., 1.);
        self.lateral_speed = lateral_speed;
        self.impact *= (-14. * dt).exp();
        let target = (-look * 0.36).clamp(-0.075, 0.075);
        self.sway += (target - self.sway) * (1. - (-18. * dt).exp());
        if grounded {
            self.phase = (self.phase + dt * self.strength * 8.2).rem_euclid(std::f32::consts::TAU);
        }
    }

    pub fn impact(&mut self, amount: f32) {
        self.impact = self.impact.max(amount.clamp(0., 1.));
    }

    /// Returns (roll in radians, lateral and vertical shifts in metres).
    pub fn offsets(self, lean: f32) -> [f32; 3] {
        [
            (-self.lateral_speed * 0.010 + self.sway * 0.34 + lean * 0.13 + self.impact * 0.034)
                .clamp(-0.17, 0.17),
            self.phase.sin() * self.strength * 0.0032
                + self.sway * 0.015
                + lean * 0.026
                + self.impact * 0.0012,
            (self.phase * 2.).sin().abs() * self.strength * 0.0055 - lean.abs() * 0.0035
                + self.impact * 0.006,
        ]
    }

    pub fn optics(self, hp: u8) -> BodycamOptics {
        BodycamOptics::from_motion(self.strength, self.impact, hp)
    }
}

impl BodycamOptics {
    /// Shared optics for the renderer and clean capture, from presentation motion.
    pub fn from_motion(strength: f32, impact: f32, hp: u8) -> Self {
        let strength = strength.clamp(0., 1.);
        let impact = impact.clamp(0., 1.);
        Self {
            lens: (0.40 + strength * 0.035 + impact * 0.07).clamp(0., 0.48),
            chroma: ((0.028 + impact * 0.12) * 0.30).clamp(0., 0.055),
            vignette: ((0.40 + impact * 0.12) * 1.4).clamp(0., 0.60),
            grain: ((0.045 + strength * 0.014 + impact * 0.065) * 0.85).clamp(0., 0.12),
            scanlines: ((0.035 + impact * 0.025) * 0.60).clamp(0., 0.08),
            critical: if hp > 0 {
                ((35. - f32::from(hp)) / 27.).clamp(0., 1.)
            } else {
                0.
            },
        }
    }
}

/// Donor's effective compositor coefficients (including the renderer's gains).
#[derive(Clone, Copy, Debug)]
pub struct BodycamOptics {
    pub lens: f32,
    pub chroma: f32,
    pub vignette: f32,
    pub grain: f32,
    pub scanlines: f32,
    pub critical: f32,
}

impl Default for BodycamOptics {
    fn default() -> Self {
        BodycamMotion::default().optics(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donor_idle_and_impact_limits() {
        let mut m = BodycamMotion::default();
        let idle = m.optics(100);
        assert!((idle.grain - 0.03825).abs() < 1e-6);
        assert!((idle.chroma - 0.0084).abs() < 1e-6);
        assert!((idle.vignette - 0.56).abs() < 1e-6);
        m.impact(1.);
        assert_eq!(m.optics(8).critical, 1.);
        assert_eq!(m.optics(0).critical, 0.);
        assert!(m.optics(100).chroma > idle.chroma * 5.);
        let [roll, offset, height] = m.offsets(0.);
        assert_eq!(roll, 0.034);
        assert_eq!(offset, 0.0012);
        assert_eq!(height, 0.006);
        for _ in 0..120 {
            m.tick(1. / 120., 0., 0., 0., true);
        }
        assert!((m.optics(100).lens - idle.lens).abs() < 1e-6);
    }

    #[test]
    fn grounded_stride_and_lateral_banking() {
        let mut m = BodycamMotion::default();
        m.tick(1. / 120., 6.5, -4.5, 0., false);
        assert_eq!(m.offsets(0.)[2], 0.);
        assert!((m.offsets(0.)[0] - 0.045).abs() < 1e-6);
        m.tick(1. / 120., 6.5, -4.5, 0., true);
        assert!(m.offsets(0.)[2] > 0.);
        assert!(m.optics(100).grain > BodycamOptics::default().grain);
    }
}
