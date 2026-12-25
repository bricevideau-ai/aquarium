shader_type spatial;
render_mode blend_add, depth_draw_never, cull_disabled, unshaded;

uniform float intensity : hint_range(0.0, 1.0) = 0.16;

// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec2 v_uv;
varying vec3 v_world_pos;

void vertex() {
	v_uv = UV;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	// Soft animated volumetric light shafts streaming downward from the overhead reef LED
	float shaft1 = 0.5 + 0.5 * sin(v_uv.x * 22.0 + v_uv.y * 2.5 + TIME * 0.75);
	float shaft2 = 0.5 + 0.5 * sin(v_uv.x * 37.0 - v_uv.y * 1.8 - TIME * 0.52);
	float rays = pow(shaft1 * 0.6 + shaft2 * 0.4, 2.2);
	if (water_motion_on > 0.5) {
		// Shafts are the caustic light field seen edge-on: the irradiance the live surface
		// focuses at this point of the water column.
		rays = clamp((water_caustic_at(v_world_pos) - 0.7) * 0.6, 0.0, 2.0);
	}

	// Soft edge fade horizontally and vertically (strongest near water surface, fading toward sand)
	float horiz_fade = smoothstep(0.0, 0.22, v_uv.x) * smoothstep(1.0, 0.78, v_uv.x);
	float vert_fade = smoothstep(0.0, 0.15, v_uv.y) * smoothstep(1.0, 0.15, v_uv.y);

	vec3 beam_col = vec3(0.28, 0.66, 0.98);
	ALBEDO = beam_col * rays * horiz_fade * vert_fade * intensity * lamp_light;
	float lamp = max(lamp_light.r, max(lamp_light.g, lamp_light.b));
	ALPHA = clamp(rays * horiz_fade * vert_fade * intensity * lamp, 0.0, 0.35);
}
