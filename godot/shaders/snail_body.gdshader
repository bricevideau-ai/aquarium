shader_type spatial;
render_mode depth_draw_opaque;

// Soft body of the procedural snails (reef_procgen::snail). COLOR = base skin colour (linear),
// UV2.x = region (0 skin, 0.2 sole, 0.4 tentacle, 0.5 siphon, 0.6 eye, 0.8 operculum), UV2.y = dorsal-ness, or
// the place along a tentacle or siphon (0 root, 1 tip).

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
global uniform float water_surface_y;
uniform vec3 speckle_color : source_color = vec3(0.78, 0.74, 0.55);
uniform float speckle_amount = 0.6;
// How much individuals differ: brown, olive, pinkish and near-black animals of one species
uniform float colour_spread : hint_range(0.0, 1.0) = 0.0;

// Dark blotches run together over the skin, and dark rings across the snout and tentacles
uniform float blotches : hint_range(0.0, 1.0) = 0.0;
uniform vec3 blotch_color : source_color = vec3(0.16, 0.11, 0.07);
uniform float rings_on_head : hint_range(0.0, 1.0) = 0.0;

// Half the length of the foot (m), and how lively the animal moves
uniform float half_length = 0.012;
uniform float liveliness = 1.0;

// How each body lies on the ground (reef_godot::snaildrape): a row per instance, nine pairs of
// texels from tail to head with a point of the ground and its up direction, in the snail's frame
uniform sampler2D drape : filter_nearest, repeat_disable, hint_default_black;
uniform bool draped = false;

varying vec3 v_local;
varying vec3 v_world_pos;
varying float v_jitter;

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

#include "res://shaders/section_cut.gdshaderinc"

