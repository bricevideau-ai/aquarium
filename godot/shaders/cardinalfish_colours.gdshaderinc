// Banggai cardinalfish (reef_procgen::fish_plan::CARDINALFISH). `s` runs from the snout to the end of
// the tail, `y` is the height above the middle line, both in body lengths.

const vec3 CARDINAL_BLACK = vec3(0.007, 0.005, 0.005);
const vec3 CARDINAL_WHITE = vec3(0.80, 0.86, 0.88);

// How far outside the nearest of the three black bars
float cardinal_bars(float s, float y) {
	float eye = abs(s - 0.092 - 0.30 * max(y, 0.0) + 0.05 * y) - 0.021;
	float middle = abs(s - 0.206 - 0.12 * y) - 0.031;
	float hind = abs(s - 0.404 + 0.17 * y - 0.5 * y * y) - 0.030;
	return min(eye, min(middle, hind));
}

// Round white spots strewn over a grid of `n` per body length
float cardinal_spots(vec2 at, float n, float size) {
	vec2 g = at * n;
	g.x += 0.5 * mod(floor(g.y), 2.0);
	vec2 id = floor(g);
	vec2 off = 0.45 * (vec2(hash31(vec3(id, 1.0)), hash31(vec3(id, 2.0))) - 0.5);
	float r = size * (0.7 + 0.6 * hash31(vec3(id, 3.0)));
	float d = length(fract(g) - 0.5 - off);
	float e = fwidth(g.x) + 0.03;
	return (1.0 - smoothstep(r - e, r + e, d)) * min(1.0, 0.35 / e);
}

vec3 cardinal_skin(float s, float y) {
	// Silver with a brassy sheen, browner on the back and towards the tail
	float sheen = noise3(vec3(s * 26.0, y * 20.0, 4.0 + 9.0 * seed));
	vec3 c = mix(vec3(0.42, 0.28, 0.075), vec3(0.56, 0.45, 0.20), sheen);
	c = mix(c, vec3(0.20, 0.145, 0.100), 0.65 * smoothstep(0.02, 0.13, y));
	c = mix(c, vec3(0.56, 0.50, 0.34), 0.5 * smoothstep(-0.06, -0.14, y));
	c = mix(c, vec3(0.200, 0.090, 0.045), 0.88 * smoothstep(0.42, 0.52, s));
	c = mix(c, vec3(0.045, 0.030, 0.024), 0.85 * (1.0 - smoothstep(0.015, 0.05, s + 0.25 * max(-y, 0.0))));
	// Sparse pale dots, and two rows of them along the root of the tail
	c = mix(c, CARDINAL_WHITE, 0.90 * cardinal_spots(vec2(s, y), 30.0, 0.13) * smoothstep(0.23, 0.26, s) * (1.0 - smoothstep(0.44, 0.47, s)));
	float row = length(vec2(fract(s * 34.0) - 0.5, (abs(y) - 0.022) * 34.0));
	c = mix(c, CARDINAL_WHITE, (1.0 - smoothstep(0.15, 0.25, row)) * smoothstep(0.50, 0.53, s));
	// Between the rows the skin darkens towards the black lobes of the tail
	c = mix(c, CARDINAL_BLACK, 0.75 * smoothstep(0.54, 0.66, s) * smoothstep(0.004, 0.010, abs(y)) * (1.0 - smoothstep(0.016, 0.020, abs(y))));
	// Pale lines run along the edges of the bars
	float wob = 0.006 * (noise3(vec3(s * 30.0, y * 34.0, 8.0)) - 0.5);
	float d = cardinal_bars(s, y) + wob;
	float e = fwidth(d) + 0.001;
	c = mix(c, CARDINAL_WHITE, 0.95 * line(d - 0.0025, 0.0019) * (1.0 - smoothstep(0.50, 0.56, s)));
	return mix(c, CARDINAL_BLACK, 1.0 - smoothstep(-e, e, d));
}

vec3 cardinal_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.08 * gaze.x, at.y - 0.08 * gaze.y));
	// The bar goes on over the iris; before and behind it is silver
	vec3 iris = mix(vec3(0.55, 0.52, 0.42), CARDINAL_BLACK, 1.0 - smoothstep(0.50, 0.62, abs(at.x)));
	iris = mix(iris, CARDINAL_BLACK, smoothstep(0.88, 0.96, r));
	iris = mix(iris, vec3(0.10, 0.17, 0.28), 1.0 - smoothstep(0.03, 0.06, abs(pupil - 0.60)));
	return mix(vec3(0.002), iris, smoothstep(0.54, 0.57, pupil));
}

vec4 cardinal_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 dusky = vec3(0.16, 0.075, 0.035);
	if (part == 6) {
		return vec4(vec3(0.35, 0.28, 0.20), mix(0.06, 0.34, ray) * (1.0 - smoothstep(0.95, 1.0, h)));
	}
	if (part == 7) {
		// Black sails with bright spots and a white front edge
		float spots = cardinal_spots(vec2(u * 0.24 * (0.35 + 0.65 * h), h * 0.25), 36.0, 0.20) * smoothstep(0.10, 0.22, h);
		vec3 c = mix(CARDINAL_BLACK, vec3(0.50, 0.76, 0.88), spots);
		return vec4(mix(c, CARDINAL_WHITE, smoothstep(0.955, 0.975, u)), 0.985);
	}
	if (part == 2) {
		// Black in front, then a white and amber stripe
		float at = smoothstep(0.50, 0.56, u);
		vec3 c = mix(CARDINAL_BLACK, vec3(0.86, 0.82, 0.74), at);
		c = mix(c, vec3(0.62, 0.28, 0.030), smoothstep(0.66, 0.74, u));
		return vec4(c, mix(0.98, mix(0.25, 0.8, ray), smoothstep(0.80, 0.90, u)));
	}
	if (part == 5) {
		// Two black lobes with a row of white dots each; between them nearly clear
		float side = min(u, 1.0 - u);
		float lobe = 1.0 - smoothstep(0.20, 0.27, side);
		float dots = length(vec2(fract(s * 22.0) - 0.5, (side - 0.035) * 9.0));
		vec3 c = mix(dusky, CARDINAL_BLACK, lobe);
		c = mix(c, CARDINAL_WHITE, (1.0 - smoothstep(0.18, 0.27, dots)) * smoothstep(0.12, 0.25, h));
		c = mix(c, dusky * 1.6, (1.0 - smoothstep(0.0, 0.16, h)) * 0.8);
		return vec4(c, mix(mix(0.10, 0.45, ray), 0.98, lobe));
	}
	// The long sickles of the back and belly: black in front with a white edge, then a clear skin
	float front = 1.0 - smoothstep(0.50, 0.60, u);
	vec3 c = mix(dusky, CARDINAL_BLACK, front);
	float edge = smoothstep(0.90, 0.94, h) * (1.0 - smoothstep(0.40, 0.46, u));
	float beads = smoothstep(0.25, 0.45, abs(fract(s * 20.0) - 0.5) * 2.0);
	c = mix(c, CARDINAL_WHITE, edge * mix(1.0, beads, smoothstep(0.45, 0.60, s)));
	float rear = length(vec2(fract(h * 9.0) - 0.5, (u - 0.545) * 14.0));
	c = mix(c, CARDINAL_WHITE, (1.0 - smoothstep(0.24, 0.34, rear)) * smoothstep(0.15, 0.3, h));
	return vec4(c, mix(mix(0.10, 0.42, ray), 0.98, max(front, 1.0 - smoothstep(0.24, 0.34, rear))));
}
