// Yellow tang and purple tang (reef_procgen::fish_plan). `s` runs from the snout to the end of the
// tail, `y` is the height above the middle line, both in body lengths.

const vec3 TANG_YELLOW = vec3(0.92, 0.62, 0.0);
const vec3 TANG_AMBER = vec3(0.74, 0.27, 0.0);
const vec3 TANG_VIOLET = vec3(0.055, 0.020, 0.200);

vec3 yellow_tang_skin(float s, float y) {
	vec3 c = mix(TANG_YELLOW, vec3(0.96, 0.72, 0.0), smoothstep(0.10, 0.30, y));
	// Olive and paler towards the belly and the throat
	float low = smoothstep(0.02, -0.14, y) * (1.0 - smoothstep(0.50, 0.75, s));
	c = mix(c, vec3(0.66, 0.47, 0.030), 0.55 * low);
	c = mix(c, vec3(0.84, 0.70, 0.260), 0.40 * low * (1.0 - smoothstep(0.12, 0.30, s)));
	// Warmer lips, face and root of the tail
	c = mix(c, TANG_AMBER, 0.45 * (1.0 - smoothstep(0.02, 0.07, s)));
	c = mix(c, TANG_AMBER, 0.30 * exp(-pow((s - 0.72) / 0.07, 2.0) - pow(y / 0.05, 2.0)));
	// A shade between the eye and the mouth
	c *= 1.0 - 0.22 * exp(-pow((s - 0.21) / 0.05, 2.0) - pow((y - 0.10) / 0.04, 2.0));
	// The lateral line runs high over the flank in a thin pale arc
	float arc = 0.235 - 1.15 * pow(s - 0.50, 2.0) - 1.9 * max(s - 0.55, 0.0) * (s - 0.55);
	c = mix(c, vec3(0.95, 0.74, 0.10), 0.35 * line(y - arc, 0.0022) * smoothstep(0.37, 0.41, s) * (1.0 - smoothstep(0.74, 0.79, s)));
	// The band along the side: faint by day, white at night, with a dusky patch around it
	float wob = 0.012 * (noise3(vec3(s * 40.0, y * 60.0, 3.0)) - 0.5);
	float along = smoothstep(0.37, 0.42, s) * (1.0 - smoothstep(0.60, 0.68, s));
	float band = along * (1.0 - smoothstep(0.012, 0.020, abs(y - 0.085 + 0.28 * (s - 0.41) + wob)));
	float patch_ = exp(-pow((s - 0.50) / 0.15, 2.0) - pow((y - 0.06) / 0.10, 2.0));
	c = mix(c, vec3(0.30, 0.13, 0.020), 0.55 * night * patch_);
	c = mix(c, mix(vec3(0.95, 0.75, 0.10), vec3(0.95, 0.90, 0.74), night), band * mix(0.45, 0.90, night));
	return c;
}

vec3 purple_tang_skin(float s, float y) {
	vec3 c = mix(TANG_VIOLET, vec3(0.028, 0.030, 0.260), smoothstep(0.05, 0.30, y));
	c = mix(c, vec3(0.110, 0.028, 0.210), smoothstep(-0.02, -0.16, y) * 0.8);
	// Dark dots on the head and chest run together to thin lines along the flank
	float fore = 1.0 - smoothstep(0.34, 0.48, s);
	vec2 g = vec2(s * 74.0 + 0.5 * floor(y * 74.0), y * 74.0);
	float dots = 1.0 - smoothstep(0.17, 0.31, length(fract(g) - 0.5));
	float wave = y * 74.0 + 1.4 * (noise3(vec3(s * 22.0, y * 16.0, 5.0)) - 0.5);
	float lines = smoothstep(0.62, 0.90, 0.5 + 0.5 * cos(TAU * wave));
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(y * 74.0));
	c = mix(c, vec3(0.022, 0.006, 0.060), 0.62 * fine * mix(lines, dots, fore) * smoothstep(0.03, 0.08, s));
	c = mix(c, vec3(0.30, 0.16, 0.10), 0.45 * (1.0 - smoothstep(0.015, 0.05, s)));
	// The tail is yellow from its root on
	return mix(c, TANG_YELLOW, smoothstep(0.815, 0.832, s + 0.10 * abs(y)));
}

// The blade that gives surgeonfishes their name lies in a groove at the root of the tail.
void tang_blade(float s, float y, inout vec3 c, inout float rough) {
	vec2 q = vec2((s - 0.796) / 0.022, (y + 0.004) / 0.0062);
	float r = length(vec2(q.x, q.y * (1.0 + 0.45 * q.x)));
	c = mix(c, c * 0.45, 0.8 * (1.0 - smoothstep(1.0, 1.5, r)));
	float blade = 1.0 - smoothstep(0.75, 0.95, r);
	c = mix(c, vec3(0.94, 0.90, 0.80), blade);
	rough = mix(rough, 0.18, blade);
}

vec3 tang_eye(vec2 at) {
	float r = length(at);
	// The pupil is a little higher than wide
	float pupil = length(vec2(1.12 * (at.x - 0.10 * gaze.x), at.y - 0.08 * gaze.y));
	float fibre = noise3(vec3(atan(at.y, at.x) * 9.0, r * 5.0, 3.0));
	vec3 iris = mix(vec3(0.060, 0.026, 0.004), vec3(0.20, 0.10, 0.010), fibre);
	iris = mix(iris, vec3(0.62, 0.38, 0.030), smoothstep(0.62, 0.50, pupil));
	vec3 rim = species == 1 ? vec3(0.66, 0.46, 0.020) : vec3(0.10, 0.050, 0.20);
	iris = mix(iris, rim, smoothstep(0.74, 0.86, r));
	return mix(vec3(0.002), iris, smoothstep(0.46, 0.49, pupil));
}

// Colour and cover of a fin; `ray` is 1 on a ray.
vec4 tang_fin(int part, float u, float h, float s, float ray) {
	if (species == 1) {
		vec3 c = mix(TANG_YELLOW, vec3(0.96, 0.72, 0.0), h);
		c = mix(c * vec3(0.80, 0.74, 0.8), c, ray);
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
		vec3 c = mix(TANG_VIOLET * 1.4, TANG_YELLOW, smoothstep(0.35, 0.65, h));
		return vec4(c, mix(0.28, 0.80, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	vec3 c = mix(TANG_VIOLET, vec3(0.045, 0.040, 0.36), 0.5 * h);
	float stripes = smoothstep(0.55, 0.9, 0.5 + 0.5 * cos(TAU * 7.0 * h));
	c = mix(c, vec3(0.020, 0.006, 0.070), 0.6 * stripes);
	c = mix(c, vec3(0.10, 0.12, 0.60), 0.6 * smoothstep(0.965, 0.99, h));
	return vec4(mix(c * 0.8, c * 1.15, ray), mix(0.88, 0.98, ray));
}
