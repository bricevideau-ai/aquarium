// Yellow wrasse (reef_procgen::fish_plan_more::YELLOW_WRASSE): bright yellow with one to three ringed black spots on the
// back fin, and a male (`leads`) that is more orange, with green lines on its head. `s` runs from the snout to the end
// of the tail, `y` is the height above the middle line, both in body lengths.

const vec3 CHRYSUS_YELLOW = vec3(0.92, 0.66, 0.0);
const vec3 CHRYSUS_GREEN = vec3(0.34, 0.60, 0.03);

vec3 yellow_wrasse_skin(float s, float y) {
	vec3 ground = mix(CHRYSUS_YELLOW, vec3(0.86, 0.42, 0.0), 0.75 * leads);
	vec3 c = mix(ground, ground * vec3(0.86, 0.88, 1.0), smoothstep(0.02, 0.12, y));
	c = mix(c, vec3(0.94, 0.74, 0.10), 0.5 * smoothstep(-0.03, -0.10, y));
	// Large thin scales
	vec2 g = vec2(s * 38.0, y * 48.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float rim = smoothstep(0.32, 0.48, length((fract(g) - vec2(0.0, 0.5)) * vec2(0.5, 0.95)));
	c *= 1.0 - 0.15 * rim * (1.0 - smoothstep(0.25, 0.8, fwidth(g.x))) * smoothstep(0.20, 0.26, s);
	// Wavy lines on the head: faint in females
	float head = 1.0 - smoothstep(0.19, 0.24, s - 0.3 * y);
	float wave = y * 30.0 + 2.6 * (noise3(vec3(s * 24.0, y * 20.0, 5.0 + 9.0 * seed)) - 0.5);
	float lines = smoothstep(0.42, 0.62, 0.5 + 0.5 * cos(TAU * wave));
	c = mix(c, mix(vec3(0.84, 0.24, 0.03), CHRYSUS_GREEN, lines), head * mix(0.10, 0.85, leads));
	// A small dark spot behind the eye
	return mix(c, vec3(0.10, 0.07, 0.01), 0.8 * (1.0 - leads) * (1.0 - smoothstep(0.0040, 0.0065, length(vec2(s - 0.140, y - 0.026)))));
}

vec3 yellow_wrasse_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.80, 0.58, 0.04), vec3(0.88, 0.72, 0.20), noise3(vec3(at * 6.0, 1.0)));
	iris = mix(iris, vec3(0.22, 0.40, 0.05), 1.0 - smoothstep(0.03, 0.08, abs(r - 0.76)));
	return mix(vec3(0.002), iris, smoothstep(0.42, 0.46, pupil));
}

float chrysus_spot(float s, float at, float y, float high, float r, inout vec3 c) {
	float d = length(vec2(s - at, y - high)) / r;
	c = mix(c, vec3(0.86, 0.86, 0.60), 1.0 - smoothstep(1.35, 1.55, d));
	float black = 1.0 - smoothstep(0.85, 1.05, d);
	c = mix(c, vec3(0.004), black);
	return black;
}

vec4 yellow_wrasse_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 ground = mix(CHRYSUS_YELLOW, vec3(0.86, 0.38, 0.0), 0.7 * leads);
	vec3 c = mix(ground * vec3(0.9, 0.9, 1.0), ground, ray);
	if (part == 6) {
		return vec4(c, mix(0.08, 0.50, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 5) {
		c = mix(c, vec3(0.50, 0.46, 0.30), smoothstep(0.35, 0.95, h));
		return vec4(c, mix(mix(0.95, 0.16, smoothstep(0.15, 0.75, h)), mix(0.97, 0.62, h), ray));
	}
	float spots = 0.0;
	if (part == 3) {
		spots = chrysus_spot(s, 0.250, y, 0.141, 0.0080, c);
		if (leads < 0.5) {
			spots = max(spots, chrysus_spot(s, 0.470, y, 0.140, 0.0085, c));
		}
	}
	c = mix(c, vec3(0.80, 0.24, 0.02), 0.6 * smoothstep(0.45, 0.60, h) * (1.0 - smoothstep(0.72, 0.84, h)) * (1.0 - spots) * mix(0.3, 1.0, leads));
	return vec4(c, max(mix(0.72, 0.95, ray), spots));
}
