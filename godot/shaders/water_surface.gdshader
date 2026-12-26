shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled;

uniform float agitation : hint_range(0.05, 2.0) = 0.35;
// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_world_norm;

float wave_height(vec2 p, float t) {
	float h = 0.0;
	h += sin(dot(p, vec2(28.0, 13.0)) + t * 3.1) * 0.34;
	h += sin(dot(p, vec2(-21.0, 32.0)) + t * 2.6) * 0.28;
	h += sin(dot(p, vec2(48.0, -37.0)) - t * 4.2) * 0.24;
	h += sin(dot(p, vec2(-64.0, -28.0)) + t * 5.0) * 0.18;
	h += sin(dot(p, vec2(82.0, 54.0)) - t * 6.2) * 0.12;
	return h * 0.0032 * agitation;
}

void vertex() {
	vec3 wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (water_motion_on > 0.5) {
		// Live ripple field (height and slope) from the GPU wave solver
		vec4 s = textureLod(water_surface, wp.xz / water_tank_xz, 0.0);
		VERTEX.y += s.r;
		vec3 n = normalize(vec3(-s.g, 1.0, -s.b));
		NORMAL = n;
		v_world_norm = normalize((MODEL_MATRIX * vec4(n, 0.0)).xyz);
		v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	} else {
	float t = TIME * (0.9 + 0.55 * agitation);
	float h = wave_height(wp.xz, t);
	VERTEX.y += h;

	float eps = 0.004;
	float hx = wave_height(wp.xz + vec2(eps, 0.0), t) - h;
	float hz = wave_height(wp.xz + vec2(0.0, eps), t) - h;
	vec3 wn = normalize(vec3(-hx / eps, 1.0, -hz / eps));
	NORMAL = wn;
	v_world_norm = normalize((MODEL_MATRIX * vec4(wn, 0.0)).xyz);
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	}
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	vec3 wn = normalize(v_world_norm);
	if (water_motion_on > 0.5) {
		// Per-pixel normal from the ripple slopes (the mesh is coarser than the ripples)
		vec4 s = texture(water_surface, v_world_pos.xz / water_tank_xz);
		wn = normalize(vec3(-s.g, 1.0, -s.b));
		NORMAL = normalize((VIEW_MATRIX * vec4(wn, 0.0)).xyz);
	}
	vec3 view_w = normalize(CAMERA_POSITION_WORLD - v_world_pos);
	float ndotv = clamp(abs(dot(wn, view_w)), 0.0, 1.0);
	// Physical water Schlick Fresnel (F0 = 0.02)
	float fresnel = 0.02 + 0.98 * pow(1.0 - ndotv, 4.5);

	// Crisp glowing meniscus rim where water meets the 4 glass walls
	float edge_x = min(v_world_pos.x, water_tank_xz.x - v_world_pos.x);
	float edge_z = min(v_world_pos.z, water_tank_xz.y - v_world_pos.z);
	float meniscus = 1.0 - smoothstep(0.0, 0.007, min(edge_x, edge_z));

	// Overhead linear LED bar reflection shimmer on tilted wave crests (world space!)
	vec3 nearest_led = vec3(clamp(v_world_pos.x, 0.14, water_tank_xz.x - 0.14), water_surface_y + 0.15, 0.5 * water_tank_xz.y);
	vec3 led_dir = normalize(nearest_led - v_world_pos);
	vec3 h_vec = normalize(led_dir + view_w);
	float spec_led = pow(clamp(dot(wn, h_vec), 0.0, 1.0), 260.0);

	vec3 water_col = mix(vec3(0.025, 0.10, 0.16), vec3(0.34, 0.52, 0.68), fresnel);
	ALBEDO = water_col;
	EMISSION = vec3(0.55, 0.72, 1.0) * (spec_led * 0.72 + meniscus * 0.22) * lamp_light;
	ROUGHNESS = 0.14;
	SPECULAR = 0.42;
	ALPHA = clamp(0.09 + fresnel * 0.42 + meniscus * 0.36 + spec_led * 0.28, 0.08, 0.72);
}
