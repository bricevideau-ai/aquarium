shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Briareum violaceum: a purple crust, coloured by the needles of calcite in it, under a lawn of long
// slender polyps, brown to green, that lie over in the current like grass and do not beat. The
// green protein that glows under blue and violet light sits in the disc and along the arms. How far
// it leans is set by eye.
#define POLYP_LEAN vec2(1.25, 0.040)
#define ARM_LEAN vec2(0.95, 0.040)
#define ARM_SPREAD vec2(1.05, 1.50)
#define BODY_MM 12.0
#define TENTACLE_MM 5.0
#define DISC_MM 0.66
#include "res://shaders/mat_coral.gdshaderinc"

const vec3 PURPLE = vec3(0.175, 0.040, 0.135);

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 brown = vec3(0.17, 0.125, 0.055);
	vec3 col;
	float thin = 0.0;
	float bump = 0.0;
	float ao = 1.0;
	float rough = 0.50;
	float green = 0.0;
	if (part == 4) {
		// Leathery skin with grains of needles
		vec3 lp = v_world_pos * 1000.0;
		float grain = noise3(lp * 2.6);
		float patchy = noise3(lp * 0.30);
		bump = 0.7 * grain + 0.5 * noise3(lp * 6.0) + 0.8 * noise3(lp * 0.9);
		col = mix(PURPLE, PURPLE * vec3(1.35, 1.25, 1.30), patchy);
		col *= 0.80 + 0.35 * grain;
		// The growing rim is paler
		col = mix(col, vec3(0.34, 0.15, 0.29), 0.5 * (1.0 - smoothstep(0.0, 0.22, UV.y)));
		// It lies under the lawn
		ao = 0.55;
		rough = 0.62;
	} else if (part == 0) {
		// Out of a short purple cup
		vec3 flesh = mix(tone, brown, 0.45 * algae);
		col = mix(PURPLE * 1.15, flesh, smoothstep(0.03, 0.16, UV.y));
		// Finely grained flesh
		col *= 0.88 + 0.24 * noise3(vec3(v_seat.x * 91.0 + UV.y * 30.0, NORMAL.x * 3.0, NORMAL.y * 3.0));
		ao = mix(0.52, 0.95, smoothstep(0.0, 0.85, UV.y));
		green = 0.12 * UV.y;
		thin = 0.55;
	} else if (part == 1) {
		float lines = 0.5 + 0.5 * cos(atan(v_disc.y, v_disc.x + 1e-6) * 8.0);
		col = mix(tone * 1.1, tone * vec3(1.25, 1.35, 1.05), 0.5 * lines);
		col = mix(col, tone * vec3(1.5, 1.6, 1.3), smoothstep(0.75, 1.0, UV.y) * 0.6);
		green = 0.55 + 0.45 * lines;
		thin = 0.35;
	} else if (part == 2) {
		// Paler along the middle and at the tips
		col = mix(tone * 1.05, brown, 0.55 * algae * (1.0 - 0.7 * UV.y));
		if (UV2.y > 0.3) {
			col = mix(col, brown, 0.20 * algae);
		}
		ao = mix(0.70, 1.0, UV.y);
		green = 0.30 + 0.25 * UV.y;
		thin = 0.65;
	} else {
		col = mix(tone, brown, 0.65 * algae * (1.0 - 0.6 * UV2.y));
		ao = 0.92;
		green = 0.20;
		thin = 0.8;
	}
	if (part != 4) {
		col *= 0.78 + 0.34 * v_seat.w;
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.78, 0.78, 0.74), (part == 4 ? 0.2 : 0.85) * bleached);
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (part == 4) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00016;
			nrm = normalize(nrm - clamp(g, vec3(-0.45), vec3(0.45)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.35;
	BACKLIGHT = thin * mix(vec3(1.0), vec3(0.95, 1.0, 0.55), algae);
	// The protein (strength assumed), over the deep red of the algae
	v_glow = green * vec3(0.02, 0.75, 0.16) + (part == 4 ? 0.2 : 1.0) * algae * vec3(0.018, 0.0, 0.0004);
	EMISSION = col * ao * 0.02 * light_intensity;
}
