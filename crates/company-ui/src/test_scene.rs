// SPDX-License-Identifier: GPL-3.0-or-later
//! CPU perspective renderer for the isolated GuNTest arena.
//! Renders the original Dungeon map geometry through Company's own rasterizer.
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

#[derive(Clone, Copy, Debug)]
pub struct Trace {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub age: f32,
    pub impact: bool,
    pub struck_target: bool,
}

fn lerp(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[derive(Default)]
pub struct SceneRenderer {
    depth: Vec<f32>,
    post_scratch: Vec<Color>,
}

impl SceneRenderer {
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
        self.render_with(pixels, width, height, camera, lighting, |view| {
            for (id, pose) in fighters.into_iter().take(4).enumerate() {
                guntest_rig::emit(id, pose, true, |p, mut color| {
                    let tagged = color == [251, 72, 40, 255] || color == [255, 191, 102, 255];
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
    pub fn bodycam(&mut self, pixels: &mut [Color], width: usize, height: usize, time: f32) {
        self.bodycam_motion(pixels, width, height, time, [0.; 2]);
    }
    pub fn bodycam_motion(
        &mut self,
        pixels: &mut [Color],
        width: usize,
        height: usize,
        time: f32,
        motion: [f32; 2],
    ) {
        guntest_light::bodycam(pixels, &mut self.post_scratch, width, height, time, motion);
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

        for face in guntest_map::faces() {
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
            if !trace
                .from
                .into_iter()
                .chain(trace.to)
                .chain([trace.age])
                .all(f32::is_finite)
                || !(0.0..0.18).contains(&trace.age)
            {
                continue;
            }
            let t = (trace.age / 0.062).clamp(0.0, 1.0);
            let from = lerp(trace.from, trace.to, (t - 0.48).max(0.0));
            let to = lerp(trace.from, trace.to, t.max(0.12));
            let a = ((1.0 - trace.age / 0.15).clamp(0.0, 1.0)) * 0.9;
            raster.streak(from, to, a);
            if trace.impact && trace.age >= 0.037 {
                let falloff = (1.0 - (trace.age - 0.037) / 0.143).clamp(0.0, 1.0);
                let stop = lerp(trace.from, trace.to, 0.985);
                let center = raster.view(stop);
                if center[2] > NEAR {
                    let projected = raster.project(center);
                    let c = if trace.struck_target {
                        [125, 211, 205]
                    } else {
                        [255, 163, 68]
                    };
                    raster.glow(projected, 3.5 * falloff + 1.0, c, falloff * 0.70);
                    for i in 0..5 {
                        let ang = 1.7 * i as f32;
                        let radius = 2.0 + (1.0 - falloff) * (6.0 + i as f32);
                        raster.glow(
                            [
                                projected[0] + ang.cos() * radius,
                                projected[1] + ang.sin() * radius,
                                projected[2],
                            ],
                            1.25,
                            c,
                            falloff * 0.56,
                        );
                    }
                }
            }
        }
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

    fn streak(&mut self, from: V3, to: V3, alpha: f32) {
        let mut a = self.view(from);
        let mut b = self.view(to);
        if a[2] < NEAR && b[2] < NEAR {
            return;
        }
        if a[2] < NEAR {
            a = lerp(a, b, (NEAR - a[2]) / (b[2] - a[2]));
        }
        if b[2] < NEAR {
            b = lerp(b, a, (NEAR - b[2]) / (a[2] - b[2]));
        }
        let a = self.project(a);
        let b = self.project(b);
        let steps = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs())).clamp(1.0, 280.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let p = lerp(a, b, t);
            self.glow(p, 2.2, [240, 126, 41], alpha * 0.36);
            self.glow(p, 1.0, [255, 225, 148], alpha * 0.76);
        }
    }

    fn glow(&mut self, [x, y, z]: V3, radius: f32, rgb: [u8; 3], alpha: f32) {
        if alpha <= 0.0 || !x.is_finite() || !y.is_finite() {
            return;
        }
        let x0 = (x - radius).floor().clamp(0.0, self.width as f32) as usize;
        let y0 = (y - radius).floor().clamp(0.0, self.height as f32) as usize;
        let x1 = (x + radius).ceil().clamp(0.0, self.width as f32) as usize;
        let y1 = (y + radius).ceil().clamp(0.0, self.height as f32) as usize;
        for yy in y0..y1 {
            for xx in x0..x1 {
                let i = yy * self.width + xx;
                if z + 0.00045 < self.depth[i] {
                    continue;
                }
                let d = (x - xx as f32 - 0.5).hypot(y - yy as f32 - 0.5);
                let a = (1.0 - d / radius).max(0.0) * alpha;
                for (v, c) in self.pixels[i][..3].iter_mut().zip(rgb) {
                    *v = (f32::from(*v) + (f32::from(c) - f32::from(*v)) * a) as u8;
                }
            }
        }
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
            std::array::from_fn(|i| (color[i] as f32 * (1. - fog) + VOID[i] as f32 * fog) as u8)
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
                        self.depth[idx] = d;
                        self.pixels[idx] = color;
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
        let mut frame = vec![VOID; 160 * 96];
        let view = camera();
        renderer.render(&mut frame, 160, 96, view, &[]);
        let original = frame.clone();
        let mut trace = Trace {
            from: [11.1, 4.25, 1.3],
            to: [13.0, 4.7, 1.4],
            age: 0.06,
            impact: false,
            struck_target: false,
        };
        renderer.traces(&mut frame, 160, 96, view, &[trace]);
        assert_eq!(frame, original);
        trace.from = [8.4, 4.25, 1.3];
        trace.to = [9.9, 4.7, 1.4];
        renderer.traces(&mut frame, 160, 96, view, &[trace]);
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
            plates: [20., 32.],
            down: 0.,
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
