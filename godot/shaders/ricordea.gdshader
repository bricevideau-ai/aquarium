shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, skip_vertex_transform;

// Ricordea florida: packed with round glassy beads around a bright mouth.
#define BEADS
#define FLUTTER 0.10
#include "res://shaders/mushroom.gdshaderinc"
