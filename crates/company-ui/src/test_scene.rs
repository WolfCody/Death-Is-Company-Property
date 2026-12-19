// SPDX-License-Identifier: GPL-3.0-or-later
//! CPU perspective renderer for the isolated GuNTest arena.
//! The collision tile callback determines the same wall volumes drawn here.
type V3 = [f32; 3];
type Color = [u8; 4];

const NEAR: f32 = 0.06;
const CEILING: f32 = 3.45;
const VOID: Color = [11, 15, 19, 255];
const TARGET: Color = [202, 144, 63, 255];

/// X/Y are arena coordinates; Z is altitude. Angles are in radians.
/// Yaw zero faces +X, positive yaw turns toward +Y; positive pitch looks up.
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

pub struct SceneRenderer {
    map_width: i32,
    map_height: i32,
    depth: Vec<f32>,
}

impl Default for SceneRenderer {
    fn default() -> Self {
        Self::new(27, 26)
    }
}

impl SceneRenderer {
    pub fn new(map_width: i32, map_height: i32) -> Self {
        Self {
            map_width: map_width.clamp(0, 128),
            map_height: map_height.clamp(0, 128),
            depth: Vec::new(),
        }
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
        wall: impl Fn(i32, i32) -> bool,
        targets: &[(f32, f32, bool)],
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

        for y in 0..self.map_height {
            for x in 0..self.map_width {
                if wall(x, y) {
                    continue;
                }
                let (u, v) = (x as f32, y as f32);
                let corners = [[u, v], [u + 1., v], [u + 1., v + 1.], [u, v + 1.]];
                let shade = ((x ^ y) & 1) as u8 * 6;
                view.quad(
                    corners.map(|[x, y]| [x, y, 0.]),
                    fixture_light([49 + shade, 53 + shade, 54 + shade, 255], x, y),
                );
                view.quad(
                    corners.map(|[x, y]| [x, y, CEILING]),
                    fixture_light([31 + shade, 36 + shade, 42 + shade, 255], x, y),
                );
                for (side, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                    if x + dx < 0
                        || x + dx >= self.map_width
                        || y + dy < 0
                        || y + dy >= self.map_height
                        || wall(x + dx, y + dy)
                    {
                        let a = corners[side];
                        let b = corners[(side + 1) % 4];
                        view.bulkhead(a, b, fixture_light(color_for_wall(x, y, side), x, y));
                    }
                }

                // Recessed red and ice-blue ceiling bars in the three GuNTest lanes.
                if matches!(x, 4 | 13 | 22) && y % 4 == 0 {
                    let lamp = if y % 8 == 0 {
                        [201, 65, 44, 255]
                    } else {
                        [173, 214, 224, 255]
                    };
                    view.quad(
                        [
                            [u - 0.17, v + 0.34, 3.33],
                            [u + 1.17, v + 0.34, 3.33],
                            [u + 1.17, v + 0.48, 3.33],
                            [u - 0.17, v + 0.48, 3.33],
                        ],
                        lamp,
                    );
                }
                if x == 13 && y % 3 == 0 {
                    view.quad(
                        [
                            [u + 0.46, v + 0.12, 0.004],
                            [u + 0.54, v + 0.12, 0.004],
                            [u + 0.54, v + 0.64, 0.004],
                            [u + 0.46, v + 0.64, 0.004],
                        ],
                        [150, 104, 47, 255],
                    );
                }
            }
        }
        for &(x, y, alive) in targets {
            if !alive
                || !x.is_finite()
                || !y.is_finite()
                || !(0.0..self.map_width as f32).contains(&x)
                || !(0.0..self.map_height as f32).contains(&y)
                || wall(x.floor() as i32, y.floor() as i32)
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

// Static bounce from the visible utility fixtures. Original Company colors
// and geometry; no texture or lighting data from the Dungeon renderer.
fn fixture_light(mut base: Color, x: i32, y: i32) -> Color {
    let lane = [4i32, 13, 22]
        .into_iter()
        .map(|c| (x - c).abs())
        .min()
        .unwrap_or(8);
    let line = (y + 2).div_euclid(4) * 4;
    let falloff = (9 - (lane * lane + (y - line) * (y - line))).max(0) as u8;
    let tint = if line % 8 == 0 { [3, 1, 0] } else { [0, 2, 3] };
    for i in 0..3 {
        base[i] = base[i].saturating_add(falloff * tint[i]);
    }
    base
}

fn color_for_wall(x: i32, y: i32, side: usize) -> Color {
    let light = ((x * 17 + y * 13).rem_euclid(4) * 3) as u8;
    let (r, g, b) = if side & 1 == 0 {
        (92, 98, 98)
    } else {
        (76, 83, 86)
    };
    [r + light, g + light, b + light, 255]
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
        let r = [-sy, cy, 0.];
        let u = [-sp * cy, -sp * sy, cp];
        Self {
            pixels,
            depth,
            width,
            height,
            focal: height as f32 * 0.84,
            origin: [camera.x, camera.y, camera.z],
            right: std::array::from_fn(|i| r[i] * cr + u[i] * sr),
            up: std::array::from_fn(|i| u[i] * cr - r[i] * sr),
            forward: [cp * cy, cp * sy, sp],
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

    fn bulkhead(&mut self, [x, y]: [f32; 2], [u, v]: [f32; 2], paint: Color) {
        // Non-overlapping strips prevent coplanar seams/z-fighting.
        for (z, cap, color) in [
            (0., 0.21, [32, 39, 45, 255]),
            (0.21, 0.29, [157, 106, 51, 255]),
            (0.29, 0.41, [51, 58, 61, 255]),
            (0.41, 2.44, paint),
            (2.44, 2.49, [50, 60, 63, 255]),
            (2.49, 2.86, paint),
            (2.86, 2.88, [45, 53, 58, 255]),
            (2.88, 2.96, [41, 48, 53, 255]),
            (2.96, CEILING, paint),
        ] {
            self.quad([[x, y, z], [u, v, z], [u, v, cap], [x, y, cap]], color);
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
        let mut prev = view[3];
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
        let fog = ((view.iter().map(|p| p[2]).sum::<f32>() * 0.25 - 2.) / 22.).clamp(0., 0.82);
        let color =
            std::array::from_fn(|i| (color[i] as f32 * (1. - fog) + VOID[i] as f32 * fog) as u8);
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
            x: 1.5,
            y: 3.5,
            z: 1.35,
            yaw: 0.,
            pitch: 0.,
            roll: 0.,
        }
    }

    #[test]
    fn tracer_respects_world_depth_and_is_visible_in_front_of_cover() {
        let mut renderer = SceneRenderer::new(9, 7);
        let mut frame = vec![VOID; 160 * 96];
        let wall = |x: i32, _| x == 4;
        let view = camera();
        renderer.render(&mut frame, 160, 96, view, wall, &[]);
        let original = frame.clone();
        let mut trace = Trace {
            from: [5.1, 3.25, 1.3],
            to: [7.0, 3.7, 1.4],
            age: 0.06,
            impact: false,
            struck_target: false,
        };
        renderer.traces(&mut frame, 160, 96, view, &[trace]);
        assert_eq!(frame, original);
        trace.from = [2.4, 3.25, 1.3];
        trace.to = [3.9, 3.7, 1.4];
        renderer.traces(&mut frame, 160, 96, view, &[trace]);
        assert_ne!(frame, original);
    }

    #[test]
    fn depth_hides_dummy_behind_solid_geometry() {
        let mut render = SceneRenderer::new(9, 7);
        let mut pixels = vec![VOID; 160 * 96];
        let wall = |x: i32, _| x == 4;
        render.render(&mut pixels, 160, 96, camera(), wall, &[]);
        let without = pixels.clone();
        render.render(&mut pixels, 160, 96, camera(), wall, &[(6.5, 3.5, true)]);
        assert_eq!(pixels, without);
        render.render(&mut pixels, 160, 96, camera(), wall, &[(2.9, 3.5, true)]);
        assert_ne!(pixels, without);
    }

    #[test]
    fn perspective_and_camera_roll_change_the_frame() {
        let mut render = SceneRenderer::new(9, 7);
        let mut pixels = vec![VOID; 160 * 96];
        let wall = |x: i32, _| x == 4;
        render.render(&mut pixels, 160, 96, camera(), wall, &[]);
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
            Camera { y: 4.1, ..camera() },
        ] {
            render.render(&mut pixels, 160, 96, camera, wall, &[]);
            assert_ne!(pixels, base);
        }
    }

    #[test]
    fn clips_through_near_plane_and_uses_bounded_pixel_prefix() {
        let mut render = SceneRenderer::new(5, 5);
        let mut short = [[255; 4]; 3];
        render.render(&mut short, usize::MAX, 2, camera(), |_, _| false, &[]);
        assert_eq!(short, [[255; 4]; 3]);
        let mut pixels = vec![[255; 4]; 128 * 96 + 1];
        let corner = Camera {
            x: 1.99,
            y: 3.5,
            z: 1.35,
            yaw: 0.7,
            pitch: 0.,
            roll: 0.,
        };
        render.render(&mut pixels, 128, 96, corner, |x, _| x == 2, &[]);
        assert_eq!(pixels[128 * 96], [255; 4]);
        assert!(pixels[..128 * 96].iter().any(|p| *p != VOID));
        assert!(pixels[..128 * 96].iter().all(|p| p[3] == 255));
    }
}
