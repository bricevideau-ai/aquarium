// Yellow tang and purple tang (reef_procgen::fish_plan). `s` runs from the snout to the end of the
// tail, `y` is the height above the middle line, both in body lengths.

const vec3 TANG_YELLOW = vec3(0.88, 0.58, 0.0);
const vec3 TANG_AMBER = vec3(0.74, 0.27, 0.0);
const vec3 TANG_VIOLET = vec3(0.052, 0.015, 0.250);

vec3 yellow_tang_skin(float s, float y) {
	vec3 c = mix(TANG_YELLOW, vec3(0.91, 0.65, 0.0), smoothstep(0.10, 0.30, y));
	// Olive and paler towards the belly and the throat
	float low = smoothstep(0.02, -0.14, y) * (1.0 - smoothstep(0.50, 0.75, s));
	c = mix(c, vec3(0.66, 0.47, 0.030), 0.55 * low);
	c = mix(c, vec3(0.84, 0.70, 0.260), 0.40 * low * (1.0 - smoothstep(0.12, 0.30, s)));
	// Warmer lips, face and root of the tail
	c = mix(c, TANG_AMBER, 0.30 * (1.0 - smoothstep(0.01, 0.05, s)));
	c = mix(c, TANG_AMBER, 0.30 * exp(-pow((s - 0.68) / 0.07, 2.0) - pow((y - 0.01) / 0.05, 2.0)));
	// The lateral line runs high over the flank in a thin pale arc
	float arc = 0.215 - 1.15 * pow(s - 0.40, 2.0) - 1.9 * max(s - 0.48, 0.0) * (s - 0.48);
	c = mix(c, vec3(0.95, 0.74, 0.10), 0.22 * line(y - arc, 0.0022) * smoothstep(0.24, 0.28, s) * (1.0 - smoothstep(0.66, 0.71, s)));
	// The band along the side: hardly seen by day, white at night, when the whole
	// fish is darker and greyer, most of all around it
	float wob = 0.012 * (noise3(vec3(s * 40.0, y * 60.0, 3.0)) - 0.5);
	float along = smoothstep(0.27, 0.33, s) * (1.0 - smoothstep(0.55, 0.64, s));
	float band = along * (1.0 - smoothstep(0.012, 0.020, abs(y - 0.065 + 0.20 * (s - 0.32) + wob)));
	float patch_ = exp(-pow((s - 0.43) / 0.16, 2.0) - pow((y - 0.045) / 0.10, 2.0));
	c = mix(c, vec3(0.40, 0.27, 0.055), 0.65 * night);
	c = mix(c, vec3(0.20, 0.095, 0.020), 0.65 * night * patch_);
	c = mix(c, mix(vec3(0.95, 0.75, 0.10), vec3(0.95, 0.90, 0.74), night), band * mix(0.08, 0.90, night));
	return c;
}

vec3 purple_tang_skin(float s, float y) {
	vec3 c = mix(TANG_VIOLET, vec3(0.058, 0.018, 0.36), smoothstep(-0.02, 0.22, y));
	// The middle of the flank is darker
	float core = 1.0 - smoothstep(0.55, 1.0, length(vec2((s - 0.52) / 0.27, (y + 0.03) / 0.17)));
	c = mix(c, vec3(0.018, 0.008, 0.095), 0.80 * core);
	// The head is brighter, with dark dots of uneven size and place
	float fore = 1.0 - smoothstep(0.22, 0.34, s + 0.25 * max(-y - 0.08, 0.0));
	c = mix(c, vec3(0.090, 0.026, 0.42), 0.7 * fore);
	const float DOTS = 62.0;
	vec2 at = vec2(s, y) * DOTS;
	float near = 9.0;
	for (int i = -1; i <= 1; i++) {
		for (int j = -1; j <= 1; j++) {
			vec2 id = floor(at) + vec2(float(i), float(j));
			vec2 off = vec2(hash31(vec3(id, 1.0 + 40.0 * seed)), hash31(vec3(id, 2.0 + 40.0 * seed)));
			float size = 0.75 + 0.5 * hash31(vec3(id, 3.0));
			near = min(near, length(at - id - 0.5 - 0.62 * (off - 0.5)) / size);
		}
	}
	float dots = 1.0 - smoothstep(0.24, 0.36, near);
	// Behind them they run together to fine lines along the flank
	float wave = y * 82.0 + 1.4 * (noise3(vec3(s * 22.0, y * 16.0, 5.0)) - 0.5);
	float lines = smoothstep(0.55, 0.95, 0.5 + 0.5 * cos(TAU * wave));
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(y * DOTS));
	c = mix(c, vec3(0.010, 0.004, 0.050), fine * mix(0.20 * lines, 0.90 * dots, fore) * smoothstep(0.03, 0.06, s));
	c = mix(c, vec3(0.13, 0.075, 0.085), 0.7 * (1.0 - smoothstep(0.012, 0.035, s)));
	// The tail is yellow from its root on
	return mix(c, TANG_YELLOW, smoothstep(0.776, 0.788, s + 0.10 * abs(y)));
}

