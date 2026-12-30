shader_type spatial;
render_mode depth_draw_opaque;

// Long-spined urchin (reef_procgen::diadema). UV2 = (part, place along the organ); on a long spine UV = (angle
// around it, its radius) and COLOR = (its number, low and high byte, random number); on the test
// UV = (ray 0..5, angle from the top).

const int SPINES = 256;

// Way each long spine points (body frame) and its length, in test diameters
uniform vec4 spines[256];
uniform float seed = 0.0;
// How strongly the spines are banded: young ones are
uniform float banded = 0.0;
// How far the tube feet are out
uniform float feet = 1.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;
varying float v_long;

void vertex() {
	int part = int(UV2.x + 0.5);
	v_long = 0.0;
	if (part == 1) {
		int id = int(COLOR.r * 255.0 + 0.5) + 256 * int(COLOR.g * 255.0 + 0.5);
		vec4 s = spines[min(id, SPINES - 1)];
		vec3 a = normalize(cross(s.xyz, vec3(0.36, 0.80, 0.48)));
		vec3 out_way = a * cos(UV.x) + cross(s.xyz, a) * sin(UV.x);
		VERTEX += s.xyz * s.w * UV2.y + out_way * UV.y;
		NORMAL = out_way;
		v_long = s.w * UV2.y;
	} else if (part == 3) {
		// Tube feet feel about
		float phase = UV.x * 6.28 + seed * 17.0;
		vec3 sway = vec3(sin(TIME * (0.5 + UV.x) + phase), 0.3 * sin(TIME * 0.7 + phase * 2.0),
			cos(TIME * (0.4 + 0.8 * UV.x) + phase * 1.7));
		VERTEX += sway * 0.05 * UV2.y * UV2.y * feet;
	}
	v_local = VERTEX;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	int part = int(UV2.x + 0.5);
	float t = UV2.y;
	vec3 skin = mix(vec3(0.0045, 0.004, 0.007), vec3(0.010, 0.005, 0.014), seed);
	vec3 blue = vec3(0.02, 0.12, 0.75);
	vec3 col = skin;
	vec3 glow = vec3(0.0);
	float rough = 0.45;
	if (part == 0) {
		rough = 0.8;
		col = skin * mix(0.7, 1.6, noise3(v_local * 45.0));
		// One white spot between each two rays, and blue dots along their edges
		float ray = abs(fract(UV.x) - 0.5);
		float spot = length(vec2((fract(UV.x) - 0.5) * 1.2566 * sin(UV.y), UV.y - 0.62));
		col = mix(col, vec3(0.85, 0.88, 0.92), 1.0 - smoothstep(0.040, 0.055, spot));
		float row = 1.0 - smoothstep(0.018, 0.035, abs(ray - 0.17) * sin(UV.y) * 1.2566);
		float dots = smoothstep(0.55, 0.8, sin(UV.y * 62.0));
		float up = smoothstep(0.24, 0.30, UV.y) * (1.0 - smoothstep(0.85, 1.25, UV.y));
		glow = blue * row * dots * up;
		col = mix(col, blue, row * dots * up);
	} else if (part == 1) {
		// Black with a green or violet sheen; a young one's are banded
		col = mix(vec3(0.005, 0.010, 0.008), vec3(0.016, 0.006, 0.020), COLOR.b);
		float band = smoothstep(0.35, 0.55, abs(fract(v_long * 2.6 + COLOR.b) - 0.5) * 2.0);
		col = mix(col, vec3(0.42, 0.40, 0.42), band * banded * smoothstep(0.08, 0.25, t));
		rough = 0.30;
	} else if (part == 2) {
		col = mix(skin, vec3(0.020, 0.012, 0.030), UV.x);
	} else if (part == 3) {
		col = mix(skin * 1.5, vec3(0.055, 0.035, 0.050), smoothstep(0.1, 1.0, t));
		rough = 0.4;
	} else {
		// Purple-grey bubble, finely dotted; its opening is black in a bright orange ring
		float a = t * 3.14159;
		col = mix(vec3(0.035, 0.020, 0.060), vec3(0.16, 0.15, 0.22), 0.6 * smoothstep(0.62, 0.80, noise3(v_local * 420.0)));
		float ring = smoothstep(0.30, 0.36, a) * (1.0 - smoothstep(0.50, 0.60, a));
		col = mix(col, vec3(0.95, 0.30, 0.02), ring);
		col = mix(col, vec3(0.002), 1.0 - smoothstep(0.28, 0.34, a));
		rough = 0.3;
	}
	// Dark between the spines and under the test
	float ao = part == 1 || part == 2 ? mix(0.35, 1.0, smoothstep(0.0, 0.25, t)) : (part == 4 ? 1.0 : 0.8);
	ao *= mix(0.4, 1.0, smoothstep(0.0, 0.3, v_local.y));
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), 0.5 * tint);
	ROUGHNESS = rough;
	SPECULAR = 0.35;
	EMISSION = (col * 0.02 + glow * 0.25) * ao * light_intensity;
}
