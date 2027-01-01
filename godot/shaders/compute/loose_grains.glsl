#[compute]
#version 450

// The pebbles that animals push about on the sand: ellipsoids that bear on each other, on the animals, the rock, the
// glass and the bottom, and rub. Position-based dynamics in small steps with one round of contacts in each, as in
// Müller et al. 2020, Detailed Rigid Body Simulation with Extended Position Based Dynamics. Lengths in mm, times in s.
//
// All pebbles are known here, but only those that are touched move, and those that these touch in turn: the others lie
// as they were strewn, which is closer together than solid bodies could.

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;

// By the number of the grain. Middle, and height of the bed there
layout(set = 0, binding = 0, std430) restrict buffer At { vec4 at[]; };
layout(set = 0, binding = 1, std430) restrict buffer Turn { vec4 turn[]; };
// Half its size, and ABSENT, ASLEEP or AWAKE
layout(set = 0, binding = 2, std430) restrict buffer Half { vec4 half_[]; };
// Speed, and for how many pictures it has been still
layout(set = 0, binding = 3, std430) restrict buffer Speed { vec4 speed[]; };
// Turning (rad/s), and how many grains away from the touched one it may still be moved
layout(set = 0, binding = 4, std430) restrict buffer Spin { vec4 spin[]; };
// Which animals are near, a bit each
layout(set = 0, binding = 5, std430) restrict buffer Near { uvec4 near[]; };
// By the place in the list of those that are awake: before the step, and what the contacts ask for
layout(set = 0, binding = 6, std430) restrict buffer Was { vec4 was[]; };
layout(set = 0, binding = 7, std430) restrict buffer Fix { vec4 fix[]; };
// Cells of a lattice, by a hash: how many grains, and which
layout(set = 0, binding = 8, std430) restrict buffer Count { uint count[]; };
layout(set = 0, binding = 9, std430) restrict buffer Ids { uint ids[]; };
// How many are awake, then which, then the neighbours of each
layout(set = 0, binding = 10, std430) restrict buffer Awake { uint awake_n; uint awake[]; };
layout(set = 0, binding = 11, std430) restrict buffer Beside { uint beside[]; };
// From the processor: grains that were laid somewhere (number; at, turn, half, speed), parts of animals, and the animals
struct Laid { vec4 at; vec4 turn; vec4 half_size; vec4 speed; uvec4 slot; };
layout(set = 0, binding = 12, std430) restrict readonly buffer News { Laid news[]; };
// A box with rounded edges: where it was in the last picture (w = radius of the edges) and is now, its turns, half its size
struct Part { vec4 from; vec4 to; vec4 from_turn; vec4 to_turn; vec4 half_size; };
layout(set = 0, binding = 13, std430) restrict readonly buffer Parts { Part parts[]; };
// Circle around an animal (x, z, radius) and how deep it gets; its first part, how many, and its work
struct Animal { vec4 circle; uvec4 parts; };
layout(set = 0, binding = 14, std430) restrict readonly buffer Animals { Animal animals[]; };
// Distance to rock on a grid
layout(set = 0, binding = 15, std430) restrict readonly buffer Rock { float rock[]; };
// For the processor: how many, then middle with the number of the grain, and turn
layout(set = 0, binding = 16, std430) restrict writeonly buffer Told { uvec4 told_n; vec4 told[]; };

layout(push_constant, std430) uniform Params {
	int pass_;
	int slots;
	int news_n;
	int animals_n;
	ivec4 rock_n; // cells of `rock` each way, w = cells of the hash
	vec4 tank; // x, z extent (0 = no glass), spacing of `rock`, step (s)
	vec4 step_; // share of the picture's time at the beginning and the end of the step
} pc;

const int TAKE = 0;
const int CLEAR = 1;
const int SORT = 2;
const int WAKE = 3;
const int MEET = 4;
const int PREDICT = 5;
const int SOLVE = 6;
const int FINISH = 7;
const int TELL = 8;

// As in grain_card.rs
const uint MOST = 4096u;
const uint IN_CELL = 48u;
const uint BESIDE = 32u;

const float ABSENT = 0.0;
const float ASLEEP = 1.0;
const float AWAKE = 2.0;

