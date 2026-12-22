shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

// Sargassum (reef_procgen::sargassum). The mesh is in the still-water pose; each vertex follows
// the point of the moving branch it hangs on. UV2 = (8 * branch + part, place along the branch),
// COLOR.a = distance from the stem / 12 cm, UV = across -1..1 and along 0..1 on leaves.

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

uniform sampler2D nodes_rest : filter_nearest, repeat_disable;
uniform sampler2D nodes_now : filter_nearest, repeat_disable;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

const float FLEX_RANGE = 0.12;
const float LEAF_STRIP = 1.12;

varying vec3 v_world_pos;
varying flat float v_part;
varying flat float v_id;
varying float v_caustic;

float hash11(float p) {
	p = fract(p * 0.1031);
	p *= p + 33.33;
	return fract(p * (p + p));
}

float hash21(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float noise2(vec2 x) {
	vec2 i = floor(x);
	vec2 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1, 0)), f.x),
	           mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), f.x), f.y);
}

vec3 node(sampler2D nodes, int i, int b) {
	return texelFetch(nodes, ivec2(clamp(i, 0, 31), b), 0).xyz;
}

// Place and direction of branch b at t in 0..1
void branch_at(sampler2D nodes, int b, float t, out vec3 pos, out vec3 dir) {
	float f = clamp(t, 0.0, 1.0) * 31.0;
	int k = min(int(f), 30);
	float r = f - float(k);
	vec3 a = node(nodes, k - 1, b);
	vec3 p0 = node(nodes, k, b);
	vec3 p1 = node(nodes, k + 1, b);
	vec3 c = node(nodes, k + 2, b);
	// Catmull-Rom keeps the stem round between the points
	vec3 m0 = (k == 0) ? p1 - p0 : 0.5 * (p1 - a);
	vec3 m1 = (k == 30) ? p1 - p0 : 0.5 * (c - p0);
	float r2 = r * r;
	float r3 = r2 * r;
	pos = (2.0 * r3 - 3.0 * r2 + 1.0) * p0 + (r3 - 2.0 * r2 + r) * m0
		+ (3.0 * r2 - 2.0 * r3) * p1 + (r3 - r2) * m1;
	dir = normalize((6.0 * r2 - 6.0 * r) * (p0 - p1) + (3.0 * r2 - 4.0 * r + 1.0) * m0
		+ (3.0 * r2 - 2.0 * r) * m1);
}

vec3 turn(vec3 x, vec3 a, vec3 b) {
	vec3 c = cross(a, b);
	float k = 1.0 / max(1.0 + dot(a, b), 0.05);
	return x + cross(c, x) + k * cross(c, cross(c, x));
}

void vertex() {
	int code = int(UV2.x + 0.5);
	int b = code / 8;
	v_part = float(code - 8 * b);
	v_id = float(b) * 17.0 + floor(UV2.y * 997.0);
	if (v_part < 2.5) {
		vec3 rp, rd, np, nd;
		branch_at(nodes_rest, b, UV2.y, rp, rd);
		branch_at(nodes_now, b, UV2.y, np, nd);
		vec3 rel = turn(VERTEX - rp, rd, nd);
		vec3 n = turn(NORMAL, rd, nd);
		float flex = COLOR.a * FLEX_RANGE;
		if (flex > 0.0 && water_motion_on > 0.5) {
			// Leaves and side branches are limp: they stream with the water around them, and
			// flutter in it
			vec3 u = water_velocity_at(np).xyz;
			float speed = length(u);
			float phase = hash11(v_id) * 6.283;
			vec3 w = u / max(speed, 1e-4) * (1.0 - exp(-speed / 0.07)) * 0.8;
			float beat = sin(TIME * (2.0 + 2.5 * hash11(v_id + 3.0)) + phase - flex * 60.0);
			vec3 side = normalize(cross(nd, u + vec3(1e-4, 2e-4, 0.0)));
			w += side * beat * 0.22 * min(speed / 0.08, 1.0);
			float l = length(rel);
			vec3 bent = rel + w * flex;
			float lb = max(length(bent), 1e-6);
			n = normalize(turn(n, rel / max(l, 1e-6), bent / lb));
			rel = bent / lb * l;
		}
		VERTEX = np + rel;
		// Leaves that reach the surface lie flat under it
		float top = water_surface_y - 0.003;
		if (water_motion_on > 0.5) {
			top += texture(water_surface, VERTEX.xz / water_tank_xz).r;
		}
		float over = VERTEX.y - (top - 0.006);
		if (over > 0.0) {
			VERTEX.y -= over - 0.006 * (1.0 - exp(-over / 0.006));
			VERTEX.xz += rel.xz * min(over / max(length(rel.xz), 0.004), 1.0) * 0.5;
			n = normalize(mix(n, vec3(0.0, n.y < 0.0 ? -1.0 : 1.0, 0.0), 0.8 * min(over / 0.012, 1.0)));
		}
		NORMAL = n;
	}
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_caustic = water_caustic_at(v_world_pos);
}

