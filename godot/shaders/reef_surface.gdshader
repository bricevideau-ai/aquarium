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

// Grain of reef rock (reef_procgen::rock_texture): slopes, how open it is, and the tone of each fragment
uniform sampler2D rock_grain : hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;
// How large one picture of it is (m), and the slope that its red and green reach
const float GRAIN_M = 0.080;
const float GRAIN_STEEPEST = 4.0;
// It is laid on twice, the second time this much larger and turned, so that one does not see it repeat
const float GRAIN_LARGER = 2.7;
const mat2 GRAIN_TURNED = mat2(vec2(0.80, 0.60), vec2(-0.60, 0.80));

// One layer of it from one side: slopes along the two axes of `uv` (m), how open, tone
vec4 grain_layer(vec2 uv, vec2 dx, vec2 dy) {
	vec4 t = textureGrad(rock_grain, uv, dx, dy);
	return vec4((t.xy * 2.0 - 1.0) * GRAIN_STEEPEST, t.zw);
}

// Both layers from one side
vec4 grain_side(vec2 at, vec2 dx, vec2 dy) {
	vec4 fine = grain_layer(at / GRAIN_M, dx / GRAIN_M, dy / GRAIN_M);
	mat2 turn = GRAIN_TURNED / (GRAIN_M * GRAIN_LARGER);
	vec4 broad = grain_layer(turn * at + 0.37, turn * dx, turn * dy);
	broad.xy = broad.xy * GRAIN_TURNED;
	return vec4(fine.xy + broad.xy * 0.6, fine.z * mix(0.45, 1.0, broad.z), mix(fine.w, broad.w, 0.4));
}