// No two grains touch that are more than a cell apart
const float CELL = 14.0;
const float G = 9810.0;
// Weight in water with the water it takes along (granular.rs: sinks_off_m_s2), and how soon water stops it (1/s)
const float PULL = 0.53 * G;
const float CALM = 20.0;
// In the bed a grain has this share of its weight, or one round of contacts would not carry those that lie on it; so far
// over the bed it has all (mm)
const float LIGHTER = 0.05;
const float FLIES = 4.0;
// The pebbles that are drawn lie on what is no deeper than this (SEEN_M in sand_cover.rs, and half a grain)
const float FLOOR = 11.0;
const float ROUGH = 0.5;
// How much heavier the lower one of two grains counts (1/mm)
const float HEAP = 0.5;
const float SMOOTH = 0.3;
// Contacts push grains apart by at most so much in a step (mm), an animal by so much more than it moves
const float GENTLY = 0.06;
const float FIRMLY = 0.08;
// A touched grain moves others up to so many grains away
const float CHAIN = 4.0;
// Less than this is no motion (mm/s), and after so many pictures of it a grain sleeps
const float STILL = 2.5;
// One that bears on others sticks to them below this, unless an animal touches it (mm/s)
const float STICKS = 1.5;
const float DROWSY = 20.0;
const float FASTEST = 600.0;
// Animals that dig work on the grains so near (mm)
const float REACH = 11.0;
// and those that shake them off only on the ones that touch them
const float SHAKEN = 2.0;

const uint RESTS = 0u;
const uint DIGS = 1u;
const uint COVERS = 2u;
const uint SHEDS = 3u;

vec3 rotate(vec4 q, vec3 v) {
	vec3 t = 2.0 * cross(q.xyz, v);
	return v + q.w * t + cross(q.xyz, t);
}

vec3 back(vec4 q, vec3 v) {
	return rotate(vec4(-q.xyz, q.w), v);
}

vec4 turned(vec4 q, vec3 by) {
	vec4 d = vec4(by, 0.0);
	vec4 p = vec4(d.xyz * q.w + cross(d.xyz, q.xyz), -dot(d.xyz, q.xyz));
	return normalize(q + 0.5 * p);
}

ivec3 cell_of(vec3 p) {
	return ivec3(floor(p / CELL));
}

uint hashed(ivec3 c) {
	uint h = uint(c.x) * 73856093u ^ uint(c.y) * 19349663u ^ uint(c.z) * 83492791u;
	return h % uint(pc.rock_n.w);
}

// Furthest point of a grain in the direction `n`, from its middle
vec3 furthest(vec4 q, vec3 h, vec3 n) {
	vec3 l = back(q, n) * h;
	return rotate(q, l * h / max(length(l), 1e-6));
}

// Its share in the motion that a push along `n` at `r` from its middle causes. All grains count as equally heavy: with
// their true masses a large one sinks between many small ones, as one round of contacts is not enough to carry it
float yields(vec4 q, vec3 h, vec3 r, vec3 n, out vec3 turns) {
	vec3 inertia = 0.2 * (vec3(dot(h, h)) - h * h);
	vec3 c = cross(r, n);
	turns = rotate(q, back(q, c) / inertia);
	return 1.0 + dot(c, turns);
}

vec4 mixed(vec4 a, vec4 b, float t) {
	return normalize(mix(dot(a, b) < 0.0 ? -a : a, b, t));
}

// Distance from a part of an animal at the share `t` of the picture's time, and the way away from it
float from_part(Part b, vec3 p, float t, out vec3 n) {
	vec4 q = mixed(b.from_turn, b.to_turn, t);
	vec3 h = b.half_size.xyz;
	vec3 c = back(q, p - mix(b.from.xyz, b.to.xyz, t));
	vec3 off = c - clamp(c, -h, h);
	float d = length(off);
	if (d > 1e-4) {
		n = rotate(q, off / d);
		return d - b.from.w;
	}
	vec3 room = h - abs(c);
	vec3 way = room.x < room.y && room.x < room.z ? vec3(1, 0, 0) : (room.y < room.z ? vec3(0, 1, 0) : vec3(0, 0, 1));
	n = rotate(q, way * (dot(c, way) < 0.0 ? -1.0 : 1.0));
	return -dot(room, way) - b.from.w;
}

