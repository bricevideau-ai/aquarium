shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

uniform bool overlay_mode = false;

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec2 v_uv;

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

vec3 hash33(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yxz + 33.33);
	return fract((p.xxy + p.yxx) * p.zyx);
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

float fbm3(vec3 p) {
	float s = 0.0;
	float a = 0.5;
	for (int i = 0; i < 3; i++) {
		s += a * noise3(p);
		p = p * 2.05 + vec3(9.7, 5.3, 11.1);
		a *= 0.5;
	}
	return s;
}

// Organic 3D Voronoi returning (F1, F2-F1 gap, grain_id)
vec3 voronoi3(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	float id = 0.0;
	for (int z = -1; z <= 1; z++) {
		for (int y = -1; y <= 1; y++) {
			for (int x = -1; x <= 1; x++) {
				vec3 g = vec3(float(x), float(y), float(z));
				vec3 h = hash33(i + g);
				vec3 o = h * 0.78 + 0.11;
				vec3 r = g + o - f;
				float d = dot(r, r);
				if (d < d1) {
					d2 = d1;
					d1 = d;
					id = h.x;
				} else if (d < d2) {
					d2 = d;
				}
			}
		}
	}
	return vec3(sqrt(d1), sqrt(d2) - sqrt(d1), id);
}

// Tank-scale calibrated coarse 2-5 mm Indo-Pacific aragonite / Fiji-Pink crushed coral palette
vec3 biogenic_grain_color(float id, float micro) {
	if (id > 0.94) {
		// ~6% soft coral-pink / peach foraminifera & broken coralline bits
		return mix(vec3(0.45, 0.26, 0.22), vec3(0.58, 0.38, 0.32), micro);
	} else if (id > 0.83) {
		// ~11% warm sand-beige / pale ochre skeletal coral fragments
		return mix(vec3(0.37, 0.32, 0.23), vec3(0.48, 0.42, 0.32), micro);
	} else if (id > 0.60) {
		// ~23% translucent pearl-white / pale bone calcitic shell chips
		return mix(vec3(0.47, 0.46, 0.43), vec3(0.59, 0.58, 0.55), micro);
	} else {
		// ~60% creamy ivory coarse coral gravel
		return mix(vec3(0.45, 0.42, 0.34), vec3(0.57, 0.54, 0.45), micro);
	}
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_uv = UV;
}

