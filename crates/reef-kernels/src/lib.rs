//! Pure, `no_std`-friendly compute kernels and `#[repr(C)]` POD grid/field types.
//!
//! All inner kernels operate strictly on flat Structure-of-Arrays (SoA) slices
//! (`&[f32]`, `&mut [f32]`, `&[u8]`) with no heap allocation inside inner loops,
//! making them cache-friendly on CPU (`rayon`) and directly portable to `claspr`
//! (single-source OpenCL via `rust-gpu`) or WGSL/Vulkan compute shaders.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod chem;
pub mod ecology;
pub mod granular;
pub mod grid;
pub mod lbm;
pub mod rates;
pub mod scalar;
pub mod sdf_math;
pub mod seawater;
#[cfg(feature = "std")]
pub mod sparse;
pub mod units;
pub mod wide;

pub use grid::{
    cell_2d, idx_2d, idx_3d, idx_sand, CellKind, GridDims2D, GridDims3D, PatchMaterial, SandDims25D,
};
