// Coarse sand is drawn as real grains (reef-godot, pebbles.rs and loose_sand.rs): the even ground lies under them, deeper
// where an animal digs
#define MOST_ROOMS 24
uniform vec4 sand_rooms[MOST_ROOMS]; // middle (x, z), radius, depth (m)
uniform int sand_room_count = 0;
// Depth of the ground elsewhere (m): between the grains of the second layer
uniform float sand_under = 0.0065;

// How far the ground lies under the surface at `p` (m)
float sand_gives_way(vec3 p) {
	// It goes down from the edge over so far (m)
	const float SLOPE = 0.014;
	float deep = sand_under;
	for (int k = 0; k < min(sand_room_count, MOST_ROOMS); k++) {
		vec4 r = sand_rooms[k];
		deep = max(deep, mix(sand_under, r.w, smoothstep(0.0, SLOPE, r.z - distance(p.xz, r.xy))));
	}
	return deep;
}
