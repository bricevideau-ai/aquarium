shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

uniform bool overlay_mode = false;
// Sand too fine to see its grains from in front of the tank
uniform bool fine_sand = false;
// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

global uniform vec2 water_tank_xz;

#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/mesh_channels.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec2 v_uv;
// Live wall record: (depth below the sand surface / DEPTH_UV_M, fines fraction), and how long the
// slice has been buried (0 fresh .. 1 after ~6 weeks)
varying vec2 v_uv2;
varying float v_age;

float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

vec4 hash24(vec2 p) {
	vec4 p4 = fract(vec4(p.xyxy) * vec4(0.1031, 0.1030, 0.0973, 0.1099));
	p4 += dot(p4, p4.wzxy + 33.33);
	return fract((p4.xxyz + p4.yzzw) * p4.zywx);
}

float noise2(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = hash21(i);
	float b = hash21(i + vec2(1.0, 0.0));
	float c = hash21(i + vec2(0.0, 1.0));
	float d = hash21(i + vec2(1.0, 1.0));
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbm2(vec2 p) {
	float s = 0.0;
	float a = 0.5;
	for (int i = 0; i < 3; i++) {
		s += a * noise2(p);
		p = p * 2.04 + vec2(11.3, 7.1);
		a *= 0.5;
	}
	return s;
}

// Evaluate ONE layer of randomly rotated, water-worn oblong 3D coral pebbles (NO Voronoi polygons!)
// Returns vec4(height 0..1, local_nx, local_ny, pebble_id)
// Only what stands higher than `floor_h` counts: most pebbles are ruled out before the costly part
// With `any`, the first pebble found will do
vec4 pebble_layer(vec2 uv, float seed_off, float base_z, float z_scale, float floor_h, bool any) {
	vec2 i = floor(uv);
	vec2 f = fract(uv);
	float best_h = floor_h;
	vec2 best_grad = vec2(0.0);
	float best_id = 0.0;

	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			vec4 h = hash24(i + g + vec2(seed_off, seed_off * 1.7));
			// Jittered pebble center
			vec2 center = g + 0.18 + h.xy * 0.64;
			vec2 d = f - center;

			// Random orientation (biased slightly horizontal as pebbles settle under gravity!)
			float ang = (h.z - 0.5) * 2.2 + (h.w > 0.72 ? 1.57 : 0.0);
			float ca = cos(ang);
			float sa = sin(ang);
			vec2 q = vec2(ca * d.x + sa * d.y, -sa * d.x + ca * d.y);

			// Natural oblong water-worn coral pebble radii (aspect ~1.25..2.0, matching macro reference!)
			float rx = mix(0.46, 0.72, h.w);
			float ry = mix(0.28, 0.46, fract(h.z * 7.3));
			vec2 s = q / vec2(rx, ry);
			// The uneven outline below takes off 14 % at most, and the pits add 3 %
			float least_r2 = dot(s, s) * 0.86;
			if (least_r2 >= 1.0) {
				continue;
			}
			float z_off = base_z + fract(h.x * 13.7) * 0.18;
			if (z_off + (sqrt(1.0 - least_r2) * 0.85 + 0.03) * z_scale <= best_h) {
				continue;
			}

			// Subtle organic pebble asymmetry so no two pebbles are perfect mathematical ellipses
			float turn = atan(s.y, s.x);
			float asym = 0.09 * sin(turn * 3.0 + h.x * 19.0) + 0.05 * cos(turn * 2.0 - h.y * 13.0);
			float r2 = dot(s, s) * (1.0 + asym);

			if (r2 < 1.0) {
				// Smooth rounded dome (ellipsoidal 3D profile) + subtle surface porosity pits
				float dome = sqrt(max(1.0 - r2, 0.0));
				float pits = (noise2((uv + h.xy * 10.0) * 6.5) - 0.5) * 0.06;
				float h_val = clamp(z_off + (dome * 0.85 + pits) * z_scale, 0.0, 1.0);
				if (h_val > best_h) {
					best_h = h_val;
					if (any) {
						return vec4(best_h, 0.0, 0.0, 0.0);
					}
					// Analytical 3D normal slope in UV space (rotated back from pebble local frame)
					vec2 g_loc = -s / (vec2(rx, ry) * max(dome, 0.18));
					best_grad = vec2(ca * g_loc.x - sa * g_loc.y, sa * g_loc.x + ca * g_loc.y) * z_scale * 0.42;
					best_id = h.z;
				}
			}
		}
	}
	return vec4(best_h, best_grad.x, best_grad.y, best_id);
}

