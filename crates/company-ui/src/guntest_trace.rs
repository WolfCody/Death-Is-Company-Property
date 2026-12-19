// SPDX-License-Identifier: GPL-3.0-or-later
//! WF516 5.56-style presentation geometry only. Never participates in a hit test.
type V3 = [f32; 3];
type Color = [u8; 4];

#[derive(Clone, Copy, Debug)]
pub struct Trace {
    pub from: V3,
    pub to: V3,
    pub age: f32,
    pub impact: bool,
    pub struck_target: bool,
}

const MAX_TAIL: f32 = 0.72;
const AFTERGLOW: f32 = 0.023;

fn add(a: V3, b: V3, scale: f32) -> V3 {
    std::array::from_fn(|i| a[i] + b[i] * scale)
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(v: V3) -> V3 {
    let length = v.into_iter().map(|x| x * x).sum::<f32>().sqrt();
    v.map(|x| x / length)
}

struct Flight {
    axis: V3,
    side: V3,
    up: V3,
    length: f32,
    duration: f32,
}

impl Trace {
    fn flight(self) -> Option<Flight> {
        if !self.age.is_finite()
            || self.age < 0.
            || !self.from.into_iter().chain(self.to).all(f32::is_finite)
        {
            return None;
        }
        let delta: V3 = std::array::from_fn(|i| self.to[i] - self.from[i]);
        let length = delta.into_iter().map(|x| x * x).sum::<f32>().sqrt();
        if !(0.005..128.).contains(&length) {
            return None;
        }
        let axis = delta.map(|x| x / length);
        let reference = if axis[2].abs() < 0.9 {
            [0., 0., 1.]
        } else {
            [0., 1., 0.]
        };
        let side = unit(cross(axis, reference));
        Some(Flight {
            axis,
            side,
            up: cross(side, axis),
            length,
            // Deliberately readable in-game timing, not a physical velocity.
            duration: (length * 0.004).clamp(0.022, 0.092),
        })
    }

    /// The software camera/photo and GLES render the same depth-tested mesh.
    /// The nose stays within the provided visual segment even at contact.
    pub fn visual_triangles(self, mut emit: impl FnMut([V3; 3], Color)) {
        let Some(f) = self.flight() else { return };
        let point = |distance: f32| add(self.from, f.axis, distance);
        let front = f.length * (self.age / f.duration).clamp(0., 1.);
        let post = (self.age - f.duration).max(0.);
        if post < AFTERGLOW && front > 0.001 {
            let fade = 1. - post / AFTERGLOW;
            let shank = (front - 0.045).max(0.);
            let length = MAX_TAIL * fade;
            let end = point(shank);
            let mid = point((shank - length * 0.46).max(0.));
            let tail = point((shank - length).max(0.));
            // Two crossed, tapered strips instead of a beam proportional to range.
            for v in [f.side, f.up] {
                let a = add(mid, v, 0.007 * fade);
                let b = add(mid, v, -0.007 * fade);
                let c = add(end, v, 0.014 * fade);
                let d = add(end, v, -0.014 * fade);
                emit([tail, a, b], [158, 72, 34, 255]);
                emit([a, c, d], [237, 148, 57, 255]);
                emit([a, d, b], [237, 148, 57, 255]);
            }
            if self.age < f.duration {
                // Stylized slender copper projectile: no casing in flight.
                let base = point((front - 0.069).max(0.));
                let tip = point(front);
                let ring = [f.side, f.up, f.side.map(|x| -x), f.up.map(|x| -x)];
                let r = 0.012_f32.min(front * 0.18);
                let colors = [[255, 221, 155, 255], [226, 142, 77, 255]];
                for (i, v) in ring.into_iter().enumerate() {
                    let w = ring[(i + 1) % ring.len()];
                    let a = add(end, v, r);
                    let b = add(end, w, r);
                    let c = add(base, v, r * 0.88);
                    let d = add(base, w, r * 0.88);
                    emit([a, b, tip], colors[i % 2]);
                    emit([a, c, b], colors[1]);
                    emit([b, c, d], colors[1]);
                }
            }
        }
        if self.impact && self.age >= f.duration && post < 0.065 {
            let t = post / 0.065;
            let c = if self.struck_target {
                [152, 191, 170, 255]
            } else {
                [250, 176, 85, 255]
            };
            let origin = point((f.length - 0.018 - 0.11 * t).max(0.));
            for (i, v) in [f.side, f.up, f.side.map(|x| -x)].into_iter().enumerate() {
                let at = add(origin, v, 0.019 + t * (0.09 + i as f32 * 0.021));
                let r = 0.017 * (1. - t);
                emit(
                    [add(at, v, r), add(at, v, -r), add(at, f.axis, -r * 1.9)],
                    c,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trace(range: f32, age: f32, impact: bool) -> Trace {
        Trace {
            from: [0.; 3],
            to: [range, 0., 0.],
            age,
            impact,
            struck_target: false,
        }
    }
    fn triangles(t: Trace) -> Vec<[V3; 3]> {
        let mut v = Vec::new();
        t.visual_triangles(|p, _| v.push(p));
        v
    }
    #[test]
    fn airborne_head_moves_forward_and_trail_does_not_scale_with_range() {
        let extent = |t: Trace| {
            let ts = triangles(t);
            let xs = || ts.iter().flatten().map(|p| p[0]);
            (
                xs().fold(f32::INFINITY, f32::min),
                xs().fold(f32::NEG_INFINITY, f32::max),
            )
        };
        for range in [1., 6., 40.] {
            let duration = trace(range, 0., false).flight().unwrap().duration;
            let head = |fraction| extent(trace(range, duration * fraction, false)).1;
            assert!(head(0.75) > head(0.25));
            let (back, front) = extent(trace(range, duration * 0.75, false));
            assert!(back >= 0. && front < range && front - back <= MAX_TAIL + 0.046);
        }
    }

    #[test]
    fn contact_replaces_the_head_and_invalid_packets_never_emit() {
        let start = trace(8., 0., true);
        let duration = start.flight().unwrap().duration;
        let airborne = triangles(Trace {
            age: duration - 0.002,
            ..start
        });
        let contact = triangles(Trace {
            age: duration + 0.002,
            ..start
        });
        assert!(airborne.len() > contact.len());
        assert!(contact.iter().flatten().all(|p| p[0] <= 8.001));
        assert!(triangles(Trace {
            age: duration + 0.07,
            ..start
        })
        .is_empty());
        assert!(triangles(trace(0., 0.01, false)).is_empty());
        assert!(triangles(trace(8., f32::NAN, false)).is_empty());
        assert!(triangles(trace(f32::INFINITY, 0.01, false)).is_empty());
    }
}
