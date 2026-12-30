// Yellow watchman goby (reef_procgen::fish_plan_more::WATCHMAN_GOBY): yellow, some grey brown, with small bright blue
// dots on head and chest and faint bars. `s` runs from the snout to the end of the tail, `y` is the height above the
// middle line, both in body lengths.

vec3 goby_ground() {
	// About one in ten is of the dark form
	return mix(vec3(0.86, 0.60, 0.004), vec3(0.17, 0.125, 0.065), step(0.90, seed));
}

vec3 goby_skin(float s, float y) {
	vec3 c = goby_ground();
	c *= mix(0.82, 1.06, smoothstep(0.08, -0.06, y));
	c *= 1.0 - 0.10 * noise3(vec3(s * 30.0, y * 30.0, 2.0));
	// Four or five slanting bars
	float bars = smoothstep(0.55, 0.95, 0.5 + 0.5 * cos(TAU * (s * 6.6 + 0.5 * y)));
	c *= 1.0 - mix(0.10, 0.35, step(0.90, seed)) * bars * smoothstep(0.24, 0.32, s);
	// The dots, at odd places, ringed darker
	vec2 g = vec2(s, y) * 27.0;
	vec2 cell = floor(g);
	vec2 at = vec2(hash21(cell + 3.0), hash21(cell + 31.0)) * 0.6 + 0.2;
	float d = length(fract(g) - at);
	float here = step(0.30, hash21(cell + 77.0 + floor(seed * 50.0))) * smoothstep(0.09, 0.13, s) * (1.0 - smoothstep(0.42, 0.58, s));
	c = mix(c, c * 0.65, here * (1.0 - smoothstep(0.13, 0.20, d)));
	return mix(c, vec3(0.36, 0.80, 0.78), here * (1.0 - smoothstep(0.075, 0.115, d)));
}

vec3 goby_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.14 * gaze.x, 1.15 * at.y - 0.10 * gaze.y));
	vec3 lid = goby_ground() * 0.85;
	vec3 iris = mix(lid, vec3(0.32, 0.24, 0.05), smoothstep(0.75, 0.60, r));
	iris = mix(iris, vec3(0.70, 0.55, 0.16), 1.0 - smoothstep(0.02, 0.05, abs(pupil - 0.40)));
	return mix(vec3(0.002), iris, smoothstep(0.34, 0.37, pupil));
}

vec4 goby_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 ground = goby_ground();
	vec3 c = mix(ground * 0.85, ground * 1.05, ray);
	if (part == 2 || part == 3) {
		// Pale spots with a darker ring
		vec2 g = vec2(s, y) * 34.0;
		g.y += 0.5 * mod(floor(g.x), 2.0);
		float d = length(fract(g) - 0.5);
		c = mix(c, c * 0.6, 1.0 - smoothstep(0.26, 0.34, d));
		c = mix(c, vec3(0.72, 0.80, 0.52), 1.0 - smoothstep(0.13, 0.20, d));
	}
	float thin = part == 6 ? 0.50 : part == 7 ? 0.80 : 0.74;
	return vec4(c, mix(mix(0.95, thin, smoothstep(0.1, 0.6, h)), 0.95, ray));
}
