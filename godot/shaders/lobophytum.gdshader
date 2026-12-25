shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Lobophytum pauciflorum, a devil's hand: stiff thick lobes with short polyps all over. Sizes and how
// far it leans are set by eye after photographs.
#define BODY_MM 2.5
#define BODY_R 0.30
#define DISC_R 0.44
#define ARM_MM 1.30
#define ARM_HALF 0.32
#define ARM_SPREAD vec2(0.75, 1.15)
#define ARM_LIGHT 0.45
#define TEETH 8.0
#define WART_MM vec2(0.42, 0.46)
#define WART_TINT 0.85
#define SHUT_PALE 0.12
#define SMALL_POLYPS 0.42
#define UNDER_LAWN 0.85
#define POLYP_LEAN vec2(0.35, 0.080)
#define STALK_LEAN vec2(0.10, 0.150)
// Half open, some are out and others still shut, those high on the lobes first
#define ONE_BY_ONE
#define OPENS_AT(p) clamp(0.65 * v_seat.x + 0.35 * (1.0 - v_seat.y), 0.0, 1.0)
#define DRAWN_IN(p, n) deflated(p, n, anchor, stem, ease, vec2(0.76, 0.0008))
#include "res://shaders/leather.gdshaderinc"
