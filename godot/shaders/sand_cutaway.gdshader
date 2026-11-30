shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

uniform bool overlay_mode = false;

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec2 v_uv;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

// 3D Voronoi pebble pattern matching coarse 2-5 mm Jaubert aragonite grains against glass
vec2 voronoi_pebbles(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	float id = 0.0;
	for (int z = -1; z <= 1; z++) {
		for (int y = -1; y <= 1; y++) {
			for (int x = -1; x <= 1; x++) {
				vec3 g = vec3(float(x), float(y), float(z));
				float h = hash31(i + g);
				vec3 o = vec3(h, fract(h * 13.7), fract(h * 29.3)) * 0.72 + 0.14;
				vec3 r = g + o - f;
				float d = dot(r, r);
				if (d < d1) {
					d2 = d1;
					d1 = d;
					id = h;
				} else if (d < d2) {
					d2 = d;
				}
			}
		}
	}
	return vec2(sqrt(d2) - sqrt(d1), id);
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_uv = UV;
}

void fragment() {
	float tag = v_uv.x; // 0.0 = coarse aragonite sand, 0.5 = plenum water void, 1.0 = hardware/screen
	if (overlay_mode && tag < 0.75) {
		// Clean, unperturbed scientific Viridis cutaway (O2 / pH / NO3 / H2S)
		ALBEDO = v_color;
		EMISSION = v_color * 0.12;
		ROUGHNESS = 0.75;
		METALLIC = 0.0;
	} else if (tag < 0.25) {
		// Coarse 2-5 mm granular aragonite coral pebbles packed against glass
		vec2 v = voronoi_pebbles(v_world_pos * 235.0);
		float pore_gap = smoothstep(0.02, 0.15, v.x);
		vec3 shell_tint = mix(vec3(0.84, 0.78, 0.68), vec3(1.10, 1.06, 0.98), v.y);
		vec3 pebble_col = v_color * shell_tint * mix(0.38, 1.06, pore_gap);
		ALBEDO = pebble_col;
		EMISSION = pebble_col * 0.10;
		ROUGHNESS = mix(0.95, 0.72, pore_gap);
		METALLIC = 0.0;
	} else if (tag < 0.75) {
		// 2 cm Jaubert plenum void beneath the mesh screen (subtle deep water sheen)
		float depth_grad = smoothstep(0.0, 0.02, v_world_pos.y);
		ALBEDO = v_color * mix(0.75, 1.15, depth_grad);
		EMISSION = v_color * 0.08;
		ROUGHNESS = 0.22;
		METALLIC = 0.0;
	} else {
		// Submersible pump, heater rod, and screen divider
		ALBEDO = v_color;
		ROUGHNESS = 0.36;
		METALLIC = 0.15;
	}
}
