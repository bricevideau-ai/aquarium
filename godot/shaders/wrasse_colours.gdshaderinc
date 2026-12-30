// Six-line wrasse (reef_procgen::fish_plan::WRASSE). `s` runs from the snout to the end of the tail,
// `y` is the height above the middle line, both in body lengths.

const vec3 WRASSE_ORANGE = vec3(0.86, 0.095, 0.0);
const vec3 WRASSE_GREEN = vec3(0.105, 0.300, 0.008);

// Half the height of the body, a fit to its outline
float wrasse_half(float s) {
	return (((((2.3573) * s - 4.3355) * s + 3.1608) * s - 1.7746) * s + 0.7254) * s + 0.0057;
}

vec3 wrasse_skin(float s, float y) {
	float t = (y - 0.003) / max(0.95 * wrasse_half(min(s, 0.81)), 0.01);
	// Violet, bluer on the back and magenta below
	vec3 c = mix(vec3(0.115, 0.050, 0.420), vec3(0.055, 0.085, 0.370), smoothstep(-0.4, 0.5, t));
	c = mix(c, vec3(0.33, 0.060, 0.290), smoothstep(-0.35, -0.85, t));
	// The head is orange to pink, with fine dots on the cheek
	float head = 1.0 - smoothstep(0.17, 0.33, s + 0.05 * t);
	vec3 face = mix(vec3(0.46, 0.130, 0.190), vec3(0.52, 0.110, 0.060), smoothstep(-0.2, 0.7, t) + 0.6 * (1.0 - smoothstep(0.03, 0.10, s)));
	c = mix(c, face, head);
	vec2 g = vec2(s * 95.0, y * 95.0);
	g.y += 0.5 * mod(floor(g.x), 2.0);
	float dots = (1.0 - smoothstep(0.16, 0.30, length(fract(g) - 0.5))) * (1.0 - smoothstep(0.25, 0.8, fwidth(s * 95.0)));
	c = mix(c, vec3(0.90, 0.36, 0.05), 0.55 * dots * smoothstep(0.13, 0.16, s) * (1.0 - smoothstep(0.24, 0.30, s)) * smoothstep(0.05, -0.15, t));
	// Six stripes along the body, that fade out over the head and the root of the tail
	float k = (0.80 - t) / 0.262;
	float near = floor(k + 0.5);
	float on = step(-0.5, near) * step(near, 5.5);
	float from = mix(0.12, 0.30, smoothstep(2.0, 4.0, near));
	float wide = mix(0.10, 0.155, smoothstep(from, 0.45, s));
	float e = fwidth(k) + 0.03;
	float stripe = on * (1.0 - smoothstep(wide - e, wide + e, abs(k - near))) * smoothstep(from, from + 0.05, s);
	float tail = smoothstep(0.70, 0.80, s);
	c = mix(c, WRASSE_GREEN, tail);
	c = mix(c, mix(WRASSE_ORANGE, WRASSE_GREEN * 1.3, 0.8 * tail), 0.95 * stripe);
	// Small scales
	vec2 q = vec2(s * 46.0, y * 52.0);
	q.y += 0.5 * mod(floor(q.x), 2.0);
	float rim = smoothstep(0.30, 0.48, length((fract(q) - vec2(0.0, 0.5)) * vec2(0.5, 0.95)));
	c *= 1.0 - 0.18 * rim * (1.0 - smoothstep(0.25, 0.8, fwidth(q.x))) * (1.0 - head);
	// The false eye on the tail
	float spot = length(vec2(s - 0.812, y - 0.030));
	c = mix(c, vec3(0.45, 0.78, 0.76), 1.0 - smoothstep(0.0135, 0.0155, spot));
	return mix(c, vec3(0.004), 1.0 - smoothstep(0.0095, 0.0115, spot));
}

vec3 wrasse_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.10 * gaze.x, at.y - 0.08 * gaze.y));
	vec3 iris = mix(vec3(0.24, 0.008, 0.006), vec3(0.42, 0.022, 0.010), noise3(vec3(at * 6.0, 1.0)));
	// Two white lines cross it, above and below the pupil
	float lines = max(line(at.y - 0.52 + 0.10 * at.x * at.x, 0.055), line(at.y + 0.52 - 0.10 * at.x * at.x, 0.055));
	iris = mix(iris, vec3(0.92, 0.88, 0.86), lines * (1.0 - smoothstep(0.86, 0.94, r)));
	iris = mix(iris, vec3(0.35, 0.030, 0.012), smoothstep(0.86, 0.97, r));
	return mix(vec3(0.002), iris, smoothstep(0.38, 0.41, pupil));
}

vec4 wrasse_fin(int part, float u, float h, float s, float y, float ray) {
	if (part == 6) {
		vec3 c = mix(vec3(0.42, 0.16, 0.30), vec3(0.28, 0.05, 0.16), ray);
		return vec4(c, mix(0.10, 0.55, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		vec3 c = mix(vec3(0.050, 0.070, 0.80), vec3(0.32, 0.060, 0.46), smoothstep(0.25, 0.7, u));
		return vec4(c, mix(0.80, 0.97, ray));
	}
	if (part == 5) {
		vec3 c = mix(WRASSE_GREEN, vec3(0.30, 0.34, 0.020), 0.6 * h);
		c = mix(c * 0.85, mix(c, vec3(0.50, 0.21, 0.020), 0.6 * h), ray);
		return vec4(c, mix(mix(0.95, 0.42, smoothstep(0.25, 0.95, h)), 0.95, ray));
	}
	if (part == 4) {
		// A blue band at its root, red outside
		vec3 c = mix(vec3(0.040, 0.075, 0.70), vec3(0.42, 0.050, 0.200), smoothstep(0.40, 0.60, h));
		return vec4(c, mix(mix(0.96, 0.50, smoothstep(0.4, 0.8, h)), 0.96, ray));
	}
	// Two more orange stripes, the hind rays red and clear
	float stripes = max(1.0 - smoothstep(0.10, 0.16, abs(h - 0.18)), 1.0 - smoothstep(0.10, 0.16, abs(h - 0.62)));
	vec3 c = mix(vec3(0.190, 0.045, 0.380), vec3(0.88, 0.25, 0.010), stripes);
	float hind = smoothstep(0.62, 0.80, u);
	c = mix(c, vec3(0.55, 0.110, 0.050), hind);
	return vec4(c, mix(mix(0.94, 0.45, hind * smoothstep(0.1, 0.6, h)), 0.96, ray));
}
