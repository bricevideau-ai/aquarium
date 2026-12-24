// Mushroom corals (reef_procgen::mushroom): one fleshy disc on a short column, covered with stubs of
// tentacles. The disc draws together into a cup when `ease` falls, and its rim gives in the current.
// Skin: UV = (part, place along it), UV2 = (angle / turn, how near a mouth is). Tentacle, in mm and
// pointing to +Y: UV = (0, place along it), UV2.y = height of a side knob on the finger, or 0.
// INSTANCE_CUSTOM = (random, place on the disc 0..1, size, random).
//
// A species defines WARTS, FINGERS or BEADS, and FLUTTER (how much its rim gives), and may define
// RIDGES (radial ridges on the disc).
#define OWN_VERTEX
#include "res://shaders/mat_coral.gdshaderinc"

// Radius of the open disc (m)
instance uniform float disc = 0.025;
// `tone` is the colour of the tentacles, these are those of the middle, the rim and the bare skin
instance uniform vec3 centre_tone : source_color = vec3(0.2, 0.4, 0.4);
instance uniform vec3 rim_tone : source_color = vec3(0.5, 0.3, 0.5);
instance uniform vec3 skin_tone : source_color = vec3(0.2, 0.2, 0.1);
// What its proteins give off (red, green, blue)
instance uniform vec3 proteins = vec3(0.0, 0.3, 0.1);

varying float v_lip;

// Where a point of the open disc is now
vec3 moved(vec3 p, vec3 u) {
	vec3 axis = normalize(stem);
	vec3 top = anchor + stem;
	vec3 q = p - top;
	float h = dot(q, axis);
	vec3 rad = q - h * axis;
	float r = length(rad);
	if (r < 1e-6) {
		return p;
	}
	vec3 out_way = rad / r;
	float x = r / disc;
	// The part over the column stays
	float far = smoothstep(0.34, 1.05, x);
	float shut = 1.0 - ease;
	r *= 1.0 - 0.52 * shut * far;
	h += disc * 0.55 * shut * far;
	// The rim yields to the current, and waves run along it
	float speed = length(u);
	float give = FLUTTER * speed / (speed + 0.05) * far * ease;
	float along = dot(out_way, u) / max(speed, 1e-4);
	float wave = noise3(p * 55.0 + vec3(0.0, sway_clock * 0.55, 0.0)) - 0.5;
	h += disc * give * (0.55 * along + 0.9 * wave);
	return top + h * axis + r * out_way;
}

