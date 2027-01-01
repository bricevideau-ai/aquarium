#[compute]
#version 450

// Live D3Q19 regularized lattice Boltzmann + Smagorinsky LES step: a GLSL port of
// reef_kernels::lbm::lbm_step_cell (same lattice, collision, Guo forcing, Brinkman sand drag, drag of
// coral branches, bounce-back walls and free-slip lid, which a wave box can move), run continuously so the flow keeps its eddies instead
// of being time-averaged. Pump jets are the same momentum sources, whose force follows the square
// of the pump's pulse schedule. Mode 1 initializes populations to equilibrium at the cached mean flow.

layout(local_size_x = 32, local_size_y = 4, local_size_z = 1) in;

layout(set = 0, binding = 0, std430) restrict readonly buffer FIn { float f_in[]; };
layout(set = 0, binding = 1, std430) restrict writeonly buffer FOut { float f_out[]; };
// kind | pump << 8 | round(drag * 255) << 16 | OPEN | THICKET
layout(set = 0, binding = 2, std430) restrict readonly buffer Cells { uint cells[]; };
// lattice force xyz, w = 1 in a pump jet (init mode: initial lattice velocity xyz)
layout(set = 0, binding = 3, std430) restrict readonly buffer Act { vec4 act[]; };
layout(set = 0, binding = 4, std430) restrict readonly buffer Init { vec4 init_u[]; };
// xyz: velocity in m/s, w: eddy viscosity in m^2/s
layout(set = 0, binding = 5, rgba16f) restrict writeonly uniform image3D vel_img;
// Drag of corals: the water loses b_k (|u| + w) u_k per step, b = xyz
layout(set = 0, binding = 6, std430) restrict readonly buffer Canopy { vec4 canopy[]; };

layout(push_constant, std430) uniform Params {
	ivec4 dims; // nx, ny, nz, mode (0 step, 1 init)
	vec4 phys; // tau0, smagorinsky cs, u_scale (m/s per lattice unit), nu_scale (m^2/s per lattice unit)
	// Wave box: the lid moves with the standing wave's surface velocity
	// v_lid = x * cos(y * (s + 0.5)), s = cell index along the wave axis (z = 1: along Z).
	// w = 1 in the last step of a frame, the only one to be seen.
	vec4 wave;
	vec4 pump_scale[2]; // thrust of pumps 0 to 7, relative to that at full flow
} pc;

const int Q = 19;
const int CX[Q] = int[](0, 1, -1, 0, 0, 0, 0, 1, -1, 1, -1, 1, -1, 1, -1, 0, 0, 0, 0);
const int CY[Q] = int[](0, 0, 0, 1, -1, 0, 0, 1, -1, -1, 1, 0, 0, 0, 0, 1, -1, 1, -1);
const int CZ[Q] = int[](0, 0, 0, 0, 0, 1, -1, 0, 0, 0, 0, 1, -1, -1, 1, 1, -1, -1, 1);
const float W[Q] = float[](1.0 / 3.0,
	1.0 / 18.0, 1.0 / 18.0, 1.0 / 18.0, 1.0 / 18.0, 1.0 / 18.0, 1.0 / 18.0,
	1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0,
	1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0);
const int OPP[Q] = int[](0, 2, 1, 4, 3, 6, 5, 8, 7, 10, 9, 12, 11, 14, 13, 16, 15, 18, 17);
const int REFL_Y[Q] = int[](0, 1, 2, 4, 3, 5, 6, 9, 10, 7, 8, 11, 12, 13, 14, 18, 17, 16, 15);

const uint FLUID = 0u;
const uint SOLID = 1u;
const uint SAND = 2u;
const uint TOP = 3u;
const float CS2 = 1.0 / 3.0;
// Flags of a cell: nothing solid around it, and corals in it (flowvis.rs)
const uint OPEN = 1u << 24u;
const uint THICKET = 1u << 25u;

float feq(int q, float rho, vec3 u) {
	float cu = float(CX[q]) * u.x + float(CY[q]) * u.y + float(CZ[q]) * u.z;
	return W[q] * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * dot(u, u));
}

uint kind_at(int i) {
	return cells[i] & 0xFFu;
}

