// SPDX-License-Identifier: GPL-3.0-or-later
//! Full Black Wolf Dzek rest-pose inspection using the original DWB1 mesh and
//! camouflage atlas. The Company avatar omits the separate cape parts.
//! The packed body contains no animation/skin data.

use std::io::Cursor;
use std::sync::OnceLock;

type Vec3 = [f32; 3];
type Color = [u8; 4];

const BODY: &[u8] = include_bytes!("../../../assets/models/black_Wolf_Dzek/body.bin");
const ATLAS: &[u8] = include_bytes!("../../../assets/models/black_Wolf_Dzek/texture_camo.png");
const TRIANGLE_BYTES: usize = 30;
const TRIANGLE_COUNT: usize = 7_318;
// Source triangle IDs 7152..7318 form a detached cape sheet and five hem
// pieces. Keep the original DWB1 asset/atlas intact; only omit them for
// the Company character. No texture-color test (e.g. red eyes are kept).
const CAPE_START: usize = 7_152;
const ATLAS_SIDE: usize = 1536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewError {
    InvalidBody,
    InvalidAtlas,
}

pub struct DzekAtlas {
    rgb: Box<[u8]>,
}

static DECODED_ATLAS: OnceLock<Result<DzekAtlas, PreviewError>> = OnceLock::new();

