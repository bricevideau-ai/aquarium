shader_type spatial;
render_mode depth_draw_opaque;

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
uniform float caustic_strength : hint_range(0.0, 2.0) = 0.90;
uniform float caustic_speed : hint_range(0.1, 3.0) = 0.85;
// Light guided down the glass into the sand: e-folding depth (m), strength, and the share of
// light left deep down (room light through the front glass)
uniform float glass_guide_depth : hint_range(0.002, 0.08) = 0.011;
uniform float glass_guide_gain : hint_range(0.0, 2.0) = 0.85;
uniform float glass_deep_floor : hint_range(0.0, 1.0) = 0.12;

// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec4 v_eco;
varying vec3 v_local;
varying float v_kind;
varying float v_seed;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	float n000 = hash31(i + vec3(0.0, 0.0, 0.0));
	float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
	float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
	float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
	float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
	float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
	float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
	float n111 = hash31(i + vec3(1.0, 1.0, 1.0));
	float nx00 = mix(n000, n100, f.x);
	float nx10 = mix(n010, n110, f.x);
	float nx01 = mix(n001, n101, f.x);
	float nx11 = mix(n011, n111, f.x);
	float nxy0 = mix(nx00, nx10, f.y);
	float nxy1 = mix(nx01, nx11, f.y);
	return mix(nxy0, nxy1, f.z);
}

float liquid_caustic(vec2 uv, float t) {
	vec2 warp = vec2(
		sin(uv.y * 1.45 + t * 1.05) + 0.55 * cos(uv.x * 1.9 - t * 0.85),
		cos(uv.x * 1.35 - t * 0.92) + 0.55 * sin(uv.y * 2.1 + t * 1.15)
	) * 0.36;
	vec2 p = uv + warp;
	vec2 i = floor(p);
	vec2 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			float h = hash31(vec3(i + g, 2.3));
			vec2 o = 0.5 + 0.42 * sin(t * 1.1 + 6.2831 * vec2(h, fract(h * 17.3)));
			vec2 r = g + o - f;
			float d = dot(r, r);
			if (d < d1) {
				d2 = d1;
				d1 = d;
			} else if (d < d2) {
				d2 = d;
			}
		}
	}
	float ridge = sqrt(d2) - sqrt(d1);
	return pow(clamp(1.0 - ridge * 2.35, 0.0, 1.0), 3.4);
}

vec3 hash3i(float n) {
	return fract(sin(vec3(n * 12.9898, n * 78.233, n * 37.719)) * 43758.5453);
}

// Radius of a fractured, water-worn grain along unit direction `d`: a convex polytope cut by
// six random fracture planes, partly rounded off by tumbling, with a little lumpiness.
float grain_radius(vec3 d, float seed) {
	float r = 1.25;
	for (int k = 0; k < 6; k++) {
		vec3 h = hash3i(seed * 7.13 + float(k) * 1.618);
		vec3 n = normalize(h * 2.0 - 1.0 + vec3(0.0001));
		float o = mix(0.55, 0.92, fract(h.x * 13.7 + h.z));
		float c = dot(d, n);
		if (c > 0.02) {
			r = min(r, o / c);
		}
	}
	float wear = mix(0.08, 0.38, fract(seed * 0.3183));
	r = mix(min(r, 1.0), 0.85, wear);
	return r * (1.0 + 0.07 * (noise3(d * 2.7 + seed) - 0.5));
}

