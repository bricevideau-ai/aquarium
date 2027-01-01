shader_type spatial;
render_mode depth_draw_opaque;

// Soft body of the procedural snails (reef_procgen::snail). COLOR = base skin colour (linear),
// UV2.x = region (0 skin, 0.2 sole, 0.4 tentacle, 0.5 siphon, 0.6 eye, 0.72 end of its stalk, 0.8 operculum), UV2.y = dorsal-ness, or
// the place along a tentacle or siphon (0 root, 1 tip). COLOR.a = how thick the foot is, 0 at its edge.

uniform float light_intensity : hint_range(0.0, 1.5) = 1.0;
// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;
uniform vec3 speckle_color : source_color = vec3(0.78, 0.74, 0.55);
uniform float speckle_amount = 0.6;
// How much individuals differ: brown, olive, pinkish and near-black animals of one species
uniform float colour_spread : hint_range(0.0, 1.0) = 0.0;

// Dark blotches run together over the skin, and dark rings across the snout and tentacles
uniform float blotches : hint_range(0.0, 1.0) = 0.0;
uniform vec3 blotch_color : source_color = vec3(0.16, 0.11, 0.07);
uniform float rings_on_head : hint_range(0.0, 1.0) = 0.0;
// Fine wavy dark lines over a pale skin, across the head and along the sides of the foot, and thin rings on the tentacles
uniform float fine_lines : hint_range(0.0, 1.0) = 0.0;

// A foot too large for its shell: drawn in under it at rest, stretched far behind it on the way
uniform float draws_in : hint_range(0.0, 1.0) = 0.0;
// How far it is stretched where no drape tells
uniform float stretched_still : hint_range(0.0, 1.0) = 0.5;
// Plain tentacles, reddish at the root and bluish at the tip
uniform float feelers : hint_range(0.0, 1.0) = 0.0;
// Grainy skin like sand, with a pale bluish margin round the foot
uniform float papillae : hint_range(0.0, 1.0) = 0.0;

// Half the length of the foot (m), and how lively the animal moves
uniform float half_length = 0.012;
uniform float liveliness = 1.0;

// The mouth of a grazer: how far ahead of the middle of the foot, and the radius of the round face
// around it, which it presses on the ground (m); radius 0 for none
uniform vec2 mouth = vec2(0.0);
// Where the head begins that turns from side to side: the roots of the tentacles, in half lengths
uniform float head_ahead = 1.0;
uniform vec3 lip_color : source_color = vec3(0.92, 0.79, 0.75);
uniform vec3 throat_color : source_color = vec3(0.62, 0.30, 0.33);
// Lick after lick takes 1.15 s in a filmed Turbo
const float RASP_S = 1.15;
// Muscle waves of the top snails run forward over the sole, the two halves of the foot in turn
uniform float pedal_waves : hint_range(0.0, 1.0) = 0.0;
// A wave is a third of the foot long, and carries it on by a fifth of its length
const float WAVES_ON_FOOT = 3.0;
const float STEP = 0.2;
// Way after which the walked distance starts again (snaildrape.rs)
const float WALK_WRAP_M = 0.7;
// How much of the light in the tank comes through the flesh to the sole
const float SHINES_THROUGH = 0.30;

#include "res://shaders/water_common.gdshaderinc"
#include "res://shaders/snail_drape.gdshaderinc"
#include "res://shaders/section_cut.gdshaderinc"
#include "res://shaders/noise.gdshaderinc"

varying vec3 v_local;
varying vec3 v_world_pos;
varying float v_jitter;
varying float v_variant;

// Skins that go with the shells of `stomatella` in reef-procgen/src/shell.rs: brown, green, wine red, near-black, olive, gold
const vec3 MORPHS[6] = {vec3(1.0), vec3(0.75, 1.15, 0.7), vec3(1.7, 0.75, 0.75), vec3(0.35, 0.32, 0.38), vec3(1.25, 1.15, 0.65), vec3(2.3, 1.9, 1.5)};
// Steps the foot has made, and how eagerly the mouth rasps
varying flat float v_steps;
varying flat float v_rasping;
// Height above the middle of the animal, in half lengths: on a pane the light comes from that side
varying float v_high;

