// Drawn caustics, for when the live waves are off (water_motion_on). Needs noise.gdshaderinc.

// Bright lines of a caustic at `uv` and time `t` (0..1): the seams between cells whose middles wander, on a
// plane that waves warp, so that no honeycomb shows. All by eye.
float liquid_caustic(vec2 uv, float t) {
	vec2 warp = vec2(
		sin(uv.y * 1.45 + t * 1.05) + 0.55 * cos(uv.x * 1.9 - t * 0.85),
		cos(uv.x * 1.35 - t * 0.92) + 0.55 * sin(uv.y * 2.1 + t * 1.15)
	) * 0.36;
	vec2 p = uv + warp;
	vec2 i = floor(p);
	vec2 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			float h = hash31(vec3(i + g, 2.3));
			vec2 o = 0.5 + 0.42 * sin(t * 1.1 + 6.2831 * vec2(h, fract(h * 17.3)));
			vec2 r = g + o - f;
			float d = dot(r, r);
			if (d < d1) {
				d2 = d1;
				d1 = d;
			} else if (d < d2) {
				d2 = d;
			}
		}
	}
	float ridge = sqrt(d2) - sqrt(d1);
	return pow(clamp(1.0 - ridge * 2.35, 0.0, 1.0), 3.4);
}

// The place on that plane that lights the point `wp`, at this depth (m) under the surface
vec2 caustic_plane(vec3 wp, float depth) {
	return wp.xz * 13.0 + vec2(depth * 0.52, -depth * 0.34);
}

// Two patterns that drift apart; the second is turned by 37 degrees, so that the sum never repeats
float caustic_one(vec2 uv, float t) {
	return liquid_caustic(uv + vec2(t * 0.18, t * 0.12), t * 1.05);
}

float caustic_two(vec2 uv, float t) {
	const mat2 TURN = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	return liquid_caustic(TURN * (uv * 1.37) - vec2(t * 0.15, -t * 0.17), t * 0.88 + 2.3);
}
