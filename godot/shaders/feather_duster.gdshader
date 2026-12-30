shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Feather duster worm (reef_procgen::settled::feather_duster_mesh has the meaning of UV and UV2). The unit of its
// transform is the width of the open crown. `ease`: 1 = crown spread, 0 = drawn into the tube.
#define OWN_VERTEX
#define GLOW_FACING(ndl) (0.4 + 0.6 * abs(ndl))
#include "res://shaders/mat_coral.gdshaderinc"

// Random number, and how much of its crown has grown back
instance uniform vec2 seat = vec2(0.5, 1.0);
uniform vec3 band_color : source_color = vec3(0.30, 0.10, 0.05);
uniform vec3 pale_color : source_color = vec3(0.80, 0.68, 0.50);
// Bands along a ray, and how sharply they stand out
uniform float bands = 5.0;
uniform float contrast = 0.8;
uniform vec3 drift = vec3(0.0);

varying vec4 v_skin;
varying vec3 v_local;

// Tube: how far it stands out and its radius; the body of the worm inside; length of a ray
const float TUBE_L = 0.50;
const float TUBE_R = 0.085;
const float MOUTH_R = 0.050;
const float RAY_L = 0.56;

// Middle of the tube at height `y`
vec3 stalk(float y) {
	float a = TAU * seat.x;
	float t = y / TUBE_L;
	return vec3(0.10 * cos(a) * t * t, y, 0.10 * sin(a) * t * t) + 0.018 * vec3(sin(5.0 * t + a), 0.0, cos(4.0 * t + 2.0 * a)) * t;
}

void vertex() {
	float unit = length(MODEL_MATRIX[1].xyz);
	vec3 p;
	vec3 n;
	float own = hash21(vec2(UV2.x * 57.0 + 3.0, UV2.y * 7.0 + seat.x * 91.0));
	if (UV.x < 0.5) {
		// Thin mud wall, turned in at the mouth
		float v = UV.y;
		float y = mix(-0.05, TUBE_L, min(v * 1.08, 1.0));
		float inside = smoothstep(0.93, 1.0, v);
		float lump = 0.010 * (noise3(vec3(VERTEX.xz * 2.0, v * 14.0) + 9.0 * seat.x) - 0.5) + 0.004 * sin(v * 95.0 + 4.0 * noise3(vec3(VERTEX.xz, v * 5.0)));
		float r = TUBE_R * mix(1.12, 0.95, smoothstep(0.0, 0.3, v)) + lump - 0.022 * inside;
		p = stalk(y) + vec3(VERTEX.x, 0.0, VERTEX.z) * r - vec3(0.0, 0.10 * smoothstep(0.96, 1.0, v), 0.0);
		n = v < 0.97 ? VERTEX : -VERTEX;
		p.xz *= 1.0;
		v_skin = vec4(v, UV2.x, 0.0, own);
	} else {
		float out_by = clamp(ease, 0.0, 1.0);
		float spread = smoothstep(0.30, 1.0, out_by);
		float grown = mix(0.12, 1.0, seat.y);
		float len = RAY_L * grown * mix(0.78, 1.10, fract(own * 5.3));
		// Two half circles, each wound in a little at its ends
		float q = UV2.x;
		float half_turn = PI * (q - 0.5) * 1.12;
		float turn = half_turn + PI * UV2.y + 0.6 * seat.x * TAU;
		float wound = pow(abs(2.0 * q - 1.0), 3.0);
		vec3 way_out = vec3(cos(turn), 0.0, sin(turn));
		vec3 side_way = vec3(-way_out.z, 0.0, way_out.x);
		// Every other ray stands steeper, so that they fill a bowl
		float steep = mod(floor(q * 51.0 + 0.5), 2.0);
		float tilt = mix(1.36, 0.92, steep) - 0.35 * wound + 0.34 * (own - 0.5);
		vec3 u = water_motion_on > 0.5 ? current_at((MODEL_MATRIX * vec4(0.45 * way_out + vec3(0.0, TUBE_L + 0.2, 0.0), 1.0)).xyz, 1.0) : drift;
		u = transpose(mat3(MODEL_MATRIX)) * u / unit;
		float speed = length(u);
		vec3 with_it = speed > 1e-5 ? u / speed : vec3(0.0, 1.0, 0.0);
		float push = 0.55 * (1.0 - exp(-speed / 0.10));
		vec3 at = stalk(TUBE_L) + MOUTH_R * way_out - vec3(0.0, 0.05 + (1.0 - out_by) * (len + 0.02), 0.0);
		vec3 way = vec3(0.0, 1.0, 0.0);
		float along = UV.y * len;
		const int STEPS = 8;
		for (int i = 0; i <= STEPS; i++) {
			float s = (i < STEPS ? along * (float(i) + 0.5) / float(STEPS) : along) / len;
			// Up out of the tube, over, and up again at the end
			float t = spread * (tilt * smoothstep(-0.10, 0.40, s) - mix(0.75, 0.25, steep) * smoothstep(0.45, 1.0, s));
			vec3 l = way_out * sin(t) + vec3(0.0, cos(t), 0.0) + side_way * 0.30 * spread * sin(2.6 * s + 9.0 * own) * s;
			way = normalize(mix(normalize(l), with_it, push * spread * s * s));
			if (i < STEPS) {
				at += way * along / float(STEPS);
			}
		}
		vec3 side = normalize(side_way - way * dot(side_way, way));
		vec3 up = cross(side, way);
		if (dot(up, vec3(0.0, 1.0, 0.0)) < 0.0 && spread > 0.5) {
			up = -up;
		}
		if (UV.x < 1.5) {
			float r = mix(0.0060, 0.0022, UV.y) * mix(0.5, 1.0, grown) * smoothstep(0.0, 0.02, 1.0 - UV.y);
			vec3 ray = side * VERTEX.x + up * VERTEX.z;
			p = at + ray * r;
			n = ray;
			v_skin = vec4(UV.y, 0.0, 0.0, own);
		} else {
			// Barbs fold along the ray as it draws in, and beat a little
			float fold = mix(0.12, 1.0, spread) * grown;
			float beat = 0.10 * sin(sway_clock * 1.7 + 30.0 * UV.y + 20.0 * own) * COLOR.r;
			p = at + side * VERTEX.x * fold + way * VERTEX.y * grown + up * (VERTEX.z * fold + beat * abs(VERTEX.x));
			n = normalize(up - side * sign(VERTEX.x) * 0.35);
			v_skin = vec4(UV.y, COLOR.r, 1.0, own);
		}
	}
	v_local = p;
	v_seat = vec4(seat, 1.0, own);
	v_open = ease;
	v_disc = VERTEX.xz;
	vec3 at = (MODEL_MATRIX * vec4(p, 1.0)).xyz;
	v_world_pos = at;
	if (section_removed(anchor)) {
		at = vec3(0.0);
	}
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(normalize(mat3(MODEL_MATRIX) * n), 0.0)).xyz);
	v_caustic = water_motion_on > 0.5 ? water_caustic_at(v_world_pos) : 1.0;
}

