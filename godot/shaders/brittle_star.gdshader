shader_type spatial;
render_mode depth_draw_opaque;

// The brittle star Ophiocoma echinata and the serpent star Ophiolepis superba (reef_procgen::brittle_star), moved by
// the bones of reef_procgen::brittle_star_rig. UV2 = (part, place along the arm or spine), COLOR = (bone, second bone, weight of
// the second); on the disk UV = (angle from the nearest arm 0..1, 0 middle of the back .. 2 middle of the belly), on
// arms UV = (joints from the disk, 0 back .. 1 underside), on spines UV.x = place along the arm.

const int BONES = 71;

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[142];
// Width of the disk (m)
uniform float body_length = 0.018;
uniform float seed = 0.0;
uniform bool serpent = false;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#define LINE_SOFT 0.15
#include "res://shaders/bones.gdshaderinc"

const int DISK = 0;
const int ARM = 1;
const int SPINE = 2;

varying vec3 v_world_pos;
// Place on the straight animal (widths of the disk)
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

// Pale bands across the arms, which about half of the animals have
float banded(float s) {
	float has = smoothstep(0.45, 0.65, fract(seed * 7.3));
	// Ragged, no two alike
	float wave = sin(s * 6.2832 * mix(5.0, 8.0, fract(seed * 3.7)) + seed * 40.0 + 3.0 * noise3(v_local * 1.7 + seed * 9.0));
	return has * smoothstep(0.2, 0.5, wave);
}

// Share of black in the bands across a serpent star's arm at `s`
float ringed(float s, float across) {
	// Closer together towards the tip, and wide to the eye from above
	float at = pow(s, 0.88) * mix(5.6, 6.6, fract(seed * 7.3)) + 0.25 * fract(seed * 3.1);
	float from_mid = abs(fract(at) - 0.5) + 0.04 * (noise3(v_local * 9.0 + seed * 9.0) - 0.5);
	return smoothstep(0.215, 0.185, from_mid) * smoothstep(0.90, 0.75, across) * step(s, 0.95);
}

// Colours by eye, from photos of wild ones and one from the project owner
void serpent_look(int part, vec2 uv, float along, out vec3 col, out float rough, out float ao) {
	vec3 tan_ = mix(vec3(0.27, 0.150, 0.092), vec3(0.42, 0.32, 0.22), fract(seed * 5.1));
	vec3 black = mix(vec3(0.010, 0.008, 0.008), vec3(0.035, 0.012, 0.012), fract(seed * 9.7));
	float grain = noise3(v_local * 26.0 + seed * 20.0);
	col = tan_ * mix(0.78, 1.18, grain);
	rough = 0.6;
	ao = 1.0;
	if (part == DISK) {
		// Scales, large ones over the arms
		vec2 cell = vec2(uv.x * 4.0, uv.y * 6.0);
		cell.x += 0.5 * mod(floor(cell.y), 2.0);
		vec2 q = abs(fract(cell) - 0.5);
		col *= mix(1.0, 0.72, smoothstep(0.38, 0.5, max(q.x, q.y)) * step(0.3, uv.y));
		// A black star with its points between the arms, around a pale middle
		float wobble = 0.08 * (noise3(v_local * 9.0 + seed * 13.0) - 0.5);
		float a = uv.x * PI / 5.0;
		vec2 petal = (uv.y * vec2(cos(a), sin(a)) - vec2(0.96, 0.0)) / vec2(0.50, 0.45);
		float star = smoothstep(0.97, 1.03, length(petal) + wobble) * step(uv.y, 1.0);
		float hole = fract(seed * 13.7) < 0.7 ? smoothstep(0.25, 0.28, uv.y + wobble) : 1.0;
		col = mix(col, black, star * hole);
		ao = mix(1.0, 0.45, smoothstep(1.0, 1.4, uv.y));
	} else if (part == ARM) {
		// Broad plates across the back of the arm, paler at their ends
		float joint = fract(uv.x);
		col = mix(col, tan_ * 1.3, 0.35 * smoothstep(0.55, 0.95, joint));
		col = mix(col, vec3(0.45, 0.38, 0.29), smoothstep(0.60, 0.85, uv.y));
		col = mix(col, black * mix(0.7, 1.6, grain), ringed(along, uv.y));
		ao = mix(0.55, 1.0, smoothstep(0.0, 0.2, joint));
	} else {
		col = mix(tan_ * 1.35, black * 1.5, ringed(uv.x, 0.5));
		ao = mix(0.6, 1.0, along);
	}
}

void fragment() {
	int part = int(UV2.x + 0.5);
	// Black to red-brown, by eye from photos of wild ones
	vec3 dark = mix(vec3(0.007, 0.0055, 0.005), vec3(0.021, 0.0085, 0.006), smoothstep(0.3, 1.0, fract(seed * 5.1)));
	vec3 pale = vec3(0.13, 0.105, 0.078);
	float grain = noise3(v_local * 30.0 + seed * 20.0);
	vec3 col = dark * mix(0.7, 1.5, grain);
	float rough = 0.55;
	float ao = 1.0;
	if (part == DISK) {
		// Faint spokes and a fine grain of scales
		float spoke = smoothstep(0.30, 0.0, abs(abs(UV.x) - 0.5)) * smoothstep(0.35, 0.8, UV.y);
		col = mix(col, pale, 0.14 * spoke * grain);
		ao = mix(1.0, 0.45, smoothstep(1.0, 1.4, UV.y));
		rough = 0.45;
	} else if (part == ARM) {
		col = mix(col, pale * mix(0.6, 1.1, grain), 0.75 * banded(UV2.y));
		// A dark seam between the plates; the underside is paler
		ao = mix(0.45, 1.0, smoothstep(0.0, 0.25, fract(UV.x)));
		col = mix(col, pale, 0.35 * smoothstep(0.65, 0.95, UV.y));
	} else {
		col = mix(col * 1.3, pale * mix(0.6, 1.1, grain), 0.75 * banded(UV.x));
		// Paler ends
		col = mix(col, pale, 0.4 * smoothstep(0.5, 1.0, UV2.y));
		ao = mix(0.5, 1.0, UV2.y);
	}
	if (serpent) {
		serpent_look(part, UV, UV2.y, col, rough, ao);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	EMISSION = col * ao * 0.02 * light_intensity;
}
