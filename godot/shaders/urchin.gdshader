shader_type spatial;
render_mode depth_draw_opaque;

// Collector urchin (reef_procgen::urchin). UV2 = (part, place along the organ), UV = (random
// number of the organ, height), COLOR = direction it points, alpha = bare lane.
// INSTANCE_CUSTOM = (0 white spines .. 1 all orange, random number, spine length, how far the
// tube feet reach out).

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;
varying float v_orange;
varying float v_id;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
	               mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
	           mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
	               mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	int part = int(UV2.x + 0.5);
	v_orange = INSTANCE_CUSTOM.r;
	v_id = INSTANCE_CUSTOM.g;
	if (part > 0) {
		vec3 dir = COLOR.rgb * 2.0 - 1.0;
		float t = UV2.y;
		float full = part == 1 ? 0.125 : 0.18;
		float stretch = part == 1 ? INSTANCE_CUSTOM.b
			: INSTANCE_CUSTOM.a * (0.75 + 0.25 * sin(TIME * (0.25 + 0.3 * UV.x) + UV.x * 40.0));
		// Under the test they are as long as the gap to the ground
		stretch = mix(stretch, min(stretch, 1.0), step(dir.y, -0.05));
		VERTEX += dir * full * t * (stretch - 1.0);
		// Spines pivot a little on their joints, tube feet wave and search
		float phase = UV.x * 6.28 + v_id * 17.0;
		float swing = part == 1 ? 0.010 : 0.045 * t;
		vec3 sway = vec3(
			sin(TIME * (0.5 + UV.x) + phase), 0.4 * sin(TIME * 0.7 + phase * 2.0),
			cos(TIME * (0.4 + 0.8 * UV.x) + phase * 1.7));
		VERTEX += (sway - dir * dot(sway, dir)) * swing * t;
		VERTEX.y = max(VERTEX.y, 0.002);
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
	vec3 skin = mix(vec3(0.012, 0.007, 0.022), vec3(0.030, 0.010, 0.020), v_id);
	vec3 orange = vec3(0.56, 0.16, 0.022);
	vec3 white = vec3(0.60, 0.56, 0.50);
	vec3 col;
	float rough = 0.6;
	float sss = 0.1;
	float ao = 1.0;
	if (part == 0) {
		// Dark skin with tiny stalked pincers: purple dots, thicker in the bare lanes
		float dots = smoothstep(0.60, 0.80, noise3(v_local * 150.0));
		col = skin * mix(0.6, 1.4, noise3(v_local * 40.0));
		col = mix(col, vec3(0.10, 0.055, 0.13), dots * mix(0.35, 0.8, COLOR.a));
		ao = 0.65;
	} else if (part == 1) {
		// White spines, orange from the tip down in orange animals
		float edge = 1.05 - 1.25 * v_orange + 0.25 * (UV.x - 0.5);
		col = mix(white, orange, smoothstep(edge - 0.15, edge + 0.15, t) * step(0.02, v_orange));
		col *= mix(0.80, 1.08, fract(UV.x * 13.7));
		// Seated in dark skin
		col = mix(skin * 2.0, col, smoothstep(0.02, 0.20, t));
		ao = mix(0.35, 1.0, smoothstep(0.0, 0.7, t));
		rough = 0.5;
		sss = 0.25;
	} else {
		// Tube feet: dark at the base, pale and translucent, with a white sucker
		col = mix(vec3(0.05, 0.02, 0.03), vec3(0.42, 0.34, 0.30), smoothstep(0.0, 0.45, t));
		col = mix(col, vec3(0.62, 0.58, 0.52), step(0.94, t));
		rough = 0.35;
		sss = 0.6;
	}
	// The side towards the ground sees little light
	ao *= mix(0.35, 1.0, smoothstep(0.0, 0.30, v_local.y));
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.4;
	SSS_STRENGTH = sss;
	EMISSION = col * ao * 0.02 * light_intensity;
}
