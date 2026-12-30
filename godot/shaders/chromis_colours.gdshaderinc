// Blue-green chromis (reef_procgen::fish_plan_more::CHROMIS). `s` runs from the snout to the end of the tail, `y` is
// the height above the middle line, both in body lengths.

vec3 chromis_skin(float s, float y) {
	// Shiny scales: blue from one side, green from another
	vec2 g = vec2(s * 44.0, y * 50.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(g.x));
	float rim = smoothstep(0.26, 0.47, length((fract(g) - vec2(0.0, 0.5)) * vec2(0.5, 0.95)));
	float own = mix(0.5, hash21(floor(g)), fine);
	float t = clamp(0.35 + 0.5 * seed + 0.30 * (own - 0.5) - 1.2 * y, 0.0, 1.0);
	vec3 c = mix(vec3(0.050, 0.42, 0.40), vec3(0.060, 0.36, 0.62), t);
	c = mix(c, vec3(0.16, 0.44, 0.24), 0.55 * smoothstep(0.02, 0.15, y));
	c = mix(c, vec3(0.50, 0.68, 0.72), 0.75 * smoothstep(-0.02, -0.13, y));
	c *= 1.0 - 0.28 * rim * fine * smoothstep(0.17, 0.24, s);
	// A bright blue line from the lip to the eye
	c = mix(c, vec3(0.03, 0.50, 0.95), 0.85 * line(y - 0.012 + 0.10 * s, 0.0040) * (1.0 - smoothstep(0.05, 0.065, s)));
	return c;
}

vec3 chromis_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.26, 0.48, 0.48), vec3(0.50, 0.66, 0.62), noise3(vec3(at * 5.0, 1.0)));
	iris = mix(iris, vec3(0.04, 0.40, 0.55), smoothstep(0.76, 0.90, r));
	iris = mix(iris, vec3(0.05, 0.10, 0.12), 0.7 * (1.0 - smoothstep(0.03, 0.07, abs(r - 0.72))));
	return mix(vec3(0.002), iris, smoothstep(0.46, 0.50, pupil));
}

vec4 chromis_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 blue = vec3(0.10, 0.42, 0.62);
	if (part == 6) {
		return vec4(vec3(0.45, 0.62, 0.66), mix(0.05, 0.38, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		return vec4(vec3(0.42, 0.60, 0.80), mix(0.45, 0.85, ray));
	}
	if (part == 5) {
		// The two lobes are blue, the middle is clear
		float lobe = smoothstep(0.30, 0.10, min(u, 1.0 - u));
		return vec4(mix(vec3(0.30, 0.46, 0.44), vec3(0.03, 0.42, 0.62), lobe), mix(mix(0.92, mix(0.24, 0.85, lobe), smoothstep(0.1, 0.6, h)), 0.90, ray));
	}
	vec3 c = part == 4 ? vec3(0.30, 0.44, 0.74) : mix(vec3(0.20, 0.44, 0.36), blue, smoothstep(0.75, 0.95, h));
	float hind = smoothstep(0.35, 0.75, u);
	return vec4(c, mix(mix(0.80, 0.30, hind * smoothstep(0.1, 0.6, h)), 0.92, ray));
}
