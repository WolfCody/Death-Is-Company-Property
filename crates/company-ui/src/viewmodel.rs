// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent depth buffer for the original foreground WF516 and Dzek arms.
use crate::dzek_preview::DzekAtlas;
use wolf_engine::wf516::{self, MeshTriangle};

const NEAR: f32 = 0.12;
type Vec3 = [f32; 3];

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub reload: f32,
    pub bolt: f32,
    pub roll: f32,
}

#[derive(Default)]
pub struct Foreground {
    depth: Vec<f32>,
    posed: Vec<MeshTriangle>,
    latest: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    p: Vec3,
    uv: [f32; 2],
}

impl Foreground {
    pub fn render(
        &mut self,
        pixels: &mut [[u8; 4]],
        width: usize,
        height: usize,
        pose: Pose,
    ) -> bool {
        let Some(len) = width
            .checked_mul(height)
            .filter(|_| width > 0 && height > 0)
        else {
            return false;
        };
        let Some(pixels) = pixels.get_mut(..len) else {
            return false;
        };
        if ![pose.reload, pose.bolt, pose.roll]
            .into_iter()
            .all(f32::is_finite)
        {
            return false;
        }
        let Ok(mesh) = wf516::mesh() else {
            return false;
        };
        let key = (pose.reload.to_bits(), pose.bolt.to_bits());
        if self.latest != Some(key) {
            if self.posed.is_empty() {
                self.posed.extend_from_slice(mesh.triangles());
            }
            if mesh
                .pose_into(pose.reload, pose.bolt, &mut self.posed)
                .is_err()
            {
                return false;
            }
            self.latest = Some(key);
        }
        self.depth.resize(len, 0.0);
        self.depth.fill(0.0);
        let atlas = DzekAtlas::load().ok();
        // Hip offsets and scale are from the original bodycam placement.
        // The forward axis converges with the centre ray, not a screen sprite.
        let position = [0.32, -0.384, 1.04 - 0.055 * pose.bolt.clamp(0.0, 1.0)];
        let forward = unit([-position[0], -position[1], 30.0 - position[2]]);
        let up = unit(add([0., 1., 0.], scale(forward, -forward[1])));
        let side = cross(up, forward);
        let (sr, cr) = (pose.roll * 0.55).sin_cos();
        let transform = |v: Vec3| {
            let p = add(
                position,
                scale(
                    add(
                        add(scale(forward, v[0]), scale(up, v[1])),
                        scale(side, v[2]),
                    ),
                    0.78,
                ),
            );
            [p[0] * cr + p[1] * sr, p[1] * cr - p[0] * sr, p[2]]
        };
        let mut raster = Raster {
            pixels,
            depth: &mut self.depth,
            width,
            height,
            atlas,
        };
        let glass = |t: &MeshTriangle| t.uv.is_some_and(|uv| uv[0][0] >= 19.5);
        // Transparent optic passes last; opaque geometry already owns depth.
        for triangle in self
            .posed
            .iter()
            .filter(|t| !glass(t))
            .chain(self.posed.iter().filter(|t| glass(t)))
        {
            let points = triangle.points.map(transform);
            let n = unit(cross(sub(points[1], points[0]), sub(points[2], points[0])));
            // Two-sided diffuse light also keeps the authentic wolf palms
            // legible against shaded walls. Uses original material RGB.
            let light = (0.69 + 0.36 * dot(n, [-0.35, 0.70, -0.62]).abs()).clamp(0.0, 1.1);
            let uv = triangle.uv.unwrap_or([[0.0; 2]; 3]);
            let verts = std::array::from_fn(|i| Vertex {
                p: points[i],
                uv: uv[i],
            });
            raster.clipped(verts, triangle.base_color.map(|v| v * 3.2 * light));
        }
        // Localized visual flash at the original muzzle socket, never a
        // full-screen flash. Render after the foreground to avoid hiding it.
        let muzzle = transform(mesh.muzzle_socket);
        if pose.bolt > 0.30 && muzzle[2] > NEAR {
            let f = height as f32 * 0.84 / muzzle[2];
            let x = width as f32 * 0.5 + muzzle[0] * f;
            let y = height as f32 * 0.5 - muzzle[1] * f;
            flash(
                raster.pixels,
                width,
                height,
                [x, y],
                ((pose.bolt - 0.30) / 0.70).min(1.0),
            );
        }
        true
    }
}

