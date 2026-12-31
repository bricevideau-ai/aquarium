// Pink-spotted watchman goby (reef_procgen::fish_plan_more::PINK_GOBY): cream with slanting brown bars, dark and faint ones in
// turn, magenta spots on the head and red streaks on blue-hemmed fins. `s` runs from the snout to the end of the tail, `y` is
// the height above the middle line, both in body lengths.

const vec3 PINK_GOBY_RED = vec3(0.42, 0.055, 0.040);
const vec3 PINK_GOBY_BLUE = vec3(0.050, 0.17, 0.62);

vec3 pink_goby_ground() {
	// Some are more tan than others
	return mix(vec3(0.64, 0.56, 0.40), vec3(0.40, 0.32, 0.20), 0.75 * seed * seed);
}

// Oval spots at odd places: how much of one is here, and of the ring around it
vec2 pink_goby_spots(vec2 at, float share) {
	vec2 cell = floor(at);
	vec2 best = vec2(0.0);
	for (int i = -1; i <= 1; i++) {
		for (int k = -1; k <= 1; k++) {
			vec2 c = cell + vec2(float(i), float(k));
			float id = floor(seed * 50.0);
			vec2 mid = c + 0.5 + 0.55 * (vec2(hash21(c + 3.0 + id), hash21(c + 31.0 + id)) - 0.5);
			float turn = PI * hash21(c + 57.0 + id);
			vec2 q = at - mid;
			q = vec2(cos(turn) * q.x + sin(turn) * q.y, cos(turn) * q.y - sin(turn) * q.x);
			float d = length(q * vec2(0.72, 1.15)) / mix(0.7, 1.15, hash21(c + 11.0 + id));
			float here = step(hash21(c + 77.0 + id), share);
			best = max(best, here * vec2(1.0 - smoothstep(0.16, 0.22, d), 1.0 - smoothstep(0.24, 0.32, d)));
		}
	}
	return best;
}

vec3 pink_goby_skin(float s, float y) {
	float cloud = noise3(vec3(s * 60.0, y * 60.0, 3.0 + 20.0 * seed));
	float fine = noise3(vec3(s * 150.0, y * 150.0, 5.0));
	vec3 c = pink_goby_ground() * mix(0.90, 1.05, cloud);
	c = mix(c, c * vec3(0.78, 0.74, 0.62), smoothstep(0.045, 0.075, y));
	float head = 1.0 - smoothstep(0.24, 0.30, s);

	// Bars every 0.06 of the length, which lean forward going down; each second one is faint and rusty
	float x = (s - 0.30 * y - 0.365 + 0.010 * (cloud - 0.5)) / 0.06;
	float nth = floor(x + 0.5);
	float off = abs(x - nth) * 0.06;
	bool dark = mod(nth, 2.0) < 0.5;
	float along = step(-0.5, nth) * step(nth, 8.5);
	float middle = exp(-pow((y + 0.015) / 0.028, 2.0));
	float wide = dark ? mix(0.008, 0.019, middle) : 0.009;
	float bar = along * (1.0 - smoothstep(wide * 0.45, wide, off + 0.007 * (fine - 0.5)));
	// Broken up over the middle, soft towards the belly
	bar *= mix(1.0, smoothstep(0.30, 0.62, cloud), smoothstep(0.005, 0.03, y));
	vec3 rust = vec3(0.34, 0.105, 0.040);
	vec3 brown = mix(rust, vec3(0.085, 0.045, 0.035), dark ? middle : 0.0);
	c = mix(c, brown, bar * (dark ? mix(0.70, 0.90, middle) : 0.62) * (1.0 - 0.55 * smoothstep(-0.045, -0.085, y)));

	// Head and nape: magenta to salmon spots in a dark blue ring; small ones over the back
	vec2 spot = pink_goby_spots(vec2(s, y) * vec2(23.0, 25.0) + 7.0, 0.85);
	float on_head = (1.0 - smoothstep(0.26, 0.34, s)) * smoothstep(-0.062, -0.045, y) * smoothstep(0.025, 0.045, s);
	vec3 pink = mix(vec3(0.62, 0.17, 0.11), vec3(0.40, 0.012, 0.11), smoothstep(0.10, 0.26, s + 0.05 * cloud));
	c = mix(c, vec3(0.16, 0.10, 0.16), 0.55 * on_head * spot.y);
	c = mix(c, pink, 0.95 * on_head * spot.x);
	vec2 small = pink_goby_spots(vec2(s, y) * vec2(40.0, 44.0) + 19.0, 0.42);
	c = mix(c, PINK_GOBY_RED * 0.9, 0.55 * small.x * smoothstep(0.28, 0.34, s) * smoothstep(0.0, 0.03, y));
	// A salmon stripe from below the eye to the corner of the mouth
	vec2 a = vec2(0.125, 0.036);
	vec2 b = vec2(0.066, -0.012);
	float t = clamp(dot(vec2(s, y) - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
	float stripe = length(vec2(s, y) - mix(a, b, t) + 0.010 * vec2(cloud - 0.5, 0.5 - cloud));
	c = mix(c, vec3(0.62, 0.20, 0.13), 0.85 * (1.0 - smoothstep(0.0035, 0.0065, stripe)));
	// Dark flecks along the back, and pale blue specks on the scales
	float fleck = smoothstep(0.55, 0.75, noise3(vec3(s * 75.0, y * 120.0, 9.0))) * smoothstep(0.046, 0.060, y) * smoothstep(0.17, 0.22, s);
	c = mix(c, vec3(0.055, 0.045, 0.025), 0.75 * fleck);
	vec2 g = vec2(s, y) * 62.0;
	g.x += 0.5 * mod(floor(g.y), 2.0);
	float speck = step(0.72, hash21(floor(g) + 5.0)) * (1.0 - smoothstep(0.10, 0.20, length(fract(g) - 0.5)));
	return mix(c, vec3(0.62, 0.80, 0.86), 0.8 * speck * (1.0 - 0.6 * head));
}

vec3 pink_goby_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.14 * gaze.x, 1.10 * at.y - 0.10 * gaze.y));
	vec3 lid = pink_goby_ground() * 0.85;
	vec3 iris = mix(lid, vec3(0.085, 0.095, 0.060), smoothstep(0.82, 0.68, r));
	iris = mix(iris, vec3(0.80, 0.50, 0.22), 1.0 - smoothstep(0.025, 0.055, abs(pupil - 0.42)));
	return mix(vec3(0.002), iris, smoothstep(0.35, 0.38, pupil));
}

