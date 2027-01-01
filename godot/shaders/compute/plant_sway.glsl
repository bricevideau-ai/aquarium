#[compute]
#version 450

// A plant's branches bending in the live current. Each branch is a chain of nodes from the
// holdfast to the tip, pushed by the water (quadratic drag on its leaves), lifted by its gas
// floats and held together by its stem (fixed length, bending stiffness). Extended position-based
// dynamics, one invocation per branch, in SI units. The glass, the surface and the rock stop it.

// As many branches at once as a graphics card runs side by side: alone in its group, each holds up the others
layout(local_size_x = 32, local_size_y = 1, local_size_z = 1) in;

const int NODES = 32;

// xyz position, w = 1 once initialized; xyz velocity
layout(set = 0, binding = 0, std430) restrict buffer State { vec4 state[]; };
// Still-water pose (xyz), w = 1 where the branch exists
layout(set = 0, binding = 1, std430) restrict readonly buffer Rest { vec4 rest[]; };
// Two vec4 per branch, see plantvis::mechanics
layout(set = 0, binding = 2, std430) restrict readonly buffer Mechanics { vec4 mech[]; };
layout(set = 0, binding = 3) uniform sampler3D vel_tex;
layout(set = 0, binding = 4, rgba32f) restrict writeonly uniform image2D node_img;
layout(set = 0, binding = 5, std430) restrict readonly buffer Rock { float rock[]; };

layout(push_constant, std430) uniform Params {
	vec4 box_min; // velocity box corner, w = substep (s)
	vec4 box_size; // w = number of substeps
	vec4 tank; // x, z extent (m), highest y, distance kept from the walls (m)
	ivec4 rock_n; // rock distance grid, 1 cm spacing; w = number of branches
} pc;

const float RHO = 1025.0;
const float ROCK_DX = 0.01;
const float ROCK_GAP = 0.006;
// Leafy branches keep about this far apart (m)
const float CROWD = 0.040;

vec3 p[NODES];
vec3 v[NODES];
vec3 q[NODES];
float inv_m[NODES];
// Where the rock was last looked at from each node, and how far off it was
vec4 seen[NODES];
// Push of the other branches, which stand where they were at the end of the last frame
vec3 crowd[NODES];

float rock_at(ivec3 c) {
	c = clamp(c, ivec3(0), pc.rock_n.xyz - 1);
	return rock[c.x + pc.rock_n.x * (c.y + pc.rock_n.y * c.z)];
}

float rock_distance(vec3 w) {
	vec3 g = w / ROCK_DX;
	ivec3 i = ivec3(floor(g));
	vec3 f = g - vec3(i);
	float r = 0.0;
	for (int k = 0; k < 8; k++) {
		ivec3 o = ivec3(k & 1, (k >> 1) & 1, (k >> 2) & 1);
		vec3 t = mix(1.0 - f, f, vec3(o));
		r += t.x * t.y * t.z * rock_at(i + o);
	}
	return r;
}

vec3 water(vec3 w) {
	return texture(vel_tex, (w - pc.box_min.xyz) / pc.box_size.xyz).xyz;
}

// v turned by the smallest rotation taking unit vector a to unit vector b
vec3 turn(vec3 x, vec3 a, vec3 b) {
	vec3 c = cross(a, b);
	float k = 1.0 / max(1.0 + dot(a, b), 0.05);
	return x + cross(c, x) + k * cross(c, cross(c, x));
}

// Sideways push (0..1) of the other branches' leaves on a node at distance s from the holdfast
vec3 crowding(int b, float s, vec3 w) {
	vec3 push = vec3(0.0);
	for (int c = 0; c < pc.rock_n.w; c++) {
		if (c == b || rest[c * NODES].w < 0.5) {
			continue;
		}
		float f = s / mech[2 * c + 1].y * float(NODES - 1);
		if (f > float(NODES - 1)) {
			continue;
		}
		vec4 other = state[2 * (c * NODES + int(f + 0.5))];
		if (other.w < 0.5) {
			continue;
		}
		vec3 d = w - other.xyz;
		d.y *= 0.3;
		// Exactly on top of each other: each picks its own way out
		d += 1e-4 * vec3(cos(float(b) * 2.4), 0.0, sin(float(b) * 2.4));
		float l = length(d);
		push += d / l * max(1.0 - l / CROWD, 0.0);
	}
	return push / max(length(push), 1.0);
}

