// Shrimps (reef_procgen::shrimp), moved by the bones of reef_procgen::shrimp_rig.
// UV2 = (part, place along the organ), COLOR = (bone, second bone, weight of the second); on the
// body UV = (from eyes to tail, from back to belly, signed by side).
// Shaders that define SHED draw the clear empty shell.

const int BONES = 106;

// Quaternion and shift of every bone (world metres)
uniform vec4 bones[212];
uniform float body_length = 0.045;
// 0 = L. amboinensis, 1 = L. debelius, 2 = L. wurdemanni, 3 = Stenopus hispidus,
// 4 = Alpheus bellulus
uniform int species = 0;
uniform float eggs = 0.0;
uniform float ripe = 0.0;
uniform float seed = 0.0;
// How far a dead one has turned opaque and pale
uniform float dead = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/caustic_light.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"
#define LINE_SOFT 0.15
#include "res://shaders/bones.gdshaderinc"

varying vec3 v_world_pos;
varying vec3 v_local;
varying vec3 v_local_normal;

float side_of(float v) {
	return v < 0.0 ? 0.0 : 1.0;
}

void vertex() {
	int part = int(UV2.x + 0.5);
	int a = int(COLOR.r * 255.0 + 0.5);
	int b = int(COLOR.g * 255.0 + 0.5);
	float w = COLOR.b;
	v_local = VERTEX;
	v_local_normal = NORMAL;
	bool hidden = part == 14 && (UV.x >= eggs || eggs <= 0.0);
	place(VERTEX, a, b, w, VERTEX, NORMAL);
	VERTEX = inside_glass(VERTEX);
	v_world_pos = VERTEX;
	if (hidden || section_removed(bones[1].xyz)) {
		VERTEX = bones[1].xyz;
	}
}

// How much red lies on the body of a peppermint shrimp at (place along, back 0 .. belly 1)
float peppermint(float s, float u, float side) {
	float wob = 0.022 * (noise3(vec3(s * 24.0, u * 5.0, side * 3.0 + seed * 40.0)) - 0.5);
	float un = u + wob * 1.6;
	float r = 0.0;
	if (s < 0.32) {
		// Oblique stripes over the carapace, lengthwise ones along the back
		r = max(r, line(un - 0.045, 0.014));
		r = max(r, line(un - 0.17 - 0.10 * s, 0.017) * step(0.05, s));
		float k = s * 13.0 + un * 3.1 + wob * 14.0;
		r = max(r, line(fract(k) - 0.5, 0.085) * smoothstep(0.24, 0.29, un) * (1.0 - smoothstep(0.70, 0.76, un)));
		r = max(r, line(s - 0.305 + wob, 0.0060) * step(0.10, un));
	} else {
		// Lengthwise lines on the tail with short slanting ones between them on the sides
		r = max(r, line(un - 0.05, 0.014));
		r = max(r, line(un - 0.19, 0.017));
		r = max(r, line(un - 0.34, 0.019));
		float k = (s - 0.32) * 24.0;
		float zig = abs(fract(k) - 0.5) * 2.0;
		float low = smoothstep(0.38, 0.40, un) * (1.0 - smoothstep(0.66, 0.72, un));
		r = max(r, line(zig - (un - 0.36) * 2.6, 0.17) * low);
		r = max(r, line(un - 0.69, 0.012));
		// The band over the third segment
		r = max(r, line(s - 0.500 + wob * 0.6, 0.0085) * (1.0 - smoothstep(0.70, 0.76, un)));
	}
	return r;
}

