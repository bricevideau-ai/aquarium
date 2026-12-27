// How each body lies on the ground (reef_godot::snaildrape): a row per instance, nine pairs of
// texels from tail to head with a point of the ground and its up direction, in the snail's frame
uniform sampler2D drape : filter_nearest, repeat_disable, hint_default_black;
uniform bool draped = false;

// Bend a body along the ground
void drape_body(inout vec3 v, inout vec3 n, float half_len, int row) {
	float at = (v.z / half_len + 1.0) * 4.0;
	int i = int(clamp(floor(at), 0.0, 7.0));
	float f = clamp(at - float(i), 0.0, 1.0);
	vec3 a = texelFetch(drape, ivec2(2 * i, row), 0).xyz;
	vec3 b = texelFetch(drape, ivec2(2 * i + 2, row), 0).xyz;
	vec3 before = texelFetch(drape, ivec2(2 * max(i - 1, 0), row), 0).xyz;
	vec3 after = texelFetch(drape, ivec2(2 * min(i + 2, 8), row), 0).xyz;
	vec3 up = normalize(mix(texelFetch(drape, ivec2(2 * i + 1, row), 0).xyz,
			texelFetch(drape, ivec2(2 * i + 3, row), 0).xyz, f));
	vec3 fwd = mix(normalize(b - before), normalize(after - a), f);
	fwd = normalize(fwd - up * dot(fwd, up));
	vec3 right = cross(up, fwd);
	// What reaches out past the foot goes straight on
	float beyond = (at - float(i) - f) * 0.25 * half_len;
	v = mix(a, b, f) + right * v.x + up * v.y + fwd * beyond;
	n = normalize(right * n.x + up * n.y + fwd * n.z);
}