// 3 overlapping stacked layers of water-worn coral pebbles (hero foreground + mid + deep recessed pebbles!)
vec4 sample_pebble_bed(vec2 uv) {
	// From the front to the back, each only where it stands out over those before
	vec4 res = pebble_layer(uv * 0.82, 11.0, 0.24, 0.74, 0.0, false); // foreground pebbles flush with glass
	vec4 mid = pebble_layer(uv * 1.05 + vec2(17.3, 4.9), 5.0, 0.16, 0.62, res.x, false); // overlapping coral chunks
	if (mid.x > res.x) res = mid;
	vec4 deep = pebble_layer(uv * 1.45 + vec2(3.1, 7.4), 1.0, 0.04, 0.46, res.x, false); // recessed background pebbles
	if (deep.x > res.x) res = deep;
	return res;
}

// Whether the bed stands higher than `level` here: far less to work out than how high it is.
// A layer reaches base_z + 0.18 + 0.88 z_scale at most, so the high levels skip the back ones.
bool bed_reaches(vec2 uv, float level) {
	if (level < 0.001) {
		return true;
	}
	return pebble_layer(uv * 0.82, 11.0, 0.24, 0.74, level, true).x > level
		|| (level < 0.886 && pebble_layer(uv * 1.05 + vec2(17.3, 4.9), 5.0, 0.16, 0.62, level, true).x > level)
		|| (level < 0.625 && pebble_layer(uv * 1.45 + vec2(3.1, 7.4), 1.0, 0.04, 0.46, level, true).x > level);
}

// Water-worn creamy-white / warm ivory coral pebble color with micro-pits (matched to close-up photo!)
vec3 coral_pebble_color(float id, vec2 uv) {
	float pits = noise2(uv * 12.0) * 0.55 + noise2(uv * 28.0) * 0.45;
	float tiny_pores = smoothstep(0.22, 0.45, noise2(uv * 22.0 + id * 17.0));
	vec3 col;
	if (id > 0.965) {
		// Rare (~3.5%) warm ochre-tan / shell-striped fossil coral piece
		col = mix(vec3(0.46, 0.34, 0.20), vec3(0.58, 0.48, 0.34), pits);
	} else if (id > 0.74) {
		// Slightly warmer pale oatmeal-cream coral pebble
		col = mix(vec3(0.46, 0.44, 0.36), vec3(0.58, 0.56, 0.47), pits);
	} else {
		// Luminous clean water-worn creamy-white coral pebble
		col = mix(vec3(0.54, 0.53, 0.46), vec3(0.68, 0.67, 0.60), pits);
	}
	// Subtle tiny skeletal coral micro-pits on the pebble surface
	return col * mix(0.84, 1.04, tiny_pores);
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_uv = UV;
	v_uv2 = UV2;
	v_age = COLOR.a;
}

