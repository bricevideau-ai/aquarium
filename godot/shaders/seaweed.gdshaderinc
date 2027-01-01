// Seaweeds other than Sargassum (reef_procgen::seaweed, seaweedvis.rs). UV = (across, how limp), UV2 = (0 middle to
// 1 edge or end, random number of the organ), COLOR = (light among the fronds, age, place along the organ in cm,
// 1 flesh or 0 root). INSTANCE_CUSTOM = (random number, how well fed, height in m, 1 = lies loose).

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

uniform vec3 young_color : source_color = vec3(0.40, 0.60, 0.15);
uniform vec3 old_color : source_color = vec3(0.12, 0.28, 0.08);
// Paler edges and ends, and how much of them there is
uniform vec3 edge_color : source_color = vec3(0.70, 0.80, 0.40);
uniform float edge = 0.0;
// Seaweed short of nitrogen turns this way
uniform vec3 hungry_color : source_color = vec3(0.62, 0.62, 0.28);
uniform float rough = 0.45;
uniform float gloss = 0.5;
// Light that shines through
uniform float thin = 0.5;
// How far it bends with the water (1 = as far as it is long)
uniform float limber = 0.5;
// Cells of a thread per centimetre, 0 = none to be seen
uniform float cells_cm = 0.0;
// Half thickness of a thread (m): it is drawn at least a pixel wide
uniform float thread_m = 0.0;
// How much the organs of one plant differ in colour
uniform float motley = 0.0;
// Bubbles: a clear cell with a silvery sheen
uniform float glassy = 0.0;
// Depth of the fine wrinkles of a sheet
uniform float wrinkle = 0.0;

varying vec3 v_world_pos;
varying float v_caustic;
varying float v_random;
varying float v_fed;
varying float v_core;
varying vec3 v_local;

void vertex() {
	vec3 wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 root = MODEL_MATRIX[3].xyz;
	float tall = INSTANCE_CUSTOM.z;
	float limp = UV.y;
	v_random = fract(INSTANCE_CUSTOM.x + UV2.y);
	v_fed = INSTANCE_CUSTOM.y;
	v_core = step(UV.y, -0.5);
	v_local = VERTEX;
	if (water_motion_on > 0.5 && limber > 0.0 && limp > 0.0) {
		vec3 u = water_velocity_at(root + vec3(0.0, max(0.6 * tall, 0.015), 0.0)).xyz;
		float speed = length(u);
		vec3 way = u / max(speed, 1e-4) * (1.0 - exp(-speed / 0.12)) * limber;
		float phase = 6.283 * v_random;
		float beat = sin(TIME * (1.1 + 1.3 * UV2.y) + phase - limp * 2.2);
		vec3 across = normalize(cross(way + vec3(1e-4, 0.0, 2e-4), vec3(0.0, 1.0, 0.0)));
		way += (across * beat + 0.5 * way * sin(TIME * 0.7 + phase)) * 0.28 * limber * min(speed / 0.08, 1.0);
		vec3 rel = wp - root;
		vec3 bent = rel + way * tall * limp * limp;
		wp = root + bent * (length(rel) / max(length(bent), 1e-6));
	}
	if (thread_m > 0.0 && v_core < 0.5) {
		float away = -(VIEW_MATRIX * vec4(wp, 1.0)).z;
		float pixel = away / (PROJECTION_MATRIX[1][1] * 0.5 * VIEWPORT_SIZE.y);
		wp += normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz) * max(0.45 * pixel - thread_m, 0.0);
	}
	wp = within_glass(wp, 0.0008);
	v_world_pos = wp;
	VERTEX = (inverse(MODEL_MATRIX) * vec4(wp, 1.0)).xyz;
	v_caustic = water_caustic_at(wp);
}