// How far a point of it moves from `t0` to `t1`
vec3 part_moves(Part b, vec3 p, float t0, float t1) {
	vec3 c = back(mixed(b.from_turn, b.to_turn, t1), p - mix(b.from.xyz, b.to.xyz, t1));
	return p - (mix(b.from.xyz, b.to.xyz, t0) + rotate(mixed(b.from_turn, b.to_turn, t0), c));
}

float to_rock(vec3 p) {
	if (pc.rock_n.x == 0) {
		return 1e6;
	}
	vec3 c = clamp(p / pc.tank.z, vec3(0.0), vec3(pc.rock_n.xyz - 1) - 1e-3);
	ivec3 i = ivec3(c);
	vec3 f = c - vec3(i);
	float d = 0.0;
	for (int k = 0; k < 8; k++) {
		ivec3 o = ivec3(k & 1, (k >> 1) & 1, k >> 2);
		ivec3 a = min(i + o, pc.rock_n.xyz - 1);
		vec3 w = mix(1.0 - f, f, vec3(o));
		d += w.x * w.y * w.z * rock[a.x + pc.rock_n.x * (a.y + pc.rock_n.y * a.z)];
	}
	return d * 1000.0;
}

void take(uint k) {
	if (k >= uint(pc.news_n)) {
		return;
	}
	Laid l = news[k];
	uint i = l.slot.x;
	at[i] = l.at;
	turn[i] = l.turn;
	half_[i] = l.half_size;
	speed[i] = l.speed;
	spin[i] = vec4(0.0);
}

void sort_in(uint i) {
	if (half_[i].w == ABSENT) {
		return;
	}
	uint c = hashed(cell_of(at[i].xyz));
	uint k = atomicAdd(count[c], 1u);
	if (k < IN_CELL) {
		ids[c * IN_CELL + k] = i;
	}
}

// What a working animal does to the grain: `carried` in loose_sand.rs of reef-procgen, in multiples of its weight
vec3 carried(vec3 p, Animal a) {
	uint work = a.parts.z;
	if (work == RESTS) {
		return vec3(0.0);
	}
	float gap = 1e6;
	vec3 q = vec3(0.0);
	uint which = a.parts.x;
	for (uint k = a.parts.x; k < a.parts.x + a.parts.y; k++) {
		vec3 c = back(parts[k].to_turn, p - parts[k].to.xyz);
		vec3 h = parts[k].half_size.xyz;
		c.z -= clamp(c.z, -h.z, h.z);
		float g = length(c.xz) - h.x;
		if (g < gap) {
			gap = g;
			q = c;
			which = k;
		}
	}
	vec3 h = parts[which].half_size.xyz;
	float far = max(length(q.xz), 1e-3);
	vec3 outwards = rotate(parts[which].to_turn, vec3(q.x, 0.0, q.z) / far);
	float hard = work == COVERS ? 0.5 : 1.0;
	bool above = q.y > 0.0;
	bool flicks = (work == DIGS || work == COVERS) && above && gap < 12.0;
	vec2 push = vec2(0.0);
	if (flicks && q.y > h.y + 1.0) {
		push = far > 0.8 * h.x ? vec2(-5.0, 1.5) : vec2(0.0);
	} else if (flicks && gap > -1.0) {
		push = vec2(-0.3, 3.0);
	} else if (work == DIGS && !above && gap < 2.0) {
		push = vec2(6.0, 1.8);
	} else if (work == SHEDS && above && gap < 1.0) {
		push = vec2(1.5, 0.45);
	}
	return hard * (push.x * outwards + vec3(0.0, push.y, 0.0));
}

