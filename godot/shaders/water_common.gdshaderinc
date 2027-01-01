// Live water fields published by scripts/water_motion.gd (see there for units).
global uniform float water_motion_on;
global uniform sampler3D water_velocity : filter_linear, repeat_disable;
global uniform sampler2D water_surface : filter_linear, repeat_disable;
global uniform sampler3D water_caustics : filter_linear, repeat_disable;
global uniform vec3 water_box_min;
global uniform vec3 water_box_size;
global uniform float water_surface_y;
global uniform vec2 water_tank_xz;
// 1 = there are panes around water_tank_xz, 0 = a gallery without a tank
global uniform float glass_stands;
global uniform float water_caustic_depth;

// The point `p` of something soft, kept at least `off` (m) away from the panes.
vec3 within_glass(vec3 p, float off) {
	if (glass_stands < 0.5) {
		return p;
	}
	const float ROUND = 0.001;
	vec2 over = off - p.xz;
	p.xz += 0.5 * (over + sqrt(over * over + ROUND * ROUND));
	over = p.xz - (water_tank_xz - off);
	p.xz -= 0.5 * (over + sqrt(over * over + ROUND * ROUND));
	return p;
}

// The point `p` of something hard, which lies flat on a pane where it would go through.
vec3 inside_glass(vec3 p) {
	const float OFF = 0.0002;
	if (glass_stands > 0.5) {
		p.xz = clamp(p.xz, vec2(OFF), water_tank_xz - OFF);
	}
	return p;
}

// The way that a tentacle at `p` takes: near a pane it turns along it instead of into it.
vec3 along_glass(vec3 p, vec3 way, float off) {
	if (glass_stands < 0.5) {
		return way;
	}
	// It starts to turn this far from there (m)
	const float TURNS = 0.014;
	vec2 room = mix(p.xz, water_tank_xz - p.xz, step(0.0, way.xz)) - off;
	vec2 into = way.xz * (1.0 - smoothstep(0.0, TURNS, room));
	way.xz -= into;
	// One that hangs down turns up there, not into the sand, and so does one that stood square to the pane
	float pressed_by = length(into);
	way.y = mix(way.y, abs(way.y), smoothstep(0.0, 0.5, pressed_by)) + 0.05 * pressed_by;
	return normalize(way);
}

// Live velocity (m/s) at a world position; w = eddy viscosity (m^2/s).
vec4 water_velocity_at(vec3 wp) {
	return texture(water_velocity, (wp - water_box_min) / water_box_size);
}

// Relative irradiance (1 = flat surface) of the lamp's light at wp, under the live surface.
float water_caustic_at(vec3 wp) {
	float depth = water_surface_y - wp.y;
	if (water_motion_on < 0.5 || depth <= 0.0) {
		return 1.0;
	}
	float w = sqrt(clamp(depth / water_caustic_depth, 0.0, 1.0));
	return texture(water_caustics, vec3(wp.xz / water_tank_xz, w)).r;
}
