class_name CoralKit
## Makes meshes of what the controller tells about a coral. Any thread may do that, once `learn` has been called.

## Meshes up to this size are left as they are
const FEW_TRIANGLES := 2500
## Corners flatter than the first are merged, sharper than the second keep both normals (degrees)
const MERGED_DEG := 60.0
const SPLIT_DEG := 25.0

# Small polyps from coarse to fine by species, and those that lead a branch
static var _details: Dictionary = {}

## Have the polyps of the species of `d`.
static func learn(d: Dictionary) -> void:
	if not _details.has(d["species"]):
		_details[d["species"]] = ReefController.build_polyp_details(d["species"])

## Turn what was told of a stony coral into meshes: `mesh`, `flesh` close by and from afar, and `polyps`, blocks of them
## that are each a `MultiMesh` for every detail. `afar`: whether the skeleton gets coarser versions.
static func open(d: Dictionary, afar := false) -> Dictionary:
	d["mesh"] = mesh(d["mesh"][0], afar)
	if d.has("flesh"):
		d["flesh"] = d["flesh"].map(func(arrays: Array) -> ArrayMesh: return mesh(arrays))
	if d.has("blocks"):
		d["polyps"] = d["blocks"].map(func(block: Array) -> Array:
			return _details[d["species"]][int(block[0])].map(func(detail: Mesh) -> MultiMesh: return crowd(detail, block[1])))
		d.erase("blocks")
	return d

## A mesh of these arrays. `still`: nothing bends it, so it may have coarser versions for the distance.
static func mesh(arrays: Array, still := false) -> ArrayMesh:
	if not still or arrays[Mesh.ARRAY_INDEX].size() <= 3 * FEW_TRIANGLES:
		var plain := ArrayMesh.new()
		plain.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		return plain
	var detailed := ImporterMesh.new()
	detailed.add_surface(Mesh.PRIMITIVE_TRIANGLES, arrays)
	detailed.generate_lods(MERGED_DEG, SPLIT_DEG, [])
	return detailed.get_mesh()

## One `detail` at each of the `places`, with four numbers of its own.
static func crowd(detail: Mesh, places: PackedFloat32Array) -> MultiMesh:
	var all := MultiMesh.new()
	all.transform_format = MultiMesh.TRANSFORM_3D
	all.use_custom_data = true
	all.mesh = detail
	all.instance_count = places.size() / 16
	all.buffer = places
	return all
