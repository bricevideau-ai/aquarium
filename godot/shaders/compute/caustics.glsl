#[compute]
#version 450

// Irradiance under the rippled surface, as a share of what it would be under a flat one.
//
// A point under water sees the lamp through a patch of the surface. Where the ripples bend more
// of the surface's rays onto the lamp the patch grows, and with it the light at that point. The lamp
// is a glowing panel, not a point: the patch is as large as the panel, drawn toward the point by
// f = d / (d + n H) (depth d, lamp H above the water, index n), so it covers many ripples a
// little way down and their light evens out. That is why a tank under a panel is lit almost evenly
// while a small spot lamp, or the sun, draws sharp lines on the sand.
//
// A surface of slope grad(h) sends a ray (n - 1) H grad(h) across the plane of the lamp, which is
// little against the panel, so to first order the patch's area changes by
//   -k * mean of laplacian(h) over the patch,   k = (n - 1) H d / (d + n H).
// By the divergence theorem that mean is the slope out through the edges of the patch: two edges
// along z and two along x, no second derivatives. Light is conserved: the changes add up to nothing.
// Slice z of the output holds depth d = D * ((z + 0.5) / nz)^2.

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

// r: height (m), g: dh/dx, b: dh/dz
layout(set = 0, binding = 0) uniform sampler2D surf_tex;
layout(set = 0, binding = 1, rgba16f) restrict writeonly uniform image3D caustic_img;

layout(push_constant, std430) uniform Params {
	ivec4 grid; // nx, nz, slices, unused
	vec4 geo; // tank x (m), tank z (m), max depth D (m), index of the water
	vec4 lamp; // middle of the lamp x, z (m), half its size x, z (m)
	vec4 above; // height of the lamp above the water (m), share of the pattern to show, unused
} pc;

// An edge of the patch is looked at this often (m), this many times at most.
const float STEP = 0.015;
const int MOST = 12;

// Slope of the surface; beyond the glass, that of its mirror image in the glass.
vec2 slope_at(vec2 pos) {
	vec2 uv = mod(pos / pc.geo.xy, 2.0);
	vec2 seen = 1.0 - abs(1.0 - uv);
	return textureLod(surf_tex, seen, 0.0).gb * (1.0 - 2.0 * step(1.0, uv));
}

void main() {
	ivec3 p = ivec3(gl_GlobalInvocationID);
	if (p.x >= pc.grid.x || p.y >= pc.grid.y || p.z >= pc.grid.z) {
		return;
	}
	vec2 texel = pc.geo.xy / vec2(pc.grid.xy);
	vec2 pos = (vec2(p.xy) + 0.5) * texel;
	float w = (float(p.z) + 0.5) / float(pc.grid.z);
	float d = pc.geo.z * w * w;
	float n = pc.geo.w;
	float above = pc.above.x;
	float f = d / (d + n * above);
	float k = (n - 1.0) * above * f;

	vec2 middle = mix(pos, pc.lamp.xy, f);
	vec2 half_size = max(pc.lamp.zw * f, texel);

	float across_x = 0.0;
	int nz = clamp(int(ceil(2.0 * half_size.y / STEP)), 2, MOST);
	for (int i = 0; i < nz; i++) {
		float z = middle.y + half_size.y * (2.0 * (float(i) + 0.5) / float(nz) - 1.0);
		across_x += slope_at(vec2(middle.x + half_size.x, z)).x
			- slope_at(vec2(middle.x - half_size.x, z)).x;
	}
	float across_z = 0.0;
	int nx = clamp(int(ceil(2.0 * half_size.x / STEP)), 2, MOST);
	for (int i = 0; i < nx; i++) {
		float x = middle.x + half_size.x * (2.0 * (float(i) + 0.5) / float(nx) - 1.0);
		across_z += slope_at(vec2(x, middle.y + half_size.y)).y
			- slope_at(vec2(x, middle.y - half_size.y)).y;
	}
	float laplacian = across_x / float(nz) / (2.0 * half_size.x)
		+ across_z / float(nx) / (2.0 * half_size.y);
	imageStore(caustic_img, p, vec4(max(1.0 - pc.above.y * k * laplacian, 0.0), 0.0, 0.0, 1.0));
}