void vertex() {
	v_local = VERTEX;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_jitter = INSTANCE_CUSTOM.g;
	// The parts outside the shell are never still: the head searches from side to side and
	// stretches, the tail follows, tentacles feel about, and waves run along the edge of the foot
	float t = TIME + v_jitter * 90.0;
	float z = VERTEX.z / half_length;
	float edge = 1.0 - smoothstep(0.0, 0.10, VERTEX.y / half_length);
	bool feeler = (UV2.x > 0.3 && UV2.x < 0.45) || (UV2.x > 0.55 && UV2.x < 0.7);
	float ahead = max(z - 0.4, 0.0) / 0.6;
	float behind = max(-z - 0.4, 0.0) / 0.6;
	float search = sin(t * 0.9) * 0.65 + sin(t * 0.37 + 1.3) * 0.5;
	vec3 move = vec3(0.0);
	bool siphon = UV2.x > 0.45 && UV2.x < 0.55;
	if (siphon) {
		// It turns to where the smell comes from
		ahead = 0.0;
		move = vec3(sin(t * 0.8), 0.25 * sin(t * 0.5 + 1.0), 0.3 * sin(t * 0.63 + 2.0)) * 0.16 * UV2.y * UV2.y;
	} else if (feeler) {
		float out_there = UV2.y * UV2.y;
		float side = VERTEX.x > 0.0 ? 1.0 : 0.0;
		float reach = z > 0.55 ? 0.17 : 0.035;
		float own = t * (1.7 + 0.5 * side) + side * 2.1 + min(z, 0.55) * 7.0;
		move = vec3(sin(own), 0.7 * sin(own * 0.71 + 1.0), 0.5 * sin(own * 0.53 + 2.0)) * reach * out_there;
		ahead = min(ahead, 1.0);
	} else if (UV2.x < 0.3) {
		move.x += sign(VERTEX.x) * 0.022 * edge * sin(z * 11.0 + t * 3.2) * (1.0 - z * z);
	}
	move.x += 0.13 * search * ahead * ahead;
	move.z += 0.06 * sin(t * 0.61) * ahead;
	move.x += 0.08 * sin(t * 0.9 - 1.6) * behind * behind;
	VERTEX += move * half_length * liveliness;
	if (draped) {
		// A buried snail draws in and stretches its siphon up through the sand
		float deep = texelFetch(drape, ivec2(0, INSTANCE_ID), 0).a;
		if (siphon) {
			VERTEX.y += deep * smoothstep(0.0, 0.7, UV2.y);
		} else {
			VERTEX *= 1.0 - 0.6 * smoothstep(0.0, 0.012, deep);
		}
	}
	if (draped && !siphon) {
		float at = (VERTEX.z / half_length + 1.0) * 4.0;
		int i = int(clamp(floor(at), 0.0, 7.0));
		float f = clamp(at - float(i), 0.0, 1.0);
		vec3 a = texelFetch(drape, ivec2(2 * i, INSTANCE_ID), 0).xyz;
		vec3 b = texelFetch(drape, ivec2(2 * i + 2, INSTANCE_ID), 0).xyz;
		vec3 before = texelFetch(drape, ivec2(2 * max(i - 1, 0), INSTANCE_ID), 0).xyz;
		vec3 after = texelFetch(drape, ivec2(2 * min(i + 2, 8), INSTANCE_ID), 0).xyz;
		vec3 up = normalize(mix(texelFetch(drape, ivec2(2 * i + 1, INSTANCE_ID), 0).xyz,
				texelFetch(drape, ivec2(2 * i + 3, INSTANCE_ID), 0).xyz, f));
		vec3 fwd = mix(normalize(b - before), normalize(after - a), f);
		fwd = normalize(fwd - up * dot(fwd, up));
		vec3 right = cross(up, fwd);
		// What reaches out past the foot goes straight on
		float beyond = (at - float(i) - f) * 0.25 * half_length;
		VERTEX = mix(a, b, f) + right * VERTEX.x + up * VERTEX.y + fwd * beyond;
		NORMAL = normalize(right * NORMAL.x + up * NORMAL.y + fwd * NORMAL.z);
	}
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	float region = UV2.x;
	vec3 lp = v_local * 1000.0;
	vec3 col = COLOR.rgb;
	float rough = 0.48;
	float sss = 0.35;
	float bump_h = 0.0;
	if (region < 0.1 || (region > 0.3 && region < 0.55)) {
		// Skin: mottled, with pale speckles and a fine wrinkled texture
		float mott = noise3(lp * 0.9 + v_jitter * 11.0);
		float morph = fract(v_jitter * 7.3);
		vec3 tint = morph < 0.4 ? vec3(1.0) : morph < 0.65 ? vec3(0.75, 1.15, 0.7) : morph < 0.85 ? vec3(1.6, 0.95, 0.95) : vec3(0.35);
		col *= mix(vec3(1.0), tint, colour_spread);
		// Blotches run together into a marbled skin
		float marble = smoothstep(0.35, 0.65, noise3(lp * 0.55 + 3.0 + v_jitter * 23.0) * 0.6 + noise3(lp * 1.7) * 0.4);
		col *= mix(1.0, mix(0.45, 1.9, marble), colour_spread);
		col *= mix(0.65, 1.35, mott);
		float patchy = noise3(lp * 0.75 + 5.0 + v_jitter * 31.0) * 0.65 + noise3(lp * 2.3) * 0.35;
		col = mix(col, blotch_color * blotch_color, blotches * smoothstep(0.46, 0.60, patchy));
		float snout = smoothstep(0.85, 1.05, lp.z / (half_length * 1000.0)) * step(region, 0.1);
		float lines = smoothstep(0.35, 0.65, 0.5 + 0.5 * sin(lp.z * 9.0 + 2.0 * noise3(lp * 1.5)));
		col *= mix(1.0, 0.30 + 0.70 * lines, rings_on_head * snout * UV2.y);
		float spk = smoothstep(0.83, 0.90, noise3(lp * 3.2 + 7.0));
		col = mix(col, speckle_color * 0.6, spk * speckle_amount * UV2.y);
		if (region > 0.3 && region < 0.45) {
			// Banded tentacles
			col *= mix(0.75, 1.2, smoothstep(0.3, 0.7, abs(fract(UV2.y * 5.0) - 0.5) * 2.0));
		}
		bump_h = noise3(lp * 5.0) * 0.6 + noise3(lp * 13.0) * 0.3;
	} else if (region < 0.3) {
		// Sole: smooth, pale, slightly translucent
		sss = 0.6;
		rough = 0.45;
		bump_h = noise3(lp * 6.0) * 0.2;
	} else if (region < 0.7) {
		// Eye: glossy black
		col = vec3(0.004);
		rough = 0.08;
		sss = 0.0;
	} else {
		// Corneous operculum: amber-brown with concentric growth rings
		float rings = sin(UV.y * 110.0) * 0.5 + 0.5;
		col *= mix(0.75, 1.25, rings);
		rough = 0.25;
		sss = 0.15;
		bump_h = rings * 0.4;
	}
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	float dhx = dFdx(bump_h);
	float dhy = dFdy(bump_h);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dhx + cross(wn, dpdx) * dhy;
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00004, vec3(-0.4), vec3(0.4));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	col = mix(col, vec3(0.015, 0.065, 0.13), tint);
	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	CLEARCOAT = 0.15;
	CLEARCOAT_ROUGHNESS = 0.3;
	SSS_STRENGTH = sss;
	EMISSION = col * 0.02 * light_intensity;
}
