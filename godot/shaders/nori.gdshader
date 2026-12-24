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
	// It lies on the rock; the rim lifts and falls in the current
	float rim = max(abs(UV.x - 0.5), abs(UV.y - 0.5)) * 2.0;
	VERTEX.y += rim * rim * rim * 0.0025 * (1.0 + 0.6 * sin(TIME * 1.7 + UV.x * 7.0 + UV.y * 3.0));
}

void fragment() {
	float edge = min(min(UV.x, 1.0 - UV.x) * 1.4, min(UV.y, 1.0 - UV.y)) * 2.0;
	if (edge + 0.5 * noise2(UV * 14.0) < 1.35 * (1.0 - left)) {
		discard;
	}
	float grain = noise2(UV * vec2(90.0, 60.0));
	ALBEDO = mix(vec3(0.010, 0.020, 0.008), vec3(0.040, 0.050, 0.016), grain);
	ROUGHNESS = 0.75;
	SPECULAR = 0.25;
	BACKLIGHT = vec3(0.025, 0.045, 0.010);
}
