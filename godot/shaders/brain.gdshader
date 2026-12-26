shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Favites, a brain coral whose polyps share their walls (mesh: reef_procgen::brain). UV.x is 4 on the skin
// of the dome below, which shows only at the foot, and 5 + 0.9 times the way from the mouth to the wall
// on the flesh. UV2 = (turn, distance from the mouth (mm)), COLOR = (random, whether it has no neighbour there).
#define OWN_VERTEX
#include "res://shaders/mat_coral.gdshaderinc"

// Walls, bowls, middle around the mouth and ribs, in white light
uniform vec3 wall_color : source_color = vec3(0.40, 0.20, 0.42);
uniform vec3 bowl_color : source_color = vec3(0.30, 0.15, 0.36);
uniform vec3 mouth_color : source_color = vec3(0.22, 0.86, 0.22);
uniform vec3 rib_color : source_color = vec3(0.62, 0.44, 0.66);
// What their proteins give off
uniform vec3 wall_glow = vec3(0.0);
uniform vec3 mouth_glow = vec3(0.0);

const float RIBS = 34.0;

varying vec4 v_own;

void vertex() {
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 n = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_own = COLOR;
	// Full flesh stands higher over the skeleton
	// The skin of the dome is lumpier than the flesh, and must not come through it
	w += n * (UV.x > 4.5 ? 0.0006 * (ease - 1.0) : -0.0040);
	v_world_pos = w;
	if (section_removed(anchor)) {
		w = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(w, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

void fragment() {
	float algae = clamp(health.x, 0.0, 1.1);
	const vec3 BROWN = vec3(0.15, 0.085, 0.035);
	vec3 lp = v_world_pos * 1000.0;
	float grain = noise3(lp * 2.2);
	float patchy = noise3(lp * 0.16);
	vec3 col;
	vec3 glow;
	float ao = 1.0;
	float thin = 0.25;
	if (UV.x < 4.5) {
		col = mix(wall_color, BROWN, 0.5) * (0.5 + 0.4 * grain);
		glow = vec3(0.0);
		ao = 0.6 * UV.y;
		thin = 0.0;
	} else {
		float s = (UV.x - 5.0) / 0.9;
		float mm = UV2.y;
		// Ribs run from the mouth over the wall, every other one weaker; those too fine to see fade out
		float a = UV2.x * RIBS;
		float seen = 1.0 - smoothstep(0.25, 0.7, fwidth(a));
		float rib = 0.5 + 0.5 * cos(TAU * a);
		rib *= 0.72 + 0.28 * cos(PI * floor(a + 0.5));
		float on = smoothstep(1.6, 2.8, mm);
		rib = mix(0.45, rib, seen) * on;
		float eye = 1.0 - smoothstep(1.3, 2.5, mm + 0.9 * (noise3(lp * 0.9) - 0.5));
		float mouth = 1.0 - smoothstep(0.25, 0.75, mm);
		col = mix(bowl_color, wall_color, smoothstep(0.35, 0.85, s)) * (0.80 + 0.30 * patchy + 0.12 * grain);
		col = mix(col, BROWN, 0.22 * algae * (1.0 - eye));
		col = mix(col * mix(1.0, 0.80, on), rib_color * (0.75 + 0.35 * patchy), 0.40 * rib);
		col = mix(col, mouth_color * (0.80 + 0.3 * grain), eye);
		col *= 1.0 - 0.75 * mouth;
		glow = mix(wall_glow * (0.5 + 0.8 * rib), mouth_glow, eye) * (1.0 - 0.8 * mouth);
		ao = mix(0.62, 1.0, smoothstep(0.25, 0.95, s)) + 0.20 * eye;
		ao *= mix(1.0, 0.86 + 0.14 * rib / 0.9, on * seen);

		vec3 dpdx = dFdx(v_world_pos);
		vec3 dpdy = dFdy(v_world_pos);
		vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
		vec3 sg = cross(dpdy, wn) * dFdx(rib) + cross(wn, dpdx) * dFdy(rib);
		float det = dot(dpdx, cross(dpdy, wn));
		if (abs(det) > 1e-16) {
			vec3 g = clamp(sg / det * 0.00010, vec3(-0.7), vec3(0.7));
			NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
		}
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.74, 0.70, 0.63), 0.75 * bleached);
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = 0.42;
	SPECULAR = 0.3;
	BACKLIGHT = thin * col;
	v_glow = (glow + 0.5 * algae * vec3(0.018, 0.0, 0.0004)) * mix(0.4, 1.0, ao);
	EMISSION = col * ao * 0.02 * light_intensity;
}
