shader_type spatial;
render_mode depth_draw_opaque, cull_disabled;

// Stony corals (reef_procgen::stony): the skin of a colony, or its polyps.
// Skin: COLOR.r = whether flesh still covers the skeleton here, UV = (closeness to a growing tip, light between the branches), UV2 = (crust, random).
// Polyps: UV = (part, place along it), UV2 = (angle, random per tentacle), INSTANCE_CUSTOM =
// (random, closeness to a growing tip, light, how far flesh has left it). Without flesh only the calice is drawn.
//
// Fluorescence: a green protein (peak 510-516 nm) in the polyps and the skin between them, a cyan
// one (490-501 nm) in the ends of the tentacles, and the deep red of the chlorophyll of the
// symbiotic algae (~680 nm), as measured on Stylophora. Seriatopora has only the cyan one, all over
// (484-487 nm); what Montipora has is assumed.

uniform bool is_polyp = false;
uniform vec3 anchor;
// Colour form: skin, polyp and tentacle tip in white light
uniform vec3 skin_color : source_color = vec3(0.80, 0.42, 0.62);
uniform vec3 polyp_color : source_color = vec3(0.50, 0.66, 0.42);
uniform vec3 point_color : source_color = vec3(0.85, 0.95, 0.80);
// Colour of the growing ends and of the rims of the tubes, and how much of it (Acropora)
uniform vec4 tip_color : source_color = vec4(1.0, 1.0, 1.0, 0.0);
// How much green, cyan protein it carries
uniform vec2 proteins = vec2(1.0, 1.0);
// Fluorescence of the skin between the polyps besides the green (linear RGB)
uniform vec3 skin_glow = vec3(0.0);
uniform float symbionts = 1.0;
uniform bool alive = true;
// Tubes that have no skin but under the polyps at their ends
uniform bool bare = false;
// Tentacles: 0 = drawn in, 1 = fully out
uniform float extended : hint_range(0.0, 1.0) = 0.45;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#define FLUORESCENT
#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

varying vec3 v_world_pos;
varying vec4 v_seat;
varying float v_skin;

// Light that the calice of a polyp without flesh leaves on `col`: its rim is worn pale, and between the six
// walls in the cup it is dark
float calice_light(vec2 uv, float turn) {
	if (uv.x < 0.5) {
		return 1.0 + 0.22 * smoothstep(0.75, 1.0, uv.y);
	}
	return mix(0.34, 0.16, uv.y) + 0.22 * smoothstep(0.55, 0.95, 0.5 + 0.5 * cos(turn * TAU * 6.0)) * (1.0 - uv.y);
}

// Skeleton that flesh has left: `old` from white to a lawn of algae with pink crusts
vec3 overgrown(vec3 lp, vec3 bone, float old) {
	float patchy = noise3(lp * 0.22);
	vec3 lawn = mix(vec3(0.36, 0.33, 0.20), vec3(0.27, 0.29, 0.13), noise3(lp * 0.8));
	vec3 pink = vec3(0.50, 0.27, 0.36) * (0.8 + 0.4 * noise3(lp * 1.7));
	vec3 col = mix(lawn, pink, smoothstep(0.52, 0.62, patchy));
	col = mix(bone * 0.9, col, old * (0.72 + 0.28 * noise3(lp * 0.6)));
	return col * (0.82 + 0.3 * noise3(lp * 3.0));
}

