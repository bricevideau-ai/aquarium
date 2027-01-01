shader_type spatial;
render_mode cull_back, depth_draw_opaque, skip_vertex_transform;

// One large fleshy polyp (reef_procgen::large_polyp has the meaning of UV and UV2): the plump cushion
// of Caulastrea and the beaded ring of Lobophyllia, whose short tentacles come out after dark, or the crown of long tentacles of the
// Euphyllia group. The mouth is towards +Y of its transform, whose unit is a millimetre; a polyp that
// divides has two mouths and is drawn out along X. Nothing here moves by itself: the tentacles hang
// in the live water and are swept by it, and the flesh swells and shrinks with `ease` and `plump`.
#define OWN_VERTEX
// Up to eight planes that it shares with polyps that it touches
#define PRESSED
// Light scatters inside thick flesh, so that its edge glows as well
#define GLOW_FACING(ndl) (0.35 + 0.65 * abs(ndl))
#include "res://shaders/mat_coral.gdshaderinc"

// Random number, half the way between two mouths (mm), radius of the tube (mm), light left
instance uniform vec4 seat = vec4(0.5, 0.0, 7.0, 1.0);
// The tube where the skirt ends: off the axis along X and Z, radius, half the way between two (mm)
instance uniform vec4 tube = vec4(0.0, 0.0, 7.0, 0.0);
// How far the flesh is swollen: 1 = by a happy polyp, 0 = shut down on its skeleton
instance uniform float plump = 1.0;

// 0 = Caulastrea, 1 = with long tentacles, 2 = Lobophyllia
uniform int kind = 0;
// Radius of a full-grown polyp and length of its tentacles, as the mesh has them (mm)
uniform float full_r = 7.0;
uniform float reach_mm = 5.5;
// Length over which a current of 5 cm/s turns a tentacle (mm)
uniform float give_mm = 14.0;
// How deep the grooves between the lobes of the rim are, and how strong the pale bars on it; of
// Lobophyllia, how high its beads stand, and how strong the ribs across it
uniform float lobes = 0.5;
uniform float bars = 0.5;
// Rim or tentacles, disc, and bars or tips in white light
uniform vec3 body_color : source_color = vec3(0.5, 0.35, 0.25);
uniform vec3 disc_color : source_color = vec3(0.2, 0.7, 0.4);
uniform vec3 tip_color : source_color = vec3(0.9, 0.9, 0.7);
// What their proteins give off
uniform vec3 body_glow = vec3(0.0);
uniform vec3 disc_glow = vec3(0.0);
uniform vec3 tip_glow = vec3(0.0);
// How much of the colour below shows in the middle of a tip, which leaves the pale colour to its edge
uniform float tip_face = 0.0;
// Without live water (a gallery): the current (m/s)
uniform vec3 drift = vec3(0.0);

// Turn and place from mouth to skirt; along the outline (mm); lobe (1 = middle, 0 = groove)
varying vec4 v_skin;
varying vec3 v_mm;

const int POINTS = 13;
// From the mouth to the skirt: (way out, height), in radii of the tube
const vec2 DAY[13] = {vec2(0.0, -0.22), vec2(0.10, -0.14), vec2(0.30, 0.02), vec2(0.55, 0.10), vec2(0.74, 0.04),
	vec2(0.80, 0.14), vec2(0.98, 0.52), vec2(1.28, 0.62), vec2(1.58, 0.36), vec2(1.66, -0.05), vec2(1.50, -0.50),
	vec2(1.22, -0.92), vec2(1.06, -1.35)};
const vec2 NIGHT[13] = {vec2(0.0, 0.30), vec2(0.10, 0.40), vec2(0.20, 0.24), vec2(0.55, 0.16), vec2(0.84, 0.26),
	vec2(0.95, 0.44), vec2(1.12, 0.50), vec2(1.40, 0.28), vec2(1.62, -0.10), vec2(1.62, -0.55), vec2(1.40, -0.95),
	vec2(1.18, -1.25), vec2(1.06, -1.55)};
const vec2 SHUT[13] = {vec2(0.0, -0.20), vec2(0.12, -0.16), vec2(0.25, -0.25), vec2(0.60, -0.30), vec2(0.85, -0.10),
	vec2(0.95, 0.05), vec2(1.03, 0.10), vec2(1.10, 0.0), vec2(1.12, -0.20), vec2(1.12, -0.60), vec2(1.10, -1.0),
	vec2(1.08, -1.20), vec2(1.05, -1.4)};
