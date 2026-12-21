// SPDX-License-Identifier: GPL-3.0-or-later
//! CPU perspective renderer for the isolated GuNTest arena.
//! Renders the original Dungeon map geometry through Company's own rasterizer.
use wolf_engine::bodycam::BodycamOptics;
use wolf_engine::guntest_map;
#[path = "guntest_rig.rs"]
mod guntest_rig;
pub use guntest_rig::EnemyPose;
/// Consumes the same world-space fighter mesh as the software fallback.
pub fn fighter_triangles(slot: usize, pose: EnemyPose, emit: impl FnMut([[f32; 3]; 3], [u8; 4])) {
    guntest_rig::emit(slot, pose, true, emit);
}

#[path = "guntest_light.rs"]
mod guntest_light;
pub use guntest_light::ArenaLighting;
type V3 = [f32; 3];
type Color = [u8; 4];

const NEAR: f32 = 0.05;
const VOID: Color = [11, 15, 19, 255];
const TARGET: Color = [202, 144, 63, 255];

/// X/Y are arena coordinates; Z is altitude. Angles are in radians.
/// As in Dungeon, yaw zero faces +Y and +X is to the right; positive pitch looks up.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

#[path = "guntest_trace.rs"]
mod guntest_trace;
pub use guntest_trace::Trace;

#[derive(Default)]
pub struct SceneRenderer {
    depth: Vec<f32>,
    station: Option<(wolf_engine::noon::Site, u8)>,
    post_scratch: Vec<Color>,
    hull: [Option<crate::ship::Hull>; 5],
    exterior: Option<crate::ship::Scene>,
}

impl SceneRenderer {
    /// Same geometry and perspective as the GLES path on devices without EGL.
    pub fn ship_fallback(
        &mut self,
        pixels: &mut [Color],
        camera: Camera,
        scene: crate::ship::Scene,
        links: u8,
    ) {
        use crate::hud::{HEIGHT, WIDTH};
        let Some(out) = pixels.get_mut(..WIDTH * HEIGHT) else {
            return;
        };
        out.fill(VOID);
        self.depth.resize(out.len(), 0.);
        self.depth.fill(0.);
        let mut view = Raster::new(out, &mut self.depth, WIDTH, HEIGHT, camera);
        if matches!(scene, crate::ship::Scene::Exterior(..)) && self.exterior != Some(scene) {
            self.exterior = Some(scene);
            self.hull[scene.index()] = None;
        }
        let mesh = self.hull[scene.index()].get_or_insert_with(|| scene.hull());
        for face in &mesh.faces {
            let [a, b, c, _] = face.corners;
            let mut color = face.color;
            match face.material {
                50..=53 if links & (64 << (face.material & 1)) != 0 => continue,
                40..=42 => {
                    color = match (links >> ((face.material - 40) * 2)) & 3 {
                        0 => [241, 178, 62],
                        1 => [79, 254, 184],
                        _ => [255, 63, 38],
                    }
                }
                30..=35 if links & (1 << (face.material - 30)) != 0 => continue,
                20..=23 if links & (1 << (face.material - 20)) != 0 => color = [44, 36, 39],
                10..=15 if links & (1 << (face.material - 10)) == 0 => color = [41, 57, 57],
                0 | 5 | 8 | 9 => {
                    let gain = if a[2] == b[2] && b[2] == c[2] {
                        1.16
                    } else if a[0] == b[0] && b[0] == c[0] {
                        0.67
                    } else {
                        0.9
                    };
                    color = color.map(|v| (v as f32 * gain) as u8);
                }
                _ => (),
            }
            let tag = if face.material == 4 { 4 } else { 255 };
            view.polygon(face.corners, [color[0], color[1], color[2], tag]);
        }
        // Resolve the sky only where the window survived the depth test.
        for (i, pixel) in view.pixels.iter_mut().enumerate() {
            if pixel[3] != 4 {
                continue;
            }
            let u = ((i % WIDTH) as f32 - WIDTH as f32 * 0.5) / view.focal;
            let v = (HEIGHT as f32 * 0.5 - (i / WIDTH) as f32) / view.focal;
            let ray = |j: usize| view.forward[j] + u * view.right[j] + v * view.up[j];
            let forward = ray(1).max(0.001);
            let (x, y) = if matches!(
                scene,
                crate::ship::Scene::Belt | crate::ship::Scene::Exterior(..)
            ) {
                (
                    (ray(0) / forward + 0.54) / 0.37,
                    (ray(2) / forward - 0.46) / 0.37,
                )
            } else {
                (
                    (ray(0) / forward + 0.137) / 0.169,
                    (ray(2) / forward - 0.072) / 0.169,
                )
            };
            let r = x * x + y * y;
            let row = 0.974 * y - 0.226 * x;
            let ring = r + 31.49 * row * row;
            *pixel = if (1.53..4.82).contains(&ring) && (r > 1. || row < 0.) {
                [182, 134, 91, 255]
            } else if r < 1. {
                let lit = (0.49 - x * 0.68 + y * 0.28).clamp(0.12, 1.);
                let band = (row * 40.).sin() * 26.;
                [
                    ((168. + band) * lit) as u8,
                    (152. * lit) as u8,
                    ((164. - band) * lit) as u8,
                    255,
                ]
            } else {
                [8, 14, 26, 255]
            };
        }
    }
    pub fn set_station(&mut self, missing: Option<(wolf_engine::noon::Site, u8)>) {
        self.station = missing;
    }

