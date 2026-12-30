// Clownfish (reef_procgen::fish_plan::CLOWNFISH). `s` runs from the snout to the end of the tail, `y`
// is the height above the middle line, both in body lengths.

const vec3 CLOWN_BLACK = vec3(0.006, 0.004, 0.006);

// White bands with black edges: x how white, y how black. They run up onto the fins.
vec2 clown_bands(float s, float y) {
	float wob = 0.010 * (noise3(vec3(s * 14.0, y * 22.0, 11.0 + 31.0 * seed)) - 0.5);
	s += wob;
	// Behind the eye, bowed back at mid height, leaning forward at the throat
	float bow = 0.030 * (1.0 - smoothstep(0.0, 0.11, abs(y)));
	float head = max(0.145 + bow + 0.25 * min(y + 0.02, 0.0) - s, s - (0.235 + bow + 0.50 * min(y + 0.03, 0.0)));
	// The middle one is broad, bulges towards the head at mid height, and leans back up the dorsal fin
	float bulge = 0.080 * exp(-pow(y / 0.095, 2.0));
	float back = 0.42 * max(y - 0.03, 0.0);
	float middle = max(0.470 - bulge + 0.38 * max(y - 0.03, 0.0) - s, s - (0.555 + back + 0.10 * max(-y, 0.0)));
	float tail = max(0.752 - s, s - 0.838);
	float d = min(head, min(middle, tail));
	float e = fwidth(d) + 0.0015;
	float edge = 0.009 + 0.010 * smoothstep(0.35, 0.95, seed);
	return vec2(1.0 - smoothstep(-e, e, d), (1.0 - smoothstep(edge - e, edge + e, d)));
}

// Between the bands: orange, in some fish with a brown to nearly black back
vec3 clown_ground(float s, float y) {
	vec3 c = mix(vec3(0.86, 0.062, 0.0), vec3(0.90, 0.120, 0.001), smoothstep(0.02, -0.14, y));
	c = mix(c, vec3(0.90, 0.105, 0.0), 1.0 - smoothstep(0.10, 0.17, s));
	float dark = smoothstep(0.45, 1.0, seed) * smoothstep(0.17, 0.25, s) * (1.0 - smoothstep(0.72, 0.80, s));
	float cloud = 0.05 * (noise3(vec3(s * 16.0, y * 16.0, 2.0)) - 0.5);
	return mix(c, vec3(0.100, 0.022, 0.016), 0.93 * dark * smoothstep(-0.09, 0.07, y + cloud));
}

vec3 clown_skin(float s, float y) {
	vec3 c = clown_ground(s, y);
	// Rows of small scales, each a little darker at its edge
	vec2 g = vec2(s * 62.0, y * 74.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	vec2 in_scale = fract(g) - vec2(0.0, 0.5);
	float rim = smoothstep(0.30, 0.46, length(in_scale * vec2(0.5, 0.95)));
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(s * 62.0));
	c *= 1.0 - 0.16 * rim * fine * smoothstep(0.18, 0.26, s);
	vec2 band = clown_bands(s, y);
	c = mix(c, CLOWN_BLACK, band.y);
	vec3 white = mix(vec3(0.86, 0.89, 0.92), vec3(0.62, 0.72, 0.86), smoothstep(-0.02, -0.16, y));
	c = mix(c, white * (1.0 - 0.05 * rim * fine), band.x);
	// Lips and the scales over the root of the tail
	return mix(c, c * 0.6, line(length(vec2(s - 0.034, y + 0.010)) - 0.004, 0.002) * 0.4);
}

vec3 clown_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	// A thin bright ring around the pupil, then dark brown to orange
	vec3 iris = mix(vec3(0.14, 0.020, 0.004), vec3(0.52, 0.060, 0.004), smoothstep(0.62, 0.90, r));
	iris = mix(iris, vec3(0.60, 0.20, 0.03), 1.0 - smoothstep(0.020, 0.045, abs(pupil - 0.56)));
	return mix(vec3(0.002), iris, smoothstep(0.50, 0.53, pupil));
}

vec4 clown_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 c = clown_ground(min(s, 0.72), part == 3 ? y - 0.05 : y);
	if (part == 5 || part == 6 || part == 7) {
		c = vec3(0.90, 0.085, 0.0);
	}
	c = mix(c * 0.82, c * 1.05, ray);
	if (part == 3 || part == 4 || part == 5) {
		// The band round the root of the tail does not go up the other fins
		vec2 band = clown_bands(part == 5 ? s : min(s, 0.72), y);
		c = mix(c, CLOWN_BLACK, band.y);
		c = mix(c, vec3(0.82, 0.86, 0.91), band.x);
	}
	// A black margin, broad on the soft fins and thin on the spiny half of the back, and a clear rim
	float broad = part == 3 ? mix(0.20, 0.42, smoothstep(0.50, 0.66, u)) : part == 6 ? 0.26 : part == 5 ? 0.24 : 0.36;
	broad *= 0.8 + 0.5 * seed;
	float ends = (part == 3 || part == 4) ? smoothstep(0.0, 0.10, u) : 1.0;
	if (part == 5) {
		// It follows the round edge up to the corners
		broad = mix(0.75, broad, smoothstep(0.0, 0.16, min(u, 1.0 - u)));
	}
	float from = 1.0 - broad * ends;
	float black = smoothstep(from - 0.05, from + 0.05, h + 0.05 * (ray - 0.5));
	c = mix(c, CLOWN_BLACK, black);
	float rim = smoothstep(0.945, 0.965, h);
	c = mix(c, vec3(0.55, 0.68, 0.85), rim);
	float thin = part == 6 ? 0.70 : 0.93;
	return vec4(c, mix(mix(thin, 0.985, max(ray, black)), 0.42, rim));
}
