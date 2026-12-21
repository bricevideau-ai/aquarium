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
	vec2 xz = wp.xz + depth * water_caustic_shift;
	float w = sqrt(clamp(depth / water_caustic_depth, 0.0, 1.0));
	return texture(water_caustics, vec3(xz / water_tank_xz, w)).r;
}
