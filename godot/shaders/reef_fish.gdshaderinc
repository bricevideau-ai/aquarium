// The fishes of reef_procgen::fish_plan, moved by the bones of reef_procgen::fish_rig. Channels are
// described in fish.rs: UV2.x = part, COLOR = (bone, second bone, weight of the second, jaw).
// The shader for the fins defines FINS (thin and see-through), the one for the body does not.

#include "res://shaders/fish_common.gdshaderinc"

// 1 yellow tang, 2 purple tang (reef_procgen::fish_rig::Shape)
uniform int species = 1;
// 1 in the colours it sleeps in
uniform float night = 0.0;
// Where the gill cover ends (body lengths from the snout), and between which heights it opens
uniform vec3 gill = vec3(0.335, -0.10, 0.17);

#include "res://shaders/tang_colours.gdshaderinc"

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
		float cover = smoothstep(gill.x - 0.10, gill.x - 0.01, s) * (1.0 - smoothstep(gill.x, gill.x + 0.008, s))
			* smoothstep(gill.y, gill.y + 0.04, VERTEX.y) * (1.0 - smoothstep(gill.z - 0.05, gill.z, VERTEX.y));
		p.x += sign(VERTEX.x) * cover * 0.0040 * breath;
	} else if (part == 2 || part == 3 || part == 4) {
		float up = part == 4 ? -1.0 : 1.0;
		float shut = (1.0 - fins) * UV.y * UV2.y;
		p.y -= up * 0.62 * shut;
		p.z -= 0.45 * shut;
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
	if (part == 1) {
		col = tang_eye(UV);
		rough = 0.06;
	} else {
		col = species == 1 ? yellow_tang_skin(s, y) : purple_tang_skin(s, y);
		tang_blade(s, y, col, rough);
		// Tiny rough scales give a velvety skin
		vec3 at = v_local * vec3(420.0, 330.0, 560.0);
		float fade = 1.0 - smoothstep(0.3, 1.2, length(fwidth(v_local)) * 420.0);
		vec3 grain = vec3(noise3(at), noise3(at + 17.0), noise3(at + 41.0)) - 0.5;
		col *= 1.0 + 0.16 * fade * grain.x;
		NORMAL = normalize(NORMAL + 0.10 * fade * grain);
		// Seams of the gill cover
		float edge = s - (gill.x - 4.0 * pow(y - 0.03, 2.0));
		float seam = line(edge - 0.003, 0.004) * smoothstep(gill.y, gill.y + 0.04, y) * (1.0 - smoothstep(gill.z - 0.05, gill.z, y));
		col *= 1.0 - 0.45 * seam;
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
	// Dorsal 5 + 24 rays, anal 3 + 20, tail 16, pectoral 15, pelvic 1 + 5
	float count = part == 3 ? 29.0 : part == 4 ? 23.0 : part == 5 ? 16.0 : part == 6 ? 15.0 : 6.0;
	float beam = abs(fract(u * count) - 0.5) * 2.0;
	// Rays fork towards the edge
	float forked = abs(fract(u * count * 2.0) - 0.5) * 2.0;
	float fine = fwidth(u * count);
	float ray = mix(1.0 - smoothstep(0.16, 0.44, beam), 1.0 - smoothstep(0.14, 0.50, 1.0 - forked), smoothstep(0.45, 0.8, h));
	ray = mix(ray, 0.35, smoothstep(0.3, 0.9, fine));
	vec4 fin = tang_fin(part, u, h, 0.40 - v_local.z, ray);
	ALBEDO = mix(fin.rgb, vec3(0.50, 0.42, 0.38), 0.6 * dead);
	ALPHA = fin.a;
	ROUGHNESS = 0.48;
	SPECULAR = 0.30;
	v_caustic = water_caustic_at(v_world_pos);
}
#endif
