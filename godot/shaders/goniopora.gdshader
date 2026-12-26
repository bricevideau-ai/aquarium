shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Goniopora, the flowerpot coral (mesh: reef_procgen::flowerpot): long bare stalks that each carry a disc
// and 24 blunt tentacles. By day they stand out by centimetres and stream in the current; `ease` draws
// them in until only a rosette is left on the skin. The skin of the dome (reef_procgen::stony) is drawn
// by it too, with UV = (4, light between the lumps). INSTANCE_CUSTOM = (random, length of the stalk,
// light left, random).
#define OWN_POLYP
#define POLYP_LEAN vec2(1.25, 0.065)
// Length of the longest stalks
#define BODY_MM 40.0
#define DISC_MM 1.7
#define TENTACLE_MM 6.4
// A stand of flowers moves in broad waves
#define EDDY_WAVE 0.11

// The way of the stalk at rest: it leaves the skin upright, then wanders off to its own side
void stalk_at(float s, float len, vec4 seat, out vec3 at, out vec3 way) {
	float turn = TAU * fract(seat.x * 7.13);
	float off = 0.08 + 0.20 * fract(seat.w * 5.7);
	float twist = 0.10 * sin(TAU * fract(seat.x * 31.7) + 5.0 * s) * s;
	vec3 aside = vec3(cos(turn), 0.0, sin(turn));
	vec3 across = vec3(-aside.z, 0.0, aside.x);
	at = len * (aside * off * s * s + across * twist * s + vec3(0.0, s * (1.0 - 0.33 * off * off * s * s), 0.0));
	way = normalize(aside * 2.0 * off * s + across * twist * 1.6 + vec3(0.0, 1.0, 0.0));
}

void own_polyp(vec2 uv, vec2 uv2, vec4 seat, float open, float clock, inout vec3 at, inout vec3 n) {
	float o = smoothstep(0.0, 1.0, open);
	float len = mix(1.2, BODY_MM * seat.y * (0.82 + 0.30 * seat.w), o);
	// On a small dome the stalks spread more, and the flowers open wider to fill the gaps
	float size = mix(1.18, 1.0, smoothstep(0.5, 0.95, seat.y)) * (0.86 + 0.28 * fract(seat.x * 3.7));
	float s = uv.x < 0.5 ? uv.y : 1.0;
	vec3 mid;
	vec3 way;
	stalk_at(s, len, seat, mid, way);
	vec3 side = normalize(cross(way, vec3(0.0, 0.0, 1.0)));
	vec3 face = cross(side, way);
	if (uv.x < 1.5) {
		// Stretched it is thinner
		float wide = uv.x < 0.5 ? size * mix(1.25, 0.92, o * (1.0 - smoothstep(0.85, 1.0, s))) : size;
		vec3 q = at * vec3(wide, size, wide);
		at = mid + side * q.x + way * q.y + face * q.z;
		n = normalize(side * n.x + way * n.y + face * n.z);
		return;
	}
	float a = uv2.x * TAU;
	float own = fract(sin(uv2.x * 311.7 + seat.x * 53.1) * 43758.5);
	float other = fract(own * 57.31);
	vec3 out_way = side * cos(a) + face * sin(a);
	vec3 beside = side * -sin(a) + face * cos(a);
	// Angle from the stalk at root and end; an arc between them. One row stands steeper than the other, and
	// no two flowers are open equally wide
	float cup = 0.35 * (fract(seat.x * 17.3) - 0.5);
	vec2 ends = mix(vec2(1.05, 1.40), vec2(0.62, 1.02), uv2.y) + cup + 0.28 * vec2(own - 0.5, own + other - 1.0);
	ends = mix(vec2(1.25, 1.45), ends, o);
	ends.y += 0.12 * sin(clock * (0.8 + 0.5 * other) + TAU * own) * o;
	float k = ends.y - ends.x;
	k = abs(k) < 0.02 ? 0.02 : k;
	float t = uv.y;
	float ts = ends.x + k * t;
	vec2 arc = vec2(cos(ends.x) - cos(ts), sin(ts) - sin(ends.x)) / k;
	float reach = TENTACLE_MM * size * mix(0.30, 1.0, o) * mix(1.0, 0.86, uv2.y) * (0.88 + 0.24 * other);
	vec3 along = out_way * sin(ts) + way * cos(ts);
	vec3 up = way * sin(ts) - out_way * cos(ts);
	vec3 q = at * size;
	at = mid + out_way * (0.86 * DISC_MM * size + reach * arc.x) + way * (0.1 + reach * arc.y)
		+ beside * (q.x + 0.25 * reach * (other - 0.5) * t * t) + along * q.y + up * q.z;
	n = normalize(beside * n.x + along * n.y + up * n.z);
}