vec4 pink_goby_fin(int part, float u, float h, float s, float y, float ray) {
	vec3 pale = vec3(0.40, 0.42, 0.29);
	if (part == 6 || part == 7) {
		// Clear between white rays; the fused pelvic fins are milky
		return vec4(mix(vec3(0.62, 0.64, 0.60), vec3(0.78, 0.78, 0.72), ray), mix(part == 6 ? 0.22 : 0.70, 0.92, ray));
	}
	// Streaks of red between the rays, broken into dashes, each hemmed with blue
	const vec4 many = vec4(11.0, 10.0, 17.0, 17.0); // as `ray_counts`
	float n = part == 4 ? many.y : part == 5 ? many.z : part == 2 ? 6.0 : many.x;
	float between = floor(u * n);
	float at = h * (part == 2 ? 3.2 : 1.6) + hash21(vec2(between, 3.0 + float(part)));
	float dash = abs(fract(at) - 0.5);
	float here = step(hash21(vec2(between, floor(at) + 9.0)), 0.72);
	float side = abs(fract(u * n) - 0.5);
	float uneven = noise3(vec3(u * n * 1.7, h * 7.0, 4.0 + float(part))) - 0.5;
	float d = length(vec2(dash / 0.50, side / 0.25)) + 0.55 * uneven;
	vec3 c = mix(pale * mix(vec3(0.55, 0.62, 0.45), vec3(1.0), ray), pale * 0.8, 0.3);
	float show = part == 4 ? 0.35 : 1.0;
	c = mix(c, PINK_GOBY_BLUE * 1.1, show * 0.50 * here * (1.0 - smoothstep(1.0, 1.35, d)));
	c = mix(c, PINK_GOBY_RED * 0.62, show * here * (1.0 - smoothstep(0.75, 1.05, d)));
	// Blue hem with a dark red edge
	float hem = smoothstep(0.86, 0.95, h + 0.08 * uneven) * (part == 5 ? 0.35 : 1.0);
	c = mix(c, PINK_GOBY_BLUE, 0.80 * hem);
	c = mix(c, PINK_GOBY_RED * 0.4, 0.7 * hem * smoothstep(0.94, 0.98, h));
	return vec4(c, mix(part == 4 ? 0.62 : 0.80, 0.95, ray));
}
