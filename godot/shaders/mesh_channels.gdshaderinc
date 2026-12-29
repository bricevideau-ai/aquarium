// Numbers that stand in the meshes of the rock and the sand, the same as in the Rust code of the viewer
// (crates/reef-godot/src: paint.rs, sandvis.rs, urchinvis.rs).

// `UV.x` is the material divided by this: 0 live rock, 0.6 the rock whose relief is in its mesh
// (FINE_ROCK), 1 sand, 2 and more glass
const float MATERIALS = 5.0;
// Depth below the sand surface comes in shares of this (m)
const float DEPTH_UV_M = 0.1;
// `CUSTOM1.g` is the share of fines times this
const float FINES_X = 4.0;
// From not bare to bare on the scraped glass
const vec2 BARE_EDGE = vec2(0.05, 0.55);
