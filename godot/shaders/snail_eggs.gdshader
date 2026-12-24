shader_type spatial;
render_mode cull_back, depth_draw_opaque;

// Eggs of ceriths: clear jelly packed with tiny pale eggs (UV.x counts the rows of the zigzag, UV.y
// goes round). Eggs of dove snails: clear domes (UV2.x = -1) over pale embryos (UV2.x = -2).

float hash21(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void fragment() {
	// Eggs of about 0.2 mm, each a little off its place
	vec2 grid = vec2(UV.x * 48.0, UV.y * 6.0);
	grid.y += 0.5 * mod(floor(grid.x), 2.0);
	vec2 cell = vec2(floor(grid.x), mod(floor(grid.y), 6.0));
	vec2 off = vec2(hash21(cell), hash21(cell + 7.3)) - 0.5;
	float egg = 1.0 - smoothstep(0.15, 0.48, length(fract(grid) - 0.5 - 0.35 * off));
	// Too fine to see from afar: blend to the mean instead of flickering
	egg = mix(egg, 0.3, clamp(length(fwidth(grid)) - 0.4, 0.0, 1.0));
	float grazing = 1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	float rim = pow(grazing, 2.0);
	ALBEDO = mix(vec3(0.60, 0.64, 0.62), vec3(0.80, 0.77, 0.68), egg);
	ALPHA = mix(0.30, 0.72, max(egg, 0.5 * rim));
	ROUGHNESS = 0.22;
	SPECULAR = 0.45;
	if (UV2.x < -1.5) {
		ALBEDO = vec3(0.86, 0.82, 0.70);
		ALPHA = 0.95;
		ROUGHNESS = 0.5;
	} else if (UV2.x < -0.5) {
		ALBEDO = vec3(0.72, 0.76, 0.72);
		ALPHA = 0.10 + 0.55 * pow(grazing, 2.5);
		ROUGHNESS = 0.08;
		SPECULAR = 0.6;
	}
}
