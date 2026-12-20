// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent depth buffer for the original foreground WF516 and Dzek arms.
use crate::dzek_preview::DzekAtlas;
use std::collections::HashMap;
use wolf_engine::dzek_motion::{Offsets, Wf516Rig};
use wolf_engine::wf516::{self, MeshTriangle};

const NEAR: f32 = 0.05;
// Donor vertical FOV 72 degrees.
const FOCAL_PER_HEIGHT: f32 = 0.688_190_94;
type Vec3 = [f32; 3];

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub reload: f32,
    pub bolt: f32,
    pub roll: f32,
    pub motion: Offsets,
    pub sight: f32,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Default)]
pub struct Foreground {
    field: bool,
    pm: bool,
    breaker: bool,
    depth: Vec<f32>,
    depth_size: (usize, usize),
    dirty_depth: Option<Bounds>,
    // Shared model-space corners only when the moving part also agrees.
    corner_ids: Vec<[usize; 3]>,
    representatives: Vec<(usize, usize)>,
    transformed: Vec<Vec3>,
    posed: Vec<MeshTriangle>,
    latest: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    p: Vec3,
    uv: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    x: (usize, usize),
    y: (usize, usize),
}
impl Bounds {
    fn track(slot: &mut Option<Self>, new: Self) {
        *slot = Some(if let Some(old) = *slot {
            Self {
                x: (old.x.0.min(new.x.0), old.x.1.max(new.x.1)),
                y: (old.y.0.min(new.y.0), old.y.1.max(new.y.1)),
            }
        } else {
            new
        });
    }
}

impl Foreground {
    pub fn gun_test() -> Self {
        Self {
            field: true,
            ..Self::default()
        }
    }

    pub fn breaker() -> Self {
        Self {
            breaker: true,
            ..Self::gun_test()
        }
    }
    pub fn makarov() -> Self {
        Self {
            field: true,
            pm: true,
            ..Default::default()
        }
    }

    /// Draw over opaque CPU-world pixels or into a cleared premultiplied RGBA
    /// overlay. The latter can be sampled with ONE, ONE_MINUS_SRC_ALPHA.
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
        if ![
            pose.reload,
            pose.bolt,
            pose.roll,
            pose.sight,
            pose.yaw,
            pose.pitch,
        ]
        .into_iter()
        .all(f32::is_finite)
        {
            return false;
        }
        let Ok(mesh) = (if self.pm {
            wf516::pm::mesh()
        } else if self.breaker {
            wf516::breaker_mesh()
        } else if self.field {
            wf516::field_mesh()
        } else {
            wf516::mesh()
        }) else {
            return false;
        };
        let key = (pose.reload.to_bits(), pose.bolt.to_bits());
        if self.latest != Some(key) {
            if self.posed.is_empty() {
                self.posed.extend_from_slice(mesh.triangles());
                let mut corners = HashMap::new();
                self.corner_ids.reserve(self.posed.len());
                for (ti, tri) in self.posed.iter().enumerate() {
                    let ids = std::array::from_fn(|pi| {
                        *corners
                            .entry((tri.part as u8, tri.points[pi].map(f32::to_bits)))
                            .or_insert_with(|| {
                                let id = self.representatives.len();
                                self.representatives.push((ti, pi));
                                id
                            })
                    });
                    self.corner_ids.push(ids);
                }
                self.transformed
                    .resize(self.representatives.len(), [0.0; 3]);
            }
            let result = if self.pm {
                wf516::pm::pose_into(pose.reload, pose.bolt, &mut self.posed)
            } else {
                mesh.pose_into(pose.reload, pose.bolt, &mut self.posed)
                    .map(|_| ())
            };
            if result.is_err() {
                return false;
            }
            self.latest = Some(key);
        }
        if self.depth_size != (width, height) {
            self.depth.resize(len, 0.0);
            self.depth.fill(0.0);
            self.depth_size = (width, height);
            self.dirty_depth = None;
        } else if let Some(bounds) = self.dirty_depth.take() {
            for y in bounds.y.0..bounds.y.1 {
                self.depth[y * width + bounds.x.0..y * width + bounds.x.1].fill(0.0);
            }
        }
        let atlas = if self.field {
            None
        } else {
            DzekAtlas::load().ok()
        };
        let (sy, cy) = pose.yaw.sin_cos();
        let (sp, cp) = pose.pitch.sin_cos();
        let (sr, cr) = pose.roll.sin_cos();
        let right = -0.34 * cy - 0.46 * sy;
        let along = -0.34 * sy + 0.46 * cy;
        let up = 0.82 * cp - along * sp;
        let light_dir = unit([
            right * cr - up * sr,
            up * cr + right * sr,
            along * cp + 0.82 * sp,
        ]);
        let rig = Wf516Rig::with_sight(pose.motion, pose.roll, pose.sight);
        let transform = |point| rig.point(point);
        for (out, &(ti, pi)) in self.transformed.iter_mut().zip(&self.representatives) {
            *out = transform(self.posed[ti].points[pi]);
        }
        let mut raster = Raster {
            pixels,
            depth: &mut self.depth,
            dirty_depth: &mut self.dirty_depth,
            width,
            height,
            atlas,
        };
        let glass = |t: &MeshTriangle| t.uv.is_some_and(|uv| uv[0][0] >= 19.5);
        // Transparent optic passes last; opaque geometry already owns depth.
        for triangle in self
            .posed
            .iter()
            .enumerate()
            .filter(|(_, t)| !glass(t))
            .chain(self.posed.iter().enumerate().filter(|(_, t)| glass(t)))
        {
            let (index, triangle) = triangle;
            let points = self.corner_ids[index].map(|id| self.transformed[id]);
            // Camera-space basis is left-handed, so reverse winding.
            let n = unit(cross(sub(points[2], points[0]), sub(points[1], points[0])));
            let light = 0.62 + 0.35 * dot(n, light_dir).max(0.);
            let uv = triangle.uv.unwrap_or([[0.0; 2]; 3]);
            let verts = std::array::from_fn(|i| Vertex {
                p: points[i],
                uv: uv[i],
            });
            raster.clipped(
                verts,
                Material {
                    rgb: triangle.base_color,
                    normal: n,
                    light,
                },
            );
        }
        // Localized visual flash at the original muzzle socket, never a
        // full-screen flash. Render after the foreground to avoid hiding it.
        let muzzle = transform(mesh.muzzle_socket);
        if pose.bolt > 0.30 && muzzle[2] > NEAR {
            let f = height as f32 * FOCAL_PER_HEIGHT / muzzle[2];
            let x = width as f32 * 0.5 + muzzle[0] * f;
            let y = height as f32 * 0.5 - muzzle[1] * f;
            flash(
                raster.pixels,
                width,
                height,
                [x, y],
                ((pose.bolt - 0.30) / 0.70).min(1.0) * (1. - 0.8 * pose.sight),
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
            let dst = &mut pixels[yy * width + xx];
            for (c, t) in dst[..3]
                .iter_mut()
                .zip([255.0, 125.0 + 110.0 * hot, 50.0 + 175.0 * hot])
            {
                *c = (f32::from(*c) + (t - f32::from(*c)) * alpha).clamp(0.0, 255.0) as u8;
            }
            dst[3] = (f32::from(dst[3]) + (255.0 - f32::from(dst[3])) * alpha) as u8;
        }
    }
}

