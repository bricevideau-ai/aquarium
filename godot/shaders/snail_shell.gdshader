shader_type spatial;
render_mode depth_draw_opaque, cull_disabled;

// Procedurally grown gastropod shell (reef_procgen::shell). UV = (position on the generating
// curve, growth from apex 0 to lip 1); UV2 = (sculpture relief 0..1, region: 0 outer, to 0.2 where it is
// newest, 0.5 lip, 1 inner wall). The pigment atlas holds `variants` individuals stacked vertically; each
// MultiMesh instance picks one with INSTANCE_CUSTOM.r and adds colour jitter (g) algal
// fouling (b) and coralline crust (a).

uniform sampler2D pigment_atlas : source_color, filter_linear_mipmap, repeat_enable;
uniform int variants = 4;
uniform bool nacreous_interior = true;
uniform float growth_lines_per_unit = 900.0;
uniform float apex_wear = 0.35;
// 1 for thin polished shells without beads and chalk
uniform float gloss : hint_range(0.0, 1.0) = 0.0;
// How white the lip of a full-grown shell is
uniform float white_lip : hint_range(0.0, 1.0) = 0.0;
uniform float fouling_strength : hint_range(0.0, 1.0) = 0.6;
// The cleanest an individual of this species is; an old shell of a dead snail is never clean
uniform float least_fouling : hint_range(0.0, 1.0) = 0.0;
// A flat ear is oldest at its rear: where that is along the animal, and the length of the shell (m); 0 for a spire
uniform vec2 rear = vec2(0.0);
// The colour form with ribs along the growth lines
uniform int ribbed = -1;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
global uniform float water_surface_y;

varying vec3 v_local;
varying vec3 v_world_pos;
varying vec3 v_world_up_n;
varying float v_variant;
varying float v_jitter;
varying float v_fouling;
varying float v_crust;

#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

float fbm3(vec3 p) {
	float s = 0.0;
	float a = 0.5;
	for (int i = 0; i < 4; i++) {
		s += a * noise3(p);
		p = p * 2.07 + vec3(5.1, 1.7, 9.3);
		a *= 0.5;
	}
	return s;
}