// Coral banded shrimp.
vec3 banded_coat(int part, vec2 uv, float along, vec3 lp) {
	float s = uv.x;
	float u = abs(uv.y);
	vec3 white = vec3(0.86, 0.85, 0.83);
	vec3 cream = mix(vec3(0.42, 0.34, 0.25), vec3(0.58, 0.51, 0.41), noise3(lp * 30.0));
	// Dark wine red to orange-red, by individual and in blotches
	vec3 red = mix(vec3(0.115, 0.004, 0.007), vec3(0.34, 0.022, 0.008), clamp(0.8 * seed + 0.5 * noise3(lp * 42.0) - 0.25, 0.0, 1.0));
	vec3 violet = vec3(0.045, 0.030, 0.42);
	float rag = 0.022 * (noise3(vec3(s * 50.0, uv.y * 9.0, seed * 50.0)) - 0.5);
	if (part == 0) {
		float x = s + rag;
		vec3 c = mix(cream, white, smoothstep(0.34, 0.42, x) * 0.4);
		// White behind the eyes, a red saddle over the front of the back, clear cream behind it
		c = mix(white, c, smoothstep(0.02, 0.05, x));
		float saddle = smoothstep(0.045, 0.060, x) * (1.0 - smoothstep(0.185, 0.205, x + 0.05 * u)) * (1.0 - smoothstep(0.60, 0.74, u));
		c = mix(c, red, saddle);
		c = mix(c, white, smoothstep(0.205, 0.215, x) * (1.0 - smoothstep(0.235, 0.255, x)) * (1.0 - smoothstep(0.5, 0.6, u)));
		// A broad band around the middle of the tail and one before the fan, white between them
		c = mix(c, red, smoothstep(0.455, 0.470, x) * (1.0 - smoothstep(0.615, 0.630, x)));
		c = mix(c, white, smoothstep(0.615, 0.630, x) * (1.0 - smoothstep(0.715, 0.730, x)));
		c = mix(c, red, smoothstep(0.715, 0.730, x));
		// Violet where the legs join
		return mix(c, violet, smoothstep(0.58, 0.74, u + 0.10 * smoothstep(0.15, 0.30, x)) * (1.0 - smoothstep(0.30, 0.36, x)) * smoothstep(0.08, 0.18, x));
	}
	if (part == 15) {
		// The arms: a clear violet root, then red and white in turn; white tips of the fingers
		float x = along + rag * 1.6;
		float r = smoothstep(0.170, 0.185, x) * (1.0 - smoothstep(0.262, 0.277, x));
		r = max(r, smoothstep(0.375, 0.390, x) * (1.0 - smoothstep(0.505, 0.520, x)));
		r = max(r, smoothstep(0.640, 0.655, x) * (1.0 - smoothstep(0.735, 0.750, x)));
		r = max(r, smoothstep(0.825, 0.840, x) * (1.0 - smoothstep(0.915, 0.935, x)));
		vec3 root = mix(violet, vec3(0.34, 0.29, 0.40), smoothstep(0.02, 0.09, along));
		return mix(mix(root, white, smoothstep(0.15, 0.18, x)), red, r);
	}
	if (part == 12 || part == 13) {
		// Red fan with white ends
		return mix(red, white, smoothstep(0.60, 0.66, along + rag * 3.0));
	}
	if (part == 1 || part == 5 || part == 4) {
		return mix(white, cream, 0.2);
	}
	if (part == 3) {
		return mix(red, white, 0.35);
	}
	if (part == 6 || part == 7) {
		return vec3(0.88, 0.88, 0.87);
	}
	if (part == 11) {
		return mix(cream, white, 0.4);
	}
	// Clear, bluish white legs, violet at the root
	return mix(violet, vec3(0.56, 0.58, 0.68), smoothstep(0.02, 0.20, along));
}