    /// Overwrites the image with a depth-tested perspective view. Active
    /// dummies are simple world-space volumes; they cannot occupy HUD space
    /// when obstructed by an arena wall. Scratch depth storage is reused.
    pub fn render(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        targets: &[(f32, f32, bool)],
    ) {
        self.render_with(
            pixels,
            width,
            height,
            camera,
            ArenaLighting::default(),
            |view| {
                Self::draw_debug_targets(view, targets);
            },
        );
    }

    /// Draw source-faithful animated GuNTest fighters with the same arena depth.
    pub fn render_fighters(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        fighters: impl IntoIterator<Item = EnemyPose>,
    ) {
        self.render_fighters_lit(
            pixels,
            width,
            height,
            camera,
            ArenaLighting::default(),
            fighters,
        );
    }

    /// Draw the scene with player-carried lights as well as stationary fixtures.
    pub fn render_fighters_lit(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        lighting: ArenaLighting,
        fighters: impl IntoIterator<Item = EnemyPose>,
    ) {
        let station = self.station;
        self.render_with(pixels, width, height, camera, lighting, |view| {
            for (id, pose) in fighters
                .into_iter()
                .take(wolf_engine::guntest_weapon::MAX_GUARDS)
                .enumerate()
            {
                if station.is_some_and(|(site, _)| site.hides_guard([camera.x, camera.y], pose.pos))
                {
                    continue;
                }
                guntest_rig::emit(id, pose, true, |p, mut color| {
                    let tagged = color == [251, 72, 40, 255]
                        || color == [255, 191, 102, 255]
                        || color == [145, 195, 255, 255];
                    color[3] = guntest_light::material(
                        guntest_light::normal(p),
                        if tagged { 0.641 } else { 0.646 },
                    );
                    view.polygon(p, color);
                });
            }
        });
    }

    /// Post-process the complete 3D layer before composing the HUD.
    pub fn bodycam(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        time: f32,
        optics: BodycamOptics,
    ) {
        guntest_light::bodycam(pixels, &mut self.post_scratch, width, height, time, optics);
    }

