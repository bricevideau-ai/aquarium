shader_type particles;
// Marine snow / micro-bubbles carried by the live LES velocity field. Unresolved eddies are
// added as a random walk with the local Smagorinsky eddy diffusivity (displacement
// sqrt(2 nu_t dt) per step), and detritus sinks slowly.

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

uniform float sink_speed = 0.0008;

float hash11(uint x) {
	x ^= x >> 16u;
	x *= 0x7feb352du;
	x ^= x >> 15u;
	x *= 0x846ca68bu;
	x ^= x >> 16u;
	return float(x & 0xFFFFFFu) / 16777215.0;
}

void start() {
	if (RESTART_POSITION) {
		uint s = INDEX * 7919u + RANDOM_SEED * 104729u;
		vec3 r = vec3(hash11(s), hash11(s + 1u), hash11(s + 2u));
		float top = water_surface_y - 0.004 - water_box_min.y;
		TRANSFORM = mat4(1.0);
		TRANSFORM[3].xyz = water_box_min + r * vec3(water_box_size.x, top, water_box_size.z);
	}
	VELOCITY = vec3(0.0);
}

void process() {
	vec3 p = TRANSFORM[3].xyz;
	// Specks in the part of the tank that is cut away keep drifting, unseen
	float size = section_removed(p) ? 0.0 : 1.0;
	TRANSFORM[0].xyz = vec3(size, 0.0, 0.0);
	TRANSFORM[1].xyz = vec3(0.0, size, 0.0);
	TRANSFORM[2].xyz = vec3(0.0, 0.0, size);
	vec4 u = water_velocity_at(p);
	uint s = INDEX * 7919u + uint(TIME * 977.0) * 104729u + RANDOM_SEED;
	vec3 xi = vec3(hash11(s), hash11(s + 1u), hash11(s + 2u)) * 2.0 - 1.0;
	// Uniform noise on [-1,1] has variance 1/3: scale to unit variance.
	vec3 walk = xi * 1.732 * sqrt(2.0 * max(u.w, 1.4e-9) / max(DELTA, 1e-4));
	VELOCITY = u.xyz + walk + vec3(0.0, -sink_speed, 0.0);
	if (p.y > water_surface_y - 0.003) {
		VELOCITY.y = min(VELOCITY.y, 0.0);
	}
	// Leave the tank or get trapped in rock/sand (zero velocity): respawn.
	vec3 rel = (p - water_box_min) / water_box_size;
	if (any(lessThan(rel, vec3(0.0))) || any(greaterThan(rel, vec3(1.0))) || dot(u.xyz, u.xyz) < 1e-12) {
		ACTIVE = false;
	}
}
