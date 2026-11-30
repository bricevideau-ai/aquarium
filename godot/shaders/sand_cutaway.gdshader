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

// Sub-angular 3D Voronoi returning (F1, F2-F1 pore gap, grain_id, vertical_crown_offset)
vec4 coral_chip_voronoi(vec3 p) {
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
				vec3 o = h * 0.76 + 0.12;
				vec3 r = g + o - f;
				// Mix Euclidean + L1 slightly for sub-angular faceted crushed-coral chip silhouettes
				float d_euc = length(r);
				float d_l1 = (abs(r.x) + abs(r.y) + abs(r.z)) * 0.62;
				float d = mix(d_euc, d_l1, 0.28);
				if (d < d1) {
					d2 = d1;
					d1 = d;
					id = h.x;
					dy_top = -r.y; // >0 on upper crown of chip, <0 on underside
				} else if (d < d2) {
					d2 = d;
				}
			}
		}
	}
	return vec4(d1, d2 - d1, id, dy_top);
}

// Authentic cohesive Jaubert coarse crushed coral palette (methode-jaubert-plenum-sable.jpg):
// Warm ivory, cream-bone, pale oatmeal & soft buff coral skeleton chips — low hue contrast!
vec3 jaubert_coral_chip_color(float id, float micro) {
	if (id > 0.992) {
		// Rare (<1%) tiny warm amber-rust biogenic shell fleck
		return mix(vec3(0.32, 0.16, 0.09), vec3(0.42, 0.24, 0.14), micro);
	} else if (id > 0.78) {
		// Warm sand-buff / oatmeal coral skeleton fragments
		return mix(vec3(0.34, 0.31, 0.22), vec3(0.44, 0.40, 0.30), micro);
	} else if (id > 0.45) {
		// Pale cream-ivory bleached crushed coral chunks
		return mix(vec3(0.42, 0.40, 0.31), vec3(0.54, 0.52, 0.42), micro);
	} else {
		// Sunlit warm bone-white aragonite rubble
		return mix(vec3(0.47, 0.46, 0.37), vec3(0.58, 0.57, 0.47), micro);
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
		// Coarse 2-5 mm Jaubert crushed coral sand bed packed against front/side glass
		float ox_frac = clamp(v_color.r, 0.0, 1.0);
		float h2s_stain = clamp(v_color.g, 0.0, 0.92);
		float depth_frac = clamp(v_color.b, 0.0, 1.0);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);

		// Horizontal-settling anisotropy (chips lie slightly flatter) + subtle organic warp
		vec3 chip_p = wp * vec3(0.86, 1.18, 0.86);
		vec3 swarp = vec3(
			fbm3(chip_p * 78.0),
			fbm3(chip_p * 78.0 + vec3(4.3, 8.1, 2.7)),
			fbm3(chip_p * 78.0 - vec3(6.2, 1.9, 5.4))
		) * 0.30;

		// 3 polydisperse crushed-coral scales: 3.5-5 mm blocky chips + 2-3 mm fragments + 1 mm interstitial fines
		vec4 g_big = coral_chip_voronoi(chip_p * 225.0 + swarp);
		vec4 g_med = coral_chip_voronoi(chip_p * 375.0 + swarp * 1.25 + vec3(5.1, 3.7, 9.2));
		vec4 g_sml = coral_chip_voronoi(chip_p * 640.0 + vec3(2.4, 7.6, 1.8));
		float micro = noise3(wp * 820.0);

		// Coarser chunks naturally concentrate slightly more toward bottom/top, finer silty pockets mid-bed
		float mid_band = smoothstep(0.18, 0.45, depth_frac) * smoothstep(0.88, 0.55, depth_frac);
		float fine_pocket = smoothstep(0.46, 0.72, fbm3(vec3(wp.x * 24.0, wp.y * 52.0, wp.z * 24.0))) * mid_band;

		float is_big = step(0.48 + fine_pocket * 0.24, g_big.z);
		float is_med = step(0.28 + fine_pocket * 0.20, g_med.z);
		float id = mix(mix(g_sml.z, g_med.z, is_med), g_big.z, is_big);
		float edge = mix(mix(g_sml.y, g_med.y, is_med), g_big.y, is_big);
		float f1 = mix(mix(g_sml.x, g_med.x, is_med), g_big.x, is_big);
		float dy_top = mix(mix(g_sml.w, g_med.w, is_med), g_big.w, is_big);

		// Crisp dark interstitial pore crevices & 3D flush-vs-recessed chip depth against glass
		float pore_void = smoothstep(0.025, 0.16, edge);
		float flush_depth = mix(0.66, 1.08, fract(id * 17.3)); // flush chips brighter, recessed chips shadowed
		float top_crown = mix(0.76, 1.14, smoothstep(-0.35, 0.35, dy_top));
		float micro_cav = smoothstep(0.12, 0.30, fbm3(wp * 110.0 + vec3(1.5, 4.2, 8.9)));

		vec3 chip_col = jaubert_coral_chip_color(id, micro);

		// Authentic 3-zone Jaubert stratification (methode-jaubert-plenum-sable.jpg):
		// 1) Upper ~25% oxic sunlit zone: bright warm cream with faint pale sunlit olive-yellow cast
		float top_sun = smoothstep(0.32, 0.0, depth_frac);
		vec3 upper_tint = mix(vec3(1.0), vec3(1.06, 1.08, 0.94), top_sun * 0.72);
		chip_col *= upper_tint;

		// 2) Middle ~30-70% suboxic zone: organic patchy cool slate-grey / olive-taupe mottling
		float mottle_n = fbm3(vec3(wp.x * 16.0 + 3.2, wp.y * 38.0, wp.z * 16.0 - 1.7));
		float suboxic_zone = mid_band * smoothstep(0.40, 0.76, mottle_n) * mix(0.35, 0.78, 1.0 - ox_frac);
		vec3 slate_mottle = vec3(0.16, 0.18, 0.18);
		chip_col = mix(chip_col, slate_mottle, suboxic_zone * 0.65);

		// 3) Lower ~25% above mesh screen: clean distinct warm oatmeal-buff crushed coral chunks
		float lower_zone = smoothstep(0.68, 0.94, depth_frac);
		chip_col *= mix(vec3(1.0), vec3(0.96, 0.91, 0.80), lower_zone * 0.45);

		// 4) Fine silty mulm pockets partially filling mid-bed crevices
		chip_col = mix(chip_col, vec3(0.28, 0.27, 0.22), fine_pocket * 0.30 * (1.0 - pore_void));

		// 5) Realistic dark charcoal-black iron-sulfide staining ONLY where simulated H2S builds up
		chip_col = mix(chip_col, vec3(0.020, 0.022, 0.026), h2s_stain);

		// Deep dark interstitial pore AO + top-down chip crown shading
		float inter_ao = mix(0.18, 1.04, pore_void) * flush_depth * top_crown * mix(0.64, 1.0, micro_cav);
		chip_col *= inter_ao;

		// Screen-space faceted chip normal relief
		float bh = pore_void * clamp(1.0 - f1 * 0.75, 0.25, 1.0) * 0.72 + micro * 0.28;
		vec3 dpdx = dFdx(wp);
		vec3 dpdy = dFdy(wp);
		float dhdx = dFdx(bh);
		float dhdy = dFdy(bh);
		vec3 surf_grad = (cross(dpdy, wn) * dhdx + cross(wn, dpdx) * dhdy);
		float det = dot(dpdx, cross(dpdy, wn));
		if (abs(det) > 1e-8) {
			vec3 perturbed_world = normalize(wn - (surf_grad / det) * 0.0052);
			NORMAL = normalize((VIEW_MATRIX * vec4(perturbed_world, 0.0)).xyz);
		}

		ALBEDO = chip_col;
		EMISSION = chip_col * 0.12;
		ROUGHNESS = mix(0.96, 0.70, pore_void);
		METALLIC = 0.0;
	} else if (tag < 0.75) {
		// Authentic Jaubert plenum: frosted translucent slotted undergravel support plate + top mesh screen!
		vec3 wp = v_world_pos;
		float u_horiz = abs(v_world_norm.z) > 0.5 ? wp.x : wp.z;
		float y_norm = clamp(wp.y / 0.020, 0.0, 1.0);

		// Repeating clusters of ~8 narrow vertical slots separated by solid vertical ribs
		float section = fract(u_horiz / 0.048); // 4.8 cm plate module width
		float in_slot_cluster = step(0.14, section) * step(section, 0.86);
		float slot_phase = fract(u_horiz / 0.0042); // 4.2 mm slot pitch
		float is_slit = in_slot_cluster * step(0.32, slot_phase) * step(slot_phase, 0.68)
			* step(0.14, y_norm) * step(y_norm, 0.76);

		// Translucent frosted white-grey plastic plate vs dark shadowed plenum water cavity behind slits
		vec3 plate_col = mix(vec3(0.22, 0.24, 0.24), vec3(0.36, 0.38, 0.37), y_norm * 0.7 + 0.3);
		vec3 cavity_col = v_color * 0.55 + vec3(0.015, 0.025, 0.032);
		vec3 col = mix(plate_col, cavity_col, is_slit * 0.88);

		// Pale translucent woven fiberglass mesh screen ('moustiquaire') draped over top of plenum plate
		float mesh_wave = 0.86 + 0.04 * sin(u_horiz * 42.0);
		float mesh_band = smoothstep(mesh_wave - 0.08, mesh_wave + 0.04, y_norm);
		float weave = 0.88 + 0.12 * sin(u_horiz * 620.0) * sin(wp.y * 620.0);
		col = mix(col, vec3(0.46, 0.47, 0.45) * weave, mesh_band * 0.85);

		ALBEDO = col;
		EMISSION = col * 0.10;
		ROUGHNESS = mix(0.42, 0.75, mesh_band);
		METALLIC = 0.0;
	} else {
		// Submersible pump, heater rod, and screen divider trim
		ALBEDO = v_color;
		ROUGHNESS = 0.36;
		METALLIC = 0.15;
	}
}
