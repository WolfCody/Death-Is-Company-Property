// SPDX-License-Identifier: GPL-3.0-or-later
//! Positions in metres. The renderers and movement share these footprints.
use wolf_engine::Vec2;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Port {
    Bridge,
    Radio,
    Mess,
    Bath,
    Winch,
    Rack,
    Hatch,
}
use Port::*;
impl Port {
    pub fn name(self) -> &'static str {
        match self {
            Bridge => "РУБКА",
            Radio => "РАЦИЯ",
            Mess => "КАМБУЗ",
            Bath => "ВАННА",
            Winch => "ЛЕБЁДКА",
            Rack => "ГНЁЗДА",
            Hatch => "ШЛЮЗ",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Fixture {
    pub center: Vec2,
    pub size: Vec2,
    pub port: Option<Port>,
}
impl Fixture {
    pub fn distance(&self, p: Vec2) -> f32 {
        Vec2::new(
            ((p.x - self.center.x).abs() - self.size.x * 0.5).max(0.),
            ((p.y - self.center.y).abs() - self.size.y * 0.5).max(0.),
        )
        .length()
    }
}
pub fn fixtures() -> Vec<Fixture> {
    let mut list = vec![];
    let mut add = |x, y, w, h, port| {
        list.push(Fixture {
            center: Vec2::new(x, y),
            size: Vec2::new(w, h),
            port,
        })
    };
    add(0., 0.24, 2.35, 0.48, Some(Hatch));
    for y in [6., 12.] {
        for side in [-1., 1.] {
            add(side * 2.55, y, 2.5, 0.48, None);
        }
    }
    add(0., 16., 3.4, 1.1, Some(Bridge));
    add(3.15, 14.3, 1.1, 2., Some(Radio));
    add(-3.1, 14.6, 1.2, 2.8, None);
    add(-2.78, 9., 1.6, 3.2, Some(Bath));
    add(2.92, 9., 1.5, 3.1, Some(Mess));
    add(-2.72, 3.26, 1.7, 2.4, Some(Winch));
    add(3., 3.5, 1.4, 3.23, Some(Rack));
    list
}
pub fn walkable(fixtures: &[Fixture], p: Vec2) -> bool {
    p.x.abs() < 3.47 && p.y > 0.33 && p.y < 17.65 && fixtures.iter().all(|f| f.distance(p) >= 0.32)
}

/// The deck is safe. None of the arena's combat, inventory or timers tick here.
pub struct Walk {
    fittings: Vec<Fixture>,
    pub position: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    stride: f32,
    pub bob: f32,
}

impl Default for Walk {
    fn default() -> Self {
        Self {
            fittings: fixtures(),
            position: Vec2::new(0., 14.16),
            yaw: 0.,
            pitch: -0.075,
            stride: 0.,
            bob: 0.,
        }
    }
}

impl Walk {
    pub fn fittings(&self) -> &[Fixture] {
        &self.fittings
    }
    pub fn arrive(&mut self, lost: bool) {
        (self.position, self.yaw) = if lost {
            (Vec2::new(-0.75, 9.), -std::f32::consts::FRAC_PI_2)
        } else {
            (Vec2::new(0., 1.48), 0.)
        };
        self.pitch = -0.21;
        self.bob = 0.;
        self.stride = 0.;
    }
    pub fn nearest(&self) -> Option<Port> {
        self.fittings
            .iter()
            .filter_map(|f| {
                let port = f.port?;
                let distance = f.distance(self.position);
                (distance < 1.48).then_some((port, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(port, _)| port)
    }
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - dy).clamp(-1.22, 1.22);
    }
    /// Fixed 120 Hz. Slide along the free axis when meeting a bulkhead.
    pub fn tick(&mut self, [right, forward]: [f32; 2]) -> bool {
        let (s, c) = self.yaw.sin_cos();
        let k = 3.15 / 120. / right.hypot(forward).max(1.);
        let delta = Vec2::new(c * right + s * forward, c * forward - s * right) * k;
        let start = self.position;
        for d in [Vec2::new(delta.x, 0.), Vec2::new(0., delta.y)] {
            if walkable(&self.fittings, self.position + d) {
                self.position = self.position + d;
            }
        }
        let distance = (self.position - start).length();
        self.stride += distance * 7.1;
        let step = self.stride >= std::f32::consts::TAU;
        if step {
            self.stride -= std::f32::consts::TAU;
        }
        self.bob += (0.022 * self.stride.sin() * (distance * 50.).min(1.) - self.bob) * 0.17;
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn central_passage_reaches_every_station_and_stops_at_both_ends() {
        let mut walk = Walk::default();
        assert_eq!(walk.nearest(), Some(Bridge));
        for _ in 0..700 {
            walk.tick([0., -1.]);
        }
        assert_eq!(walk.nearest(), Some(Hatch));
        assert!(walk.position.y >= 0.79);
        for (height, port, side) in [
            (3.3, Winch, -1.),
            (3.3, Rack, 1.),
            (9., Bath, -1.),
            (9., Mess, 1.),
            (14.5, Radio, 1.),
        ] {
            for _ in 0..256 {
                if walk.position.y >= height {
                    break;
                }
                walk.tick([0., 1.]);
            }
            for _ in 0..130 {
                walk.tick([side, 0.]);
            }
            assert_eq!(walk.nearest(), Some(port));
            assert!(walkable(walk.fittings(), walk.position));
            for _ in 0..130 {
                if walk.position.x * side <= 0.02 {
                    break;
                }
                walk.tick([-side, 0.]);
            }
        }
        for _ in 0..210 {
            walk.tick([0., 1.]);
        }
        assert_eq!(walk.nearest(), Some(Bridge));
        assert!(walk.position.y < 15.14);
        walk.arrive(true);
        assert_eq!(walk.nearest(), Some(Bath));
        walk.arrive(false);
        assert_eq!(walk.nearest(), Some(Hatch));
    }
}
