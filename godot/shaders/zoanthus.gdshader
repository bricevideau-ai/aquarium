shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Zoanthus sansibaricus: fleshy columns on a thin skin, each with a flat, ridged disc in rings of
// colour around a slit mouth, and two rows of short blunt tentacles at its rim, one standing up and
// one hanging down. `ease` opens and closes it: it cups, the tentacles fold in over the disc, and at
// last the rim draws together over them, so that a blunt knob with a dimple is left. Shapes and
// colours after photographs of living colonies; how far it leans is set by eye.
// In a mat it stays on its side of the planes to its neighbours: the disc takes the shape of the room
// left, and tentacles that meet others turn up (the upper row) or down along them.
#define OWN_POLYP
#define PRESSED
#define POLYP_LEAN vec2(0.40, 0.080)
#define BODY_MM 7.5
#define DISC_MM 4.2
#define TENTACLE_MM 2.7

// Radius and height of the column at `s` (0 = foot, 1 = rim) when open by `o`
vec2 column_at(float s, float o) {
	float foot = 0.9 * pow(max(1.0 - s, 0.0), 6.0);
	float rise = 1.04 * s - 0.04;
	vec2 wide = vec2(2.3 + foot + (DISC_MM - 2.3) * smoothstep(0.55, 1.0, s), BODY_MM * rise);
	float over = clamp((s - 0.5) / 0.5, 0.0, 1.0) * 1.47;
	vec2 shut = vec2((2.5 + foot + 0.45 * smoothstep(0.0, 0.5, s)) * cos(over),
			(BODY_MM * 0.75) * min(rise, 0.48) + 2.6 * sin(over));
	return mix(shut, wide, o);
}

// The rim is never quite flat
float rim_wave(float a, vec4 seat, float o) {
	return o * (0.45 * sin(2.0 * a + 40.0 * seat.x) + 0.28 * sin(3.0 * a + 71.0 * seat.w));
}

// Room for its tentacles between the rim and a neighbour, and half the thickness of one (mm)
#define FRINGE_MM 1.0
#define HALF_MM 0.40

// How far out the rim may go at the angle of `radial`
float room_at(vec3 radial, float y, vec4 walls[8]) {
	float room = DISC_MM;
	for (int i = 0; i < 8; i++) {
		float way = dot(walls[i].xyz, radial);
		if (way > 0.1) {
			float r = max((walls[i].w - walls[i].y * y - FRINGE_MM) / way, 0.45 * DISC_MM);
			// The lesser of the two, rounded off where they are equal
			float h = max(0.8 - abs(room - r), 0.0) / 0.8;
			room = min(room, r) - 0.2 * h * h;
		}
	}
	return max(room, 0.40 * DISC_MM);
}

// Moves the point `p` of a tentacle back behind the planes, and by as much up or down
vec3 pressed(vec3 p, float turn, vec4 walls[8]) {
	float over = 0.0;
	for (int i = 0; i < 8; i++) {
		over += max(dot(walls[i].xyz, p) + HALF_MM - walls[i].w, 0.0);
	}
	p.y += turn * min(over, 2.5);
	for (int i = 0; i < 8; i++) {
		float o = dot(walls[i].xyz, p) + HALF_MM - walls[i].w;
		p -= walls[i].xyz * 0.5 * (o + sqrt(o * o + 0.02));
	}
	return p;
}

