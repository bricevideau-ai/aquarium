// Direct lighting with caustics: Lambert diffuse + GGX specular (as Godot's defaults), with the
// direct light multiplied by v_caustic, so caustics respect shadows (ATTENUATION) and leave the
// ambient light alone. The including shader sets v_caustic in fragment().
varying float v_caustic;

void light() {
	float ndl = clamp(dot(NORMAL, LIGHT), 0.0, 1.0);
	vec3 radiance = LIGHT_COLOR * ATTENUATION * v_caustic;
	DIFFUSE_LIGHT += radiance * ndl / PI;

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