// The same for those with long tentacles: a low dome under their packed ends, and a short skirt
const vec2 FIST[13] = {vec2(0.0, 0.16), vec2(0.08, 0.18), vec2(0.20, 0.17), vec2(0.42, 0.15), vec2(0.66, 0.11),
	vec2(0.86, 0.05), vec2(1.00, -0.02), vec2(1.09, -0.10), vec2(1.13, -0.20), vec2(1.15, -0.38), vec2(1.14, -0.56),
	vec2(1.10, -0.70), vec2(1.02, -0.80)};
const vec2 CROWN[13] = {vec2(0.0, 0.10), vec2(0.07, 0.20), vec2(0.18, 0.13), vec2(0.40, 0.12), vec2(0.65, 0.16),
	vec2(0.88, 0.20), vec2(1.06, 0.18), vec2(1.18, 0.08), vec2(1.22, -0.06), vec2(1.17, -0.25), vec2(1.10, -0.45),
	vec2(1.06, -0.62), vec2(1.02, -0.80)};

// A sunken disc with a low cone, a thick ring that hangs over the tube, and the same shut
const vec2 RING[13] = {vec2(0.0, 0.10), vec2(0.13, 0.08), vec2(0.27, -0.04), vec2(0.45, -0.05), vec2(0.60, 0.12),
	vec2(0.74, 0.42), vec2(0.95, 0.64), vec2(1.18, 0.66), vec2(1.37, 0.48), vec2(1.47, 0.18), vec2(1.45, -0.14),
	vec2(1.29, -0.46), vec2(1.06, -0.80)};
const vec2 RING_SHUT[13] = {vec2(0.0, -0.10), vec2(0.12, -0.08), vec2(0.26, -0.14), vec2(0.50, -0.16), vec2(0.72, -0.04),
	vec2(0.88, 0.08), vec2(1.00, 0.12), vec2(1.08, 0.04), vec2(1.10, -0.10), vec2(1.10, -0.28), vec2(1.09, -0.46),
	vec2(1.07, -0.64), vec2(1.04, -0.80)};

vec2 point(int i) {
	i = clamp(i, 0, POINTS - 1);
	if (kind == 2) {
		// At night, with its tentacles out, the ring sinks a little
		return mix(RING_SHUT[i], RING[i] * mix(vec2(1.0), vec2(0.95, 0.80), ease), plump);
	}
	vec2 open = kind != 1 ? mix(DAY[i], NIGHT[i], ease) : CROWN[i];
	return mix(kind != 1 ? SHUT[i] : FIST[i], open, plump);
}

// Smooth curve through the points
vec2 profile(float v) {
	float x = clamp(v, 0.0, 1.0) * float(POINTS - 1);
	int i = min(int(x), POINTS - 2);
	float f = x - float(i);
	vec2 a = point(i - 1);
	vec2 b = point(i);
	vec2 c = point(i + 1);
	vec2 d = point(i + 2);
	if (i == 0) {
		a = vec2(-c.x, c.y);
	}
	return 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
}

// Round the outline of the polyp: middle it is nearest to (x), way out (yz), distance along (w; mm)
vec4 outline(float turn) {
	float a = seat.y;
	float r = 1.3 * seat.z;
	float arc = PI * r;
	float s = fract(turn) * (2.0 * arc + 4.0 * a);
	float along = s;
	if (s < 0.5 * arc) {
		float t = s / r;
		return vec4(a, cos(t), sin(t), along);
	}
	s -= 0.5 * arc;
	if (s < 2.0 * a) {
		return vec4(a - s, 0.0, 1.0, along);
	}
	s -= 2.0 * a;
	if (s < arc) {
		float t = 0.5 * PI + s / r;
		return vec4(-a, cos(t), sin(t), along);
	}
	s -= arc;
	if (s < 2.0 * a) {
		return vec4(-a + s, 0.0, -1.0, along);
	}
	float t = 1.5 * PI + (s - 2.0 * a) / r;
	return vec4(a, cos(t), sin(t), along);
}

// 1 at a mouth, 0 along the furrow between two
float by_mouth(float x) {
	float off = (seat.y - abs(x)) / (0.22 * seat.z);
	return exp(-off * off);
}