    fn render_with(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        lighting: ArenaLighting,
        draw: impl FnOnce(&mut Raster<'_>),
    ) {
        let Some(len) = width.checked_mul(height) else {
            return;
        };
        let Some(pixels) = pixels.get_mut(..len) else {
            return;
        };
        pixels.fill(VOID);
        if width == 0
            || height == 0
            || ![
                camera.x,
                camera.y,
                camera.z,
                camera.yaw,
                camera.pitch,
                camera.roll,
            ]
            .into_iter()
            .all(f32::is_finite)
        {
            return;
        }
        self.depth.resize(len, 0.);
        self.depth.fill(0.);
        let mut view = Raster::new(pixels, &mut self.depth, width, height, camera);

        let faces = self
            .station
            .map_or_else(guntest_map::faces, |(site, _)| site.faces());
        let loot = self
            .station
            .into_iter()
            .flat_map(|(site, missing)| site.loot_faces(missing));
        for face in faces.iter().chain(loot) {
            let [r, g, b, material] = face.color;
            let [a, b0, c, d] = face.corners;
            let n = guntest_light::normal([a, b0, c]);
            // The donor packs stencil triangles as quads with one duplicated
            // corner. After correcting winding, the *first* tri can be empty.
            let normal = if dot(n, n) < 1e-12 {
                guntest_light::normal([a, c, d])
            } else {
                n
            };
            let tag = guntest_light::material(normal, material);
            let [r, g, b] = [r, g, b].map(|v| (v * 255.).round() as u8);
            view.quad(face.corners, [r, g, b, tag]);
        }
        draw(&mut view);
        view.shade_materials(lighting);
    }

    fn draw_debug_targets(view: &mut Raster<'_>, targets: &[(f32, f32, bool)]) {
        for &(x, y, alive) in targets {
            if !alive
                || !x.is_finite()
                || !y.is_finite()
                || !(0.0..guntest_map::WIDTH as f32).contains(&x)
                || !(0.0..guntest_map::HEIGHT as f32).contains(&y)
                || guntest_map::collision_grid()[y as usize * guntest_map::WIDTH + x as usize]
            {
                continue;
            }
            view.cuboid(
                [x - 0.20, y - 0.20, 0.02],
                [x + 0.20, y + 0.20, 0.15],
                [73, 77, 82, 255],
            );
            view.cuboid(
                [x - 0.13, y - 0.13, 0.14],
                [x + 0.13, y + 0.13, 1.17],
                [70, 78, 78, 255],
            );
            view.cuboid(
                [x - 0.27, y - 0.27, 0.77],
                [x + 0.27, y + 0.27, 1.45],
                TARGET,
            );
            view.cuboid(
                [x - 0.17, y - 0.17, 1.42],
                [x + 0.17, y + 0.17, 1.76],
                [236, 173, 80, 255],
            );
        }
    }
    pub fn smoke(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        puffs: impl IntoIterator<Item = company_game::drill::Smoke>,
    ) {
        if width.checked_mul(height) != Some(self.depth.len()) || pixels.len() < self.depth.len() {
            return;
        }
        let mut raster = Raster::new(pixels, &mut self.depth, width, height, camera);
        raster.blend = true;
        for puff in puffs {
            smoke_triangles(puff, camera, |p, c| raster.polygon(p, c));
        }
    }
    /// Add visible, depth-tested feedback to the frame that was just rendered.
    pub fn traces(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        camera: Camera,
        shots: &[Trace],
    ) {
        let Some(size) = width
            .checked_mul(height)
            .filter(|&v| v > 0 && v == self.depth.len())
        else {
            return;
        };
        let Some(pixels) = pixels.get_mut(..size) else {
            return;
        };
        let mut raster = Raster::new(pixels, &mut self.depth, width, height, camera);
        for trace in shots {
            trace.visual_triangles(|points, color| raster.polygon(points, color));
        }
    }
}

/// Low-cost billboard puff with feathered concentric layers. Alpha is
/// independent of the material tags used by opaque geometry.
pub fn smoke_triangles(
    puff: company_game::drill::Smoke,
    camera: Camera,
    mut emit: impl FnMut([V3; 3], Color),
) {
    let age = (puff.age / 0.72).clamp(0., 1.);
    let (sy, cy) = camera.yaw.sin_cos();
    let (sp, cp) = camera.pitch.sin_cos();
    let right = [cy, -sy, 0.];
    let up = [-sp * sy, -sp * cy, cp];
    let mut center = puff.center;
    center[2] += age * if puff.dust { 0.15 } else { 0.27 };
    let size = if puff.dust {
        0.09 + 0.25 * age
    } else {
        0.085 + 0.34 * age
    };
    let alpha = (50. * (1. - age).powi(2)).round() as u8;
    if alpha < 2 {
        return;
    }
    let point = |i: usize, r: f32| {
        let a = i as f32 * std::f32::consts::TAU / 10. + age * 0.7;
        std::array::from_fn(|k| center[k] + size * r * (right[k] * a.cos() + up[k] * a.sin()))
    };
    let rgb = if puff.dust {
        [154, 133, 110]
    } else {
        [138, 151, 153]
    };
    let inner = [rgb[0], rgb[1], rgb[2], alpha];
    let outer = [rgb[0], rgb[1], rgb[2], alpha / 3];
    for i in 0..10 {
        let a = point(i, 0.52);
        let b = point(i + 1, 0.52);
        let c = point(i, 1.);
        let d = point(i + 1, 1.);
        emit([center, a, b], inner);
        emit([a, c, d], outer);
        emit([a, d, b], outer);
    }
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

struct Raster<'a> {
    pixels: &'a mut [Color],
    depth: &'a mut [f32],
    width: usize,
    height: usize,
    focal: f32,
    origin: V3,
    right: V3,
    up: V3,
    forward: V3,
    blend: bool,
}

impl<'a> Raster<'a> {
    fn new(
        pixels: &'a mut [Color],
        depth: &'a mut [f32],
        width: usize,
        height: usize,
        camera: Camera,
    ) -> Self {
        let (sy, cy) = camera.yaw.sin_cos();
        let (sp, cp) = camera.pitch.sin_cos();
        let (sr, cr) = camera.roll.sin_cos();
        let r = [cy, -sy, 0.];
        let u = [-sp * sy, -sp * cy, cp];
        Self {
            pixels,
            depth,
            width,
            height,
            focal: height as f32 * 0.688_190_94,
            origin: [camera.x, camera.y, camera.z],
            right: std::array::from_fn(|i| r[i] * cr - u[i] * sr),
            up: std::array::from_fn(|i| u[i] * cr + r[i] * sr),
            forward: [cp * sy, cp * cy, sp],
            blend: false,
        }
    }