void vertex() {
	v_seed = float(INSTANCE_ID) * 0.6180339 + 3.0;
	vec3 d = normalize(VERTEX);
	vec3 t1 = normalize(cross(d, abs(d.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
	vec3 t2 = cross(d, t1);
	float e = 0.03;
	vec3 p0 = d * grain_radius(d, v_seed);
	vec3 d1 = normalize(d + t1 * e);
	vec3 d2 = normalize(d + t2 * e);
	vec3 p1 = d1 * grain_radius(d1, v_seed);
	vec3 p2 = d2 * grain_radius(d2, v_seed);
	VERTEX = p0;
	NORMAL = normalize(cross(p1 - p0, p2 - p0));
	if (dot(NORMAL, d) < 0.0) {
		NORMAL = -NORMAL;
	}
	v_local = p0;
	v_kind = COLOR.a;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_eco = INSTANCE_CUSTOM;
	// Whole grains go or stay, so the cut edge looks like loose sand
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	v_caustic = 1.0;
	vec3 wp = v_world_pos;
	vec3 wn = normalize(v_world_norm);

	// Porous coral skeleton: corallite pits and micro-grain, in grain space so they stay put
	vec3 lp = v_local * 3.0 + v_seed;
	float micro = noise3(lp * 6.0);
	float pits = smoothstep(0.20, 0.44, noise3(lp * 3.2));
	// Corallite pores: small dark pits scattered over the grain
	float pore = smoothstep(0.78, 0.9, noise3(lp * 9.0)) * smoothstep(0.4, 0.7, noise3(lp * 1.7)) * 0.35;
	vec3 col = v_color * mix(0.80, 1.06, micro * 0.5 + pits * 0.5) * (1.0 - pore);
	float rough_kind = 0.0;
	if (v_kind > 0.75) {
		// Shell fragment: banded brown, smoother and glossier
		float band = 0.5 + 0.5 * sin(v_local.x * 9.0 + noise3(lp) * 2.0);
		col = mix(col, vec3(0.70, 0.62, 0.50), band * 0.55);
		rough_kind = -0.3;
	} else if (v_kind > 0.25) {
		// Coralline-encrusted fragment: pink with chalky speckles
		col = mix(col, vec3(0.62, 0.55, 0.52), smoothstep(0.6, 0.8, noise3(lp * 5.0)) * 0.5);
	}

	// Grains buried against the glass carry (glass normal, -depth) instead of films. Light
	// reaches them only along the glass: it enters the pane and the thin water film at the sand
	// line and is lost into the grains it touches on the way down, so it falls off roughly
	// exponentially with depth (`glass_guide_depth`). The faces pressed to the glass get it;
	// faces turned into the grain contacts stay dark (the shadow map cannot resolve those).
	bool buried = v_eco.a < 0.0;
	float contact = 1.0;
	float bury = 0.0;
	float guided = 0.0;
	float deep = 0.0;
	if (buried) {
		// Each glass pane the grain touches, weighted by how near it is (two in a corner):
		// a face takes the light of whichever pane it is turned to best
		float wx = abs(v_eco.r);
		float wz = abs(v_eco.b);
		float fx = mix(-1.0, dot(wn, vec3(sign(v_eco.r), 0.0, 0.0)), wx);
		float fz = mix(-1.0, dot(wn, vec3(0.0, 0.0, sign(v_eco.b))), wz);
		float facing = max(fx, fz);
		float bdepth = -v_eco.a;
		bury = smoothstep(0.002, 0.012, bdepth);
		float fall = exp(-bdepth / glass_guide_depth);
		deep = (1.0 - fall) * bury;
		guided = fall * smoothstep(-0.1, 0.8, facing);
		float c = mix(0.35, 1.0, smoothstep(0.0, 0.75, facing)) * mix(glass_deep_floor, 1.0, fall);
		contact = mix(1.0, c, bury);
	}
	vec4 eco = buried ? vec4(0.0) : v_eco;

	// Phase 3 living benthic films on real 3D coral pebbles (golden diatoms, red dead-zone cyano, organic detritus)
	float up_face = smoothstep(-0.10, 0.65, wn.y);
	float eco_n = noise3(wp * 85.0);
	float diat = clamp(eco.r, 0.0, 1.0);
	float cyano = clamp(eco.b, 0.0, 1.0);
	float det = clamp(eco.a, 0.0, 1.0);
	// Golden-amber diatom dusting on sunlit upper pebble faces (cleared cleanly along Cerith snail trails!)
	float diat_mask = smoothstep(0.06, 0.58, diat * (0.72 + 0.55 * eco_n)) * up_face;
	vec3 diat_col = mix(vec3(0.26, 0.16, 0.045), vec3(0.42, 0.27, 0.085), micro);
	col = mix(col, diat_col, diat_mask * 0.80);
	// Grey-tan organic detritus floc settling into pebble hollows
	float det_mask = smoothstep(0.18, 0.85, det * (0.65 + 0.55 * (1.0 - up_face))) * 0.58;
	col = mix(col, vec3(0.14, 0.12, 0.085), det_mask);
	// Deep oxblood-maroon velvety cyanobacteria mat in stagnant overfed pockets
	float cyano_mask = smoothstep(0.10, 0.46, cyano * (0.78 + 0.45 * eco_n)) * up_face;
	vec3 cyano_col = mix(vec3(0.052, 0.003, 0.006), vec3(0.125, 0.010, 0.016), micro);
	col = mix(col, cyano_col, cyano_mask * 0.92);

	// Subtle underwater liquid caustics dancing on upward-facing crowns of the 3D pebbles
	float depth = max(water_surface_y - wp.y, 0.0);
	float t = TIME * caustic_speed;
	vec2 proj_uv = wp.xz * 13.0 + vec2(depth * 0.52, -depth * 0.34);
	mat2 rot = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	float c1 = liquid_caustic(proj_uv + vec2(t * 0.18, t * 0.12), t * 1.05);
	float c2 = liquid_caustic(rot * (proj_uv * 1.37) - vec2(t * 0.15, -t * 0.17), t * 0.88 + 2.3);
	vec3 caustic_rgb = vec3(c1 * 0.85, c1 * 0.62 + c2 * 0.50, (c1 + c2) * 0.65) * 1.15;

	float up_mask = smoothstep(-0.05, 0.60, wn.y);
	float depth_fade = exp(-depth * 1.45);
	vec3 caustic_add = caustic_rgb * up_mask * depth_fade * caustic_strength * light_intensity;
	if (water_motion_on > 0.5) {
		v_caustic = water_caustic_at(wp);
		caustic_add = vec3(0.0);
	}

	// Subtle Beer-Lambert underwater depth tint (very light so white coral pebbles stay luminous!)
	float cam_dist = length(CAMERA_POSITION_WORLD - wp);
	float water_tint_amt = clamp((cam_dist - 0.45) * 0.08 + depth * 0.08, 0.0, 0.12);
	col = mix(col, vec3(0.02, 0.08, 0.16), water_tint_amt);

	// Subtle translucent aragonite bounce so undersides stay warm cream while preserving crisp 3D shadows & caustics!
	vec3 sss_warm = mix(0.025, 0.065, smoothstep(-0.3, 0.8, wn.y)) * lamp_light;
	if (buried) {
		caustic_add = vec3(0.0);
		// The overhead light itself is blocked by the grains above; what is left arrives guided
		v_caustic = mix(1.0, 0.12, bury);
	}
	// What light survives deep in the sand has crossed many wet, film-coated grains: warm olive
	col *= mix(vec3(1.0), vec3(0.88, 0.80, 0.58), deep);
	ALBEDO = col * 0.80 * contact;
	EMISSION = (col * sss_warm + caustic_add * 0.44 * (col + vec3(0.05, 0.08, 0.10))) * contact
		+ col * guided * bury * glass_guide_gain * lamp_light;
	ROUGHNESS = clamp(mix(0.80, 0.58, pits) + rough_kind, 0.15, 1.0);
	SPECULAR = 0.40;
	METALLIC = 0.0;
}
