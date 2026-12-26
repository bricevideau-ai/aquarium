shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_front;

// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

// Half the size of the tank (m)
uniform vec3 half_size = vec3(0.30, 0.20, 0.20);

varying vec3 v_local_pos;

void vertex() {
	v_local_pos = VERTEX; // BoxMesh centred at 0
}

void fragment() {
	vec3 n = normalize(NORMAL);
	vec3 v = normalize(VIEW);
	float ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
	float fresnel = pow(1.0 - ndotv, 4.0);

	// Crisp Starphire low-iron emerald-tinted bevel edge along all 12 glass tank seams
	vec3 d = half_size - abs(v_local_pos);
	float e_xy = max(d.x, d.y);
	float e_xz = max(d.x, d.z);
	float e_yz = max(d.y, d.z);
	float min_edge = min(e_xy, min(e_xz, e_yz));
	float edge_line = 1.0 - smoothstep(0.001, 0.0045, min_edge);

	vec3 edge_tint = vec3(0.45, 0.88, 0.82);
	vec3 pane_tint = vec3(0.75, 0.92, 0.98);
	ALBEDO = mix(pane_tint, edge_tint, edge_line);
	EMISSION = edge_tint * edge_line * 0.35 * lamp_light;
	ROUGHNESS = 0.04;
	SPECULAR = 0.95;
	ALPHA = clamp(0.025 + fresnel * 0.18 + edge_line * 0.58, 0.02, 0.72);
}