void fragment() {
	float tag = v_uv.x; // 0.0 = coarse aragonite sand, 0.5 = plenum plate/void, 1.0 = hardware/screen
	// Faces of the section through the reef (section.rs)
	bool section = (tag > 0.05 && tag < 0.25) || (tag > 0.3 && tag < 0.4) || tag > 1.5;
	if (!section && section_removed(v_world_pos)) {
		discard;
	}
	if (overlay_mode && tag < 0.75) {
		// Data (O2 / pH / NO3 / H2S...): the colour scale itself, not shaded by the lamps, so a
		// value looks the same on every glass and cut face and matches the legend
		ALBEDO = vec3(0.0);
		EMISSION = v_color * 0.62;
		ROUGHNESS = 1.0;
		SPECULAR = 0.0;
		METALLIC = 0.0;
	} else if (tag < 0.25) {
		// True 3D Parallax Occlusion Mapped overlapping rounded coral pebbles behind glass!
		float ox_frac = clamp(v_color.r, 0.0, 1.0);
		float h2s_stain = clamp(v_color.g, 0.0, 0.92);
		float depth_frac = clamp(v_color.b, 0.0, 1.0);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);
		// Only the glass side is the cut face; from inside the tank there is just more sand
		if (!section && dot(CAMERA_POSITION_WORLD - wp, wn) < 0.0) {
			discard;
		}

		// Build tangent frame on front/back/left/right vertical cutaway wall
		vec3 t_right = abs(wn.z) > 0.5 ? vec3(sign(wn.z), 0.0, 0.0) : vec3(0.0, 0.0, -sign(wn.x));
		vec3 t_up = vec3(0.0, 1.0, 0.0);
		float u_coord = abs(wn.z) > 0.5 ? wp.x : wp.z;
		// Grain size matched to the 3D pebbles on the sand top (mostly 4-7 mm long)
		float pebble_scale = 215.0;
		vec2 base_uv = vec2(u_coord, wp.y) * pebble_scale;

		// View vector projected into tangent space for 10-step Parallax Occlusion Mapping
		// Smoothly taper POM depth at grazing angles and right along glass corners/edges to avoid stretching!
		vec3 view_w = normalize(CAMERA_POSITION_WORLD - wp);
		float ndotv = clamp(dot(view_w, wn), 0.0, 1.0);
		float u_len = abs(wn.z) > 0.5 ? water_tank_xz.x : water_tank_xz.y;
		// The cutaway walls meet 8.5 mm inside the glass (sandvis::CUTAWAY_INSET_M), behind the
		// corner grains: no parallax near that inner corner, where walls are seen edge-on
		float corner_dist = abs(min(u_coord - 0.0085, u_len - 0.0085 - u_coord));
		float edge_fade = smoothstep(0.0, 0.012, corner_dist) * smoothstep(0.020, 0.028, wp.y) * smoothstep(0.0, 0.008, v_uv2.x * DEPTH_UV_M);
		float angle_fade = smoothstep(0.14, 0.52, ndotv);
		vec3 v_tan = vec3(dot(view_w, t_right), dot(view_w, t_up), max(ndotv, 0.38));
		float pom_depth = mix(0.10, 0.62, angle_fade * edge_fade);
		vec2 delta_uv = -(v_tan.xy / v_tan.z) * pom_depth / 10.0;

		vec2 cur_uv = base_uv;
		float cur_layer = 1.0;
		bool inside = fine_sand || bed_reaches(cur_uv, cur_layer);
		for (int s = 0; s < 10 && !inside; s++) {
			cur_uv += delta_uv;
			cur_layer -= 0.10;
			inside = bed_reaches(cur_uv, cur_layer);
		}
		// 2-step binary refinement for silky smooth rounded pebble silhouettes
		vec2 half_step = delta_uv * 0.5;
		float half_layer = 0.05;
		for (int r = 0; r < 2 && !fine_sand; r++) {
			if (!inside) {
				cur_uv += half_step;
				cur_layer -= half_layer;
			} else {
				cur_uv -= half_step;
				cur_layer += half_layer;
			}
			if (r == 0) {
				inside = bed_reaches(cur_uv, cur_layer);
			}
			half_step *= 0.5;
			half_layer *= 0.5;
		}
		vec4 hit = fine_sand ? vec4(0.62, 0.0, 0.0, 0.0) : sample_pebble_bed(cur_uv);

		float h = hit.x;
		float id = hit.w;

		// Analytical 3D normal of the rounded coral pebble dome!
		vec3 p_norm_world = normalize(wn + t_right * (-hit.y * 1.45) + t_up * (-hit.z * 1.45));
		NORMAL = normalize((VIEW_MATRIX * vec4(p_norm_world, 0.0)).xyz);

		// Directional self-shadowing: sample pebble height slightly upward toward overhead LED!
		vec4 above_hit = fine_sand ? hit : sample_pebble_bed(cur_uv + vec2(0.08, 0.26));
		float self_shadow = 1.0 - smoothstep(0.04, 0.28, above_hit.x - h) * 0.65;

		// Deep dark crevice AO between overlapping pebbles (foreground flush pebbles bright, crevices dark!)
		float crevice_ao = smoothstep(0.02, 0.68, h) * self_shadow;
		// Subtle top-down dome shading on each rounded pebble
		float dome_light = mix(0.62, 1.15, smoothstep(-0.5, 0.55, p_norm_world.y));

		float fine_n = noise2(cur_uv * 9.0) * 0.6 + noise2(cur_uv * 23.0) * 0.4;
		vec3 fine_col = mix(vec3(0.44, 0.42, 0.36), vec3(0.58, 0.56, 0.48), fine_n);
		vec3 pebble_col = fine_sand ? fine_col : coral_pebble_color(id, cur_uv);

		// Smooth continuous depth below sand top (eliminates discrete layer-band line!)
		float smooth_depth = clamp(v_uv2.x * DEPTH_UV_M / 0.092, 0.0, 1.0);
		float lip_noise = (fbm2(vec2(u_coord * 24.0, wp.y * 24.0)) - 0.5) * 0.055;
		float d_eff = clamp(smooth_depth + lip_noise, 0.0, 1.0);
		float top_lip_lit = smoothstep(0.24, 0.02, d_eff);
		// Same falloff as the glass-guided light on the pebbles in front (coral_pebble.gdshader)
		float depth_atten = mix(0.04, 0.56, exp(-(v_uv2.x * DEPTH_UV_M) / 0.011));
		if (fine_sand) {
			// No dark gaps between grains, and no grains in front that catch the light: the
			// whole side is lit, so that only sulfide turns it black
			depth_atten = max(depth_atten, 0.45);
		}
		if (section) {
			// Opened up, the deep sand is out in the light
			depth_atten = 0.62;
		}
		vec3 shadow_hue = mix(vec3(0.74, 0.70, 0.56), vec3(1.02, 1.00, 0.96), top_lip_lit);
		float light_profile = mix(depth_atten, 1.08, top_lip_lit);

		// Subtle natural mid-bed suboxic mottling
		float mid_band = smoothstep(0.22, 0.48, depth_frac) * smoothstep(0.92, 0.58, depth_frac);
		float mottle = fbm2(vec2(u_coord * 14.0 + 3.2, wp.y * 32.0));
		float suboxic = mid_band * smoothstep(0.45, 0.78, mottle) * (1.0 - ox_frac * 0.65) * 0.30;
		pebble_col = mix(pebble_col, vec3(0.18, 0.19, 0.15), suboxic);

		// Charcoal-black iron-sulfide staining ONLY where simulated H2S builds up
		pebble_col = mix(pebble_col, vec3(0.015, 0.016, 0.018), h2s_stain);

		// Fine-rich slices: 0.4 mm grains fill the dark gaps between coarse pebbles
		float fines = clamp(v_uv2.y, 0.0, 1.0);
		float fill = smoothstep(0.05, 0.25, fines) * (1.0 - smoothstep(0.30, 0.72, h));
		fine_col = mix(fine_col, vec3(0.015, 0.016, 0.018), h2s_stain);
		if (fine_sand) {
			fill = 0.0;
		}
		pebble_col = mix(pebble_col, fine_col, fill);
		crevice_ao = mix(crevice_ao, 0.72, fill);
		// Long-buried sand dulls and greys; freshly reworked sand stays bright
		pebble_col = mix(pebble_col, pebble_col * vec3(0.82, 0.82, 0.80), clamp(v_age, 0.0, 1.0) * 0.6);

		vec3 final_col = pebble_col * shadow_hue * light_profile * mix(0.06, 1.08, crevice_ao) * dome_light;
		// Near the inner corner the cutaway is only seen through the gaps between corner grains
		final_col *= mix(0.25, 1.0, smoothstep(0.0, 0.012, corner_dist));

		ALBEDO = final_col;
		// Lamp light guided down the glass: it dims and changes colour with the lamps
		EMISSION = final_col * mix(0.05, 0.34, top_lip_lit) * lamp_light;
		ROUGHNESS = mix(0.92, 0.48, smoothstep(0.25, 0.85, h)); // slightly smooth wet carbonate sheen on crowns!
		SPECULAR = 0.45;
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

		vec3 plate_col = mix(vec3(0.045, 0.050, 0.048), vec3(0.085, 0.092, 0.088), y_norm);
		vec3 cavity_col = vec3(0.008, 0.014, 0.018);
		vec3 col = mix(plate_col, cavity_col, is_slit * 0.88);

		float mesh_wave = 0.86 + 0.04 * sin(u_horiz * 42.0);
		float mesh_band = smoothstep(mesh_wave - 0.08, mesh_wave + 0.04, y_norm);
		float weave = 0.88 + 0.12 * sin(u_horiz * 620.0) * sin(wp.y * 620.0);
		col = mix(col, vec3(0.11, 0.115, 0.105) * weave, mesh_band * 0.80);

		ALBEDO = col;
		EMISSION = col * 0.04 * lamp_light;
		ROUGHNESS = mix(0.45, 0.78, mesh_band);
		METALLIC = 0.0;
	} else {
		// Submersible pump, heater rod, and screen divider trim
		ALBEDO = v_color;
		ROUGHNESS = 0.36;
		METALLIC = 0.15;
	}
}
