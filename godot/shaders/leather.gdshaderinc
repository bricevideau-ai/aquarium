// Leather corals (reef_procgen::leather): one thick skin, bare on the stalk, elsewhere set with polyps
// that rise on slender bodies and draw in as `ease` falls, until only low warts are left.
// Skin: UV = (4, height 0..1), UV2 = (whether polyps stand there, light between the lobes).
// Polyp: UV = (0 body, 1 disc, 2 arm; place along it), UV2 = (angle / turn, place across the arm
// -1..1). INSTANCE_CUSTOM = (random, light, size, random).
//
// A species defines the size of an open polyp in mm: BODY_MM, BODY_R, DISC_R, ARM_MM, ARM_HALF (half
// the width of an arm with its side branches), ARM_SPREAD (angle from the axis at root and tip), ARM_LIGHT (how much paler arms are than the body), and
// WART_MM (radius and height of a polyp drawn in), WART_TINT (how much of its colour shows then),
// SHUT_PALE (how much paler the skin gets then); POLYP_LEAN and STALK_LEAN as in mat_coral.gdshaderinc.
#define OWN_POLYP
// How dark the smallest polyps are, that stay shut, on the skin between the others
#ifndef SMALL_POLYPS
#define SMALL_POLYPS 0.08
#endif

instance uniform vec3 polyp_tone : source_color = vec3(0.7, 0.6, 0.35);
instance uniform vec3 proteins = vec3(0.0, 0.05, 0.01);
// Radius of the crown (m)
instance uniform float disc = 0.035;

// How far out from the middle of the crown a point is, 0..1, and the way there (m)
float from_middle(vec3 p, vec3 root, vec3 axis, out vec3 aside) {
	vec3 up = normalize(axis);
	aside = p - root - up * dot(p - root, up);
	return length(aside) / disc;
}

// A cap opens from the rim inwards
float opens_at(vec3 p, vec3 root, vec3 axis) {
	vec3 aside;
	return 0.55 * (1.0 - smoothstep(0.15, 0.80, from_middle(p, root, axis, aside)));
}

// Open, a colony is pumped full of water; as it shuts, it lets it out. How far the skin at `p`, that faces `n`,
// has drawn in (m) when it is `out_by` open. Shut, all lengths are `shut.x` of those when open. Lobes and fingers
// get shorter more than thinner: the skin keeps `shut.y` m of what their radius would lose. The foot stays.
vec3 deflated(vec3 p, vec3 n, vec3 root, vec3 axis, float out_by, vec2 shut) {
	float by = 1.0 - out_by * (1.6 - 0.6 * out_by);
	float high = max(length(axis), 1e-4);
	float h = dot(p - root, axis) / high;
	float held = smoothstep(0.0, 0.25, h / high);
	return by * held * (n * shut.y - (1.0 - shut.x) * (p - root));
}

// The rim of a cap rolls under as well
vec3 rolled_in(vec3 p, vec3 root, vec3 axis, float out_by) {
	float shut = 1.0 - smoothstep(0.0, 0.7, out_by);
	vec3 aside;
	float far = smoothstep(0.35, 1.0, from_middle(p, root, axis, aside));
	return shut * far * (-aside * 0.10 - normalize(axis) * disc * 0.10 * far);
}

