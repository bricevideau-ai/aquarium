// Royal gramma (reef_procgen::fish_plan_more::ROYAL_GRAMMA). `s` runs from the snout to the end of the tail, `y` is
// the height above the middle line, both in body lengths.

const vec3 GRAMMA_VIOLET = vec3(0.145, 0.004, 0.58);
const vec3 GRAMMA_GOLD = vec3(0.88, 0.45, 0.004);

// How golden it is at `s`: gold spots on the scales grow together from the middle of the body on
float gramma_gold(float s, float y) {
	float share = smoothstep(0.40, 0.66, s + 0.12 * abs(y));
	vec2 g = vec2(s * 46.0, y * 52.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float d = length((fract(g) - 0.5) * vec2(1.0, 1.05));
	float spot = 1.0 - smoothstep(-0.05, 0.05, d - 0.82 * pow(share, 1.2));
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(g.x));
	return mix(share, spot, fine) * smoothstep(0.38, 0.44, s);
}

vec3 gramma_skin(float s, float y) {
	vec3 c = mix(GRAMMA_VIOLET, vec3(0.075, 0.008, 0.62), smoothstep(0.02, 0.14, y));
	c = mix(c, vec3(0.190, 0.004, 0.46), smoothstep(-0.02, -0.12, y));
	c = mix(c, GRAMMA_GOLD, gramma_gold(s, y));
	// A dark line from the mouth through the eye up to the nape, gold at its edges
	float on = -0.016 + 0.36 * (s - 0.0) + 0.9 * pow(max(s - 0.13, 0.0), 2.0);
	float along = 1.0 - smoothstep(0.19, 0.215, s);
	float ragged = 0.004 * (noise3(vec3(s * 150.0, y * 150.0, 2.0)) - 0.5);
	c = mix(c, vec3(0.60, 0.28, 0.02), 0.55 * along * line(y - on + ragged, 0.0095));
	c = mix(c, vec3(0.012, 0.004, 0.020), along * line(y - on + ragged, 0.0070));
	// Another below the eye, broken into dashes
	float below = -0.030 - 0.10 * (s - 0.03);
	return mix(c, vec3(0.50, 0.22, 0.03), 0.7 * line(y - below + ragged, 0.0030) * smoothstep(0.14, 0.15, s) * (1.0 - smoothstep(0.19, 0.21, s)));
}

vec3 gramma_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(0.86 * at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.075, 0.030, 0.62), vec3(0.16, 0.10, 0.90), noise3(vec3(at * 6.0, 1.0)));
	iris = mix(iris, vec3(0.010, 0.004, 0.018), 1.0 - smoothstep(0.13, 0.20, abs(at.y - 0.42 * at.x)));
	iris = mix(iris, vec3(0.80, 0.42, 0.04), 1.0 - smoothstep(0.02, 0.05, abs(pupil - 0.52)));
	return mix(vec3(0.002), iris, smoothstep(0.46, 0.49, pupil));
}

vec4 gramma_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 violet = mix(GRAMMA_VIOLET * 0.8, vec3(0.10, 0.030, 0.72), ray);
	if (part == 7) {
		return vec4(mix(violet, vec3(0.05, 0.06, 0.90), smoothstep(0.35, 0.10, u)), mix(0.80, 0.97, ray));
	}
	if (part == 6) {
		return vec4(mix(violet, vec3(0.46, 0.24, 0.10), 0.4 * ray), mix(0.06, 0.45, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	vec3 gold = mix(GRAMMA_GOLD * 0.80, GRAMMA_GOLD * 1.05, ray);
	if (part == 5) {
		return vec4(mix(gold, vec3(0.62, 0.50, 0.05), h), mix(mix(0.95, 0.30, smoothstep(0.25, 0.9, h)), 0.92, ray));
	}
	vec3 c = mix(violet, gold, smoothstep(0.50, 0.60, s));
	if (part == 3) {
		// The black spot on the first spines
		float spot = length(vec2((s - 0.383) / 0.034, (y - 0.193) / 0.018));
		c = mix(c, vec3(0.006, 0.002, 0.012), 1.0 - smoothstep(0.90, 1.05, spot));
	}
	c = mix(c, vec3(0.32, 0.06, 0.80), 0.8 * smoothstep(0.90, 0.95, h) * (1.0 - smoothstep(0.80, 0.90, u)));
	float hind = smoothstep(0.60, 0.80, u) * smoothstep(0.2, 0.8, h);
	return vec4(c, mix(mix(0.93, 0.55, hind), 0.97, ray));
}
