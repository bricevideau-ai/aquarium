shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Sinularia flexibilis: long limp fingers that give to every current, with tiny polyps. Sizes and
// how far it leans are set by eye after a photograph.
#define BODY_MM 0.7
#define BODY_R 0.22
#define DISC_R 0.30
#define ARM_MM 0.95
#define ARM_HALF 0.24
#define ARM_SPREAD vec2(0.70, 1.25)
#define ARM_LIGHT 0.12
#define TEETH 7.0
#define WART_MM vec2(0.40, 0.20)
#define WART_TINT 0.40
#define SHUT_PALE 0.20
#define UNDER_LAWN 0.90
#define POLYP_LEAN vec2(0.30, 0.080)
#define STALK_LEAN vec2(0.65, 0.100)
// Eddies much smaller than a finger would only stretch it
#define EDDY_WAVE 0.22
#define LIMBS_GIVE(p, u) limbs_swing(p, u, anchor, stem, 1.5, vec2(0.24, 0.040))
#define DRAWN_IN(p, n) deflated(p, n, anchor, stem, ease, vec2(0.62, 0.0005))
#include "res://shaders/leather.gdshaderinc"
