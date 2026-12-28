shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

// A piece of dried seaweed that hangs from a clip on the glass, eaten away from the lower end.
// The clip has no red in its vertex colour.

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
	// Held at the top, its lower end lifts and falls in the current
	if (COLOR.r > 0.5) {
		VERTEX.x -= UV.y * UV.y * 0.004 * (0.5 + 0.5 * sin(TIME * 1.7 + UV.x * 5.0 - UV.y * 4.0));
	}
}

void fragment() {
	float edge = min(min(UV.x, 1.0 - UV.x) * 1.4, 1.0 - UV.y) * 2.0;
	bool clip = COLOR.r < 0.5;
	if (!clip && edge + 0.5 * noise2(UV * 14.0) < 1.35 * (1.0 - left)) {
		discard;
	}
	float grain = noise2(UV * vec2(90.0, 60.0));
	ALBEDO = mix(vec3(0.025, 0.050, 0.018), vec3(0.075, 0.110, 0.030), grain);
	ROUGHNESS = 0.75;
	SPECULAR = 0.25;
	BACKLIGHT = vec3(0.05, 0.10, 0.02);
	if (clip) {
		ALBEDO = vec3(0.75, 0.76, 0.74);
		ROUGHNESS = 0.4;
		BACKLIGHT = vec3(0.0);
	}
}
