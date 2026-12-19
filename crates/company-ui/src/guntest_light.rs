// SPDX-License-Identifier: GPL-3.0-or-later
//! CPU GuNTest path from Dungeon 7402c2765 FpsGpuRenderer's range and post shaders.
use std::sync::OnceLock;
use wolf_engine::bodycam::BodycamOptics;

type V3 = [f32; 3];
type Color = [u8; 4];
const AXES: [V3; 6] = [
    [1., 0., 0.],
    [-1., 0., 0.],
    [0., 1., 0.],
    [0., -1., 0.],
    [0., 0., 1.],
    [0., 0., -1.],
];
const EMISSIVE: u8 = 12;

#[derive(Clone, Copy, Debug, Default)]
pub struct ArenaLighting {
    pub flashlight: bool,
    /// Normalized transient flash envelope; the shader squares it.
    pub muzzle_flash: f32,
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

// GLSL moonHash / moonNoise, sampling in world rather than screen space.
fn hash(x: f32, y: f32) -> f32 {
    let a = fract(x * 0.1031);
    let b = fract(y * 0.1031);
    let h = a * (b + 33.33) + b * (a + 33.33) + a * (a + 33.33);
    fract((a + b + 2. * h) * (a + h))
}

fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor();
    let j = y.floor();
    let f = smooth(0., 1., x - i);
    let g = smooth(0., 1., y - j);
    let a = hash(i, j) * (1. - f) + hash(i + 1., j) * f;
    let b = hash(i, j + 1.) * (1. - f) + hash(i + 1., j + 1.) * f;
    a * (1. - g) + b * g
}

