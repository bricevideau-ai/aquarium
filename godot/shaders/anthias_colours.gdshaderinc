// Lyretail anthias (reef_procgen::fish_plan::ANTHIAS): orange females, and a purple male (`leads`). `s`
// runs from the snout to the end of the tail, `y` is the height above the middle line, both in body
// lengths.

// The violet line from the eye to the root of the pectoral fin
float anthias_line(float s, float y) {
	float on = -0.006 - 0.36 * (s - 0.108);
	return line(y - on, mix(0.0045, 0.0080, smoothstep(0.12, 0.26, s))) * smoothstep(0.099, 0.109, s) * (1.0 - smoothstep(0.240, 0.256, s));
}

vec3 anthias_skin(float s, float y) {
	// Scales in slanting rows, each with a spot
	vec2 g = vec2(s * 58.0, y * 66.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	vec2 in_scale = fract(g) - 0.5;
	float fine = 1.0 - smoothstep(0.25, 0.8, fwidth(s * 58.0));
	float spot = mix(0.35, 1.0 - smoothstep(0.24, 0.40, length(in_scale * vec2(1.25, 0.85) + vec2(0.0, 0.10 * in_scale.x))), fine);
	float scaled = smoothstep(0.19, 0.27, s);
	float hind = smoothstep(0.60, 0.74, s);

	vec3 back = vec3(0.90, 0.105, 0.008);
	vec3 belly = vec3(0.72, 0.42, 0.030);
	vec3 c = mix(belly, back, smoothstep(-0.085, 0.03, y + 0.05 * hind));
	c = mix(c, vec3(0.90, 0.24, 0.015), 0.6 * hind);
	c = mix(c, vec3(0.80, 0.055, 0.150), 0.72 * spot * scaled * smoothstep(-0.10, -0.01, y) * (1.0 - 0.7 * hind));
	// Yellow cheeks and chin
	float low = (1.0 - smoothstep(-0.045, 0.0, y + 0.25 * (s - 0.10))) * (1.0 - smoothstep(0.24, 0.36, s));
	c = mix(c, vec3(0.70, 0.46, 0.035), 0.8 * low);

	// The male: magenta to purple, a yellow spot on each scale of the flank
	vec3 m = mix(vec3(0.360, 0.040, 0.150), vec3(0.300, 0.012, 0.095), smoothstep(-0.06, 0.06, y));
	m = mix(m, vec3(0.62, 0.270, 0.045), 0.80 * spot * scaled * (1.0 - smoothstep(0.050, 0.110, y)) * (1.0 - 0.6 * hind));
	m = mix(m, vec3(0.30, 0.030, 0.085), 0.7 * (1.0 - smoothstep(0.14, 0.30, s)));
	m = mix(m, vec3(0.42, 0.170, 0.120), 0.7 * low);
	c = mix(c, m, leads);

	return mix(c, mix(vec3(0.34, 0.055, 0.66), vec3(0.72, 0.18, 0.04), leads), 0.92 * anthias_line(s, y));
}

vec3 anthias_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.08 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.22, 0.09, 0.020), vec3(0.46, 0.22, 0.030), noise3(vec3(at * 7.0, 2.0)));
	iris = mix(iris, vec3(0.86, 0.42, 0.10), 1.0 - smoothstep(0.03, 0.07, abs(pupil - 0.58)));
	// Violet over the upper half
	iris = mix(iris, vec3(0.30, 0.050, 0.72), smoothstep(0.66, 0.76, r) * smoothstep(-0.15, 0.25, at.y + 0.3 * at.x));
	return mix(vec3(0.002), iris, smoothstep(0.50, 0.53, pupil));
}

vec4 anthias_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 gold = mix(vec3(0.82, 0.40, 0.020), vec3(0.34, 0.018, 0.080), 0.9 * leads);
	vec3 pale = mix(vec3(0.30, 0.58, 0.62), vec3(0.52, 0.22, 0.42), 0.7 * leads);
	// Orange dots on the clear part
	vec2 g = vec2(s * 70.0, y * 70.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float dots = (1.0 - smoothstep(0.20, 0.34, length(fract(g) - 0.5))) * (1.0 - smoothstep(0.25, 0.8, fwidth(s * 70.0)));
	if (part == 6) {
		// Nearly clear; the male has a dark red blotch near the tip
		vec3 c = mix(gold, vec3(0.42, 0.01, 0.06), leads * exp(-pow((h - 0.74) / 0.16, 2.0) - pow((u - 0.30) / 0.22, 2.0)));
		float blot = leads * exp(-pow((h - 0.74) / 0.16, 2.0) - pow((u - 0.30) / 0.22, 2.0));
		return vec4(c, mix(mix(0.16, 0.72, ray), 0.90, blot) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		vec3 c = mix(gold, vec3(0.80, 0.30, 0.36), 0.5 * (1.0 - smoothstep(0.04, 0.14, u)));
		return vec4(c, mix(0.70, 0.96, ray));
	}
	if (part == 5) {
		// The two long lobes are gold, the middle is clear
		float lobe = smoothstep(0.30, 0.18, min(u, 1.0 - u));
		float clear = (1.0 - lobe) * smoothstep(0.15, 0.60, h);
		vec3 c = mix(gold, mix(pale, gold, dots), clear);
		float violet = smoothstep(0.018, 0.006, min(u, 1.0 - u));
		c = mix(c, vec3(0.34, 0.10, 0.62), 0.7 * violet);
		return vec4(c, mix(0.96, mix(0.42, 0.85, max(ray, dots)), clear));
	}
	// The spines in front stand in orange skin, the soft rays behind in clear skin with dots
	float soft = part == 3 ? smoothstep(0.62, 0.76, u) : smoothstep(0.30, 0.55, u);
	float clear = soft * smoothstep(0.05, 0.40, h);
	vec3 c = mix(gold * vec3(0.90, 0.72, 0.9), mix(pale, gold, dots), clear);
	c = mix(c, vec3(0.40, 0.12, 0.60), 0.8 * smoothstep(0.94, 0.98, h));
	return vec4(c, mix(0.90, mix(0.45, 0.88, max(ray, dots)), clear));
}