void own_polyp(vec2 uv, vec2 uv2, vec4 seat, float open, float clock, vec4 walls[8], inout vec3 at, inout vec3 n) {
	float a = uv2.x * TAU;
	vec3 radial = vec3(cos(a), 0.0, sin(a));
	float s = uv.y;
	float o = smoothstep(0.0, 1.0, open);
	vec2 rim = column_at(1.0, o);
	rim.y += rim_wave(a, seat, o);
	// Squeezed in by its neighbours, the rim stands up a little
	float squeeze = min(room_at(radial, rim.y, walls) / rim.x, 1.0);
	float rise = 0.45 * rim.x * (1.0 - squeeze) * o;
	rim.x *= squeeze;
	rim.y += rise;
	if (uv.x < 0.5) {
		vec2 p = column_at(s, o);
		vec2 d = column_at(s + 0.02, o) - column_at(s - 0.02, o);
		p.x *= mix(1.0, squeeze, smoothstep(0.3, 1.0, s));
		at = radial * p.x + vec3(0.0, p.y + (rim_wave(a, seat, o) + rise) * smoothstep(0.6, 1.0, s), 0.0);
		n = normalize(radial * d.y - vec3(0.0, d.x, 0.0));
	} else if (uv.x < 1.5) {
		// Hollow, with the mouth on a cone in the middle; deeper the less it is open
		float r = 1.0 - s;
		float deep = 0.55 + 0.5 * seat.w + 2.2 * (1.0 - o);
		float cone = 0.95 * (1.0 - smoothstep(0.05, 0.30, r));
		float slope = -2.0 * deep * r / DISC_MM
			+ 0.95 * (r > 0.05 && r < 0.30 ? 1.4 : 0.0) * o / (0.25 * DISC_MM);
		at = radial * rim.x * r + vec3(0.0, mix(column_at(1.0, o).y, rim.y, r) - deep * (1.0 - r * r) + cone * o, 0.0);
		n = normalize(vec3(0.0, 1.0, 0.0) + radial * slope);
	} else {
		float own = fract(sin(uv2.x * 311.7 + uv2.y * 17.3 + seat.x * 53.1) * 43758.5);
		float other = fract(own * 57.31);
		vec3 side = vec3(-sin(a), 0.0, cos(a));
		// Angle from the axis at root and tip; an arc between them
		vec2 out_to = mix(vec2(1.30, 1.95), vec2(0.62, 1.12), uv2.y);
		vec2 ends = mix(vec2(-0.5, -1.5), out_to, smoothstep(0.15, 0.95, open))
			+ 0.32 * vec2(own - 0.5, own + other - 1.0);
		ends.y += 0.10 * sin(clock * (0.7 + 0.5 * other) + TAU * own);
		float k = ends.y - ends.x;
		k = abs(k) < 0.02 ? 0.02 : k;
		float ts = ends.x + k * s;
		// Folded away under the rim when it is shut
		float size = smoothstep(0.02, 0.35, open);
		float reach = TENTACLE_MM * mix(0.45, 1.0, o) * size * (0.82 + 0.34 * other);
		vec3 q = at * mix(0.75, 1.0, o) * size;
		vec3 root = radial * 0.95 * rim.x + vec3(0.0, rim.y - 0.10 + 0.22 * uv2.y, 0.0);
		// Its middle line here and a little further on, bent by what it meets
		vec3 mid[2];
		for (int i = 0; i < 2; i++) {
			float si = s + 0.06 * float(i);
			float ti = ends.x + k * si;
			vec2 arc = vec2(cos(ends.x) - cos(ti), sin(ti) - sin(ends.x)) / k;
			mid[i] = root + radial * reach * arc.x + vec3(0.0, reach * arc.y, 0.0)
				+ side * 0.35 * reach * (other - 0.5) * si * si;
			mid[i] = pressed(mid[i], mix(-0.5, 0.9, uv2.y), walls);
		}
		vec3 along = normalize(mid[1] - mid[0] + 1e-4 * vec3(0.0, cos(ts), 0.0) + 1e-4 * radial * sin(ts));
		side = normalize(side - along * dot(side, along));
		vec3 up = cross(side, along);
		up *= dot(up, vec3(0.0, sin(ts), 0.0) - radial * cos(ts)) < 0.0 ? -1.0 : 1.0;
		at = mid[0] + side * q.x + up * q.z;
		// Its rounded end looks along it
		float tip = smoothstep(0.86, 1.0, s);
		n = normalize(side * n.x + up * n.z + along * 1.6 * tip);
	}
}

#include "res://shaders/mat_coral.gdshaderinc"

// Which of the eight colour forms: orange eye, purple with a blue ring, green, pink, golden, blue, red,
// rust with a teal ring
instance uniform float morph = 0.0;

const vec3 MOUTH[8] = {
	vec3(0.32, 0.25, 0.33), vec3(0.34, 0.46, 0.10), vec3(0.20, 0.38, 0.17), vec3(0.26, 0.24, 0.46),
	vec3(0.46, 0.20, 0.050), vec3(0.42, 0.20, 0.15), vec3(0.40, 0.42, 0.060), vec3(0.10, 0.50, 0.12)
};
const vec3 INNER[8] = {
	vec3(0.44, 0.060, 0.004), vec3(0.050, 0.012, 0.045), vec3(0.008, 0.17, 0.030), vec3(0.42, 0.035, 0.12),
	vec3(0.46, 0.27, 0.012), vec3(0.10, 0.10, 0.42), vec3(0.30, 0.010, 0.012), vec3(0.20, 0.050, 0.012)
};
const vec3 RING[8] = {
	vec3(0.20, 0.13, 0.25), vec3(0.15, 0.20, 0.44), vec3(0.014, 0.065, 0.022), vec3(0.18, 0.080, 0.42),
	vec3(0.44, 0.10, 0.008), vec3(0.30, 0.30, 0.52), vec3(0.085, 0.008, 0.030), vec3(0.012, 0.25, 0.24)
};
const vec3 ROOT[8] = {
	vec3(0.095, 0.033, 0.012), vec3(0.050, 0.044, 0.010), vec3(0.17, 0.12, 0.070), vec3(0.075, 0.026, 0.014),
	vec3(0.15, 0.062, 0.012), vec3(0.045, 0.048, 0.030), vec3(0.10, 0.020, 0.014), vec3(0.10, 0.060, 0.010)
};
const vec3 TIP[8] = {
	vec3(0.075, 0.36, 0.010), vec3(0.085, 0.19, 0.012), vec3(0.29, 0.23, 0.14), vec3(0.060, 0.38, 0.020),
	vec3(0.42, 0.18, 0.014), vec3(0.16, 0.25, 0.040), vec3(0.46, 0.095, 0.010), vec3(0.36, 0.33, 0.016)
};