void own_polyp(vec2 uv, vec2 uv2, vec4 seat, float open, float clock, inout vec3 at, inout vec3 n) {
	float out_by = smoothstep(0.02, 0.85, open);
	// Drawn in, a low wart is left. It comes out as a blunt tube, and only then unfolds its arms
	float wart = 1.0 - smoothstep(0.0, 0.22, open);
	float body = mix(BODY_MM * out_by, WART_MM.y, wart);
	float arms = smoothstep(0.70, 0.98, open);
	float a = uv2.x * TAU;
	vec3 radial = vec3(cos(a), 0.0, sin(a));
	if (uv.x < 0.5) {
		float s = uv.y;
		float r = BODY_R * (1.0 + 0.35 * (1.0 - s) * (1.0 - s)) + (DISC_R - BODY_R) * arms * smoothstep(0.72, 1.0, s);
		r = mix(r, WART_MM.x * sqrt(1.0 - 0.92 * s * s), wart);
		n = normalize(vec3(n.x, 0.15 + 1.6 * wart * s, n.z));
		at = vec3(at.x * r, s * body, at.z * r);
	} else if (uv.x < 1.5) {
		float r = mix(mix(BODY_R, DISC_R, arms), 0.30 * WART_MM.x, wart);
		at = vec3(at.x * r, body + 0.25 * uv.y * r, at.z * r);
	} else {
		float s = uv.y;
		float own = fract(sin(dot(vec2(uv2.x * 8.0, seat.x * 53.0), vec2(12.9898, 78.233))) * 43758.5);
		float t0 = mix(0.0, ARM_SPREAD.x + 0.25 * (own - 0.5), arms);
		float t1 = mix(-0.5, ARM_SPREAD.y + 0.50 * (own - 0.5), arms);
		float k = t1 - t0;
		k = abs(k) < 0.02 ? 0.02 : k;
		float ts = t0 + k * s;
		float len = ARM_MM * mix(0.22 * (1.0 - wart), 1.0, arms) * (0.88 + 0.24 * own);
		vec2 arc = vec2(cos(t0) - cos(ts), sin(ts) - sin(t0)) / k;
		vec3 side = vec3(-radial.z, 0.0, radial.x);
		vec3 up = vec3(0.0, sin(ts), 0.0) - radial * cos(ts);
		// Widest in the middle; shut, it folds
		float half_w = ARM_HALF * (0.36 + 0.64 * sin(PI * min(0.16 + 0.80 * s, 1.0))) * mix(0.45 * (1.0 - wart), 1.0, arms);
		at = vec3(0.0, body, 0.0) + radial * (0.80 * mix(BODY_R, DISC_R, arms) + len * arc.x) + vec3(0.0, len * arc.y, 0.0)
			+ side * uv2.y * half_w + up * 0.18 * half_w * uv2.y * uv2.y;
		n = normalize(up + 0.35 * uv2.y * side);
	}
}

// Fingers and limbs bend each in the water around it, besides leaning together with the stalk: by up to
// `give.x` radians, 63% of it when that water is `u` = `give.y` m/s faster than at the crown. The end of the
// stalk, which stays, is `rise` radii of the crown below the top.
vec3 limbs_swing(vec3 p, vec3 u, vec3 root, vec3 up_to_top, float rise, vec2 give) {
	float high = max(length(up_to_top), 1e-4);
	vec3 axis = up_to_top / high;
	vec3 out_from = p - root - axis * max(high - rise * disc, 0.0);
	float far = max(length(out_from) - 0.25 * disc, 0.0);
	// Bent across its length, it gets no longer
	vec3 along = out_from / max(length(out_from), 1e-4);
	u -= along * dot(u, along);
	float speed = max(length(u), 1e-5);
	float a = give.x * (1.0 - exp(-speed / give.y)) * smoothstep(0.0, 1.0 * disc, far);
	return u / speed * far * sin(a) - along * far * (1.0 - cos(a));
}

#include "res://shaders/mat_coral.gdshaderinc"

