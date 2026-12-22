// Vertical section through the reef: world points with dot(n, p) > d are cut away, where
// section_plane = (n, d). A zero normal (with d > 0) means no cut.
global uniform vec4 section_plane;

bool section_removed(vec3 world_pos) {
	return dot(section_plane.xyz, world_pos) > section_plane.w;
}
