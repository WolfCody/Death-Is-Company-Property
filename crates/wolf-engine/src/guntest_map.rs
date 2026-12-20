// SPDX-License-Identifier: GPL-3.0-or-later
//! Adapter for the unmodified Dungeon GuNTest map builder. Only this sink
//! knows about the donor's packed vertex format.
use std::sync::OnceLock;

#[path = "../../../ports/guntest-reference/world_mesh_gun_test.rs"]
mod original;
pub use original::{HEIGHT, SPAWN, WIDTH};

pub type Vec3 = [f32; 3];
type Rgba = [f32; 4];
const STRIDE: usize = 12;

pub struct Face {
    pub corners: [Vec3; 4],
    pub color: Rgba,
}

pub fn collision_grid() -> &'static [bool] {
    static GRID: OnceLock<Vec<bool>> = OnceLock::new();
    GRID.get_or_init(original::collision_grid)
}

pub fn faces() -> &'static [Face] {
    static FACES: OnceLock<Vec<Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        let mesh = original::build().expect("static GuNTest map fits the mesh budget");
        assert!(
            mesh.door_panels.is_empty(),
            "GuNTest uses static door geometry"
        );
        let (quads, remainder) = mesh.vertices.as_chunks::<{ 6 * STRIDE }>();
        assert!(remainder.is_empty());
        quads
            .iter()
            .map(|q| Face {
                corners: [0, 1, 2, 5]
                    .map(|i| q[(i * STRIDE)..(i * STRIDE + 3)].try_into().unwrap()),
                color: q[8..12].try_into().unwrap(),
            })
            .collect()
    })
}

struct WorldMesh {
    vertices: Vec<f32>,
    door_panels: Vec<()>,
}
#[derive(Debug)]
struct WorldMeshError;

// Same corner order and vertex layout as the Dungeon world mesh sink.
// The fourth color channel is a Dungeon material selector, not opacity.
fn append_quad(
    vertices: &mut Vec<f32>,
    mut points: [Vec3; 4],
    normal: Vec3,
    color: Rgba,
    mut uv: [[f32; 2]; 4],
) -> Result<(), WorldMeshError> {
    if vertices.len() / STRIDE + 6 > 100_000 {
        return Err(WorldMeshError);
    }
    let delta = |to: Vec3, from: Vec3| -> Vec3 { std::array::from_fn(|i| to[i] - from[i]) };
    let [ax, ay, az] = delta(points[1], points[0]);
    let [bx, by, bz] = delta(points[2], points[0]);
    let cross = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    if cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2] < 0. {
        points.swap(1, 3);
        uv.swap(1, 3);
    }
    for i in [0, 1, 2, 0, 2, 3] {
        vertices.extend_from_slice(&points[i]);
        vertices.extend_from_slice(&normal);
        vertices.extend_from_slice(&uv[i]);
        vertices.extend_from_slice(&color);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_map_details_are_in_the_mesh() {
        let faces = faces();
        assert_eq!(faces.len(), 4_602);
        let matching = |test: fn(&Face) -> bool| faces.iter().filter(|f| test(f)).count();
        // Original wall stencil with the red eyes/claw marks and lettering.
        assert!(matching(|f| f.corners.iter().all(|p| (15.946..15.954).contains(&p[0]))) > 35);
        // Alternating red and cool-white paired ceiling lights.
        for color in [[0.97, 0.045, 0.018, 0.641], [0.77, 0.91, 1., 0.641]] {
            assert!(faces
                .iter()
                .any(|f| f.color == color && f.corners.iter().all(|p| p[2] > 3.1)));
        }
        assert_eq!(faces.as_ptr(), super::faces().as_ptr());
    }
}
