shader_type spatial;
render_mode cull_disabled, depth_draw_opaque;

uniform bool overlay_mode = false;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
uniform float caustic_strength : hint_range(0.0, 2.0) = 0.85;
uniform float caustic_speed : hint_range(0.1, 3.0) = 0.85;
uniform float water_surface_y = 0.37;

varying vec3 v_world_pos;
varying vec3 v_world_norm;
varying vec3 v_color;
varying vec2 v_uv;
varying vec2 v_uv2;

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

float fbm3(vec3 p) {
	float s = 0.0;
	float a = 0.5;
	for (int i = 0; i < 4; i++) {
		s += a * noise3(p);
		p = p * 2.04 + vec3(13.1, 7.7, 5.3);
		a *= 0.5;
	}
	return s;
}

// Fast 2D Worley-like cellular ridge for sparkling underwater caustics
float caustic_layer(vec2 uv, float t) {
	vec2 i = floor(uv);
	vec2 f = fract(uv);
	float d1 = 8.0;
	float d2 = 8.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			float h = hash31(vec3(i + g, 1.7));
			vec2 o = 0.5 + 0.42 * sin(t + 6.2831 * vec2(h, fract(h * 17.3)));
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
	float edge = sqrt(d2) - sqrt(d1);
	return pow(clamp(1.0 - edge * 2.1, 0.0, 1.0), 2.8);
}

// Organic circular coralline algae discs clinging to back glass
float coralline_discs(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	float min_d = 8.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			float h = hash31(vec3(i + g, 3.1));
			vec2 o = vec2(h, fract(h * 19.7)) * 0.7 + 0.15;
			float d = length(g + o - f);
			min_d = min(min_d, d);
		}
	}
	return min_d;
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_norm = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
	v_color = COLOR.rgb;
	v_uv = UV;
	v_uv2 = UV2;
}