impl DzekAtlas {
    pub fn load() -> Result<&'static Self, PreviewError> {
        DECODED_ATLAS
            .get_or_init(Self::decode)
            .as_ref()
            .map_err(|e| *e)
    }

    fn decode() -> Result<Self, PreviewError> {
        let mut decoder = png::Decoder::new(Cursor::new(ATLAS));
        // The embedded owner atlas is an 8-bit, non-indexed RGB PNG.
        decoder.set_limits(png::Limits {
            bytes: 16 * 1024 * 1024,
        });
        let mut reader = decoder
            .read_info()
            .map_err(|_| PreviewError::InvalidAtlas)?;
        let expected = ATLAS_SIDE * ATLAS_SIDE * 3;
        if reader.output_buffer_size() != expected {
            return Err(PreviewError::InvalidAtlas);
        }
        let mut rgb = vec![0; expected];
        let info = reader
            .next_frame(&mut rgb)
            .map_err(|_| PreviewError::InvalidAtlas)?;
        if info.width as usize != ATLAS_SIDE
            || info.height as usize != ATLAS_SIDE
            || info.bit_depth != png::BitDepth::Eight
            || info.color_type != png::ColorType::Rgb
            || info.buffer_size() != expected
        {
            return Err(PreviewError::InvalidAtlas);
        }
        Ok(Self {
            rgb: rgb.into_boxed_slice(),
        })
    }

    /// Normalized positive atlas coordinates, top-left origin as encoded by
    /// pack_black_Wolf_Dzek.py; do not invert V a second time.
    pub fn sample(&self, u: f32, v: f32) -> [u8; 3] {
        let pixel = |axis: f32| (axis.clamp(0., 1.) * ATLAS_SIDE as f32) as usize;
        let x = pixel(u).min(ATLAS_SIDE - 1);
        let y = pixel(v).min(ATLAS_SIDE - 1);
        let i = (y * ATLAS_SIDE + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    position: Vec3,
    uv: [f32; 2],
}

struct Triangle {
    vertices: [Vertex; 3],
    normal: Vec3,
}

static DECODED_BODY: OnceLock<Result<Box<[Triangle]>, PreviewError>> = OnceLock::new();

fn cape_record(packed: &[u8]) -> bool {
    packed.as_chunks::<10>().0.iter().all(|v| {
        let y = i16::from_le_bytes([v[2], v[3]]);
        let z = i16::from_le_bytes([v[4], v[5]]);
        let u = u16::from_le_bytes([v[6], v[7]]);
        let v = u16::from_le_bytes([v[8], v[9]]);
        (957..=2173).contains(&y)
            && (2572..=11469).contains(&z)
            && (14074..=26886).contains(&u)
            && (59129..=59653).contains(&v)
    })
}

fn decode_mesh(body: &[u8], keep_cape: bool) -> Result<Box<[Triangle]>, PreviewError> {
    let Some(header) = body.get(..8) else {
        return Err(PreviewError::InvalidBody);
    };
    let count = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if &header[..4] != b"DWB1"
        || count != TRIANGLE_COUNT
        || body.len() != 8 + TRIANGLE_COUNT * TRIANGLE_BYTES
    {
        return Err(PreviewError::InvalidBody);
    }
    let packed_mesh = body[8..].as_chunks::<TRIANGLE_BYTES>().0.iter();
    if packed_mesh
        .clone()
        .enumerate()
        .any(|(i, packed)| cape_record(packed) != (i >= CAPE_START))
    {
        return Err(PreviewError::InvalidBody);
    }
    let tris = packed_mesh
        .take(if keep_cape {
            TRIANGLE_COUNT
        } else {
            CAPE_START
        })
        .map(|packed| {
            let vertices = std::array::from_fn(|i| {
                let v = &packed[i * 10..][..10];
                let bits = |i| [v[i], v[i + 1]];
                Vertex {
                    // Exact scale and order of the source dzek_inspector.rs.
                    position: [0, 2, 4].map(|i| f32::from(i16::from_le_bytes(bits(i))) / 8192.),
                    uv: [6, 8].map(|i| f32::from(u16::from_le_bytes(bits(i))) / 65535.),
                }
            });
            let a = std::array::from_fn::<_, 3, _>(|i| {
                vertices[1].position[i] - vertices[0].position[i]
            });
            let b = std::array::from_fn::<_, 3, _>(|i| {
                vertices[2].position[i] - vertices[0].position[i]
            });
            let n = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            let normal = if length > 1e-8 {
                n.map(|v| v / length)
            } else {
                [0., 0., 1.]
            };
            Triangle { vertices, normal }
        })
        .collect::<Vec<_>>();
    Ok(tris.into_boxed_slice())
}

pub struct DzekPreview {
    mesh: &'static [Triangle],
    atlas: &'static DzekAtlas,
    depth: Vec<f32>,
}

impl DzekPreview {
    pub fn new() -> Result<Self, PreviewError> {
        let mesh = DECODED_BODY
            .get_or_init(|| decode_mesh(BODY, false))
            .as_deref()
            .map_err(|e| *e)?;
        Ok(Self {
            mesh,
            atlas: DzekAtlas::load()?,
            depth: Vec::new(),
        })
    }

    /// Renders a turntable view with the same mesh and atlas at every angle.
    /// yaw=0 faces the front of the owner mesh (its Blender front is -Y).
    /// Output is RGBA. No extra mesh/PNG decode occurs while swiping.
    pub fn render(&mut self, pixels: &mut [Color], width: usize, height: usize, yaw: f32) {
        let Some(len) = width.checked_mul(height) else {
            return;
        };
        let Some(pixels) = pixels.get_mut(..len) else {
            return;
        };
        if width == 0 || height == 0 {
            return;
        }
        self.depth.resize(len, 0.);
        self.depth.fill(0.);
        background(pixels, width, height);
        let (sin, cos) = if yaw.is_finite() {
            yaw.sin_cos()
        } else {
            (0., 1.)
        };
        let focal = width.min(height) as f32 * 1.55;
        let mut surface = Surface {
            pixels,
            depth: &mut self.depth,
            atlas: self.atlas,
            width,
            height,
        };
        let project = |vertex: Vertex| {
            let [x, y, z] = vertex.position;
            let right = x * cos + y * sin;
            let front = -x * sin + y * cos;
            let z = z - 0.92;
            // Mild downward studio camera, radius 3.30 in unscaled source units.
            let dz = 3.30 + front * 0.989 - z * 0.148;
            let dy = front * 0.148 + z * 0.989;
            // Mesh is bounded by the fixed asset; all vertices remain in front of the near plane.
            let inv = dz.recip();
            ScreenVertex {
                x: width as f32 * 0.5 + right * focal * inv,
                y: height as f32 * 0.5 - dy * focal * inv,
                inv,
                u_inv: vertex.uv[0] * inv,
                v_inv: vertex.uv[1] * inv,
            }
        };
        for tri in self.mesh {
            let [nx, ny, nz] = tri.normal;
            let r = nx * cos + ny * sin;
            let f = -nx * sin + ny * cos;
            let key = (-0.53 * r - 0.45 * f + 0.72 * nz).max(0.);
            let fill = (0.72 * r + 0.30 * f + 0.50 * nz).max(0.);
            let intensity = 0.82 + key * 0.72 + fill * 0.30;
            surface.draw(tri.vertices.map(project), intensity);
        }
    }
}

fn background(pixels: &mut [Color], width: usize, height: usize) {
    let scale = width.min(height) as f32;
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        let vertical = y as f32 / height as f32;
        let dy = (vertical - 0.53) * 2.;
        for (x, pixel) in row.iter_mut().enumerate() {
            let dx = (x as f32 - width as f32 * 0.5) / scale;
            let glow = (1.0 - dx * dx * 0.85 - dy * dy * 0.69).clamp(0., 1.);
            let ground = ((vertical - 0.92) * 52.).abs();
            let shadow = (1.0 - dx * dx * 17. - ground * ground).max(0.);
            let l = (15. + glow * 26. - shadow * 17.) as u8;
            *pixel = [l, l + 7, l + 10, 255];
        }
    }
}