void vertex() {
	v_local = VERTEX;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_jitter = INSTANCE_CUSTOM.g;
	v_variant = INSTANCE_CUSTOM.r;
	// The parts outside the shell are never still: the head searches from side to side and
	// stretches, the tail follows, tentacles feel about, and waves run along the edge of the foot
	float t = TIME + v_jitter * 90.0;
	float z = VERTEX.z / half_length;
	float edge = 1.0 - smoothstep(0.0, 0.10, VERTEX.y / half_length);
	bool feeler = (UV2.x > 0.3 && UV2.x < 0.45) || (UV2.x > 0.55 && UV2.x < 0.75);
	float ahead = max(z - 0.4, 0.0) / 0.6;
	float behind = max(-z - 0.4, 0.0) / 0.6;
	float search = sin(t * 0.9) * 0.65 + sin(t * 0.37 + 1.3) * 0.5;
	// The sole stays where it holds on while the head swings above and before it
	float free = max(smoothstep(0.05, 0.35, VERTEX.y / half_length), smoothstep(0.98, 1.10, z));
	// From the roots of the tentacles on, the head turns in one piece
	bool on_head = feeler && z > 0.55;
	float turning = on_head ? 1.0 : smoothstep(head_ahead - 0.25, head_ahead - 0.06, z) * free;
	ahead = max((on_head ? head_ahead : min(z, head_ahead)) - 0.4, 0.0) / 0.6;
	float walked = TIME * 0.003;
	float busy = 1.0;
	float stretched = stretched_still;
	if (draped) {
		walked = texelFetch(drape, ivec2(1, INSTANCE_ID), 0).a;
		busy = texelFetch(drape, ivec2(2, INSTANCE_ID), 0).a;
		stretched = texelFetch(drape, ivec2(3, INSTANCE_ID), 0).a;
	}
	v_steps = walked / (WALK_WRAP_M / round(WALK_WRAP_M / (STEP * 2.0 * half_length)));
	// Now and then it stops to chew
	float bout = fract(t / 23.0);
	v_rasping = busy * smoothstep(0.0, 0.02, bout) * (1.0 - smoothstep(0.88, 0.90, bout));
	vec3 move = vec3(0.0);
	bool siphon = UV2.x > 0.45 && UV2.x < 0.55;
	if (siphon) {
		// It turns to where the smell comes from
		ahead = 0.0;
		turning = 0.0;
		move = vec3(sin(t * 0.8), 0.25 * sin(t * 0.5 + 1.0), 0.3 * sin(t * 0.63 + 2.0)) * 0.16 * UV2.y * UV2.y;
	} else if (feeler) {
		float out_there = UV2.y * UV2.y;
		float side = VERTEX.x > 0.0 ? 1.0 : 0.0;
		float reach = z > 0.55 ? 0.17 : 0.035;
		float own = t * (1.7 + 0.5 * side) + side * 2.1 + min(z, 0.55) * 7.0;
		move = vec3(sin(own), 0.7 * sin(own * 0.71 + 1.0), 0.5 * sin(own * 0.53 + 2.0)) * reach * out_there;
	} else if (UV2.x < 0.3) {
		move.x += sign(VERTEX.x) * 0.013 * edge * sin(z * 11.0 + t * 3.2) * max(1.0 - z * z, 0.0);
	}
	move.x += 0.13 * search * ahead * ahead * free;
	move.z += 0.06 * sin(t * 0.61) * ahead * free;
	if (turning > 0.0) {
		float turn = 0.42 * search * liveliness * turning;
		float c = cos(turn);
		float s = sin(turn);
		vec2 from_neck = vec2(VERTEX.x / half_length, z - head_ahead);
		move.x += from_neck.x * (c - 1.0) + from_neck.y * s;
		move.z += from_neck.y * (c - 1.0) - from_neck.x * s;
		NORMAL.xz = vec2(NORMAL.x * c + NORMAL.z * s, NORMAL.z * c - NORMAL.x * s);
	}
	move.x += 0.08 * sin(t * 0.9 - 1.6) * behind * behind;
	VERTEX += move * half_length * liveliness;
	if (draws_in > 0.0) {
		// Out and in a little as it goes, each at its own pace
		stretched = clamp(stretched + 0.18 * sin(t * 0.23) * stretched, 0.0, 1.0);
		float head_out = mix(0.66, 1.06, stretched);
		float tail_out = mix(0.56, 1.30, stretched);
		float root = on_head ? head_ahead : min(z, head_ahead);
		VERTEX.z += half_length * draws_in * (z > 0.0 ? root * (head_out - 1.0) : z * (tail_out - 1.0));
		if (UV2.x > 0.55 && UV2.x < 0.75) {
			// The eyes sit on the neck, which is slender
			VERTEX.x -= sign(VERTEX.x) * 0.07 * half_length * draws_in;
			VERTEX.y -= 0.03 * half_length * draws_in;
		}
		// What is drawn in makes the foot no wider than the shell
		if (!feeler) {
			VERTEX.x *= mix(1.0, mix(0.84, 1.0, stretched), draws_in);
		} else {
			VERTEX.x -= sign(VERTEX.x) * (1.0 - stretched) * 0.05 * half_length * draws_in;
		}
	}
	if (draped) {
		// A buried snail draws in and stretches its siphon up through the sand
		float deep = texelFetch(drape, ivec2(0, INSTANCE_ID), 0).a;
		if (siphon) {
			VERTEX.y += deep * smoothstep(0.0, 0.7, UV2.y);
		} else {
			VERTEX *= 1.0 - 0.6 * smoothstep(0.0, 0.012, deep);
		}
	}
	if (draped && !siphon) {
		drape_body(VERTEX, NORMAL, half_length, INSTANCE_ID);
	}
	// Soft parts flatten against a pane
	VERTEX = (inverse(MODEL_MATRIX) * vec4(inside_glass((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz), 1.0)).xyz;
	v_high = (mat3(MODEL_MATRIX) * VERTEX).y / (half_length * length(MODEL_MATRIX[0].xyz));
	if (section_removed(MODEL_MATRIX[3].xyz)) {
		VERTEX = vec3(0.0);
	}
}

// The face at the end of the snout, seen from below: `q` from its middle, in radii, +y ahead. Pale
// lips around a pink pit with a slit, from which the tongue comes to lick the ground.
vec3 mouth_face(vec2 q, vec3 lips, out float height, out float wet) {
	float t = TIME + v_jitter * 90.0;
	float cycle = fract(t / RASP_S);
	float open = smoothstep(0.34, 0.52, cycle) * (1.0 - smoothstep(0.78, 0.98, cycle)) * v_rasping;
	float r = length(q);
	float around = atan(q.x, q.y);
	float folds = sin(around * 17.0 + 5.0 * noise3(vec3(q * 3.0, 4.0))) * noise3(vec3(q * 4.0, 9.0));
	// Lips gape and draw back as the tongue comes
	float pit = 1.0 - smoothstep(0.34 + 0.12 * open, 0.74 + 0.08 * open, r + 0.03 * folds);
	vec3 col = mix(lips, throat_color, pit * 0.85);
	// Small warts on the lips
	float warts = noise3(vec3(q * 11.0, 2.0)) - 0.5;
	col *= 1.0 + 0.16 * warts * (1.0 - pit);
	col *= 1.0 - 0.13 * (0.5 - 0.5 * folds) * smoothstep(0.15, 0.4, r) * (1.0 - smoothstep(0.75, 0.95, r));
	height = -0.8 * pit + 0.06 * folds * pit;
	// The gape opens ahead and closes towards the foot, as the tongue is drawn in
	float back = smoothstep(0.52, 0.95, cycle);
	vec2 from_gape = q - vec2(0.0, mix(0.08, -0.10, back) * open);
	vec2 size = vec2(0.035 + 0.38 * open, 0.26 + 0.20 * open);
	float gape = length(from_gape / size);
	float inside = 1.0 - smoothstep(0.85, 1.05 + 0.3 * (1.0 - open), gape);
	vec3 dark = throat_color * throat_color * 0.35;
	col = mix(col, dark, inside * 0.9);
	// The tongue fills it, with the pale toothed ribbon along its middle
	float tongue = (1.0 - smoothstep(0.62, 0.84, gape)) * smoothstep(0.25, 0.7, open);
	float ribbon = 1.0 - smoothstep(0.10, 0.17, abs(from_gape.x));
	float rows = (q.y + 0.5 * back) * 45.0 + 20.0 * abs(from_gape.x);
	// Rows of teeth, too fine to be seen from afar
	float teeth = 0.5 + 0.5 * sin(rows) * (1.0 - smoothstep(0.6, 1.6, fwidth(q.y) * 45.0));
	vec3 flesh = mix(throat_color, lips, 0.55);
	col = mix(col, mix(flesh, vec3(0.85, 0.74, 0.66) * mix(0.85, 1.1, teeth), ribbon * 0.45), tongue);
	height += tongue * (0.7 + 0.12 * teeth * ribbon);
	wet = max(tongue, inside);
	return col;
}

void fragment() {
	float region = UV2.x;
	vec3 lp = v_local * 1000.0;
	vec3 col = COLOR.rgb;
	float rough = 0.48;
	float sss = 0.35;
	float bump_h = 0.0;
	float through = 0.0;
	vec2 on_face = (v_local.xz - vec2(0.0, mouth.x)) / max(mouth.y, 1e-5);
	bool face = mouth.y > 0.0 && region < 0.3 && v_local.y < 0.5 * mouth.y && length(on_face) < 1.2;
	if (region < 0.1 || (region > 0.3 && region < 0.55)) {
		// Skin: mottled, with pale speckles and a fine wrinkled texture
		float mott = noise3(lp * 0.9 + v_jitter * 11.0);
		vec3 tint = MORPHS[int(v_variant + 0.5) % 6];
		col *= mix(vec3(1.0), tint, colour_spread);
		// Blotches run together into a marbled skin
		float marble = smoothstep(0.35, 0.65, noise3(lp * 0.55 + 3.0 + v_jitter * 23.0) * 0.6 + noise3(lp * 1.7) * 0.4);
		col *= mix(1.0, mix(0.45, 1.9, marble), colour_spread);
		col *= mix(0.65, 1.35, mott);
		float patchy = noise3(lp * 0.75 + 5.0 + v_jitter * 31.0) * 0.65 + noise3(lp * 2.3) * 0.35;
		col = mix(col, blotch_color * blotch_color, blotches * smoothstep(0.46, 0.60, patchy));
		float snout = smoothstep(0.85, 1.05, lp.z / (half_length * 1000.0)) * step(region, 0.1);
		float lines = smoothstep(0.35, 0.65, 0.5 + 0.5 * sin(lp.z * 9.0 + 2.0 * noise3(lp * 1.5)));
		col *= mix(1.0, 0.30 + 0.70 * lines, rings_on_head * snout * UV2.y);
		if (fine_lines > 0.0 && region < 0.1) {
			// So many to the length of the animal, by eye
			vec3 at = v_local / half_length;
			float wave = noise3(at * 5.0 + v_jitter * 13.0) * 9.0 + noise3(at * 17.0) * 2.5;
			float on_neck = smoothstep(0.55, 0.8, at.z);
			float line = 0.5 + 0.5 * sin(mix(at.y * 70.0 + at.z * 30.0, at.z * 150.0, on_neck) + wave);
			// Broken up on the foot
			line *= mix(smoothstep(0.25, 0.5, noise3(at * 9.0 + 4.0)), 1.0, on_neck);
			col *= mix(1.0, 0.03, fine_lines * smoothstep(0.40, 0.60, line));
		}
		float spk = smoothstep(0.83, 0.90, noise3(lp * 3.2 + 7.0));
		col = mix(col, speckle_color * 0.6, spk * speckle_amount * UV2.y);
		if (region > 0.3 && region < 0.45) {
			// Banded tentacles
			float band = mix(0.45, 1.5, smoothstep(0.25, 0.6, abs(fract(UV2.y * 15.0) - 0.5) * 2.0));
			float thin = mix(0.06, 1.35, smoothstep(0.25, 0.45, abs(fract(UV2.y * 22.0) - 0.5) * 2.0));
			vec3 plain = mix(vec3(0.30, 0.055, 0.05), vec3(0.13, 0.13, 0.26), smoothstep(0.15, 0.85, UV2.y));
			col = mix(col * mix(band, thin, fine_lines), plain * mix(0.8, 1.15, noise3(lp * 6.0)), feelers * step(0.55, v_local.z / half_length));
		}
		bump_h = noise3(lp * 5.0) * 0.6 + noise3(lp * 13.0) * 0.3;
		if (papillae > 0.0 && region < 0.1) {
			float knobs = smoothstep(0.45, 0.80, noise3(lp * 4.5 + 1.0));
			float flecks = noise3(lp * 1.1 + 9.0);
			col *= mix(1.0, mix(0.55, 2.1, knobs * (0.35 + flecks)), papillae);
			bump_h += 1.5 * knobs * papillae;
			float margin = 1.0 - smoothstep(0.010, 0.045, v_local.y / half_length);
			col = mix(col, vec3(0.36, 0.40, 0.50), 0.7 * margin * papillae);
		}
	} else if (region < 0.3) {
		// Sole: smooth, pale, slightly translucent
		sss = 0.6;
		rough = 0.45;
		bump_h = noise3(lp * 6.0) * 0.2;
		through = 1.0;
		float thick = COLOR.a;
		// Fine mottling of glands and muscle under the surface, and the furrow between the halves
		col *= mix(0.90, 1.08, noise3(lp * 0.7 + v_jitter * 17.0)) * mix(0.95, 1.05, noise3(lp * 3.5));
		float s = v_local.z / half_length;
		float furrow = exp(-pow(v_local.x / (0.012 * half_length), 2.0)) * smoothstep(0.98, 0.8, abs(s));
		float half_step = v_local.x > 0.0 ? 0.5 : 0.0;
		float swell = 0.5 + 0.5 * cos(6.2832 * (0.5 * s * WAVES_ON_FOOT - v_steps + half_step));
		// The part that is lifted and moves on is narrow and a little darker, the rest holds fast
		swell = pow(swell, 3.0) * smoothstep(0.1, 0.6, thick) * pedal_waves;
		col *= 1.0 - 0.20 * swell;
		col *= 1.0 - 0.30 * furrow * pedal_waves;
		bump_h += 1.2 * swell - 0.8 * furrow * pedal_waves;
		// Fullest where the foot is thin, and on the side that the light falls on; the thick middle,
		// with the guts above it, is a little rosier
		float edge = 1.0 - thick;
		through *= 1.0 + 0.35 * edge + 0.9 * edge * edge * max(v_high, 0.0);
		col *= mix(vec3(1.0), vec3(0.90, 0.80, 0.78), thick);
	} else if (region > 0.69 && region < 0.75) {
		// Pale end of an eye stalk
		rough = 0.35;
	} else if (region < 0.7) {
		// Eye: glossy black
		col = vec3(0.004);
		rough = 0.08;
		sss = 0.0;
	} else {
		// Corneous operculum: amber-brown with concentric growth rings
		float rings = sin(UV.y * 110.0) * 0.5 + 0.5;
		col *= mix(0.75, 1.25, rings);
		rough = 0.25;
		sss = 0.15;
		bump_h = rings * 0.4;
	}
	if (face) {
		float r = length(on_face);
		float wet;
		// Rounded off at the rim
		vec3 lips = lip_color * mix(1.0, 0.62, smoothstep(0.80, 1.05, r));
		vec3 seen = mouth_face(on_face, lips, bump_h, wet);
		// Below, the face; further up, the skin of the snout
		float below = 1.0 - smoothstep(0.15, 0.40, v_local.y / mouth.y);
		col = mix(col, seen, below);
		rough = mix(rough, 0.22, wet);
		bump_h *= 3.0;
		through = below;
	}
	vec3 dpdx = dFdx(v_world_pos);
	vec3 dpdy = dFdy(v_world_pos);
	float dhx = dFdx(bump_h);
	float dhy = dFdy(bump_h);
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 sg = cross(dpdy, wn) * dhx + cross(wn, dpdx) * dhy;
	float det = dot(dpdx, cross(dpdy, wn));
	if (abs(det) > 1e-14) {
		vec3 g = clamp(sg / det * 0.00004, vec3(-0.4), vec3(0.4));
		NORMAL = normalize((VIEW_MATRIX * vec4(normalize(wn - g), 0.0)).xyz);
	}
	float depth = max(water_surface_y - v_world_pos.y, 0.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - v_world_pos);
	float tint = clamp((cam_dist - 0.30) * 0.10 + depth * 0.10, 0.0, 0.16);
	col = mix(col, vec3(0.015, 0.065, 0.13), tint);
	ALBEDO = col;
	ROUGHNESS = rough;
	SPECULAR = 0.5;
	CLEARCOAT = 0.15;
	CLEARCOAT_ROUGHNESS = 0.3;
	SSS_STRENGTH = sss;
	through *= 1.0 + 0.3 * v_high;
	EMISSION = col * (0.02 * light_intensity + through * SHINES_THROUGH * lamp_light);
}