void vertex() {
	v_local = VERTEX;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_up_n = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_variant = INSTANCE_CUSTOM.r;
	v_jitter = INSTANCE_CUSTOM.g;
	v_fouling = INSTANCE_CUSTOM.b;
	v_crust = INSTANCE_CUSTOM.a;
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	float region = UV2.y;
	float relief = UV2.x;
	vec3 lp = v_local * 1000.0; // millimetres in shell space
	float nv = float(max(variants, 1));
	float vrow = clamp(UV.y, 0.002, 0.998);
	vec2 auv = vec2(UV.x, (floor(v_variant + 0.5) + vrow) / nv);
	vec4 pig = texture(pigment_atlas, auv);

	vec3 col;
	float rough;
	float bump_h;
	float polish = 1.0;
	if (region > 0.75) {
		// Inner wall: pearly nacre (trochids) or white porcelain (ceriths)
		vec3 base = nacreous_interior ? vec3(0.80, 0.80, 0.76) : vec3(0.82, 0.78, 0.70);
		col = base;
		if (nacreous_interior) {
			float ndv = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
			vec3 film = 0.5 + 0.5 * cos(6.2831 * (ndv * 1.6 + noise3(lp * 0.8) * 0.5 + vec3(0.0, 0.33, 0.67)));
			col = mix(base, base * (0.75 + 0.45 * film), 0.55);
		}
		rough = 0.18;
		bump_h = noise3(lp * 3.0) * 0.2;
	} else {
		col = pig.rgb;
		// Per-individual colour jitter (warmer/cooler, lighter/darker)
		col *= mix(vec3(0.92, 0.95, 1.02), vec3(1.06, 1.0, 0.92), v_jitter);
		// Beads and cords: pigment worn off the crests, slightly chalky
		float crest = smoothstep(0.55, 1.0, relief);
		col = mix(col, vec3(0.80, 0.76, 0.68), crest * 0.30 * (1.0 - gloss));
		// Fine commarginal growth lines and micro-grain of the calcite
		float gl = sin(UV.y * growth_lines_per_unit + noise3(lp * 2.0) * 3.0);
		float grain = noise3(lp * 14.0);
		bump_h = gl * mix(0.35, 0.10, gloss) + relief * 1.5 * (1.0 - gloss) + grain * mix(0.25, 0.05, gloss);
		col *= mix(0.90, 1.04, grain);
		if (int(v_variant + 0.5) == ribbed) {
			float rib = 0.5 + 0.5 * sin(UV.y * 190.0 + noise3(lp * 0.6) * 2.0);
			// Too fine to be seen from afar
			rib = mix(rib, 0.5, smoothstep(0.5, 1.5, fwidth(UV.y) * 190.0));
			col *= mix(0.62, 1.08, rib);
			bump_h += 0.7 * rib;
		}
		// Worn, pitted apex: periostracum and pigment lost, chalky with a pink tinge
		float apex = (1.0 - smoothstep(0.0, 0.22, UV.y)) * apex_wear * 2.0;
		float pits = smoothstep(0.55, 0.75, noise3(lp * 6.0));
		col = mix(col, mix(vec3(0.78, 0.70, 0.68), vec3(0.55, 0.50, 0.48), pits), clamp(apex, 0.0, 1.0));
		// Algal fouling as on tank-kept snails: brown-green film on up-facing surfaces
		float up = smoothstep(-0.1, 0.7, v_world_up_n.y);
		float film = smoothstep(0.45 - 0.2 * least_fouling, 0.75 - 0.2 * least_fouling, fbm3(lp * 0.55 + v_jitter * 17.0)) * up;
		float foul = fouling_strength * max(v_fouling, least_fouling);
		col = mix(col, mix(vec3(0.16, 0.18, 0.07), vec3(0.28, 0.24, 0.10), grain), film * foul * 0.75);
		// The newest shell is pale, and nothing grows on it yet
		float newest = region > 0.25 ? 0.0 : smoothstep(0.0, 0.2, region);
		foul *= 1.0 - newest;
		col = mix(col, vec3(0.80, 0.76, 0.58), 0.75 * newest);
		rough = mix(0.38, 0.70, film * foul) + (1.0 - smoothstep(0.0, 0.22, UV.y)) * 0.25;
		rough = mix(rough, 0.16, gloss * (1.0 - film * foul));
		// Coralline settles on shell that has been there long enough: a crust from the oldest part on with a ragged
		// edge, patches ahead of it, and none where the shell is new
		float age = rear.y > 0.0 ? (v_local.z - rear.x) / rear.y : UV.y;
		float ragged = fbm3(lp * 0.45 + v_jitter * 9.0 + 3.7) - 0.47 + 0.35 * (fbm3(lp * 1.9 + 8.1) - 0.47);
		float reaches = mix(-0.25, 0.80, v_crust) + 1.5 * ragged - age;
		float crust = smoothstep(0.0, 0.03, reaches) * smoothstep(0.02, 0.10, v_crust) * (1.0 - newest);
		if (crust > 0.0) {
			// Lilac to rose, paler at the growing edge, bleached spots and dark pores
			float patchy = noise3(lp * 0.55 + v_jitter * 5.0);
			vec3 lilac = mix(vec3(0.36, 0.19, 0.34), vec3(0.60, 0.20, 0.27), smoothstep(0.35, 0.75, patchy));
			float lumps = fbm3(lp * 2.6);
			lilac *= 0.55 + 0.95 * lumps;
			lilac = mix(lilac, vec3(0.62, 0.47, 0.57), 0.55 * (1.0 - smoothstep(0.02, 0.10, reaches)));
			lilac = mix(lilac, vec3(0.70, 0.58, 0.62), 0.5 * smoothstep(0.66, 0.78, noise3(lp * 3.1 + 2.0)));
			lilac *= 1.0 - 0.6 * smoothstep(0.70, 0.80, noise3(lp * 4.3 + 6.0));
			col = mix(col, lilac, crust);
			bump_h = mix(bump_h, 1.8 * lumps + 0.5 * grain + 0.6, crust);
			rough = mix(rough, 0.75, crust);
			polish *= 1.0 - crust;
		}
		if (region > 0.25) {
			// Lip edge: freshly secreted, pale and smooth
			col = mix(col, vec3(0.85, 0.82, 0.74), mix(0.6, 0.2, gloss));
			col = mix(col, vec3(0.84, 0.87, 0.88), white_lip);
			rough = 0.3;
		}
	}

	// Screen-space bump from the procedural height (growth lines, beads, grain)
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	float dhx = dFdx(bump_h);
	float dhy = dFdy(bump_h);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dhx + cross(wn, dpdx) * dhy;
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00006, vec3(-0.4), vec3(0.4));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}

	// Light Beer-Lambert water tint with distance and depth (sRGB pattern decoded already)
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	col = mix(col, vec3(0.015, 0.065, 0.13), tint);

	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	CLEARCOAT = polish * (region > 0.75 ? 0.6 : mix(0.15, 0.8, gloss));
	CLEARCOAT_ROUGHNESS = 0.25;
	EMISSION = col * 0.02 * light_intensity;
}
