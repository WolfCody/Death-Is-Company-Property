// SPDX-License-Identifier: GPL-3.0-or-later
//! GuNTest character geometry from Dungeon 7402c2765, FpsGpuRenderer.GunRig.
//! The original 3D procedural mesh, pose, and materials, not a sprite or proxy.

#[path = "guntest_ak102.rs"]
mod guntest_ak102;

type V3 = [f32; 3];
type Color = [u8; 4];
const BLACK: u32 = 0x191C21;
const WEB: u32 = 0x393D41;
const IRON: u32 = 0x54595A;
const LENS: u32 = 0xFB4828;
const FLASH: u32 = 0xFFBF66;
const FATIGUES: [u32; 4] = [0x595A50, 0x535E65, 0x635D54, 0x4C5056];
const BEVEL: [[f32; 2]; 8] = [
    [-0.6, -1.],
    [0.6, -1.],
    [1., -0.6],
    [1., 0.6],
    [0.6, 1.],
    [-0.6, 1.],
    [-1., 0.6],
    [-1., -0.6],
];
const BOX: [[f32; 2]; 4] = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]];

/// Render-only state from the four GuNTest enemy slots, in source order.
#[derive(Clone, Copy, Debug)]
pub struct EnemyPose {
    pub pos: [f32; 2],
    pub face: [f32; 2],
    pub lean: f32,
    pub stride: f32,
    pub flash: f32,
    pub reload: f32,
    pub plates: [f32; 3],
    pub down: f32,
    pub expedition: bool,
    pub looted: bool,
}

