// What the shaders of all fishes share: their uniforms, noise, and the bones of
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

varying vec3 v_world_pos;
varying vec3 v_local;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
	               mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
	           mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
	               mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

vec3 turned(vec4 q, vec3 v) {
	return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Put the point `p` (body lengths) of a straight fish where its bones `a` and `b` hold it.
void place(vec3 p, int a, int b, float w, inout vec3 vertex, inout vec3 normal) {
	p *= body_length;
	vertex = mix(turned(bones[2 * a], p) + bones[2 * a + 1].xyz,
	             turned(bones[2 * b], p) + bones[2 * b + 1].xyz, w);
	normal = normalize(mix(turned(bones[2 * a], normal), turned(bones[2 * b], normal), w));
}

// 1 on a line of half width `w` at 0
float line(float d, float w) {
	float e = fwidth(d) + 0.2 * w;
	return 1.0 - smoothstep(w - e * 0.5, w + e * 0.5, abs(d));
}