float around() {
	return 2.6 * PI * seat.z + 4.0 * seat.y;
}

// 1 in the middle of a lobe of the rim, 0 in the groove beside it; no two equally wide
float lobe(float turn, out float which) {
	float n = max(floor(around() / 3.6 + 0.5), 7.0);
	float t = turn + (0.22 * sin(TAU * turn * 3.0 + 20.0 * seat.x) + 0.16 * sin(TAU * turn * 5.0 + 47.0 * seat.x)) / n * 1.7;
	float x = t * n;
	which = mod(floor(x), n);
	return pow(abs(sin(PI * x)), 0.55);
}

// The beads on the ring of Lobophyllia, in rows across it: 1 on top of one, 0 between them. `which` tells
// them apart.
float bead(float turn, float v, out float which) {
	float rows = max(2.0 * floor(around() / 2.9 + 0.5), 12.0);
	// Rows run a little crooked
	float x = (turn + 0.010 * sin(TAU * turn * 4.0 + 30.0 * seat.x) + 0.006 * sin(23.0 * v + 50.0 * seat.x)) * rows;
	float row = mod(floor(x), rows);
	float y = v * 33.0 + 0.5 * mod(row, 2.0) + 0.7 * hash21(vec2(row, 7.0 + 31.0 * seat.x));
	which = hash21(vec2(row + 0.5, floor(y) + 40.0 * seat.x));
	vec2 q = vec2(fract(x) - 0.5, fract(y) - 0.5) / (0.43 + 0.12 * which);
	return sqrt(max(1.0 - dot(q, q), 0.0)) * (0.65 + 0.35 * which);
}

// Moves the point `p` back behind the planes, `off` away from them, and up by some of that
vec3 pressed(vec3 p, float off, vec4 walls[8]) {
	float over = 0.0;
	for (int i = 0; i < 8; i++) {
		float o = dot(walls[i].xyz, p) + off - walls[i].w;
		float back = 0.5 * (o + sqrt(o * o + 0.04));
		p -= walls[i].xyz * back;
		over += back;
	}
	// What is squeezed swells upwards
	p.y += 0.25 * min(over, 0.4 * seat.z);
	return p;
}

// A point of the flesh (mm)
vec3 flesh(float turn, float v, vec4 walls[8]) {
	vec4 o = outline(turn);
	vec2 p = profile(v) * seat.z;
	// Between two mouths the disc is a low ridge
	p.y = mix(max(p.y, 0.10 * seat.z * plump), p.y, max(by_mouth(o.x), smoothstep(0.2, 0.4, v)));
	// The rim is thicker here than there
	float uneven = 1.0 + 0.07 * sin(TAU * turn * 2.0 + 30.0 * seat.x) + 0.05 * sin(TAU * turn * 3.0 + 71.0 * seat.x);
	if (kind == 2) {
		float which;
		float rim = smoothstep(0.33, 0.42, v) * (1.0 - smoothstep(0.80, 0.95, v));
		uneven += 0.05 * sin(TAU * turn * 4.0 + 90.0 * seat.x) * plump;
		// Broad folds, ribs and beads
		float fold = 0.05 * sin(TAU * turn * 5.0 + 60.0 * seat.x) + 0.03 * sin(TAU * turn * 9.0 + 15.0 * seat.x);
		float rib = 0.5 + 0.5 * cos(TAU * turn * floor(around() / 2.6));
		float high = rim * plump * (fold + 0.035 * bars * rib + 0.075 * lobes * bead(turn, v, which));
		p += seat.z * high * mix(vec2(-0.55, 0.80), vec2(1.0, 0.15), smoothstep(0.45, 0.72, v));
	}
	if (kind == 0) {
		float which;
		float l = lobe(turn, which);
		float rim = smoothstep(0.40, 0.52, v) * (1.0 - smoothstep(0.70, 0.95, v));
		float size = 0.8 + 0.4 * hash21(vec2(which, seat.x * 91.0));
		float deep = lobes * plump * rim * (l * size - 0.8);
		float tilt = smoothstep(0.42, 0.75, v);
		p += seat.z * deep * mix(vec2(-0.16, 0.26), vec2(0.26, 0.08), tilt);
	}
	// The middle of a polyp that divides draws in from both sides
	float two = smoothstep(0.35, 0.9, seat.y / seat.z);
	float at_waist = 1.0 - smoothstep(0.0, 0.9 * seat.z + 0.2 * seat.y, abs(o.x + 0.35 * p.x * o.y));
	float wide = p.x * mix(1.0, uneven, smoothstep(0.3, 0.6, v)) * (1.0 - 0.32 * two * at_waist);
	// Further down it follows the tube, which may bend or join another there, and ends on its skin
	vec2 last = point(POINTS - 1);
	float low = smoothstep(0.0, 1.0, p.y / (last.y * seat.z));
	wide *= mix(1.0, (1.08 * tube.z + 0.4) / (last.x * seat.z), low);
	wide = mix(wide, 0.75 * tube.z, smoothstep(0.95, 1.0, v));
	vec3 at = vec3(o.x * mix(1.0, tube.w / max(seat.y, 1e-3), low) + o.y * wide, p.y, o.z * wide);
	at.xz += tube.xy * low;
	// and most are bent
	float bent = (fract(seat.x * 13.7) - 0.5) * 0.9;
	at.z += (1.0 - low) * two * bent * (at.x * at.x / max(seat.y + seat.z, 1.0) - 0.4 * seat.y);
	return mix(pressed(at, 0.06, walls), at, smoothstep(0.93, 1.0, v));
}