void wake(uint i) {
	if (half_[i].w == ABSENT) {
		return;
	}
	vec3 p = at[i].xyz;
	float wide = max(half_[i].x, max(half_[i].y, half_[i].z));
	uvec4 mask = uvec4(0u);
	float level = 0.0;
	for (int a = 0; a < pc.animals_n; a++) {
		vec4 c = animals[a].circle;
		if (distance(p.xz, c.xy) > c.z + wide + REACH) {
			continue;
		}
		mask[a >> 5] |= 1u << (a & 31);
		uvec4 own = animals[a].parts;
		for (uint k = own.x; k < own.x + own.y && level < CHAIN; k++) {
			vec3 n;
			float d = from_part(parts[k], p, 1.0, n);
			if (own.z != RESTS && d < (own.z == SHEDS ? SHAKEN : REACH)) {
				level = CHAIN;
				break;
			}
			d -= abs(dot(furthest(turn[i], half_[i].xyz, n), n));
			bool moves = distance(parts[k].from.xyz, parts[k].to.xyz) > 1e-3;
			if (d < (moves ? 0.3 : -0.15)) {
				level = CHAIN;
			}
		}
	}
	near[i] = mask;
	if (level == 0.0 && mask != uvec4(0u)) {
		ivec3 c = cell_of(p);
		for (int k = 0; k < 27; k++) {
			ivec3 o = c + ivec3(k % 3, (k / 3) % 3, k / 9) - 1;
			uint h = hashed(o);
			uint most = min(count[h], IN_CELL);
			for (uint s = 0u; s < most; s++) {
				uint j = ids[h * IN_CELL + s];
				if (j == i || spin[j].w <= level + 1.0) {
					continue;
				}
				vec3 h_ = half_[j].xyz;
				vec3 d = at[j].xyz - p;
				float l = max(length(d), 1e-4);
				float touch = abs(dot(furthest(turn[i], half_[i].xyz, d / l), d / l))
					+ abs(dot(furthest(turn[j], h_, d / l), d / l));
				if (l < touch + 0.2) {
					level = spin[j].w - 1.0;
				}
			}
		}
	}
	spin[i].w = level;
	bool moves = level > 0.0 || speed[i].w < DROWSY;
	if (moves) {
		uint k = atomicAdd(awake_n, 1u);
		moves = k < MOST;
		if (moves) {
			awake[k] = i;
		}
	}
	half_[i].w = moves ? AWAKE : ASLEEP;
}

void meet(uint k) {
	uint i = awake[k];
	vec3 p = at[i].xyz;
	float wide = max(half_[i].x, max(half_[i].y, half_[i].z));
	ivec3 c = cell_of(p);
	uint n = 0u;
	for (int o = 0; o < 27; o++) {
		ivec3 there = c + ivec3(o % 3, (o / 3) % 3, o / 9) - 1;
		uint h = hashed(there);
		uint most = min(count[h], IN_CELL);
		for (uint s = 0u; s < most && n < BESIDE - 1u; s++) {
			uint j = ids[h * IN_CELL + s];
			// Two cells may share a place in the hash
			if (j == i || cell_of(at[j].xyz) != there) {
				continue;
			}
			float w = max(half_[j].x, max(half_[j].y, half_[j].z));
			if (distance(at[j].xyz, p) < wide + w + 1.0) {
				beside[k * BESIDE + 1u + n] = j;
				n++;
			}
		}
	}
	beside[k * BESIDE] = n;
}

void predict(uint k) {
	uint i = awake[k];
	float dt = pc.tank.w;
	was[2u * k] = at[i];
	was[2u * k + 1u] = turn[i];
	vec3 a = vec3(0.0, -1.0, 0.0);
	for (int w = 0; w < 4; w++) {
		uint bits = near[i][w];
		while (bits != 0u) {
			int b = findLSB(bits);
			bits &= bits - 1u;
			a += carried(at[i].xyz, animals[32 * w + b]);
		}
	}
	float pull = PULL * mix(LIGHTER, 1.0, smoothstep(0.5 * FLIES, FLIES, at[i].y - at[i].w));
	float calm = 1.0 / (1.0 + CALM * dt);
	vec3 v = (speed[i].xyz + a * pull * dt) * calm;
	vec3 s = spin[i].xyz * calm;
	at[i].xyz += v * dt;
	turn[i] = turned(turn[i], s * dt);
	// Where it began, for the grains beside it
	speed[i].xyz = was[2u * k].xyz;
}

struct Sum {
	vec3 moves;
	vec3 turns;
	float n;
};

