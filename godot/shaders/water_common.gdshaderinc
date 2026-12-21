// Live water fields published by scripts/water_motion.gd (see there for units).
global uniform float water_motion_on;
global uniform sampler3D water_velocity : filter_linear, repeat_disable;
global uniform sampler2D water_surface : filter_linear, repeat_disable;
global uniform sampler3D water_caustics : filter_linear, repeat_disable;
global uniform vec3 water_box_min;
global uniform vec3 water_box_size;
global uniform float water_surface_y;
global uniform vec2 water_tank_xz;
global uniform float water_caustic_depth;
global uniform vec2 water_caustic_shift;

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
