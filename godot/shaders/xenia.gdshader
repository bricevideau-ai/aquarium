shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Pulsing Xenia: the stalk of a head (reef_procgen::mat_coral), or its polyps (::xenia), which open and close
// their eight feathered tentacles. UV = (part, place along it); of a polyp (mm, mouth towards +Y)
// UV2 = (angle of the tentacle / turn, place along the pinnule), and tentacle vertices hold
// (sideways, along, up) from the middle of the tentacle. INSTANCE_CUSTOM = (random, height on the
// stalk, size, random).
//
// The beat follows Samson et al. 2019 (J. Exp. Biol. 222): the tentacles close in 28% of a beat
// with the tips trailing, open again in 43% and then rest wide open. Each polyp keeps its own time.

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"

instance uniform vec3 anchor;
// From the anchor to the crown (m)
instance uniform vec3 stem = vec3(0.0, 0.02, 0.0);
instance uniform vec3 tone : source_color = vec3(0.80, 0.72, 0.62);
// Symbiotic algae (1 = healthy), light left over by the neighbours
instance uniform vec2 health = vec2(1.0, 1.0);
// Beats since the start
uniform float beat_clock = 0.0;
// Seconds since the start
uniform float sway_clock = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
global uniform float fluor_excitation;

const float BODY_MM = 11.0;
const float TENTACLE_MM = 6.0;

varying vec3 v_world_pos;
varying vec4 v_seat;
varying float v_open;
varying vec2 v_disc;
varying float v_caustic;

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

// It has no skeleton to speak of, so that it lies over in the slightest current, like tall grass
// in the wind: how far (radians) and at what speed (m/s) the stalk of a head, a polyp and an arm
// have gone 63% of the way. Assumed, by eye.
const vec2 STALK_LEAN = vec2(0.90, 0.055);
const vec2 POLYP_LEAN = vec2(1.15, 0.045);
const vec2 ARM_LEAN = vec2(1.00, 0.040);

// Eddies smaller than the live flow resolves, shed by the rock and the heads: up to this share of
// the current, a little wider than a head, and carried along by it, so that waves run through the
// stand, though never faster than `EDDY_SPEED`: water is slowed among the heads, and soft flesh
// follows it lazily. They are drawn, not solved.
const float EDDIES = 0.55;
const float EDDY_WAVE = 0.07;
const float EDDY_LIFE = 6.0;
const float EDDY_SPEED = 0.035;