void vertex() {
	vec3 top = anchor + stem;
	vec3 u = current_at(top + normalize(stem) * 0.006, 1.0);
	vec3 w;
	vec3 n;
	v_open = ease;
	v_lip = 0.0;
	if (UV.x > 3.5) {
		w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
		n = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
		v_seat = vec4(0.5, UV.y, 1.0, 0.5);
		v_lip = UV2.y;
		if (UV.x > 4.5) {
			// Two short ways along the skin turn with it
			vec3 a = normalize(cross(n, abs(n.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
			vec3 b = cross(n, a);
			vec3 at = moved(w, u);
			n = normalize(cross(moved(w + a * 0.001, u) - at, moved(w + b * 0.001, u) - at));
			w = at;
		}
	} else {
		v_seat = INSTANCE_CUSTOM;
		vec3 seat = MODEL_MATRIX[3].xyz;
		float mm = length(MODEL_MATRIX[1].xyz);
		vec3 a = MODEL_MATRIX[0].xyz / mm;
		vec3 b = MODEL_MATRIX[2].xyz / mm;
		vec3 at = moved(seat, u);
		vec3 a2 = normalize(moved(seat + a * 0.001, u) - at);
		vec3 up = normalize(cross(normalize(moved(seat + b * 0.001, u) - at), a2));
		vec3 b2 = cross(a2, up);
		vec3 q = VERTEX;
		vec3 m = NORMAL;
#ifdef FINGERS
		// Knobs only on some; no two equally long, and shorter when it is shut or at the rim
		if (UV2.y > 0.0 && fract(v_seat.x * 13.7) > 0.45) {
			q = vec3(0.0, UV2.y, 0.0);
		}
		q.y *= (0.60 + 0.70 * v_seat.w) * mix(0.45, 1.0, ease) * (v_seat.y > 0.98 ? 0.62 : 1.0);
		q.xz *= v_seat.y > 0.98 ? 0.72 : 1.0;
#endif
#ifdef BEADS
		// Those at the rim are longer and slimmer
		if (v_seat.y > 0.985) {
			q *= vec3(0.62, 1.45, 0.62);
		}
		q.y *= mix(0.8, 1.0, ease);
#endif
#ifdef WARTS
		q *= mix(1.0, 0.55, smoothstep(0.55, 1.0, v_seat.y));
#endif
		w = at + mm * (a2 * q.x + up * q.y + b2 * q.z);
		n = normalize(a2 * m.x + up * m.y + b2 * m.z);
#ifndef WARTS
		// It curls a little its own way and leans with the current
		float high = max(q.y, 0.0);
		float curl = TAU * v_seat.x;
		vec3 aside = a2 * cos(curl) + b2 * sin(curl);
		vec3 across = u - up * dot(u, up);
		float speed = length(u);
		vec3 drift = across / (speed + 0.06);
		float beat = sway_clock * (1.6 + 0.8 * v_seat.w) + TAU * v_seat.x + 30.0 * dot(seat, vec3(1.0, 0.3, 0.7));
		vec3 push = aside * (0.26 + 0.05 * sin(beat)) + drift * (0.55 + 0.18 * sin(0.8 * beat));
#ifdef BEADS
		push *= 0.35;
#endif
		w += mm * push * high * high * 0.24;
		n = normalize(n - up * dot(push, n) * high * 0.40);
#endif
	}
	v_world_pos = w;
	if (section_removed(anchor)) {
		w = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(w, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 brown = vec3(0.13, 0.085, 0.040);
	vec3 lp = v_world_pos * 1000.0;
	vec3 col;
	float thin = 0.35;
	float bump = 0.0;
	float bump_mm = 0.0;
	float ao = 1.0;
	float rough = 0.42;
	float glow = 1.0;
	if (part == 4) {
		// Column: smooth, paler than the disc
		col = mix(mix(skin_tone, tone, 0.25), vec3(0.34, 0.26, 0.22), 0.45) * (0.85 + 0.3 * noise3(lp * 0.8));
		ao = mix(0.75, 0.45, UV.y);
		glow = 0.1;
	} else if (part == 6) {
		col = mix(skin_tone, vec3(0.30, 0.23, 0.20), 0.45) * (0.85 + 0.25 * noise3(lp * 0.8));
		// Ribs where the walls inside meet the skin
		col *= 0.92 + 0.08 * sin(UV2.x * TAU * 48.0);
		ao = mix(0.45, 0.85, UV.y);
		glow = 0.15;
		thin = 0.5;
	} else {
		bool stub = part < 4;
		float f = stub ? v_seat.y : UV.y;
		float patchy = noise3(lp * 0.16) - 0.5;
		vec3 base = mix(centre_tone, tone, smoothstep(0.12, 0.50, f + 0.22 * patchy));
		base = mix(base, rim_tone, smoothstep(0.93, 1.0, f + 0.04 * patchy));
		if (stub) {
			// Each has its own share of algae and pigment
			col = mix(base, vec3(dot(base, vec3(0.35, 0.50, 0.15))), 0.28 * fract(v_seat.x * 31.7));
			col *= 0.70 + 0.50 * v_seat.w;
#ifdef BEADS
			// Glassy skin over the algae inside: pale at the edge, where one looks through skin alone
			col = mix(col * 0.45, col, smoothstep(0.05, 0.45, UV.y));
			float edge = 1.0 - abs(dot(normalize(NORMAL), VIEW));
			float freckles = noise3(lp * 5.0);
			col = mix(col * (0.62 + 0.5 * freckles), col * 1.25 + vec3(0.03, 0.035, 0.03), smoothstep(0.35, 0.95, edge));
			col = mix(col, col * 1.2 + 0.03, smoothstep(0.80, 1.0, UV.y));
			ao = mix(0.35, 1.0, smoothstep(0.0, 0.55, UV.y));
			rough = 0.27;
			thin = 0.6;
#endif
#ifdef FINGERS
			col = mix(mix(skin_tone, col, 0.45), col, smoothstep(0.0, 0.5, UV.y));
			col = mix(col, col * 1.35 + 0.02, smoothstep(0.80, 1.0, UV.y));
			ao = mix(0.40, 1.0, smoothstep(0.0, 0.8, UV.y));
			thin = 0.6;
			glow = 0.45;
#endif
#ifdef WARTS
			col = mix(col, rim_tone, 0.35 * smoothstep(0.4, 1.0, UV.y));
			ao = mix(0.75, 1.0, UV.y);
#endif
		} else {
#ifdef WARTS
			// Blotches, as the algae lie thicker or thinner
			col = mix(base, base * vec3(0.55, 0.50, 0.55), smoothstep(0.35, 0.75, noise3(lp * 0.22) * 0.7 + noise3(lp * 0.8) * 0.3));
			rough = 0.50;
#else
			col = skin_tone * (0.60 + 0.5 * noise3(lp * 0.5) + 0.3 * noise3(lp * 1.7));
			ao = 0.62;
			rough = 0.62;
#endif
#ifdef RIDGES
			// Ridges run from the mouth to the rim, more of them the farther out
			float a = UV2.x * TAU;
			float few = 0.5 + 0.5 * cos(a * 36.0 + 1.5 * patchy);
			float many = 0.5 + 0.5 * cos(a * 72.0 + 1.5 * patchy);
			float ridge = mix(few, many, smoothstep(0.40, 0.60, f)) * smoothstep(0.08, 0.25, f);
			float grain = noise3(lp * 1.9);
			bump = ridge + 0.6 * grain;
			bump_mm = 0.22;
			col *= 0.82 + 0.22 * ridge + 0.14 * grain;
			col = mix(col, rim_tone, 0.7 * smoothstep(0.955, 0.99, f));
#else
			bump = noise3(lp * 1.4);
			bump_mm = 0.12;
#endif
			// The mouth stands on a small cone
			float lip = smoothstep(0.25, 0.60, v_lip);
			vec3 mouth = mix(centre_tone * 1.5 + 0.03, centre_tone * 0.25, smoothstep(0.90, 0.985, v_lip));
			col = mix(col, mouth, lip);
			ao = mix(ao, 0.95, lip);
			glow = mix(1.0, 1.4, lip);
		}
		// Its algae shade the colours
		col = mix(col, col * 0.55 + brown * 0.5, 0.45 * algae);
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.76, 0.76, 0.72), 0.75 * bleached);
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (bump_mm > 0.0) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * bump_mm * 0.001;
			nrm = normalize(nrm - clamp(g, vec3(-0.45), vec3(0.45)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = rough;
	SPECULAR = 0.40;
	BACKLIGHT = thin * col * 1.6;
	v_glow = glow * ao * proteins + algae * vec3(0.018, 0.0, 0.0004);
	EMISSION = col * ao * 0.02 * light_intensity;
}
