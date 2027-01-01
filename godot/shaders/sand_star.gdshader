shader_type spatial;
render_mode depth_draw_opaque;

// The sand star Archaster typicus (reef_procgen::sand_star), moved by the bones of reef_procgen::sand_star_rig. Lengths
// are in lengths of an arm. UV2 = (part, half the width of the arm there or place along the spine), COLOR = (bone,
// second bone, weight of the second); UV = (across the arm, along it), on the sides UV.x = 0 above .. 1 below.
// Colours by eye, from photos of wild ones and one from the project owner.

const int BONES = 41;

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[82];
// Length of an arm from the middle (m)
uniform float body_length = 0.035;
uniform float seed = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#define LINE_SOFT 0.15
#include "res://shaders/bones.gdshaderinc"

const int TOP = 0;
const int SIDE = 1;
const int BELOW = 2;
const int SPINE = 3;
// Width of the small knobs (paxillae) on the back, and large plates along an edge
const float KNOB = 0.0160;
// Those of the middle row of an arm are so much wider, across the arm
const float KEEL = 1.9;
const float EDGE_PLATES = 46.0;

varying vec3 v_world_pos;
// Place on the straight animal
varying vec3 v_local;

void vertex() {
	int a = int(COLOR.r * 255.0 + 0.5);
	int b = int(COLOR.g * 255.0 + 0.5);
	v_local = VERTEX;
	place(VERTEX, a, b, COLOR.b, VERTEX, NORMAL);
	VERTEX = inside_glass(VERTEX);
	v_world_pos = VERTEX;
	if (section_removed(bones[1].xyz)) {
		VERTEX = bones[1].xyz;
	}
}

// Dark blotches, as irregular bars across the arms (0..1)
float blotched(vec3 at) {
	float r = length(at.xz);
	float bars = sin(r * mix(46.0, 62.0, fract(seed * 3.7)) + 6.0 * noise3(at * 5.0 + seed * 31.0));
	float spots = noise3(at * 26.0 + seed * 17.0);
	return smoothstep(0.50, 0.68, 0.55 * spots + 0.30 * (0.5 + 0.5 * bars) + 0.25 * noise3(at * 9.0 + seed * 5.0));
}

// The knob at `p` (across the arm and along it, in widths of a knob): distance to its rim (0 outside .. 1 in its middle), a
// random number of its own, and 1 in the middle row. They stand in rows along the arm, each half a step on from the next
// one, so on a hexagonal lattice, and none quite in its place.
vec3 knob(vec2 p) {
	const float STEP = 1.1547;
	// How far they are off it, on an arm and in the middle of the body, and how much their size differs
	const vec2 OFF = vec2(0.32, 0.60);
	const float DIFFER = 0.20;
	float half_keel = 0.5 * KEEL;
	float row = abs(p.x) < half_keel ? 0.0 : sign(p.x) * (1.0 + floor(abs(p.x) - half_keel));
	// Of the lines between knobs, the nearest one: power distances let the large ones take more room
	float first = 99.0;
	float second = 99.0;
	vec3 found = vec3(0.0);
	for (int i = -1; i <= 1; i++) {
		float r = row + float(i);
		bool keel = r == 0.0;
		float wide = keel ? KEEL : 1.0;
		float mid_x = keel ? 0.0 : sign(r) * (half_keel + abs(r) - 0.5);
		float along = STEP;
		float shift = 0.5 * mod(abs(r), 2.0);
		float n = floor(p.y / along - shift);
		for (int j = -1; j <= 1; j++) {
			vec2 cell = vec2(r + 40.0, n + float(j)) + floor(seed * 100.0);
			vec2 off = mix(OFF.y, OFF.x, smoothstep(0.10, 0.28, (n + float(j)) * along * KNOB)) * (vec2(hash21(cell + 7.0), hash21(cell + 19.0)) - 0.5);
			vec2 mid = vec2(mid_x + off.x, (n + float(j) + 0.5 + shift + off.y) * along);
			float own = hash21(cell);
			float size = 0.5 * (1.0 + DIFFER * (hash21(cell + 31.0) - 0.5));
			vec2 d = (p - mid) / vec2(wide, 1.0);
			float power = dot(d, d) - size * size;
			if (power < first) {
				second = first;
				first = power;
				found = vec3(1.0 - length(d) / (1.12 * size), own, keel ? 1.0 : 0.0);
			} else {
				second = min(second, power);
			}
		}
	}
	// Knobs that touch keep a furrow between them
	found.x = min(found.x, 0.8 * (second - first));
	return found;
}

