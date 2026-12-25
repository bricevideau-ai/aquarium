shader_type spatial;
render_mode cull_disabled;
// Inside of the rock where the section plane cuts it (section.rs): pale, porous old coral.

// Light of the lamps now, relative to midday, per colour (ReefLight.shine)
global uniform vec3 lamp_light;

varying vec3 v_world_pos;

float hash31(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

float noise3(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(
		mix(mix(hash31(i), hash31(i + vec3(1, 0, 0)), f.x),
			mix(hash31(i + vec3(0, 1, 0)), hash31(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash31(i + vec3(0, 0, 1)), hash31(i + vec3(1, 0, 1)), f.x),
			mix(hash31(i + vec3(0, 1, 1)), hash31(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec3 p = v_world_pos;
	float broad = noise3(p * 45.0) * 0.6 + noise3(p * 110.0) * 0.4;
	float grain = noise3(p * 700.0) * 0.6 + noise3(p * 1500.0) * 0.4;
	// Bore holes and pores, in clusters; faded out where they are smaller than a pixel
	float px = length(fwidth(p));
	float n = noise3(p * 520.0) * 0.7 + noise3(p * 1100.0) * 0.3;
	float pores = smoothstep(0.58, 0.76, n) * smoothstep(0.30, 0.70, broad);
	pores *= 1.0 - smoothstep(0.0008, 0.0025, px);
	vec3 col = mix(vec3(0.50, 0.42, 0.30), vec3(0.72, 0.65, 0.52), broad);
	col *= mix(0.86, 1.10, grain);
	col = mix(col, vec3(0.20, 0.155, 0.105), pores * 0.8);
	ALBEDO = col;
	// The cut faces mostly turn away from the lamps overhead: keep them readable
	EMISSION = col * 0.40 * lamp_light;
	ROUGHNESS = 0.95;
	SPECULAR = 0.2;
}
