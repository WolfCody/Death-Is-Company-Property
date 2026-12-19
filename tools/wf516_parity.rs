// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the public Dungeon GPU stream against both Wolf Engine arm variants.
use dungeon_render::{
    camera::{CameraPose, Vec3},
    operator::Species,
    viewmodel::*,
};
use wolf_engine::{
    dzek_motion::{Offsets, Wf516Rig},
    wf516::{self, MeshPart},
};

fn main() {
    let mut gpu = vec![0.; 8192 * 36 + GPU_VIEWMODEL_METADATA_FLOATS];
    for (avatar, mesh) in [
        (ViewmodelAvatar::BlackWolfDzek, wf516::mesh().unwrap()),
        (
            ViewmodelAvatar::Field(Species::Wolf),
            wf516::field_mesh().unwrap(),
        ),
    ] {
        let mut posed = mesh.triangles().to_vec();
        let mut samples = 0;
        for step in 0..=100 {
            let t = step as f32 / 100.;
            let bolt = (step % 11) as f32 / 10.;
            let n = render_selected_viewmodel_gpu(
                ViewmodelKind::Ak102,
                ViewmodelPose {
                    avatar,
                    reload_progress: t,
                    bolt_cycle: bolt,
                    ..Default::default()
                },
                &mut gpu,
            )
            .unwrap();
            assert_eq!(mesh.pose_into(t, bolt, &mut posed).unwrap(), n);
            assert_eq!(n, mesh.triangles().len());
            assert_eq!(&gpu[8192 * 36..8192 * 36 + 3], &mesh.muzzle_socket);
            let [mag, paw, slide] = wf516::part_offsets(t, bolt);
            for ((chunk, tri), rest) in gpu.chunks_exact(36).zip(&posed).zip(mesh.triangles()) {
                let shift = match tri.part {
                    MeshPart::Magazine => mag,
                    MeshPart::SupportPaw => paw,
                    MeshPart::Bolt => slide,
                    _ => [0.; 3],
                };
                for (k, v) in chunk.chunks_exact(12).enumerate() {
                    assert_eq!(&v[..3], tri.points[k], "step {step}, {:?}", tri.part);
                    assert_eq!(&v[6..8], tri.uv.unwrap_or_default()[k]);
                    assert_eq!(&v[8..11], tri.base_color);
                    for i in 0..3 {
                        assert!((rest.points[k][i] + shift[i] - v[i]).abs() < 0.000001);
                    }
                    samples += 1;
                }
            }
        }
        println!("{avatar:?}: {} triangles, {samples} matching vertices (positions, UV, RGB) and muzzle socket",posed.len());
    }
    verify_rig(wf516::field_mesh().unwrap());
}

fn verify_rig(mesh: &wf516::ViewmodelMesh) {
    let mut peak = 0_f32;
    for step in 0..=100 {
        let t = step as f32 / 100.;
        let roll = (t - 0.5) * 0.34;
        let camera = CameraPose {
            position: Vec3::default(),
            yaw_radians: 0.,
            pitch_radians: 0.,
        };
        let lag = ViewmodelLagOffsets {
            yaw: 0.052,
            pitch: -0.03,
            roll: 0.04,
            lateral: 0.02,
            vertical: -0.014,
            rearward: 0.08,
        };
        let pose = ViewmodelPose {
            avatar: ViewmodelAvatar::Field(Species::Wolf),
            sight: t,
            recoil: 0.19 * (t * 12.).sin().abs(),
            bob_phase: t * 6.,
            camera_yaw_sway: 0.05,
            ..Default::default()
        };
        let m = bodycam_viewmodel_transform_for(camera, roll, 0., ViewmodelKind::Ak102, pose, lag)
            .unwrap()
            .matrix;
        let rig = Wf516Rig::with_sight(
            Offsets {
                yaw: -lag.yaw,
                pitch: lag.pitch,
                roll: lag.roll,
                lateral: lag.lateral,
                vertical: lag.vertical,
                rearward: lag.rearward,
                kick: pose.recoil,
                bob_phase: pose.bob_phase,
                yaw_sway: pose.camera_yaw_sway,
            },
            roll,
            t,
        );
        for p in [
            mesh.muzzle_socket,
            mesh.grip_anchors[0],
            mesh.grip_anchors[1],
            [0.35, wf516::SIGHT_HEIGHT, 0.],
        ] {
            let [x, y, z] =
                [0, 1, 2].map(|i| m[12 + i] + m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2]);
            let (s, c) = roll.sin_cos();
            for (a, b) in [x * c - z * s, z * c + x * s, y]
                .into_iter()
                .zip(rig.point(p))
            {
                assert!(a.is_finite() && b.is_finite());
                peak = peak.max((a - b).abs());
            }
        }
    }
    println!("101 bodycam poses, maximum socket error {peak:e}");
    assert!(peak < 2e-6);
}
