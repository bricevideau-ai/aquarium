shader_type spatial;
render_mode depth_draw_opaque;

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
uniform float caustic_strength : hint_range(0.0, 2.0) = 0.85;
uniform float caustic_speed : hint_range(0.1, 3.0) = 0.85;
uniform float water_surface_y = 0.37;

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec4 v_color;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	float n000 = hash31(i + vec3(0.0, 0.0, 0.0));
	float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
	float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
	float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
	float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
	float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
	float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
	float n111 = hash31(i + vec3(1.0, 1.0, 1.0));
	float nx00 = mix(n000, n100, f.x);
	float nx10 = mix(n010, n110, f.x);
	float nx01 = mix(n001, n101, f.x);
	float nx11 = mix(n011, n111, f.x);
	float nxy0 = mix(nx00, nx10, f.y);
	float nxy1 = mix(nx01, nx11, f.y);
	return mix(nxy0, nxy1, f.z);
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR;
}

void fragment() {
	vec3 wp = v_world_pos;
	vec3 wn = normalize(v_world_norm);
	// Fine calcareous growth striations on shell vs soft fleshy foot (encoded in v_color.a)
	float is_shell = v_color.a;
	float micro = noise3(wp * 900.0);
	vec3 col = v_color.rgb * mix(0.88, 1.08, micro);

	float depth = max(water_surface_y - wp.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - wp);
	float water_tint = clamp((cam_dist - 0.35) * 0.10 + depth * 0.10, 0.0, 0.16);
	col = mix(col, vec3(0.015, 0.065, 0.13), water_tint);

	ALBEDO = col;
	EMISSION = col * 0.03 * light_intensity;
	ROUGHNESS = mix(0.68, 0.38, is_shell);
	SPECULAR = mix(0.25, 0.45, is_shell);
	METALLIC = 0.0;
}