// The current that a tentacle feels at `at`. A crown is so dense that eddies smaller than itself die
// out in it, and larger ones sway it as a whole: so ask nearer to its `middle`.
vec3 current_in(vec3 at, vec3 middle) {
	return water_motion_on > 0.5 ? current_at(mix(middle, at, 0.3), 1.0) : drift;
}

void vertex() {
	float v = UV.y;
	vec3 at;
	vec3 n;
	v_skin = vec4(UV2.x, UV.y, 0.0, 1.0);
	v_seat = vec4(seat.x, UV2.y, 1.0, hash21(vec2(UV2.x * 57.0 + UV2.y * 7.0, seat.x * 91.0)));
	v_open = ease;
	// The planes in the space of the polyp (mm)
	vec4 walls[8] = {wall0, wall1, wall2, wall3, wall4, wall5, wall6, wall7};
	float unit = length(MODEL_MATRIX[1].xyz);
	for (int i = 0; i < 8; i++) {
		walls[i] = vec4(transpose(mat3(MODEL_MATRIX)) * walls[i].xyz, walls[i].w - dot(walls[i].xyz, MODEL_MATRIX[3].xyz)) / unit;
	}
	if (UV.x < 0.5) {
		at = flesh(UV2.x, v, walls);
		const float D = 0.004;
		vec3 du = flesh(UV2.x + D, v, walls) - flesh(UV2.x - D, v, walls);
		vec3 dv = flesh(UV2.x, min(v + 0.01, 1.0), walls) - flesh(UV2.x, max(v - 0.01, 0.0), walls);
		n = cross(du, dv);
		n = length(n) > 1e-7 ? normalize(n) : vec3(0.0, 1.0, 0.0);
		float which;
		v_skin.w = lobe(UV2.x, which);
		v_skin.z = outline(UV2.x).w;
		at = within_glass((MODEL_MATRIX * vec4(at, 1.0)).xyz, 0.0005);
		n = normalize(mat3(MODEL_MATRIX) * n);
	} else {
		float own = v_seat.w;
		float ring = UV2.y;
		float out_by = clamp(ease * plump * (0.90 + 0.22 * own), 0.0, 1.1);
		// The long ones never go in all the way: shut, their ends lie on the disc, packed like berries
		float closed = 0.0;
		if (kind == 1) {
			closed = 1.0 - smoothstep(0.10, 0.45, out_by);
			out_by = mix(0.05 + 0.06 * fract(own * 13.1), 1.0, out_by);
		}
		// Where it stands: Caulastrea has them between disc and rim, the others all over the disc
		float root_v = kind != 1 ? mix(0.34, 0.41, ring) : mix(mix(0.20, 0.06, closed), mix(0.52, 0.56, closed), sqrt(ring));
		vec3 root = flesh(UV2.x, root_v, walls);
		vec4 o = outline(UV2.x);
		vec3 out_way = vec3(o.y, 0.0, o.z);
		float grown = clamp(seat.z / full_r, 0.25, 1.15);
		float len = reach_mm * grown * out_by * (kind != 1 ? 0.72 + 0.45 * fract(own * 7.7) : 0.84 + 0.26 * fract(own * 7.7));
		// Rest: the inner ones stand, the outer ones lie outwards
		vec2 rest = kind != 1 ? vec2(mix(0.25, 0.55, ring) + 0.35 * (own - 0.5), 0.35)
				: vec2(mix(0.10, 1.25, ring), mix(0.20, 0.50, ring)) + 0.35 * vec2(own - 0.5, fract(own * 31.3) - 0.5);
		mat3 turned = mat3(MODEL_MATRIX);
		float mm = length(MODEL_MATRIX[1].xyz);
		vec3 axis = MODEL_MATRIX[1].xyz / mm;
		vec3 way_out = normalize(turned * out_way);
		vec3 side_way = cross(axis, way_out);
		// Each has a curl of its own, for good
		way_out = normalize(way_out + side_way * 0.8 * (fract(own * 17.3) - 0.5));
		// How far its middle keeps from the glass (m): they lie there one over the other
		float off_glass = 0.003 + 0.006 * fract(own * 61.7);
		vec3 foot = within_glass((MODEL_MATRIX * vec4(root, 1.0)).xyz, 0.0005);
		vec3 lies = normalize(way_out * sin(rest.x + 0.5 * rest.y) + axis * cos(rest.x + 0.5 * rest.y));
		vec3 middle = MODEL_MATRIX[3].xyz + axis * 0.6 * reach_mm * mm;
		vec3 u0 = current_in(foot + axis * 0.35 * len * mm, middle);
		vec3 u1 = current_in(foot + lies * len * mm, middle);
		// They lie on the flesh and on one another, not in it
		float under0 = max(-dot(u0, axis), 0.0) + (0.15 + 0.5 * own * (1.0 - ring)) * length(u0);
		float under1 = max(-dot(u1, axis), 0.0) + (0.10 + 0.6 * own * (1.0 - ring)) * length(u1);
		u0 += axis * under0;
		u1 += axis * under1;
		float speed = 0.5 * (length(u0) + length(u1));
		// Bending length: stiffness against drag, which goes with the square of the speed
		float give = give_mm * pow(0.05 / max(speed, 0.002), 0.667) * mix(1.3, 0.8, fract(own * 5.1));
		float along = v * len;
		vec3 p = foot;
		vec3 way = axis;
		// Fewer from afar (MOST_STEPS in large_polyp.rs)
		int steps = int(COLOR.r * 8.0 + 0.5);
		for (int i = 0; i <= steps; i++) {
			float x = i < steps ? along * (float(i) + 0.5) / float(steps) : along;
			float s = x / max(len, 1e-3);
			float t = rest.x + rest.y * s + 0.25 * sin(4.0 * s + TAU * own) * s;
			vec3 l = way_out * sin(t) + axis * cos(t);
			float over = x / give;
			float swept = 0.85 * (1.0 - (1.0 + over) * exp(-over));
			vec3 with_it = normalize(mix(u0, u1, s) + 1e-6 * axis);
			way = normalize(mix(l, with_it, swept) + side_way * 0.30 * sin(3.0 * s + 40.0 * own) * s);
			way = along_glass(p, way, off_glass);
			if (i < steps) {
				p += way * along * mm / float(steps);
			}
		}
		if (kind != 1) {
			// The short ones stay on their side of the planes, the long ones mingle
			vec3 q = transpose(mat3(MODEL_MATRIX)) * (p - MODEL_MATRIX[3].xyz) / (mm * mm);
			p = (MODEL_MATRIX * vec4(pressed(q, 0.6, walls), 1.0)).xyz;
		}
		p = within_glass(p, min(off_glass, 0.0005 + along * mm));
		vec3 side = normalize(cross(way, abs(dot(way, side_way)) < 0.95 ? cross(side_way, way) : axis));
		vec3 face = cross(side, way);
		// Drawn in, it is short and thicker
		float thick = grown * sqrt(clamp(out_by, 0.0, 1.0)) * smoothstep(0.02, 0.2, out_by);
		if (kind == 1) {
			thick = grown;
		}
		vec3 q = VERTEX * thick * mm;
		if (kind == 1 && UV.x > 1.5) {
			// Shut ends are round and swollen, some twice as wide as others
			float swollen = full_r * grown * mix(0.12, 0.25, fract(own * 41.3)) * (1.25 - 0.45 * ring);
			vec3 egg = vec3(1.0 + 0.35 * fract(own * 29.0), 0.80, 0.95);
			q = mix(q, NORMAL * egg * swollen * mm, closed);
		}
		// Ends turn every way
		float spin = TAU * fract(own * 23.7);
		vec2 qxz = mat2(vec2(cos(spin), sin(spin)), vec2(-sin(spin), cos(spin))) * q.xz;
		vec2 nxz = mat2(vec2(cos(spin), sin(spin)), vec2(-sin(spin), cos(spin))) * NORMAL.xz;
		at = p + side * qxz.x + way * q.y + face * qxz.y;
		n = normalize(side * nxz.x + way * NORMAL.y + face * nxz.y + 1e-5 * way);
		v_skin = vec4(UV2.x, UV.y, along, VERTEX.y);
	}
	v_mm = transpose(mat3(MODEL_MATRIX)) * (at - MODEL_MATRIX[3].xyz) * 1e6;
	if (UV.x > 0.5) {
		// Specks sit on the skin of the tentacle
		v_mm = vec3(VERTEX.x, v_skin.z + VERTEX.y, VERTEX.z) + 50.0 * v_seat.w;
	}
	v_disc = v_mm.xz;
	v_world_pos = at;
	if (section_removed(anchor)) {
		at = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

void fragment() {
	int part = int(UV.x + 0.5);
	float algae = clamp(health.x, 0.0, 1.1);
	vec3 brown = vec3(0.15, 0.085, 0.035);
	vec3 col;
	vec3 glow;
	float thin = 0.25;
	float ao = 1.0;
	float bump = 0.0;
	float bump_mm = 0.0;
	float rough = 0.40;
	if (part == 0) {
		float v = v_skin.y;
		float s = v_skin.z;
		float turn = UV2.x;
		float grain = noise3(v_mm * 3.4);
		float patchy = noise3(v_mm * 0.35 + 40.0 * seat.x);
		if (kind == 0) {
			// Disc: ribs over the septa, set with rows of warts, down to a slit of a mouth
			float ribs = floor(around() / 1.9);
			float rib = 0.5 + 0.5 * cos(TAU * ribs * turn + 4.0 * (noise3(v_mm * 0.55 + 9.0) - 0.5) + 2.0 * sin(TAU * turn * 5.0 + 50.0 * seat.x));
			rib = pow(rib, 0.8);
			float inside = 1.0 - smoothstep(0.375, 0.415, v);
			float mouth = (1.0 - smoothstep(0.015, 0.06, v)) * by_mouth(outline(turn).x);
			float warts = smoothstep(0.35, 0.75, grain) * smoothstep(0.08, 0.22, v);
			vec3 disc = disc_color * mix(0.42, 1.12, rib * (0.55 + 0.45 * grain) + 0.25 * warts);
			disc = mix(disc, disc * vec3(0.75, 0.6, 0.4), 0.35 * algae * (1.0 - rib));
			disc = mix(disc, disc_color * 1.25 + 0.05, 0.7 * smoothstep(0.05, 0.08, v) * (1.0 - smoothstep(0.08, 0.14, v)));
			disc *= 1.0 - 0.8 * mouth;
			// Rim: pale bars across it, more or less strong, over fine creases both ways
			float b = noise3(vec3(s * 0.85, 7.0, 90.0 * seat.x)) * 0.6 + noise3(vec3(s * 2.1, 3.0, 50.0 * seat.x)) * 0.4;
			float over = smoothstep(0.42, 0.52, v) * (1.0 - smoothstep(0.62, 0.92, v));
			// They fray into the creases, and fade down both sides
			float crease = 0.5 + 0.5 * sin(TAU * s / 0.42 + 3.0 * noise3(v_mm * 0.8));
			float fray = 0.10 * (crease - 0.5) + 0.22 * (noise3(vec3(s * 1.2, v * 26.0, 5.0)) - 0.5);
			float bar = smoothstep(0.50, 0.74, b + fray - 0.12 * (1.0 - over)) * smoothstep(0.0, 0.8, over) * bars;
			vec3 rim = body_color * (0.78 + 0.34 * patchy) * mix(1.0, 0.72, 0.6 * algae * smoothstep(0.6, 0.95, v));
			// More algae low on the side, and blotches of them
			rim = mix(rim, mix(rim, brown, 0.45) * vec3(0.95, 0.95, 1.15), algae * (0.25 + 0.45 * smoothstep(0.62, 0.85, v)) * smoothstep(0.3, 0.8, noise3(v_mm * 0.7)));
			rim = mix(rim, mix(tip_color, body_color, 0.18), 0.85 * bar);
			float ripple = 0.5 + 0.5 * sin(TAU * v * 34.0 + 5.0 * noise3(v_mm * 0.6));
			rim *= 0.80 + 0.20 * crease * mix(1.0, ripple, 0.6);
			// Cells in the grooves of the lobes see less light
			float groove = mix(1.0, smoothstep(0.0, 0.75, v_skin.w), lobes * over);
			rim *= mix(0.55, 1.0, groove);
			col = mix(rim, disc, inside);
			ao = mix(1.0, 0.45, exp(-pow((v - 0.405) / 0.035, 2.0))) * mix(1.0, 0.35, smoothstep(0.70, 1.0, v));
			ao *= mix(0.80, 1.0, smoothstep(0.0, 0.3, v));
			float lit = 0.55 + 0.45 * groove;
			glow = mix(mix(body_glow * lit, tip_glow, bar), disc_glow * (0.35 + 0.8 * rib), inside);
			bump = mix(crease * 0.5 + ripple * 0.25, 0.9 * rib + 0.9 * warts, inside);
			bump_mm = mix(0.05, 0.16, inside);
			thin = mix(0.35, 0.2, inside);
			rough = 0.55;
		} else if (kind == 2) {
			float which;
			float b = bead(turn, v, which);
			float scallop = abs(sin(PI * (turn * 15.0 + 0.6 * sin(TAU * turn * 2.0 + 40.0 * seat.x))));
			float wavy = 0.026 * (0.6 - scallop) + 0.012 * sin(TAU * turn * 3.0 + 9.0 * seat.x);
			float on_ring = smoothstep(0.325, 0.365, v + wavy);
			float rib = 0.5 + 0.5 * cos(TAU * turn * floor(around() / 2.6) + 2.0 * noise3(v_mm * 0.3));
			float fine = 0.5 + 0.5 * cos(TAU * turn * floor(around() / 0.9) + 3.0 * noise3(v_mm * 0.4));
			// The middle: smooth, with lines to the mouth on its cone
			vec3 disc = disc_color * (0.84 + 0.16 * fine * smoothstep(0.05, 0.2, v)) * (0.85 + 0.3 * grain);
			disc = mix(disc, mix(disc_color, body_color, 0.45) * 1.05, 1.0 - smoothstep(0.08, 0.15, v));
			disc *= 1.0 - 0.6 * (1.0 - smoothstep(0.012, 0.035, v)) * by_mouth(outline(turn).x);
			// The ring: one colour inside, another outside, bead by bead, and more of that of the middle far down
			float belt = smoothstep(0.525, 0.585, v + 0.12 * lobes * (which - 0.5) + 0.07 * sin(TAU * turn * 2.0 + 25.0 * seat.x));
			float low = smoothstep(0.66, 0.90, v + 0.08 * lobes * (which - 0.5));
			vec3 rim = mix(tip_color, body_color, belt);
			rim = mix(rim, mix(disc_color, body_color, 0.35) * 0.75, 0.65 * low);
			rim *= 1.0 + 0.25 * lobes * (which - 0.5);
			float crease = mix(1.0, smoothstep(0.0, 0.55, b), 0.75 * lobes);
			rim *= mix(0.40, 1.0, crease) * mix(1.0, 0.45 + 0.75 * rib * (0.7 + 0.3 * fine), bars);
			// Clear skin over the top of a bead
			rim = mix(rim, rim * 1.25 + 0.04, 0.6 * lobes * smoothstep(0.75, 1.0, b));
			rim = mix(rim, brown, 0.16 * algae * (1.0 - 0.5 * b));
			col = mix(disc, rim, on_ring);
			glow = mix(disc_glow * (0.78 + 0.22 * fine), mix(mix(tip_glow, body_glow, belt), disc_glow * 0.7, 0.65 * low) * mix(0.35, 1.0, crease), on_ring);
			ao = mix(1.0, 0.55, exp(-pow((v - 0.35) / 0.03, 2.0))) * mix(1.0, 0.30, smoothstep(0.74, 1.0, v));
			bump = mix(0.25 * fine + 0.3 * grain, lobes * b + 0.5 * bars * rib + 0.2 * fine, on_ring);
			bump_mm = mix(0.08, 0.10, on_ring);
			thin = 0.25;
			rough = 0.36;
		} else {
			// Fine lines run from the mouth out and down the skirt
			float rib = 0.5 + 0.5 * cos(TAU * 48.0 * turn);
			col = mix(disc_color, body_color, smoothstep(0.5, 0.9, v)) * (0.65 + 0.35 * rib) * (0.8 + 0.4 * patchy);
			col = mix(col, brown, 0.30 * algae);
			col *= 1.0 - 0.7 * (1.0 - smoothstep(0.01, 0.05, v));
			ao = mix(0.45, 0.8, smoothstep(0.4, 0.8, v)) * mix(1.0, 0.55, smoothstep(0.8, 1.0, v));
			glow = disc_glow * (0.4 + 0.6 * rib);
			bump = rib;
			bump_mm = 0.10;
		}
	} else {
		float up = v_skin.y;
		float own = v_seat.w;
		// Batteries of stinging cells: pale specks, in rings on the short tentacles of Caulastrea
		float specks = kind != 1
			? smoothstep(0.45, 0.8, noise3(v_mm * vec3(3.2, 4.5, 3.2))) * (0.6 + 0.4 * sin(v_mm.y * 9.0))
			: smoothstep(0.62, 0.85, noise3(v_mm * vec3(2.6, 1.8, 2.6)));
		float edge = 1.0 - abs(dot(normalize(NORMAL), VIEW));
		float end = part == 2 ? 1.0 : smoothstep(kind != 1 ? 0.90 : 0.94, 1.0, up);
		// Those of Caulastrea are clear, with the colour of the disc in them
		vec3 stem_color = (kind != 1 ? mix(body_color, disc_color, 0.35) * 0.9 + 0.05 : body_color) * (0.72 + 0.4 * own);
		// Algae live in the wall and show through clear skin; the edge is paler
		stem_color = mix(stem_color, brown, (kind != 1 ? 0.15 : 0.30) * algae * (1.0 - 0.7 * up));
		stem_color = mix(stem_color, stem_color * 1.7 + 0.05, 0.75 * edge * edge);
		stem_color += (kind != 1 ? 0.10 : 0.03) * specks * (tip_color + 0.2);
		float face = tip_face * (1.0 - smoothstep(0.30, 0.80, edge));
		col = mix(stem_color, mix(tip_color * (0.88 + 0.15 * specks), stem_color * 1.25, face), end);
		if (kind == 2) {
			col = mix(mix(disc_color, vec3(0.62, 0.58, 0.52), 0.6) * (0.75 + 0.3 * own), vec3(0.86, 0.86, 0.80), end);
		}
		glow = mix(body_glow * (0.55 + 0.45 * up + (kind != 1 ? 0.8 : 0.2) * specks), tip_glow * (1.0 - face), end);
		ao = kind != 1 ? mix(0.55, 1.0, smoothstep(0.0, 0.5, up)) : mix(0.28, 1.0, smoothstep(0.0, 0.75, up));
		thin = 0.75;
		rough = 0.30;
		bump = specks;
		bump_mm = kind != 1 ? 0.05 : 0.01;
	}
	float bleached = 1.0 - smoothstep(0.10, 0.75, health.x);
	col = mix(col, vec3(0.74, 0.70, 0.63), 0.75 * bleached);
	ao *= mix(0.45, 1.0, seat.w);

	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dFdx(bump) + cross(wn, dpdx) * dFdy(bump);
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-16) {
		vec3 g = clamp(sg / det * bump_mm * 0.001, vec3(-0.6), vec3(0.6));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	v_glow = glow * mix(0.4, 1.0, ao);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	BACKLIGHT = col * thin;
	ROUGHNESS = rough;
	SPECULAR = 0.25;
	EMISSION = col * ao * 0.02 * light_intensity;
}
