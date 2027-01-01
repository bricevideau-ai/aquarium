shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

uniform bool overlay_mode = false;
// Sand too fine to see its grains from in front of the tank
uniform bool fine_sand = false;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
uniform float caustic_strength : hint_range(0.0, 2.0) = 0.95;
// Bare trails scraped into the growth on the back glass (urchinvis.rs), 1 = bare
uniform sampler2D grazed_glass : hint_default_black, filter_linear, repeat_disable;
global uniform vec3 lamp_light;
// A light sheet hangs behind the back glass and glows under the lamps (0 or 1)
uniform float bright_back = 0.0;
uniform float caustic_speed : hint_range(0.1, 3.0) = 0.85;

#define FLUORESCENT
#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#include "res://shaders/liquid_caustic.gdshaderinc"
#include "res://shaders/mesh_channels.gdshaderinc"
#include "res://shaders/loose_sand.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec2 v_uv;
varying vec2 v_uv2;
varying vec4 v_eco;
varying float v_cavity;
// How much of the lamp it sees past the corals
varying float v_open;
// Live sand surface: fines fraction of the top layer (x4, saturating) and how freshly the
// grains were turned over (snail furrows, slumps, scour), from CUSTOM1.gb
varying float v_fines;
varying float v_fresh;

vec3 hash33(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yxz + 33.33);
	return fract((p.xxy + p.yxx) * p.zyx);
}

float fbm3(vec3 p) {
	float s = 0.0;
	float a = 0.5;
	for (int i = 0; i < 4; i++) {
		s += a * noise3(p);
		p = p * 2.03 + vec3(13.1, 7.7, 5.3);
		a *= 0.5;
	}
	return s;
}

// Ridged multi-fractal noise for sharp craggy Fiji/Pukani fossil-coral limestone ledges
float ridged_fbm3(vec3 p) {
	float s = 0.0;
	float a = 0.52;
	float w = 1.0;
	for (int i = 0; i < 4; i++) {
		float n = 1.0 - abs(noise3(p) * 2.0 - 1.0);
		n = n * n * w;
		w = clamp(n * 1.6, 0.15, 1.0);
		s += n * a;
		p = p * 2.12 + vec3(7.3, 15.9, 4.1);
		a *= 0.48;
	}
	return s;
}

// 3D Worley returning (F1 distance, F2-F1 edge, cell_id) for organic coral pores & pebbles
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

// The nearest point as voronoi3 has it (distance, cell_id), where it is nearer than 0.24: points keep 0.11 from the
// sides of their cells, so it can only be in the eight cells around the nearest corner. Further ones come out as 8.
vec2 voronoi3_near(vec3 p) {
	vec3 f = fract(p);
	vec3 i = floor(p);
	vec3 side = sign(f - 0.5);
	vec2 best = vec2(8.0, 0.0);
	for (int k = 0; k < 8; k++) {
		vec3 g = side * vec3(float(k & 1), float((k >> 1) & 1), float(k >> 2));
		vec3 h = hash33(i + g);
		vec3 r = g + h * 0.78 + 0.11 - f;
		float d = dot(r, r);
		if (d < best.x) {
			best = vec2(d, h.x);
		}
	}
	return vec2(sqrt(best.x), best.y);
}

// 2D scalloped rosette Voronoi returning (F1, F2-F1 seam, cell_id) for back-glass CCA colonies
vec3 rosette_2d(vec2 p, float wobble) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	float d1 = 8.0;
	float d2 = 8.0;
	float id = 0.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			vec3 h = hash33(vec3(i + g, 4.7));
			vec2 o = h.xy * 0.74 + 0.13;
			vec2 r = g + o - f;
			// Too far whatever its edge is like: most are
			if (length(r) * (1.0 - wobble) >= d2) {
				continue;
			}
			float ang = atan(r.y, r.x);
			// Organic scalloped lobe edge modulation (like real Corallinales rosettes on glass)
			float scallop = 1.0 + wobble * (0.55 * sin(ang * 5.0 + h.z * 19.0) + 0.45 * sin(ang * 9.0 - h.x * 27.0));
			float d = length(r) * scallop;
			if (d < d1) {
				d2 = d1;
				d1 = d;
				id = h.z;
			} else if (d < d2) {
				d2 = d;
			}
		}
	}
	return vec3(d1, d2 - d1, id);
}