// Curly threads that run along `way`, `apart` metres from each other
float threads(vec2 p, vec2 way, float apart, float seed) {
	float x = dot(p, way) / apart + 3.2 * noise2(p * 230.0 + seed) + 1.4 * noise2(p * 560.0 - seed);
	float px = clamp(fwidth(x), 0.0, 2.0);
	return mix(1.0 - smoothstep(0.16, 0.34, abs(fract(x) - 0.5)), 0.4, smoothstep(0.5, 1.4, px));
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	float among = COLOR.r;
	float age = COLOR.g;
	float flesh = COLOR.a;
	float mott = noise2(vec2(UV.x * 5.0, COLOR.b * 4.0) + 17.0 * UV2.y);
	vec3 col = mix(young_color, old_color, clamp(age + 0.35 * (v_random - 0.5) + motley * (UV2.y - 0.35), 0.0, 1.0));
	col *= mix(0.84, 1.16, mott);
	col = mix(col, hungry_color * mix(0.7, 1.0, among), 0.75 * (1.0 - v_fed));
	col = mix(col, edge_color, edge * smoothstep(0.55, 1.0, UV2.x) * mix(0.55, 1.0, age));
	float roughness = rough;
	if (wrinkle > 0.0) {
		// Fine wrinkles all over a thin sheet
		vec2 q = vec2(UV.x * 26.0, COLOR.b * 1.6) + 31.0 * UV2.y;
		vec2 h = vec2(noise2(q + vec2(0.25, 0.0)) - noise2(q - vec2(0.25, 0.0)),
			noise2(q + vec2(0.0, 0.25)) - noise2(q - vec2(0.0, 0.25)));
		NORMAL = normalize(NORMAL + wrinkle * vec3(h, 0.0));
	}
	vec3 n = normalize(NORMAL);
	float facing = clamp(dot(n, normalize(VIEW)), 0.0, 1.0);
	if (v_core > 0.5) {
		vec2 q = v_local.xy + vec2(0.6, 0.3) * v_local.z;
		float over = threads(q, vec2(0.8, 0.6), 0.0011, 3.0);
		float next = threads(q, vec2(-0.5, 0.87), 0.0010, 11.0);
		float under = threads(q, vec2(0.97, -0.25), 0.0009, 23.0);
		col = mix(old_color * 0.45, young_color, max(over, max(0.72 * next, 0.45 * under)));
	} else if (cells_cm > 0.0) {
		// Dark cells, each with a pale wall; from afar only their mean is seen
		float x = COLOR.b * cells_cm;
		float px = fwidth(x);
		float wall = smoothstep(0.30, 0.46, abs(fract(x) - 0.5));
		wall = mix(wall, 0.18, smoothstep(0.4, 1.2, px));
		col = mix(col, edge_color, 0.5 * wall);
	}
	if (glassy > 0.0) {
		// The green lies along the wall: deeper towards the rim, light through the middle
		float rim = 1.0 - facing;
		col = mix(young_color, old_color, smoothstep(0.15, 0.85, rim));
		col *= mix(1.0, 0.55, age);
		// Silver-blue rings of light in the wall, and what has settled on it
		vec3 up = (INV_VIEW_MATRIX * vec4(reflect(-VIEW, n), 0.0)).xyz;
		// The bright surface mirrored in it, and rings of light in the wall
		float window = smoothstep(0.80, 0.93, up.y + 0.05 * noise2(up.xz * 5.0 + 9.0 * v_random));
		float ring = smoothstep(0.42, 0.56, rim) * (1.0 - smoothstep(0.58, 0.80, rim));
		ring *= smoothstep(0.35, 0.75, noise2(n.xy * 2.5 + 20.0 * v_random));
		col += glassy * edge_color * (0.34 * window + 0.30 * ring + 0.16 * pow(rim, 3.0));
		float specks = smoothstep(0.72, 0.80, noise2(vec2(atan(v_world_pos.x, v_world_pos.z), v_world_pos.y) * 700.0));
		col = mix(col, vec3(0.45, 0.42, 0.34), 0.35 * specks * age);
		roughness = mix(rough, 0.5, 0.5 * specks * age);
	}
	if (v_core > 0.5) {
		roughness = 0.8;
	}
	col = mix(vec3(0.62, 0.58, 0.44), col, flesh);
	float shade = mix(thread_m > 0.0 ? 0.12 : 0.30, 1.0, among);
	ALBEDO = col * shade * mix(1.0, v_caustic, 0.5);
	ROUGHNESS = roughness;
	SPECULAR = gloss;
	BACKLIGHT = col * thin * shade * mix(1.0, v_caustic, 0.5);
	AO = shade;
	AO_LIGHT_AFFECT = 0.35;
}
