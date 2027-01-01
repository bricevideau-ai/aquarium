shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Bubble-tip anemone (reef_procgen::settled::anemone_mesh has the meaning of UV and UV2). The unit of its
// transform is the width of the open crown. The tentacles hang in the live water and are swept by it.
#define OWN_VERTEX
#define GLOW_FACING(ndl) (0.35 + 0.65 * abs(ndl))
#include "res://shaders/mat_coral.gdshaderinc"

// Random number; how many of the tentacles have a bubble (0..1)
instance uniform vec2 seat = vec2(0.5, 0.8);
uniform vec3 stem_color : source_color = vec3(0.42, 0.33, 0.20);
uniform vec3 bubble_color : source_color = vec3(0.45, 0.42, 0.34);
uniform vec3 tip_color : source_color = vec3(0.85, 0.12, 0.45);
uniform vec3 foot_color : source_color = vec3(0.45, 0.20, 0.16);
uniform vec3 stem_glow = vec3(0.0);
uniform vec3 tip_glow = vec3(0.0);
// Without live water (a gallery): the current (m/s)
uniform vec3 drift = vec3(0.0);

// Place along the tentacle, across the lines on it, how much of a bubble it has, random number
varying vec4 v_skin;

// Length of a tentacle against the width of the crown, and over what length a current of 5 cm/s turns it (m)
const float LONG = 0.34;
// Radius of a bubble
const float BALL_R = 0.053;
const float GIVE_M = 0.045;

vec3 current_in(vec3 at, vec3 middle) {
	return water_motion_on > 0.5 ? current_at(mix(middle, at, 0.35), 1.0) : drift;
}

// Radius at `v` along a tentacle with this much of a bubble
float girth(float v, float bubble) {
	float shaft = mix(0.024, 0.013, smoothstep(0.0, 0.7, v));
	float round_off = sqrt(max(1.0 - pow(max(v - 0.90, 0.0) / 0.10, 2.0), 0.0));
	float slim = shaft * round_off;
	// The bubble, a sphere at the end, and on it a nipple
	float r = BALL_R;
	float x = (v - (1.0 - 1.08 * r / LONG)) * LONG / r;
	float ball = r * sqrt(max(1.0 - x * x, 0.0));
	float neck = shaft * (1.0 - smoothstep(0.85, 0.95, v));
	float nipple = 0.0085 * sqrt(max(1.0 - pow(max(v - 0.975, 0.0) / 0.025, 2.0), 0.0)) * smoothstep(0.95, 0.965, v);
	float swollen = max(max(ball, neck), nipple);
	return mix(slim, swollen, bubble);
}