// Tiger pistol shrimp: rust brown with wavy cream marks across, dark hands with pale, orange-tinged fingers,
// legs ringed in violet and cream, and red antennae.
vec3 tiger_coat(int part, vec2 uv, float along, vec3 lp) {
	float s = uv.x;
	float u = abs(uv.y);
	vec3 cream = vec3(0.74, 0.66, 0.50);
	vec3 rust = mix(vec3(0.20, 0.050, 0.014), vec3(0.34, 0.105, 0.032), noise3(lp * 34.0));
	vec3 dark = vec3(0.060, 0.022, 0.018);
	if (part == 0) {
		// Marks across the body, broken up along the sides
		float wob = noise3(vec3(s * 13.0, uv.y * 3.6, seed * 40.0)) - 0.5;
		float beat = s < 0.36 ? 13.0 : 12.5;
		float k = abs(fract(s * beat + 1.7 * wob + 0.25 * u) - 0.5) * 2.0;
		float broken = noise3(vec3(s * 24.0 + 9.0, uv.y * 7.0, seed * 23.0));
		float gap = 1.3 * max(0.60 - broken, 0.0);
		float mark = 1.0 - smoothstep(0.27, 0.36, k + gap);
		float edge = 1.0 - smoothstep(0.36, 0.62, k + gap);
		vec3 c = mix(rust, dark, 0.55 * edge * (1.0 - mark));
		c = mix(c, cream, mark);
		// The shells of the tail end in a thin dark line
		c = mix(c, dark, 0.55 * smoothstep(0.93, 0.98, along) * step(0.37, s));
		return mix(c, cream * 0.9, smoothstep(0.82, 0.98, u) * 0.6);
	}
	if (part == 15) {
		float n = noise3(lp * 19.0 + seed * 11.0);
		vec3 hand = mix(dark, vec3(0.17, 0.060, 0.032), noise3(lp * 40.0));
		vec3 c = mix(rust, cream, smoothstep(0.50, 0.58, n));
		if (along > 0.60) {
			// White blotches at the wrist and before the fingers
			float t = (along - 0.60) / 0.40;
			float pale = smoothstep(0.62, 0.68, n + 0.30 * (1.0 - smoothstep(0.0, 0.14, t)));
			pale = max(pale, smoothstep(0.62, 0.68, t + 0.30 * (n - 0.5)));
			c = mix(hand, vec3(0.82, 0.78, 0.72), pale);
			float warm = smoothstep(0.62, 0.70, t) * (1.0 - smoothstep(0.76, 0.88, t));
			c = mix(c, vec3(0.78, 0.30, 0.10), 0.55 * warm);
		}
		return c;
	}
	if (part == 6 || part == 7) {
		return mix(vec3(0.42, 0.040, 0.018), vec3(0.62, 0.110, 0.045), noise3(vec3(along * 60.0)));
	}
	if (part == 8 || part == 9 || part == 10) {
		float ring = smoothstep(0.42, 0.50, abs(fract(along * 4.5 + 0.2) - 0.5) * 2.0);
		return mix(vec3(0.66, 0.62, 0.34), vec3(0.13, 0.055, 0.17), ring);
	}
	if (part == 12 || part == 13) {
		float spot = smoothstep(0.50, 0.58, noise3(lp * 55.0 + seed * 9.0));
		vec3 c = mix(rust, cream, spot);
		return mix(c, dark, smoothstep(0.80, 0.90, along) * 0.7);
	}
	if (part == 3 || part == 1) {
		return mix(rust, cream, 0.35);
	}
	if (part == 11) {
		return mix(cream, rust, 0.3);
	}
	return mix(cream, rust, smoothstep(0.35, 0.65, noise3(lp * 60.0)));
}