#[derive(Clone, Copy)]
struct ScreenVertex {
    x: f32,
    y: f32,
    inv: f32,
    u_inv: f32,
    v_inv: f32,
}

struct Surface<'a> {
    pixels: &'a mut [Color],
    depth: &'a mut [f32],
    atlas: &'a DzekAtlas,
    width: usize,
    height: usize,
}

impl Surface<'_> {
    fn draw(&mut self, [a, mut b, mut c]: [ScreenVertex; 3], intensity: f32) {
        let edge = |a: ScreenVertex, b: ScreenVertex, x: f32, y: f32| {
            (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
        };
        let mut area = edge(a, b, c.x, c.y);
        if area.abs() < 0.001 {
            return;
        }
        if area < 0. {
            std::mem::swap(&mut b, &mut c);
            area = -area;
        }
        let clip_x = |v: f32| v.clamp(0., self.width as f32) as usize;
        let clip_y = |v: f32| v.clamp(0., self.height as f32) as usize;
        let x0 = clip_x(a.x.min(b.x).min(c.x).floor());
        let x1 = clip_x(a.x.max(b.x).max(c.x).ceil());
        let y0 = clip_y(a.y.min(b.y).min(c.y).floor());
        let y1 = clip_y(a.y.max(b.y).max(c.y).ceil());
        let dx = [b.y - c.y, c.y - a.y, a.y - b.y];
        let scale = area.recip();
        for y in y0..y1 {
            let sy = y as f32 + 0.5;
            let sx = x0 as f32 + 0.5;
            let mut e = [edge(b, c, sx, sy), edge(c, a, sx, sy), edge(a, b, sx, sy)];
            let row = y * self.width;
            for x in x0..x1 {
                if e[0] >= -0.0001 && e[1] >= -0.0001 && e[2] >= -0.0001 {
                    let interpolation = |a: f32, b: f32, c: f32| e[0] * a + e[1] * b + e[2] * c;
                    let inverse = interpolation(a.inv, b.inv, c.inv);
                    let depth = inverse * scale;
                    let offset = row + x;
                    if depth > self.depth[offset] {
                        self.depth[offset] = depth;
                        let u = interpolation(a.u_inv, b.u_inv, c.u_inv) / inverse;
                        let v = interpolation(a.v_inv, b.v_inv, c.v_inv) / inverse;
                        let rgb = self
                            .atlas
                            .sample(u, v)
                            .map(|c| (f32::from(c) * intensity).min(255.) as u8);
                        self.pixels[offset] = [rgb[0], rgb[1], rgb[2], 255];
                    }
                }
                for k in 0..3 {
                    e[k] += dx[k];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_owner_body_header_bounds_and_count() {
        let mesh = decode_mesh(BODY, true).unwrap();
        assert_eq!(mesh.len(), 7318);
        let mut points = mesh.iter().flat_map(|tri| tri.vertices.map(|v| v.position));
        assert!(points.clone().any(|p| p[2] < 0.02));
        assert!(points.clone().any(|p| p[2] > 1.80));
        assert!(points.any(|p| p[1] > 0.25));
        assert_eq!(
            decode_mesh(&BODY[..BODY.len() - 1], false).err(),
            Some(PreviewError::InvalidBody)
        );
    }

    #[test]
    fn shortens_only_the_detached_cape_and_keeps_original_tail_and_armor() {
        use std::collections::HashSet;
        let full = decode_mesh(BODY, true).unwrap();
        let preview = DzekPreview::new().unwrap();
        assert_eq!(preview.mesh.len(), 7_152);
        assert_eq!(full.len() - preview.mesh.len(), 166);
        let rest: HashSet<_> = full[..CAPE_START]
            .iter()
            .flat_map(|t| t.vertices.map(|v| v.position.map(f32::to_bits)))
            .collect();
        for t in &full[CAPE_START..] {
            for v in t.vertices {
                assert!(!rest.contains(&v.position.map(f32::to_bits)));
            }
        }
        for (original, retained) in full.iter().zip(preview.mesh) {
            assert_eq!(
                original.vertices.map(|v| v.position),
                retained.vertices.map(|v| v.position)
            );
            assert_eq!(
                original.vertices.map(|v| v.uv),
                retained.vertices.map(|v| v.uv)
            );
        }
        let mut reordered = BODY.to_vec();
        for i in 0..TRIANGLE_BYTES {
            reordered.swap(8 + i, 8 + CAPE_START * TRIANGLE_BYTES + i);
        }
        assert_eq!(
            decode_mesh(&reordered, false).err(),
            Some(PreviewError::InvalidBody)
        );
    }

    #[test]
    fn rear_armor_is_visible_and_front_red_eyes_are_untouched() {
        let mut preview = DzekPreview::new().unwrap();
        static ORIGINAL_BODY: OnceLock<Box<[Triangle]>> = OnceLock::new();
        let mut original = DzekPreview {
            mesh: ORIGINAL_BODY.get_or_init(|| decode_mesh(BODY, true).unwrap()),
            atlas: DzekAtlas::load().unwrap(),
            depth: Vec::new(),
        };
        let (w, h) = (480, 216);
        let mut a = vec![[0; 4]; w * h];
        let mut b = a.clone();
        let red = |[r, g, b, _]: Color| {
            r > 80 && u16::from(r) > u16::from(g) * 2 && u16::from(r) > u16::from(b) * 2
        };
        preview.render(&mut a, w, h, 0.);
        original.render(&mut b, w, h, 0.);
        assert_eq!(a[..w * 56], b[..w * 56]);
        assert!(a[..w * 56].iter().copied().any(red));
        preview.render(&mut a, w, h, core::f32::consts::PI);
        original.render(&mut b, w, h, core::f32::consts::PI);
        let original_cape = b[w * 56..].iter().copied().filter(|p| red(*p)).count();
        let restored_body = (w * 66..w * 128)
            .filter(|&i| red(b[i]) && preview.depth[i] > 0. && !red(a[i]))
            .count();
        assert!(original_cape > 300, "original cape should be visible");
        assert!(
            restored_body > 200,
            "rear armor should occlude the backdrop where the cape was"
        );
        assert!(!a[w * 56..].iter().copied().any(red));
    }

    #[test]
    fn atlas_sampling_uses_source_row_order() {
        let atlas = DzekAtlas::load().unwrap();
        assert_eq!(atlas.sample(0., 0.), atlas.rgb[..3]);
        assert_eq!(atlas.sample(1., 1.), atlas.rgb[atlas.rgb.len() - 3..]);
    }

    #[test]
    fn complete_textured_body_renders_at_multiple_angles() {
        let mut studio = DzekPreview::new().unwrap();
        let mut pixels = vec![[0; 4]; 480 * 216 + 1];
        studio.render(&mut pixels, 480, 216, 0.);
        assert_eq!(pixels[480 * 216], [0; 4]);
        let visible = studio.depth.iter().filter(|p| **p > 0.).count();
        assert!(visible > 4_000);
        assert!(studio.depth[..480 * 6].iter().all(|p| *p == 0.));
        assert!(studio.depth[480 * 210..].iter().all(|p| *p == 0.));
        let front = pixels.clone();
        studio.render(&mut pixels, 480, 216, std::f32::consts::FRAC_PI_2);
        assert_ne!(pixels, front);
        assert!(studio.depth.iter().filter(|p| **p > 0.).count() > 3_000);
    }
}
