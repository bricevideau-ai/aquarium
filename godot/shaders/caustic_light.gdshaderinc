// Direct lighting with caustics: Lambert diffuse + GGX specular (as Godot's defaults), with the
// direct light multiplied by v_caustic, so caustics respect shadows (ATTENUATION) and leave the
// ambient light alone. The including shader sets v_caustic in fragment().
varying float v_caustic;
// Shaders of thin things define THIN before the include: the share of the light on the far side that
// comes through.
// Shaders that define FLUORESCENT before the include also set v_fluor: the colour they give off per
// unit of light that excites it (violet and blue, 405-488 nm). `fluor_excitation` is how much of
// that the lamps carry next to the light one sees: little by day, much under the UV lamp.
#ifdef FLUORESCENT
varying vec3 v_fluor;
global uniform float fluor_excitation;
#endif

// Light that still reaches the ground where it sees only so much of the lamp past the corals. The shadow map has part of
// that shade already, from the middle of the lamp.
float under_corals(float open) {
	return mix(0.35, 1.0, open);
}

void light() {
	float ndl = clamp(dot(NORMAL, LIGHT), 0.0, 1.0);
	vec3 radiance = LIGHT_COLOR * ATTENUATION * v_caustic;
	DIFFUSE_LIGHT += radiance * ndl / PI;
#ifdef THIN
	DIFFUSE_LIGHT += radiance * THIN * clamp(-dot(NORMAL, LIGHT), 0.0, 1.0) / PI;
#endif
#ifdef FLUORESCENT
	// Godot multiplies the diffuse light by ALBEDO, which this light does not depend on
	float exciting = max(radiance.r, max(radiance.g, radiance.b)) * fluor_excitation;
	DIFFUSE_LIGHT += v_fluor * exciting * (0.25 + 0.75 * ndl) / PI / max(ALBEDO, vec3(0.002));
#endif

	vec3 h = normalize(VIEW + LIGHT);
	float ndh = clamp(dot(NORMAL, h), 0.0, 1.0);
	float ndv = clamp(dot(NORMAL, VIEW), 1e-4, 1.0);
	float ldh = clamp(dot(LIGHT, h), 0.0, 1.0);
	float a = max(ROUGHNESS * ROUGHNESS, 0.002);
	float a2 = a * a;
	float dd = ndh * ndh * (a2 - 1.0) + 1.0;
	float d = a2 / (PI * dd * dd);
	float k = a * 0.5;
	float vis = 0.25 / ((ndl * (1.0 - k) + k) * (ndv * (1.0 - k) + k));
	float f = 0.02 + 0.98 * pow(1.0 - ldh, 5.0);
	SPECULAR_LIGHT += radiance * ndl * d * vis * f * SPECULAR_AMOUNT;
}
