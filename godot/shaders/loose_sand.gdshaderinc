// Where an animal digs, real grains (reef-godot, loose_sand.rs) lie in place of the even ground of the sand
#define MOST_ROOMS 24
uniform vec4 sand_rooms[MOST_ROOMS]; // middle (x, z), radius, depth (m)
uniform int sand_room_count = 0;

// How far the ground gives way at `p` (m)
float sand_gives_way(vec3 p) {
	// Just inside the edge it goes down behind the first layer of grains, and to the full depth where they move (m)
	const float EDGE = 0.001;
	const float FIRST = 0.004;
	const float FIRST_DEEP = 0.005;
	const float SLOPE = 0.012;
	float deep = 0.0;
	for (int k = 0; k < min(sand_room_count, MOST_ROOMS); k++) {
		vec4 r = sand_rooms[k];
		float in_m = r.z - EDGE - distance(p.xz, r.xy);
		float first = min(FIRST_DEEP, r.w);
		float d = first * smoothstep(0.0, FIRST, in_m);
		deep = max(deep, d + (r.w - first) * smoothstep(FIRST, FIRST + SLOPE, in_m));
	}
	return deep;
}
