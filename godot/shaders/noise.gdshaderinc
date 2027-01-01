// Random numbers and smooth noise, both from 0 to 1. The hashes are Dave Hoskins' "hash without sine",
// which looks the same on every graphics card. The numbers in them only scramble.

float hash21(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

// Noise with a random number at each whole place, blended smoothly between them
float noise2(vec2 x) {
	vec2 i = floor(x);
	vec2 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1, 0)), f.x),
	           mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), f.x), f.y);
}

// noise3 (w) with how it changes along each axis (xyz)
vec4 noise3_slope(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	vec3 u = f * f * (3.0 - 2.0 * f);
	vec3 du = 6.0 * f * (1.0 - f);
	float a = hash31(i);
	float b = hash31(i + vec3(1, 0, 0));
	float c = hash31(i + vec3(0, 1, 0));
	float d = hash31(i + vec3(1, 1, 0));
	float e = hash31(i + vec3(0, 0, 1));
	float g = hash31(i + vec3(1, 0, 1));
	float h = hash31(i + vec3(0, 1, 1));
	float k = hash31(i + vec3(1, 1, 1));
	// Along x at the four edges, then across
	vec4 low = vec4(a, c, e, h);
	vec4 rise = vec4(b, d, g, k) - low;
	vec4 edge = low + rise * u.x;
	vec2 near_far = mix(edge.xz, edge.yw, u.y);
	vec2 rise_x = mix(rise.xz, rise.yw, u.y);
	return vec4(
		du.x * mix(rise_x.x, rise_x.y, u.z),
		du.y * mix(edge.y - edge.x, edge.w - edge.z, u.z),
		du.z * (near_far.y - near_far.x),
		mix(near_far.x, near_far.y, u.z));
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
