shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Pulsing Xenia: a stalk under a crown of polyps that open and close. The beat follows Samson et al.
// 2019 (J. Exp. Biol. 222): the tentacles close in 28% of a beat with the tips trailing, open again
// in 43% and then rest wide open. Each polyp keeps its own time. How far it leans is set by eye.
#define PULSES
#define STALK_LEAN vec2(0.90, 0.055)
#define POLYP_LEAN vec2(1.15, 0.045)
#define ARM_LEAN vec2(1.00, 0.040)
#define ARM_SPREAD vec2(1.22, 1.75)
#define BODY_MM 11.0
#define TENTACLE_MM 6.0
#define DISC_MM 1.12
#include "res://shaders/mat_coral.gdshaderinc"

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 pale = vec3(0.62, 0.55, 0.45);
	// Its algae colour the flesh brown, most where the light is
	vec3 brown = tone * vec3(0.36, 0.27, 0.17);
	vec3 col;
	float thin = 0.0;
	float bump = 0.0;
	float ao = 1.0;
	if (part == 4) {
		vec3 lp = v_world_pos * 1000.0;
		float grain = noise3(lp * 1.7);
		bump = grain + 0.6 * noise3(lp * 4.0);
		col = mix(tone, pale, 0.30 + 0.25 * noise3(lp * 0.35));
		col = mix(col, brown * 1.25, 0.35 * algae * UV.y * UV.y);
		col *= 0.90 + 0.18 * grain;
		// Deep among the polyps, and in the shade of the crown
		ao = mix(1.0, 0.50, smoothstep(0.62, 0.85, UV.y)) * mix(0.6, 1.0, smoothstep(0.0, 0.12, UV.y));
		thin = 0.25;
	} else if (part == 0) {
		col = mix(mix(tone, pale, 0.35), brown * 1.3, 0.45 * algae * UV.y);
		ao = mix(0.35, 0.95, UV.y);
		thin = 0.5;
	} else if (part == 1) {
		// The disc, with the eight partitions behind it, and the mouth
		float lines = 0.5 + 0.5 * cos(atan(v_disc.y, v_disc.x + 1e-6) * 8.0);
		col = mix(brown * 1.15, mix(tone, pale, 0.5), 0.35 * lines);
		col = mix(col, vec3(0.20, 0.14, 0.10), smoothstep(0.80, 1.0, UV.y) * 0.7);
		ao = mix(0.45, 0.9, v_open);
		thin = 0.3;
	} else if (part == 2) {
		col = mix(mix(tone, pale, 0.35), brown * 1.25, 0.55 * algae);
		if (UV2.y > 0.3) {
			// Seen from afar the ribbon stands for the stem and its pinnules
			col = mix(col, brown, 0.25 * algae);
		}
		ao = mix(0.60, 1.0, UV.y);
		thin = 0.6;
	} else {
		// Pinnules: brown with algae, pale blunt ends
		col = mix(mix(tone, pale, 0.2), brown, 0.70 * algae);
		col = mix(col, mix(tone, pale, 0.6), 0.55 * UV2.y * UV2.y);
		ao = mix(0.70, 1.0, UV2.y);
		thin = 0.8;
	}
	col *= 0.70 + 0.20 * v_seat.w;
	// Bleached flesh is white and glassy
	col = mix(col, vec3(0.80, 0.80, 0.78), 0.85 * (1.0 - smoothstep(0.10, 0.75, health.x)));
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (part == 4) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00006;
			nrm = normalize(nrm - clamp(g, vec3(-0.35), vec3(0.35)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = 0.48;
	SPECULAR = 0.35;
	BACKLIGHT = thin * mix(vec3(1.0), vec3(1.05, 0.88, 0.62), algae);
	// No green or cyan protein is known: only the chlorophyll of its algae glows, deep red
	v_glow = vec3(0.022, 0.0, 0.0005);
	EMISSION = col * ao * 0.02 * light_intensity;
}
