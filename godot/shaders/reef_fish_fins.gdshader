shader_type spatial;
render_mode cull_disabled, depth_draw_always;

// Light falls through to the far side
#define THIN 0.7
#define FINS
#include "res://shaders/reef_fish.gdshaderinc"
