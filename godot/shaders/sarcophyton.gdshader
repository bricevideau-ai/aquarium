shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Sarcophyton glaucum, the toadstool: a smooth pale stalk under a folded cap with a lawn of long
// polyps. Sizes and how far it leans are set by eye.
#define BODY_MM 8.0
#define BODY_R 0.36
#define DISC_R 0.55
#define ARM_MM 2.6
#define ARM_HALF 0.48
#define ARM_SPREAD vec2(0.55, 1.45)
#define TEETH 11.0
#define PIT_MM 2.0
#define UNDER_LAWN 0.62
#define POLYP_LEAN vec2(0.70, 0.060)
#define STALK_LEAN vec2(0.16, 0.120)
#include "res://shaders/leather.gdshaderinc"