    fn shade_materials(&mut self, lighting: ArenaLighting) {
        let width = self.width;
        let start_x = 0.5 - width as f32 * 0.5;
        let start_y = self.height as f32 * 0.5 - 0.5;
        let invf = self.focal.recip();
        let x_step = self.right.map(|c| c * invf);
        for (y, row) in self.pixels.chunks_exact_mut(width).enumerate() {
            let vy = (start_y - y as f32) * invf;
            let mut ray: V3 = std::array::from_fn(|i| {
                self.forward[i] + self.right[i] * start_x * invf + self.up[i] * vy
            });
            for (pixel, invz) in row.iter_mut().zip(&self.depth[y * width..(y + 1) * width]) {
                if pixel[3] < 255 {
                    let z = invz.recip();
                    let at = std::array::from_fn(|i| self.origin[i] + ray[i] * z);
                    *pixel = guntest_light::shade(
                        *pixel,
                        at,
                        self.origin,
                        ray,
                        self.forward,
                        z,
                        lighting,
                    );
                }
                ray = std::array::from_fn(|i| ray[i] + x_step[i]);
            }
        }
    }

    fn view(&self, p: V3) -> V3 {
        let d = std::array::from_fn(|i| p[i] - self.origin[i]);
        [dot(d, self.right), dot(d, self.up), dot(d, self.forward)]
    }

    fn project(&self, [x, y, z]: V3) -> V3 {
        let inv = z.recip();
        [
            self.width as f32 * 0.5 + self.focal * x * inv,
            self.height as f32 * 0.5 - self.focal * y * inv,
            inv,
        ]
    }

    fn cuboid(&mut self, [x, y, z]: V3, [u, v, h]: V3, color: Color) {
        let corners = [[x, y], [u, y], [u, v], [x, v]];
        for i in 0..4 {
            let [x, y] = corners[i];
            let [u, v] = corners[(i + 1) % 4];
            let mut side = color;
            if i & 1 == 1 {
                for pixel in &mut side[..3] {
                    *pixel = (*pixel as u16 * 4 / 5) as u8;
                }
            }
            self.quad([[x, y, z], [u, v, z], [u, v, h], [x, y, h]], side);
        }
        self.quad(corners.map(|[x, y]| [x, y, z]), color);
        self.quad(corners.map(|[x, y]| [x, y, h]), color);
    }

    fn quad(&mut self, points: [V3; 4], color: Color) {
        self.polygon(points, color);
    }

