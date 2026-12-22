shader_type spatial;
render_mode depth_draw_opaque;

// Black sea cucumber and its pellets (reef_procgen::cucumber). UV2 = (part, place along the
// organ), UV = (random number of the organ, how bare of sand), COLOR = where the organ sits.
// The body lies straight in the mesh, head at z = 0 and tail at z = -1; it is bent here along
// `spine`, the ground under it from head to tail (world metres).
// For pellets (`bent` off) INSTANCE_CUSTOM = (random number, age 0..1).

const int SPINE = 17;

uniform bool bent = true;
uniform vec4 spine[17];
uniform float body_length = 0.08;
// Distance crawled, in body lengths: the wave of its crawl goes with it
uniform float walked = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;
varying float v_seed;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
	               mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
	           mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
	               mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

vec3 knot(int i) {
	if (i < 0) {
		return 2.0 * spine[0].xyz - spine[1].xyz;
	}
	if (i >= SPINE) {
		return 2.0 * spine[SPINE - 1].xyz - spine[SPINE - 2].xyz;
	}
	return spine[i].xyz;
}

// Ground under the body at `s`, and the direction towards the head.
void body_at(float s, out vec3 at, out vec3 ahead) {
	float u = clamp(s, 0.0, 1.0) * float(SPINE - 1);
	int i = min(int(u), SPINE - 2);
	float t = u - float(i);
	vec3 a = knot(i - 1);
	vec3 b = knot(i);
	vec3 c = knot(i + 1);
	vec3 d = knot(i + 2);
	at = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
	vec3 back = 0.5 * (c - a + t * (2.0 * (2.0 * a - 5.0 * b + 4.0 * c - d)
		+ 3.0 * t * (3.0 * (b - c) + d - a)));
	ahead = -normalize(back + vec3(1e-7, 0.0, 0.0));
	at += ahead * (clamp(s, 0.0, 1.0) - s) * body_length;
}

void vertex() {
	int part = int(UV2.x + 0.5);
	v_local = VERTEX;
	v_seed = UV.x;
	vec3 origin = MODEL_MATRIX[3].xyz;
	if (bent) {
		vec3 seat = vec3(COLOR.r - 0.5, COLOR.g, -COLOR.b);
		vec3 p = VERTEX;
		if (part == 3) {
			// Each tentacle in turn is drawn in to be licked clean
			float beat = sin(TIME * 0.35 + UV.x * 40.0);
			float pull = 0.45 * smoothstep(0.55, 1.0, beat);
			vec3 lift = vec3(0.0, 0.020 * pull * UV2.y, 0.0);
			p = mix(p, seat, pull * step(0.01, distance(p, seat))) + lift;
		}
		// Rings of muscle tighten in slow waves from tail to head
		float s_seat = -seat.z;
		float squeeze = 1.0 + 0.035 * sin(6.283 * (3.0 * s_seat + 2.0 * walked) + 0.25 * TIME)
			* smoothstep(0.0, 0.2, s_seat);
		if (part != 3) {
			p += vec3(seat.x, seat.y - 0.03, 0.0) * (squeeze - 1.0);
		}
		vec3 at;
		vec3 ahead;
		body_at(-p.z, at, ahead);
		vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), ahead));
		vec3 up = cross(ahead, right);
		VERTEX = at + (right * p.x + up * p.y) * body_length;
		NORMAL = right * NORMAL.x + up * NORMAL.y + ahead * NORMAL.z;
		origin = spine[SPINE / 2].xyz;
	} else {
		// Mucus gives way and the pellet slumps
		v_seed = fract(UV.x + INSTANCE_CUSTOM.r);
		float slump = INSTANCE_CUSTOM.g * INSTANCE_CUSTOM.g;
		VERTEX.y *= 1.0 - 0.45 * slump;
		VERTEX.xz *= 1.0 + 0.30 * slump;
	}
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (section_removed(origin)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	int part = int(UV2.x + 0.5);
	vec3 lp = v_local * 80.0;
	vec3 col;
	float rough;
	float sss = 0.0;
	float bump_h = 0.0;
	float ao = 1.0;
	float spec = 0.5;
	if (part == 1) {
		// Aragonite sand: cream, white and a few brown bits
		col = mix(vec3(0.27, 0.225, 0.16), vec3(0.50, 0.45, 0.36), fract(v_seed * 7.31));
		if (!bent) {
			col *= 1.4;
		}
		col = mix(col, vec3(0.20, 0.13, 0.07), step(0.90, fract(v_seed * 23.7)));
		col *= 0.85 + 0.3 * noise3(lp * 6.0);
		rough = 0.85;
		spec = 0.25;
		sss = 0.1;
		if (UV2.y < 0.1) {
			col *= 0.45;
		}
	} else {
		// Black skin, brownish where light grazes it, slick with mucus
		float mott = noise3(lp * 1.7);
		col = mix(vec3(0.0055, 0.0045, 0.0050), vec3(0.020, 0.0125, 0.0105), mott * mott);
		rough = 0.42 + 0.18 * noise3(lp * 3.0);
		bump_h = noise3(lp * vec3(2.5, 2.5, 5.0)) + 0.5 * noise3(lp * 9.0);
		if (part == 0) {
			// Dust of silt between the grains
			float silt = (1.0 - UV.y) * smoothstep(0.20, 0.75,
				0.6 * noise3(lp * 2.2) + 0.4 * noise3(lp * 11.0));
			col = mix(col, vec3(0.21, 0.175, 0.13) * (0.6 + 0.8 * noise3(lp * 26.0)), 0.70 * silt);
			rough = mix(rough, 0.9, silt);
		} else if (part == 2) {
			// Tube feet end in a pale sucker
			col = mix(col * 1.3, vec3(0.13, 0.10, 0.085), smoothstep(0.55, 0.75, UV2.y) * step(v_local.y, 0.02));
		} else {
			col *= 1.4;
			col = mix(col, vec3(0.045, 0.030, 0.026), smoothstep(0.6, 1.0, UV2.y) * 0.6);
		}
		sss = 0.05;
	}
	if (bent) {
		// The side towards the ground sees little light
		ao = mix(0.30, 1.0, smoothstep(0.0, 0.09, v_local.y));
	} else {
		ao = mix(0.40, 1.0, smoothstep(0.0, 1.3, v_local.y));
	}
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(bump_h) + cross(wn, dpdx) * dFdy(bump_h);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00010, vec3(-0.5), vec3(0.5));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = spec;
	SSS_STRENGTH = sss;
	EMISSION = col * ao * 0.02 * light_intensity;
}