void fragment() {
	int part = int(UV2.x + 0.5);
	float marks = blotched(v_local) * mix(0.55, 1.0, fract(seed * 11.3));
	// Grey to sandy
	vec3 pale = mix(vec3(0.27, 0.26, 0.22), vec3(0.33, 0.26, 0.17), fract(seed * 5.1));
	vec3 dark = mix(vec3(0.030, 0.026, 0.022), vec3(0.055, 0.042, 0.028), fract(seed * 7.7));
	vec3 white = vec3(0.60, 0.56, 0.48);
	vec3 col;
	float rough = 0.75;
	float ao = 1.0;
	float bump_h = 0.0;
	if (part == TOP) {
		vec2 at = UV / KNOB;
		vec3 k = knob(at);
		float own = k.y;
		// Seen from afar they run together
		float near = 1.0 - smoothstep(0.35, 0.9, length(fwidth(v_local.xz)) / KNOB);
		// Each is a tuft of short blunt spines
		float tuft = noise3(vec3(at * 5.0, own * 9.0));
		float round_top = smoothstep(0.0, 0.40, k.x);
		float plate = mix(0.62, round_top * mix(0.75, 1.30, tuft), near);
		vec3 tint = mix(pale, dark, clamp(marks * 0.9 + (own - 0.5) * 0.25, 0.0, 1.0));
		// Darker in the middle of the body, and a little paler along the middle of an arm
		tint = mix(tint, dark, 0.45 * smoothstep(0.17, 0.03, UV.y));
		tint = mix(tint, white, 0.05 * k.z);
		col = mix(mix(dark, tint, 0.15) * 0.6, tint * mix(1.05, 1.65, own), clamp(plate, 0.0, 1.0));
		bump_h = near * round_top * mix(0.8, 1.5, own) * mix(0.7, 1.2, tuft);
		// The outermost row belongs to the edge
		float rim = smoothstep(0.016, 0.008, UV2.y - abs(UV.x)) * step(0.19, UV.y);
		float large = abs(fract(UV.y * EDGE_PLATES) - 0.5);
		vec3 edge = mix(white, dark, step(0.62, marks) * 0.75) * mix(1.0, 0.45, smoothstep(0.34, 0.48, large));
		col = mix(col, edge, rim);
		bump_h = mix(bump_h, 1.0 - smoothstep(0.2, 0.5, large), rim);
		// The sieve through which it takes in water, a pale button between two arms
		vec2 button = v_local.xz - 0.115 * vec2(sin(0.6283), cos(0.6283));
		col = mix(col, white, smoothstep(0.020, 0.015, length(button)));
		// A dusting of sand
		float dust = smoothstep(0.60, 0.74, 0.65 * noise3(v_local * 9.0 + seed * 50.0) + 0.35 * noise3(v_local * 34.0)) * hash21(floor(v_local.xz * 260.0));
		col = mix(col, vec3(0.55, 0.49, 0.38), 0.7 * dust);
	} else if (part == SIDE) {
		float large = abs(fract(UV.y * EDGE_PLATES) - 0.5);
		float two = abs(fract(UV.x * 2.0) - 0.5);
		float own = hash21(vec2(floor(UV.y * EDGE_PLATES), floor(UV.x * 2.0) + floor(seed * 100.0)));
		col = mix(white * mix(0.55, 0.95, own), dark, step(0.62, marks) * 0.6 * (1.0 - UV.x));
		// Rounded, one above the other
		float bead = length(vec2(large, two) * vec2(1.0, 0.9));
		col = mix(col, dark, 0.8 * smoothstep(0.36, 0.56, bead));
		bump_h = 1.0 - smoothstep(0.1, 0.55, bead);
		ao = mix(1.0, 0.55, UV.x);
	} else if (part == BELOW) {
		col = vec3(0.45, 0.38, 0.28);
		ao = 0.45;
	} else {
		col = white * mix(0.85, 1.12, UV2.y);
		ao = mix(0.65, 1.0, UV2.y);
	}
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(bump_h) + cross(wn, dpdx) * dFdy(bump_h);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.0060 * body_length, vec3(-0.8), vec3(0.8));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.35;
	EMISSION = col * ao * 0.02 * light_intensity;
}
