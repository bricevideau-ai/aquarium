// Foxface (reef_procgen::fish_plan_more::FOXFACE). `s` runs from the snout to the end of the tail, `y` is the height
// above the middle line, both in body lengths.

const vec3 FOX_YELLOW = vec3(0.88, 0.57, 0.0);
const vec3 FOX_BLACK = vec3(0.012, 0.010, 0.012);
const vec3 FOX_WHITE = vec3(0.70, 0.74, 0.76);

vec3 foxface_skin(float s, float y) {
	vec3 c = mix(FOX_YELLOW, vec3(0.80, 0.50, 0.0), smoothstep(0.02, 0.18, y));
	c = mix(c, vec3(0.90, 0.64, 0.02), smoothstep(-0.04, -0.17, y));
	float wob = 0.012 * (noise3(vec3(s * 60.0, y * 60.0, 4.0)) - 0.5);
	// White from the mask to behind the gill cover, then brown black on the chest
	float white = 1.0 - smoothstep(-0.006, 0.006, s - 0.372 + 0.45 * max(y - 0.09, 0.0) + 0.10 * max(-0.05 - y, 0.0) + wob);
	c = mix(c, mix(FOX_WHITE, FOX_WHITE * 0.88, noise3(vec3(s * 210.0, y * 210.0, 1.0))), white);
	float chest = smoothstep(-0.006, 0.006, -0.088 + 0.55 * max(s - 0.17, 0.0) + 0.35 * max(0.12 - s, 0.0) - y + wob);
	chest *= 1.0 - smoothstep(-0.006, 0.006, s - 0.306 - 0.75 * (y + 0.02) + wob);
	c = mix(c, FOX_BLACK, chest * smoothstep(0.10, 0.12, s));
	// The mask: a broad band from the mouth through the eye to the first spines
	float mid = -0.006 + 0.52 * s;
	float wide = mix(0.026, 0.060, smoothstep(0.03, 0.22, s));
	float mask = 1.0 - smoothstep(-0.003, 0.003, abs(y - mid) - wide + 0.5 * wob);
	mask *= 1.0 - smoothstep(-0.005, 0.005, s - 0.302 + wob);
	c = mix(c, FOX_BLACK, max(mask, 1.0 - smoothstep(0.02, 0.035, s)));
	// Dusky above, between mask and forehead
	c = mix(c, vec3(0.16, 0.13, 0.06), 0.7 * smoothstep(0.002, 0.012, y - mid - wide - 0.014) * (1.0 - smoothstep(0.20, 0.28, s)));
	// Some have a black spot under the back
	if (seed > 0.5) {
		float spot = length(vec2((s - 0.60) / 0.030, (y - 0.090) / 0.022)) + 8.0 * wob;
		c = mix(c, FOX_BLACK, 0.92 * (1.0 - smoothstep(0.85, 1.05, spot)));
	}
	// Asleep it is mottled brown
	float mottle = smoothstep(0.40, 0.62, noise3(vec3(s * 13.0, y * 13.0, 7.0)));
	return mix(c, mix(vec3(0.19, 0.12, 0.05), vec3(0.42, 0.34, 0.20), mottle), 0.75 * night * smoothstep(0.30, 0.40, s));
}

vec3 foxface_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.030, 0.022, 0.018), vec3(0.12, 0.08, 0.04), noise3(vec3(at * 8.0, 1.0)));
	iris = mix(iris, vec3(0.50, 0.46, 0.40), 0.6 * (1.0 - smoothstep(0.02, 0.05, abs(pupil - 0.55))));
	return mix(vec3(0.002), iris, smoothstep(0.49, 0.52, pupil));
}

vec4 foxface_fin(int part, float u, float h, float s, float y, float ray) {
	if (part == 6) {
		return vec4(mix(vec3(0.55, 0.58, 0.60), vec3(0.76, 0.78, 0.78), ray), mix(0.22, 0.85, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		return vec4(mix(FOX_WHITE * 0.7, FOX_WHITE, ray), mix(0.60, 0.95, ray));
	}
	vec3 c = mix(FOX_YELLOW * vec3(0.80, 0.78, 1.0), FOX_YELLOW * 1.05, ray);
	float hind = part == 5 ? smoothstep(0.3, 0.9, h) : smoothstep(0.55, 0.75, u) * smoothstep(0.2, 0.8, h);
	c = mix(c, mix(vec3(0.24, 0.17, 0.07), c, ray), 0.6 * night);
	return vec4(c, mix(mix(0.95, 0.66, hind), 0.98, ray));
}
