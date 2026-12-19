// SPDX-License-Identifier: GPL-3.0-or-later
//! Cached, render-only legacy graphite AK-102 mesh extracted from Dungeon.
use std::sync::OnceLock;

type V3 = [f32; 3];
type Color = [u8; 4];
const SOURCE: &str = include_str!("../../../assets/models/weapons/ak102/ak102_v2.obj");
const MTL: &str = include_str!("../../../assets/models/weapons/ak102/ak102_v2.mtl");

struct Face {
    indices: [usize; 3],
    color: Color,
    magazine: bool,
}
pub(super) struct Mesh {
    points: Vec<V3>,
    faces: Vec<Face>,
}

pub(super) fn mesh() -> Option<&'static Mesh> {
    static MESH: OnceLock<Option<Mesh>> = OnceLock::new();
    MESH.get_or_init(|| parse(SOURCE, MTL)).as_ref()
}

fn parse(source: &str, mtl: &str) -> Option<Mesh> {
    let mut colors = std::collections::HashMap::new();
    let mut material = "";
    for line in mtl.lines() {
        let mut values = line.split_ascii_whitespace();
        match values.next() {
            Some("newmtl") => material = values.next()?,
            Some("Kd") => {
                let mut rgb = [255; 4];
                for v in &mut rgb[..3] {
                    let kd = values.next()?.parse::<f32>().ok()?;
                    if !(0. ..=1.).contains(&kd) {
                        return None;
                    }
                    *v = (255. * kd).round() as u8;
                }
                colors.insert(material, rgb);
            }
            _ => {}
        }
    }
    let mut points = Vec::new();
    let mut faces = Vec::new();
    let mut color = [67, 73, 75, 255];
    let mut magazine = false;
    for line in source.lines() {
        let mut values = line.split_ascii_whitespace();
        match values.next() {
            Some("v") => {
                let mut p = [0.0; 3];
                for v in &mut p {
                    *v = values.next()?.parse::<f32>().ok()?;
                }
                if !p.iter().all(|v| v.is_finite()) {
                    return None;
                }
                points.push(p);
            }
            Some("o") => magazine = values.next()? == "magazine",
            Some("usemtl") => color = *colors.get(values.next()?)?,
            Some("f") => {
                let mut indices = [0; 3];
                for i in &mut indices {
                    *i = values.next()?.parse::<usize>().ok()?.checked_sub(1)?;
                }
                if values.next().is_some() || indices.iter().any(|i| *i >= points.len()) {
                    return None;
                }
                faces.push(Face {
                    indices,
                    color,
                    magazine,
                });
            }
            _ => {}
        }
    }
    (!faces.is_empty()).then_some(Mesh { points, faces })
}

impl Mesh {
    pub(super) fn emit(&self, gun: f32, reload: f32, mut polygon: impl FnMut([V3; 3], Color)) {
        // Fit the donor coordinates (-Z forward, Y up) to the original rig's
        // right hand and muzzle visual sockets; keep the source silhouette.
        for face in &self.faces {
            polygon(
                face.indices.map(|i| {
                    let [side, height, depth] = self.points[i];
                    [
                        0.839 - (depth + 0.520) * 1.07,
                        -0.082 + side * 1.07,
                        gun + (height - 0.028) * 1.07
                            - if face.magazine { 0.08 * reload } else { 0. },
                    ]
                }),
                face.color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_mesh_and_original_muzzle_socket() {
        let mesh = mesh().expect("checked-in model and original materials parse");
        assert_eq!(mesh.faces.len(), 1704);
        let mut max_f = 0_f32;
        for f in &mesh.faces {
            assert!(f.color[0] < 80);
        }
        mesh.emit(1.173, 0., |p, _| {
            max_f = p.into_iter().map(|p| p[0]).fold(max_f, f32::max);
        });
        assert!((max_f - 0.839).abs() < 1e-6);
        assert!(parse("v 0 0 0\nf 1 2 1", MTL).is_none());
    }
}
