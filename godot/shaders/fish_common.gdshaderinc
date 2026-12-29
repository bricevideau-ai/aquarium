// What the shaders of all fishes share: their uniforms, and the bones of
// reef_procgen::fish_rig that move them.

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[52];
uniform float body_length = 0.06;
// Phase and height of the ripple along the long fins
uniform vec2 ripple = vec2(0.0);
uniform float fins = 1.0;
uniform float gape = 0.0;
uniform float breath = 0.0;
uniform vec2 gaze = vec2(0.0);
uniform float seed = 0.0;
// How far a dead one has turned pale
uniform float dead = 0.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#define LINE_SOFT 0.2
#include "res://shaders/bones.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;
