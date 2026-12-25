shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Briareum violaceum: a purple crust, coloured by the needles of calcite in it, and polyps with
// hardly a stalk whose eight arms are long green strings that float in the current. `ease` draws
// them in: shorter arms bare the light mouth and the purple they stand on, then only a star with
// green tips is left, and at last blunt bumps on the crust. How far it leans is set by eye.
#define RETRACTS
#define POLYP_LEAN vec2(0.30, 0.050)
// Length over which an extended arm turns into a current of 5 cm/s, and the current (m/s) that
// pulls at it as much as its weight. Both are set by eye after a film of a living colony, in
// which arms bend over about a third of their length: flesh of some 10 kPa, 0.5 mm thick
#define STRING_MM 3.0
#define SINKS 0.008
#define ARM_SPREAD vec2(0.85, 1.45)
#define BODY_MM 3.4
#define TENTACLE_MM 15.0
#define DISC_MM 0.70
#include "res://shaders/mat_coral.gdshaderinc"

const vec3 PURPLE = vec3(0.175, 0.040, 0.135);
const vec3 LILAC = vec3(0.36, 0.13, 0.30);
const vec3 RED_BROWN = vec3(0.19, 0.055, 0.030);

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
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
		ao = mix(0.85, 0.42, ease);
		rough = 0.62;
	} else if (part == 0) {
		// The cup in the colour of the crust, the short body lilac
		col = mix(PURPLE * 1.2, LILAC, smoothstep(0.35, 0.95, UV.y) * smoothstep(0.1, 0.4, v_open));
		// Closed, a paler dimple is left at the top
		col = mix(col, PURPLE * 1.3, (1.0 - smoothstep(0.1, 0.4, v_open)) * smoothstep(0.6, 1.0, UV.y));
		// Stretched, the algae in it show
		col = mix(col, RED_BROWN * 1.2, 0.65 * algae * smoothstep(0.4, 1.0, v_open) * smoothstep(0.2, 0.7, UV.y));
		col *= 0.80 + 0.35 * noise3(v_world_pos * 2600.0);
		ao = mix(0.62, 0.9, UV.y);
		thin = 0.3;
	} else if (part == 1) {
		// A light star around the mouth
		float a = atan(v_disc.y, v_disc.x + 1e-6);
		float star = smoothstep(0.42, 0.62, length(v_disc) / (0.75 + 0.25 * cos(a * 8.0)) / DISC_MM);
		col = mix(vec3(0.86, 0.76, 0.88), mix(LILAC, RED_BROWN, 0.5 * algae * v_open), star);
		col = mix(PURPLE * 1.3, col, smoothstep(0.1, 0.35, v_open));
		green = 0.10;
		thin = 0.35;
	} else {
		// Lilac at the root when short, red-brown with algae when long, then olive, and green only
		// towards the tip, where there is most of the protein. Fine bands stand for the pinnules
		float long = smoothstep(0.25, 1.0, v_open);
		float g = smoothstep(mix(0.45, 0.35, long), mix(0.85, 1.0, long), UV.y);
		vec3 root = mix(LILAC, RED_BROWN, algae * smoothstep(0.3, 0.9, v_open));
		vec3 olive = mix(root, tone * vec3(1.0, 0.42, 1.0), 0.60);
		col = mix(mix(root, olive, smoothstep(0.05, 0.50, UV.y)), tone, g);
		col = mix(col, tone * vec3(1.35, 1.2, 1.3), smoothstep(0.88, 1.0, UV.y));
		col *= 0.92 + 0.08 * sin(UV.y * TENTACLE_MM * 22.0);
		// Deep in the lawn it is dark
		ao = mix(mix(0.75, 0.30, long), 1.0, smoothstep(0.0, 0.65, UV.y));
		// and the more so for an arm that lies low, under the others
		ao *= mix(1.0, mix(0.30, 1.0, smoothstep(1.0, 9.0, v_height)), long);
		green = 0.30 * g;
		thin = 0.6;
	}
	if (part != 4) {
		col *= 0.66 + 0.30 * v_seat.w;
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
