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

// Densely packed sub-rounded/sub-angular 2-3.5 mm Jaubert crushed coral grains
vec4 coral_grain_voronoi(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	float id = 0.0;
	float dy_top = 0.0;
	for (int z = -1; z <= 1; z++) {
		for (int y = -1; y <= 1; y++) {
			for (int x = -1; x <= 1; x++) {
				vec3 g = vec3(float(x), float(y), float(z));
				vec3 h = hash33(i + g);
				vec3 o = h * 0.72 + 0.14;
				vec3 r = g + o - f;
				float d_euc = length(r);
				float d_l1 = (abs(r.x) + abs(r.y) + abs(r.z)) * 0.62;
				float d = mix(d_euc, d_l1, 0.22);
				if (d < d1) {
					d2 = d1;
					d1 = d;
					id = h.x;
					dy_top = -r.y;
				} else if (d < d2) {
					d2 = d;
				}
			}
		}
	}
	return vec4(d1, d2 - d1, id, dy_top);
}

// Cohesive warm ivory / pale oatmeal / bleached aragonite coral grain palette
vec3 jaubert_grain_color(float id, float micro) {
	if (id > 0.985) {
		// Rare subtle warm sand-tan/peach shell grain
		return mix(vec3(0.44, 0.34, 0.24), vec3(0.54, 0.43, 0.32), micro);
	} else if (id > 0.72) {
		// Warm oatmeal-beige aragonite grain
		return mix(vec3(0.42, 0.39, 0.31), vec3(0.52, 0.49, 0.40), micro);
	} else {
		// Clean warm creamy-white coral sand grain
		return mix(vec3(0.50, 0.48, 0.41), vec3(0.62, 0.60, 0.52), micro);
	}
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_uv = UV;
}

