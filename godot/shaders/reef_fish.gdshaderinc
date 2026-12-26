// The fishes of reef_procgen::fish_plan, moved by the bones of reef_procgen::fish_rig. Channels are
// described in fish.rs: UV2.x = part, COLOR = (bone, second bone, weight of the second, jaw).
// The shader for the fins defines FINS (thin and see-through), the one for the body does not.

#include "res://shaders/fish_common.gdshaderinc"

// 1 yellow tang, 2 purple tang, 3 clownfish, 4 anthias, 5 cardinalfish, 6 wrasse (reef_procgen::fish_rig::Shape)
uniform int species = 1;
// 1 for the largest of a group
uniform float leads = 0.0;
// 1 in the colours it sleeps in
uniform float night = 0.0;

#include "res://shaders/tang_colours.gdshaderinc"
#include "res://shaders/clownfish_colours.gdshaderinc"
#include "res://shaders/anthias_colours.gdshaderinc"
#include "res://shaders/cardinalfish_colours.gdshaderinc"
#include "res://shaders/wrasse_colours.gdshaderinc"

vec3 skin(float s, float y) {
	switch (species) {
		case 1: return yellow_tang_skin(s, y);
		case 2: return purple_tang_skin(s, y);
		case 3: return clown_skin(s, y);
		case 4: return anthias_skin(s, y);
		case 5: return cardinal_skin(s, y);
	}
	return wrasse_skin(s, y);
}

vec3 eye(vec2 at) {
	switch (species) {
		case 3: return clown_eye(at);
		case 4: return anthias_eye(at);
		case 5: return cardinal_eye(at);
		case 6: return wrasse_eye(at);
	}
	return tang_eye(at);
}

// Colour and cover of a fin; `ray` is 1 on a ray.
vec4 fin_colour(int part, float u, float h, float s, float y, float ray) {
	switch (species) {
		case 3: return clown_fin(part, u, h, s, y, ray);
		case 4: return anthias_fin(part, u, h, s, y, ray);
		case 5: return cardinal_fin(part, u, h, s, y, ray);
		case 6: return wrasse_fin(part, u, h, s, y, ray);
	}
	return tang_fin(part, u, h, s, ray);
}

// Spines and rays of the dorsal, anal, tail and pectoral fins
vec4 ray_counts() {
	switch (species) {
		case 3: return vec4(25.0, 14.0, 15.0, 17.0);
		case 4: return vec4(26.0, 10.0, 17.0, 17.0);
		case 5: return vec4(15.0, 15.0, 17.0, 14.0);
		case 6: return vec4(21.0, 12.0, 13.0, 14.0);
	}
	return vec4(29.0, 23.0, 16.0, 15.0);
}

// Where the gill cover ends (body lengths from the snout), and between which heights it opens
// (`reef_procgen::fish_plan::Plan::gill`)
vec3 gill_cover() {
	switch (species) {
		case 3: return vec3(0.262, -0.12, 0.10);
		case 4: return vec3(0.235, -0.10, 0.09);
		case 5: return vec3(0.195, -0.10, 0.09);
		case 6: return vec3(0.270, -0.09, 0.08);
	}
	return vec3(0.335, -0.10, 0.17);
}

