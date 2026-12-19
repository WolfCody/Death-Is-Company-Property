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
