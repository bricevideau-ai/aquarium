// Body of a hermit crab. Shaders that define SHED draw the skin it has cast.

// Hermit crab (reef_procgen::hermit). COLOR = colour (linear), UV2.x = part (0 body, 1 to 4 walking legs,
// 5 and 6 claws, 7 eye stalk, 8 eye, 9 antenna), UV2.y = the place along a limb (0 root, 1 tip).

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
// Half the length over which it follows the ground (m)
uniform float half_length = 0.010;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/snail_drape.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

// Way walked in a full cycle of the legs (m); 100 of them are WALK_WRAP_M in snaildrape.rs
const float STRIDE = 0.007;
const float LIFT = 0.0013;

varying vec3 v_local;
varying vec3 v_world_pos;

// Where a foot is in its step: on the ground it stays where it is while the body moves on, then it
// is lifted and carried forward
vec2 foot(float phase) {
	float u = fract(phase);
	float reach = 0.25 * STRIDE;
	return u < 0.5 ? vec2(reach * (1.0 - 4.0 * u), 0.0)
			: vec2(reach * (4.0 * u - 3.0), LIFT * sin((u - 0.5) * TAU));
}

void vertex() {
	v_local = VERTEX;
	float own = INSTANCE_CUSTOM.g * 90.0;
	float t = TIME + own;
	int part = int(UV2.x + 0.5);
	float along = UV2.y;
	float side = VERTEX.x > 0.0 ? 1.0 : -1.0;
#ifndef SHED
	if (part >= 1 && part <= 4) {
		float walked = draped ? texelFetch(drape, ivec2(1, INSTANCE_ID), 0).a : 0.0;
		// Front right with rear left, front left with rear right
		float phase = walked / STRIDE + ((part == 1 || part == 4) ? 0.0 : 0.5) + (part > 2 ? 0.12 : 0.0);
		vec2 step = foot(phase + own);
		VERTEX.z += step.x * along;
		VERTEX.y += step.y * along;
	} else if (part == 5 || part == 6) {
		// The claws pluck in turns and bring what they got to the mouth
		float turn = sin(t * 2.6 + (part == 5 ? 0.0 : PI)) * (0.55 + 0.45 * sin(t * 0.43));
		float up = max(turn, 0.0) * along * along;
		VERTEX.y += 0.0014 * up;
		VERTEX.z -= 0.0022 * up;
		VERTEX.x -= side * 0.0007 * up;
	} else if (part == 7 || part == 8) {
		VERTEX.x += 0.0004 * along * sin(t * 0.8 + side);
		VERTEX.z += 0.0004 * along * sin(t * 0.57 + 2.0 * side);
	} else if (part == 9) {
		float a2 = along * along;
		VERTEX.y += 0.0022 * a2 * sin(t * 1.3 + 1.7 * side) + 0.0006 * a2 * sin(t * 7.0);
		VERTEX.z += 0.0030 * a2 * sin(t * 0.9 + 2.9 * side);
	}
#endif
	if (draped) {
		drape_body(VERTEX, NORMAL, half_length, INSTANCE_ID);
	}
	// Soft parts flatten against a pane
	VERTEX = (inverse(MODEL_MATRIX) * vec4(inside_glass((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz), 1.0)).xyz;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	vec3 col = COLOR.rgb;
	int part = int(UV2.x + 0.5);
	float rough = 0.38;
	if (part == 8) {
		rough = 0.06;
	} else if (part <= 6) {
		// Small pale and dark dots on the armour
		vec3 cell = floor(v_local * 3200.0);
		float dots = hash31(cell);
		vec3 off = fract(v_local * 3200.0) - 0.5;
		float dot_here = 1.0 - smoothstep(0.22, 0.42, length(off));
		bool claw = part >= 5 || part == 0;
		vec3 pale = claw ? vec3(0.50, 0.55, 0.58) : vec3(0.10, 0.09, 0.11);
		col = mix(col, pale, dot_here * step(claw ? 0.72 : 0.80, dots));
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	col = mix(col, vec3(0.015, 0.065, 0.13), tint);
#ifdef SHED
	// A thin skin, drained of most of its colour
	float rim = 1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	col = mix(vec3(0.42, 0.38, 0.30), col, 0.45);
	ALPHA = clamp(0.40 + 0.5 * rim * rim, 0.0, 0.92);
#endif
	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	EMISSION = col * 0.02 * light_intensity;
}
