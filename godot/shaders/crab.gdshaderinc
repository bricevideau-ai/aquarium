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
	v_world_pos = VERTEX;
	if (section_removed(bones[1].xyz)) {
		VERTEX = bones[1].xyz;
	}
}

vec3 coat(int part, vec2 uv, float along, out float rough) {
	// From dark bottle green to the brighter green of some, by eye from photos of wild ones
	vec3 dark = mix(vec3(0.005, 0.015, 0.004), vec3(0.011, 0.019, 0.004), seed);
	vec3 bright = mix(vec3(0.018, 0.052, 0.011), vec3(0.046, 0.072, 0.012), seed);
	vec3 cream = vec3(0.27, 0.29, 0.14);
	float cloud = noise3(v_local * 7.0 + seed * 31.0);
	rough = 0.24;
	if (part == EYE) {
		rough = 0.10;
		return mix(vec3(0.30, 0.26, 0.10), vec3(0.006), smoothstep(0.62, 0.72, along));
	}
	if (part == BACK) {
		vec3 c = mix(dark, bright, smoothstep(0.1, 0.9, uv.x) * mix(0.5, 1.0, cloud));
		// Pale scribbles along the furrows, strongest in the middle and at the front
		float vein = 1.0 - smoothstep(0.015, 0.075, abs(noise3(v_local * 13.0 + seed * 17.0) - 0.5));
		float where = smoothstep(0.35, 0.65, noise3(v_local * 4.0 - seed * 9.0)) * (1.0 - smoothstep(0.75, 1.0, uv.y));
		c = mix(c, cream, vein * where * 0.6);
		return mix(c, vec3(0.22, 0.24, 0.12), smoothstep(1.1, 1.6, uv.y));
	}
	if (part == LEG) {
		// Brownish, and grown over
		rough = 0.75;
		vec3 c = mix(vec3(0.045, 0.036, 0.016), vec3(0.14, 0.105, 0.055), noise3(v_local * 19.0));
		return mix(c, bright, 0.25 * (1.0 - along));
	}
	if (part == HAIR) {
		rough = 0.85;
		return mix(vec3(0.075, 0.052, 0.024), vec3(0.25, 0.19, 0.11), 0.6 * uv.x + 0.4 * along);
	}
	vec3 c = mix(dark, bright, 0.35 + 0.65 * cloud);
	if (part == ARM) {
		// The orange patch at the joint of the hand
		float joint = smoothstep(0.80, 0.95, along) * smoothstep(0.55, 0.75, noise3(v_local * 9.0));
		return mix(c, vec3(0.62, 0.13, 0.012), joint);
	}
	if (part == FINGER) {
		// White spoons
		return mix(c, vec3(0.80, 0.80, 0.70), smoothstep(0.62, 0.78, along));
	}
	return c;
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