void fragment() {
	int part = int(UV.x + 0.5);
	int kind = clamp(int(morph + 0.5), 0, 7);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 skin = vec3(0.115, 0.062, 0.066);
	vec3 col;
	float thin = 0.0;
	float bump = 0.0;
	float ao = 1.0;
	vec3 glow = vec3(0.0);
	vec3 lp = v_world_pos * 1000.0;
	if (part == 4) {
		// Leathery skin, much of it under silt and algae
		bump = 0.8 * noise3(lp * 0.8) + 0.4 * noise3(lp * 2.7);
		col = skin * (0.65 + 0.6 * noise3(lp * 0.45));
		col = mix(col, vec3(0.125, 0.115, 0.075), 0.7 * smoothstep(0.40, 0.70, noise3(lp * 0.55)));
		ao = mix(0.75, 0.45, ease);
	} else if (part == 0) {
		// Fine folds run up the column; shut, they draw together at a pale dimple
		float shut = 1.0 - smoothstep(0.1, 0.5, v_open);
		float folds = cos(UV2.x * TAU * 26.0);
		bump = 0.18 * folds * (0.4 + 0.6 * smoothstep(0.4, 1.0, UV.y)) + 0.3 * noise3(lp * 1.6);
		col = skin * (0.75 + 0.45 * noise3(lp * 0.9));
		col = mix(col, 0.6 * skin + 0.55 * ROOT[kind], smoothstep(0.55, 1.0, UV.y));
		vec3 pale = mix(vec3(0.22, 0.18, 0.19), TIP[kind], 0.3);
		col = mix(col, pale * (0.85 + 0.15 * folds), 0.75 * shut * smoothstep(0.62, 0.95, UV.y));
		col *= mix(1.0, 0.25, shut * smoothstep(0.95, 1.0, UV.y));
		// Dark down between the columns
		ao = mix(0.40, 0.95, smoothstep(0.0, 0.85, UV.y));
		thin = 0.25;
	} else if (part == 1) {
		float r = length(v_disc) / DISC_MM;
		float a = atan(v_disc.y, v_disc.x + 1e-6);
		float wob = 0.05 * (noise3(vec3(v_disc * 1.7, 9.0 * v_seat.x)) - 0.5) + 0.03 * cos(a * 26.0);
		// A ridge runs to each tentacle of a row
		float ridge = 0.5 + 0.5 * cos(a * 26.0);
		bump = 0.32 * ridge * smoothstep(0.22, 0.45, r);
		// The rings: how wide they are differs a little from polyp to polyp
		float eye = 0.24 + 0.05 * (v_seat.w - 0.5);
		float edge = 0.76 + 0.08 * (v_seat.x - 0.5);
		vec3 inner = INNER[kind] * (0.80 + 0.40 * v_seat.w);
		col = mix(inner, inner * 0.55, (1.0 - ridge) * smoothstep(0.25, 0.5, r));
		float ring = smoothstep(edge - 0.09, edge + 0.06, r + wob);
		col = mix(col, RING[kind] * (0.60 + 0.55 * ridge), ring);
		col = mix(MOUTH[kind], col, smoothstep(eye - 0.05, eye + 0.04, r + wob));
		// Lips around a slit
		vec2 slit = vec2(v_disc.x * 0.33, v_disc.y);
		float lips = length(slit);
		col = mix(col, col * 1.25, 1.0 - smoothstep(0.18, 0.30, lips));
		col *= mix(0.22, 1.0, smoothstep(0.035, 0.10, lips));
		glow = col * smoothstep(0.10, 0.45, max(col.r, col.g) - 0.6 * col.b);
		ao = mix(0.45, 1.0, smoothstep(0.2, 0.9, v_open));
		thin = 0.2;
	} else {
		float g = smoothstep(0.30, 0.68, UV.y + 0.10 * (v_seat.x - 0.5));
		// Beads of colour along it
		col = mix(ROOT[kind], TIP[kind], g) * (0.88 + 0.24 * noise3(lp * 3.5));
		col = mix(col, mix(col, vec3(0.30, 0.28, 0.34), 0.40), smoothstep(0.93, 1.0, UV.y));
		ao = mix(0.55, 1.0, smoothstep(0.0, 0.45, UV.y)) * mix(0.72, 1.0, UV2.y);
		glow = TIP[kind] * g * vec3(0.3, 1.0, 0.3);
		thin = 0.55;
	}
	if (part != 4) {
		col *= 0.86 + 0.24 * v_seat.w;
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.74, 0.73, 0.68), (part == 4 ? 0.2 : 0.7) * bleached);
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (part < 2 || part == 4) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00030;
			nrm = normalize(nrm - clamp(g, vec3(-0.5), vec3(0.5)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = part == 4 ? 0.62 : 0.42;
	SPECULAR = 0.35;
	BACKLIGHT = thin * mix(vec3(1.0), vec3(0.95, 1.0, 0.55), algae);
	// Green to orange proteins (this genus gave zFP506, zFP538 and a red one; how bright is
	// assumed), over the deep red of the algae
	v_glow = 1.1 * glow + (part == 4 ? 0.2 : 1.0) * algae * vec3(0.018, 0.0, 0.0004);
	EMISSION = col * ao * 0.02 * light_intensity;
}
