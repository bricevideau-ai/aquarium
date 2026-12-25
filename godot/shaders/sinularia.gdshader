shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Sinularia flexibilis: long limp fingers that give to every current, with tiny polyps. Sizes and how
// far it leans are set by eye.
#define BODY_MM 1.1
#define BODY_R 0.22
#define DISC_R 0.34
#define ARM_MM 0.95
#define ARM_HALF 0.20
#define ARM_SPREAD vec2(0.80, 1.55)
#define TEETH 7.0
#define PIT_MM 1.5
#define UNDER_LAWN 0.90
#define POLYP_LEAN vec2(0.30, 0.080)
#define STALK_LEAN vec2(0.65, 0.100)
#include "res://shaders/leather.gdshaderinc"