// Distance to the nearest point strewn one to a cell
float strewn(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	float best = 8.0;
	for (int k = 0; k < 27; k++) {
		vec3 g = vec3(float(k % 3), float((k / 3) % 3), float(k / 9)) - 1.0;
		vec3 c = i + g;
		vec3 d = g + 0.15 + 0.7 * vec3(hash31(c), hash31(c + 17.3), hash31(c + 41.9)) - f;
		best = min(best, dot(d, d));
	}
	return sqrt(best);
}

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 col;
	float ao = 1.0;
	float thin = 0.12;
	float rough = 0.55;
	float glow = 0.0;
	float bump = 0.0;
	vec3 lp = v_world_pos * 1000.0;
	float near = 1.0 - smoothstep(0.12, 0.45, fwidth(lp.x) + fwidth(lp.y) + fwidth(lp.z));
	float shut = 1.0 - smoothstep(0.0, 0.7, ease);
	if (part == 4) {
		float bears = smoothstep(0.35, 0.65, UV2.x);
		float mottled = noise3(lp * 0.22);
		vec3 flesh = tone * mix(0.88, 1.10, mottled);
		// Bare flesh holds few algae and is paler
		vec3 stalk = mix(tone, vec3(0.44, 0.34, 0.23), 0.50) * mix(0.90, 1.06, noise3(lp * 0.4));
		stalk = mix(stalk, flesh, 0.75 * smoothstep(0.45, 0.85, UV.y));
		col = mix(stalk, flesh, bears);
		// Fine creases round the stalk, and grains of needles everywhere
		vec3 up = normalize(stem);
		float along = dot(lp - anchor * 1000.0, up);
		float crease = noise3(vec3(along * 1.1, 0.0, 0.0) + 0.16 * lp) + 0.5 * noise3(vec3(along * 2.7) + 0.35 * lp);
		bump = mix(0.9 * crease, 0.0, bears) + 0.35 * noise3(lp * 2.2) + 0.15 * noise3(lp * 5.0);
		if (near > 0.0) {
			// Between the large polyps small ones that never unfold arms, as dots
			float dots = 1.0 - smoothstep(0.10, 0.26, strewn(lp / 0.75));
			bump += bears * near * 0.30 * dots;
			col *= 1.0 - bears * near * SMALL_POLYPS * dots;
		}
		ao = mix(0.30, 1.0, UV2.y);
		// Under the lawn
		ao *= mix(1.0, UNDER_LAWN, bears * smoothstep(0.2, 0.9, ease));
		glow = 0.25 * bears;
		// Drawn together, the needles in it lie closer: it is paler, with a dull waxy sheen
		rough = mix(0.58, 0.46, shut * bears);
		col = mix(col, vec3(0.80, 0.72, 0.56), SHUT_PALE * shut * bears);
	} else {
		float lit = mix(0.45, 1.0, clamp(v_seat.y, 0.0, 1.0));
		vec3 own = polyp_tone * (0.86 + 0.28 * v_seat.w);
		if (part == 0) {
			// Clear flesh, coloured by the skin below and the disc above
			float wart = 1.0 - smoothstep(0.0, 0.25, v_open);
			vec3 flesh = mix(tone, vec3(0.80, 0.72, 0.56), SHUT_PALE * shut);
			col = mix(flesh, own, smoothstep(0.0, 0.35, UV.y));
			// The tip is light while the arms are folded
			col = mix(col, vec3(0.86, 0.80, 0.62), 0.75 * smoothstep(0.86, 0.97, UV.y) * (1.0 - smoothstep(0.75, 0.95, v_open)));
			col = mix(col, mix(flesh, own * 0.6, WART_TINT * smoothstep(0.2, 0.9, UV.y)), wart);
			ao = lit * mix(mix(0.40, 0.95, smoothstep(0.0, 0.8, UV.y)), 0.95, wart);
			thin = 0.55;
			glow = 0.35 * UV.y;
		} else if (part == 1) {
			float mouth = smoothstep(0.55, 0.85, UV.y);
			col = mix(own * 0.92, own * 0.45, mouth);
			// While the arms are folded over it, it is their light tips
			vec3 flesh = mix(mix(tone, vec3(0.80, 0.72, 0.56), SHUT_PALE * shut), own * 0.5, WART_TINT);
			col = mix(mix(flesh, vec3(0.86, 0.80, 0.62), smoothstep(0.05, 0.4, v_open)), col, smoothstep(0.75, 0.95, v_open));
			ao = lit;
			thin = 0.4;
			glow = 0.8;
		} else {
			// Side branches, as the teeth of a comb; seen from afar the blade is whole but narrower
			float teeth = UV.y * TEETH + 0.55 * abs(UV2.y);
			float fine = fwidth(teeth);
			float cut = abs(fract(teeth) - 0.5);
			if (fine >= 0.55 && abs(UV2.y) > 0.62) {
				discard;
			}
			if (fine < 0.55 && abs(UV2.y) > 0.26 && (cut > 0.29 || abs(UV2.y) > 0.80 + 0.20 * hash21(vec2(floor(teeth), UV2.x * 91.0)))) {
				discard;
			}
			col = mix(own * 0.86, mix(own, vec3(0.84, 0.76, 0.56), 0.14), smoothstep(0.1, 1.0, UV.y));
			col = mix(col, vec3(0.86, 0.82, 0.68), ARM_LIGHT * smoothstep(-0.1, 0.4, UV.y));
			col *= mix(1.0, 0.86, smoothstep(0.30, 0.18, abs(UV2.y)));
			col = mix(vec3(0.86, 0.80, 0.62), col, smoothstep(0.72, 0.95, v_open));
			ao = lit;
			thin = 0.65;
			glow = 1.0;
		}
		rough = 0.45;
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.82, 0.80, 0.74), 0.8 * bleached);
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (part == 4) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00020;
			nrm = normalize(nrm - clamp(g, vec3(-0.45), vec3(0.45)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.35;
	BACKLIGHT = thin * mix(vec3(1.0), vec3(1.0, 0.92, 0.62), algae);
	// The proteins (strengths assumed), over the deep red of the algae
	v_glow = glow * proteins + algae * vec3(0.018, 0.0, 0.0004);
	EMISSION = col * ao * 0.02 * light_intensity;
}
