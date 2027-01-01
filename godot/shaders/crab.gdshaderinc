// The emerald crab (reef_procgen::crab), moved by the bones of reef_procgen::crab_rig.
// UV2 = (part, place along the organ), COLOR = (bone, second bone, weight of the second); on the back
// UV = (height of the hump, 0 middle .. 1 edge .. 2 belly), on hairs UV.x = a random number.
// Shaders that define SHED draw the empty shell.

const int BONES = 31;

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[62];
// Length of the carapace (m)
uniform float body_length = 0.022;
uniform float seed = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#define LINE_SOFT 0.15
#include "res://shaders/bones.gdshaderinc"

const int BACK = 0;
const int EYE = 1;
const int LEG = 2;
const int HAIR = 3;
const int ARM = 4;
const int HAND = 5;
const int FINGER = 6;

varying vec3 v_world_pos;
// Place on the straight animal (lengths of the carapace)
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

// Colours of single crabs, linear, measured in photos of wild and kept ones: green, dark bottle green, olive, and the
// pale sea green of some
const vec3 GREENS[4] = {vec3(0.048, 0.088, 0.027), vec3(0.024, 0.052, 0.022), vec3(0.105, 0.125, 0.022), vec3(0.215, 0.310, 0.120)};
// The raised parts of the back, and the tips of the claws
const vec3 CRESTS[4] = {vec3(0.140, 0.210, 0.060), vec3(0.070, 0.125, 0.045), vec3(0.260, 0.280, 0.080), vec3(0.480, 0.540, 0.300)};

vec3 coat(int part, vec2 uv, float along, out float rough) {
	// Which of them, and a little lighter or darker
	float own = fract(seed * 7.31);
	int morph = int(own * 3.999);
	float shade = mix(0.85, 1.2, fract(seed * 23.7));
	vec3 green = GREENS[morph] * shade;
	vec3 crest = CRESTS[morph] * shade;
	float cloud = noise3(v_local * 7.0 + seed * 31.0);
	float fine = noise3(v_local * 38.0);
	green *= mix(0.78, 1.22, cloud) * mix(0.92, 1.08, fine);
	rough = 0.34;
	if (part == EYE) {
		rough = 0.10;
		return mix(vec3(0.30, 0.26, 0.10), vec3(0.006), smoothstep(0.62, 0.72, along));
	}
	if (part == BACK) {
		rough = 0.42;
		// Paler on the raised parts, most towards the rear and the sides
		float behind = smoothstep(0.30, 0.75, along + 0.35 * uv.y);
		vec3 c = mix(green, crest, smoothstep(0.35, 1.0, uv.x + 0.3 * (cloud - 0.5)) * mix(0.25, 0.85, behind));
		return mix(c, mix(crest, vec3(0.30, 0.27, 0.13), 0.5), smoothstep(1.1, 1.6, uv.y));
	}
	if (part == LEG) {
		// Green at the base, olive brown further out, amber claws at the ends
		rough = 0.70;
		vec3 olive = mix(vec3(0.105, 0.085, 0.028), 0.6 * crest, 0.45) * mix(0.75, 1.3, noise3(v_local * 19.0));
		vec3 c = mix(green, olive, smoothstep(0.25, 0.65, along));
		return mix(c, vec3(0.36, 0.17, 0.045), smoothstep(0.90, 0.97, along));
	}
	if (part == HAIR) {
		rough = 0.85;
		vec3 tan_hair = mix(vec3(0.150, 0.115, 0.045), vec3(0.34, 0.29, 0.16), 0.6 * uv.x + 0.4 * along);
		return mix(tan_hair, crest, 0.3);
	}
	if (part == ARM) {
		// The orange patch at the joint of the hand
		float joint = smoothstep(0.80, 0.95, along) * smoothstep(0.55, 0.75, noise3(v_local * 9.0));
		return mix(green, vec3(0.62, 0.13, 0.012), joint);
	}
	if (part == FINGER) {
		// Paler to the ends, which are white spoons
		vec3 c = mix(green, crest, smoothstep(0.1, 0.8, along));
		return mix(c, vec3(0.66, 0.65, 0.50), smoothstep(0.82, 0.92, along));
	}
	return green;
}

void fragment() {
	int part = int(UV2.x + 0.5);
	float rough;
	vec3 col = coat(part, UV, UV2.y, rough);
	// Dark in the furrows, under the edge and between the legs
	float ao = 1.0;
	if (part == BACK) {
		ao = mix(0.55, 1.0, smoothstep(0.0, 0.35, UV.x + smoothstep(0.7, 0.9, UV.y))) * mix(1.0, 0.45, smoothstep(1.0, 1.4, UV.y));
	} else if (part == HAIR) {
		ao = mix(0.55, 1.0, UV2.y);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
#ifdef SHED
	// A thin shell, drained of most of its colour
	float rim = 1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	col = mix(vec3(0.50, 0.42, 0.28), col, 0.45);
	ALPHA = clamp(0.45 + 0.5 * pow(rim, 2.0), 0.0, 0.92);
	rough = 0.35;
#endif
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	EMISSION = col * ao * 0.02 * light_intensity;
}