#include "res://shaders/mat_coral.gdshaderinc"

// Tentacles, their ends, the disc, and stalk and skin, in white light
uniform vec3 petal_color : source_color = vec3(0.70, 0.12, 0.14);
uniform vec3 tip_color : source_color = vec3(0.85, 0.40, 0.36);
uniform vec3 disc_color : source_color = vec3(0.70, 0.22, 0.24);
uniform vec3 stalk_color : source_color = vec3(0.45, 0.10, 0.14);
// What their proteins give off
uniform vec3 petal_glow = vec3(0.0);
uniform vec3 tip_glow = vec3(0.0);
uniform vec3 disc_glow = vec3(0.0);

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	const vec3 BROWN = vec3(0.15, 0.085, 0.035);
	vec3 lp = v_world_pos * 1000.0;
	vec3 col;
	vec3 glow;
	float thin = 0.6;
	float ao = 1.0;
	if (part == 4) {
		// Thin skin over the calices
		float grain = noise3(lp * 1.6);
		col = mix(stalk_color, BROWN, 0.45 * algae) * (0.55 + 0.6 * grain);
		glow = petal_glow * 0.10;
		ao = mix(UV.y, 0.30 * UV.y, ease);
		thin = 0.0;
	} else if (part == 0) {
		float up = UV.y;
		float stripes = 0.5 + 0.5 * cos(UV2.x * TAU * 12.0);
		col = mix(stalk_color, petal_color * 0.8, 0.5 * smoothstep(0.7, 1.0, up));
		col = mix(col, BROWN, 0.25 * algae * (1.0 - up)) * (0.82 + 0.20 * stripes);
		glow = petal_glow * mix(0.25, 0.6, up);
		// Dark down between the stalks
		ao = mix(1.0, mix(0.22, 1.0, smoothstep(0.0, 0.85, up)), smoothstep(0.1, 0.6, v_open));
	} else if (part == 1) {
		float r = UV.y;
		col = disc_color * (0.72 + 0.35 * smoothstep(0.3, 0.7, r));
		col *= mix(1.0, 0.25, smoothstep(0.93, 1.0, r));
		glow = disc_glow;
		ao = mix(0.70, 1.0, r);
		thin = 0.35;
	} else {
		float end = smoothstep(0.60, 0.98, UV.y);
		float edge = 1.0 - abs(dot(normalize(NORMAL), VIEW));
		col = mix(petal_color * (0.80 + 0.30 * UV.y), tip_color, end);
		col = mix(col, col * 1.45 + 0.02, 0.6 * edge * edge);
		glow = mix(petal_glow, tip_glow, end);
		ao = mix(0.55, 1.0, smoothstep(0.0, 0.5, UV.y)) * mix(0.82, 1.0, UV2.y);
	}
	if (part != 4) {
		col *= 0.80 + 0.32 * v_seat.w;
		ao *= mix(0.45, 1.0, v_seat.z);
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.74, 0.70, 0.63), (part == 4 ? 0.4 : 0.75) * bleached);
	NORMAL = FRONT_FACING || part != 2 ? NORMAL : -NORMAL;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = part == 4 ? 0.6 : 0.38;
	SPECULAR = 0.3;
	BACKLIGHT = thin * col;
	// With the deep red of the algae
	v_glow = (glow + (part == 4 ? 0.2 : 0.6) * algae * vec3(0.018, 0.0, 0.0004)) * mix(0.4, 1.0, ao);
	EMISSION = col * ao * 0.02 * light_intensity;
}