// A grain is pressed by `deep` along `n` at `r` from its middle, and the other side moves by `slides` against it
void bear(inout Sum sum, vec4 q, vec3 h, vec3 r, vec3 n, float deep, float other, vec3 slides, float rough) {
	vec3 turns;
	float own = yields(q, h, r, n, turns);
	float hard = deep / (own + other);
	sum.moves += n * hard;
	sum.turns += turns * hard;
	vec3 along = slides - n * dot(slides, n);
	float l = length(along);
	if (l > 1e-6) {
		vec3 t = along / l;
		own = yields(q, h, r, t, turns);
		float holds = min(l / (own + other), rough * hard);
		sum.moves += t * holds;
		sum.turns += turns * holds;
	}
	sum.n += 1.0;
}

void solve(uint k) {
	uint i = awake[k];
	vec3 p = at[i].xyz;
	vec4 q = turn[i];
	vec3 h = half_[i].xyz;
	vec3 p0 = was[2u * k].xyz;
	vec4 q0 = was[2u * k + 1u];
	vec3 moved = p - p0;
	Sum sum = Sum(vec3(0.0), vec3(0.0), 0.0);

	uint n_beside = beside[k * BESIDE];
	for (uint s = 0u; s < n_beside; s++) {
		uint j = beside[k * BESIDE + 1u + s];
		vec3 pj = at[j].xyz;
		vec3 hj = half_[j].xyz;
		vec3 d = pj - p;
		float l = length(d);
		if (l < 1e-4) {
			continue;
		}
		// The way in which they are least deep in each other
		vec3 n = d / l;
		vec3 r = vec3(0.0);
		vec3 rj = vec3(0.0);
		float apart = 0.0;
		for (int t = 0; t < 4; t++) {
			r = furthest(q, h, n);
			rj = -furthest(turn[j], hj, n);
			vec3 g = d + rj - r;
			apart = dot(g, n);
			if (apart > 0.0) {
				break;
			}
			n = normalize(n + (g - n * apart) / l);
		}
		if (apart >= 0.0) {
			continue;
		}
		bool lies = half_[j].w != AWAKE;
		vec3 none;
		// The lower one counts as heavier, or a heap would sag (Macklin et al. 2014, Unified Particle Physics)
		float other = lies ? 0.0 : yields(turn[j], hj, rj, n, none) * exp(clamp(HEAP * d.y, -3.0, 3.0));
		vec3 theirs = lies ? vec3(0.0) : pj - speed[j].xyz;
		vec3 own = moved + r - rotate(q0, back(q, r));
		float closes = max(dot(own - theirs, n), 0.0);
		bear(sum, q, h, r, -n, min(-apart, GENTLY + closes), other, theirs - own, ROUGH);
	}

	float bottom = at[i].w - FLOOR;
	for (int w = 0; w < 4; w++) {
		uint bits = near[i][w];
		while (bits != 0u) {
			int b = findLSB(bits);
			bits &= bits - 1u;
			Animal a = animals[32 * w + b];
			bottom = min(bottom, at[i].w - a.circle.w);
			for (uint o = a.parts.x; o < a.parts.x + a.parts.y; o++) {
				vec3 n;
				float d = from_part(parts[o], p, pc.step_.y, n);
				vec3 r = furthest(q, h, -n);
				d += dot(r, n);
				if (d >= 0.0) {
					continue;
				}
				vec3 theirs = part_moves(parts[o], p + r, pc.step_.x, pc.step_.y);
				vec3 own = moved + r - rotate(q0, back(q, r));
				float closes = max(dot(theirs - own, n), 0.0);
				bear(sum, q, h, r, n, min(-d, FIRMLY + closes), 0.0, theirs - own, SMOOTH);
			}
		}
	}

	// Bottom and glass
	for (int w = 0; w < 5; w++) {
		vec3 n = w == 0 ? vec3(0, 1, 0) : (w < 3 ? vec3(3 - 2 * w, 0, 0) : vec3(0, 0, 7 - 2 * w));
		if (w > 0 && pc.tank.x == 0.0) {
			break;
		}
		vec3 r = furthest(q, h, -n);
		float wall = w == 0 ? bottom : (w == 2 ? -pc.tank.x : (w == 4 ? -pc.tank.y : 0.0));
		float d = dot(p + r, n) - wall;
		if (d < 0.0) {
			vec3 own = moved + r - rotate(q0, back(q, r));
			bear(sum, q, h, r, n, min(-d, GENTLY + max(-dot(own, n), 0.0)), 0.0, -own, ROUGH);
		}
	}
	float d = to_rock(p) - h.y;
	if (d < 0.0) {
		const float E = 2.0;
		vec3 n = vec3(to_rock(p + vec3(E, 0, 0)) - to_rock(p - vec3(E, 0, 0)),
			to_rock(p + vec3(0, E, 0)) - to_rock(p - vec3(0, E, 0)),
			to_rock(p + vec3(0, 0, E)) - to_rock(p - vec3(0, 0, E)));
		if (dot(n, n) > 1e-6) {
			n = normalize(n);
			bear(sum, q, h, -h.y * n, n, min(-d, GENTLY + max(-dot(moved, n), 0.0)), 0.0, -moved, ROUGH);
		}
	}
	// All contacts at once ask for too much, and their mean for too little
	float share = min(1.0, 1.6 / max(sum.n, 1.0));
	fix[2u * k] = vec4(sum.moves * share, sum.n);
	fix[2u * k + 1u] = vec4(sum.turns * share, 0.0);
}