void main() {
	int b = int(gl_GlobalInvocationID.x);
	if (b >= pc.rock_n.w) {
		return;
	}
	int o = b * NODES;
	if (rest[o].w < 0.5) {
		for (int i = 0; i < NODES; i++) {
			state[2 * (o + i)].w = 0.0;
			imageStore(node_img, ivec2(i, b), vec4(0.0));
		}
		return;
	}
	vec4 m0 = mech[2 * b];
	vec4 m1 = mech[2 * b + 1];
	float h = m1.y / float(NODES - 1);
	float mass = max(m1.x * h, 1e-7);
	// New here, or the row went to another plant
	bool fresh = state[2 * o].w < 0.5 || distance(state[2 * o].xyz, rest[o].xyz) > 0.004;
	for (int i = 0; i < NODES; i++) {
		p[i] = fresh ? rest[o + i].xyz : state[2 * (o + i)].xyz;
		v[i] = fresh ? vec3(0.0) : state[2 * (o + i) + 1].xyz;
		// The first segment is the stipe in the holdfast's grip
		inv_m[i] = i < 2 ? 0.0 : 1.0 / mass;
		if (i < 2) {
			p[i] = rest[o + i].xyz;
			v[i] = vec3(0.0);
		}
	}

	float dt = pc.box_min.w;
	int substeps = int(pc.box_size.w);
	for (int i = 0; i < NODES; i++) {
		seen[i] = vec4(p[i], 0.0);
		crowd[i] = i < 2 ? vec3(0.0) : crowding(b, float(i) * h, p[i]) * 1.5 * m0.z * h / mass;
	}
	for (int s = 0; s < substeps; s++) {
		for (int i = 0; i < NODES; i++) {
			q[i] = p[i];
			if (i < 2) {
				continue;
			}
			float t = float(i) / float(NODES - 1);
			vec3 u = water(p[i]);
			vec3 rel = u - v[i];
			float speed = length(rel);
			// Leaves fold together as the water speeds up (drag grows slower than speed squared)
			float cd = 0.35 * pow(max(speed, 0.01) / 0.05, -0.4);
			// Drag per unit velocity difference (1/s), with a viscous floor in slow water
			float k = (0.5 * RHO * cd * m0.y * speed + 2.0 * m0.y) * h / mass;
			float lift = mix(m0.w, m0.z, smoothstep(m1.z - 0.05, m1.z + 0.05, t)) * h / mass;
			v[i] = (v[i] + dt * (k * u + crowd[i] + vec3(0.0, lift, 0.0))) / (1.0 + dt * k);
			p[i] += v[i] * dt;
		}
		for (int it = 0; it < 6; it++) {
			// Alternate sweeps from the base and from the tip
			for (int j = 1; j < NODES; j++) {
				int i = (it & 1) == 0 ? j : NODES - j;
				float seg = distance(rest[o + i].xyz, rest[o + i - 1].xyz);
				vec3 d = p[i] - p[i - 1];
				float l = max(length(d), 1e-6);
				float w = inv_m[i] + inv_m[i - 1];
				if (w > 0.0) {
					vec3 c = d / l * (l - seg) / w;
					p[i] -= inv_m[i] * c;
					p[i - 1] += inv_m[i - 1] * c;
				}
				if (i < NODES - 1) {
					// Bending: keep the still-water curvature, seen from the segment below
					vec3 r0 = rest[o + i].xyz - rest[o + i - 1].xyz;
					vec3 r1 = rest[o + i + 1].xyz - rest[o + i].xyz;
					vec3 d0 = p[i] - p[i - 1];
					vec3 want = turn(r1, normalize(r0), normalize(d0)) - d0;
					vec3 have = p[i + 1] - 2.0 * p[i] + p[i - 1];
					// Thinner towards the tip
					float taper = 1.0 - 0.65 * float(i) / float(NODES - 1);
					float ei = m0.x * max(taper * taper * taper * taper, 0.12);
					float alpha = h * h * h / (ei * dt * dt);
					float wb = inv_m[i - 1] + 4.0 * inv_m[i] + inv_m[i + 1];
					vec3 lam = (have - want) / (wb + alpha);
					p[i - 1] -= inv_m[i - 1] * lam;
					p[i] += 2.0 * inv_m[i] * lam;
					p[i + 1] -= inv_m[i + 1] * lam;
				}
			}
			for (int i = 2; i < NODES; i++) {
				float gap = pc.tank.w;
				p[i].x = clamp(p[i].x, gap, pc.tank.x - gap);
				p[i].z = clamp(p[i].z, gap, pc.tank.y - gap);
				p[i].y = min(p[i].y, pc.tank.z);
				// As long as it has not moved that far, the rock is still out of reach
				if (seen[i].w - 2.0 * distance(p[i], seen[i].xyz) > ROCK_GAP) {
					continue;
				}
				float d = rock_distance(p[i]);
				seen[i] = vec4(p[i], d);
				if (d < ROCK_GAP) {
					const float E = 0.005;
					vec3 g = vec3(
						rock_distance(p[i] + vec3(E, 0, 0)) - rock_distance(p[i] - vec3(E, 0, 0)),
						rock_distance(p[i] + vec3(0, E, 0)) - rock_distance(p[i] - vec3(0, E, 0)),
						rock_distance(p[i] + vec3(0, 0, E)) - rock_distance(p[i] - vec3(0, 0, E)));
					// Close to the holdfast the stem starts on the rock
					float grip = smoothstep(0.0, 0.03, float(i) * h);
					p[i] += normalize(g + vec3(0, 1e-6, 0)) * (ROCK_GAP - d) * grip;
				}
			}
		}
		for (int i = 2; i < NODES; i++) {
			v[i] = (p[i] - q[i]) / dt;
			float l = length(v[i]);
			v[i] *= l > 0.6 ? 0.6 / l : 1.0;
		}
	}
	for (int i = 0; i < NODES; i++) {
		state[2 * (o + i)] = vec4(p[i], 1.0);
		state[2 * (o + i) + 1] = vec4(v[i], 0.0);
		imageStore(node_img, ivec2(i, b), vec4(p[i], 1.0));
	}
}