// The blade that gives surgeonfishes their name lies in a groove at the root of the tail.
void tang_blade(float s, float y, inout vec3 c, inout float rough) {
	vec2 q = vec2((s - 0.742) / 0.022, (y - 0.010) / 0.0062);
	float r = length(vec2(q.x, q.y * (1.0 + 0.45 * q.x)));
	c = mix(c, c * 0.45, 0.8 * (1.0 - smoothstep(1.0, 1.5, r)));
	float blade = 1.0 - smoothstep(0.75, 0.95, r);
	// White on the yellow tang; on the purple one dark like the skin around it
	c = mix(c, species == 1 ? vec3(0.94, 0.90, 0.80) : vec3(0.030, 0.018, 0.060), blade);
	rough = mix(rough, 0.18, blade);
}

vec3 tang_eye(vec2 at) {
	float r = length(at);
	// The pupil is a little higher than wide
	float pupil = length(vec2(1.12 * (at.x - 0.10 * gaze.x), at.y - 0.08 * gaze.y));
	float fibre = noise3(vec3(atan(at.y, at.x) * 9.0, r * 5.0, 3.0));
	vec3 iris;
	if (species == 1) {
		// Yellow all over, with a dark ring in it
		iris = mix(vec3(0.62, 0.40, 0.010), vec3(0.80, 0.55, 0.020), fibre);
		iris = mix(iris, vec3(0.10, 0.045, 0.004), 0.85 * line(r - 0.72, 0.05));
	} else {
		// Pale blue-grey
		iris = mix(vec3(0.30, 0.36, 0.44), vec3(0.50, 0.55, 0.60), fibre);
		iris = mix(iris, vec3(0.040, 0.035, 0.090), smoothstep(0.86, 0.97, r));
	}
	return mix(vec3(0.002), iris, smoothstep(0.46, 0.49, pupil));
}

// Colour and cover of a fin; `ray` is 1 on a ray.
vec4 tang_fin(int part, float u, float h, float s, float ray) {
	if (species == 1) {
		vec3 c = mix(TANG_YELLOW, vec3(0.91, 0.65, 0.0), h);
		c = mix(c * mix(vec3(0.97), vec3(0.78, 0.74, 0.8), smoothstep(0.1, 0.6, h)), c, ray);
		if (part == 6) {
			c = mix(c, TANG_AMBER, 0.55 * ray * (1.0 - h));
			return vec4(c, mix(0.30, 0.78, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
		}
		// Thinner and nearly clear between the hind rays of the long fins
		float clear = part == 5 ? smoothstep(0.25, 0.9, h) : smoothstep(0.35, 0.75, u) * smoothstep(0.15, 0.8, h);
		return vec4(c, mix(mix(0.97, 0.50, clear), 0.98, ray));
	}
	if (part == 5) {
		vec3 c = mix(TANG_YELLOW * vec3(0.85, 0.80, 1.0), TANG_YELLOW, ray);
		return vec4(c, mix(mix(0.97, 0.62, smoothstep(0.3, 0.9, h)), 0.98, ray));
	}
	if (part == 6) {
		// Violet at the root, yellow towards the tips
		vec3 c = mix(TANG_VIOLET * 1.4, TANG_YELLOW, smoothstep(0.35, 0.60, h));
		return vec4(c, mix(0.60, 0.92, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	vec3 c = mix(TANG_VIOLET, vec3(0.048, 0.020, 0.34), 0.5 * h);
	// Fine dark lines run along the fin
	float stripes = smoothstep(0.55, 0.9, 0.5 + 0.5 * cos(TAU * 9.0 * h));
	c = mix(c, vec3(0.012, 0.006, 0.080), 0.45 * stripes);
	c = mix(c, vec3(0.10, 0.12, 0.60), 0.6 * smoothstep(0.965, 0.99, h));
	return vec4(mix(c * 0.75, c, ray), mix(0.95, 0.99, ray));
}