    fn polygon<const N: usize>(&mut self, points: [V3; N], color: Color) {
        let view = points.map(|p| self.view(p));
        // Trivial rejection in view-space avoids raster setup for cells that
        // are fully offscreen, without dropping partially visible polygons.
        let hw = self.width as f32 * 0.5 / self.focal;
        let hh = self.height as f32 * 0.5 / self.focal;
        if view.iter().all(|p| p[2] < NEAR)
            || view.iter().all(|p| p[0] < -hw * p[2])
            || view.iter().all(|p| p[0] > hw * p[2])
            || view.iter().all(|p| p[1] < -hh * p[2])
            || view.iter().all(|p| p[1] > hh * p[2])
        {
            return;
        }

        // Clip a convex quad against the camera near plane *before* divide.
        let mut clipped = [[0.; 3]; 5];
        let mut len = 0;
        let mut prev = view[N - 1];
        for p in view {
            let previous_inside = prev[2] >= NEAR;
            let inside = p[2] >= NEAR;
            if previous_inside != inside {
                let t = (NEAR - prev[2]) / (p[2] - prev[2]);
                clipped[len] = [
                    prev[0] + (p[0] - prev[0]) * t,
                    prev[1] + (p[1] - prev[1]) * t,
                    NEAR,
                ];
                len += 1;
            }
            if inside {
                clipped[len] = p;
                len += 1;
            }
            prev = p;
        }
        if len < 3 {
            return;
        }
        let color = if color[3] == 255 {
            let fog =
                ((view.iter().map(|p| p[2]).sum::<f32>() / N as f32 - 2.) / 22.).clamp(0., 0.82);
            let mut opaque = color;
            for i in 0..3 {
                opaque[i] = (color[i] as f32 * (1. - fog) + VOID[i] as f32 * fog) as u8;
            }
            opaque
        } else {
            color
        };
        let vertices = clipped.map(|p| self.project(p));
        for i in 1..len - 1 {
            self.triangle([vertices[0], vertices[i], vertices[i + 1]], color);
        }
    }

