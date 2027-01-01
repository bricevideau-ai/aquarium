#[compute]
#version 450

// How much of the light from all around reaches what is seen: less in hollows and where things
// touch. Only needs the depth of the picture, at half its size. Godot's own version (SSAO) needs the
// normals as well and draws the whole scene once more to get them; here they follow from the depth.
// Three passes: distances at half the size, which are quicker to look up; the shade, from a different turn of the
// samples in each of 4 x 4 pixels; and the mean over 4 x 4 pixels at the same depth, which evens those turns out.

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

// Depth of the picture in the first pass, then the distances
layout(set = 0, binding = 0) uniform sampler2D depth_tex;
// r: share of the light that is left, g: distance from the camera (m)
layout(set = 0, binding = 1, rg16f) uniform restrict writeonly image2D shade_img;
layout(set = 0, binding = 2) uniform sampler2D shade_tex;
layout(set = 0, binding = 3, r32f) uniform restrict writeonly image2D away_img;

layout(push_constant, std430) uniform Params {
	ivec2 size;
	int pass; // 0 = distances, 1 = shade, 2 = even out
	float reach; // how far away things shade (m)
	vec4 lens; // view x and y at 1 m of distance: scale, then offset
	vec2 depth; // distance = x / (depth + y)
	float strength;
	float texels; // width of something 1 m wide, 1 m away (pixels of this picture)
} pc;

const int SAMPLES = 8;
const float TURNS = 3.0;
const float MOST_TEXELS = 48.0;
// Nothing is drawn that far off (m)
const float FARTHEST = 50.0;

float away(ivec2 p) {
	return texelFetch(depth_tex, clamp(p, ivec2(0), pc.size - 1), 0).r;
}

vec3 place(ivec2 p, float dist) {
	vec2 ndc = (vec2(p) * 2.0 + 0.5) / vec2(pc.size * 2) * 2.0 - 1.0;
	return vec3((ndc * pc.lens.xy + pc.lens.zw) * dist, dist);
}

vec3 place(ivec2 p) {
	return place(p, away(p));
}

void main() {
	ivec2 p = ivec2(gl_GlobalInvocationID.xy);
	if (p.x >= pc.size.x || p.y >= pc.size.y) {
		return;
	}
	if (pc.pass == 0) {
		float d = texelFetch(depth_tex, p * 2, 0).r;
		imageStore(away_img, p, vec4(pc.depth.x / max(d + pc.depth.y, 1e-6)));
		return;
	}
	if (pc.pass == 2) {
		vec2 here = texelFetch(shade_tex, p, 0).rg;
		float sum = 0.0;
		float all = 0.0;
		// Four by four pixels, four at a time
		for (int k = 0; k < 4; k++) {
			vec2 corner = (vec2(p + 2 * ivec2(k & 1, k >> 1)) - 1.0) / vec2(pc.size);
			vec4 s = textureGather(shade_tex, corner, 0);
			vec4 g = textureGather(shade_tex, corner, 1);
			vec4 w = max(1.0 - abs(g - here.g) / (0.25 * pc.reach), 0.0);
			sum += dot(w, s);
			all += dot(w, vec4(1.0));
		}
		imageStore(shade_img, p, vec4(all > 0.0 ? sum / all : here.r, here.g, 0.0, 0.0));
		return;
	}
	float dist = away(p);
	if (dist > FARTHEST) {
		imageStore(shade_img, p, vec4(1.0, dist, 0.0, 0.0));
		return;
	}
	vec3 at = place(p, dist);
	// The neighbour that is nearer in depth is the one on the same surface
	vec3 l = at - place(p - ivec2(1, 0));
	vec3 r = place(p + ivec2(1, 0)) - at;
	vec3 u = at - place(p - ivec2(0, 1));
	vec3 d = place(p + ivec2(0, 1)) - at;
	vec3 normal = normalize(cross(abs(l.z) < abs(r.z) ? l : r, abs(u.z) < abs(d.z) ? u : d));
	normal *= -sign(dot(normal, at));

	float wide = min(pc.reach * pc.texels / dist, MOST_TEXELS);
	// Each of 4 x 4 pixels its own turn, in an order that spreads them out
	int cell = (p.x & 3) + 4 * (p.y & 3);
	const int ORDER[16] = int[](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
	float turn = (float(ORDER[cell]) + 0.5) / 16.0;
	float sum = 0.0;
	for (int i = 0; i < SAMPLES; i++) {
		float t = (float(i) + turn) / float(SAMPLES);
		float a = 6.2831853 * (t * TURNS + turn);
		ivec2 q = p + ivec2(round(vec2(cos(a), sin(a)) * max(t * wide, 1.0)));
		if (q.x < 0 || q.y < 0 || q.x >= pc.size.x || q.y >= pc.size.y) {
			continue;
		}
		vec3 v = place(q) - at;
		float vv = dot(v, v);
		// Fades out at the reach, and leaves flat ground alone
		float fade = max(1.0 - vv / (pc.reach * pc.reach), 0.0);
		sum += max(dot(v, normal) / sqrt(vv + 1e-10) - 0.12, 0.0) * fade;
	}
	float shade = max(1.0 - pc.strength * sum / float(SAMPLES), 0.0);
	imageStore(shade_img, p, vec4(shade, dist, 0.0, 0.0));
}
