use crate::{Arena, Cell, Vec2};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RayHit {
    pub distance: f32,
    pub side: u8,
    pub cell: CellKind,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellKind {
    #[default]
    None,
    Wall,
    Extraction,
    Salvage,
}
/// Grid DDA ray traversal; shared arena geometry keeps sight and rendered walls consistent.
pub fn cast(arena: &Arena, origin: Vec2, direction: Vec2, max_distance: f32) -> Option<RayHit> {
    let dir = direction.normalized();
    let mut map_x = origin.x.floor() as i32;
    let mut map_y = origin.y.floor() as i32;
    let delta_x = if dir.x.abs() < 1.0e-6 {
        f32::INFINITY
    } else {
        (1.0 / dir.x).abs()
    };
    let delta_y = if dir.y.abs() < 1.0e-6 {
        f32::INFINITY
    } else {
        (1.0 / dir.y).abs()
    };
    let step_x = if dir.x < 0.0 { -1 } else { 1 };
    let step_y = if dir.y < 0.0 { -1 } else { 1 };
    let mut side_x = if dir.x < 0.0 {
        (origin.x - map_x as f32) * delta_x
    } else {
        (map_x as f32 + 1.0 - origin.x) * delta_x
    };
    let mut side_y = if dir.y < 0.0 {
        (origin.y - map_y as f32) * delta_y
    } else {
        (map_y as f32 + 1.0 - origin.y) * delta_y
    };
    for _ in 0..512 {
        let side = if side_x < side_y {
            let d = side_x;
            side_x += delta_x;
            map_x += step_x;
            (d, 0)
        } else {
            let d = side_y;
            side_y += delta_y;
            map_y += step_y;
            (d, 1)
        };
        if side.0 > max_distance {
            return None;
        }
        let kind = match arena.cell(map_x, map_y) {
            Cell::Wall | Cell::Void => CellKind::Wall,
            Cell::Extraction => CellKind::Extraction,
            Cell::Salvage => CellKind::Salvage,
            Cell::Floor => CellKind::None,
        };
        if kind != CellKind::None {
            return Some(RayHit {
                distance: side.0.max(0.001),
                side: side.1,
                cell: kind,
            });
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_hits_station_wall() {
        let a = Arena::default();
        let h = cast(&a, Vec2::new(15.5, 6.5), Vec2::new(1.0, 0.0), 20.0).unwrap();
        assert_eq!(h.cell, CellKind::Wall);
        assert!(h.distance > 0.0);
    }
    #[test]
    fn unobstructed_ray_can_reach_salvage_tile() {
        let a = Arena::default();
        let h = cast(&a, Vec2::new(2.5, 3.5), Vec2::new(1.0, 0.0), 8.0).unwrap();
        assert_eq!(h.cell, CellKind::Salvage);
    }
}