vec3 coat(int part, vec2 uv, vec2 uv2, out float rough, out float sss) {
	float along = uv2.y;
	float s = uv.x;
	float u = abs(uv.y);
	vec3 lp = v_local;
	float speck = noise3(lp * 260.0);
	rough = 0.30;
	sss = 0.0;
	if (part == 2) {
		// Dark eyes with a faint sheen of facets
		rough = 0.12;
		sss = 0.0;
		vec3 iris = species == 2 ? vec3(0.020, 0.022, 0.020) : vec3(0.026, 0.013, 0.010);
		if (species == 3) {
			// Reddish, with a pale ring around the dark middle
			vec3 eye = mix(vec3(0.16, 0.035, 0.025), vec3(0.62, 0.40, 0.30), line(along - 0.62, 0.07));
			return mix(eye, vec3(0.004), smoothstep(0.70, 0.76, along));
		}
		if (species == 4) {
			// Pale, with a small dark middle
			return mix(vec3(0.46, 0.34, 0.22), vec3(0.01), smoothstep(0.78, 0.86, along));
		}
		return mix(iris * 2.6, vec3(0.004), smoothstep(0.35, 0.8, along));
	}
	if (part == 14) {
		sss = 0.15;
		vec3 fresh = species == 2 ? vec3(0.13, 0.34, 0.05) : vec3(0.30, 0.42, 0.12);
		if (species == 1) {
			fresh = vec3(0.24, 0.20, 0.06);
		} else if (species == 3) {
			fresh = vec3(0.10, 0.34, 0.26);
		}
		return mix(fresh, vec3(0.42, 0.40, 0.33), smoothstep(0.6, 1.0, ripe));
	}
	if (species == 4) {
		rough = 0.34;
		return tiger_coat(part, uv, along, lp);
	}
	if (species == 3) {
		rough = 0.38;
		return banded_coat(part, uv, along, lp);
	}
	if (species == 0) {
		vec3 white = vec3(0.86, 0.84, 0.78);
		vec3 red = mix(vec3(0.52, 0.010, 0.006), vec3(0.36, 0.005, 0.005), speck);
		vec3 amber = mix(vec3(0.60, 0.27, 0.055), vec3(0.72, 0.42, 0.13), noise3(lp * 40.0));
		vec3 limb = mix(vec3(0.58, 0.24, 0.045), vec3(0.70, 0.38, 0.12), along);
		if (part == 0) {
			float rag = 0.05 * (noise3(vec3(s * 60.0, side_of(uv.y), seed * 50.0)) - 0.5);
			// Paler towards the belly, a thin red veil below the band
			vec3 c = mix(amber, vec3(0.74, 0.52, 0.26), smoothstep(0.55, 0.95, u));
			float band = 1.0 - smoothstep(0.40, 0.44, u + rag * 0.5 + 0.06 * smoothstep(0.75, 0.84, s));
			// The joints of the plates shine through a little paler
			c = mix(c, red * mix(1.0, 1.25, step(0.94, along) * step(0.32, s)), band);
			float w = mix(0.055, 0.075, smoothstep(0.05, 0.4, s));
			return mix(c, white, line(u + rag * 0.25, w));
		}
		if (part == 1) {
			return mix(red, white, smoothstep(0.55, 0.75, 1.0 - abs(v_local_normal.x)));
		}
		if (part == 3) {
			return mix(amber, red, 0.35);
		}
		if (part == 4) {
			return red;
		}
		if (part == 5) {
			return mix(vec3(0.66, 0.40, 0.15), vec3(0.80, 0.68, 0.46), along);
		}
		if (part == 6) {
			return white;
		}
		if (part == 7) {
			return mix(red, white, smoothstep(0.035, 0.055, along));
		}
		if (part == 12) {
			// Red with a white middle that runs on from the stripe
			return mix(red, white, 1.0 - smoothstep(0.30, 0.42, along));
		}
		if (part == 13) {
			float tip = smoothstep(0.76, 0.80, along + 0.05 * (noise3(lp * 90.0) - 0.5));
			return mix(red, white, tip);
		}
		if (part == 10) {
			return mix(limb, vec3(0.80, 0.62, 0.38), 0.6);
		}
		if (part == 11) {
			return vec3(0.70, 0.44, 0.18);
		}
		return limb;
	}
	if (species == 1) {
		vec3 white = vec3(0.88, 0.86, 0.84);
		vec3 red = mix(vec3(0.46, 0.0035, 0.004), vec3(0.30, 0.002, 0.004), noise3(lp * 55.0));
		red *= mix(0.88, 1.12, speck);
		if (part == 0) {
			// Round white dots on the carapace alone
			const vec2 dots[8] = {vec2(0.055, 0.30), vec2(0.115, 0.13), vec2(0.150, 0.42),
				vec2(0.190, 0.22), vec2(0.225, 0.52), vec2(0.265, 0.14), vec2(0.285, 0.36),
				vec2(0.105, 0.60)};
			float spot = 0.0;
			for (int i = 0; i < 8; i++) {
				vec2 own = vec2(hash31(vec3(float(i), seed * 90.0, side_of(uv.y))), hash31(vec3(seed * 70.0, float(i), side_of(uv.y))));
				vec2 at = dots[i] + (own - 0.5) * vec2(0.020, 0.06);
				float r = mix(0.0070, 0.0105, own.x);
				float d = length((vec2(s, u) - at) * vec2(1.0, 0.27));
				spot = max(spot, 1.0 - smoothstep(r * 0.8, r, d));
			}
			return mix(red, white, spot);
		}
		if (part == 6 || part == 7) {
			return mix(red, white, smoothstep(0.02, 0.035, along - (part == 7 ? 0.03 : 0.0)));
		}
		if (part == 9) {
			// White socks
			return mix(red, white, smoothstep(0.50, 0.53, along));
		}
		return red;
	}
	vec3 red = mix(vec3(0.50, 0.035, 0.018), vec3(0.62, 0.075, 0.035), speck);
	// Clear flesh: milky, a bit warm, with the dark gut behind the eyes
	vec3 clear = mix(vec3(0.36, 0.285, 0.23), vec3(0.54, 0.44, 0.37), noise3(lp * 28.0));
	if (part == 0) {
		float gut = smoothstep(0.085, 0.02, length((vec2(s, u) - vec2(0.185, 0.30)) * vec2(1.0, 0.22)));
		vec3 c = mix(clear, vec3(0.16, 0.13, 0.09), 0.55 * gut);
		return mix(c, red, peppermint(s, u, side_of(uv.y)));
	}
	if (part == 12 || part == 13 || part == 5) {
		// Red bands along the fan
		float a = part == 12 ? 0.0 : uv.y;
		return mix(clear, red, max(line(a - 0.45, 0.16), line(a + 0.45, 0.16)) * 0.9);
	}
	if (part == 8 || part == 9 || part == 10) {
		float ring = smoothstep(0.35, 0.6, noise3(vec3(along * 16.0, uv.x * 9.0, seed * 30.0)));
		return mix(clear, red, 0.35 + 0.55 * ring);
	}
	if (part == 6 || part == 7) {
		return mix(red, vec3(0.62, 0.22, 0.11), along);
	}
	if (part == 11) {
		return mix(clear, red, 0.25);
	}
	return mix(clear, red, 0.6);
}

