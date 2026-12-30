shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Boring giant clam (reef_procgen::settled::clam_mesh has the meaning of UV and UV2). The unit of its transform is
// the length of the shell, which lies along X. `ease`: 1 = mantle spread over the margins, 0 = shut.
#define OWN_VERTEX
#define GLOW_FACING(ndl) (0.3 + 0.7 * abs(ndl))
#include "res://shaders/mat_coral.gdshaderinc"

instance uniform vec2 seat = vec2(0.5, 0.0);
// Ground of the mantle, its marks, and the shine of its edge
uniform vec3 ground_color : source_color = vec3(0.05, 0.10, 0.24);
uniform vec3 mark_color : source_color = vec3(0.10, 0.55, 0.85);
uniform vec3 edge_color : source_color = vec3(0.05, 0.70, 0.90);
uniform vec3 mark_glow = vec3(0.0);
// How the marks lie: 0 = streaks towards the edge, 1 = wavy lines along it; and how many small dark-rimmed spots
uniform float lengthwise = 0.0;
uniform float spots = 0.5;

varying vec3 v_local;
varying vec3 v_skin;

void vertex() {
	float open = clamp(ease, 0.0, 1.0);
	// It pumps: a slow swell, and now and then a cough
	float cough = pow(max(sin(sway_clock * 0.021 * TAU + 30.0 * seat.x), 0.0), 60.0);
	open *= 1.0 - 0.35 * cough;
	open += 0.02 * sin(sway_clock * 0.35 + 9.0 * seat.x) * open;
	vec3 p = VERTEX;
	vec3 n = NORMAL;
	const float HINGE_Y = -0.38;
	float side = UV2.y;
	if (UV.x > 0.5 && UV.x < 1.5) {
		// Drawn in, the mantle lies between the margins
		float in_by = 1.0 - open;
		float middle = 0.042 * cos(TAU * 4.4 * p.x) * smoothstep(0.0, 0.6, 1.0 - pow(abs(2.0 * p.x), 4.0));
		p.z = mix(p.z, middle + (p.z - middle) * 0.36, in_by);
		p.y -= 0.075 * in_by * (0.5 + 0.5 * UV.y);
	} else if (UV.x > 1.5) {
		side = 0.0;
		p.y -= 0.10 * (1.0 - open);
		p.xz = mix(p.xz, vec2(-0.12, 0.0) + (p.xz - vec2(-0.12, 0.0)) * 0.7, 1.0 - open);
	}
	// The valves turn about the hinge
	float a = -side * 0.13 * (1.0 - open);
	float c = cos(a);
	float s = sin(a);
	vec2 q = vec2(p.y - HINGE_Y, p.z);
	p.yz = vec2(c * q.x - s * q.y + HINGE_Y, s * q.x + c * q.y);
	n.yz = vec2(c * n.y - s * n.z, s * n.y + c * n.z);
	v_local = VERTEX;
	v_skin = vec3(UV.y, UV2);
	v_seat = vec4(seat, 1.0, 0.0);
	v_open = open;
	v_disc = VERTEX.xz;
	vec3 at = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	v_world_pos = at;
	if (section_removed(anchor)) {
		at = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(normalize(mat3(MODEL_MATRIX) * n), 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

// Small round spots on a jittered grid: distance to the nearest (x) and its random number (y)
vec2 spot(vec2 q, float salt) {
	vec2 cell = floor(q);
	vec2 best = vec2(9.0, 0.0);
	for (int i = -1; i <= 1; i++) {
		for (int j = -1; j <= 1; j++) {
			vec2 c = cell + vec2(float(i), float(j));
			float h = hash21(c + salt);
			vec2 at = c + vec2(0.2) + 0.6 * vec2(h, fract(h * 57.3));
			float d = length(q - at);
			if (d < best.x) {
				best = vec2(d, fract(h * 91.7));
			}
		}
	}
	return best;
}

void fragment() {
	int part = int(UV.x + 0.5);
	float id = 40.0 * seat.x;
	vec3 col;
	vec3 glow = vec3(0.0);
	float ao = 1.0;
	float rough = 0.45;
	float thin = 0.15;
	float bump = 0.0;
	if (part == 0) {
		// White lime, stained and overgrown where it is old
		float up = v_skin.x;
		float old = noise3(v_local * 16.0 + id) * 0.6 + noise3(v_local * 45.0 + id) * 0.4;
		col = vec3(0.66, 0.62, 0.55) * (0.7 + 0.5 * noise3(v_local * 90.0));
		col = mix(col, vec3(0.30, 0.22, 0.24), 0.8 * smoothstep(0.35, 0.65, old) * (1.0 - 0.8 * smoothstep(0.85, 1.0, up)));
		col = mix(col, vec3(0.78, 0.77, 0.74), smoothstep(0.93, 1.0, up));
		ao = mix(0.5, 1.0, up);
		rough = 0.85;
	} else {
		float w = v_skin.x;
		float side = v_skin.z;
		vec3 q = v_local;
		float warp = noise3(q * 22.0 + id) - 0.5;
		// Streaks from the seam to the edge, or wavy lines along it
		float across = q.x * 62.0 + 7.0 * warp + 3.0 * side;
		float along = w * 26.0 + 9.0 * warp + 2.5 * sin(q.x * 40.0);
		float broken = noise3(vec3(q.x * 34.0, w * 7.0, side * 3.0 + id));
		float streak = 0.5 + 0.5 * sin(across);
		float line = 0.5 + 0.5 * sin(along);
		float mark = mix(smoothstep(0.45, 0.80, streak * 0.55 + broken * 0.62), smoothstep(0.42, 0.72, line * 0.75 + broken * 0.28), lengthwise);
		mark *= smoothstep(0.05, 0.25, w);
		if (part == 2) {
			mark = 0.35;
			w = 0.35;
		}
		// Colour of its mirror cells turns with the angle one looks from
		float facing = clamp(dot(normalize(NORMAL), VIEW), 0.0, 1.0);
		vec3 shine = mix(mark_color.brg * 0.35 + mark_color * 0.65, mark_color, facing);
		vec3 base = ground_color * (0.65 + 0.7 * noise3(q * 14.0 + id));
		base = mix(base, mark_color * 0.45, 0.35 * smoothstep(0.45, 0.70, noise3(q * 9.0 + 2.0 * id)));
		col = mix(base, shine * (0.55 + 0.75 * noise3(q * 70.0)), mark);
		if (part == 1) {
			// Eye spots: dark points in a pale ring, most near the edge
			vec2 e = spot(vec2(q.x, q.z) * 62.0, id);
			float here = smoothstep(0.30, 0.55, w) * (1.0 - smoothstep(0.95, 0.985, w)) * step(e.y, spots);
			float ring = here * (1.0 - smoothstep(0.24, 0.36, e.x));
			float eye = here * (1.0 - smoothstep(0.10, 0.18, e.x));
			col = mix(col, mix(edge_color, vec3(0.75), 0.4) * 0.8, 0.6 * ring);
			col = mix(col, vec3(0.012, 0.010, 0.014), eye);
			bump = ring - 2.0 * eye;
			float rim = smoothstep(0.945, 0.975, w);
			col = mix(col, edge_color, rim);
			glow = mark_glow * mark * 0.6 + edge_color * 0.30 * rim;
			ao = mix(0.18, 1.0, smoothstep(0.02, 0.35, w));
		} else {
			ao = mix(0.35, 1.0, smoothstep(0.0, 0.5, v_skin.x)) * (1.0 - 0.85 * smoothstep(0.75, 0.95, v_skin.x));
			glow = mark_glow * 0.2;
		}
		col = mix(col, mix(col, vec3(0.75, 0.74, 0.70), 0.8), 1.0 - smoothstep(0.10, 0.75, health.x));
		// Shut, one looks into the shadow between the valves
		ao *= mix(0.45, 1.0, smoothstep(0.0, 0.5, v_open));
		// Lined underside
		if (!FRONT_FACING) {
			col = mix(col, vec3(0.55, 0.58, 0.55), 0.5);
		}
		rough = 0.35;
		thin = 0.25;
	}
	ao *= mix(0.5, 1.0, health.y);
	float grain = part == 0 ? noise3(v_local * 260.0) : bump * 0.3 + noise3(v_local * 170.0) * 0.5;
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(grain) + cross(wn, dpdx) * dFdy(grain);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-16) {
		vec3 g = clamp(sg / det * 0.00012, vec3(-0.5), vec3(0.5));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	v_glow = glow * ao;
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	BACKLIGHT = col * thin;
	ROUGHNESS = rough;
	SPECULAR = part == 0 ? 0.15 : 0.4;
	EMISSION = col * ao * 0.02 * light_intensity;
}
