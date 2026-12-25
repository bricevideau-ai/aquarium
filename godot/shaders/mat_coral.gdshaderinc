// What the mat corals share (reef_procgen::mat_coral, ::polyp): the skin of a stalk or crust and the
// polyps on it, which bend in the live current and may open and close their eight feathered arms.
// UV = (part, place along it); of a polyp (mm, mouth towards +Y) UV2 = (angle of the arm / turn,
// place along the pinnule), and arm vertices hold (sideways, along, up) from the middle of the arm.
// INSTANCE_CUSTOM = (random, height on the stalk, size, random).
//
// A species defines BODY_MM, TENTACLE_MM, DISC_MM (as its PolypShape), ARM_SPREAD (angle of an open
// arm from the axis of the polyp, at root and tip), POLYP_LEAN, ARM_LEAN (STRING_MM and SINKS if it RETRACTS), STALK_LEAN if it has
// stalks, PULSES if it beats (with ARM_SHUT, the angles of an arm of the closed bud), and RETRACTS if it draws its polyps in, and then writes its own fragment(), which sets v_glow.
// With OWN_POLYP it has polyps of another build: before including this it defines
// own_polyp(uv, uv2, seat, open, clock, at, n), which turns a vertex of the mesh (at, n) into one of the
// polyp (mm) as far open as `open`; of the above only BODY_MM and POLYP_LEAN are then needed.
// With PRESSED as well, own_polyp takes `walls` before `at`: planes between it and the polyps it
// touches, as (way out, distance from the foot in mm), that it must stay within.
// With OPENS_AT(p) polyps come out one after the other: it gives for the foot `p` of one how far (0..1) `ease`
// has to rise first; with ONE_BY_ONE as well, a half open colony has open polyps among shut ones. With DRAWN_IN(p, n) the skin itself moves as `ease` falls: how far, at `p` facing `n` (m).
// With LIMBS_GIVE(p, u) the limbs of a head move on their own: how far the point `p` of the skin is
// carried (m) where the water is `u` faster than above the head.
// UPRIGHT (m/s) turns polyps up, as a current as fast as that from below would. EDDIES and the three
// after it, further down, can be set too.
// With OWN_VERTEX it brings its own vertex() too and needs none of these (mushroom.gdshaderinc).
//
#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

instance uniform vec3 anchor;
// From the anchor to the crown (m)
instance uniform vec3 stem = vec3(0.0, 0.02, 0.0);
instance uniform vec3 tone : source_color = vec3(0.80, 0.72, 0.62);
// Symbiotic algae (1 = healthy), light left over by the neighbours
instance uniform vec2 health = vec2(1.0, 1.0);
// How far its polyps have come out (RETRACTS): 1 = long strings, ~0.35 = short stars, 0 = in the crust
instance uniform float ease = 1.0;
#ifdef PRESSED
// Planes halfway to the neighbours: (normal, distance from the origin (m)), the same for both
instance uniform vec4 wall0 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall1 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall2 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall3 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall4 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall5 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall6 = vec4(0.0, 0.0, 0.0, 1.0);
instance uniform vec4 wall7 = vec4(0.0, 0.0, 0.0, 1.0);
#endif
// Beats since the start
uniform float beat_clock = 0.0;
// Seconds since the start
uniform float sway_clock = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
global uniform float fluor_excitation;

varying vec3 v_world_pos;
varying vec4 v_seat;
varying float v_open;
varying vec2 v_disc;
varying float v_caustic;
#ifdef RETRACTS
// Height over the crust in the lawn of arms (mm)
varying float v_height;
#endif
// What the flesh gives off per unit of light that excites it; fragment() sets it
varying vec3 v_glow;