void finish(uint k) {
	uint i = awake[k];
	float dt = pc.tank.w;
	at[i].xyz += fix[2u * k].xyz;
	turn[i] = turned(turn[i], fix[2u * k + 1u].xyz);
	vec3 v = (at[i].xyz - was[2u * k].xyz) / dt;
	vec4 q0 = was[2u * k + 1u];
	vec4 q = turn[i];
	vec3 s = 2.0 * (q0.w * q.xyz - q.w * q0.xyz + cross(q0.xyz, q.xyz)) / dt;
	if (dot(q, q0) < 0.0) {
		s = -s;
	}
	float fast = length(v);
	v *= min(1.0, FASTEST / max(fast, 1e-3));
	float wide = max(half_[i].x, max(half_[i].y, half_[i].z));
	float turns = length(s) * wide;
	s *= min(1.0, FASTEST / max(turns, 1e-3));
	if (fix[2u * k].w > 0.0 && fast + turns < (spin[i].w == CHAIN ? 0.3 : 1.0) * STICKS) {
		// Static friction: it does not creep
		at[i].xyz = mix(was[2u * k].xyz, at[i].xyz, 0.3);
		turn[i] = mixed(was[2u * k + 1u], turn[i], 0.3);
		v = vec3(0.0);
		s = vec3(0.0);
	}
	speed[i].xyz = v;
	spin[i].xyz = s;
}

void tell(uint k) {
	uint i = awake[k];
	float fast = length(speed[i].xyz) + 2.0 * length(spin[i].xyz);
	speed[i].w = fast > 2.0 * STILL ? 0.0 : speed[i].w + 1.0;
	told[2u * k] = vec4(at[i].xyz, uintBitsToFloat(i));
	told[2u * k + 1u] = turn[i];
	if (k == 0u) {
		told_n = uvec4(min(awake_n, MOST), awake_n, 0u, 0u);
	}
}

void main() {
	uint i = gl_GlobalInvocationID.x;
	if (pc.pass_ == TAKE) {
		take(i);
	} else if (pc.pass_ == CLEAR) {
		if (i < uint(pc.rock_n.w)) {
			count[i] = 0u;
		}
		if (i == 0u) {
			awake_n = 0u;
			told_n = uvec4(0u);
		}
	} else if (pc.pass_ == SORT) {
		if (i < uint(pc.slots)) {
			sort_in(i);
		}
	} else if (pc.pass_ == WAKE) {
		if (i < uint(pc.slots)) {
			wake(i);
		}
	} else if (i < min(awake_n, MOST)) {
		if (pc.pass_ == MEET) {
			meet(i);
		} else if (pc.pass_ == PREDICT) {
			predict(i);
		} else if (pc.pass_ == SOLVE) {
			solve(i);
		} else if (pc.pass_ == FINISH) {
			finish(i);
		} else {
			tell(i);
		}
	}
}
