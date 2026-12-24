// Firefish (reef_procgen::fish), moved by the bones of reef_procgen::fish_rig. Channels are
// described in fish.rs: UV2.x = part, COLOR = (bone, second bone, weight of the second, jaw).
// The shader for the fins defines FINS (thin and see-through), the one for the body does not.

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[52];
uniform float body_length = 0.06;
// Phase and height of the ripple along the long fins
uniform vec2 ripple = vec2(0.0);
uniform float fins = 1.0;
uniform float gape = 0.0;
uniform float breath = 0.0;
uniform vec2 gaze = vec2(0.0);
uniform float seed = 0.0;
// How far a dead one has turned pale
uniform float dead = 0.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;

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

vec3 turned(vec4 q, vec3 v) {
	return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

void vertex() {
	int part = int(UV2.x + 0.5);
	int a = int(COLOR.r * 255.0 + 0.5);
	int b = int(COLOR.g * 255.0 + 0.5);
	float w = COLOR.b;
	v_local = VERTEX;
	vec3 p = VERTEX;
	if (part == 0) {
		// The lower jaw swings down and forwards, the gill covers lift
		p += COLOR.a * gape * vec3(0.0, -0.014, 0.007);
		float s = 0.40 - VERTEX.z;
		float cover = smoothstep(0.13, 0.195, s) * (1.0 - smoothstep(0.200, 0.207, s)) * smoothstep(0.045, 0.0, VERTEX.y);
		p.x += sign(VERTEX.x) * cover * 0.0035 * breath;
		p.y -= 0.004 * breath * smoothstep(0.06, 0.12, s) * (1.0 - smoothstep(0.14, 0.2, s)) * smoothstep(-0.02, -0.06, VERTEX.y);
	} else if (part == 3 || part == 4) {
		float up = part == 3 ? 1.0 : -1.0;
		float shut = (1.0 - fins) * UV.y * UV2.y;
		p.y -= up * 0.82 * shut;
		p.z -= 0.35 * shut;
		p.x += UV.y * UV2.y * ripple.y * 1.8 * sin(ripple.x - 11.0 * UV.x + (part == 3 ? 0.0 : 1.3));
	} else if (part == 5) {
		p.y *= mix(1.0, mix(0.55, 1.0, fins), UV.y);
		p.x += UV.y * UV.y * ripple.y * 0.05 * sin(ripple.x + 5.0 * UV.x);
	}
	p *= body_length;
	VERTEX = mix(turned(bones[2 * a], p) + bones[2 * a + 1].xyz,
	             turned(bones[2 * b], p) + bones[2 * b + 1].xyz, w);
	NORMAL = normalize(mix(turned(bones[2 * a], NORMAL), turned(bones[2 * b], NORMAL), w));
	v_world_pos = VERTEX;
	if (section_removed(bones[1].xyz)) {
		VERTEX = bones[1].xyz;
	}
}

// 1 on a line of half width `w` at 0
float line(float d, float w) {
	float e = fwidth(d) + 0.2 * w;
	return 1.0 - smoothstep(w - e * 0.5, w + e * 0.5, abs(d));
}

const vec3 ORANGE = vec3(0.86, 0.17, 0.016);
const vec3 MAROON = vec3(0.13, 0.014, 0.012);
const vec3 DUSK = vec3(0.030, 0.007, 0.012);
const vec3 STRIPE = vec3(0.045, 0.16, 0.12);

// Pearly in front, orange from the middle on, dusky red at the tail
vec3 flank_colour(float s, float u) {
	float wob = 0.05 * (noise3(vec3(s * 14.0, u * 3.0, seed * 30.0)) - 0.5);
	float x = s + wob + 0.05 * (0.5 - u);
	vec3 pearl = mix(vec3(0.66, 0.68, 0.70), vec3(0.50, 0.44, 0.62), smoothstep(0.18, 0.48, s) * (1.0 - 0.6 * smoothstep(0.35, 0.8, u)));
	vec3 c = mix(pearl, vec3(0.80, 0.36, 0.20), smoothstep(0.42, 0.55, x));
	c = mix(c, ORANGE, smoothstep(0.50, 0.63, x));
	c = mix(c, vec3(0.42, 0.045, 0.012), smoothstep(0.64, 0.76, x));
	// Dark specks close up into a dusky blotch before the tail
	float speck = noise3(vec3(s * 260.0, u * 60.0, seed * 9.0));
	float dusk = smoothstep(0.60, 0.82, x);
	c = mix(c, DUSK, smoothstep(0.9 - dusk, 1.55 - dusk, speck + 0.1) * 0.92);
	return c;
}

#ifndef FINS
vec3 skin(float s, float side, out float rough) {
	float u = abs(side);
	rough = 0.34;
	vec3 c = flank_colour(s, u);
	// Yellow-green face, drawn out over the nape
	vec3 yellow = mix(vec3(0.50, 0.54, 0.045), vec3(0.27, 0.46, 0.10), smoothstep(0.03, 0.12, s));
	float face = 1.0 - smoothstep(0.075, 0.20, s + 0.20 * (u - 0.25));
	c = mix(c, yellow, 0.92 * face);
	// Rosy sheen on the cheek and gill cover
	float cheek = exp(-pow((s - 0.135) / 0.035, 2.0) - pow((u - 0.56) / 0.12, 2.0));
	c = mix(c, vec3(0.78, 0.55, 0.62), 0.45 * cheek);
	// Violet stripe along the ridge before the pennant, thinly edged
	float ridge = smoothstep(0.045, 0.075, s) * (1.0 - smoothstep(0.270, 0.290, s));
	float edge = 0.055 - 0.02 * smoothstep(0.15, 0.28, s);
	c = mix(c, vec3(0.10, 0.02, 0.10), ridge * line(u - edge, 0.010));
	c = mix(c, vec3(0.26, 0.20, 0.62), ridge * (1.0 - smoothstep(edge - 0.012, edge, u)));
	// Pale blue dots behind the eye and on the shoulder
	vec2 g = vec2(s * 74.0, u * 15.0 + 0.5 * floor(s * 74.0));
	vec2 cell = floor(g);
	vec2 jitter = vec2(hash31(vec3(cell, seed * 70.0 + step(0.0, side))), hash31(vec3(cell.yx, 7.0 + seed * 70.0)));
	float dot_r = length(fract(g) - 0.5 - 0.35 * (jitter - 0.5));
	float where = smoothstep(0.095, 0.12, s) * (1.0 - smoothstep(0.20, 0.27, s)) * smoothstep(0.10, 0.17, u) * (1.0 - smoothstep(0.40, 0.55, u));
	c = mix(c, vec3(0.66, 0.90, 1.0), where * step(0.42, jitter.x) * (1.0 - smoothstep(0.16, 0.27, dot_r)) * 0.85);
	// Inside of the mouth
	vec2 q = vec2(s, v_local.y) - vec2(0.0, 0.014);
	vec2 d = vec2(0.027, -0.024);
	float off = length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0));
	c = mix(c, vec3(0.10, 0.018, 0.018), 1.0 - smoothstep(0.0008, 0.0021, off));
	// Nostril
	c = mix(c, vec3(0.03, 0.03, 0.01), 0.8 * (1.0 - smoothstep(0.0012, 0.0024, length(vec2(s - 0.027, v_local.y - 0.033)))));
	return c;
}