void vertex() {
	vec3 at;
	vec3 n;
	float unit = length(MODEL_MATRIX[1].xyz);
	vec3 axis = MODEL_MATRIX[1].xyz / unit;
	float own = hash21(vec2(UV2.x * 57.0 + UV2.y * 7.0, seat.x * 91.0));
	v_open = ease;
	v_seat = vec4(seat.x, UV2.y, 1.0, own);
	if (UV.x < 0.5) {
		// It breathes slowly
		vec3 p = VERTEX;
		p.xz *= 1.0 + 0.03 * sin(sway_clock * 0.13 + 6.0 * seat.x) * smoothstep(0.0, 0.05, p.y);
		// Not a perfect round
		p.xz *= 1.0 + 0.08 * sin(TAU * UV2.x * 2.0 + 20.0 * seat.x) + 0.05 * sin(TAU * UV2.x * 3.0 + 7.0 * seat.x);
		at = within_glass((MODEL_MATRIX * vec4(p, 1.0)).xyz, 0.0005);
		n = normalize(mat3(MODEL_MATRIX) * NORMAL);
		v_skin = vec4(UV.y, UV2.x, 0.0, 0.5);
	} else {
		float ring = UV2.y;
		float turn = TAU * (UV2.x + 0.02 * (own - 0.5));
		vec3 out_way = vec3(cos(turn), 0.0, sin(turn));
		vec3 root = out_way * mix(0.045, 0.250, pow(ring, 0.8)) + vec3(0.0, 0.176, 0.0);
		float open = clamp(ease, 0.0, 1.0);
		float bubble = smoothstep(0.0, 0.25, seat.y - fract(own * 17.1) * 0.95) * mix(0.75, 1.05, fract(own * 3.3));
		// Swollen ones are short
		float len = LONG * mix(0.45, 1.0, open) * mix(0.72, 1.12, fract(own * 7.7)) * mix(0.75, 1.0, smoothstep(0.0, 0.5, ring))
			* mix(1.15, 0.92, bubble);
		vec2 rest = vec2(mix(0.08, 1.05, ring), mix(0.15, 0.65, ring)) + 0.45 * vec2(own - 0.5, fract(own * 31.3) - 0.5);
		vec3 way_out = normalize(mat3(MODEL_MATRIX) * out_way);
		vec3 side_way = cross(axis, way_out);
		way_out = normalize(way_out + side_way * 0.9 * (fract(own * 17.3) - 0.5));
		// How far its middle keeps from the glass (m): room for a bubble, and they lie one over the other
		float off_glass = (0.06 + 0.06 * fract(own * 61.7)) * unit;
		vec3 foot = within_glass((MODEL_MATRIX * vec4(root, 1.0)).xyz, 0.0005);
		vec3 middle = MODEL_MATRIX[3].xyz + axis * 0.35 * unit;
		vec3 lies = normalize(way_out * sin(rest.x + 0.5 * rest.y) + axis * cos(rest.x + 0.5 * rest.y));
		vec3 u0 = current_in(foot + axis * 0.3 * len * unit, middle);
		vec3 u1 = current_in(foot + lies * len * unit, middle);
		// They lie on the disc and on one another, not in it
		u0 += axis * (max(-dot(u0, axis), 0.0) + 0.35 * length(u0));
		u1 += axis * (max(-dot(u1, axis), 0.0) + 0.35 * length(u1));
		float speed = 0.5 * (length(u0) + length(u1));
		float give = GIVE_M * pow(0.05 / max(speed, 0.002), 0.667) * mix(1.3, 0.8, fract(own * 5.1));
		float along = UV.y * len;
		vec3 p = foot;
		vec3 way = axis;
		const int STEPS = 7;
		for (int i = 0; i <= STEPS; i++) {
			float x = i < STEPS ? along * (float(i) + 0.5) / float(STEPS) : along;
			float s = x / max(len, 1e-3);
			float t = rest.x + rest.y * s + 0.30 * sin(3.5 * s + TAU * own) * s;
			vec3 l = way_out * sin(t) + axis * cos(t);
			float over = x * unit / give;
			float swept = 0.80 * (1.0 - (1.0 + over) * exp(-over));
			vec3 with_it = normalize(mix(u0, u1, s) + 1e-6 * axis);
			way = normalize(mix(l, with_it, swept) + side_way * 0.35 * sin(3.0 * s + 40.0 * own) * s);
			way = along_glass(p, way, off_glass);
			if (i < STEPS) {
				p += way * along * unit / float(STEPS);
			}
		}
		p = within_glass(p, min(off_glass, 0.0005 + along * unit));
		vec3 side = normalize(cross(way, abs(dot(way, side_way)) < 0.95 ? cross(side_way, way) : axis));
		vec3 face = cross(side, way);
		float thick = mix(0.8, 1.0, open) * mix(0.8, 1.15, fract(own * 13.7));
		float r = girth(UV.y, bubble) * thick;
		float slope = (girth(min(UV.y + 0.01, 1.0), bubble) - girth(UV.y - 0.01, bubble)) * thick / (0.02 * len);
		vec3 ray = side * VERTEX.x + face * VERTEX.z;
		at = p + ray * r * unit;
		n = normalize(ray - way * clamp(slope, -6.0, 6.0));
		v_skin = vec4(UV.y, atan(VERTEX.z, VERTEX.x), bubble, own);
	}
	v_disc = VERTEX.xz;
	v_world_pos = at;
	if (section_removed(anchor)) {
		at = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

void fragment() {
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 brown = vec3(0.13, 0.085, 0.035);
	vec3 col;
	vec3 glow;
	float ao;
	float thin = 0.2;
	float edge = 1.0 - abs(dot(normalize(NORMAL), VIEW));
	if (UV.x < 0.5) {
		// The foot is smooth and often red, the disc has the colour of the tentacles and fine rays
		float v = v_skin.x;
		float rays = 0.5 + 0.5 * cos(TAU * 48.0 * v_skin.y);
		vec3 disc = mix(stem_color, brown, 0.35 * algae) * (0.8 + 0.3 * rays);
		disc = mix(disc, disc * 1.5 + 0.03, smoothstep(0.86, 0.93, v) * (1.0 - smoothstep(0.93, 0.99, v)));
		col = mix(foot_color * (0.85 + 0.3 * noise3(v_world_pos * 900.0)), disc, smoothstep(0.35, 0.58, v));
		col *= 1.0 - 0.7 * smoothstep(0.96, 1.0, v);
		glow = stem_glow * 0.4;
		ao = mix(0.35, 0.55, smoothstep(0.3, 0.5, v));
	} else {
		float v = v_skin.x;
		float bubble = v_skin.z;
		float own = v_skin.w;
		float on_ball = bubble * smoothstep(0.62, 0.74, v);
		// Fine pale lines run over the bubble to the tip, closer than the algae between them
		float lines = 0.5 + 0.5 * cos(28.0 * v_skin.y + 3.0 * noise3(vec3(v * 20.0, v_skin.y * 3.0, own * 50.0)));
		float lined = smoothstep(0.35, 0.85, lines) * smoothstep(0.02, 0.10, 1.0 - v);
		col = mix(stem_color, bubble_color, on_ball) * (0.78 + 0.35 * own);
		col = mix(col, brown, (0.30 + 0.25 * noise3(vec3(v * 12.0, v_skin.y * 2.0, own * 30.0))) * algae * (1.0 - 0.45 * on_ball));
		col = mix(col, bubble_color * 1.5 + 0.05, 0.26 * lined * on_ball);
		// Clear skin: one looks through to the dark inside, and along it at the rim
		col *= mix(1.0, mix(0.62, 1.0, smoothstep(0.0, 0.75, edge)), on_ball);
		col = mix(col, col * 1.5 + 0.03, 0.6 * edge * edge * edge);
		// A pale ring round the coloured tip, by the angle from the pole of the ball
		float pole = acos(clamp((v - (1.0 - 1.08 * BALL_R / LONG)) * LONG / BALL_R, -1.0, 1.0));
		float pale = mix(smoothstep(0.90, 0.93, v), 1.0 - smoothstep(0.22, 0.60, pole), bubble);
		col = mix(col, vec3(0.62, 0.66, 0.66), 0.45 * pale);
		float tip = mix(smoothstep(0.94, 0.98, v), 1.0 - smoothstep(0.17, 0.23, pole), bubble);
		col = mix(col, tip_color, tip);
		glow = mix(stem_glow * (0.35 + 0.65 * v) * (0.7 + 0.5 * lined * on_ball), tip_glow, tip);
		ao = mix(0.22, 1.0, smoothstep(0.05, 0.70, v));
		thin = mix(0.4, 0.75, on_ball);
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.78, 0.75, 0.70), 0.8 * bleached);
	ao *= mix(0.45, 1.0, health.y);
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	v_glow = glow * mix(0.4, 1.0, ao);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	BACKLIGHT = col * thin;
	ROUGHNESS = 0.42;
	SPECULAR = 0.3;
	EMISSION = col * ao * 0.02 * light_intensity;
}