void fragment() {
	int part = int(UV2.x + 0.5);
	float rough;
	float sss;
	vec3 col = coat(part, UV, UV2, rough, sss);
	// Cooked by death: opaque, washed-out pink
	col = mix(col, mix(vec3(0.62, 0.36, 0.28), col, 0.35), dead);
	// Little light below the body and between the legs
	float ao = part == 0 ? mix(1.0, 0.55, smoothstep(0.62, 1.0, abs(UV.y))) : 1.0;
	if (part >= 8 && part <= 11) {
		ao = mix(0.70, 1.0, smoothstep(0.0, 0.4, UV2.y));
	}
	if (part == 0) {
		// The edge of each plate shades the next one
		ao *= mix(0.72, 1.0, smoothstep(0.0, 0.10, UV2.y + step(UV.x, 0.318)));
	}
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	float bump_h = part == 2 ? 0.0 : noise3(v_local * 120.0) + 0.4 * noise3(v_local * 330.0);
	if (part == 6 || part == 7) {
		bump_h = 0.0;
	}
	// Too fine to be seen from afar, where it would only glitter
	bump_h *= 1.0 - smoothstep(0.15, 0.6, length(fwidth(v_local)) * 120.0);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(bump_h) + cross(wn, dpdx) * dFdy(bump_h);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00003, vec3(-0.25), vec3(0.25));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
	float rim = 1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0);
#ifdef SHED
	// Clear shell, seen best at its edges, with a breath of its colours
	if (part == 14) {
		discard;
	}
	col = mix(vec3(0.62, 0.55, 0.47), col, 0.35);
	ALPHA = clamp(0.13 + 0.65 * pow(rim, 2.5) + 0.10 * col.r, 0.0, 0.75);
	rough = 0.22;
	sss = 0.0;
#endif
	ALBEDO = mix(col * ao, vec3(0.015, 0.065, 0.13), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	SSS_STRENGTH = sss;
	EMISSION = col * ao * 0.02 * light_intensity;
}
