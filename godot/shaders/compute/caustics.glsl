#[compute]
#version 450

// Caustic irradiance under the rippled surface, by the Jacobian of the refraction map.
// A ray refracted by a surface of slope grad(h) is deflected by about (1 - 1/n) grad(h)
// (n = 1.34), toward the crests, so after a depth d it lands at x + k d grad(h) with k = 1 - 1/n. Energy is
// conserved, so the irradiance there is 1 / |det(I + k d Hess(h))|. The light source is not a
// point: at depth d its image blurs over d * tan(source half-angle), which we model by taking
// the Hessian over that footprint. Slice z of the output holds depth d = D * ((z + 0.5) / nz)^2.

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

layout(set = 0, binding = 0) uniform sampler2D surf_tex;
layout(set = 0, binding = 1, rgba16f) restrict writeonly uniform image3D caustic_img;

layout(push_constant, std430) uniform Params {
	ivec4 grid; // nx, nz, slices, unused
	vec4 geo; // tank x (m), tank z (m), max depth D (m), tan(source half-angle)
	vec4 opt; // k = 1 - 1/n, min |det|, max irradiance, unused
} pc;

float h_at(vec2 pos) {
	return texture(surf_tex, pos / pc.geo.xy).r;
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
	float s = max(max(texel.x, texel.y), d * pc.geo.w);

	float h0 = h_at(pos);
	float hxx = (h_at(pos + vec2(s, 0.0)) - 2.0 * h0 + h_at(pos - vec2(s, 0.0))) / (s * s);
	float hzz = (h_at(pos + vec2(0.0, s)) - 2.0 * h0 + h_at(pos - vec2(0.0, s))) / (s * s);
	float hxz = (h_at(pos + vec2(s, s)) - h_at(pos + vec2(s, -s))
		- h_at(pos + vec2(-s, s)) + h_at(pos + vec2(-s, -s))) / (4.0 * s * s);
	float kd = pc.opt.x * d;
	float det = (1.0 + kd * hxx) * (1.0 + kd * hzz) - kd * kd * hxz * hxz;
	float irr = min(1.0 / max(abs(det), pc.opt.y), pc.opt.z);
	imageStore(caustic_img, p, vec4(irr, det, 0.0, 1.0));
}
