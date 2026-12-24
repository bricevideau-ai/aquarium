shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Discosoma nummiforme: a nearly smooth disc with fine radial ridges and low warts.
#define WARTS
#define RIDGES
#define FLUTTER 0.22
#include "res://shaders/mushroom.gdshaderinc"
