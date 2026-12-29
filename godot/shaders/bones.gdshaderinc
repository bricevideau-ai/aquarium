// What the shaders of fishes and shrimps share. They declare `bones`, a quaternion and a shift for each bone
// (world metres), and `body_length` (m), and define LINE_SOFT, how soft their lines are against their width.

vec3 turned(vec4 q, vec3 v) {
	return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Put the point `p` (body lengths) of a straight animal where its bones `a` and `b` hold it.
void place(vec3 p, int a, int b, float w, inout vec3 vertex, inout vec3 normal) {
	p *= body_length;
	vertex = mix(turned(bones[2 * a], p) + bones[2 * a + 1].xyz,
	             turned(bones[2 * b], p) + bones[2 * b + 1].xyz, w);
	normal = normalize(mix(turned(bones[2 * a], normal), turned(bones[2 * b], normal), w));
}

// 1 on a line of half width `w` at 0, soft at its edge
float line(float d, float w) {
	float e = fwidth(d) + LINE_SOFT * w;
	return 1.0 - smoothstep(w - e * 0.5, w + e * 0.5, abs(d));
}