// The grain at a place from the sides it faces: slope in the world (xyz), how open it is, and the tone
vec3 rock_grain_at(vec3 p, vec3 n, out float open, out float tone) {
	vec3 w = abs(n);
	w *= w;
	w = max(w * w * w - 0.01, 0.0);
	w /= w.x + w.y + w.z;
	vec3 dx = dFdx(p);
	vec3 dy = dFdy(p);
	vec3 slope = vec3(0.0);
	open = 0.0;
	tone = 0.0;
	if (w.x > 0.0) {
		vec4 g = grain_side(p.zy, dx.zy, dy.zy);
		slope += w.x * vec3(0.0, g.y, g.x);
		open += w.x * g.z;
		tone += w.x * g.w;
	}
	if (w.y > 0.0) {
		vec4 g = grain_side(p.xz + 0.031, dx.xz, dy.xz);
		slope += w.y * vec3(g.x, 0.0, g.y);
		open += w.y * g.z;
		tone += w.y * g.w;
	}
	if (w.z > 0.0) {
		vec4 g = grain_side(p.xy + 0.053, dx.xy, dy.xy);
		slope += w.z * vec3(g.x, g.y, 0.0);
		open += w.z * g.z;
		tone += w.z * g.w;
	}
	return slope;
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

void vertex() {
	vec3 wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 wn = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);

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
				// --- 1. REEF ROCK: old coral baked together. Knobs, chips and bore holes are in its mesh, what is finer in
				// the grain. Until the fine mesh is ready the plain one is drawn without.
				float fine = step(0.5, mat_id);
				float open = 1.0;
				float tone = 0.5;
				vec3 slope = vec3(0.0);
				if (fine > 0.5) {
					slope = rock_grain_at(wp, wn, open, tone);
				}
				// How open the place is among the knobs and holes of the mesh
				float cav = mix(1.0, smoothstep(0.05, 0.85, v_cavity), fine);
				float n_broad = fbm3(wp * 30.0);
				float n_grit = noise3(wp * 540.0);
				// From 0 in hollows to 1 on crests
				float crest = clamp(0.55 * open + 0.45 * v_cavity, 0.0, 1.0);

				// Bone white where it was chipped, weathered to grey and tan; iron stains it ochre, and dirt stays in the pits
				vec3 rock_col = mix(vec3(0.27, 0.215, 0.14), vec3(0.52, 0.44, 0.305), smoothstep(0.25, 0.80, tone * 0.55 + n_broad * 0.6));
				float stain = smoothstep(0.50, 0.74, fbm3(wp * 17.0 + vec3(5.2, -3.1, 8.7)) + 0.12 * (tone - 0.5)) * smoothstep(-0.3, 0.5, wn.y);
				rock_col = mix(rock_col, rock_col * vec3(0.92, 0.66, 0.34), stain * 0.75);
				float sunlit = smoothstep(0.10, 0.60, par_norm) * smoothstep(-0.08, 0.65, wn.y);
				rock_col = mix(rock_col, mix(vec3(0.16, 0.17, 0.06), vec3(0.29, 0.29, 0.12), tone), sunlit * smoothstep(0.40, 0.75, n_broad) * 0.35);
				rock_col = mix(vec3(0.10, 0.075, 0.048), rock_col, smoothstep(-0.25, 0.65, open * mix(0.35, 1.0, cav)));

				// --- 2. CORALLINE ALGAE: thin crusts with lobed edges, pale where they grow ---
				float c_pink = clamp(v_color.r, 0.0, 1.0);
				float c_purple = clamp(v_color.g, 0.0, 1.0);
				float c_burg = clamp(v_color.b, 0.0, 1.0);
				// Noise for a growth is only computed where there is enough of it to show
				float crown = crest * 0.34 + tone * 0.10;
				float f_burg = c_burg < 0.01 ? 0.0 : fbm3(wp * 32.0 + vec3(2.3, 9.1, -5.4)) * 0.70 + (1.0 - crest) * 0.30;
				float f_purp = c_purple < 0.01 ? 0.0 : fbm3(wp * 26.0 + vec3(-8.7, 3.4, 6.2)) * 0.62 + crown;
				float f_pink = c_pink < 0.01 ? 0.0 : fbm3(wp * 30.0 + vec3(11.4, -6.2, 2.8)) * 0.62 + crown;
				float m_burg = c_burg * 1.24 - (1.0 - f_burg) * 0.84;
				float m_purp = c_purple * 1.18 - (1.0 - f_purp) * 0.86;
				float m_pink = c_pink * 1.18 - (1.0 - f_pink) * 0.86;
				// They bridge small pores, but not the larger ones
				float bridged = smoothstep(0.10, 0.42, open);
				float cov_burg = smoothstep(-0.015, 0.02, m_burg) * step(0.01, c_burg) * mix(0.6, 1.0, bridged);
				float cov_purp = smoothstep(-0.015, 0.02, m_purp) * step(0.01, c_purple) * bridged;
				float cov_pink = smoothstep(-0.015, 0.02, m_pink) * step(0.01, c_pink) * bridged;
				float crust = max(cov_burg, max(cov_purp, cov_pink));
				float rim = max(exp(-abs(m_pink - 0.01) * 42.0) * smoothstep(0.02, 0.18, c_pink),
					max(exp(-abs(m_purp - 0.01) * 42.0) * smoothstep(0.02, 0.18, c_purple),
						exp(-abs(m_burg - 0.01) * 42.0) * smoothstep(0.02, 0.18, c_burg))) * bridged;

				float cca_mottle = crust < 0.01 ? 0.0 : fbm3(wp * 95.0 + vec3(1.9, -4.4, 6.2)) * 0.6 + tone * 0.4;
				vec3 col_burg = mix(vec3(0.085, 0.010, 0.020), vec3(0.21, 0.030, 0.055), cca_mottle);
				vec3 col_purp = mix(vec3(0.16, 0.060, 0.175), vec3(0.36, 0.175, 0.345), cca_mottle * 0.6 + crest * 0.4);
				vec3 col_pink = mix(vec3(0.27, 0.070, 0.125), vec3(0.47, 0.175, 0.245), cca_mottle * 0.6 + crest * 0.4);
				// Chalky on worn crests
				float chalk = smoothstep(0.72, 0.98, crest * 0.7 + n_grit * 0.35);
				col_pink = mix(col_pink, vec3(0.50, 0.40, 0.42), chalk * 0.35);
				col_purp = mix(col_purp, vec3(0.45, 0.39, 0.48), chalk * 0.32);
				vec3 col_bleach = vec3(0.56, 0.53, 0.47);
				vec3 col = rock_col;
				col = mix(col, mix(col_bleach, col_burg, cca_health), cov_burg * 0.92);
				col = mix(col, mix(col_bleach, col_purp, cca_health), cov_purp * 0.92);
				col = mix(col, mix(col_bleach, col_pink, cca_health), cov_pink * 0.92);
				col = mix(col, vec3(0.52, 0.45, 0.49), rim * 0.40);

				// A crust lies smoother than the bare rock, with small bumps of its own
				vec3 lean = slope * mix(0.75, 0.45, crust);
				if (crust > 0.01) {
					lean += crust * (noise3_slope(wp * 900.0).xyz * 0.22 + noise3_slope(wp * 330.0).xyz * 0.20);
				}
				lean -= wn * dot(lean, wn);
				NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - lean), 0.0)).xyz);
				bump_scale = 0.0; // the normal is set already

				float overhang_ao = mix(0.55, 1.05, smoothstep(-0.65, 0.55, wn.y));
				float shade = mix(0.45, 1.04, smoothstep(0.0, 0.8, open)) * mix(0.16, 1.0, cav) * overhang_ao;
				base_albedo = col * shade;
				rough = mix(0.96, 0.86, crust);

				// --- 2b. PHASE 3 LIVING BENTHIC ECOLOGY ON LIVE ROCK (Diatoms, Green Turf, Red Cyano, Detritus) ---
				float eco_diat = clamp(v_eco.r, 0.0, 1.0);
				float eco_turf = clamp(v_eco.g, 0.0, 1.0);
				float eco_cyano = clamp(v_eco.b, 0.0, 1.0);
				float eco_det = clamp(v_eco.a, 0.0, 1.0);

				// Dusty grey-tan organic detritus floc settling in concave rock crevices
				float det_pocket = smoothstep(0.16, 0.85, eco_det * (0.55 + 0.65 * (1.0 - crest))) * smoothstep(-0.15, 0.45, wn.y);
				base_albedo = mix(base_albedo, vec3(0.11, 0.095, 0.065) * mix(0.65, 1.05, n_grit), det_pocket * 0.62);

				// Golden-brown diatom film dusting sunlit rock shoulders
				float diat_pat = eco_diat < 0.05 || wn.y < -0.20 ? 0.0 : fbm3(wp * 62.0 + vec3(3.2, -1.7, 4.9));
				float diat_m = smoothstep(0.08, 0.55, eco_diat * (0.65 + 0.70 * diat_pat)) * smoothstep(-0.20, 0.45, wn.y);
				vec3 diat_c = mix(vec3(0.20, 0.125, 0.032), vec3(0.35, 0.22, 0.065), tone) * shade;
				base_albedo = mix(base_albedo, diat_c, diat_m * 0.78);

				// Velvety olive-moss filamentous green turf / hair algae on high-PAR nutrient-rich rock
				float turf_clump = eco_turf < 0.04 ? 0.0 : fbm3(wp * 42.0 + vec3(-4.1, 6.2, 2.5));
				float turf_m = smoothstep(0.06, 0.42, eco_turf * (0.58 + 0.78 * turf_clump));
				float turf_strand = turf_m < 0.001 ? 0.0 : ridged_fbm3(wp * vec3(190.0, 95.0, 190.0) + vec3(0.0, n_broad * 3.0, 0.0));
				// Under UV: phycoerythrin of the coralline algae glows orange-red (~578 nm), chlorophyll
				// of films and turf deep red (~680 nm)
				float coralline = clamp(cov_burg * 0.6 + cov_purp + cov_pink, 0.0, 1.0) * cca_health;
				v_fluor = coralline * vec3(0.040, 0.0055, 0.0002)
					* (0.5 + 0.8 * cca_mottle) + clamp(turf_m + 0.6 * diat_m, 0.0, 1.0) * vec3(0.025, 0.0, 0.0005);
				v_fluor *= shade;
				vec3 turf_c = mix(vec3(0.014, 0.046, 0.007), vec3(0.058, 0.132, 0.018), turf_strand * 0.65 + crest * 0.35);
				base_albedo = mix(base_albedo, turf_c * mix(0.65, 1.15, overhang_ao) * mix(0.3, 1.0, cav), turf_m * 0.90);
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
