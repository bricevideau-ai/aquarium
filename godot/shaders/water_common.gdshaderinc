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
global uniform vec2 water_caustic_shift;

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

// Relative irradiance (1 = flat surface) of light refracted through the live surface onto a
// point at wp: look up the surface point the light came through, at that depth.
float water_caustic_at(vec3 wp) {
	float depth = water_surface_y - wp.y;
	if (water_motion_on < 0.5 || depth <= 0.0) {
		return 1.0;
	}
	// Walk back up the (refracted) light ray to where it crossed the surface.
	vec2 xz = wp.xz - depth * water_caustic_shift;
	float w = sqrt(clamp(depth / water_caustic_depth, 0.0, 1.0));
	// Rays that would cross the surface beyond a side wall are mirrored back into the tank
	// (the glass reflects them), so the pattern stays continuous up to every wall instead of
	// stretching edge texels (wrong-way shift) or going flat (plain fade).
	vec2 uv = xz / water_tank_xz;
	uv = 1.0 - abs(1.0 - mod(uv, 2.0));
	return texture(water_caustics, vec3(uv, w)).r;
}
