shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Lobophytum pauciflorum, a devil's hand: stiff thick lobes with short polyps all over. Sizes and how
// far it leans are set by eye.
#define BODY_MM 1.9
#define BODY_R 0.30
#define DISC_R 0.44
#define ARM_MM 1.30
#define ARM_HALF 0.32
#define ARM_SPREAD vec2(0.80, 1.60)
#define TEETH 8.0
#define PIT_MM 1.7
#define UNDER_LAWN 0.85
#define POLYP_LEAN vec2(0.35, 0.080)
#define STALK_LEAN vec2(0.10, 0.150)
#include "res://shaders/leather.gdshaderinc"