void vertex() {
	int part = int(UV2.x + 0.5);
	int a = int(COLOR.r * 255.0 + 0.5);
	int b = int(COLOR.g * 255.0 + 0.5);
	float w = COLOR.b;
	v_local = VERTEX;
	vec3 p = VERTEX;
	if (part == 0) {
		// The lower jaw swings down, the gill covers lift
		p += COLOR.a * gape * vec3(0.0, -0.012, 0.004);
		float s = 0.40 - VERTEX.z;
		vec3 gill = gill_cover();
		float cover = smoothstep(gill.x - 0.10, gill.x - 0.01, s) * (1.0 - smoothstep(gill.x, gill.x + 0.008, s))
			* smoothstep(gill.y, gill.y + 0.04, VERTEX.y) * (1.0 - smoothstep(gill.z - 0.05, gill.z, VERTEX.y));
		p.x += sign(VERTEX.x) * cover * 0.0040 * breath;
	} else if (part == 2 || part == 3 || part == 4) {
		float up = part == 4 ? -1.0 : 1.0;
		float shut = (1.0 - fins) * UV.y * UV2.y;
		p.y -= up * 0.62 * shut;
		p.z -= 0.45 * shut;
		if (species == 4 && part == 3) {
			// The long third spine of the male anthias
			float spine = leads * smoothstep(0.55, 1.0, UV.y) * exp(-pow((UV.x - 0.135) / 0.014, 2.0));
			p += spine * mix(0.4, 1.0, fins) * vec3(0.0, 0.14, -0.060);
		}
		p.x += UV.y * UV.y * UV2.y * ripple.y * 0.9 * sin(ripple.x - 9.0 * UV.x + (part == 4 ? 1.3 : 0.0));
	} else if (part == 5) {
		p.y *= mix(1.0, mix(0.62, 1.0, fins), UV.y);
		p.x += UV.y * UV.y * ripple.y * 0.05 * sin(ripple.x + 5.0 * UV.x);
	}
	place(p, a, b, w, VERTEX, NORMAL);
	v_world_pos = VERTEX;
	if (section_removed(bones[1].xyz)) {
		VERTEX = bones[1].xyz;
	}
}

#ifndef FINS
void fragment() {
	int part = int(UV2.x + 0.5);
	float s = UV.x;
	float y = v_local.y;
	vec3 col;
	float rough = 0.46;
	vec3 gill = gill_cover();
	if (part == 1) {
		col = eye(UV);
		rough = 0.06;
	} else {
		col = skin(s, y);
		if (species < 3) {
			tang_blade(s, y, col, rough);
		}
		// Tiny rough scales give a velvety skin
		vec3 at = v_local * vec3(420.0, 330.0, 560.0);
		float fade = 1.0 - smoothstep(0.3, 1.2, length(fwidth(v_local)) * 420.0);
		vec3 grain = vec3(noise3(at), noise3(at + 17.0), noise3(at + 41.0)) - 0.5;
		col *= 1.0 + 0.16 * fade * grain.x;
		NORMAL = normalize(NORMAL + 0.10 * fade * grain);
		// Seams of the gill cover
		float edge = s - (gill.x - 4.0 * pow(y - 0.03, 2.0));
		float seam = line(edge - 0.003, 0.004) * smoothstep(gill.y, gill.y + 0.04, y) * (1.0 - smoothstep(gill.z - 0.05, gill.z, y));
		col *= 1.0 - (species == 3 ? 0.18 : species < 3 ? 0.45 : 0.25) * seam;
	}
	col = mix(col, vec3(0.62, 0.58, 0.54) * mix(0.6, 1.0, dot(col, vec3(0.33))), 0.75 * dead);
	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = part == 1 ? 0.6 : 0.32;
	v_caustic = water_caustic_at(v_world_pos);
}
#else
void fragment() {
	int part = int(UV2.x + 0.5);
	float u = UV.x;
	float h = UV.y;
	vec4 rays = ray_counts();
	float count = part == 3 ? rays.x : part == 4 ? rays.y : part == 5 ? rays.z : part == 6 ? rays.w : 6.0;
	float beam = abs(fract(u * count) - 0.5) * 2.0;
	// Rays fork towards the edge
	float forked = abs(fract(u * count * 2.0) - 0.5) * 2.0;
	float fine = fwidth(u * count);
	float ray = mix(1.0 - smoothstep(0.16, 0.44, beam), 1.0 - smoothstep(0.14, 0.50, 1.0 - forked), smoothstep(0.45, 0.8, h));
	ray = mix(ray, 0.35, smoothstep(0.3, 0.9, fine));
	float s = 0.40 - v_local.z;
	vec4 fin = fin_colour(part, u, h, s, v_local.y, ray);
	ALBEDO = mix(fin.rgb, vec3(0.50, 0.42, 0.38), 0.6 * dead);
	ALPHA = fin.a;
	ROUGHNESS = 0.48;
	SPECULAR = 0.30;
	v_caustic = water_caustic_at(v_world_pos);
}
#endif
