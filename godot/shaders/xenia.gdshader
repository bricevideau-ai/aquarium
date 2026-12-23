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
instance uniform vec3 tone : source_color = vec3(0.80, 0.72, 0.62);
// Symbiotic algae (1 = healthy), light left over by the neighbours
instance uniform vec2 health = vec2(1.0, 1.0);
// Beats since the start
uniform float beat_clock = 0.0;
uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
global uniform float fluor_excitation;

const float BODY_MM = 7.0;
const float TENTACLE_MM = 5.5;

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

// The current pushes heads over a little and carries the tentacles along (m)
vec3 pushed(vec3 at, float most, float half_speed) {
	if (water_motion_on < 0.5) {
		return vec3(0.0);
	}
	vec3 u = water_velocity_at(at).xyz;
	float speed = length(u);
	return u / max(speed, 1e-4) * most * (1.0 - exp(-speed / half_speed));
}

void vertex() {
	float part = UV.x;
	vec3 at = VERTEX;
	vec3 n = NORMAL;
	float h;
	vec3 stream = vec3(0.0);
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
			vec3 root = (MODEL_MATRIX * vec4(0.0, BODY_MM, 0.0, 1.0)).xyz;
			stream = pushed(root, 0.0016, 0.06) * s * s * (0.4 + 0.6 * base);
		} else if (part < 0.5) {
			// The body gives a little with every beat
			at.y *= 1.0 - 0.04 * (1.0 - base);
		}
	}
	vec3 w = (MODEL_MATRIX * vec4(at, 1.0)).xyz + stream;
	w += pushed(anchor + vec3(0.0, 0.02, 0.0), 0.0060, 0.09) * h * h;
	v_world_pos = w;
	n = normalize((MODEL_MATRIX * vec4(n, 0.0)).xyz);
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
