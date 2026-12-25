shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// A Sinularia that grows as a small tree: soft limbs and branchlets with small brown polyps whose arms
// curl in like a hand. Drawn in, they are brown dots. Set by eye after photographs.
#define BODY_MM 0.9
#define BODY_R 0.30
#define DISC_R 0.40
#define ARM_MM 1.75
#define ARM_HALF 0.42
#define ARM_SPREAD vec2(1.50, 0.10)
#define ARM_LIGHT 0.0
#define TEETH 7.0
#define WART_MM vec2(0.40, 0.42)
#define WART_TINT 0.85
#define SHUT_PALE 0.05
#define UNDER_LAWN 0.90
#define POLYP_LEAN vec2(0.40, 0.080)
#define STALK_LEAN vec2(0.40, 0.100)
// Eddies much smaller than a finger would only stretch it
#define EDDY_WAVE 0.22
#define LIMBS_GIVE(p, u) limbs_swing(p, u, anchor, stem, 1.0, vec2(0.14, 0.050))
#define DRAWN_IN(p, n) deflated(p, n, anchor, stem, ease, vec2(0.68, 0.0003))
#include "res://shaders/leather.gdshaderinc"