// Overlapping 3D water-worn oblong coral pebble layer for true POM relief on the sand bed top!
// Only what stands higher than `floor_h` counts. With `any`, the first pebble found will do.
vec4 top_pebble_layer(vec2 uv, float seed_off, float base_z, float z_scale, float floor_h, bool any) {
	vec2 i = floor(uv);
	vec2 f = fract(uv);
	float best_h = floor_h;
	vec2 best_grad = vec2(0.0);
	float best_id = 0.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			vec3 h3 = hash33(vec3(i + g, seed_off));
			float h4 = hash31(vec3(i + g, seed_off + 7.3));
			vec2 center = g + 0.18 + h3.xy * 0.64;
			vec2 d = f - center;
			float ang = h3.z * 6.2831;
			float ca = cos(ang);
			float sa = sin(ang);
			vec2 q = vec2(ca * d.x + sa * d.y, -sa * d.x + ca * d.y);
			float rx = mix(0.45, 0.72, h4);
			float ry = mix(0.28, 0.46, fract(h3.z * 7.3));
			vec2 s = q / vec2(rx, ry);
			// The uneven outline takes off 9 % at most
			float least_r2 = dot(s, s) * 0.91;
			float z_off = base_z + fract(h3.x * 13.7) * 0.16;
			if (least_r2 >= 1.0 || z_off + sqrt(1.0 - least_r2) * 0.86 * z_scale <= best_h) {
				continue;
			}
			float asym = 0.09 * sin(atan(s.y, s.x) * 3.0 + h3.x * 19.0);
			float r2 = dot(s, s) * (1.0 + asym);
			if (r2 < 1.0) {
				float dome = sqrt(max(1.0 - r2, 0.0));
				float h_val = clamp(z_off + dome * 0.86 * z_scale, 0.0, 1.0);
				if (h_val > best_h) {
					best_h = h_val;
					if (any) {
						return vec4(best_h, 0.0, 0.0, 0.0);
					}
					vec2 g_loc = -s / (vec2(rx, ry) * max(dome, 0.18));
					best_grad = vec2(ca * g_loc.x - sa * g_loc.y, sa * g_loc.x + ca * g_loc.y) * z_scale * 0.45;
					best_id = h3.z;
				}
			}
		}
	}
	return vec4(best_h, best_grad.x, best_grad.y, best_id);
}

vec4 sample_top_pebbles(vec2 uv) {
	// From the front to the back, each only where it stands out over those before
	vec4 res = top_pebble_layer(uv * 0.80, 11.0, 0.25, 0.74, 0.0, false);
	vec4 mid = top_pebble_layer(uv * 1.00 + vec2(17.3, 4.9), 5.0, 0.18, 0.64, res.x, false);
	if (mid.x > res.x) res = mid;
	vec4 deep = top_pebble_layer(uv * 1.40 + vec2(3.1, 7.4), 1.0, 0.05, 0.48, res.x, false);
	if (deep.x > res.x) res = deep;
	return res;
}

// Whether the pebbles stand higher than `level` here: far less to work out than how high they are.
// A layer reaches base_z + 0.16 + 0.86 z_scale at most, so the high levels skip the back ones.
bool top_reaches(vec2 uv, float level) {
	if (level < 0.001) {
		return true;
	}
	return top_pebble_layer(uv * 0.80, 11.0, 0.25, 0.74, level, true).x > level
		|| (level < 0.891 && top_pebble_layer(uv * 1.00 + vec2(17.3, 4.9), 5.0, 0.18, 0.64, level, true).x > level)
		|| (level < 0.623 && top_pebble_layer(uv * 1.40 + vec2(3.1, 7.4), 1.0, 0.05, 0.48, level, true).x > level);
}

// Cohesive warm creamy-white 3-6 mm water-worn Jaubert coral pebble palette
vec3 biogenic_grain_color(float id, float micro) {
	if (id > 0.965) {
		// Rare (~3.5%) warm ochre-tan / shell-striped fossil coral fragment
		return mix(vec3(0.46, 0.34, 0.22), vec3(0.58, 0.46, 0.34), micro);
	} else if (id > 0.72) {
		// Soft pale oatmeal-ivory tumbled coral pebble
		return mix(vec3(0.48, 0.46, 0.38), vec3(0.60, 0.58, 0.49), micro);
	} else {
		// Luminous water-worn creamy-white coral pebble
		return mix(vec3(0.56, 0.55, 0.48), vec3(0.70, 0.69, 0.62), micro);
	}
}

// True smooth rounded bulbous coral-fossil domes (1 - r^2)^2 — zero pointy cone artifacts!
float coral_bulb_macro(vec3 wp) {
	vec3 w = vec3(noise3(wp * 22.0), noise3(wp * 22.0 + 5.3), noise3(wp * 22.0 - 3.7)) * 0.48;
	vec3 b1 = voronoi3(wp * 38.0 + w);
	vec3 b2 = voronoi3(wp * 84.0 + w * 1.2 + vec3(4.1, 2.7, 7.3));
	float r1 = clamp(b1.x * 1.18, 0.0, 1.0);
	float r2 = clamp(b2.x * 1.18, 0.0, 1.0);
	float dome1 = (1.0 - r1 * r1);
	dome1 *= dome1;
	float dome2 = (1.0 - r2 * r2);
	dome2 *= dome2;
	return dome1 * 0.62 + dome2 * 0.38;
}

// How much of a slope is left when it is taken over GRIT_STEP metres, for noise of `per_m` cells a metre: the
// finest grit would glitter otherwise
const float GRIT_STEP = 0.00032;
float slope_kept(float per_m) {
	float x = GRIT_STEP * per_m;
	return 1.0 / (1.0 + 1.2 * x * x);
}

