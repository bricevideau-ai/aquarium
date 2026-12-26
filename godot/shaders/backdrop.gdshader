shader_type spatial;
render_mode unshaded, shadows_disabled;

// A light blue sheet behind the back pane, lit by the lamps: brightest at the water line.

global uniform vec3 lamp_light;
global uniform float water_surface_y;

varying float v_y;

void vertex() {
	v_y = (MODEL_MATRIX * vec4(VERTEX, 1.0)).y;
}

void fragment() {
	float up = clamp(v_y / water_surface_y, 0.0, 1.2);
	vec3 low = vec3(0.012, 0.13, 0.28);
	vec3 high = vec3(0.05, 0.36, 0.62);
	ALBEDO = mix(low, high, up * up) * lamp_light;
}