fn flash(pixels: &mut [[u8; 4]], width: usize, height: usize, [x, y]: [f32; 2], power: f32) {
    let r = 3.0 + 9.0 * power;
    let x0 = (x - r).floor().clamp(0.0, width as f32) as usize;
    let y0 = (y - r).floor().clamp(0.0, height as f32) as usize;
    let x1 = (x + r).ceil().clamp(0.0, width as f32) as usize;
    let y1 = (y + r).ceil().clamp(0.0, height as f32) as usize;
    for yy in y0..y1 {
        for xx in x0..x1 {
            let dx = (x - xx as f32 - 0.5).abs();
            let dy = (y - yy as f32 - 0.5).abs();
            let glow = (1.0 - dx.hypot(dy) / r).max(0.0);
            let ray = (1.0 - (dx.max(dy) * 0.68 + dx.min(dy) * 3.0) / r).max(0.0);
            let alpha = (glow * 0.42 + ray * 0.50) * power;
            let hot = glow * glow;
            for (c, t) in pixels[yy * width + xx][..3].iter_mut().zip([
                255.0,
                125.0 + 110.0 * hot,
                50.0 + 175.0 * hot,
            ]) {
                *c = (f32::from(*c) + (t - f32::from(*c)) * alpha).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

struct Raster<'a> {
    pixels: &'a mut [[u8; 4]],
    depth: &'a mut [f32],
    width: usize,
    height: usize,
    atlas: Option<&'static DzekAtlas>,
}

impl Raster<'_> {
    fn clipped(&mut self, verts: [Vertex; 3], color: Vec3) {
        let mut poly = [Vertex::default(); 4];
        let mut count = 0;
        for (i, b) in verts.iter().copied().enumerate() {
            let a = verts[(i + 2) % 3];
            let old = a.p[2] >= NEAR;
            let new = b.p[2] >= NEAR;
            if old != new {
                let k = (NEAR - a.p[2]) / (b.p[2] - a.p[2]);
                poly[count] = Vertex {
                    p: [
                        a.p[0] + (b.p[0] - a.p[0]) * k,
                        a.p[1] + (b.p[1] - a.p[1]) * k,
                        NEAR,
                    ],
                    uv: std::array::from_fn(|axis| a.uv[axis] + (b.uv[axis] - a.uv[axis]) * k),
                };
                count += 1;
            }
            if new {
                poly[count] = b;
                count += 1;
            }
        }
        for i in 1..count.saturating_sub(1) {
            self.triangle([poly[0], poly[i], poly[i + 1]], color);
        }
    }

    fn triangle(&mut self, verts: [Vertex; 3], color: Vec3) {
        let f = self.height as f32 * 0.84;
        let v = verts.map(|v| {
            let inv = v.p[2].recip();
            [
                self.width as f32 * 0.5 + v.p[0] * f * inv,
                self.height as f32 * 0.5 - v.p[1] * f * inv,
                inv,
            ]
        });
        let area = edge(v[0], v[1], v[2]);
        if !area.is_finite() || area.abs() < 0.001 {
            return;
        }
        let min = |i, limit| {
            v.iter()
                .map(|p| p[i])
                .fold(f32::INFINITY, f32::min)
                .floor()
                .clamp(0.0, limit) as usize
        };
        let max = |i, limit| {
            v.iter()
                .map(|p| p[i])
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil()
                .clamp(0.0, limit) as usize
        };
        let (x0, x1) = (min(0, self.width as f32), max(0, self.width as f32));
        let (y0, y1) = (min(1, self.height as f32), max(1, self.height as f32));
        let weights = v.map(|p| p[2]);
        let uvz: [[f32; 2]; 3] = std::array::from_fn(|i| verts[i].uv.map(|a| a * weights[i]));
        let inv_area = area.recip();
        for y in y0..y1 {
            for x in x0..x1 {
                let p = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                let l = [
                    edge(v[1], v[2], p) * inv_area,
                    edge(v[2], v[0], p) * inv_area,
                    edge(v[0], v[1], p) * inv_area,
                ];
                if l.into_iter().any(|w| w < 0.0) {
                    continue;
                }
                let z = dot(weights, l);
                let i = y * self.width + x;
                if z <= self.depth[i] {
                    continue;
                }
                self.depth[i] = z;
                let u = (uvz[0][0] * l[0] + uvz[1][0] * l[1] + uvz[2][0] * l[2]) / z;
                let v = (uvz[0][1] * l[0] + uvz[1][1] * l[1] + uvz[2][1] * l[2]) / z;
                if u >= 19.5 {
                    let p = &mut self.pixels[i];
                    for (c, tint) in p[..3].iter_mut().zip([48_u16, 104, 110]) {
                        *c = ((u16::from(*c) * 218 + tint * 37) / 255) as u8;
                    }
                    continue;
                }
                let tex = if u < 0.0 {
                    self.atlas.map_or([45, 49, 57], |a| a.sample(-1.0 - u, v))
                } else {
                    // Original mesh UVs stay attached to moving metal; mild
                    // grain restores legibility without replacing the source palette.
                    let sample = ((u * 207.0).floor() as i32).wrapping_mul(9721)
                        ^ ((v * 173.0).floor() as i32).wrapping_mul(3149);
                    [228 + (sample & 27) as u8; 3]
                };
                let c = std::array::from_fn::<_, 3, _>(|k| {
                    (f32::from(tex[k]) * color[k]).clamp(0.0, 255.0) as u8
                });
                self.pixels[i] = [c[0], c[1], c[2], 255];
            }
        }
    }
}

fn edge(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: Vec3, s: f32) -> Vec3 {
    a.map(|v| v * s)
}
fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: Vec3) -> Vec3 {
    scale(a, dot(a, a).sqrt().max(0.00001).recip())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_foreground_renders_and_deforms_without_overwriting_sky() {
        let mut fg = Foreground::default();
        let w = 480;
        let h = 216;
        let bg = [77, 80, 81, 255];
        let mut rest = vec![bg; w * h];
        assert!(fg.render(&mut rest, w, h, Pose::default()));
        assert_eq!(rest[10 * w + 10], bg);
        assert!(rest.iter().filter(|&&p| p != bg).count() > 500);
        let mut reload = vec![bg; w * h];
        assert!(fg.render(
            &mut reload,
            w,
            h,
            Pose {
                reload: 0.32,
                ..Default::default()
            }
        ));
        assert_ne!(reload, rest);
        assert!(!fg.render(&mut [], w, h, Pose::default()));
    }
}
