// SPDX-License-Identifier: GPL-3.0-or-later
//! WF516 "Dzek" first-person game model and CPU presentation pose.
//! Ported from RUST_COOL_Dungeon 67b76d483e4ad699a2cfa793d67c8b5344999dcd.
//! No campaign, GPU, or gameplay-simulation dependency. Model axes: +X forward,
//! +Y up, +Z across. Receiver UVs preserve the original material selectors;
//! negative U from -1 to -2 denotes the Dzek sleeve atlas (u = -1 - U).

mod authored;
use std::sync::OnceLock;

const MAX_VIEWMODEL_TRIANGLES: usize = 8_192;
const ARM_TRIANGLES: usize = 440;
const TRIANGLES: usize = ARM_TRIANGLES * 2;
const SOURCE: &[u8; 8 + TRIANGLES * 30] =
    include_bytes!("../../../assets/models/black_Wolf_Dzek/arms.bin");

pub const DZEK_WOLF_ATLAS_PNG: &[u8] =
    include_bytes!("../../../assets/models/black_Wolf_Dzek/texture_camo.png");
pub const SIGHT_HEIGHT: f32 = authored::SIGHT_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshPart {
    Receiver,
    Bolt,
    Magazine,
    GripPaw,
    SupportPaw,
    Flashlight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewmodelError {
    InvalidWolfArmAsset,
    InvalidObjAsset,
    OutputBufferTooSmall,
    NonFinitePose,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshTriangle {
    pub points: [[f32; 3]; 3],
    /// Original, gain-compensated linear multiplier used by the foreground pass.
    pub base_color: [f32; 3],
    pub uv: Option<[[f32; 2]; 3]>,
    pub part: MeshPart,
}

#[derive(Debug)]
pub struct ViewmodelMesh {
    triangles: Box<[MeshTriangle]>,
    pub muzzle_socket: [f32; 3],
    pub magazine_pivot: [f32; 2],
    /// Firing paw, then support paw, in model space.
    pub grip_anchors: [[f32; 3]; 2],
}

static MESH: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();

pub fn mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    MESH.get_or_init(authored::build)
        .as_ref()
        .map_err(|error| *error)
}

impl ViewmodelMesh {
    pub fn triangles(&self) -> &[MeshTriangle] {
        &self.triangles
    }

    /// Write to renderer-owned memory; no per-frame allocation. The existing
    /// gameplay system can pass normalized progress; this API does not change it.
    pub fn pose_into(
        &self,
        reload: f32,
        bolt_cycle: f32,
        out: &mut [MeshTriangle],
    ) -> Result<usize, ViewmodelError> {
        if !reload.is_finite() || !bolt_cycle.is_finite() {
            return Err(ViewmodelError::NonFinitePose);
        }
        let reload = reload.clamp(0., 1.);
        let out = out
            .get_mut(..self.triangles.len())
            .ok_or(ViewmodelError::OutputBufferTooSmall)?;
        out.copy_from_slice(&self.triangles);
        for tri in out.iter_mut() {
            let apply: fn([f32; 3], f32, f32) -> [f32; 3] = match tri.part {
                MeshPart::Magazine => |p, t, _| authored::magazine(p, t),
                MeshPart::SupportPaw => |p, t, _| authored::hand(p, t),
                MeshPart::Bolt => |p, t, b| animate_firing_bolt(animate_charging_handle(p, t), b),
                _ => continue,
            };
            for point in &mut tri.points {
                *point = apply(*point, reload, bolt_cycle);
            }
        }
        Ok(out.len())
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn append_part_triangle(
    triangles: &mut Vec<MeshTriangle>,
    mut points: [[f32; 3]; 3],
    color: [f32; 3],
    interior_reference: [f32; 3],
    part: MeshPart,
) {
    let edge_a = [
        points[1][0] - points[0][0],
        points[1][1] - points[0][1],
        points[1][2] - points[0][2],
    ];
    let edge_b = [
        points[2][0] - points[0][0],
        points[2][1] - points[0][1],
        points[2][2] - points[0][2],
    ];
    let normal = cross(edge_a, edge_b);
    let face_center = [
        (points[0][0] + points[1][0] + points[2][0]) / 3.0,
        (points[0][1] + points[1][1] + points[2][1]) / 3.0,
        (points[0][2] + points[1][2] + points[2][2]) / 3.0,
    ];
    let outward = [
        face_center[0] - interior_reference[0],
        face_center[1] - interior_reference[1],
        face_center[2] - interior_reference[2],
    ];
    let dot = normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2];
    if dot < 0.0 {
        points.swap(1, 2);
    }
    if normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2] <= 1.0e-10 {
        return;
    }
    triangles.push(MeshTriangle {
        points,
        base_color: color,
        uv: None,
        part,
    });
}

fn contact_bounds(points: &[[f32; 3]]) -> Result<([f32; 3], [f32; 3]), ViewmodelError> {
    if points.is_empty() {
        return Err(ViewmodelError::InvalidObjAsset);
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in points {
        for axis in 0..3 {
            if !p[axis].is_finite() {
                return Err(ViewmodelError::InvalidObjAsset);
            }
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    Ok((lo, hi))
}

fn smooth_reload_edge(start: f32, end: f32, progress: f32) -> f32 {
    let value = ((progress - start) / (end - start).max(0.000_1)).clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn animate_charging_handle(mut point: [f32; 3], progress: f32) -> [f32; 3] {
    let progress = progress.clamp(0.0, 1.0);
    #[allow(clippy::manual_range_contains)]
    let travel = if progress < 0.72 || progress >= 0.98 {
        0.0
    } else if progress < 0.84 {
        let phase = (progress - 0.72) / 0.12;
        let eased = phase * phase * (3.0 - 2.0 * phase);
        -0.14 * eased
    } else if progress < 0.90 {
        -0.14
    } else {
        let phase = (progress - 0.90) / 0.08;
        let eased = phase * phase * (3.0 - 2.0 * phase);
        -0.14 * (1.0 - eased)
    };

    // The handle travels rearward (negative model X), stays briefly under
    // spring tension, then snaps forward as the bolt returns to battery.
    point[0] += travel;
    point
}

fn animate_firing_bolt(mut point: [f32; 3], remaining: f32) -> [f32; 3] {
    // A 50 ms return cycle: maximum rearward travel happens halfway through.
    // remaining is 1.0 at the shot and decays to zero in the Rust simulation.
    let phase = remaining.clamp(0.0, 1.0);
    let travel = (core::f32::consts::PI * phase).sin().max(0.0) * 0.17;
    point[0] -= travel;
    point
}

fn grip_contact(grip: &[[f32; 3]]) -> Result<([f32; 3], f32, f32), ViewmodelError> {
    let (glo, ghi) = contact_bounds(grip)?;
    let right_target = (glo[0] + ghi[0]) * 0.5;
    let span = (ghi[1] - glo[1]).max(0.001);
    let edge = |top: bool| {
        let mut sum = 0.0;
        let mut count = 0;
        for point in grip {
            if if top {
                point[1] >= ghi[1] - span * 0.20
            } else {
                point[1] <= glo[1] + span * 0.20
            } {
                sum += point[0];
                count += 1;
            }
        }
        if count > 0 {
            sum / count as f32
        } else {
            right_target
        }
    };
    let top_x = edge(true);
    let bottom_x = edge(false);
    let direction = (-span).atan2(bottom_x - top_x);
    let rotation = (direction - (-0.760_f32).atan2(0.650)).clamp(-1.35, -0.25);
    let right_scale = ((ghi[2] - glo[2] + 0.035) / 0.269).clamp(0.54, 0.82);
    let dzek_right = [
        (top_x + bottom_x) * 0.5,
        glo[1] + span * 0.53,
        ghi[2] + 0.012,
    ];
    Ok((dzek_right, rotation, right_scale))
}

fn firearm_grip_point(
    point: [f32; 3],
    rotation: f32,
    grip_scale: f32,
    sleeve_scale: f32,
) -> [f32; 3] {
    let (sin, cos) = rotation.sin_cos();
    let hand = [
        (point[0] * cos - point[1] * sin) * grip_scale,
        (point[0] * sin + point[1] * cos) * grip_scale,
        point[2] * grip_scale,
    ];
    let t = ((-point[0] - 0.10) / 0.28).clamp(0.0, 1.0);
    let blend = t * t * (3.0 - 2.0 * t);
    std::array::from_fn(|axis| hand[axis] + (point[axis] * sleeve_scale - hand[axis]) * blend)
}

fn append_dzek_arms(
    triangles: &mut Vec<MeshTriangle>,
    anchors: [[f32; 3]; 2],
    rotation: f32,
    grip_scale: f32,
) -> Result<(), ViewmodelError> {
    if &SOURCE[..4] != b"DWZ2" || SOURCE[4..8] != [184, 1, 184, 1] {
        return Err(ViewmodelError::InvalidWolfArmAsset);
    }
    for (index, record) in SOURCE[8..].as_chunks::<30>().0.iter().enumerate() {
        let mut points = [[0.0; 3]; 3];
        let mut uv = [[0.0; 2]; 3];
        for (corner, vertex) in record.as_chunks::<10>().0.iter().enumerate() {
            let signed = |i| f32::from(i16::from_le_bytes([vertex[i], vertex[i + 1]])) / 8192.0;
            let unsigned = |i| f32::from(u16::from_le_bytes([vertex[i], vertex[i + 1]])) / 65535.0;
            points[corner] = [signed(0), signed(2), signed(4)];
            uv[corner] = [-1.0 - unsigned(6), unsigned(8)];
        }
        let mut triangle = MeshTriangle {
            points,
            // The foreground shader has a 3.2x gain. Retain the dark atlas.
            base_color: [1.0 / 3.2; 3],
            uv: Some(uv),
            part: if index < ARM_TRIANGLES {
                MeshPart::GripPaw
            } else {
                MeshPart::SupportPaw
            },
        };
        let support = triangle.part == MeshPart::SupportPaw;
        let anchor = anchors[usize::from(support)];
        for point in &mut triangle.points {
            let reach = if support {
                ((-point[0] - 0.22) / 0.68).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (rotation, grip_scale) = if support {
                (-0.70, 0.69)
            } else {
                (rotation, grip_scale)
            };
            let fitted = firearm_grip_point(*point, rotation, grip_scale, 0.85);
            *point = std::array::from_fn(|axis| anchor[axis] + fitted[axis]);
            point[0] -= (0.42 + (anchor[0] - 0.65).max(0.0) * 0.60) * reach;
            point[1] -= 0.34 * reach;
            point[2] -= 0.32 * reach;
        }
        triangles.push(triangle);
    }
    Ok(())
}

/// Rigid translations of the three animated groups. The GPU reuses the
/// original mesh during ADS, fire and reload. Keep CPU vertex order intact.
pub fn part_offsets(reload: f32, bolt: f32) -> [[f32; 3]; 3] {
    let origin = [0.; 3];
    let t = reload.clamp(0., 1.);
    [
        authored::magazine(origin, t),
        authored::hand(origin, t),
        animate_firing_bolt(animate_charging_handle(origin, t), bolt),
    ]
}

/// The GuNTest field operator is distinct from the atlas-clad Dzek preview.
/// Fit the sleeve before posing, so the magazine hand follows the same path.
/// See Dungeon's black_wolf_dzek::outfit, unskinned Wolf branch.
pub fn field_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    static FIELD: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
    FIELD
        .get_or_init(|| field_gloves(authored::build()?))
        .as_ref()
        .map_err(|e| *e)
}

pub const VK8_MUZZLE: [f32; 3] = authored::breaker::MUZZLE;
pub fn breaker_mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    static MODEL: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
    MODEL
        .get_or_init(|| field_gloves(authored::breaker::build()?))
        .as_ref()
        .map_err(|e| *e)
}
fn field_gloves(mut model: ViewmodelMesh) -> Result<ViewmodelMesh, ViewmodelError> {
    let coat = crate::operator_models::Species::Wolf.coat();
    for t in &mut model.triangles {
        let anchor = match t.part {
            MeshPart::GripPaw => model.grip_anchors[0],
            MeshPart::SupportPaw => model.grip_anchors[1],
            _ => continue,
        };
        let mut length = 0.;
        for p in &mut t.points {
            let offset: [f32; 3] = std::array::from_fn(|i| p[i] - anchor[i]);
            let d = offset.iter().map(|x| x * x).sum::<f32>().sqrt();
            length += d / 3.;
            let side = (offset[1] - offset[0]) * 0.5;
            let scale = 0.025 * ((d - 0.18) / 0.16).clamp(0., 1.);
            p[0] -= side * scale;
            p[1] += side * scale;
        }
        let band = 0.28;
        let ink = if length < band * 0.56 {
            coat.fur
        } else if length < band * 0.84 {
            coat.plate
        } else if length < band {
            coat.cloth
        } else if length < band * 1.32 {
            coat.trim
        } else {
            coat.plate
        };
        t.base_color = [16, 8, 0].map(|shift| ((ink >> shift) & 255) as f32 * (1. / 3.2) / 255.);
        t.uv = None;
    }
    Ok(model)
}
pub mod pm;
