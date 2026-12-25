#[compute]
#version 450

// Water-surface ripples as a damped linear wave field (h, dh/dt) on a fine grid.
// Near the capillary-gravity minimum (wavelengths ~0.5-5 cm) the phase speed is almost flat at
// ~0.23 m/s, so a single-speed wave equation is a fair model. Forcing comes from the live LES:
// - kinematic: the surface rises where water wells up (dh/dt relaxes toward the vertical velocity
//   just under the lid);
// - sub-grid: eddies smaller than the lattice (Smagorinsky velocity scale nu_t / (C_s dx)) and the
//   shear of the surface current roughen the surface; modelled as smooth space-time noise at the
//   ~1.5 cm scale of the strongest (capillary-gravity) ripples;
// - gravity restoring for wavelengths beyond the single-speed regime (keeps the mean level flat);
// and the whole pattern is carried by the surface current (semi-Lagrangian advection).

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

layout(set = 0, binding = 0, std430) restrict readonly buffer SIn { vec2 s_in[]; };
layout(set = 0, binding = 1, std430) restrict writeonly buffer SOut { vec2 s_out[]; };
layout(set = 0, binding = 2) uniform sampler3D vel_tex;
// r: height (m), g: dh/dx, b: dh/dz, a: surface eddy viscosity (m^2/s)
layout(set = 0, binding = 3, rgba16f) restrict writeonly uniform image2D surf_img;

layout(push_constant, std430) uniform Params {
	ivec4 grid; // nx, nz, seed, write_image
	vec4 wave; // dx (m), dt (s), phase speed c (m/s), damping (1/s)
	vec4 force; // v-coord of the layer under the lid, v-coord of the lid, kinematic gain (1/s), turbulence gain
	vec4 misc; // sub-grid velocity scale factor 1/(C_s dx) (1/m), restoring (1/s^2), wall damping width (texels), time (s)
	// Wave box standing wave added to the output: eta = x cos(y s), s (m) along X (z = 0) or Z.
	vec4 wavebox;
} pc;

uint hash(uint x) {
	x ^= x >> 16u;
	x *= 0x7feb352du;
	x ^= x >> 15u;
	x *= 0x846ca68bu;
	x ^= x >> 16u;
	return x;
}

float lattice(ivec3 p) {
	uint h = hash(uint(p.x) * 1973u + uint(p.y) * 9277u + uint(p.z) * 26699u + 7u);
	return float(h & 0xFFFFu) / 32767.5 - 1.0;
}

// Smooth value noise in (x, z, t), unit cell = one noise wavelength / period.
float noise3(vec3 q) {
	ivec3 i = ivec3(floor(q));
	vec3 f = fract(q);
	f = f * f * (3.0 - 2.0 * f);
	float r = 0.0;
	for (int k = 0; k < 8; k++) {
		ivec3 o = ivec3(k & 1, (k >> 1) & 1, (k >> 2) & 1);
		vec3 w = mix(1.0 - f, f, vec3(o));
		r += w.x * w.y * w.z * lattice(i + o);
	}
	return r;
}

vec2 state(ivec2 p) {
	p = clamp(p, ivec2(0), ivec2(pc.grid.x - 1, pc.grid.y - 1));
	return s_in[p.x + pc.grid.x * p.y];
}

vec2 state_bilinear(vec2 g) {
	vec2 f = g - 0.5;
	ivec2 i = ivec2(floor(f));
	vec2 t = f - vec2(i);
	vec2 a = mix(state(i), state(i + ivec2(1, 0)), t.x);
	vec2 b = mix(state(i + ivec2(0, 1)), state(i + ivec2(1, 1)), t.x);
	return mix(a, b, t.y);
}

void main() {
	ivec2 p = ivec2(gl_GlobalInvocationID.xy);
	int nx = pc.grid.x;
	int nz = pc.grid.y;
	if (p.x >= nx || p.y >= nz) {
		return;
	}
	float dx = pc.wave.x;
	float dt = pc.wave.y;
	float c = pc.wave.z;
	float gamma = pc.wave.w;
	vec2 uv = (vec2(p) + 0.5) / vec2(nx, nz);

	vec4 lid = texture(vel_tex, vec3(uv.x, pc.force.y, uv.y));
	vec4 sub = texture(vel_tex, vec3(uv.x, pc.force.x, uv.y));

	// Advect with the surface current.
	vec2 back = vec2(p) + 0.5 - lid.xz * dt / dx;
	vec2 s = state_bilinear(back);
	float h = s.x;
	float v = s.y;

	// Laplacian at the departure point (reflective walls), interpolated like the height itself: from
	// the nearest texel, ripples of two texels grew without end where the current was strong.
	vec2 ex = vec2(1.0, 0.0);
	vec2 ez = vec2(0.0, 1.0);
	float lap = (state_bilinear(back + ex).x + state_bilinear(back - ex).x
		+ state_bilinear(back + ez).x + state_bilinear(back - ez).x - 4.0 * h) / (dx * dx);

	float nu_t = max(lid.w, sub.w);
	// Velocity scale of the unresolved eddies plus the surface current's shear.
	float u_turb = nu_t * pc.misc.x + 0.5 * length(lid.xz);
	vec2 pos = (vec2(p) + 0.5) * dx;
	float t = pc.misc.w;
	float noise = noise3(vec3(pos / 0.015, t / 0.12)) + 0.5 * noise3(vec3(pos / 0.007 + 17.0, t / 0.06));

	float acc = c * c * lap - gamma * v - pc.misc.y * h
		+ pc.force.z * (sub.y - v)
		+ pc.force.w * u_turb * noise;

	// Meniscus: extra damping close to the glass.
	float edge = float(min(min(p.x, nx - 1 - p.x), min(p.y, nz - 1 - p.y)));
	float wall = 1.0 - smoothstep(0.0, pc.misc.z, edge);
	acc -= wall * 6.0 * v;

	v += acc * dt;
	h += v * dt;
	h = clamp(h, -0.004, 0.004);
	s_out[p.x + nx * p.y] = vec2(h, v);

	if (pc.grid.w != 0) {
		float hx = (state(p + ivec2(1, 0)).x - state(p - ivec2(1, 0)).x) / (2.0 * dx);
		float hz = (state(p + ivec2(0, 1)).x - state(p - ivec2(0, 1)).x) / (2.0 * dx);
		// The wave box's long standing wave (analytic, linear theory) on top of the ripples.
		float s_axis = pc.wavebox.z > 0.5 ? pos.y : pos.x;
		float eta = pc.wavebox.x * cos(pc.wavebox.y * s_axis);
		float deta = -pc.wavebox.x * pc.wavebox.y * sin(pc.wavebox.y * s_axis);
		if (pc.wavebox.z > 0.5) {
			hz += deta;
		} else {
			hx += deta;
		}
		imageStore(surf_img, p, vec4(h + eta, hx, hz, nu_t));
	}
}