vec3 eye(vec2 at, out float rough) {
	rough = 0.06;
	float r = length(at);
	vec2 q = at - 0.12 * gaze;
	// The pupil comes to a slight point in front
	float pupil = length(vec2(q.x * (q.x > 0.0 ? 0.86 : 1.0), q.y));
	float a = atan(at.y, at.x);
	float fibre = noise3(vec3(a * 14.0, r * 6.0, 3.0));
	vec3 iris = mix(vec3(0.74, 0.72, 0.70), vec3(0.88, 0.86, 0.86), fibre);
	// Rosy above and below, silvery in front and behind
	iris = mix(iris, vec3(0.74, 0.24, 0.42), 0.75 * smoothstep(0.45, 0.95, abs(sin(a - 0.25))) * smoothstep(0.52, 0.66, r));
	iris = mix(iris, vec3(0.92, 0.80, 0.52), 0.8 * (1.0 - smoothstep(0.50, 0.57, pupil)));
	iris = mix(iris, vec3(0.05, 0.05, 0.03), smoothstep(0.90, 0.99, r));
	return mix(vec3(0.002), iris, smoothstep(0.455, 0.480, pupil));
}

void fragment() {
	int part = int(UV2.x + 0.5);
	float rough;
	vec3 col = part == 1 ? eye(UV, rough) : skin(UV.x, UV.y, rough);
	col = mix(col, vec3(0.62, 0.58, 0.54) * mix(0.6, 1.0, dot(col, vec3(0.33))), 0.75 * dead);
	if (part == 0) {
		// Tiny scales; a sheen of blue and violet where the skin is pearly
		vec3 at = v_local * vec3(300.0, 260.0, 260.0);
		float fade = 1.0 - smoothstep(0.3, 1.2, length(fwidth(v_local)) * 300.0);
		vec3 tilt = vec3(noise3(at), noise3(at + 17.0), noise3(at + 41.0)) - 0.5;
		vec3 n = normalize(NORMAL + 0.10 * fade * tilt);
		float ndv = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
		vec3 sheen = mix(vec3(0.70, 0.52, 0.86), vec3(0.50, 0.76, 0.92), smoothstep(0.35, 0.85, ndv));
		float pearly = smoothstep(0.08, 0.2, UV.x) * (1.0 - smoothstep(0.46, 0.60, UV.x)) * (1.0 - dead);
		col = mix(col, col * sheen * 1.25, 0.42 * pearly);
		NORMAL = n;
		// Less light from below
		col *= mix(1.0, 0.86, smoothstep(0.7, 1.0, abs(UV.y)));
	}
	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = part == 1 ? 0.6 : 0.42;
	v_caustic = water_caustic_at(v_world_pos);
}
#else
void fragment() {
	int part = int(UV2.x + 0.5);
	float u = UV.x;
	float h = UV.y;
	float s = 0.40 - v_local.z;
	float count = part == 3 ? 31.0 : part == 4 ? 29.0 : part == 5 ? 17.0 : part == 6 ? 19.0 : part == 7 ? 6.0 : 6.0;
	float beam = abs(fract(u * count) - 0.5) * 2.0;
	// Rays fork towards the edge
	float forked = abs(fract(u * count * 2.0) - 0.5) * 2.0;
	float fine = fwidth(u * count);
	float ray = mix(1.0 - smoothstep(0.10, 0.34, beam), 1.0 - smoothstep(0.10, 0.45, 1.0 - forked), smoothstep(0.45, 0.8, h));
	ray = mix(ray, 0.3, smoothstep(0.3, 0.9, fine));
	vec3 col;
	float alpha;
	if (part == 2) {
		// Creamy white with a red front edge
		col = mix(vec3(0.72, 0.76, 0.50), vec3(0.84, 0.88, 0.84), smoothstep(0.05, 0.6, h));
		alpha = mix(0.62, 0.92, ray);
		if (UV2.y < 0.5) {
			float front = 1.0 - smoothstep(0.10, 0.17, u);
			col = mix(col, vec3(0.50, 0.035, 0.015), front * (1.0 - smoothstep(0.42, 0.68, h)));
			col = mix(col, vec3(0.42, 0.62, 0.88), 0.55 * line(u - 0.24, 0.07) * (1.0 - smoothstep(0.3, 0.6, h)));
			alpha = mix(alpha, 1.0, max(front, smoothstep(0.3, 0.6, h)) * 0.8);
		} else {
			vec2 g = fract(vec2(u * 16.0, h * 5.0)) - 0.5;
			col = mix(col * 0.85, vec3(0.80, 0.95, 1.0), 1.0 - smoothstep(0.18, 0.34, length(g)));
		}
	} else if (part == 3 || part == 4) {
		// Clear and pale in front; behind, orange at the foot, a green line, a black border
		float back = part == 3 ? smoothstep(0.02, 0.42, u) : smoothstep(0.12, 0.62, u);
		vec3 pale = vec3(0.74, 0.74, 0.55);
		vec3 foot = mix(pale, flank_colour(s, part == 3 ? 0.2 : 0.8), smoothstep(0.05, 0.40, u));
		float border = mix(0.94, part == 3 ? 0.46 : 0.42, back);
		col = foot;
		vec2 g = fract(vec2(u * 31.0, h * 6.0)) - 0.5;
		col = mix(col, vec3(0.80, 0.90, 0.72), 0.55 * (1.0 - smoothstep(0.15, 0.35, length(g))) * (1.0 - smoothstep(0.15, 0.5, u)));
		float dark = smoothstep(border - 0.05, border + 0.05, h);
		col = mix(col, mix(DUSK, MAROON, 0.35 * ray), dark);
		float at_line = h - border + 0.05;
		col = mix(col, STRIPE, line(at_line, 0.055) * smoothstep(part == 3 ? 0.20 : 0.45, part == 3 ? 0.40 : 0.60, u));
		// The very rim glows orange-red
		col = mix(col, vec3(0.40, 0.05, 0.012), smoothstep(0.955, 0.985, h) * back);
		alpha = mix(mix(0.42, 0.75, ray), 0.96, max(dark, smoothstep(0.2, 0.55, u)));
		alpha = mix(alpha, 0.98, 1.0 - smoothstep(0.0, 0.10, h));
	} else if (part == 5) {
		float v = UV2.y;
		col = mix(mix(DUSK * 1.6, MAROON * 1.1, h), DUSK, smoothstep(0.35, 0.95, abs(v)) * 0.85);
		col = mix(col, MAROON * 1.3, 0.35 * ray);
		col = mix(col, STRIPE, line(abs(v) - mix(0.72, 0.10, smoothstep(0.0, 1.0, h)), 0.050) * (1.0 - smoothstep(0.80, 0.92, h)));
		col = mix(col, vec3(0.34, 0.045, 0.012), smoothstep(0.965, 0.985, h));
		alpha = mix(0.97, 0.80, smoothstep(0.6, 1.0, h) * (1.0 - ray));
	} else if (part == 6) {
		col = vec3(0.82, 0.84, 0.86);
		alpha = mix(0.07, 0.50 - 0.22 * h, ray) * (1.0 - smoothstep(0.93, 1.0, h));
	} else {
		col = mix(vec3(0.78, 0.82, 0.72), vec3(0.88, 0.90, 0.88), ray);
		alpha = mix(0.50, 0.92, ray);
	}
	col = mix(col, vec3(0.50, 0.42, 0.38), 0.6 * dead);
	ALBEDO = col;
	ALPHA = alpha;
	ROUGHNESS = 0.42;
	SPECULAR = 0.35;
	v_caustic = water_caustic_at(v_world_pos);
}
#endif