void fragment() {
	if (overlay_mode) {
		ALBEDO = v_color;
		EMISSION = v_color * 0.16;
		ROUGHNESS = 0.85;
		METALLIC = 0.0;
	} else {
		float mat_id = v_uv.x * 5.0; // 0 = LiveRock, 1 = SandTop, >=2 = BackGlass
		float cca_cov = v_uv.y;
		float par_norm = clamp(v_uv2.x, 0.0, 1.5);
		vec3 wp = v_world_pos;
		vec3 wn = normalize(v_world_norm);

		vec3 base_albedo = v_color;
		float rough = 0.85;
		float bump_h = 0.0;
		float bump_scale = 0.0045;

		if (mat_id < 0.5) {
			// Porous Indo-Pacific reef limestone + encrusted CCA micro-detail
			float n_macro = fbm3(wp * 38.0);
			float n_pores = fbm3(wp * 135.0);
			float n_pits = noise3(wp * 260.0);
			float pore_pits = smoothstep(0.28, 0.72, n_pores * 0.7 + n_pits * 0.3);
			float ao = mix(0.45, 1.06, n_macro * 0.52 + pore_pits * 0.48);
			// Warm porous limestone mottling + crisp organic calcareous CCA crust edges
			vec3 stone_tint = mix(vec3(0.76, 0.72, 0.62), vec3(1.12, 1.06, 0.96), n_macro);
			float cca_edge = smoothstep(0.14, 0.72, cca_cov + (n_macro - 0.5) * 0.38);
			base_albedo *= mix(stone_tint, vec3(1.06, 0.96, 1.04), cca_edge) * ao;
			rough = mix(0.90, 0.54, cca_edge);
			bump_h = n_macro * 0.55 + n_pores * 0.32 + n_pits * 0.13;
			bump_scale = 0.0058;
		} else if (mat_id < 1.5) {
			// Coarse 2-5 mm granular aragonite sand top with gentle current ripples
			float grains = noise3(wp * 310.0);
			float pebbles = fbm3(wp * 110.0);
			float ripple = sin(wp.x * 48.0 + pebbles * 5.0) * 0.045;
			base_albedo *= mix(0.82, 1.06, grains * 0.55 + pebbles * 0.45) + ripple;
			rough = mix(0.88, 0.66, grains);
			bump_h = grains * 0.48 + pebbles * 0.36 + ripple * 2.5;
			bump_scale = 0.0038;
		} else {
			// Deep marine back glass with crisp organic circular purple coralline discs
			float d1 = coralline_discs(wp.xy * 34.0);
			float d2 = coralline_discs(wp.xy * 72.0 + vec2(4.2, 1.9));
			float speck = fbm3(wp * 65.0);
			float disc1 = 1.0 - smoothstep(0.10 + cca_cov * 0.36, 0.16 + cca_cov * 0.42, d1 + (speck - 0.5) * 0.12);
			float disc2 = 1.0 - smoothstep(0.08 + cca_cov * 0.32, 0.14 + cca_cov * 0.38, d2 + (speck - 0.5) * 0.10);
			float spot_mask = clamp(max(disc1, disc2 * 0.85) * smoothstep(0.03, 0.16, cca_cov), 0.0, 1.0);
			vec3 glass_bg = vec3(0.006, 0.024, 0.062);
			vec3 disc_col = mix(vec3(0.24, 0.04, 0.28), vec3(0.55, 0.14, 0.38), speck);
			base_albedo = mix(glass_bg, disc_col, spot_mask);
			rough = mix(0.16, 0.62, spot_mask);
			bump_h = spot_mask * (0.6 + speck * 0.4);
			bump_scale = 0.0028;
		}

		// Screen-space procedural normal perturbation for crisp limestone & coral-sand relief
		vec3 dpdx = dFdx(wp);
		vec3 dpdy = dFdy(wp);
		float dhdx = dFdx(bump_h);
		float dhdy = dFdy(bump_h);
		vec3 surf_grad = (cross(dpdy, wn) * dhdx + cross(wn, dpdx) * dhdy);
		float det = dot(dpdx, cross(dpdy, wn));
		if (abs(det) > 1e-8) {
			vec3 perturbed_world = normalize(wn - (surf_grad / det) * bump_scale);
			NORMAL = normalize((VIEW_MATRIX * vec4(perturbed_world, 0.0)).xyz);
		}

		// Shadow-masked animated underwater caustics (gated by real Phase 1 PAR!)
		float depth = max(water_surface_y - wp.y, 0.0);
		float t = TIME * caustic_speed;
		vec2 proj_uv = wp.xz * 14.5 + vec2(depth * 0.55, -depth * 0.35);
		float c1 = caustic_layer(proj_uv + vec2(t * 0.22, t * 0.14), t * 1.15);
		float c2 = caustic_layer(proj_uv * 1.45 - vec2(t * 0.18, -t * 0.20), t * 0.92 + 2.1);
		float c_r = caustic_layer(proj_uv + vec2(0.045, 0.018) + vec2(t * 0.22, t * 0.14), t * 1.15);
		float c_b = caustic_layer(proj_uv - vec2(0.045, 0.018) + vec2(t * 0.22, t * 0.14), t * 1.15);
		vec3 caustic_rgb = vec3(c_r * 0.92, (c1 * 0.68 + c2 * 0.48), c_b * 1.18) * 1.45;

		float up_mask = smoothstep(-0.08, 0.55, wn.y);
		float par_gate = smoothstep(0.08, 0.65, par_norm);
		float depth_fade = exp(-depth * 1.45);
		// Project caustics onto rock and sand (not flat back glass)
		float non_glass = step(mat_id, 1.5);
		vec3 caustic_add = caustic_rgb * up_mask * par_gate * depth_fade * non_glass * caustic_strength * light_intensity;

		// Subtle Indo-Pacific underwater Beer-Lambert scattering in linear RGB
		float cam_dist = length(CAMERA_POSITION_WORLD - wp);
		float water_tint_amt = clamp((cam_dist - 0.38) * 0.14 + depth * 0.18, 0.0, 0.22);
		vec3 water_tint = vec3(0.012, 0.065, 0.14);
		vec3 final_albedo = mix(base_albedo, water_tint, water_tint_amt);
		// Slight caustic trough darkening so sunlit web contrast really gleams
		float caustic_lum = (caustic_add.r + caustic_add.g + caustic_add.b) * 0.333;
		final_albedo *= mix(1.0, 0.88 + 0.32 * clamp(caustic_lum, 0.0, 1.5), non_glass * up_mask * par_gate);

		ALBEDO = final_albedo;
		EMISSION = caustic_add * 0.52 * (final_albedo + vec3(0.08, 0.12, 0.15));
		ROUGHNESS = rough;
		METALLIC = 0.0;
		SPECULAR = 0.28;
	}
}
