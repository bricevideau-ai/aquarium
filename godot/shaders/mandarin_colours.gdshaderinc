// Mandarin (reef_procgen::fish_plan_more::MANDARIN): turquoise ribbons with dark blue hems that wind over orange. No two are
// alike. `s` runs from the snout to the end of the tail, `y` is the height above the middle line, both in body lengths.

const vec3 MANDARIN_ORANGE = vec3(0.50, 0.090, 0.006);
const vec3 MANDARIN_TEAL = vec3(0.006, 0.40, 0.34);
const vec3 MANDARIN_NAVY = vec3(0.006, 0.010, 0.120);
const vec3 MANDARIN_BLUE = vec3(0.006, 0.060, 0.66);

// Ribbons along the level lines of smooth noise, which close to rings and loops
vec3 mandarin_ribbons(float s, float y, float dense, vec3 ground) {
	vec3 at = vec3(s * 7.5 * dense, y * 9.0 * dense, 2.0 + 31.0 * seed);
	float n = 0.78 * noise3(at) + 0.22 * noise3(at * 1.9 + 5.0);
	float k = n * 6.6;
	float d = abs(fract(k) - 0.5);
	// The same width wherever the noise is steep or flat
	float slope = max(length(vec2(dFdx(k), dFdy(k))) / max(length(vec2(length(vec2(dFdx(s), dFdx(y))), length(vec2(dFdy(s), dFdy(y))))), 1e-6), 6.0);
	float far = d / slope;
	float soft = fwidth(s) + fwidth(y) + 0.0008;
	vec3 c = mix(ground, MANDARIN_NAVY, 1.0 - smoothstep(-soft, soft, far - 0.0140));
	return mix(c, MANDARIN_TEAL, 1.0 - smoothstep(-soft, soft, far - 0.0095));
}

vec3 mandarin_skin(float s, float y) {
	vec3 ground = mix(MANDARIN_ORANGE, vec3(0.13, 0.050, 0.020), smoothstep(0.35, 0.70, noise3(vec3(s * 12.0, y * 12.0, 9.0 + seed))));
	vec3 c = mandarin_ribbons(s, y, 1.55, ground);
	c = mix(c, vec3(0.010, 0.17, 0.40), 0.85 * smoothstep(-0.035, -0.075, y) * smoothstep(0.18, 0.28, s));
	// The face: green brown above with thin blue lines, a yellow band from the mouth over the cheek, green blue below
	float face = 1.0 - smoothstep(0.165, 0.195, s + 0.25 * abs(y));
	float crown = y - 0.10 * s;
	vec3 f = mix(vec3(0.012, 0.105, 0.120), vec3(0.090, 0.110, 0.025), smoothstep(0.0, 0.06, y));
	f = mix(f, vec3(0.018, 0.34, 0.33), smoothstep(-0.028, -0.036, y));
	float jaw = 1.0 - smoothstep(0.17, 0.19, s);
	f = mix(f, MANDARIN_BLUE, line(crown + 0.010, 0.0036));
	f = mix(f, vec3(0.84, 0.60, 0.010), line(crown + 0.0205, 0.0062) * smoothstep(0.025, 0.05, s));
	f = mix(f, MANDARIN_BLUE, line(crown - 0.040 + 1.2 * pow(s - 0.03, 2.0), 0.0036));
	f = mix(f, MANDARIN_BLUE, line(crown - 0.085 + 2.0 * pow(s - 0.05, 2.0), 0.0036));
	f = mix(f, vec3(0.76, 0.62, 0.030), line(y + 0.066 - 0.10 * (s - 0.08), 0.0035) * smoothstep(0.04, 0.06, s));
	c = mix(c, f, face * jaw);
	// Yellow dots on blue where the gill cover ends
	float shoulder = length(vec2((s - 0.200) / 0.042, (y + 0.038) / 0.038));
	vec2 g = vec2(s, y) * 62.0;
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float dots = 1.0 - smoothstep(0.26, 0.38, length(fract(g) - 0.5));
	return mix(c, mix(vec3(0.010, 0.020, 0.36), vec3(0.88, 0.58, 0.010), dots), 1.0 - smoothstep(0.80, 1.05, shoulder));
}

vec3 mandarin_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.14 * gaze.x, at.y - 0.10 * gaze.y));
	vec3 iris = mix(vec3(0.66, 0.080, 0.020), vec3(0.86, 0.26, 0.04), noise3(vec3(at * 7.0, 1.0)));
	iris = mix(iris, vec3(0.020, 0.090, 0.42), smoothstep(0.66, 0.74, r));
	return mix(vec3(0.002), iris, smoothstep(0.36, 0.40, pupil));
}

vec4 mandarin_fin(int part, float u, float h, float s, float y, float ray) {
	float hem = smoothstep(0.86, 0.91, h);
	if (part == 5) {
		// Dark with fiery rays, and a blue hem
		vec3 c = mix(vec3(0.050, 0.022, 0.030), vec3(0.80, 0.130, 0.008), ray * smoothstep(0.08, 0.30, h));
		c = mix(c, MANDARIN_BLUE, max(hem, smoothstep(0.05, 0.02, min(u, 1.0 - u))));
		return vec4(c, mix(0.90, 0.98, ray));
	}
	if (part == 6) {
		return vec4(mix(vec3(0.015, 0.14, 0.46), vec3(0.010, 0.05, 0.40), ray), mix(0.10, 0.62, ray) * (1.0 - smoothstep(0.96, 1.0, h)));
	}
	if (part == 7) {
		// Blue fans with an orange brown middle and light blue dashes along the rays
		vec3 c = mix(vec3(0.17, 0.065, 0.014), MANDARIN_BLUE, smoothstep(0.62, 0.74, h + 0.25 * abs(u - 0.5)));
		c = mix(c, vec3(0.015, 0.30, 0.74), ray * smoothstep(0.10, 0.2, h) * step(0.42, noise2(vec2(u * 9.0, h * 5.0) + seed)));
		return vec4(c, 0.97);
	}
	if (part == 4) {
		return vec4(mix(vec3(0.012, 0.10, 0.50), MANDARIN_BLUE, hem), mix(0.80, 0.96, ray));
	}
	// Both back fins carry the ribbons on, broken to spots further out
	vec3 c = mandarin_ribbons(s, y, 1.7, mix(MANDARIN_ORANGE, vec3(0.060, 0.030, 0.022), smoothstep(0.3, 0.8, h)));
	if (part == 2) {
		float bands = smoothstep(0.40, 0.55, 0.5 + 0.5 * cos(TAU * 3.0 * h));
		c = mix(vec3(0.66, 0.22, 0.015), MANDARIN_BLUE, bands);
	}
	c = mix(c, MANDARIN_BLUE, hem);
	return vec4(c, mix(0.90, 0.98, ray));
}
