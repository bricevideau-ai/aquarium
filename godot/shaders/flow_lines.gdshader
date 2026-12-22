shader_type spatial;
render_mode unshaded;
// Flow arrows and streamlines in their vertex colours.

#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	ALBEDO = COLOR.rgb;
}
