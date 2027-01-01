//! Faces of a mesh in Rust arrays, which any thread can work out, and the bytes the engine makes of them.

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

/// Corners of faces. A push into one of Godot's arrays costs a call into the engine, and there are millions.
#[derive(Default)]
pub(crate) struct Faces {
    pub verts: Vec<Vector3>,
    pub norms: Vec<Vector3>,
    pub colors: Vec<Color>,
    pub uvs: Vec<Vector2>,
    pub uv2s: Vec<Vector2>,
    /// `CUSTOM0` and `CUSTOM1`, four to a corner, or none.
    pub custom: [Vec<[u8; 4]>; 2],
    /// Three to a face; without, each three corners are one.
    pub corners: Vec<i32>,
}

/// What the engine stores for a surface: places and then normals, and all the rest corner by corner.
#[derive(Default, PartialEq)]
pub(crate) struct Stored {
    pub places: Vec<u8>,
    pub looks: Vec<u8>,
}

impl Faces {
    /// Add them to `mesh` as a surface, unless there are none.
    pub fn add_to(&self, mesh: &mut Gd<ArrayMesh>) {
        if self.verts.is_empty() {
            return;
        }
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        let mut set = |kind: ArrayType, data: Variant| arrays.set(kind.ord() as usize, &data);
        set(
            ArrayType::VERTEX,
            PackedVector3Array::from(self.verts.as_slice()).to_variant(),
        );
        set(
            ArrayType::NORMAL,
            PackedVector3Array::from(self.norms.as_slice()).to_variant(),
        );
        set(
            ArrayType::COLOR,
            PackedColorArray::from(self.colors.as_slice()).to_variant(),
        );
        set(
            ArrayType::TEX_UV,
            PackedVector2Array::from(self.uvs.as_slice()).to_variant(),
        );
        set(
            ArrayType::TEX_UV2,
            PackedVector2Array::from(self.uv2s.as_slice()).to_variant(),
        );
        let mut flags = 0;
        for (data, kind, shift) in [
            (
                &self.custom[0],
                ArrayType::CUSTOM0,
                ArrayFormat::CUSTOM0_SHIFT,
            ),
            (
                &self.custom[1],
                ArrayType::CUSTOM1,
                ArrayFormat::CUSTOM1_SHIFT,
            ),
        ] {
            if !data.is_empty() {
                set(
                    kind,
                    PackedByteArray::from(data.as_flattened()).to_variant(),
                );
                flags |= (ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << shift.ord();
            }
        }
        if !self.corners.is_empty() {
            set(
                ArrayType::INDEX,
                PackedInt32Array::from(self.corners.as_slice()).to_variant(),
            );
        }
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
            .flags(ArrayFormat::from_ord(flags))
            .done();
    }

    /// As the engine stores them (`RenderingServer::_surface_set_data` in its source). It gives every corner a tangent if
    /// there is none.
    pub fn stored(&self) -> Stored {
        let n = self.verts.len();
        let mut places = Vec::with_capacity(n * 20);
        for v in &self.verts {
            for c in v.to_array() {
                places.extend(c.to_le_bytes());
            }
        }
        let share = |v: f32| (v * 65535.0).clamp(0.0, 65535.0) as u16;
        for n in &self.norms {
            let along = Vector3::new(n.z, -n.x, n.y).cross(n.normalized_or_zero());
            let [x, y] = octahedron(along.normalized_or_zero());
            // The sign of the bitangent is in the upper half of `y`
            let tangent = [x, y.max(1.0 / 32767.0) * 0.5 + 0.5].map(share);
            let tangent = if tangent == [0, u16::MAX] {
                [u16::MAX; 2]
            } else {
                tangent
            };
            for c in octahedron(*n).map(share).into_iter().chain(tangent) {
                places.extend(c.to_le_bytes());
            }
        }
        let mut looks = Vec::with_capacity(n * 28);
        for i in 0..n {
            let c = self.colors[i];
            looks.extend([c.r, c.g, c.b, c.a].map(|v| (v * 255.0).clamp(0.0, 255.0) as u8));
            for uv in [self.uvs[i], self.uv2s[i]] {
                looks.extend(uv.x.to_le_bytes());
                looks.extend(uv.y.to_le_bytes());
            }
            for custom in &self.custom {
                looks.extend(custom.get(i).into_iter().flatten());
            }
        }
        Stored { places, looks }
    }
}

/// A direction as a point on an unfolded octahedron (0..1), as `Vector3::octahedron_encode` of the engine has it.
fn octahedron(n: Vector3) -> [f32; 2] {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs());
    let [x, y] = if n.z >= 0.0 {
        [n.x, n.y]
    } else {
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        [(1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y)]
    };
    [x * 0.5 + 0.5, y * 0.5 + 0.5]
}