// As leaf_outline() in reef_procgen::sargassum
float leaf_outline(float v) {
	if (v < 0.09) {
		return 0.10;
	}
	float x = (v - 0.09) / 0.91;
	float body = pow(x, 0.85) * sqrt(max(1.0 - pow(x, 4.5), 0.0)) * 1.32;
	return clamp(body, 0.10 * (1.0 - x), 1.0);
}

void fragment() {
	if (section_removed(v_world_pos)) {
		discard;
	}
	vec3 col = COLOR.rgb;
	float rough = 0.42;
	float thin = 0.0;
	float bump = 0.0;
	if (v_part > 0.5 && v_part < 1.5) {
		float v = UV.y;
		float strip = LEAF_STRIP * max(leaf_outline(min(v, 0.985)), 0.10);
		float x = abs(UV.x) * strip; // in half-widths of the leaf's widest part
		// Teeth point to the tip, coarser on some leaves
		float n_teeth = 9.0 + floor(5.0 * hash11(v_id + 1.0));
		float edge = leaf_outline(v);
		float tooth = fract(v * n_teeth + 0.3 * hash21(vec2(floor(v * n_teeth), v_id + sign(UV.x))));
		float depth = 0.13 * smoothstep(0.15, 0.4, v);
		edge = max(edge - depth * (1.0 - tooth), 0.35 * edge);
		if (x > edge) {
			discard;
		}
		thin = 0.55;
		float mott = noise2(vec2(UV.x * 3.0, v * 9.0) + v_id);
		col *= mix(0.78, 1.22, mott);
		// Midrib runs to the tip, thick and darker than the thin blade
		float rib = 1.0 - smoothstep(0.035, 0.11, x + 0.03 * v);
		col = mix(col, col * 0.62, rib);
		thin *= 1.0 - 0.8 * rib;
		bump = rib * 1.2 + noise2(vec2(UV.x * 9.0, v * 26.0) + v_id) * 0.35;
		// Cryptostomata: scattered pores with pale hair tufts
		vec2 g = vec2(UV.x * strip * 5.0, v * 15.0);
		vec2 cell = floor(g);
		vec2 at = cell + 0.25 + 0.5 * vec2(hash21(cell + v_id), hash21(cell + v_id + 9.1));
		float pore = 1.0 - smoothstep(0.07, 0.15, length(g - at));
		pore *= step(0.4, hash21(cell * 1.7 + v_id)) * (1.0 - rib);
		col = mix(col, vec3(0.045, 0.024, 0.008), pore * 0.75);
		// Worn, paler margin
		col = mix(col, col * vec3(1.5, 1.45, 1.3), 0.5 * smoothstep(0.75, 1.0, x / max(edge, 1e-3)));
	} else if (v_part > 1.5 && v_part < 2.5) {
		// Gas float: a thin-walled, glossy ball
		rough = 0.24;
		thin = 0.7;
	} else {
		bump = noise2(vec2(UV.x * 8.0, UV.y * 6.0));
		rough = 0.6;
		if (v_part > 2.5) {
			col *= mix(0.6, 1.5, noise2(v_world_pos.xz * 900.0));
		}
	}
	vec3 n = FRONT_FACING ? NORMAL : -NORMAL;
	vec3 dpdx = dFdx(VERTEX);
	vec3 dpdy = dFdy(VERTEX);
	vec3 r1 = cross(dpdy, n);
	vec3 r2 = cross(n, dpdx);
	float det = dot(dpdx, r1);
	if (abs(det) > 1e-14) {
		vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00012;
		n = normalize(n - clamp(g, vec3(-0.6), vec3(0.6)));
	}
	NORMAL = n;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	ALBEDO = mix(col, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.45;
	// Light through the tissue comes out golden
	BACKLIGHT = thin * vec3(1.25, 0.95, 0.35);
	EMISSION = col * 0.02 * light_intensity;
}

global uniform float fluor_excitation;

void light() {
	float ndl = dot(NORMAL, LIGHT);
	vec3 radiance = LIGHT_COLOR * ATTENUATION * v_caustic;
	DIFFUSE_LIGHT += radiance * (max(ndl, 0.0) + max(-ndl, 0.0) * BACKLIGHT) / PI;
	// Chlorophyll glows faintly deep red under UV light
	DIFFUSE_LIGHT += vec3(0.022, 0.0, 0.0005) * max(radiance.r, max(radiance.g, radiance.b))
		* fluor_excitation * abs(ndl) / PI / max(ALBEDO, vec3(0.002));
	vec3 h = normalize(VIEW + LIGHT);
	float a = max(ROUGHNESS * ROUGHNESS, 0.002);
	float ndh = clamp(dot(NORMAL, h), 0.0, 1.0);
	float dd = ndh * ndh * (a * a - 1.0) + 1.0;
	float d = a * a / (PI * dd * dd);
	float f = 0.03 + 0.97 * pow(1.0 - clamp(dot(LIGHT, h), 0.0, 1.0), 5.0);
	SPECULAR_LIGHT += radiance * max(ndl, 0.0) * d * f * 0.25 * SPECULAR_AMOUNT;
}