void fragment() {
	float tag = v_uv.x; // 0.0 = coarse aragonite sand, 0.5 = plenum water void, 1.0 = hardware/screen
	if (overlay_mode && tag < 0.75) {
		// Clean, unperturbed scientific Viridis cutaway (O2 / pH / NO3 / H2S)
		ALBEDO = v_color;
		EMISSION = v_color * 0.12;
		ROUGHNESS = 0.75;
		METALLIC = 0.0;
	} else if (tag < 0.25) {
		// Polydisperse 2-5 mm coarse biogenic aragonite & crushed coral packed against front glass
		float ox_frac = clamp(v_color.r, 0.0, 1.0);
		float h2s_stain = clamp(v_color.g, 0.0, 0.92);
		float depth_frac = clamp(v_color.b, 0.0, 1.0);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);

		// Organic domain warp turns flat Voronoi cells into weathered irregular 2-4.5 mm coral pebbles!
		vec3 swarp = vec3(
			fbm3(wp * 88.0),
			fbm3(wp * 88.0 + vec3(4.3, 8.1, 2.7)),
			fbm3(wp * 88.0 - vec3(6.2, 1.9, 5.4))
		) * 0.36;

		// 3 layered realistic Jaubert grain sizes: 4mm coral rubble + 2mm carbonate gravel + 0.8mm grit
		vec3 g_big = voronoi3(wp * 230.0 + swarp);
		vec3 g_med = voronoi3(wp * 410.0 + swarp * 1.3 + vec3(5.1, 3.7, 9.2));
		vec3 g_sml = voronoi3(wp * 690.0 + vec3(2.4, 7.6, 1.8));
		float micro = noise3(wp * 760.0);

		// Blend coarse rubble pieces over medium grains over fine interstitial grit
		float is_big = step(0.58, g_big.z);
		float is_med = step(0.34, g_med.z);
		float id = mix(mix(g_sml.z, g_med.z, is_med), g_big.z, is_big);
		float edge = mix(mix(g_sml.y, g_med.y, is_med), g_big.y, is_big);
		float f1 = mix(mix(g_sml.x, g_med.x, is_med), g_big.x, is_big);

		// Clean underwater interstitial shadow voids between coarse aragonite grains
		float pore_void = smoothstep(0.02, 0.17, edge);
		float grain_dome = clamp(1.0 - f1 * 0.72, 0.38, 1.0);
		float micro_cav = smoothstep(0.14, 0.32, fbm3(wp * 115.0 + vec3(1.5, 4.2, 8.9)));

		vec3 pebble_col = biogenic_grain_color(id, micro);
		// Natural subtle vertical bedding stratification (bright oxic top -> gently warmer beige deeper)
		float strata = 0.96 + 0.05 * sin(wp.y * 150.0 + fbm3(wp * 25.0) * 5.0);
		vec3 depth_tint = mix(vec3(1.04, 1.02, 0.99), vec3(0.84, 0.80, 0.72), smoothstep(0.18, 0.92, depth_frac) * (1.0 - ox_frac * 0.50));
		pebble_col *= depth_tint * strata;

		// Subtle natural glass-sand micro-biofilm wisps (faint olive/ochre streaks near mid-depth)
		float film_wisp = smoothstep(0.70, 0.90, fbm3(vec3(wp.x * 26.0, wp.y * 70.0, wp.z * 26.0)))
			* smoothstep(0.08, 0.38, depth_frac) * smoothstep(0.95, 0.50, depth_frac) * 0.22;
		pebble_col = mix(pebble_col, vec3(0.18, 0.21, 0.11), film_wisp);

		// Realistic dark charcoal-black iron-sulfide staining ONLY where simulated H2S builds up
		pebble_col = mix(pebble_col, vec3(0.022, 0.022, 0.028), h2s_stain);

		// Soft luminous interstitial shadow darkening between coarse coral chunks
		float inter_ao = mix(0.38, 1.05, pore_void * grain_dome) * mix(0.68, 1.0, micro_cav);
		pebble_col *= inter_ao;

		// Subtle screen-space pebble bump relief so each crushed coral chunk catches light
		float bh = pore_void * grain_dome * 0.7 + micro * 0.3;
		vec3 dpdx = dFdx(wp);
		vec3 dpdy = dFdy(wp);
		float dhdx = dFdx(bh);
		float dhdy = dFdy(bh);
		vec3 surf_grad = (cross(dpdy, wn) * dhdx + cross(wn, dpdx) * dhdy);
		float det = dot(dpdx, cross(dpdy, wn));
		if (abs(det) > 1e-8) {
			vec3 perturbed_world = normalize(wn - (surf_grad / det) * 0.0042);
			NORMAL = normalize((VIEW_MATRIX * vec4(perturbed_world, 0.0)).xyz);
		}

		ALBEDO = pebble_col;
		EMISSION = pebble_col * 0.11;
		ROUGHNESS = mix(0.96, 0.66, pore_void);
		METALLIC = 0.0;
	} else if (tag < 0.75) {
		// 2 cm Jaubert plenum void beneath the fiberglass screen (dark deep-water cavity)
		float depth_grad = smoothstep(0.0, 0.02, v_world_pos.y);
		ALBEDO = v_color * mix(0.65, 1.15, depth_grad);
		EMISSION = v_color * 0.08;
		ROUGHNESS = 0.22;
		METALLIC = 0.0;
	} else {
		// Submersible pump, heater rod, and fiberglass mesh divider
		ALBEDO = v_color;
		ROUGHNESS = 0.36;
		METALLIC = 0.15;
	}
}