void main() {
	ivec3 c = ivec3(gl_GlobalInvocationID);
	int nx = pc.dims.x;
	int ny = pc.dims.y;
	int nz = pc.dims.z;
	if (c.x >= nx || c.y >= ny || c.z >= nz) {
		return;
	}
	int n = nx * ny * nz;
	int idx = c.x + nx * (c.y + ny * c.z);
	uint word = cells[idx];
	uint kind = word & 0xFFu;

	if (kind == SOLID) {
		for (int q = 0; q < Q; q++) {
			f_out[q * n + idx] = W[q];
		}
		imageStore(vel_img, c, vec4(0.0));
		return;
	}

	if (pc.dims.w == 1) {
		vec3 u0 = init_u[idx].xyz;
		for (int q = 0; q < Q; q++) {
			f_out[q * n + idx] = feq(q, 1.0, u0);
		}
		imageStore(vel_img, c, vec4(u0 * pc.phys.z, 0.0));
		return;
	}

	// Vertical velocity of the lid above this column (lattice units): a wave box's standing wave.
	float s_axis = (pc.wave.z > 0.5 ? float(c.z) : float(c.x)) + 0.5;
	float v_lid = pc.wave.x * cos(pc.wave.y * s_axis);

	// 1. Pull streaming with half-way bounce-back on solids/walls and free-slip on the lid. A
	// moving lid adds Ladd's moving-wall term, -6 w rho (c . u_lid), which lets water in and out
	// through the surface as it rises and falls (kinematic surface condition).
	float fi[Q];
	if ((word & OPEN) != 0u) {
		for (int q = 0; q < Q; q++) {
			fi[q] = f_in[q * n + idx - (CX[q] + nx * (CY[q] + ny * CZ[q]))];
		}
	} else for (int q = 0; q < Q; q++) {
		int sx = c.x - CX[q];
		int sy = c.y - CY[q];
		int sz = c.z - CZ[q];
		if (sy >= ny) {
			int rq = REFL_Y[q];
			int rx = clamp(c.x - CX[rq], 0, nx - 1);
			int rz = clamp(c.z - CZ[rq], 0, nz - 1);
			int r_idx = rx + nx * (c.y + ny * rz);
			fi[q] = kind_at(r_idx) == SOLID ? f_in[OPP[q] * n + idx] : f_in[rq * n + r_idx];
			fi[q] -= 6.0 * W[rq] * float(CY[rq]) * v_lid;
		} else if (sx < 0 || sx >= nx || sy < 0 || sz < 0 || sz >= nz) {
			fi[q] = f_in[OPP[q] * n + idx];
		} else {
			int n_idx = sx + nx * (sy + ny * sz);
			fi[q] = kind_at(n_idx) == SOLID ? f_in[OPP[q] * n + idx] : f_in[q * n + n_idx];
		}
	}

	// 2. Moments, pump actuator force, Guo forcing and Brinkman sand resistance.
	float rho = 0.0;
	vec3 j = vec3(0.0);
	for (int q = 0; q < Q; q++) {
		rho += fi[q];
		j += vec3(float(CX[q]), float(CY[q]), float(CZ[q])) * fi[q];
	}
	rho = clamp(rho, 0.5, 1.5);
	float inv_rho = 1.0 / rho;

	vec3 force = vec3(0.0);
	uint pump = (word >> 8u) & 0xFFu;
	if (pump < 8u) {
		vec4 a = act[idx];
		// The scale is that of the thrust, the square of that of the flow
		force = step(1e-9, a.w) * a.xyz * pc.pump_scale[pump >> 2u][pump & 3u];
	}

	vec3 u = (j + 0.5 * force) * inv_rho;
	if (kind == SAND) {
		float drag = clamp(float((word >> 16u) & 0xFFu) / 255.0, 0.0, 0.99);
		float damp = 1.0 / (1.0 + drag);
		force -= rho * (1.0 - damp) * u;
		u *= damp;
	}
	if ((word & THICKET) != 0u) {
		vec4 thicket = canopy[idx];
		vec3 m = (j + force) * inv_rho;
		vec3 q = 1.0 + thicket.xyz * thicket.w;
		vec3 w = m * 2.0 / (q + sqrt(q * q + 4.0 * thicket.xyz * length(m)));
		force = rho * w - j;
		u = 0.5 * (j * inv_rho + w);
	}
	if (kind == TOP) {
		u.y = v_lid;
		force.y = 0.0;
	}
	float u2 = dot(u, u);
	if (u2 > 0.04) {
		u *= 0.2 / sqrt(u2);
	}

	// 3. Non-equilibrium stress for the regularized collision and Smagorinsky eddy viscosity.
	float pxx = 0.0, pyy = 0.0, pzz = 0.0, pxy = 0.0, pxz = 0.0, pyz = 0.0;
	float f_eq[Q];
	for (int q = 0; q < Q; q++) {
		float eq = feq(q, rho, u);
		f_eq[q] = eq;
		float fneq = fi[q] - eq;
		float cx = float(CX[q]);
		float cy = float(CY[q]);
		float cz = float(CZ[q]);
		pxx += cx * cx * fneq;
		pyy += cy * cy * fneq;
		pzz += cz * cz * fneq;
		pxy += cx * cy * fneq;
		pxz += cx * cz * fneq;
		pyz += cy * cz * fneq;
	}
	float pi_norm = sqrt(pxx * pxx + pyy * pyy + pzz * pzz + 2.0 * (pxy * pxy + pxz * pxz + pyz * pyz));
	float tau0 = pc.phys.x;
	float cs = pc.phys.y;
	float disc = max(tau0 * tau0 + 18.0 * 1.41421356 * cs * cs * pi_norm * inv_rho, tau0 * tau0);
	float tau_eff = max(0.5 * (tau0 + sqrt(disc)), 0.5025);
	float omega = 1.0 / tau_eff;
	float nu_turb_lat = max((tau_eff - tau0) * CS2, 0.0);

	// 4. Regularized collision + Guo forcing.
	float factor_guo = 1.0 - 0.5 * omega;
	float one_minus_omega = 1.0 - omega;
	for (int q = 0; q < Q; q++) {
		float cx = float(CX[q]);
		float cy = float(CY[q]);
		float cz = float(CZ[q]);
		float q_dot_pi = (cx * cx - CS2) * pxx + (cy * cy - CS2) * pyy + (cz * cz - CS2) * pzz
			+ 2.0 * (cx * cy * pxy + cx * cz * pxz + cy * cz * pyz);
		float f1_reg = W[q] * 4.5 * q_dot_pi;
		vec3 cv = vec3(cx, cy, cz);
		float cu = dot(cv, u);
		// First-order part adds F/2: the regularized collision drops the -F/2 held in f - f_eq
		float cf = dot(cv, force);
		float force_term = W[q] * (1.5 * cf + factor_guo * (9.0 * cu * cf - 3.0 * dot(u, force)));
		f_out[q * n + idx] = f_eq[q] + one_minus_omega * f1_reg + force_term;
	}

	if (pc.wave.w > 0.5) {
		imageStore(vel_img, c, vec4(u * pc.phys.z, nu_turb_lat * pc.phys.w));
	}
}