void fragment() {
	vec3 col;
	float ao;
	float rough = 0.6;
	float thin = 0.1;
	if (UV.x < 0.5) {
		// Leather with mud and bits of sand in it
		float grain = noise3(v_local * 120.0);
		float coarse = noise3(v_local * 26.0 + 9.0 * seat.x);
		col = mix(vec3(0.21, 0.17, 0.12), vec3(0.40, 0.34, 0.26), coarse) * (0.65 + 0.6 * grain);
		col = mix(col, vec3(0.62, 0.58, 0.50), 0.6 * smoothstep(0.74, 0.86, noise3(v_local * 210.0)));
		float ring = 0.5 + 0.5 * sin(v_skin.x * 95.0 + 5.0 * coarse);
		col *= 0.78 + 0.22 * ring;
		ao = mix(0.55, 1.0, smoothstep(0.05, 0.3, v_skin.x)) * (1.0 - 0.95 * smoothstep(0.94, 0.985, v_skin.x));
		rough = 0.92;
	} else {
		float v = v_skin.x;
		float own = v_skin.w;
		// Bands lie on neighbouring rays at nearly the same height, so that they make rings
		float wave = 0.5 + 0.5 * cos(TAU * bands * (v + 0.018 * (own - 0.5)) + 2.0);
		float patchy = noise3(vec3(v * 7.0, own * 3.0, 20.0 * seat.x));
		float dark = smoothstep(0.30, 0.62, wave * 0.8 + 0.3 * patchy);
		dark = mix(0.45, dark, contrast);
		// The heart of the crown is dark, the ends are pale
		dark = max(dark, 0.9 * (1.0 - smoothstep(0.10, 0.30, v)));
		dark *= 1.0 - 0.6 * smoothstep(0.86, 1.0, v);
		col = mix(pale_color, band_color, dark);
		if (v_skin.z < 0.5) {
			// The shaft is paler
			col = mix(col, pale_color * 1.15, 0.55);
		} else {
			col *= mix(0.80, 1.12, v_skin.y);
		}
		ao = mix(0.30, 1.0, smoothstep(0.02, 0.45, v));
		thin = 0.7;
	}
	ao *= mix(0.5, 1.0, health.y);
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.40) * 0.13 + depth * 0.12, 0.0, 0.18) * water_motion_on;
	v_glow = vec3(0.0);
	ALBEDO = mix(col * ao, vec3(0.010, 0.055, 0.12), tint);
	BACKLIGHT = col * thin;
	ROUGHNESS = rough;
	SPECULAR = 0.2;
	EMISSION = col * ao * 0.02 * light_intensity;
}