    fn triangle(&mut self, [a, mut b, mut c]: [V3; 3], color: Color) {
        let edge =
            |a: V3, b: V3, x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
        let mut area = edge(a, b, c[0], c[1]);
        if !area.is_finite() || area.abs() < 0.001 {
            return;
        }
        if area < 0. {
            std::mem::swap(&mut b, &mut c);
            area = -area;
        }
        let clip_x = |p: f32| p.clamp(0., self.width as f32) as usize;
        let clip_y = |p: f32| p.clamp(0., self.height as f32) as usize;
        let x0 = clip_x(a[0].min(b[0]).min(c[0]).floor());
        let x1 = clip_x(a[0].max(b[0]).max(c[0]).ceil());
        let y0 = clip_y(a[1].min(b[1]).min(c[1]).floor());
        let y1 = clip_y(a[1].max(b[1]).max(c[1]).ceil());
        let dx = [b[1] - c[1], c[1] - a[1], a[1] - b[1]];
        let x_sample = x0 as f32 + 0.5;
        let scale = area.recip();
        for y in y0..y1 {
            let y_sample = y as f32 + 0.5;
            let mut e0 = edge(b, c, x_sample, y_sample);
            let mut e1 = edge(c, a, x_sample, y_sample);
            let mut e2 = edge(a, b, x_sample, y_sample);
            let row = y * self.width;
            for x in x0..x1 {
                if e0 >= -0.0001 && e1 >= -0.0001 && e2 >= -0.0001 {
                    // Interpolate inverse Z, which is affine in screen space.
                    let d = (e0 * a[2] + e1 * b[2] + e2 * c[2]) * scale;
                    let idx = row + x;
                    if d > self.depth[idx] {
                        if self.blend {
                            let a = u16::from(color[3]);
                            for (out, &v) in self.pixels[idx][..3].iter_mut().zip(&color[..3]) {
                                *out =
                                    ((u16::from(*out) * (255 - a) + u16::from(v) * a) / 255) as u8;
                            }
                        } else {
                            self.depth[idx] = d;
                            self.pixels[idx] = color;
                        }
                    }
                }
                e0 += dx[0];
                e1 += dx[1];
                e2 += dx[2];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        Camera {
            x: 7.5,
            y: 4.5,
            z: 1.35,
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.,
            roll: 0.,
        }
    }

    #[test]
    fn original_map_is_not_mirrored_from_spawn() {
        let cam = Camera {
            x: 13.5,
            y: 2.5,
            z: 1.65,
            yaw: 0.,
            pitch: 0.,
            roll: 0.,
        };
        let r = Raster::new(&mut [], &mut [], 480, 216, cam);
        // The painted wall at X≈16 belongs to the right side of the entry lane.
        let stencil = r.project(r.view([15.95, 4.7, 1.65]));
        assert!(stencil[0] > 240.);
    }

    #[test]
    fn tracer_respects_world_depth_and_is_visible_in_front_of_cover() {
        let mut renderer = SceneRenderer::default();
        let mut frame = vec![VOID; 480 * 216];
        let view = camera();
        renderer.render(&mut frame, 480, 216, view, &[]);
        let original = frame.clone();
        let mut trace = Trace {
            from: [11.1, 4.25, 1.3],
            to: [13.0, 4.7, 1.4],
            age: 0.016,
            impact: false,
            struck_target: false,
        };
        renderer.traces(&mut frame, 480, 216, view, &[trace]);
        assert_eq!(frame, original);
        trace.from = [8.4, 4.25, 1.3];
        trace.to = [9.9, 4.7, 1.4];
        renderer.traces(&mut frame, 480, 216, view, &[trace]);
        assert_ne!(frame, original);
    }

    #[test]
    fn world_depth_hides_animated_fighter_behind_cover() {
        let mut render = SceneRenderer::default();
        let mut pixels = vec![VOID; 160 * 96];
        let cam = camera();
        render.render_fighters(&mut pixels, 160, 96, cam, []);
        let no_fighters = pixels.clone();
        let mut pose = EnemyPose {
            pos: [12.5, 4.5],
            face: [-1., 0.],
            lean: 0.12,
            stride: 1.2,
            flash: 0.,
            reload: 0.,
            plates: [20., 32., 32.],
            down: 0.,
            expedition: false,
            looted: false,
        };
        render.render_fighters(&mut pixels, 160, 96, cam, [pose]);
        assert_eq!(pixels, no_fighters);
        pose.pos[0] = 8.9;
        render.render_fighters(&mut pixels, 160, 96, cam, [pose]);
        assert_ne!(pixels, no_fighters);
        let upright = pixels.clone();
        pose.down = 1.;
        render.render_fighters(&mut pixels, 160, 96, cam, [pose]);
        assert_ne!(pixels, upright);
        assert_ne!(pixels, no_fighters);
    }

    #[test]
    fn depth_hides_dummy_behind_solid_geometry() {
        let mut render = SceneRenderer::default();
        let mut pixels = vec![VOID; 160 * 96];
        render.render(&mut pixels, 160, 96, camera(), &[]);
        let without = pixels.clone();
        render.render(&mut pixels, 160, 96, camera(), &[(12.5, 4.5, true)]);
        assert_eq!(pixels, without);
        render.render(&mut pixels, 160, 96, camera(), &[(8.9, 4.5, true)]);
        assert_ne!(pixels, without);
    }

    #[test]
    fn perspective_and_camera_roll_change_the_frame() {
        let mut render = SceneRenderer::default();
        let mut pixels = vec![VOID; 160 * 96];
        render.render(&mut pixels, 160, 96, camera(), &[]);
        let base = pixels.clone();
        assert!(base.iter().any(|p| *p != VOID));
        for camera in [
            Camera {
                roll: 0.18,
                ..camera()
            },
            Camera {
                pitch: 0.19,
                ..camera()
            },
            Camera {
                x: 8.1,
                y: 5.0,
                ..camera()
            },
        ] {
            render.render(&mut pixels, 160, 96, camera, &[]);
            assert!(
                pixels != base,
                "pose should alter the projected geometry: {camera:?}"
            );
        }
    }

    #[test]
    fn clips_through_near_plane_and_uses_bounded_pixel_prefix() {
        let mut render = SceneRenderer::default();
        let mut short = [[255; 4]; 3];
        render.render(&mut short, usize::MAX, 2, camera(), &[]);
        assert_eq!(short, [[255; 4]; 3]);
        let mut pixels = vec![[255; 4]; 128 * 96 + 1];
        let corner = Camera {
            x: 9.99,
            y: 4.5,
            z: 1.35,
            yaw: std::f32::consts::FRAC_PI_2 - 0.7,
            pitch: 0.,
            roll: 0.,
        };
        render.render(&mut pixels, 128, 96, corner, &[]);
        assert_eq!(pixels[128 * 96], [255; 4]);
        assert!(pixels[..128 * 96].iter().any(|p| *p != VOID));
        assert!(pixels[..128 * 96].iter().all(|p| p[3] == 255));
    }
}