void fragment() {
	float tag = v_uv.x; // 0.0 = coarse aragonite sand, 0.5 = plenum plate/void, 1.0 = hardware/screen
	if (overlay_mode && tag < 0.75) {
		// Clean, unperturbed scientific Viridis cutaway (O2 / pH / NO3 / H2S)
		ALBEDO = v_color;
		EMISSION = v_color * 0.12;
		ROUGHNESS = 0.75;
		METALLIC = 0.0;
	} else if (tag < 0.25) {
		// Authentic nano-Jaubert coarse 2-3.5 mm crushed coral sand packed against front/side glass
		float ox_frac = clamp(v_color.r, 0.0, 1.0);
		float h2s_stain = clamp(v_color.g, 0.0, 0.92);
		float depth_frac = clamp(v_color.b, 0.0, 1.0);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);

		// Slightly horizontal-settling densely packed 2-3.5 mm coral grains
		vec3 gp = wp * vec3(0.92, 1.15, 0.92);
		vec3 swarp = vec3(
			fbm3(gp * 95.0),
			fbm3(gp * 95.0 + vec3(4.3, 8.1, 2.7)),
			fbm3(gp * 95.0 - vec3(6.2, 1.9, 5.4))
		) * 0.24;

		vec4 g_main = coral_grain_voronoi(gp * 295.0 + swarp);
		vec4 g_fine = coral_grain_voronoi(gp * 485.0 + swarp * 1.2 + vec3(5.1, 3.7, 9.2));
		float micro = noise3(wp * 860.0);

		float use_main = step(0.32, g_main.z);
		float id = mix(g_fine.z, g_main.z, use_main);
		float edge = mix(g_fine.y, g_main.y, use_main);
		float f1 = mix(g_fine.x, g_main.x, use_main);
		float dy_top = mix(g_fine.w, g_main.w, use_main);

		// Soft dense packing shadows (no harsh noisy black outlines!)
		float pore_gap = smoothstep(0.015, 0.14, edge);
		float grain_dome = clamp(1.0 - f1 * 0.62, 0.42, 1.0);
		float top_crown = mix(0.74, 1.15, smoothstep(-0.35, 0.35, dy_top));
		float flush_var = mix(0.76, 1.06, fract(id * 17.3));

		vec3 grain_col = jaubert_grain_color(id, micro);

		// --- REAL OVERHEAD-LED LIGHT PENETRATION THROUGH SAND AT FRONT GLASS ---
		// Top ~1.5 cm lip catches direct refracted overhead LED light (bright creamy white);
		// deeper sand falls smoothly into natural warm earthy olive-umber shadow!
		float lip_noise = (fbm3(vec3(wp.x * 28.0, wp.y * 28.0, wp.z * 28.0)) - 0.5) * 0.045;
		float d_eff = clamp(depth_frac + lip_noise, 0.0, 1.0);
		float top_lip_lit = smoothstep(0.22, 0.03, d_eff);
		float depth_atten = mix(0.11, 0.44, exp(-d_eff * 2.5));
		// Shift shaded deep sand gently toward warm earthy olive-umber (exactly like real glass cutaway!)
		vec3 shadow_hue = mix(vec3(0.56, 0.53, 0.38), vec3(1.02, 1.00, 0.96), top_lip_lit);
		float light_profile = mix(depth_atten, 1.12, top_lip_lit);

		// Subtle natural mid-bed suboxic biofilm mottling
		float mid_band = smoothstep(0.22, 0.48, depth_frac) * smoothstep(0.92, 0.58, depth_frac);
		float mottle = fbm3(vec3(wp.x * 16.0 + 3.2, wp.y * 34.0, wp.z * 16.0 - 1.7));
		float suboxic = mid_band * smoothstep(0.45, 0.78, mottle) * (1.0 - ox_frac * 0.65) * 0.32;
		grain_col = mix(grain_col, vec3(0.16, 0.17, 0.13), suboxic);

		// Toxic H2S charcoal-black sulfide staining ONLY when clogged/anoxic
		grain_col = mix(grain_col, vec3(0.015, 0.016, 0.018), h2s_stain);

		float inter_ao = mix(0.32, 1.04, pore_gap * grain_dome) * top_crown * flush_var;
		vec3 final_col = grain_col * shadow_hue * light_profile * inter_ao;

		// Screen-space micro-grain bump relief
		float bh = pore_gap * grain_dome * 0.7 + micro * 0.3;
		vec3 dpdx = dFdx(wp);
		vec3 dpdy = dFdy(wp);
		float dhdx = dFdx(bh);
		float dhdy = dFdy(bh);
		vec3 surf_grad = (cross(dpdy, wn) * dhdx + cross(wn, dpdx) * dhdy);
		float det = dot(dpdx, cross(dpdy, wn));
		if (abs(det) > 1e-8) {
			vec3 perturbed_world = normalize(wn - (surf_grad / det) * 0.0040);
			NORMAL = normalize((VIEW_MATRIX * vec4(perturbed_world, 0.0)).xyz);
		}

		ALBEDO = final_col;
		// Top lip glows softly from refracted overhead LED; deep sand stays genuinely dark & shadowed
		EMISSION = final_col * mix(0.05, 0.36, top_lip_lit);
		ROUGHNESS = mix(0.95, 0.72, pore_gap);
		METALLIC = 0.0;
	} else if (tag < 0.75) {
		// Deeply shadowed frosted slotted Jaubert plenum plate + mesh screen at tank base
		vec3 wp = v_world_pos;
		float u_horiz = abs(v_world_norm.z) > 0.5 ? wp.x : wp.z;
		float y_norm = clamp(wp.y / 0.020, 0.0, 1.0);

		float section = fract(u_horiz / 0.048);
		float in_slot_cluster = step(0.14, section) * step(section, 0.86);
		float slot_phase = fract(u_horiz / 0.0042);
		float is_slit = in_slot_cluster * step(0.32, slot_phase) * step(slot_phase, 0.68)
			* step(0.14, y_norm) * step(y_norm, 0.76);

		// Subdued dark-shadowed plenum support plate (realistically shaded beneath 9 cm of sand!)
		vec3 plate_col = mix(vec3(0.045, 0.050, 0.048), vec3(0.085, 0.092, 0.088), y_norm);
		vec3 cavity_col = vec3(0.008, 0.014, 0.018);
		vec3 col = mix(plate_col, cavity_col, is_slit * 0.88);

		float mesh_wave = 0.86 + 0.04 * sin(u_horiz * 42.0);
		float mesh_band = smoothstep(mesh_wave - 0.08, mesh_wave + 0.04, y_norm);
		float weave = 0.88 + 0.12 * sin(u_horiz * 620.0) * sin(wp.y * 620.0);
		col = mix(col, vec3(0.11, 0.115, 0.105) * weave, mesh_band * 0.80);

		ALBEDO = col;
		EMISSION = col * 0.04;
		ROUGHNESS = mix(0.45, 0.78, mesh_band);
		METALLIC = 0.0;
	} else {
		// Submersible pump, heater rod, and screen divider trim
		ALBEDO = v_color;
		ROUGHNESS = 0.36;
		METALLIC = 0.15;
	}
}
