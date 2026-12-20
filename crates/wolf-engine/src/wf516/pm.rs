//! First-person PM model from the owner's approved OBJ asset.
use super::{MeshPart, MeshTriangle, ViewmodelError, ViewmodelMesh};
use std::sync::OnceLock;
const OBJ: &str = include_str!("../../../../assets/models/weapons/makarov_pm.obj");
const MTL: &str = include_str!("../../../../assets/models/weapons/makarov_pm.mtl");
pub const MUZZLE: [f32; 3] = [0.8505, 0.261, 0.];
fn convert([x, y, z]: [f32; 3]) -> [f32; 3] {
    [0.42 - 3.5 * z, 0.177 + 3.5 * y, 3.5 * x]
}
pub fn mesh() -> Result<&'static ViewmodelMesh, ViewmodelError> {
    static PM: OnceLock<Result<ViewmodelMesh, ViewmodelError>> = OnceLock::new();
    PM.get_or_init(build).as_ref().map_err(|e| *e)
}
fn build() -> Result<ViewmodelMesh, ViewmodelError> {
    use ViewmodelError::InvalidObjAsset as Bad;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut materials = std::collections::HashMap::new();
    let mut name = "";
    let parse3 = |mut parts: std::str::SplitWhitespace<'_>| -> Result<[f32; 3], ViewmodelError> {
        let mut v = [0.; 3];
        for x in &mut v {
            *x = parts.next().ok_or(Bad)?.parse::<f32>().map_err(|_| Bad)?;
            if !x.is_finite() {
                return Err(Bad);
            }
        }
        Ok(v)
    };
    for line in MTL.lines() {
        let mut p = line.split_whitespace();
        match p.next() {
            Some("newmtl") => name = p.next().ok_or(Bad)?,
            Some("Kd") => {
                materials.insert(name, parse3(p)?);
            }
            _ => {}
        }
    }
    let mut color = [0.1; 3];
    let mut part = MeshPart::Receiver;
    for line in OBJ.lines() {
        let mut p = line.split_whitespace();
        match p.next() {
            Some("v") => vertices.push(convert(parse3(p)?)),
            Some("o") => {
                part = match p.next() {
                    Some("charging_handle") => MeshPart::Bolt,
                    Some("magazine") => MeshPart::Magazine,
                    _ => MeshPart::Receiver,
                };
            }
            Some("usemtl") => {
                color = *materials.get(p.next().ok_or(Bad)?).ok_or(Bad)?;
            }
            Some("f") => {
                let mut tri = [[0.; 3]; 3];
                for v in &mut tri {
                    let i = p
                        .next()
                        .ok_or(Bad)?
                        .parse::<usize>()
                        .map_err(|_| Bad)?
                        .checked_sub(1)
                        .ok_or(Bad)?;
                    *v = *vertices.get(i).ok_or(Bad)?;
                }
                if p.next().is_some() {
                    return Err(Bad);
                }
                triangles.push(MeshTriangle {
                    points: tri,
                    // Foreground shader applies a 3.2x gain. Preserve dark steel.
                    base_color: color.map(|v| v * 0.45),
                    uv: None,
                    part,
                });
            }
            _ => {}
        }
    }
    if triangles.is_empty() {
        return Err(Bad);
    }
    // Refit the approved Wolf field sleeve/paw to the smaller grip.
    let donor = super::field_mesh()?;
    let anchors = [[0.30, 0.02, 0.0], [0.46, 0.01, -0.065]];
    for t in donor.triangles() {
        let i = match t.part {
            MeshPart::GripPaw => 0,
            MeshPart::SupportPaw => 1,
            _ => continue,
        };
        let mut t = *t;
        for v in &mut t.points {
            for axis in 0..3 {
                v[axis] = anchors[i][axis] + (v[axis] - donor.grip_anchors[i][axis]) * 0.72;
            }
        }
        triangles.push(t);
    }
    Ok(ViewmodelMesh {
        triangles: triangles.into_boxed_slice(),
        muzzle_socket: MUZZLE,
        magazine_pivot: [0.30, 0.02],
        grip_anchors: anchors,
    })
}
pub fn offsets(reload: f32, bolt: f32) -> [[f32; 3]; 3] {
    let r = reload.clamp(0., 1.);
    let drop = (1. - ((r - 0.46) / 0.35).abs()).clamp(0., 1.);
    let rack = (1. - ((r - 0.88) / 0.12).abs()).clamp(0., 1.);
    let b = (1. - (2. * bolt.clamp(0., 1.) - 1.).abs()).max(rack);
    [
        [-0.05 * drop, -0.31 * drop, 0.],
        [-0.05 * drop, -0.31 * drop, 0.],
        [-0.09 * b, 0., 0.],
    ]
}
pub fn pose_into(reload: f32, bolt: f32, out: &mut [MeshTriangle]) -> Result<(), ViewmodelError> {
    let src = mesh()?.triangles();
    let out = out
        .get_mut(..src.len())
        .ok_or(ViewmodelError::OutputBufferTooSmall)?;
    out.copy_from_slice(src);
    let offsets = offsets(reload, bolt);
    for t in out {
        let d = match t.part {
            MeshPart::Magazine => offsets[0],
            MeshPart::SupportPaw => offsets[1],
            MeshPart::Bolt => offsets[2],
            _ => continue,
        };
        for p in &mut t.points {
            for i in 0..3 {
                p[i] += d[i];
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_mesh_loads_and_parts_animate() {
        let m = mesh().unwrap();
        assert!(m.triangles().len() > 500);
        assert!(m.triangles().iter().any(|t| t.part == MeshPart::Bolt));
        let mut posed = m.triangles().to_vec();
        pose_into(0.46, 0.5, &mut posed).unwrap();
        assert!(posed
            .iter()
            .zip(m.triangles())
            .any(|(a, b)| a.part == MeshPart::Magazine && a != b));
        pose_into(0., 0., &mut posed).unwrap();
        assert_eq!(posed, m.triangles());
    }
}
