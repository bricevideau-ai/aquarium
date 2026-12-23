shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Briareum violaceum: a purple crust, coloured by the needles of calcite in it, and polyps with
// hardly a stalk whose eight arms are long green strings that float in the current. `ease` draws
// them in: shorter arms bare the light mouth and the purple they stand on, then only a star with
// green tips is left, and at last blunt bumps on the crust. How far it leans is set by eye.
#define RETRACTS
#define POLYP_LEAN vec2(0.45, 0.040)
// Length over which the root of an extended arm turns into a current of 5 cm/s: that of soft
// flesh (1 kPa, assumed) 0.6 mm thick
#define STRING_MM 1.6
#define ARM_SPREAD vec2(1.05, 1.0)
#define BODY_MM 2.6
#define TENTACLE_MM 15.0
#define DISC_MM 0.70
#include "res://shaders/mat_coral.gdshaderinc"

const vec3 PURPLE = vec3(0.175, 0.040, 0.135);
const vec3 LILAC = vec3(0.36, 0.13, 0.30);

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
		ao = mix(0.85, 0.50, ease);
		rough = 0.62;
	} else if (part == 0) {
		// The cup in the colour of the crust, the short body lilac
		col = mix(PURPLE * 1.2, LILAC, smoothstep(0.35, 0.95, UV.y) * smoothstep(0.1, 0.4, v_open));
		// Closed, a paler dimple is left at the top
		col = mix(col, PURPLE * 1.3, (1.0 - smoothstep(0.1, 0.4, v_open)) * smoothstep(0.6, 1.0, UV.y));
		col *= 0.80 + 0.35 * noise3(v_world_pos * 2600.0);
		ao = mix(0.62, 0.9, UV.y);
		thin = 0.3;
	} else if (part == 1) {
		// A light star around the mouth
		float a = atan(v_disc.y, v_disc.x + 1e-6);
		float star = smoothstep(0.42, 0.62, length(v_disc) / (0.75 + 0.25 * cos(a * 8.0)) / DISC_MM);
		col = mix(vec3(0.74, 0.62, 0.72), LILAC, star);
		col = mix(PURPLE * 1.3, col, smoothstep(0.1, 0.35, v_open));
		green = 0.10;
		thin = 0.35;
	} else {
		// Lilac at the root, the more so the shorter the arm, then green to the tip. Fine bands
		// stand for the pinnules
		float turn_green = mix(0.95, 0.10, smoothstep(0.25, 1.0, v_open));
		float g = smoothstep(turn_green * 0.55, turn_green * 0.55 + 0.35, UV.y);
		vec3 root = mix(LILAC, brown, 0.35 * algae * smoothstep(0.3, 0.9, v_open));
		col = mix(root, tone, g);
		col = mix(col, tone * vec3(1.25, 1.25, 1.1), smoothstep(0.85, 1.0, UV.y));
		col *= 0.93 + 0.07 * sin(UV.y * TENTACLE_MM * 22.0);
		// Deep in the lawn it is dark
		ao = mix(mix(0.75, 0.38, smoothstep(0.3, 1.0, v_open)), 1.0, smoothstep(0.0, 0.7, UV.y));
		green = 0.55 * g;
		thin = 0.6;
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
