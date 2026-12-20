// SPDX-License-Identifier: GPL-3.0-or-later
use wolf_engine::wf516::{mesh, MeshPart, ViewmodelError, DZEK_WOLF_ATLAS_PNG, SIGHT_HEIGHT};

#[test]
fn original_wf516_parts_and_dzek_atlas_are_available() {
    let m = mesh().unwrap();
    assert!(std::ptr::eq(m, mesh().unwrap()));
    const { assert!(SIGHT_HEIGHT > 0.0) };
    assert_eq!(m.triangles().len(), 3914);
    assert!(DZEK_WOLF_ATLAS_PNG.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&DZEK_WOLF_ATLAS_PNG[16..24], &[0, 0, 6, 0, 0, 0, 6, 0]);
    for part in [
        MeshPart::Receiver,
        MeshPart::Magazine,
        MeshPart::Bolt,
        MeshPart::Flashlight,
    ] {
        assert!(m.triangles().iter().any(|tri| tri.part == part));
    }
    for part in [MeshPart::GripPaw, MeshPart::SupportPaw] {
        let paws = m.triangles().iter().filter(|tri| tri.part == part);
        assert_eq!(paws.clone().count(), 440);
        assert!(paws
            .flat_map(|tri| tri.uv.unwrap())
            .all(|[u, v]| (-2.0..=-1.0).contains(&u) && (0.0..=1.0).contains(&v)));
    }
    assert!(m
        .triangles()
        .iter()
        .flat_map(|tri| tri.points.into_iter().flatten())
        .all(f32::is_finite));
}

#[test]
fn reload_moves_only_expected_parts_and_reseats_exactly() {
    let m = mesh().unwrap();
    let rest = m.triangles();
    let mut posed = rest.to_vec();
    for (t, moving) in [
        (0.31, &[MeshPart::Magazine, MeshPart::SupportPaw][..]),
        (0.84, &[MeshPart::Bolt, MeshPart::SupportPaw][..]),
    ] {
        assert_eq!(m.pose_into(t, 0.0, &mut posed), Ok(rest.len()));
        for (rest, posed) in rest.iter().zip(&posed) {
            assert_eq!(rest.points != posed.points, moving.contains(&rest.part));
            assert_eq!(rest.uv, posed.uv);
            assert_eq!(rest.base_color, posed.base_color);
        }
    }
    m.pose_into(1.0, 0.0, &mut posed).unwrap();
    assert_eq!(rest, posed);
    assert_eq!(
        m.pose_into(f32::NAN, 0.0, &mut posed),
        Err(ViewmodelError::NonFinitePose)
    );
    assert_eq!(
        m.pose_into(0.0, 0.0, &mut []),
        Err(ViewmodelError::OutputBufferTooSmall)
    );
}

#[test]
fn field_sleeves_keep_the_anchors_and_gpu_translations_follow_the_cpu() {
    use wolf_engine::wf516::{field_mesh, part_offsets};
    let field = field_mesh().unwrap();
    let dzek = mesh().unwrap();
    assert_eq!(field.grip_anchors, dzek.grip_anchors);
    assert_eq!(field.muzzle_socket, dzek.muzzle_socket);
    assert_eq!(field.triangles().len(), 3914);
    for (a, b) in field.triangles().iter().zip(dzek.triangles()) {
        if matches!(a.part, MeshPart::GripPaw | MeshPart::SupportPaw) {
            assert!(a.uv.is_none());
        } else {
            assert_eq!(a, b);
        }
    }
    let mut posed = field.triangles().to_vec();
    for (t, b) in [
        (0., 0.),
        (0.13, 0.),
        (0.31, 0.),
        (0.68, 0.),
        (0.84, 0.),
        (1., 0.5),
    ] {
        let [mag, paw, bolt] = part_offsets(t, b);
        field.pose_into(t, b, &mut posed).unwrap();
        for (a, b) in field.triangles().iter().zip(&posed) {
            let offset = match a.part {
                MeshPart::Magazine => mag,
                MeshPart::SupportPaw => paw,
                MeshPart::Bolt => bolt,
                _ => [0.; 3],
            };
            for (rest, p) in a.points.iter().zip(b.points) {
                for i in 0..3 {
                    assert!((rest[i] + offset[i] - p[i]).abs() < 1e-6);
                }
            }
        }
    }
}

#[test]
fn breaker_has_its_own_bore_and_moving_hardware() {
    use wolf_engine::wf516::{breaker_mesh, VK8_MUZZLE};
    let gun = breaker_mesh().unwrap();
    assert_ne!(gun.muzzle_socket, mesh().unwrap().muzzle_socket);
    assert_eq!(gun.muzzle_socket, VK8_MUZZLE);
    let rest = gun.triangles();
    let mut posed = rest.to_vec();
    assert!(rest.iter().any(|f| f.uv == Some([[20., 0.]; 3])));
    assert!(rest
        .iter()
        .flat_map(|f| f.points)
        .all(|p| p.iter().all(|v| v.is_finite()) && p[0] <= VK8_MUZZLE[0] + 1e-5));
    for (time, part) in [(0.31, MeshPart::Magazine), (0.84, MeshPart::Bolt)] {
        gun.pose_into(time, 0., &mut posed).unwrap();
        for moving in [part, MeshPart::SupportPaw] {
            assert!(rest
                .iter()
                .zip(&posed)
                .any(|(a, b)| a.part == moving && a.points != b.points));
        }
    }
    gun.pose_into(1., 0., &mut posed).unwrap();
    assert_eq!(posed, rest);
}
