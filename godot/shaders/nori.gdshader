shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

// A piece of dried seaweed held on the rock for the snails, eaten away from the edges.

uniform float left : hint_range(0.0, 1.0) = 1.0;

float hash21(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise2(vec2 x) {
	vec2 i = floor(x);
	vec2 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1, 0)), f.x), mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), f.x), f.y);
}

void vertex() {
	// Held in the middle, the ends lift in the current
	float out_x = abs(UV.x - 0.5) * 2.0;
	VERTEX.y += out_x * out_x * 0.007 * (1.0 + 0.35 * sin(TIME * 1.7 + UV.x * 7.0)) + noise2(UV * 6.0) * 0.002;
}

void fragment() {
	float edge = min(min(UV.x, 1.0 - UV.x) * 1.4, min(UV.y, 1.0 - UV.y)) * 2.0;
	if (edge + 0.5 * noise2(UV * 14.0) < 1.35 * (1.0 - left)) {
		discard;
	}
	float grain = noise2(UV * vec2(90.0, 60.0));
	ALBEDO = mix(vec3(0.012, 0.030, 0.012), vec3(0.045, 0.065, 0.022), grain);
	ROUGHNESS = 0.45;
	BACKLIGHT = vec3(0.05, 0.10, 0.03);
}
