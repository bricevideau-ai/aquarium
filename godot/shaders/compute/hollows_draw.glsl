#[vertex]
#version 450

void main() {
	// One triangle over the whole picture
	gl_Position = vec4(vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2) * 2.0 - 1.0, 0.0, 1.0);
}

#[fragment]
#version 450

// Darkens the picture by what `hollows.glsl` found, before glass and water are drawn over it.
layout(set = 0, binding = 0) uniform sampler2D depth_tex;
layout(set = 0, binding = 1) uniform sampler2D shade_tex;
layout(push_constant, std430) uniform Params {
	vec2 depth; // distance = x / (depth + y)
	float same; // things less than this far apart in depth are the same surface (m)
	float unused;
} pc;
layout(location = 0) out vec4 colour;

void main() {
	ivec2 p = ivec2(gl_FragCoord.xy);
	float d = texelFetch(depth_tex, p, 0).r;
	float dist = pc.depth.x / max(d + pc.depth.y, 1e-6);
	ivec2 size = textureSize(shade_tex, 0);
	// Between the four nearest pixels of the smaller picture, those on the same surface
	vec2 g = 0.5 * vec2(p);
	ivec2 i = ivec2(floor(g));
	vec2 f = g - vec2(i);
	float sum = 0.0;
	float all = 0.0;
	for (int k = 0; k < 4; k++) {
		ivec2 o = ivec2(k & 1, k >> 1);
		vec2 s = texelFetch(shade_tex, min(i + o, size - 1), 0).rg;
		vec2 t = mix(1.0 - f, f, vec2(o));
		float w = (t.x * t.y + 0.01) / (1.0 + pow(abs(s.g - dist) / pc.same, 2.0));
		sum += w * s.r;
		all += w;
	}
	colour = vec4(vec3(sum / all), 1.0);
}
