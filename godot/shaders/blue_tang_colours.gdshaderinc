// Blue tang (reef_procgen::fish_plan_more::BLUE_TANG). `s` runs from the snout to the end of the tail, `y` is the
// height above the middle line, both in body lengths.

const vec3 HEPATUS_BLUE = vec3(0.010, 0.085, 0.78);
const vec3 HEPATUS_BLACK = vec3(0.004, 0.005, 0.014);
const vec3 HEPATUS_YELLOW = vec3(0.90, 0.74, 0.0);

// The yellow wedge that runs from the tail into the black
float hepatus_wedge(float s, float y) {
	float wide = mix(0.0, 0.048, smoothstep(0.66, 0.84, s));
	float wob = 0.006 * (noise3(vec3(s * 90.0, y * 90.0, 2.0)) - 0.5);
	return smoothstep(0.004, -0.004, abs(y - 0.002) - wide + wob) * smoothstep(0.655, 0.675, s);
}

vec3 blue_tang_skin(float s, float y) {
	vec3 c = mix(HEPATUS_BLUE, vec3(0.020, 0.19, 0.86), smoothstep(0.02, -0.16, y));
	c = mix(c, vec3(0.018, 0.12, 0.82), 1.0 - smoothstep(0.10, 0.28, s));
	// Fine dark freckles on the face
	vec2 g = vec2(s * 120.0, y * 120.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(s * 120.0));
	float dots = (1.0 - smoothstep(0.20, 0.36, length(fract(g) - 0.5 + 0.3 * (noise3(vec3(floor(g), 1.0)) - 0.5)))) * fine;
	c = mix(c, vec3(0.008, 0.028, 0.16), 0.55 * dots * (1.0 - smoothstep(0.10, 0.20, s)) * smoothstep(0.01, 0.03, s));

	// The black palette: a band from the eye along the back that widens to the hind half and hooks round an oval
	float back = 0.183 - 1.15 * pow(max(s - 0.33, 0.0), 2.0) - 0.9 * pow(max(0.30 - s, 0.0), 2.0) * 3.2;
	float low = mix(0.135, -0.012, smoothstep(0.215, 0.31, s));
	low = mix(low, -0.045, smoothstep(0.35, 0.66, s));
	low = mix(low, 0.096 + 0.9 * (s - 0.125), 1.0 - smoothstep(0.155, 0.19, s));
	float black = smoothstep(low - 0.003, low + 0.003, y) * (1.0 - smoothstep(back - 0.004, back + 0.001, y));
	black *= smoothstep(0.112, 0.120, s);
	// The oval that it leaves free
	vec2 o = vec2(s - 0.390, y - 0.080 + 0.13 * (s - 0.390));
	float oval = length(vec2(o.x / 0.098, o.y / 0.040));
	black *= smoothstep(0.96, 1.03, oval);
	// The hook ends at the blue behind the gill cover
	float cheek = length(vec2((s - 0.215) / 0.062, (y - 0.080) / 0.055));
	black *= mix(smoothstep(0.95, 1.05, cheek), 1.0, step(0.30, s));
	c = mix(c, HEPATUS_BLACK, black);
	return mix(c, HEPATUS_YELLOW, hepatus_wedge(s, y));
}

vec3 blue_tang_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.010, 0.012, 0.030), vec3(0.030, 0.060, 0.20), smoothstep(0.70, 0.95, r));
	iris = mix(iris, vec3(0.28, 0.20, 0.08), 0.7 * (1.0 - smoothstep(0.03, 0.06, abs(pupil - 0.56))));
	return mix(vec3(0.002), iris, smoothstep(0.50, 0.53, pupil));
}

vec4 blue_tang_fin(int part, float u, float h, float s, float y, float ray) {
	if (part == 5) {
		// Yellow between two black edges
		float edge = min(u, 1.0 - u);
		vec3 c = mix(HEPATUS_YELLOW * vec3(0.85, 0.85, 1.0), HEPATUS_YELLOW, ray);
		c = mix(HEPATUS_BLACK, c, smoothstep(0.10, 0.13, edge + 0.02 * (h - 0.5)));
		return vec4(c, mix(mix(0.97, 0.70, smoothstep(0.4, 0.95, h)), 0.98, ray));
	}
	if (part == 6) {
		// Blue with a yellow leading edge and tip
		vec3 c = mix(HEPATUS_BLUE, HEPATUS_YELLOW, max(smoothstep(0.16, 0.06, u), smoothstep(0.72, 0.90, h)));
		return vec4(c, mix(0.34, 0.86, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		return vec4(mix(vec3(0.02, 0.22, 0.80), HEPATUS_BLACK, smoothstep(0.80, 0.95, h)), mix(0.70, 0.96, ray));
	}
	// Blue with slanting dark rays and a black margin
	vec3 c = mix(HEPATUS_BLUE * 0.35, vec3(0.018, 0.15, 0.90), 1.0 - 0.8 * ray);
	c = mix(c, HEPATUS_BLACK, smoothstep(0.70, 0.80, h));
	return vec4(c, 0.97);
}