// Crisp sub-millimeter crumbly porous fossil-coral aragonite micro-crunch: how high (w), and its slope per metre
// (xyz). Four octaves of ridges as in ridged_fbm3, and two of plain noise.
vec4 coral_micro_grit(vec3 wp) {
	vec4 sum = vec4(0.0);
	float a = 0.52;
	float per_m = 165.0;
	vec3 p = wp * per_m;
	float w = 1.0;
	vec3 dw = vec3(0.0);
	for (int i = 0; i < 4; i++) {
		vec4 x = noise3_slope(p);
		float ridge = 1.0 - abs(x.w * 2.0 - 1.0);
		vec3 dridge = -2.0 * sign(x.w - 0.5) * x.xyz * per_m * slope_kept(per_m);
		float n = ridge * ridge * w;
		vec3 dn = 2.0 * ridge * dridge * w + ridge * ridge * dw;
		w = clamp(n * 1.6, 0.15, 1.0);
		dw = w > 0.15 && w < 1.0 ? 1.6 * dn : vec3(0.0);
		sum += a * vec4(dn, n);
		p = p * 2.12 + vec3(7.3, 15.9, 4.1);
		per_m *= 2.12;
		a *= 0.48;
	}
	vec4 mid = noise3_slope(wp * 420.0) * vec4(vec3(420.0 * slope_kept(420.0)), 1.0);
	vec4 fine = noise3_slope(wp * 820.0) * vec4(vec3(820.0 * slope_kept(820.0)), 1.0);
	return sum * 0.50 + mid * 0.32 + fine * 0.18;
}

void vertex() {
	vec3 wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);

	// Smooth rounded botryoidal bulbous fossil-coral displacement on LiveRock (watertight near sand)
	if (!overlay_mode && UV.x * MATERIALS < 0.5) {
		float sand_fade = smoothstep(0.095, 0.128, wp.y);
		float b = coral_bulb_macro(wp);
		float disp = (b * 0.0085 - 0.0024) * sand_fade;
		VERTEX += NORMAL * disp;
		wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	}

	// The surface of the sand
	if (!overlay_mode && !fine_sand && abs(UV.x * MATERIALS - 1.0) < 0.5) {
		VERTEX.y -= sand_gives_way(wp);
		wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	}

	// The rock bulges no further than the glass
	if (!overlay_mode) {
		wp = inside_glass(wp);
		VERTEX = (inverse(MODEL_MATRIX) * vec4(wp, 1.0)).xyz;
	}

	v_world_pos = wp;
	v_world_norm = wn;
	v_color = COLOR.rgb;
	v_uv = UV;
	v_uv2 = UV2;
	v_eco = CUSTOM0;
	v_cavity = CUSTOM1.r;
	v_open = CUSTOM1.a;
	v_fines = CUSTOM1.g / FINES_X;
	v_fresh = CUSTOM1.b;
}

