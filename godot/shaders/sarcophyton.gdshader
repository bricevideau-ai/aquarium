shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Sarcophyton glaucum, the toadstool: a smooth pale stalk under a folded cap with a lawn of long
// polyps. Sizes, colours, how the cap draws together and in what order the polyps come out are set by
// eye after films of living ones.
#define BODY_MM 13.0
#define BODY_R 0.35
#define DISC_R 0.60
#define ARM_MM 2.0
#define ARM_HALF 0.27
// A cup
#define ARM_SPREAD vec2(1.20, 0.25)
#define ARM_LIGHT 0.65
#define TEETH 11.0
#define WART_MM vec2(0.85, 0.60)
#define WART_TINT 0.40
#define SHUT_PALE 0.55
#define SMALL_POLYPS 0.30
#define UNDER_LAWN 0.62
#define POLYP_LEAN vec2(1.45, 0.050)
#define UPRIGHT 0.012
// In films of living ones, in a moderate and in a strong current, neighbours a polyp's length apart
// already swing on their own, by about their own length in a second in the strong one
#define EDDIES 0.80
#define EDDY_WAVE 0.035
#define EDDY_LIFE 4.0
#define EDDY_SPEED 0.050
#define STALK_LEAN vec2(0.16, 0.120)
#define OPENS_AT(p) opens_at(p, anchor, stem)
#define DRAWN_IN(p, n) (deflated(p, n, anchor, stem, ease, vec2(0.80, 0.0010)) + rolled_in(p, anchor, stem, ease))
#include "res://shaders/leather.gdshaderinc"
