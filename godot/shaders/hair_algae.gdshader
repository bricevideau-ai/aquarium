shader_type spatial;
// All threads have nearly the same colour, so they need no sorting: they are blended like a mist
render_mode cull_disabled, depth_draw_never;

// Tufts of hair algae (hairvis.rs). Each instance is a tuft of height 1, scaled to the stand.
// UV = (across, along) a strip that carries THREADS threads, UV2.x = a random number per strip,
// INSTANCE_CUSTOM = (random number, how dense the stand is, height in m, width in m).

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying float v_caustic;
varying float v_along;
varying vec3 v_tint;
varying float v_dense;
varying float v_across;
varying flat float v_id;
varying flat vec2 v_size;

const float THREADS = 9.0;
const float THREAD_M = 0.00022;

float hash21(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

// Part of a pixel `px` wide at `x` that a thread from at - w to at + w covers (in cells)
float covers(float x, float px, float at, float w) {
	return max(min(at + w, x + 0.5 * px) - max(at - w, x - 0.5 * px), 0.0) / px;
}

void vertex() {
	float id = INSTANCE_CUSTOM.x;
	float tall = INSTANCE_CUSTOM.z;
	vec3 wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 root = MODEL_MATRIX[3].xyz;
	float along = UV.y;
	if (water_motion_on > 0.5) {
		// Limp threads stream with the water a little above them and flutter in it
		vec3 u = water_velocity_at(root + normalize(MODEL_MATRIX[1].xyz) * max(tall, 0.012)).xyz;
		float speed = length(u);
		vec3 way = u / max(speed, 1e-4) * (1.0 - exp(-speed / 0.05)) * 0.9;
		float phase = 6.283 * fract(id * 7.0 + UV2.x);
		float beat = sin(TIME * (1.6 + 2.2 * UV2.x) + phase - along * 2.5);
		vec3 across = normalize(cross(way + vec3(1e-4, 0.0, 2e-4), vec3(0.0, 1.0, 0.0)));
		way += across * beat * 0.25 * min(speed / 0.06, 1.0);
		vec3 rel = wp - root;
		vec3 bent = rel + way * tall * along * along;
		wp = root + bent * (length(rel) / max(length(bent), 1e-6));
	}
	v_world_pos = wp;
	VERTEX = (inverse(MODEL_MATRIX) * vec4(wp, 1.0)).xyz;
	// Lit like the round thread it stands for: from all sides, mostly from above
	NORMAL = normalize(inverse(mat3(MODEL_MATRIX)) * normalize(vec3(0.0, 1.0, 0.0)
		+ 0.6 * (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz / max(tall, 1e-3)));
	v_along = along;
	v_across = UV.x;
	v_id = floor(997.0 * fract(id * 13.0 + UV2.x));
	v_size = vec2(0.26 * INSTANCE_CUSTOM.w, tall);
	v_dense = INSTANCE_CUSTOM.y;
	// Yellow-green inside, nearly colourless at the thin tips
	vec3 foot = vec3(0.34, 0.34, 0.10);
	vec3 tip = vec3(0.52, 0.53, 0.42);
	v_tint = mix(foot, tip, smoothstep(0.1, 1.0, along + 0.3 * (UV2.x - 0.5)));
	v_caustic = water_caustic_at(wp);
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	// Threads that wander over the strip, with short side branches towards the tips
	float x = v_across * THREADS;
	float w = 0.5 * THREAD_M / max(v_size.x, 1e-4) * THREADS;
	// A pixel wider than the space between threads sees their mean
	float px = clamp(fwidth(x), 1e-4, 1.6);
	float cover = 0.0;
	for (float k = -1.0; k <= 1.0; k += 1.0) {
		float cell = floor(x) + k;
		if (cell < 0.0 || cell >= THREADS) {
			continue;
		}
		float r = hash21(vec2(cell, v_id));
		float at = cell + 0.5 + 0.6 * (r - 0.5) + 0.35 * sin(v_along * (5.0 + 4.0 * r) + 40.0 * r) * v_along;
		float ends = 0.55 + 0.45 * hash21(vec2(cell + 31.0, v_id));
		float here = 1.0 - smoothstep(ends - 0.04, ends, v_along);
		cover += here * covers(x, px, at, w);
		float up = v_along * v_size.y / 0.004 + 9.0 * r;
		float side = (mod(floor(up), 2.0) < 1.0) ? 1.0 : -1.0;
		float reach = fract(up) * 0.55;
		float branch = 0.7 * covers(x, px, at + side * reach, w) * smoothstep(0.35, 0.7, v_along / ends);
		cover += here * branch;
	}
	ALPHA = min(cover, 1.0);
	// Threads shade each other: dark at the foot of a dense stand
	float shade = mix(1.0 - 0.55 * v_dense, 1.0, smoothstep(0.0, 0.8, v_along));
	ALBEDO = v_tint * shade * mix(1.0, v_caustic, 0.5);
	ROUGHNESS = 0.6;
	SPECULAR = 0.25;
	BACKLIGHT = v_tint * 0.8 * shade;
	AO = shade;
}
