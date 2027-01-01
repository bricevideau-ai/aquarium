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

// hash31 at the eight corners of the cube from the whole place `i`: those below (x = 0 1 0 1, y = 0 0 1 1) and
// those above (z = 1). They share most of the sums, and noise is most of what the shader of the rock does.
void corners(vec3 i, out vec4 low, out vec4 high) {
	vec2 x = fract(vec2(i.x, i.x + 1.0) * 0.1031);
	vec2 y = fract(vec2(i.y, i.y + 1.0) * 0.1031);
	vec2 z = fract(vec2(i.z, i.z + 1.0) * 0.1031);
	vec4 xy = x.xyxy + y.xxyy;
	vec4 both = x.xyxy * y.xxyy + 33.33 * xy;
	vec4 d = both + z.x * (xy + 33.33);
	low = fract((xy + 2.0 * d) * (z.x + d));
	d = both + z.y * (xy + 33.33);
	high = fract((xy + 2.0 * d) * (z.y + d));
}

// noise3 (w) with how it changes along each axis (xyz)
vec4 noise3_slope(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	vec3 u = f * f * (3.0 - 2.0 * f);
	vec3 du = 6.0 * f * (1.0 - f);
	vec4 down;
	vec4 above;
	corners(i, down, above);
	// Along x at the four edges, then across
	vec4 low = vec4(down.xz, above.xz);
	vec4 rise = vec4(down.yw, above.yw) - low;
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
	vec4 low;
	vec4 high;
	corners(i, low, high);
	vec4 flat_xy = mix(low, high, f.z);
	vec2 row = mix(flat_xy.xz, flat_xy.yw, f.x);
	return mix(row.x, row.y, f.y);
}