pub(super) fn normal([a, b, c]: [V3; 3]) -> V3 {
    let u: V3 = std::array::from_fn(|i| b[i] - a[i]);
    let v: V3 = std::array::from_fn(|i| c[i] - a[i]);
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

// Keep only the axis ordinal in the transient alpha channel of the raster.
// Donor world normals are axis-aligned; actor bevels select their nearest axis.
pub(super) fn material(n: V3, alpha: f32) -> u8 {
    if (alpha - 0.641).abs() < 0.002 {
        return EMISSIVE;
    }
    let axis = if n[0].abs() > n[1].abs() && n[0].abs() > n[2].abs() {
        0
    } else if n[1].abs() > n[2].abs() {
        1
    } else {
        2
    };
    (axis * 2 + usize::from(n[axis] < 0.) + if alpha < 0.638 { 0 } else { 6 }) as u8
}

pub(super) fn shade(
    [r, g, b, tag]: Color,
    p: V3,
    eye: V3,
    ray: V3,
    forward: V3,
    depth: f32,
    options: ArenaLighting,
) -> Color {
    if tag == EMISSIVE {
        return [
            (r as f32 * 1.3).round() as u8,
            (g as f32 * 1.3).round() as u8,
            (b as f32 * 1.3).round() as u8,
            255,
        ];
    }
    let n = AXES[(tag % 6) as usize];
    let [x, y, z] = p;
    let [rx, ry, rz] = ray;
    let mut albedo = [r, g, b].map(|c| c as f32 * (1. / 255.));
    let mod_pos = |p: f32, period: f32| period * fract(p / period);
    let wx = mod_pos(x, 9.) - 4.5;
    let wy = mod_pos(y, 8.) - 4.;
    let wz = z - 3.17;
    let cy = mod_pos(y + 4., 8.) - 4.;
    let white = [wx, wy, wz];
    let red = [wx, cy, wz];
    let white2 = dot(white, white);
    let red2 = dot(red, red);
    let overhead =
        (0.5 + 0.5 * (-dot(n, white) / white2.max(1e-8).sqrt()).max(0.)) / (1. + white2 * 0.21);
    let alarm = (0.42 + 0.58 * (-dot(n, red) / red2.max(1e-8).sqrt()).max(0.)) / (1. + red2 * 0.42);
    let mut illumination = [
        0.157 + 1.08 * overhead + 1.86 * alarm,
        0.169 + 1.23 * overhead + 0.025 * alarm,
        0.174 + 1.36 * overhead + 0.022 * alarm,
    ];
    if tag < 6 {
        let (a, b) = if n[2].abs() > 0.8 { (x, y) } else { (x + y, z) };
        // Retain world-locked grit and soften its highest frequencies in the distance.
        let grain = hash((a * 121.).floor(), (b * 121.).floor());
        let grit = grain + (0.5 - grain) * smooth(7., 17., depth) * 0.64;
        let strain = noise(a * 3., b * 3.) * 0.32 + noise(a * 19., b * 19.) * 0.22;
        let jx = (fract(a * 0.8 + 0.5) - 0.5).abs();
        let jy = (fract(b * 1.25 + 0.5) - 0.5).abs();
        let seam = 0.53 + 0.47 * smooth(0.002, 0.012, jx.min(jy));
        albedo = albedo.map(|v| v * (0.43 + strain + 0.43 * grit) * seam);
        if n[2] > 0.85 {
            let inv_len = dot(ray, ray).sqrt().recip();
            let scale = 3.2 / (-rz * inv_len).max(0.18);
            let ax = x + rx * inv_len * scale;
            let ay = y + ry * inv_len * scale;
            let dx = mod_pos(ax, 9.) - 4.5;
            let dy1 = mod_pos(ay, 8.) - 4.;
            let dy2 = mod_pos(ay + 4., 8.) - 4.;
            let gloss1 = 1. / (1. + dx * dx * 1.8 + dy1 * dy1 * 4.);
            let gloss2 = 1. / (1. + dx * dx * 1.8 + dy2 * dy2 * 4.);
            let glint = (0.055 + grit * 0.28) * gloss1;
            let hot = (0.055 + grit * 0.28) * gloss2;
            for (v, gain) in albedo.iter_mut().zip([2., 0.05, 0.03]) {
                *v += glint + gain * hot;
            }
        }
    } else {
        let sun = [-0.34, 0.46, 0.82];
        let hard_light = 0.38 + 0.70 * dot(n, sun).max(0.);
        let edge = (1. - dot(n, ray).abs() / dot(ray, ray).sqrt()).max(0.);
        let light = 0.46 * hard_light + 0.31 * edge * edge * edge;
        illumination = illumination.map(|c| c + light);
    }
    let flash = options.muzzle_flash.clamp(0., 1.);
    let mut lit: V3 = std::array::from_fn(|i| albedo[i] * illumination[i]);
    if options.flashlight || flash > 0. {
        // Camera-relative lights are the Company approximation of the donor's
        // animated focus point and weapon mesh muzzle uniform.
        let delta: V3 = std::array::from_fn(|i| eye[i] + forward[i] * 0.57 - p[i]);
        let d2 = dot(delta, delta);
        let d = d2.max(1e-8).sqrt();
        let diffuse = (dot(n, delta) / d).max(0.);
        if flash > 0. {
            let gain = flash * flash * 3.2 * (1. - smooth(2.09, 3.8, d)) * diffuse
                / (1. + 0.55 * d + 0.18 * d2);
            for (v, c) in lit.iter_mut().zip([1., 0.34, 0.12]) {
                *v += c * gain;
            }
        }
        if options.flashlight && d < 16. {
            let cos = (-dot(delta, forward) / d).clamp(-1., 1.);
            let spot = 0.35 * smooth(0.72, 0.88, cos) + 0.65 * smooth(0.88, 0.97, cos);
            let range = 1. - smooth(12., 16., d);
            let gain = spot * range * (0.20 + 0.80 * diffuse) * 1.7 / (1. + 0.09 * d + 0.05 * d2);
            for ((v, a), c) in lit.iter_mut().zip(albedo).zip([1., 0.78, 0.58]) {
                *v += (0.07 + a * 1.25).min(1.) * c * gain;
            }
        }
    }
    let fog = (-0.075 * depth).exp();
    let [r, g, b] = std::array::from_fn(|i| {
        ((lit[i] * fog + [0.008, 0.010, 0.014][i] * (1. - fog)) * 255.).round() as u8
    });
    [r, g, b, 255]
}

/// Stable quantized touch-screen bodycam. The 3D scene and the weapon are
/// sampled together with the current donor bodycam coefficients; HUD is separate.
pub(super) fn bodycam(
    pixels: &mut [Color],
    scratch: &mut Vec<Color>,
    width: usize,
    height: usize,
    time: f32,
    optics: BodycamOptics,
) {
    let Some(len) = width
        .checked_mul(height)
        .filter(|&n| n != 0 && n <= pixels.len())
    else {
        return;
    };
    scratch.clear();
    scratch.extend_from_slice(&pixels[..len]);
    static TONE: OnceLock<[f32; 1024]> = OnceLock::new();
    let tone = TONE.get_or_init(|| {
        let divisor = 1. - (-1.8_f32).exp();
        std::array::from_fn(|i| (1. - (-1.8 * i as f32 / 1023.).exp()) / divisor)
    });
    let w = width as f32;
    let h = height as f32;
    let aspect = w / h;
    let max_radius2 = (aspect * aspect + 1.) * 0.25;
    let frame = (time.max(0.) * 60.) as u32;
    let rand = |x: u32, y: u32| {
        let mut a = x.wrapping_mul(0xa6f7_0b27)
            ^ y.wrapping_mul(0x9e37_79b9)
            ^ frame.wrapping_mul(0xed5a_d4bb);
        a ^= a >> 16;
        a = a.wrapping_mul(0x7feb_352d);
        (a >> 24) as f32 * (1. / 255.) - 0.5
    };
    let lookup = |x: f32, y: f32| {
        let x = (x * h + w * 0.5).floor().clamp(0., w - 1.) as usize;
        let y = (y * h + h * 0.5).floor().clamp(0., h - 1.) as usize;
        scratch[y * width + x]
    };
    let heartbeat = optics.critical * (0.55 + 0.45 * (time * std::f32::consts::TAU).sin());
    for (y, row) in pixels[..len].chunks_exact_mut(width).enumerate() {
        let cy = (y as f32 + 0.5) / h - 0.5;
        let scan = if y % 2 == 0 {
            1.
        } else {
            1. - optics.scanlines
        };
        for (x, pixel) in row.iter_mut().enumerate() {
            let cx = (x as f32 + 0.5 - w * 0.5) / h;
            let r2 = cx * cx + cy * cy;
            let warp = 1. + optics.lens * (r2 / max_radius2 - 1.);
            let fringe = optics.chroma * r2.sqrt();
            let red = lookup(cx * (warp + fringe), cy * (warp + fringe))[0];
            let green = lookup(cx * warp, cy * warp)[1];
            let blue = lookup(cx * (warp - fringe), cy * (warp - fringe))[2];
            let vignette = 1. - optics.vignette * smooth(0.20, 1.50, r2);
            let grain = rand(x as u32, y as u32) * optics.grain
                + rand((x / 4) as u32, (y / 4) as u32) * 0.018;
            let intensity = heartbeat * smooth(0.12, 1.45, r2) * 0.32;
            let tint = [1.08, 0.58, 0.55];
            let c: [f32; 3] = std::array::from_fn(|i| {
                let v = [red, green, blue][i] as f32 * (1. / 255.);
                let v = v * (1. + intensity * (tint[i] - 1.));
                let level = (v * vignette * scan + grain).clamp(0., 1.);
                tone[(level * 1023.).round() as usize]
            });
            let luma = dot(c, [0.299, 0.587, 0.114]);
            let [r, g, b] = c.map(|v| ((luma * 0.15 + v * 0.85) * 255.).round() as u8);
            *pixel = [r, g, b, 255];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_materials_emission_red_bank_and_flashlight() {
        let eye = [13.5, 2.5, 1.65];
        let dir = [0., 1., 0.];
        let delta = |at: V3| std::array::from_fn(|i| at[i] - eye[i]);
        let apply =
            |color, at, options| shade(color, at, eye, delta(at), dir, at[1] - eye[1], options);
        let coal = [100, 98, 96, material([0., 0., 1.], 0.635)];
        let point = [13.42, 8.31, 0.];
        let red = apply(coal, point, ArenaLighting::default());
        let wall = [100, 98, 96, material([0., -1., 0.], 0.635)];
        let cold = apply(wall, [13.42, 4.41, 2.1], ArenaLighting::default());
        assert!(red[0] > red[2] + 10, "{red:?}");
        assert!(cold[2] > cold[0], "{cold:?}");
        let dark = apply(coal, point, ArenaLighting::default());
        let beam = apply(
            coal,
            point,
            ArenaLighting {
                flashlight: true,
                muzzle_flash: 0.,
            },
        );
        assert!(beam[0] > dark[0] + 4, "{beam:?} vs {dark:?}");
        let lamp = [198, 232, 255, material([0., 0., -1.], 0.641)];
        assert_eq!(
            apply(lamp, [13.50, 22.31, 3.], ArenaLighting::default()),
            [255; 4]
        );
    }

    #[test]
    fn bodycam_is_repeatable_opaque_and_only_processes_render_layer() {
        let original = [[70, 91, 130, 255]; 29 * 11 + 1];
        let mut a = original;
        let mut b = original;
        let mut scratch = Vec::new();
        bodycam(&mut a, &mut scratch, 29, 11, 1.0, BodycamOptics::default());
        bodycam(&mut b, &mut scratch, 29, 11, 1.0, BodycamOptics::default());
        assert_eq!(a, b);
        assert_ne!(a, original);
        assert_eq!(a[29 * 11], original[29 * 11]);
        assert!(a.iter().all(|p| p[3] == 255));
        bodycam(
            &mut b,
            &mut scratch,
            29,
            usize::MAX,
            0.0,
            BodycamOptics::default(),
        );
        assert_eq!(a, b);
    }
}