void vertex() {
	v_skin = is_polyp ? 1.0 - INSTANCE_CUSTOM.a : COLOR.r;
	if (is_polyp) {
		v_seat = vec4(INSTANCE_CUSTOM.rgb, 0.0);
		if (!alive || v_skin < 0.5) {
			if (UV.x > 1.5) {
				// No tentacles: nothing of them shows
				VERTEX = vec3(0.0, -1.0, 0.0);
			} else if (UV.x > 0.5) {
				// An empty cup, deep in a tube and shallow without one
				VERTEX.y = VERTEX.y < -0.2 ? VERTEX.y - 0.7 : 0.02;
			}
		} else if (UV.x > 1.5) {
			// Each polyp opens in its own time; tentacles wave a little
			float own = clamp(extended * (0.75 + 0.5 * v_seat.x), 0.05, 1.0);
			vec3 root = vec3(cos(UV2.x * TAU), 0.0, sin(UV2.x * TAU)) * 0.62;
			VERTEX = root + (VERTEX - root) * mix(0.30, 1.0, own);
			VERTEX.y -= 0.12 * (1.0 - own);
			float beat = TIME * 1.1 + v_seat.x * 40.0 + UV2.y * 9.0;
			VERTEX.xz += vec2(sin(beat), cos(beat * 0.83)) * 0.10 * own * UV.y * UV.y;
		}
	} else {
		v_seat = vec4(UV2.y, UV.x, UV.y, UV2.x);
	}
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (section_removed(anchor)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	vec3 lp = v_world_pos * 1000.0;
	float tip = v_seat.y;
	float open = v_seat.z;
	// Pigment of the symbiotic algae thins out towards the tips and when the coral bleaches
	float algae = clamp(symbionts, 0.0, 1.1) * (1.0 - 0.75 * tip);
	vec3 bone = vec3(0.78, 0.74, 0.68);
	vec3 col;
	vec3 glow = vec3(0.0);
	float bump_h = 0.0;
	float rough = 0.55;
	const vec3 GREEN = vec3(0.03, 1.0, 0.24);
	const vec3 CYAN = vec3(0.0, 0.62, 0.85);
	const vec3 RED = vec3(0.55, 0.0, 0.012);
	if (bare) {
		// White where flesh covered it until lately, lower down a lawn of algae and pink crusts;
		// fine ribs run along the tube
		float old = 1.0 - smoothstep(0.0, 0.5, tip);
		col = overgrown(lp, bone, alive ? old : 1.0);
		bump_h = noise3(lp * vec3(2.6, 0.7, 2.6));
		rough = 0.9;
	} else if (!alive) {
		// Bare skeleton, soon dusted with algae
		col = mix(vec3(0.62, 0.60, 0.53), vec3(0.24, 0.25, 0.14), 0.75 * noise3(lp * 0.35));
		col *= is_polyp ? calice_light(UV, UV2.x) : 1.0;
		bump_h = noise3(lp * 2.6);
		rough = 0.9;
	} else if (is_polyp) {
		int part = int(UV.x + 0.5);
		if (part == 0) {
			col = mix(skin_color, bone, 0.25 * tip + 0.08 * UV.y);
			col = mix(col, tip_color.rgb, tip_color.a * max(smoothstep(0.35, 1.0, tip), 0.8 * smoothstep(0.80, 1.0, UV.y)));
			glow = 0.10 * proteins.x * GREEN + 1.3 * skin_glow;
		} else if (part == 1) {
			// The disc: brown algae in the tissue, lines of the mesenteries, pale mouth
			float lines = 0.5 + 0.5 * cos(UV2.x * TAU * 12.0);
			col = mix(polyp_color, vec3(0.13, 0.085, 0.035), 0.55 * algae * (1.0 - UV.y * 0.6));
			col = mix(col, polyp_color * 1.2, 0.35 * lines);
			col *= mix(0.45, 1.0, UV.y);
			glow = (0.28 + 0.62 * lines * UV.y) * proteins.x * GREEN + 0.05 * algae * RED;
		} else {
			float point = smoothstep(0.72, 0.95, UV.y);
			col = mix(mix(polyp_color, vec3(0.20, 0.13, 0.06), 0.35 * algae), point_color, point);
			// Small batteries of stinging cells show as pale dots
			float dots = step(0.70, noise3(vec3(UV2.x * 90.0, UV.y * 13.0, UV2.y * 40.0)));
			col = mix(col, point_color, 0.35 * dots);
			glow = 0.16 * proteins.x * GREEN + (point + 0.20 * dots) * 0.55 * proteins.y * CYAN
				+ 0.03 * algae * RED;
			rough = 0.42;
		}
	} else {
		// Skin over a skeleton of tiny spines
		float grain = noise3(lp * 4.2);
		float patchy = noise3(lp * 0.55);
		bump_h = 0.7 * grain + 0.3 * noise3(lp * 9.0);
		col = mix(skin_color, skin_color * vec3(0.62, 0.50, 0.45), 0.5 * algae * patchy);
		// The growing end is pale: young tissue with few algae over white skeleton
		col = mix(col, mix(skin_color, bone, 0.30) * 0.95, 0.75 * smoothstep(0.10, 1.0, tip));
		col = mix(col, tip_color.rgb, tip_color.a * smoothstep(0.25, 1.0, tip));
		col *= 0.86 + 0.24 * grain;
		// A crust in the shade is duller; its rim grows and is pale
		col = mix(col, col * vec3(0.80, 0.72, 0.70), v_seat.w * 0.6);
		glow = (0.013 + 0.015 * grain) * (1.0 + 0.6 * tip) * proteins.x * GREEN + 0.05 * algae * RED
			+ (0.7 + 0.3 * grain) * skin_glow;
	}
	if (alive && !bare) {
		float bleached = 1.0 - smoothstep(0.10, 0.75, symbionts);
		col = mix(col, bone * 1.05, 0.88 * bleached);
		// Parts in the deep shade have lost their flesh
		col = mix(overgrown(lp, bone, 1.0) * (is_polyp ? calice_light(UV, UV2.x) : 1.0), col, v_skin);
		glow *= v_skin;
		rough = mix(0.9, rough, v_skin);
	}
	float ao = mix(0.22, 1.0, open);
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(bump_h) + cross(wn, dpdx) * dFdy(bump_h);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00007, vec3(-0.45), vec3(0.45));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	v_fluor = glow * mix(0.35, 1.0, open);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.35;
	SSS_STRENGTH = alive && !bare ? 0.12 * v_skin : 0.0;
	EMISSION = col * ao * 0.02 * light_intensity;
}
