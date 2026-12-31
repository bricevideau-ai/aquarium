shader_type spatial;
render_mode cull_disabled, depth_draw_opaque, shadows_disabled;

// A ball of threads finer than the grain of a shadow map, whose shadows on itself would be blots
#include "res://shaders/seaweed.gdshaderinc"
