// Lawnmower blenny (reef_procgen::fish_plan_more::BLENNY): olive brown with dark bars, pale spots in rows and a net of dots
// on the head. `s` runs from the snout to the end of the tail, `y` is the height above the middle line, both in body
// lengths.

const vec3 BLENNY_PALE = vec3(0.34, 0.29, 0.185);
const vec3 BLENNY_BROWN = vec3(0.125, 0.085, 0.036);
const vec3 BLENNY_DARK = vec3(0.045, 0.030, 0.018);

vec3 blenny_skin(float s, float y) {
	float cloud = noise3(vec3(s * 17.0, y * 15.0, 3.0 + 20.0 * seed));
	vec3 c = mix(BLENNY_BROWN, BLENNY_PALE * 0.75, smoothstep(0.35, 0.75, cloud));
	c = mix(c, BLENNY_PALE, 0.75 * smoothstep(-0.02, -0.085, y));
	// Eight dark bars in pairs
	float x = s * 11.0 + 0.6 * (cloud - 0.5);
	float bar = smoothstep(0.30, 0.75, 0.5 + 0.5 * cos(TAU * x)) * smoothstep(0.20, 0.30, s);
	c = mix(c, BLENNY_DARK, 0.72 * bar * (1.0 - 0.6 * smoothstep(-0.02, -0.08, y)));
	// Pale spots of odd shapes and sizes, two or so between each pair of bars
	vec2 g = vec2(s * 20.0, y * 27.0 + 0.4);
	g.x += 0.5 * mod(floor(g.y), 2.0);
	vec2 cell = floor(g) + floor(seed * 50.0);
	vec2 q = fract(g) - 0.5 - 0.34 * (vec2(hash21(cell + 5.0), hash21(cell + 19.0)) - 0.5);
	q += 0.30 * (vec2(noise3(vec3(s * 80.0, y * 80.0, 1.0)), noise3(vec3(s * 80.0, y * 80.0, 8.0))) - 0.5);
	float big = mix(0.10, 0.30, hash21(cell));
	float white = (1.0 - smoothstep(big - 0.06, big + 0.08, length(q * vec2(0.75, 1.15)))) * smoothstep(0.24, 0.32, s);
	c = mix(c, vec3(0.46, 0.45, 0.37), 0.60 * white);
	// Fine rusty freckles on head and nape, uneven
	float freckle = noise3(vec3(s * 170.0, y * 170.0, 6.0));
	float fine = 1.0 - smoothstep(0.3, 1.0, fwidth(s * 170.0));
	float dot_ = mix(0.4, smoothstep(0.50, 0.66, freckle), fine);
	float head = (1.0 - smoothstep(0.20, 0.36, s)) * smoothstep(-0.09, -0.04, y);
	c = mix(c, mix(mix(BLENNY_PALE, BLENNY_BROWN, 0.75 * smoothstep(0.35, 0.65, cloud)), vec3(0.13, 0.045, 0.022), dot_), 0.75 * head);
	// The skin is rough with tiny specks all over
	c *= mix(1.0, 0.72 + 0.56 * noise3(vec3(s * 120.0, y * 120.0, 12.0)), fine);
	// Dark lips with pale bands
	float lip = 1.0 - smoothstep(0.030, 0.048, s);
	return mix(c, mix(BLENNY_PALE, BLENNY_BROWN, smoothstep(0.4, 0.6, 0.5 + 0.5 * cos(TAU * y * 55.0))), 0.45 * lip);
}

vec3 blenny_eye(vec2 at) {
	float r = length(at);
	float pupil = length(vec2(at.x - 0.16 * gaze.x, 0.85 * at.y - 0.12 * gaze.y));
	// Brown spokes on a pale iris
	float spoke = smoothstep(0.25, 0.70, 0.5 + 0.5 * cos(8.0 * atan(at.y, at.x)));
	vec3 iris = mix(vec3(0.60, 0.50, 0.34), vec3(0.22, 0.065, 0.025), spoke);
	iris = mix(iris, vec3(0.80, 0.56, 0.12), 1.0 - smoothstep(0.02, 0.05, abs(pupil - 0.46)));
	return mix(vec3(0.002), iris, smoothstep(0.40, 0.43, pupil));
}

vec4 blenny_fin(int part, float u, float h, float s, float y, float ray) {
	if (part == 8) {
		// Threads
		return vec4(mix(BLENNY_BROWN, BLENNY_PALE, h), ray);
	}
	// Clear, with dark dots in rows on the rays
	float rows = smoothstep(0.35, 0.65, 0.5 + 0.5 * cos(TAU * (h * 6.0 + 0.5 * u)));
	vec3 c = mix(BLENNY_PALE, BLENNY_DARK, rows * mix(0.35, 0.85, ray));
	if (part == 7) {
		return vec4(mix(BLENNY_PALE, BLENNY_BROWN, 0.6 * rows), 0.96);
	}
	float front = part == 3 ? 1.0 - smoothstep(0.40, 0.55, u) : 0.0;
	c = mix(c, BLENNY_BROWN, 0.5 * front);
	float base = 1.0 - smoothstep(0.0, 0.25, h);
	return vec4(c, mix(mix(0.20, 0.72, max(front, base)), 0.88, ray) * (part == 6 ? 1.0 - smoothstep(0.96, 1.0, h) : 1.0));
}
