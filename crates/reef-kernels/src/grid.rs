//! Multi-scale grid dimensions, cell/material enums, and zero-copy indexing helpers.
//!
//! Indexing convention:
//! - 3D regular volumes (`LBM` and `Bulk3D`) use standard `X -> Y -> Z` order
//!   (`ix + nx * (iy + ny * iz)`), which is zero-copy compatible with ANARI
//!   `structuredRegular`, VTK `vtkImageData`, and Godot 4 `ImageTexture3D`.
//! - 2.5D terrain-following Jaubert sand columns use layer-major order
//!   (`k * (nx * nz) + (ix + nx * iz)`) for coalesced vertical sweeps.

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GridDims3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub dx: f32,
    pub origin: [f32; 3],
    pub _pad: u32,
}

impl GridDims3D {
    #[inline]
    pub const fn new(nx: u32, ny: u32, nz: u32, dx: f32, origin: [f32; 3]) -> Self {
        Self {
            nx,
            ny,
            nz,
            dx,
            origin,
            _pad: 0,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        (self.nx as usize) * (self.ny as usize) * (self.nz as usize)
    }

    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub const fn idx(&self, ix: usize, iy: usize, iz: usize) -> usize {
        idx_3d(ix, iy, iz, self.nx as usize, self.ny as usize)
    }

    #[inline]
    pub fn cell_center(&self, ix: usize, iy: usize, iz: usize) -> [f32; 3] {
        [
            self.origin[0] + (ix as f32 + 0.5) * self.dx,
            self.origin[1] + (iy as f32 + 0.5) * self.dx,
            self.origin[2] + (iz as f32 + 0.5) * self.dx,
        ]
    }

    #[inline]
    pub fn world_to_cell(&self, pos: [f32; 3]) -> Option<(usize, usize, usize)> {
        let fx = (pos[0] - self.origin[0]) / self.dx;
        let fy = (pos[1] - self.origin[1]) / self.dx;
        let fz = (pos[2] - self.origin[2]) / self.dx;
        if fx < 0.0 || fy < 0.0 || fz < 0.0 {
            return None;
        }
        let ix = fx as usize;
        let iy = fy as usize;
        let iz = fz as usize;
        if ix < self.nx as usize && iy < self.ny as usize && iz < self.nz as usize {
            Some((ix, iy, iz))
        } else {
            None
        }
    }

    #[inline]
    pub fn world_to_clamped_cell(&self, pos: [f32; 3]) -> (usize, usize, usize) {
        let fx = ((pos[0] - self.origin[0]) / self.dx).floor() as isize;
        let fy = ((pos[1] - self.origin[1]) / self.dx).floor() as isize;
        let fz = ((pos[2] - self.origin[2]) / self.dx).floor() as isize;
        let ix = fx.clamp(0, self.nx as isize - 1) as usize;
        let iy = fy.clamp(0, self.ny as isize - 1) as usize;
        let iz = fz.clamp(0, self.nz as isize - 1) as usize;
        (ix, iy, iz)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GridDims2D {
    pub nx: u32,
    pub nz: u32,
    pub dx: f32,
    pub origin_x: f32,
    pub origin_z: f32,
    pub _pad: [u32; 3],
}

impl GridDims2D {
    #[inline]
    pub const fn new(nx: u32, nz: u32, dx: f32, origin_x: f32, origin_z: f32) -> Self {
        Self {
            nx,
            nz,
            dx,
            origin_x,
            origin_z,
            _pad: [0; 3],
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        (self.nx as usize) * (self.nz as usize)
    }

    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub const fn idx(&self, ix: usize, iz: usize) -> usize {
        idx_2d(ix, iz, self.nx as usize)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SandDims25D {
    pub nx: u32,
    pub nz: u32,
    pub n_sand_layers: u32,
    pub has_plenum: u32, // 1 = layer 0 is plenum, layers 1..=n_sand_layers are sand
    pub dx_horiz: f32,
    pub plenum_height: f32,
    pub origin_x: f32,
    pub origin_z: f32,
}

impl SandDims25D {
    #[inline]
    pub const fn total_layers(&self) -> usize {
        (self.n_sand_layers + self.has_plenum) as usize
    }

    #[inline]
    pub const fn columns(&self) -> usize {
        (self.nx as usize) * (self.nz as usize)
    }

    /// Column of sand at world `(x, z)`, the nearest one for places outside.
    #[inline]
    pub fn column_at(&self, x: f32, z: f32) -> (usize, usize) {
        cell_2d(x, z, self.dx_horiz, self.nx as usize, self.nz as usize)
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.total_layers() * self.columns()
    }

    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub const fn idx(&self, ix: usize, layer: usize, iz: usize) -> usize {
        idx_sand(ix, layer, iz, self.nx as usize, self.nz as usize)
    }
}

/// Zero-copy `X -> Y -> Z` 3D index matching ANARI `structuredRegular`, VTK, and Godot `ImageTexture3D`.
#[inline]
pub const fn idx_3d(ix: usize, iy: usize, iz: usize, nx: usize, ny: usize) -> usize {
    ix + nx * (iy + ny * iz)
}

#[inline]
pub const fn idx_2d(ix: usize, iz: usize, nx: usize) -> usize {
    ix + nx * iz
}

/// Cell of a grid that starts at 0 at `(x, z)`, the nearest one for places outside.
#[inline]
pub fn cell_2d(x: f32, z: f32, dx: f32, nx: usize, nz: usize) -> (usize, usize) {
    // The cast takes what is negative to 0
    (
        ((x / dx) as usize).min(nx - 1),
        ((z / dx) as usize).min(nz - 1),
    )
}

/// Layer-major 2.5D index for coalesced vertical sweeps in the Jaubert sand bed.
#[inline]
pub const fn idx_sand(ix: usize, layer: usize, iz: usize, nx: usize, nz: usize) -> usize {
    layer * (nx * nz) + (ix + nx * iz)
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    Fluid = 0,
    SolidRockOrGlass = 1,
    PorousSand = 2,
    TopFreeSlip = 3,
}

impl CellKind {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Fluid,
            1 => Self::SolidRockOrGlass,
            2 => Self::PorousSand,
            3 => Self::TopFreeSlip,
            _ => Self::SolidRockOrGlass,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchMaterial {
    LiveRock = 0,
    SandTop = 1,
    GlassFront = 2,
    GlassBack = 3,
    GlassLeft = 4,
    GlassRight = 5,
}

impl PatchMaterial {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::LiveRock,
            1 => Self::SandTop,
            2 => Self::GlassFront,
            3 => Self::GlassBack,
            4 => Self::GlassLeft,
            5 => Self::GlassRight,
            _ => Self::LiveRock,
        }
    }
}