float hash21(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float hash31(vec3 p) {
	p = fract(p * 0.1031);
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
	               mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
	           mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
	               mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

// How open the tentacles are (0..1) at a point p (0..1) of the beat
float opened(float p) {
	p = fract(p);
	return p < 0.28 ? 1.0 - smoothstep(0.0, 0.28, p) : smoothstep(0.28, 0.71, p);
}

// Soft corals have no skeleton to speak of, so that they lie over in the slightest current, like
// tall grass in the wind: `STALK_LEAN`, `POLYP_LEAN` and `ARM_LEAN` say how far (radians) and at
// what speed (m/s) the stalk of a head, a polyp and an arm have gone 63% of the way.

// Eddies smaller than the live flow resolves, shed by the rock and the heads: up to this share of
// the current, a little wider than a head, and carried along by it, so that waves run through the
// stand, though never faster than `EDDY_SPEED`: water is slowed among the heads, and soft flesh
// follows it lazily. They are drawn, not solved.
#ifndef EDDIES
#define EDDIES 0.55
#endif
#ifndef EDDY_WAVE
#define EDDY_WAVE 0.07
#endif
#ifndef EDDY_LIFE
#define EDDY_LIFE 6.0
#endif
#ifndef EDDY_SPEED
#define EDDY_SPEED 0.035
#endif

vec3 current_at(vec3 at, float gusts) {
	if (water_motion_on < 0.5) {
		return vec3(0.0);
	}
	vec3 u = water_velocity_at(at).xyz;
	vec3 gust = vec3(0.0);
	float speed = length(u);
	vec3 drift = u * (EDDY_SPEED / (EDDY_SPEED + speed));
	// Two generations, one fading in while the other fades out: carried for ever, the pattern
	// would be sheared to nothing
	for (int i = 0; i < 2; i++) {
		float age = sway_clock / EDDY_LIFE + 0.5 * float(i);
		float born = floor(age) * 2.4 + 1.7 * float(i);
		age = fract(age);
		vec3 q = (at - drift * age * EDDY_LIFE) * TAU / EDDY_WAVE;
		vec3 g = sin(vec3(dot(q, vec3(0.81, 0.33, 0.48)), dot(q, vec3(-0.42, 0.37, 0.83)),
				dot(q, vec3(0.55, -0.25, -0.80))) + born * vec3(1.0, 2.3, 3.1));
		g += 0.6 * sin(vec3(dot(q, vec3(-0.63, 0.90, 1.21)), dot(q, vec3(1.32, 0.71, -0.55)),
				dot(q, vec3(0.92, 0.66, 1.17))) + born * vec3(2.9, 1.3, 0.7));
		gust += g * sin(PI * age) * sin(PI * age);
	}
	return u + 0.7 * EDDIES * gusts * speed * gust;
}

// What stands on `root` along `axis` (length 1) over `len` metres bends into the current `u`: an
// arc of the same length, beyond which it goes on straight. What was at height `y` above `root`
// is turned by the matrix returned, and `from` on the axis moves to `to`.
mat3 bend(vec3 root, vec3 axis, float len, float y, vec3 u, vec2 lean, out vec3 from, out vec3 to) {
	float on = clamp(y, 0.0, len);
	from = root + on * axis;
	to = from;
	float speed = length(u);
	vec3 across = u - axis * dot(u, axis);
	float side = length(across);
	if (side < 1e-5) {
		return mat3(1.0);
	}
	vec3 way = across / side;
	// It turns with the current, not past it, and the less the more it lies along it
	float most = atan(side, dot(u, axis));
	float a = min(lean.x * (1.0 - exp(-speed / lean.y)) * side / speed, 0.9 * most) * on / len;
	a = max(a, 1e-4);
	float r = max(on, 1e-7) / a;
	float c = cos(a);
	float s = sin(a);
	to = root + r * (s * axis + (1.0 - c) * way);
	// Turn from `axis` towards `way`
	vec3 third = cross(axis, way);
	return mat3(c * axis + s * way, c * way - s * axis, third) * transpose(mat3(axis, way, third));
}

#ifdef RETRACTS
// A point on the skin of an arm that is a limp string, `len` long, at `along` from its `root`.
// At rest it leaves the polyp at the angle `rest.x` from its axis `up_way` towards `out_way` and
// turns by `rest.y` more to its tip. Drag turns it into the current `u` over the length at which
// its stiffness holds the drag, (E I / drag)^(1/3): `give` at 5 cm/s, less in a faster one. `u_tip`
// is the current where its tip floats, so that a gust passes along it. It has no motion of its own:
// in still water it only hangs. The curve is followed from the root, so that it is as long as ever
// and bends smoothly.
vec3 string_at(vec3 root, vec3 out_way, vec3 up_way, vec2 rest, float len, float along, vec3 rock_up,
		vec3 u, vec3 u_tip, float give, float own, vec2 skin, vec3 skin_n, out vec3 n) {
	// Flesh is a little heavier than water: where the current is weak it hangs down the slope.
	// Strings lie on one another: none goes through the crust, some float higher
	vec3 pull = u + vec3(0.0, -SINKS, 0.0);
	vec3 pull_tip = u_tip + vec3(0.0, -SINKS, 0.0);
	float lift = 0.08 + 0.42 * own;
	vec3 stream = pull + rock_up * (max(-dot(pull, rock_up), 0.0) + lift * length(pull));
	vec3 stream_tip = pull_tip + rock_up * (max(-dot(pull_tip, rock_up), 0.0) + lift * length(pull_tip));
	give *= pow(0.05 / max(0.5 * (length(pull) + length(pull_tip)), 0.004), 0.667);
	vec3 aside = normalize(cross(rock_up, stream) + 1e-4 * out_way);
	// Each has curls of its own
	float r1 = fract(own * 17.31);
	float r2 = fract(own * 41.77);
	vec3 at = root;
	vec3 way = up_way;
	const int STEPS = 6;
	float ds = along / float(STEPS);
	// The last round is the way at the point itself
	for (int i = 0; i <= STEPS; i++) {
		float x = i < STEPS ? (float(i) + 0.5) * ds : along;
		float s = x / len;
		float t = rest.x + rest.y * s;
		vec3 lies = out_way * sin(t) + up_way * cos(t);
		float over = x / give;
		float turned = 0.94 * (1.0 - (1.0 + over) * exp(-over));
		float curl = (0.26 * (r1 - 0.5) + 0.17 * sin(4.4 * s + TAU * r2)) * min(1.6 * s, 1.0)
				+ 1.3 * (fract(own * 97.3) - 0.5) * smoothstep(0.75, 1.0, s);
		float rise = 0.20 * sin(3.6 * s + TAU * r1) * s;
		vec3 with_it = normalize(mix(stream, stream_tip, s) + 1e-5 * rock_up);
		way = normalize(mix(lies, with_it, turned) + aside * curl + rock_up * rise);
		if (i < STEPS) {
			at += way * ds;
		}
	}
	// The skin around it, turned the shortest way from the axis of the polyp
	vec3 side = normalize(cross(up_way, out_way));
	vec3 half_way = (up_way + way) / max(1.0 + dot(up_way, way), 0.05);
	side = normalize(side - dot(way, side) * half_way);
	vec3 face = cross(side, way);
	n = normalize(side * skin_n.x + way * skin_n.y + face * skin_n.z);
	return at + side * skin.x + face * skin.y;
}
#endif

#ifndef OWN_VERTEX
void vertex() {
	float part = UV.x;
	vec3 at = VERTEX;
	vec3 n = NORMAL;
	float h;
	// Root and way of an arm (mm)
	vec3 arm = vec3(0.0);
	vec3 arm_way = vec3(0.0, 1.0, 0.0);
	float arm_at = 0.0;
#ifdef RETRACTS
	// Way out from the mouth, angles of the arm at rest, and the place and normal on its skin
	vec3 string_out = vec3(1.0, 0.0, 0.0);
	vec2 string_rest = vec2(0.0);
	vec2 string_skin = vec2(0.0);
	vec3 string_n = vec3(0.0, 0.0, 1.0);
#endif
	float body_mm = BODY_MM;
#ifndef OWN_POLYP
	float arm_mm = TENTACLE_MM;
#endif
	v_open = 1.0;
	v_disc = VERTEX.xz;
	if (part > 3.5) {
		h = min(UV.y * 1.25, 1.0);
		v_seat = vec4(0.5, h, 1.0, 0.5);
	} else {
		v_seat = INSTANCE_CUSTOM;
		h = v_seat.y;
#ifdef OWN_POLYP
		// No two are open equally far, and between open and shut they differ most
		v_open = clamp(ease + 1.6 * ease * (1.0 - ease) * (v_seat.x - 0.5) - 0.12 * v_seat.w * ease, 0.0, 1.0);
#if defined(OPENS_AT) && defined(ONE_BY_ONE)
		// Each goes from shut to open while others wait
		v_open = (1.0 - 0.12 * v_seat.w) * smoothstep(0.0, 0.25, ease * 1.02 - 0.77 * OPENS_AT(MODEL_MATRIX[3].xyz));
#elif defined(OPENS_AT)
		// Not all at a time
		v_open *= smoothstep(0.0, 0.35, ease * 1.35 - OPENS_AT(MODEL_MATRIX[3].xyz));
#endif
#ifdef PRESSED
		vec4 walls[8] = {wall0, wall1, wall2, wall3, wall4, wall5, wall6, wall7};
		float unit = length(MODEL_MATRIX[1].xyz);
		for (int i = 0; i < 8; i++) {
			walls[i] = vec4(transpose(mat3(MODEL_MATRIX)) * walls[i].xyz, walls[i].w - dot(walls[i].xyz, MODEL_MATRIX[3].xyz)) / unit;
		}
		own_polyp(UV, UV2, v_seat, v_open, sway_clock, walls, at, n);
#else
		own_polyp(UV, UV2, v_seat, v_open, sway_clock, at, n);
#endif
	}
#else
#ifdef PULSES
		// Its own pace and moment; now and then one pauses, wide open
		float t = beat_clock * (0.88 + 0.24 * v_seat.w) + 37.0 * v_seat.x;
		bool rests = hash21(vec2(floor(t / 12.0), 91.7 * v_seat.x)) < 0.05;
		float base = rests ? 1.0 : opened(t);
		float tip = rests ? 1.0 : opened(t - 0.07);
#elif defined(RETRACTS)
		// No two come out equally far; when all hide, one or two still look out
		float out_by = clamp(ease * (0.88 + 0.24 * v_seat.w) + 0.25 * ease * (1.0 - ease) * (v_seat.x - 0.5), 0.0, 1.1);
		if (ease < 0.12 && fract(v_seat.x * 17.77) < 0.015) {
			out_by = 0.38;
		}
		float base = smoothstep(0.05, 0.18, out_by);
		float tip = base;
		body_mm *= mix(0.55, 1.0, smoothstep(0.1, 0.8, out_by));
#else
		// Open, no two quite alike
		float base = 0.80 + 0.20 * fract(v_seat.x * 7.31);
		float tip = base;
#endif
#ifdef RETRACTS
		v_open = out_by;
#else
		v_open = base;
#endif
		if (part > 1.5) {
			float own = hash21(vec2(UV2.x * 8.0, v_seat.x * 53.0));
			float a = UV2.x * TAU;
			vec3 radial = vec3(cos(a), 0.0, sin(a));
			vec3 side = vec3(-sin(a), 0.0, cos(a));
			// Angle from the axis at the root and at the tip: the tentacle is an arc between them
#ifdef PULSES
			// Shut, the arms stand side by side as a round bud, a little shorter; open, some polyps
			// spread flatter than others
			float t0 = mix(ARM_SHUT.x, ARM_SPREAD.x + 0.12 * (own - 0.5), base);
			float t1 = mix(ARM_SHUT.y, ARM_SPREAD.y + 0.30 * (own - 0.5) + 0.8 * pow(v_seat.x, 3.0), tip);
			arm_mm *= mix(0.80, 1.0, base);
#else
			float t0 = mix(0.20, ARM_SPREAD.x + 0.16 * (own - 0.5), base);
			float t1 = mix(-0.12, ARM_SPREAD.y + 0.45 * (own - 0.5), tip);
#endif
			float s = UV.y;
#ifdef RETRACTS
			// A short arm spreads into a star, a long one rises from the mouth and arches over
			t0 = mix(1.30, ARM_SPREAD.x, smoothstep(0.3, 1.0, out_by)) + 0.40 * (own - 0.5);
			t1 = mix(1.05, ARM_SPREAD.y, smoothstep(0.3, 1.0, out_by)) + 0.70 * (own - 0.5);
			arm_mm *= base * out_by * (0.78 + 0.40 * hash21(vec2(own * 71.0, v_seat.w * 13.0)));
#endif
			float k = t1 - t0;
			float ts = t0 + k * s;
			vec2 arc = abs(k) < 0.02
				? s * vec2(sin(t0 + 0.5 * k * s), cos(t0 + 0.5 * k * s))
				: vec2(cos(t0) - cos(ts), sin(ts) - sin(t0)) / k;
			vec3 along = radial * sin(ts) + vec3(0.0, cos(ts), 0.0);
			// Towards the mouth: the face with the inner pinnules
			vec3 up = vec3(0.0, sin(ts), 0.0) - radial * cos(ts);
			// Pinnules fold forward as the tentacle closes
			vec3 q = VERTEX;
			if (part > 2.5) {
				float fold = 0.55 * (1.0 - base);
				q.y += fold * abs(q.x);
				q.x *= 1.0 - 0.5 * fold;
			}
#ifdef RETRACTS
			// Thicker when short
			q.xz *= mix(1.35, 1.0, smoothstep(0.2, 0.9, out_by)) * base;
			string_out = radial;
			string_rest = vec2(t0, k);
			string_skin = q.xz;
			string_n = NORMAL;
#endif
			at = vec3(0.0, body_mm - 0.15, 0.0) + radial * (0.94 * DISC_MM + arm_mm * arc.x)
				+ vec3(0.0, arm_mm * arc.y, 0.0) + side * q.x + along * q.y + up * q.z;
			n = side * NORMAL.x + along * NORMAL.y + up * NORMAL.z;
			arm = vec3(0.0, body_mm - 0.15, 0.0) + radial * 0.94 * DISC_MM;
			arm_way = radial * sin(t0) + vec3(0.0, cos(t0), 0.0);
			arm_at = arm_mm * s;
#ifdef RETRACTS
		} else {
			// It ends in a cup of crust, which closes to a blunt bump over the polyp
			float shut = 1.0 - smoothstep(0.02, 0.35, out_by);
			float up = clamp(at.y / BODY_MM, -0.3, 1.0);
			float cup = part < 0.5 ? (1.0 - up) * (1.0 - up) : 0.0;
			float dome = part < 0.5 ? 1.45 * sqrt(1.0 - 0.88 * max(up, 0.0) * max(up, 0.0)) : 0.48;
			float wide = length(at.xz);
			vec2 around = wide > 1e-4 ? at.xz / wide : vec2(0.0);
			at.xz = around * mix(wide * (1.0 + 1.5 * cup), part < 0.5 ? dome : min(wide, dome), shut);
			at.y = up * body_mm + max(at.y - BODY_MM, 0.0) * (1.0 - 2.0 * shut);
			n = normalize(n + vec3(0.0, 0.9 * cup + 1.6 * shut * max(up, 0.0), 0.0));
#else
		} else if (part < 0.5) {
			// The body gives a little with every beat
			at.y *= 1.0 - 0.04 * (1.0 - base);
#endif
		}
	}
#endif
	vec3 w = (MODEL_MATRIX * vec4(at, 1.0)).xyz;
	n = normalize((MODEL_MATRIX * vec4(n, 0.0)).xyz);
#ifdef DRAWN_IN
	// The flesh draws together as well, and takes its polyps along
	w = part < 3.5 ? w + DRAWN_IN(MODEL_MATRIX[3].xyz, normalize(MODEL_MATRIX[1].xyz)) : w + DRAWN_IN(w, n);
#endif
	float len = max(length(stem), 1e-4);
	vec3 axis = stem / len;
	vec3 seat = MODEL_MATRIX[3].xyz;
#ifdef DRAWN_IN
	seat += DRAWN_IN(seat, normalize(MODEL_MATRIX[1].xyz));
#endif
#ifdef LIMBS_GIVE
	vec3 limb = part < 3.5 ? seat : w;
	vec3 swing = LIMBS_GIVE(limb, current_at(limb, 1.0) - current_at(anchor + stem * 1.3, 0.0));
	w += swing;
	seat += swing;
#endif
	vec3 from;
	vec3 to;
	vec3 u;
	float y;
	mat3 turned = mat3(1.0);
#ifdef STALK_LEAN
	// The head bends with all that stands on it,
	u = current_at(anchor + stem * 1.3, 1.0);
	y = dot((part < 3.5 ? seat : w) - anchor, axis);
	turned = bend(anchor, axis, len, y, u, STALK_LEAN, from, to);
#else
	from = anchor;
	to = anchor;
#endif
	w = to + turned * (w - from);
	n = turned * n;
	if (part < 3.5) {
		// each polyp on it in the water around it, no two alike,
		vec3 up = MODEL_MATRIX[1].xyz;
		float mm = max(length(up), 1e-7);
#ifdef RETRACTS
		// The live water has cells of 1 cm, and the one at the rock hardly moves: ask two cells out,
		// where the current is resolved, and slow it down to the height of the strings as in the
		// boundary layer over rough ground. Strings lie along the current whatever its speed and
		// follow its slow turns, but a whole one swings round no faster than the water passes it,
		// which evens out most of the eddies
		vec3 off_rock = seat + up * (0.020 / mm);
		u = 0.83 * current_at(off_rock, 0.5);
#else
		u = current_at(seat + up * body_mm, 1.0);
#endif
#ifdef UPRIGHT
		// In calm water they turn up to the light
		u.y += UPRIGHT;
#endif
		seat = to + turned * (seat - from);
		up = turned * up / mm;
		vec3 root = to + turned * ((MODEL_MATRIX * vec4(arm, 1.0)).xyz - from);
		vec3 way = turned * normalize(mat3(MODEL_MATRIX) * arm_way);
#ifdef OWN_POLYP
		bool is_arm = false;
#else
		bool is_arm = part > 1.5;
#endif
		y = is_arm ? mm * body_mm : dot(w - seat, up);
#ifdef PRESSED
		// Side by side they lean as one
		float limp = 1.0;
#else
		float limp = 0.75 + 0.5 * v_seat.w;
#endif
		mat3 again = bend(seat, up, mm * body_mm, y, u, POLYP_LEAN * vec2(limp, 1.0), from, to);
		w = to + again * (w - from);
		n = again * n;
#ifndef OWN_POLYP
		if (is_arm) {
			// and its arms from their roots
			root = to + again * (root - from);
			way = again * way;
			float reach = max(mm * arm_mm, 1e-6);
#ifdef RETRACTS
			vec3 out_way = turned * normalize(mat3(MODEL_MATRIX) * string_out);
			out_way = again * out_way;
			vec3 axis_way = again * up;
			w = string_at(root, out_way, axis_way, string_rest, reach, arm_at * mm, up, u,
					0.83 * current_at(off_rock + reach * normalize(u + 1e-5 * up), 0.5),
					STRING_MM * mm / sqrt(max(v_open, 0.1)),
					hash21(vec2(UV2.x * 57.0, v_seat.x * 91.0)), string_skin * mm, string_n, n);
#else
			again = bend(root, way, reach, mm * arm_at, u, ARM_LEAN * mix(0.5, 1.0, v_open), from, to);
			w = to + again * (w - from);
			n = again * n;
#endif
		}
#endif
	}
#ifdef RETRACTS
	v_height = part < 3.5 ? 1000.0 * dot(w - seat, normalize(MODEL_MATRIX[1].xyz)) : 0.0;
#endif
	v_world_pos = w;
	if (section_removed(anchor)) {
		w = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(w, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}
#endif

// How much of its glow a surface shows that faces the lamp by `ndl`
#ifndef GLOW_FACING
#define GLOW_FACING(ndl) abs(ndl)
#endif

void light() {
	float ndl = dot(NORMAL, LIGHT);
	vec3 radiance = LIGHT_COLOR * ATTENUATION * v_caustic;
	// Soft, translucent flesh: light wraps round it and comes through
	float wrap = max((ndl + 0.25) / 1.25, 0.0);
	DIFFUSE_LIGHT += radiance * (wrap + max(-ndl, 0.0) * BACKLIGHT * 0.6) / PI;
	DIFFUSE_LIGHT += v_glow * max(radiance.r, max(radiance.g, radiance.b))
		* fluor_excitation * GLOW_FACING(ndl) / PI / max(ALBEDO, vec3(0.002));
	vec3 h = normalize(VIEW + LIGHT);
	float a = max(ROUGHNESS * ROUGHNESS, 0.002);
	float ndh = clamp(dot(NORMAL, h), 0.0, 1.0);
	float dd = ndh * ndh * (a * a - 1.0) + 1.0;
	float d = a * a / (PI * dd * dd);
	float f = 0.03 + 0.97 * pow(1.0 - clamp(dot(LIGHT, h), 0.0, 1.0), 5.0);
	SPECULAR_LIGHT += radiance * max(ndl, 0.0) * d * f * 0.25 * SPECULAR_AMOUNT;
}