struct Raster<'a> {
    pixels: &'a mut [[u8; 4]],
    depth: &'a mut [f32],
    dirty_depth: &'a mut Option<Bounds>,
    width: usize,
    height: usize,
    atlas: Option<&'static DzekAtlas>,
}

impl Raster<'_> {
    fn clipped(&mut self, verts: [Vertex; 3], material: Material) {
        // Most held-weapon faces do not touch the clipping plane.
        let visible = verts.map(|v| v.p[2] >= NEAR);
        if visible == [true; 3] {
            self.triangle(verts, material);
            return;
        }
        if visible == [false; 3] {
            return;
        }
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
            self.triangle([poly[0], poly[i], poly[i + 1]], material);
        }
    }

    fn triangle(&mut self, verts: [Vertex; 3], material: Material) {
        let f = self.height as f32 * FOCAL_PER_HEIGHT;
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
        if x0 == x1 || y0 == y1 {
            return;
        }
        Bounds::track(
            self.dirty_depth,
            Bounds {
                x: (x0, x1),
                y: (y0, y1),
            },
        );
        let weights = v.map(|p| p[2]);
        let uvz: [[f32; 2]; 3] = std::array::from_fn(|i| verts[i].uv.map(|a| a * weights[i]));
        let inv_area = area.recip();
        let sides = [(v[1], v[2]), (v[2], v[0]), (v[0], v[1])];
        let slope = sides.map(|(a, b)| [b[1] - a[1], b[0] - a[0]]);
        let start = sides.map(|(a, _)| [a[0], a[1]]);
        for y in y0..y1 {
            // Retain the coverage arithmetic/order, but factor the constant
            // term out of each scanline. No iterative subpixel drift.
            let py = y as f32 + 0.5;
            let row: [f32; 3] = std::array::from_fn(|i| (py - start[i][1]) * slope[i][1]);
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let l =
                    std::array::from_fn(|i| ((px - start[i][0]) * slope[i][0] - row[i]) * inv_area);
                if l.into_iter().any(|w| w < 0.0) {
                    continue;
                }
                let z = dot(weights, l);
                let i = y * self.width + x;
                if z <= self.depth[i] {
                    continue;
                }
                let u = (uvz[0][0] * l[0] + uvz[1][0] * l[1] + uvz[2][0] * l[2]) / z;
                let v = (uvz[0][1] * l[0] + uvz[1][1] * l[1] + uvz[2][1] * l[2]) / z;
                let ray = [
                    (px - self.width as f32 * 0.5) / f,
                    (self.height as f32 * 0.5 - py) / f,
                    1.,
                ];
                let rgb = if u >= 19.5 {
                    // The projected aperture itself clips the luminous reticle.
                    // Clear glass writes neither colour nor depth.
                    let Some(mark) = reticle(ray, f.recip()) else {
                        continue;
                    };
                    mark
                } else {
                    material.shade(u, v, ray, self.atlas)
                };
                self.depth[i] = z;
                self.pixels[i] = [rgb[0], rgb[1], rgb[2], 255];
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Material {
    rgb: Vec3,
    normal: Vec3,
    light: f32,
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let k = ((x - lo) / (hi - lo)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

fn reticle(ray: Vec3, pixel: f32) -> Option<[u8; 3]> {
    let r = (ray[0] * ray[0] + ray[1] * ray[1]).sqrt();
    let aa = (pixel * (ray[0].abs() + ray[1].abs()) / r.max(pixel * 0.5)).max(0.0005);
    if r > 0.005f32.max(aa * 0.96) && (r - 0.020).abs() > 0.0017f32.max(aa * 0.54) {
        return None;
    }
    let core = 1. - smooth(0.001, 0.004 + aa, r);
    Some([255, ((0.035 + 0.32 * core) * 255.).round() as u8, 6])
}

// Same rest-space material coordinates and hash as the source GLES pass.
fn grain(x: f32, y: f32) -> f32 {
    let fract = |n: f32| n - n.floor();
    let a = fract(x.floor() * 0.1031);
    let b = fract(y.floor() * 0.1031);
    let d = a * (b + 33.33) + b * (a + 33.33) + a * (a + 33.33);
    fract(((a + d) + (b + d)) * (a + d))
}
impl Material {
    fn shade(self, u: f32, v: f32, ray: Vec3, atlas: Option<&DzekAtlas>) -> [u8; 3] {
        let mut rgb = self.rgb;
        if (7.0..14.).contains(&u) {
            let x = u * 382.;
            let y = v * 382.;
            let texture = grain(x, y);
            if rgb[0] > 2. * rgb[1] {
                return rgb.map(|c| (c * (3.25 + 0.45 * texture) * 255.).round() as u8);
            }
            let cut = grain(x * 0.085, y + x * 0.25);
            let scuff = smooth(0.93, 1., cut) * smooth(0.35, 1., texture);
            let edge = 1. - dot(self.normal, unit(ray)).abs();
            let wear = [0.095, 0.089, 0.084];
            rgb = std::array::from_fn(|i| {
                rgb[i] * (0.78 + 0.32 * texture) + wear[i] * scuff + 0.022 * edge * edge
            });
        } else if u < 0. {
            let tex = atlas.map_or([36, 36, 41], |a| a.sample(-1. - u, v));
            rgb = std::array::from_fn(|i| rgb[i] * f32::from(tex[i]) / 255.);
        }
        rgb.map(|c| ((c * self.light * 3.2 + 0.025) * 255.).round() as u8)
    }
}

fn edge(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])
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
    fn sight_only_emits_on_the_lens_and_clear_pixels_show_the_world() {
        let mut fg = Foreground::gun_test();
        for (w, h) in [(480, 216), (1280, 576)] {
            let mut frame = vec![[0; 4]; w * h];
            let center = h / 2 * w + w / 2;
            assert!(fg.render(&mut frame, w, h, Pose::default()));
            assert_eq!(frame[center], [0; 4]);
            frame.fill([0; 4]);
            let pose = Pose {
                sight: 1.,
                roll: 0.13,
                motion: Offsets {
                    kick: 0.19,
                    yaw: 0.1,
                    pitch: -0.06,
                    ..Default::default()
                },
                ..Default::default()
            };
            assert!(fg.render(&mut frame, w, h, pose));
            assert_eq!(frame[center][0], 255);
            assert!(frame[center][1] < 100);
            let ring = (h as f32 * FOCAL_PER_HEIGHT * 0.020) as usize;
            assert_eq!(frame[center + ring][0], 255);
            assert_eq!(frame[center + ring + 3], [0; 4]);
        }
    }
    #[test]
    fn overlay_flash_keeps_premultiplied_alpha() {
        let background = [0; 4];
        let mut overlay = vec![background; 32 * 24];
        flash(&mut overlay, 32, 24, [16.0, 12.0], 1.0);
        assert_eq!(overlay[0], background);
        assert!(overlay[12 * 32 + 16][3] > 100);
        assert!(overlay
            .iter()
            .all(|&[r, g, b, a]| r <= a && g <= a && b <= a));
    }

    #[test]
    fn reused_depth_resets_after_camera_motion_or_resize() {
        let mut reused = Foreground::default();
        for (w, h, sight) in [(480, 216, 0.0), (480, 216, 1.0), (432, 240, 0.5)] {
            let mut got = vec![[0; 4]; w * h];
            let mut expected = got.clone();
            let pose = Pose {
                sight,
                ..Pose::default()
            };
            assert!(reused.render(&mut got, w, h, pose));
            assert!(Foreground::default().render(&mut expected, w, h, pose));
            assert_eq!(got, expected);
        }
    }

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