void fragment() {
#ifdef SECTION_CUT
	// Only in the variant used while the reef is cut (section_cut.gd): a discard costs the
	// early depth test
	if (section_removed(v_world_pos)) {
		discard;
	}
#endif
	v_caustic = 1.0;
	v_fluor = vec3(0.0);
	vec3 sheet = vec3(0.0);
	if (overlay_mode) {
		ALBEDO = v_color;
		EMISSION = v_color * 0.16;
		ROUGHNESS = 0.85;
		METALLIC = 0.0;
	} else {
		float mat_id = v_uv.x * MATERIALS;
		float cca_tot = clamp(v_uv.y, 0.0, 1.0);
		float par_norm = clamp(v_uv2.x, 0.0, 1.5);
		float cca_health = clamp(v_uv2.y, 0.0, 1.0);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);

		vec3 base_albedo = vec3(0.25);
		float rough = 0.86;
		float bump_h = 0.0;
		float bump_scale = 0.0055;

		if (mat_id < 0.8) {
			// --- 1. BOTRYOIDAL FOSSILIZED CORAL LIVE ROCK (dual-scale 3D gradient: rounded bulbs + 0.3mm grit!) ---
			// The fine visual rock (mat 0.6) carries knobs and bore holes in its geometry: it has no
			// shader-only coral lobes, which are slow to compute, but sub-millimetre pores instead.
			float vis = step(0.5, mat_id);
			float h_bulb = 0.55;
			vec3 grad_b = vec3(0.0);
			if (vis < 0.5) {
				h_bulb = coral_bulb_macro(wp);
				float eps_b = 0.0018;
				grad_b = vec3(
					coral_bulb_macro(wp + vec3(eps_b, 0.0, 0.0)) - h_bulb,
					coral_bulb_macro(wp + vec3(0.0, eps_b, 0.0)) - h_bulb,
					coral_bulb_macro(wp + vec3(0.0, 0.0, eps_b)) - h_bulb
				) / eps_b;
			}

			vec4 grit = coral_micro_grit(wp);
			float h_grit = grit.w;
			vec3 grad_g = grit.xyz;

			// Sub-millimetre pits too small for the mesh: soft, irregular, in clusters
			float pore_pit = vis * smoothstep(0.45, 0.75, noise3(wp * 140.0)) * 0.6;
			if (pore_pit > 0.0) {
				vec2 pore = voronoi3_near(wp * 700.0);
				pore_pit *= (1.0 - smoothstep(0.04, 0.24, pore.x)) * step(0.55, pore.y);
			}
			h_grit = h_grit - pore_pit * 0.8;
			// Combine bold rounded coral-lobe normals + razor-sharp porous aragonite micro-crunch
			vec3 grad_comb = grad_b * 0.011 + grad_g * 0.0016;
			vec3 grad_t = grad_comb - wn * dot(grad_comb, wn);
			vec3 rock_norm_w = normalize(wn - clamp(grad_t, vec3(-0.75), vec3(0.75)));
			NORMAL = normalize((VIEW_MATRIX * vec4(rock_norm_w, 0.0)).xyz);
			bump_scale = 0.0; // exact dual-scale 3D analytical normal already set!

			float h0 = h_bulb * 0.72 + h_grit * 0.28;
			float n_macro = fbm3(wp * 32.0);
			float n_micro = h_grit;
			float n_grit = noise3(wp * 540.0);

			// Real crevice AO directly from recessed valleys between protruding bulbous coral heads
			float crevice_ao = smoothstep(0.05, 0.58, h_bulb) * mix(0.65, 1.08, h_grit);
			float overhang_ao = mix(0.45, 1.05, smoothstep(-0.65, 0.55, wn.y));

			// Warm golden-ochre / weathered bone-ivory / deep chocolate-umber fossil coral palette
			vec3 ridge_cream = mix(vec3(0.42, 0.35, 0.23), vec3(0.56, 0.45, 0.30), vis);
			vec3 ochre_mid = mix(vec3(0.22, 0.16, 0.095), vec3(0.36, 0.27, 0.16), vis);
			vec3 umber_deep = mix(vec3(0.036, 0.024, 0.014), vec3(0.12, 0.10, 0.075), vis);
			vec3 rock_col = mix(ochre_mid, ridge_cream, smoothstep(0.20, 0.78, h0 * 0.65 + n_macro * 0.35));

			// Subtle sunlit golden-olive / moss biofilm patina nestled in porous hollows
			float sunlit = smoothstep(0.10, 0.60, par_norm) * smoothstep(-0.08, 0.65, wn.y);
			float biofilm_noise = sunlit > 0.0 ? fbm3(wp * 38.0 + vec3(5.2, -3.1, 8.7)) : 0.0;
			float olive_mask = smoothstep(0.42, 0.74, biofilm_noise) * sunlit * 0.50;
			vec3 olive_patina = mix(vec3(0.12, 0.14, 0.042), vec3(0.26, 0.27, 0.088), n_micro);
			rock_col = mix(rock_col, olive_patina, olive_mask);
			rock_col = mix(umber_deep, rock_col, mix(0.25, 1.0, crevice_ao));

			// --- 2. SPECKLED, CREVICE-RESPECTING ENCRUSTING CCA ON KNOBBY CORAL FOSSILS ---
			float c_pink = clamp(v_color.r, 0.0, 1.0);
			float c_purple = clamp(v_color.g, 0.0, 1.0);
			float c_burg = clamp(v_color.b, 0.0, 1.0);

			float crown_bias = h0 * 0.36 + n_micro * 0.20;
			// Noise for a growth is only computed where there is enough of it to show
			float f_burg = c_burg < 0.01 ? 0.0 : fbm3(wp * 32.0 + vec3(2.3, 9.1, -5.4)) * 0.62 + (1.0 - h0) * 0.20 + n_micro * 0.18;
			float f_purp = c_purple < 0.01 ? 0.0 : fbm3(wp * 26.0 + vec3(-8.7, 3.4, 6.2)) * 0.56 + crown_bias;
			float f_pink = c_pink < 0.01 ? 0.0 : fbm3(wp * 30.0 + vec3(11.4, -6.2, 2.8)) * 0.56 + crown_bias;

			float m_burg = c_burg * 1.24 - (1.0 - f_burg) * 0.84;
			float m_purp = c_purple * 1.18 - (1.0 - f_purp) * 0.86;
			float m_pink = c_pink * 1.18 - (1.0 - f_pink) * 0.86;

			// Organic gritty porous breakup (NO smooth latex paint!)
			float pore_break = smoothstep(0.14, 0.54, n_micro * 0.60 + n_grit * 0.40);
			float crease_keep = smoothstep(0.16, 0.58, crevice_ao);
			float cov_burg = smoothstep(-0.04, 0.05, m_burg) * step(0.01, c_burg) * (0.50 + 0.50 * pore_break);
			float cov_purp = smoothstep(-0.04, 0.05, m_purp) * step(0.01, c_purple) * pore_break * crease_keep;
			float cov_pink = smoothstep(-0.04, 0.05, m_pink) * step(0.01, c_pink) * pore_break * crease_keep;

			// Thin chalky pale-lilac growing margin on active advancing edges
			float rim_burg = exp(-abs(m_burg) * 32.0) * smoothstep(0.02, 0.18, c_burg);
			float rim_purp = exp(-abs(m_purp) * 30.0) * smoothstep(0.02, 0.18, c_purple);
			float rim_pink = exp(-abs(m_pink) * 30.0) * smoothstep(0.02, 0.18, c_pink);
			float calc_rim = clamp(max(rim_pink, max(rim_purp, rim_burg)), 0.0, 1.0) * crease_keep;

			// Mottled natural coralline pigments (dusty rose-magenta, mauve-purple, wine-burgundy)
			float cca_mottle = max(c_pink, max(c_purple, c_burg)) < 0.01 ? 0.0 : fbm3(wp * 95.0 + vec3(1.9, -4.4, 6.2)) * 0.55 + n_grit * 0.45;
			vec3 col_burg = mix(vec3(0.08, 0.006, 0.016), vec3(0.20, 0.018, 0.040), cca_mottle);
			vec3 col_purp = mix(vec3(0.16, 0.062, 0.20), vec3(0.34, 0.17, 0.34), cca_mottle * 0.60 + h0 * 0.40);
			vec3 col_pink = mix(vec3(0.26, 0.065, 0.125), vec3(0.43, 0.155, 0.225), cca_mottle * 0.60 + h0 * 0.40);

			// Chalky pale calcareous speckles on raised bulbous coral-nodule tips
			float chalk_tip = smoothstep(0.56, 0.86, h0 * 0.55 + n_grit * 0.45);
			col_pink = mix(col_pink, vec3(0.46, 0.38, 0.40), chalk_tip * 0.36);
			col_purp = mix(col_purp, vec3(0.42, 0.37, 0.46), chalk_tip * 0.32);

			vec3 col_rim = vec3(0.50, 0.45, 0.48);
			vec3 col_bleach = vec3(0.56, 0.53, 0.47);

			vec3 col = rock_col;
			col = mix(col, mix(col_bleach, col_burg, cca_health), cov_burg * 0.88);
			col = mix(col, mix(col_bleach, col_purp, cca_health), cov_purp * 0.88);
			col = mix(col, mix(col_bleach, col_pink, cca_health), cov_pink * 0.88);
			col = mix(col, col_rim, calc_rim * 0.32);

			// Gritty micro-texture + smooth bulbous valley AO + overhang depth
			float micro_ao = mix(0.68, 1.12, n_micro * 0.55 + n_grit * 0.45) * mix(0.35, 1.06, crevice_ao) * overhang_ao;
			// Cavity occlusion baked from the fine distance field (bore holes, knob gaps)
			float cav = mix(1.0, smoothstep(0.05, 0.95, v_cavity), vis);
			base_albedo = col * micro_ao * (1.0 - pore_pit * 0.6) * mix(0.25, 1.0, cav);
			rough = clamp(0.95 + (n_grit - 0.5) * 0.06, 0.88, 0.99);

			// --- 2b. PHASE 3 LIVING BENTHIC ECOLOGY ON LIVE ROCK (Diatoms, Green Turf, Red Cyano, Detritus) ---
			float eco_diat = clamp(v_eco.r, 0.0, 1.0);
			float eco_turf = clamp(v_eco.g, 0.0, 1.0);
			float eco_cyano = clamp(v_eco.b, 0.0, 1.0);
			float eco_det = clamp(v_eco.a, 0.0, 1.0);

			// Dusty grey-tan organic detritus floc settling in concave rock crevices
			float det_pocket = smoothstep(0.16, 0.85, eco_det * (0.55 + 0.65 * (1.0 - crevice_ao))) * smoothstep(-0.15, 0.45, wn.y);
			base_albedo = mix(base_albedo, vec3(0.11, 0.095, 0.065) * mix(0.65, 1.05, n_grit), det_pocket * 0.62);

			// Golden-brown diatom film dusting sunlit rock shoulders
			float diat_pat = eco_diat < 0.05 || wn.y < -0.20 ? 0.0 : fbm3(wp * 62.0 + vec3(3.2, -1.7, 4.9));
			float diat_m = smoothstep(0.08, 0.55, eco_diat * (0.65 + 0.70 * diat_pat)) * smoothstep(-0.20, 0.45, wn.y);
			vec3 diat_c = mix(vec3(0.20, 0.125, 0.032), vec3(0.35, 0.22, 0.065), n_micro) * micro_ao;
			base_albedo = mix(base_albedo, diat_c, diat_m * 0.78);

			// Velvety olive-moss filamentous green turf / hair algae on high-PAR nutrient-rich rock
			float turf_clump = eco_turf < 0.04 ? 0.0 : fbm3(wp * 42.0 + vec3(-4.1, 6.2, 2.5));
			float turf_m = smoothstep(0.06, 0.42, eco_turf * (0.58 + 0.78 * turf_clump));
			float turf_strand = turf_m < 0.001 ? 0.0 : ridged_fbm3(wp * vec3(190.0, 95.0, 190.0) + vec3(0.0, n_macro * 3.0, 0.0));
			// Under UV: phycoerythrin of the coralline algae glows orange-red (~578 nm), chlorophyll
			// of films and turf deep red (~680 nm)
			float coralline = clamp(cov_burg * 0.6 + cov_purp + cov_pink, 0.0, 1.0) * cca_health;
			v_fluor = coralline * vec3(0.040, 0.0055, 0.0002)
				* (0.5 + 0.8 * cca_mottle) + clamp(turf_m + 0.6 * diat_m, 0.0, 1.0) * vec3(0.025, 0.0, 0.0005);
			v_fluor *= micro_ao * mix(0.25, 1.0, cav);
			vec3 turf_c = mix(vec3(0.014, 0.046, 0.007), vec3(0.058, 0.132, 0.018), turf_strand * 0.65 + h_bulb * 0.35);
			base_albedo = mix(base_albedo, turf_c * mix(0.65, 1.15, overhang_ao), turf_m * 0.90);
			rough = mix(rough, 0.94, turf_m);

			// Deep oxblood-maroon velvety cyanobacteria mat in stagnant detrital pockets (with glossy slime sheen)
			float cy_sheet = eco_cyano < 0.05 ? 0.0 : fbm3(wp * 34.0 + vec3(7.4, -2.9, -5.1));
			float cy_m = smoothstep(0.08, 0.38, eco_cyano * (0.62 + 0.75 * cy_sheet));
			vec3 cy_c = mix(vec3(0.048, 0.003, 0.006), vec3(0.125, 0.010, 0.016), cy_sheet * 0.6 + n_grit * 0.4);
			base_albedo = mix(base_albedo, cy_c, cy_m * 0.92);
			rough = mix(rough, 0.42, cy_m);
		} else if (mat_id < 1.5) {
			// --- 3. 3D PARALLAX OCCLUSION MAPPED OVERLAPPING TUMBLED CORAL PEBBLES ---
			// Taper POM depth smoothly near the 4 glass walls and at shallow angles to prevent edge swimming
			float p_scale = 155.0;
			vec2 base_uv = wp.xz * p_scale;
			vec3 view_w = normalize(CAMERA_POSITION_WORLD - wp);
			float wall_dist = min(min(wp.x, water_tank_xz.x - wp.x), min(wp.z, water_tank_xz.y - wp.z));
			float border_fade = smoothstep(0.0, 0.014, wall_dist) * smoothstep(0.12, 0.48, view_w.y);
			// Fines filling the pores between coarse grains flatten the pebble relief
			float fines_cov = smoothstep(0.06, 0.32, v_fines);
			float top_pom = mix(0.08, 0.60, border_fade) * (1.0 - 0.6 * fines_cov);
			vec2 delta_uv = -(view_w.xz / max(view_w.y, 0.36)) * top_pom / 10.0;

			vec2 cur_uv = base_uv;
			float cur_layer = 1.0;
			bool inside = fine_sand || top_reaches(cur_uv, cur_layer);
			for (int s = 0; s < 10 && !inside; s++) {
				cur_uv += delta_uv;
				cur_layer -= 0.10;
				inside = top_reaches(cur_uv, cur_layer);
			}
			// 2-step binary refinement
			vec2 hs = delta_uv * 0.5;
			float hl = 0.05;
			for (int r = 0; r < 2; r++) {
				if (!inside) {
					cur_uv += hs;
					cur_layer -= hl;
				} else {
					cur_uv -= hs;
					cur_layer += hl;
				}
				if (r == 0) {
					inside = top_reaches(cur_uv, cur_layer);
				}
				hs *= 0.5;
				hl *= 0.5;
			}
			vec4 hit = sample_top_pebbles(cur_uv);

			// Directional self-shadowing between overlapping 3D coral pebbles!
			vec4 sun_hit = sample_top_pebbles(cur_uv + vec2(0.18, -0.14));
			float fine_n = noise3(wp * 900.0) * 0.6 + noise3(wp * 2300.0) * 0.4;
			vec3 fine_col = mix(vec3(0.50, 0.48, 0.41), vec3(0.64, 0.62, 0.54), fine_n);
			if (fine_sand) {
				// An even carpet, with only shallow dimples in it
				hit = vec4(0.55 + 0.15 * noise3(wp * 60.0), vec2(noise3(wp * 1100.0), noise3(wp * 1100.0 + 7.7)) * 0.24 - 0.12, hit.w);
				sun_hit = hit;
			}
			float p_shadow = 1.0 - smoothstep(0.04, 0.26, sun_hit.x - hit.x) * 0.68;
			float crevice_ao = smoothstep(0.02, 0.68, hit.x) * p_shadow;
			float micro = noise3(vec3(cur_uv * 3.5, hit.w * 11.0));
			float pits = smoothstep(0.22, 0.45, noise3(vec3(cur_uv * 6.5, 2.3)));

			vec3 g_col = biogenic_grain_color(hit.w, micro) * mix(0.84, 1.04, pits);
			if (fine_sand) {
				g_col = fine_col;
			}
			// Phase 3 benthic films on POM sand bed underlayer (matching the 3D instanced pebbles!)
			float sand_eco_n = noise3(wp * 65.0);
			// Freshly turned grains (furrows, slumps) have not been recolonised by films yet
			float film_keep = 1.0 - clamp(v_fresh, 0.0, 1.0);
			float s_diat = smoothstep(0.06, 0.55, clamp(v_eco.r, 0.0, 1.0) * (0.70 + 0.60 * sand_eco_n)) * film_keep;
			float s_cy = smoothstep(0.08, 0.42, clamp(v_eco.b, 0.0, 1.0) * (0.72 + 0.55 * sand_eco_n)) * mix(1.0, film_keep, 0.7);
			float s_det = smoothstep(0.16, 0.85, clamp(v_eco.a, 0.0, 1.0)) * film_keep;
			g_col = mix(g_col, mix(vec3(0.24, 0.15, 0.042), vec3(0.38, 0.25, 0.08), micro), s_diat * 0.78);
			g_col = mix(g_col, vec3(0.13, 0.11, 0.08), s_det * (1.0 - smoothstep(0.2, 0.8, hit.x)) * 0.65);
			g_col = mix(g_col, mix(vec3(0.052, 0.003, 0.006), vec3(0.125, 0.010, 0.016), micro), s_cy * 0.92);

			// 0.4 mm fines fill the crevices between the coarse grains
			float fill = fines_cov * (1.0 - smoothstep(0.30, 0.72, hit.x));
			g_col = mix(g_col, fine_col, fill);
			crevice_ao = mix(crevice_ao, 0.80, fill);
			base_albedo = g_col * mix(0.10, 1.06, crevice_ao);
			rough = mix(0.92, 0.50, smoothstep(0.25, 0.85, hit.x));
			if (fine_sand) {
				rough = 0.92;
			}
			rough = mix(rough, 0.44, s_cy);
			// Override normal directly with analytical 3D rounded coral-pebble dome normal!
			// Pebble dome normal around the live sand surface normal (slopes, furrows, mounds)
			vec3 s_t = normalize(vec3(1.0, 0.0, 0.0) - wn * wn.x);
			vec3 s_b = normalize(cross(s_t, wn));
			vec3 p_norm = normalize(wn + s_t * (-hit.y * 1.45) + s_b * (-hit.z * 1.45));
			NORMAL = normalize((VIEW_MATRIX * vec4(p_norm, 0.0)).xyz);
			bump_scale = 0.0; // analytical normal already set — skip screen-space dFdx bump!
		} else {
			// --- 4. BACK GLASS WITH SCALLOPED CORALLINE ROSETTES ---
			vec2 gp = wp.xy;
			// The edge of a scraped trail is ragged; what grows back starts from small spots
			vec2 rag = vec2(noise3(vec3(gp * 420.0, 9.1)), noise3(vec3(gp * 420.0, 3.3))) - 0.5;
			float bare = texture(grazed_glass, (gp + rag * 0.003) / vec2(water_tank_xz.x, water_surface_y)).r;
			float grown = 1.0 - smoothstep(BARE_EDGE.x, BARE_EDGE.y, bare);
			cca_tot *= grown;
			// Most of a clean glass has nothing to work out
			bool crusted = cca_tot > 0.005;
			vec3 r_big = vec3(1.0);
			vec3 r_med = vec3(1.0);
			vec3 r_sml = vec3(1.0);
			if (crusted) {
				vec2 gwarp = vec2(fbm3(vec3(gp * 24.0, 1.3)), fbm3(vec3(gp * 24.0, 5.7))) * 0.16;
				r_big = rosette_2d(gp * 24.0 + gwarp * 2.2, 0.13);
				r_med = rosette_2d(gp * 52.0 + gwarp * 3.0 + vec2(3.7, 1.9), 0.11);
				r_sml = rosette_2d(gp * 115.0 + vec2(8.1, 4.3), 0.08);
			}

			float rad_big = smoothstep(0.06, 0.68, cca_tot) * (0.36 + 0.24 * r_big.z);
			float rad_med = smoothstep(0.02, 0.52, cca_tot) * (0.30 + 0.24 * r_med.z);
			float rad_sml = smoothstep(0.01, 0.35, cca_tot) * (0.24 + 0.22 * r_sml.z);

			float m_big = rad_big - r_big.x;
			float m_med = rad_med - r_med.x;
			float m_sml = rad_sml - r_sml.x;

			float cov_big = smoothstep(-0.018, 0.022, m_big);
			float cov_med = smoothstep(-0.020, 0.022, m_med);
			float cov_sml = smoothstep(-0.024, 0.024, m_sml);
			float spot_mask = clamp(max(cov_big, max(cov_med, cov_sml * 0.92)), 0.0, 1.0);
			spot_mask *= smoothstep(0.02, 0.15, grown);

			float rim_outer = clamp(
				exp(-abs(m_big) * 34.0) * step(0.04, rad_big) +
				exp(-abs(m_med) * 30.0) * step(0.03, rad_med) * 0.85,
				0.0, 1.0
			);
			float collision_seam = (1.0 - smoothstep(0.0, 0.065, r_big.y)) * cov_big * 0.65;

			float beads = noise3(vec3(gp * 460.0, 2.1)) * 0.65 + noise3(vec3(gp * 210.0, 6.4)) * 0.35;
			float rings = 0.5 + 0.5 * sin(min(r_big.x, r_med.x) * 42.0);
			float olive_fleck = !crusted ? 0.0 : smoothstep(0.76, 0.92, fbm3(vec3(gp * 95.0, 3.2))) * 0.32;

			// Natural smoky charcoal-slate / deep marine grey-blue back glass (matches real nano tank!)
			float vert_grad = smoothstep(0.08, 0.37, wp.y);
			vec3 glass_bg = mix(vec3(0.008, 0.012, 0.018), vec3(0.022, 0.032, 0.046), vert_grad);

			// Rich dusty rose-pink & mauve-lilac coralline rosette pigment with crisp pale lilac growth rim
			vec3 disc_rose = mix(vec3(0.28, 0.08, 0.13), vec3(0.43, 0.16, 0.23), beads * 0.75 + rings * 0.25);
			vec3 disc_mauve = mix(vec3(0.20, 0.065, 0.20), vec3(0.34, 0.14, 0.31), beads);
			vec3 disc_col = mix(disc_rose, disc_mauve, smoothstep(0.35, 0.70, r_big.z));
			disc_col = mix(disc_col, vec3(0.18, 0.20, 0.05), olive_fleck);
			vec3 rim_col = vec3(0.55, 0.49, 0.60);

			disc_col = mix(disc_col, rim_col, clamp(rim_outer * 0.78 + collision_seam * 0.58, 0.0, 0.88));
			disc_col = mix(vec3(0.60, 0.57, 0.52), disc_col, cca_health);

			sheet = bright_back * (1.0 - 0.9 * spot_mask) * mix(vec3(0.002, 0.040, 0.12), vec3(0.006, 0.14, 0.33), vert_grad);
			base_albedo = mix(glass_bg, disc_col, spot_mask);
			// Phase 3 diatom & green film haze on natural uncleaned back glass (grazed clean where Trochus roam!)
			float bg_n = max(v_eco.r, v_eco.g) < 0.01 ? 0.0 : fbm3(vec3(gp * 38.0, 2.7));
			float bg_diat = smoothstep(0.08, 0.65, clamp(v_eco.r, 0.0, 1.0) * (0.65 + 0.70 * bg_n)) * grown;
			float bg_turf = smoothstep(0.06, 0.55, clamp(v_eco.g, 0.0, 1.0) * (0.65 + 0.70 * bg_n)) * grown;
			base_albedo = mix(base_albedo, vec3(0.18, 0.12, 0.035), bg_diat * 0.42 * (1.0 - spot_mask * 0.6));
			base_albedo = mix(base_albedo, vec3(0.05, 0.15, 0.025), bg_turf * 0.58 * (1.0 - spot_mask * 0.5));
			v_fluor = spot_mask * cca_health * vec3(0.032, 0.0045, 0.0002) * (0.5 + 0.6 * beads)
				+ max(bg_diat, bg_turf) * vec3(0.03, 0.0, 0.0006);
			rough = mix(0.10, 0.74, max(spot_mask, max(bg_diat * 0.5, bg_turf * 0.8)));
			bump_h = spot_mask * (0.45 + beads * 0.55 + rim_outer * 0.25);
			bump_scale = 0.0032;
		}

		// Clean subtle bump on back-glass coralline rosettes only (LiveRock & SandTop use exact analytical 3D normals!)
		if (bump_scale > 0.0001) {
			vec3 dpdx = dFdx(wp);
			vec3 dpdy = dFdy(wp);
			float dhdx = dFdx(bump_h);
			float dhdy = dFdy(bump_h);
			vec3 surf_grad = (cross(dpdy, wn) * dhdx + cross(wn, dpdx) * dhdy);
			float det = dot(dpdx, cross(dpdy, wn));
			if (abs(det) > 1e-10) {
				vec3 g_step = clamp((surf_grad / det) * bump_scale, vec3(-0.25), vec3(0.25));
				vec3 perturbed_world = normalize(wn - g_step);
				NORMAL = normalize((VIEW_MATRIX * vec4(perturbed_world, 0.0)).xyz);
			}
		}

		float depth = max(water_surface_y - wp.y, 0.0);
		float up_mask = smoothstep(-0.08, 0.52, wn.y);
		float par_gate = smoothstep(0.08, 0.64, par_norm);
		float non_glass = step(mat_id, 1.5);
		vec3 caustic_add = vec3(0.0);
		if (water_motion_on > 0.5) {
			// Physical caustics from the live water surface modulate the direct light
			v_caustic = mix(1.0, water_caustic_at(wp), non_glass);
		} else {
			// Drawn ones, where the light reaches, with a rim of colour
			const vec2 HUE_SHIFT = vec2(0.038, 0.016);
			float t = TIME * caustic_speed;
			vec2 uv = caustic_plane(wp, depth);
			float c1 = caustic_one(uv, t);
			float c2 = caustic_two(uv, t);
			float c_r = caustic_one(uv + HUE_SHIFT, t);
			float c_b = caustic_one(uv - HUE_SHIFT, t);
			vec3 caustic_rgb = vec3(c_r * 0.90, c1 * 0.62 + c2 * 0.52, c_b * 1.15) * 1.38;
			float depth_fade = exp(-depth * 1.40);
			caustic_add = caustic_rgb * up_mask * par_gate * depth_fade * non_glass * caustic_strength * light_intensity;
		}

		// Subtle Indo-Pacific underwater Beer-Lambert scattering in linear RGB
		float cam_dist = length(CAMERA_POSITION_WORLD - wp);
		float water_tint_amt = clamp((cam_dist - 0.40) * 0.13 + depth * 0.16, 0.0, 0.20);
		vec3 water_tint = vec3(0.010, 0.055, 0.12);
		vec3 final_albedo = mix(base_albedo, water_tint, water_tint_amt);
		float caustic_lum = (caustic_add.r + caustic_add.g + caustic_add.b) * 0.333;
		if (water_motion_on < 0.5) {
			final_albedo *= mix(1.0, 0.90 + 0.30 * clamp(caustic_lum, 0.0, 1.5), non_glass * up_mask * par_gate);
		}

		v_caustic *= under_corals(v_open);
		AO = v_open;
		ALBEDO = final_albedo;
		EMISSION = caustic_add * 0.46 * (final_albedo + vec3(0.06, 0.09, 0.12)) + sheet * lamp_light;
		ROUGHNESS = clamp(rough, 0.08, 0.98);
		METALLIC = 0.0;
		SPECULAR = mat_id < 0.8 ? 0.07 : 0.28;
	}
}
