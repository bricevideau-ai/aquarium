// Flame angelfish (reef_procgen::fish_plan_more::FLAME_ANGEL). `s` runs from the snout to the end of the tail, `y` is
// the height above the middle line, both in body lengths.

const vec3 FLAME_RED = vec3(0.82, 0.018, 0.002);
const vec3 FLAME_ORANGE = vec3(0.90, 0.200, 0.004);
const vec3 FLAME_BLACK = vec3(0.010, 0.003, 0.008);
const vec3 FLAME_BLUE = vec3(0.020, 0.015, 0.80);

// Four or five bars that lean a little and thin out towards their ends, and a blotch behind the head
float flame_bars(float s, float y) {
	float wob = 0.012 * (noise3(vec3(s * 45.0, y * 28.0, 3.0 + 9.0 * seed)) - 0.5);
	float x = s - 0.075 * y - 0.35 * y * y + wob;
	float bars = 0.0;
	for (int k = 0; k < 4; k++) {
		float at = 0.522 + 0.076 * float(k) + 0.008 * (hash21(vec2(float(k), floor(seed * 97.0))) - 0.5);
		float reach = (0.225 - 0.025 * float(k)) * mix(0.9, 1.05, hash21(vec2(float(k) + 7.0, floor(seed * 97.0))));
		float wide = mix(0.0, k == 3 ? 0.012 : 0.0185, sqrt(clamp(1.0 - pow(abs(y - 0.020) / reach, 3.0), 0.0, 1.0)));
		bars = max(bars, 1.0 - smoothstep(-0.003, 0.003, abs(x - at) - wide));
	}
	vec2 b = vec2(x - 0.418 - 0.10 * (y - 0.08), y - 0.075);
	float blotch = length(vec2(b.x / 0.044, b.y / 0.125));
	return max(bars, 1.0 - smoothstep(0.90, 1.05, blotch));
}

vec3 flame_angel_skin(float s, float y) {
	// Orange between the bars, red all around
	float middle = smoothstep(0.38, 0.52, s) * (1.0 - smoothstep(0.10, 0.22, abs(y - 0.02)));
	vec3 c = mix(FLAME_RED, FLAME_ORANGE, 0.9 * middle);
	c = mix(c, vec3(0.90, 0.30, 0.010), 0.8 * smoothstep(0.74, 0.86, s));
	// Rows of small scales
	vec2 g = vec2(s * 74.0, y * 66.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float rim = smoothstep(0.28, 0.46, length((fract(g) - vec2(0.0, 0.5)) * vec2(0.5, 0.95)));
	c *= 1.0 - 0.22 * rim * (1.0 - smoothstep(0.25, 0.8, fwidth(g.x))) * smoothstep(0.26, 0.34, s);
	return mix(c, FLAME_BLACK, 0.96 * flame_bars(s, y));
}

vec3 flame_angel_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	// Dark, with two thin orange rings
	vec3 iris = vec3(0.016, 0.008, 0.022);
	iris = mix(iris, vec3(0.75, 0.20, 0.03), 1.0 - smoothstep(0.02, 0.05, abs(pupil - 0.56)));
	iris = mix(iris, vec3(0.50, 0.12, 0.05), 0.8 * (1.0 - smoothstep(0.02, 0.05, abs(r - 0.72))));
	return mix(vec3(0.002), iris, smoothstep(0.48, 0.51, pupil));
}

vec4 flame_angel_fin(int part, float u, float h, float s, float y, float ray) {
	if (part == 5) {
		vec3 c = mix(vec3(0.90, 0.30, 0.010), vec3(0.88, 0.46, 0.08), h);
		return vec4(c, mix(mix(0.95, 0.16, smoothstep(0.30, 0.85, h)), mix(0.98, 0.72, h), ray));
	}
	if (part == 6) {
		return vec4(mix(FLAME_ORANGE, FLAME_RED, ray), mix(0.24, 0.80, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		return vec4(mix(FLAME_RED, FLAME_ORANGE, 0.5 * h), mix(0.80, 0.97, ray));
	}
	// The hind tips of both long fins are striped blue and black, with a blue hem in front of them
	vec3 c = mix(FLAME_RED * 0.8, FLAME_RED, ray);
	float bars = flame_bars(s, y);
	c = mix(c, FLAME_BLACK, 0.9 * bars * (1.0 - smoothstep(0.3, 0.7, h)));
	float along = part == 3 ? s - 0.815 : s - 0.755;
	float hind = smoothstep(0.0, 0.02, along + 0.02 * (h - 0.5));
	float stripes = smoothstep(0.35, 0.60, 0.5 + 0.5 * cos(TAU * (y - 0.25 * (part == 3 ? -s : s)) * 30.0));
	c = mix(c, mix(FLAME_BLACK, FLAME_BLUE, stripes), hind);
	c = mix(c, FLAME_BLUE, smoothstep(0.93, 0.96, h) * smoothstep(0.45, 0.65, u));
	c = mix(c, FLAME_BLACK, smoothstep(0.965, 0.985, h));
	return vec4(c, mix(0.95, 0.985, ray));
}
