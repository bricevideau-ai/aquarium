class_name ComputeKit
## What the compute shaders of the viewer share on the side of the scripts.

## Bytes of a texel of the 16-bit textures (four channels), and of a channel
const TEXEL_BYTES := 8
const HALF_BYTES := 2

## Resources for `binding` of a uniform set
static func uniform(type: int, binding: int, ids: Array) -> RDUniform:
	var u := RDUniform.new()
	u.uniform_type = type
	u.binding = binding
	for id in ids:
		u.add_id(id)
	return u

## Push constants: whole numbers, then floats, in the order of `Params` in the shader
static func push(ints: Array, floats: Array) -> PackedByteArray:
	return PackedInt32Array(ints).to_byte_array() + PackedFloat32Array(floats).to_byte_array()

## How many work groups cover `cells`
static func groups(cells: int, group: int) -> int:
	return ceili(cells / float(group))