pub(super) fn emit(
    id: usize,
    pose: EnemyPose,
    imported_ak: bool,
    mut vertex: impl FnMut([V3; 3], Color),
) {
    if id >= wolf_engine::guntest_weapon::MAX_GUARDS
        || (!pose.expedition && id >= FATIGUES.len())
        || !pose
            .pos
            .into_iter()
            .chain(pose.face)
            .chain(pose.plates)
            .chain([pose.lean, pose.stride, pose.flash, pose.reload, pose.down])
            .all(f32::is_finite)
    {
        return;
    }
    let reserve = id >= FATIGUES.len();
    let id = wolf_engine::guntest_weapon::guard_role(id);
    let [x, y] = pose.pos;
    let [fx, fy] = pose.face;
    let angle = pose.down * std::f32::consts::FRAC_PI_2;
    let (fall, upright) = angle.sin_cos();
    let stride = pose.stride.sin() * 0.145;
    let reload = (pose.reload * std::f32::consts::PI / 2.45).sin();
    let firing = pose.flash > 0.;
    let fallen = pose.down > 0.;
    let ak = if imported_ak && (!pose.expedition || id == 0) {
        guntest_ak102::mesh()
    } else {
        None
    };
    let point = |u: f32, l: f32, h: f32| {
        let v = l + pose.lean * ((h - 0.63) / 0.56).clamp(0., 1.);
        let d = u * upright - (h - 0.53) * fall;
        [
            x + fx * d - fy * v,
            y + fy * d + fx * v,
            (h * upright + (0.19 + u * 0.69) * fall).max(0.013),
        ]
    };
    let mut part = |color: u32, [f, l, z]: V3, [a, b, c]: V3, [rake, skew]: [f32; 2]| {
        let ring: &[[f32; 2]] = if a > 0.051 && b > 0.051 && c > 0.014 {
            &BEVEL
        } else {
            &BOX
        };
        let count = ring.len();
        let mut pts = [[0.; 3]; 16];
        for (i, pos) in pts[..2 * count].iter_mut().enumerate() {
            let [sf, sl] = ring[i % count];
            let up = if i < count { -1. } else { 1. };
            let u = f + sf * a + up * rake;
            let h = z + up * c;
            *pos = point(u, l + sl * b + up * skew, h);
        }
        let [_, r, g, b] = color.to_be_bytes();
        let rgba = [r, g, b, 255];
        for i in 0..count {
            let j = (i + 1) % count;
            vertex([pts[i], pts[j], pts[j + count]], rgba);
            vertex([pts[i], pts[j + count], pts[i + count]], rgba);
            if i > 0 && j > 0 {
                vertex([pts[0], pts[j], pts[i]], rgba);
                vertex([pts[count], pts[i + count], pts[j + count]], rgba);
            }
        }
    };
    let cloth = if pose.expedition {
        [0x6A715E, 0xB07C40, 0x36434B, 0x64404E][id]
    } else {
        FATIGUES[id]
    };
    let [muzzle, lateral, firing_height] =
        wolf_engine::guntest_weapon::guard_socket(id, pose.expedition);
    let gun = if firing {
        firing_height
    } else {
        1.173 - 0.18 * reload
    };
    for i in [-1., 1.] {
        let step = (stride + 0.04) * i;
        let knee = 0.065 + step * 0.69;
        let lift = (i * pose.stride.cos()).max(0.) * 0.023;
        part(
            BLACK,
            [step + 0.028, i * 0.131, 0.074 + lift],
            [0.135, 0.075, 0.069],
            [0., 0.],
        );
        part(
            cloth,
            [(step + knee) * 0.5, i * 0.129, 0.249 + lift],
            [0.07, 0.071, 0.154],
            [(knee - step) * 0.5, 0.],
        );
        part(
            WEB,
            [knee + 0.061, i * 0.129, 0.383 + lift],
            [0.038, 0.071, 0.068],
            [0., 0.],
        );
        part(
            cloth,
            [knee * 0.5, i * 0.116, 0.535 + lift * 0.5],
            [0.095, 0.086, 0.162],
            [-knee * 0.5, -i * 0.015],
        );
        part(WEB, [0., i * 0.205, 0.62], [0.079, 0.043, 0.095], [0., 0.]);
        part(
            cloth,
            [0.081, i * 0.24, 0.989],
            [0.08, 0.076, 0.167],
            [-0.083, -i * 0.015],
        );
        part(
            IRON,
            [0.008, i * 0.244, 1.115],
            [0.102, 0.086, 0.078],
            [0., 0.],
        );
        part(
            if id.is_multiple_of(2) {
                0xC43B24
            } else {
                0xDCA750
            },
            [0.012, i * 0.331, 1.111],
            [0.059, 0.005, 0.024],
            [0., 0.],
        );
        let grip = if i < 0. {
            0.257
        } else {
            0.478 - 0.162 * reload
        };
        let hand = if i < 0. { -0.078 } else { -0.025 };
        let hand_z = gun - if i < 0. { 0.096 } else { 0.05 };
        part(
            cloth,
            [
                (grip + 0.154) * 0.5,
                (i * 0.25 + hand) * 0.5,
                (hand_z + 0.85) * 0.5,
            ],
            [0.069, 0.067, (hand_z - 0.79) * 0.5],
            [(grip - 0.154) * 0.5, (hand - i * 0.25) * 0.5],
        );
        part(BLACK, [grip, hand, hand_z], [0.057, 0.054, 0.052], [0., 0.]);
    }
    part(cloth, [0., 0., 0.732], [0.126, 0.192, 0.109], [0., 0.]);
    part(BLACK, [0., 0., 0.784], [0.14, 0.21, 0.036], [0., 0.]);
    part(
        cloth,
        [0.016, 0., 1.011],
        [0.124, 0.196, 0.217],
        [0.021, 0.],
    );
    part(
        if pose.plates[2] > 0. { WEB } else { BLACK },
        [-0.137, 0., 1.01],
        [0.067, 0.161, 0.202],
        [0., 0.],
    );
    part(
        IRON,
        [-0.172, -0.134, 1.242],
        [0.008, 0.008, 0.128],
        [0., 0.],
    );
    part(
        if pose.plates[1] > 0. { WEB } else { BLACK },
        [0.146, 0., 1.02],
        [0.038, 0.167, 0.174],
        [0., 0.],
    );
    for i in [-1., 0., 1.] {
        part(
            cloth,
            [0.19, 0.096 * i, 0.934],
            [0.037, 0.042, 0.078],
            [0., 0.],
        );
        part(
            BLACK,
            [0.202, 0.096 * i, 0.972],
            [0.03, 0.044, 0.009],
            [0., 0.],
        );
    }
    part(BLACK, [0.072, 0., 1.316], [0.103, 0.111, 0.115], [0., 0.]);
    part(WEB, [0.169, 0., 1.305], [0.041, 0.069, 0.055], [-0.016, 0.]);
    part(
        0x10151B,
        [0.177, 0., 1.386],
        [0.034, 0.124, 0.045],
        [0., 0.],
    );
    for side in [-1., 1.] {
        part(
            if fallen { WEB } else { LENS },
            [0.212, side * 0.054, 1.395],
            [0.004, 0.043, 0.006],
            [0., 0.],
        );
        part(
            IRON,
            [0.174, side * 0.068, 1.292],
            [0.034, 0.022, 0.025],
            [0., 0.],
        );
        part(
            BLACK,
            [0.208, side * 0.068, 1.292],
            [0.006, 0.016, 0.018],
            [0., 0.],
        );
        part(
            BLACK,
            [0.147, side * 0.147, 1.148],
            [0.028, 0.025, 0.079],
            [0., 0.],
        );
        part(
            IRON,
            [0.174, side * 0.147, 1.128],
            [0.008, 0.022, 0.016],
            [0., 0.],
        );
    }
    part(
        0xADB0A7,
        [0.185, 0.065, 1.109],
        [0.004, 0.04, 0.014],
        [0., 0.],
    );
    for j in 0..=id {
        part(
            BLACK,
            [0.191, 0.038 + 0.017 * j as f32, 1.11],
            [0.004, 0.004, 0.013],
            [0., 0.],
        );
    }
    if pose.plates[0] > 0. {
        part(cloth, [0.052, 0., 1.453], [0.156, 0.151, 0.045], [0., 0.]);
        part(IRON, [0.04, 0., 1.51], [0.127, 0.128, 0.018], [0., 0.]);
        part(BLACK, [0.206, 0., 1.464], [0.023, 0.04, 0.037], [0., 0.]);
        for i in [-1., 0., 1.] {
            part(
                WEB,
                [0.028, i * 0.138, 1.374],
                [0.069, 0.021, 0.068],
                [0., 0.],
            );
        }
    }
    if pose.expedition {
        // Pressure seal, tinted inner visor, rim lighting and paired life-support bottles.
        let trim = if reserve {
            0xC3FF86
        } else {
            [0x85E3E1, 0xFFE397, 0xFF7651, 0xD6AAFF][id]
        };
        part(IRON, [0.036, 0., 1.238], [0.17, 0.181, 0.032], [0., 0.]);
        part(cloth, [0.05, 0., 1.386], [0.166, 0.163, 0.137], [0., 0.]);
        part(BLACK, [0.188, 0., 1.387], [0.053, 0.152, 0.089], [0., 0.]);
        part(
            0x193748,
            [0.235, 0., 1.39],
            [0.014, 0.13, 0.067],
            [-0.006, 0.],
        );
        part(trim, [0.25, 0., 1.425], [0.005, 0.112, 0.009], [0., 0.]);
        part(
            0xFAFFFF,
            [0.253, -0.076, 1.41],
            [0.004, 0.024, 0.004],
            [0., 0.],
        );
        for side in [-1., 1.] {
            part(
                IRON,
                [0.037, side * 0.165, 1.369],
                [0.068, 0.025, 0.071],
                [0., 0.],
            );
            part(
                trim,
                [0.051, side * 0.192, 1.376],
                [0.031, 0.004, 0.013],
                [0., 0.],
            );
            part(
                0xADB9BD,
                [-0.226, side * 0.131, 1.067],
                [0.067, 0.065, 0.209],
                [0., 0.],
            );
            part(
                BLACK,
                [-0.226, side * 0.131, 1.065],
                [0.073, 0.071, 0.042],
                [0., 0.],
            );
            part(
                trim,
                [-0.226, side * 0.131, 1.205],
                [0.071, 0.069, 0.015],
                [0., 0.],
            );
            part(
                WEB,
                [0.146, side * 0.155, 1.216],
                [0.021, 0.021, 0.106],
                [-0.049, side * 0.019],
            );
        }
        part(trim, [0.194, 0.098, 1.116], [0.008, 0.047, 0.012], [0., 0.]);
        match id {
            1 => part(trim, [0.162, 0., 1.515], [0.05, 0.08, 0.025], [0., 0.]),
            2 => part(IRON, [0.101, 0., 1.525], [0.142, 0.195, 0.037], [0., 0.]),
            3 => {
                part(BLACK, [0.255, 0.07, 1.39], [0.055, 0.046, 0.046], [0., 0.]);
                part(trim, [0.314, 0.07, 1.39], [0.005, 0.032, 0.032], [0., 0.]);
                part(IRON, [-0.21, 0.133, 1.43], [0.007, 0.007, 0.175], [0., 0.]);
            }
            _ => {}
        }
        match id {
            0 => part(0x89958A, [-0.20, 0., 1.04], [0.11, 0.16, 0.21], [0., 0.]),
            1 => part(0xCE954B, [-0.15, 0., 0.89], [0.06, 0.12, 0.13], [0., 0.]),
            2 => {
                for l in [-0.26, 0.26] {
                    part(IRON, [0.02, l, 1.15], [0.16, 0.11, 0.1], [0., 0.]);
                }
                part(BLACK, [-0.22, 0., 1.10], [0.12, 0.20, 0.24], [0., 0.]);
            }
            _ => part(0x835563, [-0.13, 0., 1.32], [0.08, 0.11, 0.09], [0., 0.]),
        }
    }
    if !pose.looted && ak.is_none() && pose.expedition && id != 0 {
        part(WEB, [0.17, -0.082, gun], [0.12, 0.04, 0.046], [0., 0.]);
        part(BLACK, [0.394, -0.082, gun], [0.153, 0.046, 0.061], [0., 0.]);
        part(
            IRON,
            [0.354, -0.082, gun - 0.11 - 0.08 * reload],
            [
                if id == 2 { 0.088 } else { 0.036 },
                0.036,
                if id == 3 { 0.052 } else { 0.091 },
            ],
            [0.014, 0.],
        );
        let length = (muzzle - 0.52) * 0.5;
        part(
            IRON,
            [0.52 + length, -0.082, gun],
            [length, 0.022, 0.022],
            [0., 0.],
        );
        part(
            cloth,
            [0.515, -0.082, gun],
            [if id == 2 { 0.18 } else { 0.081 }, 0.051, 0.054],
            [0., 0.],
        );
        if id == 3 {
            part(
                WEB,
                [0.38, -0.082, gun + 0.092],
                [0.14, 0.035, 0.037],
                [0., 0.],
            );
            part(
                0xB983FF,
                [0.525, -0.082, gun + 0.092],
                [0.006, 0.031, 0.031],
                [0., 0.],
            );
        }
    } else if !pose.looted && ak.is_none() {
        part(WEB, [0.152, -0.082, gun], [0.109, 0.042, 0.044], [0., 0.]);
        part(BLACK, [0.344, -0.082, gun], [0.142, 0.042, 0.055], [0., 0.]);
        part(
            IRON,
            [0.316, -0.082, gun + 0.082],
            [0.045, 0.03, 0.032],
            [0., 0.],
        );
        part(
            WEB,
            [0.35, -0.082, gun - 0.116 - 0.08 * reload],
            [0.041, 0.027, 0.085],
            [-0.013, 0.],
        );
        part(WEB, [0.536, -0.082, gun], [0.109, 0.034, 0.038], [0., 0.]);
        for j in 0..6 {
            part(
                IRON,
                [0.444 + j as f32 * 0.035, -0.082, gun + 0.04],
                [0.009, 0.03, 0.006],
                [0., 0.],
            );
        }
        part(BLACK, [0.712, -0.082, gun], [0.085, 0.017, 0.017], [0., 0.]);
        part(IRON, [0.795, -0.082, gun], [0.044, 0.026, 0.026], [0., 0.]);
    }
    if firing {
        part(
            FLASH,
            [muzzle + 0.09, lateral, gun],
            [0.101, 0.027, 0.027],
            [0., 0.],
        );
        part(
            FLASH,
            [muzzle + 0.041, lateral, gun],
            [0.03, 0.015, 0.106],
            [0.052, 0.],
        );
    }
    if let Some(ak) = ak.filter(|_| !pose.looted) {
        ak.emit(gun, reload, |triangle, color| {
            vertex(triangle.map(|[u, l, h]| point(u, l, h)), color);
        });
    }
    if pose.expedition && fallen && !pose.looted {
        let top = [x, y, 0.96];
        let bottom = [x, y, 0.66];
        let around = [
            [x - 0.09, y, 0.81],
            [x, y - 0.09, 0.81],
            [x + 0.09, y, 0.81],
            [x, y + 0.09, 0.81],
        ];
        for i in 0..4 {
            let a = around[i];
            let b = around[(i + 1) % 4];
            vertex([top, a, b], [145, 195, 255, 255]);
            vertex([bottom, b, a], [145, 195, 255, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> EnemyPose {
        EnemyPose {
            pos: [13.5, 5.5],
            face: [0., -1.],
            lean: 0.,
            stride: 0.,
            flash: 0.,
            reload: 0.,
            plates: [10., 20., 20.],
            down: 0.,
            expedition: false,
            looted: false,
        }
    }

    fn collect(id: usize, pose: EnemyPose) -> Vec<([V3; 3], Color)> {
        let mut out = Vec::new();
        emit(id, pose, false, |tri, col| out.push((tri, col)));
        out
    }

    #[test]
    fn original_palette_helmet_and_flash() {
        let idle = idle();
        for (id, cloth) in FATIGUES.into_iter().enumerate() {
            let model = collect(id, idle);
            assert!(model.len() > 750);
            let [_, r, g, b] = cloth.to_be_bytes();
            assert!(model.iter().any(|(_, c)| *c == [r, g, b, 255]));
            assert!(model.iter().any(|(_, c)| *c == [251, 72, 40, 255]));
            assert!(!model.iter().any(|(_, c)| *c == [255, 191, 102, 255]));
            let shooting = collect(id, EnemyPose { flash: 1., ..idle });
            assert_eq!(shooting.len(), model.len() + 24);
            assert!(shooting.iter().any(|(_, c)| *c == [255, 191, 102, 255]));
        }
        assert!(collect(4, idle).is_empty());
        let field = EnemyPose {
            expedition: true,
            ..idle
        };
        for i in 4..8 {
            let model = collect(i, field);
            assert!(model.len() > 750);
            assert!(model.iter().any(|(_, c)| *c == [195, 255, 134, 255]));
        }
        assert!(collect(8, field).is_empty());
    }

    #[test]
    fn fall_armor_and_reload_are_real_pose_changes() {
        let idle = idle();
        let model = collect(0, idle);
        let max_z = |mesh: &[([V3; 3], Color)]| {
            mesh.iter()
                .flat_map(|(p, _)| p.iter())
                .map(|p| p[2])
                .fold(0_f32, f32::max)
        };
        let unarmored = collect(
            0,
            EnemyPose {
                plates: [0., 0., 0.],
                ..idle
            },
        );
        assert!(unarmored.len() < model.len());
        assert!(max_z(&unarmored) < max_z(&model));
        let down = collect(0, EnemyPose { down: 1., ..idle });
        assert!(max_z(&down) < 0.8);
        assert!(!down.iter().any(|(_, c)| *c == [251, 72, 40, 255]));
        let reloading = collect(
            0,
            EnemyPose {
                reload: 1.225,
                ..idle
            },
        );
        assert_eq!(model.len(), reloading.len());
        assert_ne!(model, reloading);
        let moving = collect(
            0,
            EnemyPose {
                stride: 1.,
                lean: 0.15,
                ..idle
            },
        );
        assert_eq!(model.len(), moving.len());
        assert_ne!(model, moving);
    }
}