vec3 current_at(vec3 at) {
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
	return u + 0.7 * EDDIES * speed * gust;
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

void vertex() {
	float part = UV.x;
	vec3 at = VERTEX;
	vec3 n = NORMAL;
	float h;
	// Root and way of an arm (mm)
	vec3 arm = vec3(0.0);
	vec3 arm_way = vec3(0.0, 1.0, 0.0);
	float arm_at = 0.0;
	v_open = 1.0;
	v_disc = VERTEX.xz;
	if (part > 3.5) {
		h = min(UV.y * 1.25, 1.0);
		v_seat = vec4(0.5, h, 1.0, 0.5);
	} else {
		v_seat = INSTANCE_CUSTOM;
		h = v_seat.y;
		// Its own pace and moment; now and then one pauses, wide open
		float t = beat_clock * (0.88 + 0.24 * v_seat.w) + 37.0 * v_seat.x;
		bool rests = hash21(vec2(floor(t / 12.0), 91.7 * v_seat.x)) < 0.05;
		float base = rests ? 1.0 : opened(t);
		float tip = rests ? 1.0 : opened(t - 0.07);
		v_open = base;
		if (part > 1.5) {
			float own = hash21(vec2(UV2.x * 8.0, v_seat.x * 53.0));
			float a = UV2.x * TAU;
			vec3 radial = vec3(cos(a), 0.0, sin(a));
			vec3 side = vec3(-sin(a), 0.0, cos(a));
			// Angle from the axis at the root and at the tip: the tentacle is an arc between them
			float t0 = mix(0.20, 1.22 + 0.16 * (own - 0.5), base);
			float t1 = mix(-0.12, 1.75 + 0.45 * (own - 0.5), tip);
			float s = UV.y;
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
			at = vec3(0.0, BODY_MM - 0.15, 0.0) + radial * (1.05 + TENTACLE_MM * arc.x)
				+ vec3(0.0, TENTACLE_MM * arc.y, 0.0) + side * q.x + along * q.y + up * q.z;
			n = side * NORMAL.x + along * NORMAL.y + up * NORMAL.z;
			arm = vec3(0.0, BODY_MM - 0.15, 0.0) + radial * 1.05;
			arm_way = radial * sin(t0) + vec3(0.0, cos(t0), 0.0);
			arm_at = TENTACLE_MM * s;
		} else if (part < 0.5) {
			// The body gives a little with every beat
			at.y *= 1.0 - 0.04 * (1.0 - base);
		}
	}
	vec3 w = (MODEL_MATRIX * vec4(at, 1.0)).xyz;
	n = normalize((MODEL_MATRIX * vec4(n, 0.0)).xyz);
	float len = max(length(stem), 1e-4);
	vec3 axis = stem / len;
	vec3 seat = MODEL_MATRIX[3].xyz;
	vec3 from;
	vec3 to;
	// The head bends with all that stands on it,
	vec3 u = current_at(anchor + stem * 1.3);
	float y = dot((part < 3.5 ? seat : w) - anchor, axis);
	mat3 turned = bend(anchor, axis, len, y, u, STALK_LEAN, from, to);
	w = to + turned * (w - from);
	n = turned * n;
	if (part < 3.5) {
		// each polyp on it in the water around it, no two alike,
		vec3 up = MODEL_MATRIX[1].xyz;
		float mm = max(length(up), 1e-7);
		u = current_at(seat + up * BODY_MM);
		seat = to + turned * (seat - from);
		up = turned * up / mm;
		vec3 root = to + turned * ((MODEL_MATRIX * vec4(arm, 1.0)).xyz - from);
		vec3 way = turned * normalize(mat3(MODEL_MATRIX) * arm_way);
		bool is_arm = part > 1.5;
		y = is_arm ? mm * BODY_MM : dot(w - seat, up);
		mat3 again = bend(seat, up, mm * BODY_MM, y, u, POLYP_LEAN * vec2(0.75 + 0.5 * v_seat.w, 1.0), from, to);
		w = to + again * (w - from);
		n = again * n;
		if (is_arm) {
			// and its arms from their roots
			root = to + again * (root - from);
			way = again * way;
			float reach = mm * TENTACLE_MM;
			again = bend(root, way, reach, mm * arm_at, u, ARM_LEAN * mix(0.5, 1.0, v_open), from, to);
			w = to + again * (w - from);
			n = again * n;
		}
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
	vec3 pale = vec3(0.62, 0.55, 0.45);
	// Its algae colour the flesh brown, most where the light is
	vec3 brown = tone * vec3(0.36, 0.27, 0.17);
	vec3 col;
	float thin = 0.0;
	float bump = 0.0;
	float ao = 1.0;
	if (part == 4) {
		vec3 lp = v_world_pos * 1000.0;
		float grain = noise3(lp * 1.7);
		bump = grain + 0.6 * noise3(lp * 4.0);
		col = mix(tone, pale, 0.30 + 0.25 * noise3(lp * 0.35));
		col = mix(col, brown * 1.25, 0.35 * algae * UV.y * UV.y);
		col *= 0.90 + 0.18 * grain;
		// Deep among the polyps, and in the shade of the crown
		ao = mix(1.0, 0.50, smoothstep(0.62, 0.85, UV.y)) * mix(0.6, 1.0, smoothstep(0.0, 0.12, UV.y));
		thin = 0.25;
	} else if (part == 0) {
		col = mix(mix(tone, pale, 0.35), brown * 1.3, 0.45 * algae * UV.y);
		ao = mix(0.35, 0.95, UV.y);
		thin = 0.5;
	} else if (part == 1) {
		// The disc, with the eight partitions behind it, and the mouth
		float lines = 0.5 + 0.5 * cos(atan(v_disc.y, v_disc.x + 1e-6) * 8.0);
		col = mix(brown * 1.15, mix(tone, pale, 0.5), 0.35 * lines);
		col = mix(col, vec3(0.20, 0.14, 0.10), smoothstep(0.80, 1.0, UV.y) * 0.7);
		ao = mix(0.45, 0.9, v_open);
		thin = 0.3;
	} else if (part == 2) {
		col = mix(mix(tone, pale, 0.35), brown * 1.25, 0.55 * algae);
		if (UV2.y > 0.3) {
			// Seen from afar the ribbon stands for the stem and its pinnules
			col = mix(col, brown, 0.25 * algae);
		}
		ao = mix(0.60, 1.0, UV.y);
		thin = 0.6;
	} else {
		// Pinnules: brown with algae, pale blunt ends
		col = mix(mix(tone, pale, 0.2), brown, 0.70 * algae);
		col = mix(col, mix(tone, pale, 0.6), 0.55 * UV2.y * UV2.y);
		ao = mix(0.70, 1.0, UV2.y);
		thin = 0.8;
	}
	col *= 0.70 + 0.20 * v_seat.w;
	// Bleached flesh is white and glassy
	col = mix(col, vec3(0.80, 0.80, 0.78), 0.85 * (1.0 - smoothstep(0.10, 0.75, health.x)));
	ao *= mix(0.6, 1.0, health.y);
	vec3 nrm = FRONT_FACING ? NORMAL : -NORMAL;
	if (part == 4) {
		vec3 dpdx = dFdx(VERTEX);
		vec3 dpdy = dFdy(VERTEX);
		vec3 r1 = cross(dpdy, nrm);
		vec3 r2 = cross(nrm, dpdx);
		float det = dot(dpdx, r1);
		if (abs(det) > 1e-14) {
			vec3 g = (r1 * dFdx(bump) + r2 * dFdy(bump)) / det * 0.00006;
			nrm = normalize(nrm - clamp(g, vec3(-0.35), vec3(0.35)));
		}
	}
	NORMAL = nrm;
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	ROUGHNESS = 0.48;
	SPECULAR = 0.35;
	BACKLIGHT = thin * mix(vec3(1.0), vec3(1.05, 0.88, 0.62), algae);
	EMISSION = col * ao * 0.02 * light_intensity;
}

void light() {
	float ndl = dot(NORMAL, LIGHT);
	vec3 radiance = LIGHT_COLOR * ATTENUATION * v_caustic;
	// Soft, translucent flesh: light wraps round it and comes through
	float wrap = max((ndl + 0.25) / 1.25, 0.0);
	DIFFUSE_LIGHT += radiance * (wrap + max(-ndl, 0.0) * BACKLIGHT * 0.6) / PI;
	// No green or cyan protein is drawn: only the chlorophyll of its algae glows, deep red
	DIFFUSE_LIGHT += vec3(0.022, 0.0, 0.0005) * max(radiance.r, max(radiance.g, radiance.b))
		* fluor_excitation * abs(ndl) / PI / max(ALBEDO, vec3(0.002));
	vec3 h = normalize(VIEW + LIGHT);
	float a = max(ROUGHNESS * ROUGHNESS, 0.002);
	float ndh = clamp(dot(NORMAL, h), 0.0, 1.0);
	float dd = ndh * ndh * (a * a - 1.0) + 1.0;
	float d = a * a / (PI * dd * dd);
	float f = 0.03 + 0.97 * pow(1.0 - clamp(dot(LIGHT, h), 0.0, 1.0), 5.0);
	SPECULAR_LIGHT += radiance * max(ndl, 0.0) * d * f * 0.25 * SPECULAR_AMOUNT;
}
