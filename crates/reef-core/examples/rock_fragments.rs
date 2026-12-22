//! List the separate pieces of the fine visual rock mesh for the default tank (or a preset):
//! `cargo run --release -p reef-core --example rock_fragments -- [preset 0..2] [seed]`
//!
//! `NECK=mm`, `VISUAL_NECK=mm` and `PIT_DEPTH=mm` override the tank's thin-neck cutoffs
//! (`RockAttachment`).
//!
//! `LOBES=r` (mm) instead lists lobes of the visual rock SDF that hang by necks thinner than
//! about `2 r`, before the mesher cuts them (`DETAIL=0` drops the erosion detail);
//! `REEF_DEBUG_LOBES=1` prints how much the mesher cut.
use reef_procgen::visual_rock::{build_visual_rock_mesh, VisualRockOptions};
use reef_procgen::{AquascapeField, AquascapePreset};

fn main() {
    let mut cfg = reef_core::TankConfig::default();
    if let Some(p) = std::env::args().nth(1).and_then(|s| s.parse::<u32>().ok()) {
        cfg.aquascape.preset = match p {
            0 => AquascapePreset::CentralBommie,
            1 => AquascapePreset::TwinIslandCanyon,
            _ => AquascapePreset::ReefSlopeLedge,
        };
    }
    if let Some(s) = std::env::args().nth(2).and_then(|s| s.parse::<u64>().ok()) {
        cfg.aquascape.seed = s;
    }
    let env_mm = |name: &str, v: &mut f32| {
        if let Some(x) = std::env::var(name).ok().and_then(|s| s.parse().ok()) {
            *v = x;
        }
    };
    let att = &mut cfg.aquascape.attachment;
    env_mm("NECK", &mut att.neck_cutoff_mm);
    env_mm("VISUAL_NECK", &mut att.visual_neck_cutoff_mm);
    env_mm("PIT_DEPTH", &mut att.pit_full_depth_mm);
    println!(
        "preset {:?} seed {}",
        cfg.aquascape.preset, cfg.aquascape.seed
    );
    let field = AquascapeField::from_config(cfg.dimensions, cfg.bed.clone(), &cfg.aquascape);
    if let Some(r) = std::env::var("LOBES")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
    {
        lobes(&field, r * 1e-3);
        return;
    }
    if std::env::var_os("PIECES").is_some() {
        for (i, pc) in field.pieces.iter().enumerate() {
            println!(
                "piece {i} {:?} cluster {} pos {:.3?} scale {:.3?}",
                pc.archetype, pc.cluster_id, pc.position, pc.scale
            );
        }
        return;
    }
    if std::env::var_os("COARSE").is_some() {
        coarse(field);
        return;
    }
    let mesh = build_visual_rock_mesh(&field, &VisualRockOptions::default());
    // NEAR=x,y,z,r (m): count mesh vertices inside that ball
    if let Some(v) = std::env::var("NEAR").ok() {
        let q: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
        let inside = mesh
            .positions
            .iter()
            .filter(|p| {
                (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2) < q[3] * q[3]
            })
            .count();
        println!("{inside} vertices within {} m of {:?}", q[3], &q[..3]);
    }
    if let Some(r) = std::env::var("MESH_LOBES")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
    {
        mesh_lobes(&field, &mesh.positions, &mesh.indices, r * 1e-3);
        return;
    }
    // Components over the kept triangles, welding coincident vertices
    let n = mesh.positions.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut weld = std::collections::HashMap::new();
    for (i, p) in mesh.positions.iter().enumerate() {
        let k = [
            (p[0] * 1e4).round() as i32,
            (p[1] * 1e4).round() as i32,
            (p[2] * 1e4).round() as i32,
        ];
        let f = *weld.entry(k).or_insert(i);
        let (a, b) = (find(&mut parent, f), find(&mut parent, i));
        parent[b] = a;
    }
    for t in mesh.indices.chunks(3) {
        for &o in &t[1..] {
            let (a, b) = (
                find(&mut parent, t[0] as usize),
                find(&mut parent, o as usize),
            );
            parent[b] = a;
        }
    }
    let mut comps: std::collections::HashMap<usize, (usize, [f32; 3], [f32; 3], f32)> =
        Default::default();
    let mut used = vec![false; n];
    for t in mesh.indices.chunks(3) {
        for &v in t {
            used[v as usize] = true;
        }
    }
    for i in 0..n {
        if !used[i] {
            continue;
        }
        let r = find(&mut parent, i);
        let p = mesh.positions[i];
        let e = comps
            .entry(r)
            .or_insert((0, [f32::MAX; 3], [f32::MIN; 3], f32::MAX));
        e.0 += 1;
        for a in 0..3 {
            e.1[a] = e.1[a].min(p[a]);
            e.2[a] = e.2[a].max(p[a]);
        }
        e.3 = e.3.min(p[1] - field.sand_height(p[0], p[2]));
    }
    let mut v: Vec<_> = comps.into_values().collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.0));
    println!("{} pieces", v.len());
    for (cnt, lo, hi, gap) in v.iter().take(30) {
        println!(
            "  {cnt:7} verts  x {:.3}-{:.3} y {:.3}-{:.3} z {:.3}-{:.3}  lowest gap to sand {:.1} mm",
            lo[0], hi[0], lo[1], hi[1], lo[2], hi[2], gap * 1e3
        );
    }
}

/// Lobes hanging off the rock by thin necks: solid voxels eroded by `r` (SDF < -r), split into
/// components; a component that does not reach near the sand is held up only by necks
/// thinner than about `2 r`.
#[allow(dead_code)]
pub fn lobes(field: &AquascapeField, r: f32) {
    use rayon::prelude::*;
    use reef_procgen::visual_rock::visual_rock_sdf;
    let opts = VisualRockOptions {
        detail: std::env::var("DETAIL")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0),
        ..Default::default()
    };
    let ds = 0.002f32;
    let t = field.tank;
    let (nx, ny, nz) = (
        (t.length_x / ds) as usize,
        (t.water_surface_y / ds) as usize,
        (t.depth_z / ds) as usize,
    );
    let solid: Vec<bool> = (0..nx * ny * nz)
        .into_par_iter()
        .map(|c| {
            let (i, j, k) = (c % nx, (c / nx) % ny, c / (nx * ny));
            let p = [
                (i as f32 + 0.5) * ds,
                (j as f32 + 0.5) * ds,
                (k as f32 + 0.5) * ds,
            ];
            if p[1] < field.sand_height(p[0], p[2]) {
                return false;
            }
            visual_rock_sdf(field, p, &opts) < -r
        })
        .collect();
    let mut label = vec![u32::MAX; solid.len()];
    let mut comps = Vec::new();
    for s in 0..solid.len() {
        if !solid[s] || label[s] != u32::MAX {
            continue;
        }
        let id = comps.len() as u32;
        let mut stack = vec![s];
        label[s] = id;
        let (mut n, mut gap, mut lo, mut hi) = (0usize, f32::MAX, [f32::MAX; 3], [f32::MIN; 3]);
        while let Some(c) = stack.pop() {
            n += 1;
            let (i, j, k) = (c % nx, (c / nx) % ny, c / (nx * ny));
            let p = [
                (i as f32 + 0.5) * ds,
                (j as f32 + 0.5) * ds,
                (k as f32 + 0.5) * ds,
            ];
            gap = gap.min(p[1] - field.sand_height(p[0], p[2]));
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
            let nb = [
                (i > 0).then(|| c - 1),
                (i + 1 < nx).then(|| c + 1),
                (j > 0).then(|| c - nx),
                (j + 1 < ny).then(|| c + nx),
                (k > 0).then(|| c - nx * ny),
                (k + 1 < nz).then(|| c + nx * ny),
            ];
            for q in nb.into_iter().flatten() {
                if solid[q] && label[q] == u32::MAX {
                    label[q] = id;
                    stack.push(q);
                }
            }
        }
        comps.push((n, gap, lo, hi));
    }
    comps.sort_by_key(|c| std::cmp::Reverse(c.0));
    println!("eroded by {:.1} mm: {} parts", r * 1e3, comps.len());
    for (n, gap, lo, hi) in comps.iter().filter(|c| c.1 > 0.01 && c.0 >= 20) {
        println!(
            "  lobe {:>6} vox ({:.1} cm3) x {:.3}-{:.3} y {:.3}-{:.3} z {:.3}-{:.3} lowest {:.1} mm above sand",
            n,
            *n as f32 * ds * ds * ds * 1e6,
            lo[0], hi[0], lo[1], hi[1], lo[2], hi[2],
            gap * 1e3
        );
    }
}

/// Pieces of the coarse simulation mesh (LiveRock quads) that the viewer draws until the fine
/// rock is ready.
fn coarse(field: AquascapeField) {
    use reef_kernels::grid::PatchMaterial;
    let baked = reef_procgen::bake_aquascape(field);
    let m = &baked.mesh;
    let n = m.positions.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let rock: Vec<usize> = (0..m.quad_indices.len())
        .filter(|&q| PatchMaterial::from_u8(baked.patches.material[q]) == PatchMaterial::LiveRock)
        .collect();
    for &q in &rock {
        let v = m.quad_indices[q];
        for &o in &v[1..] {
            let (a, b) = (
                find(&mut parent, v[0] as usize),
                find(&mut parent, o as usize),
            );
            parent[b] = a;
        }
    }
    let mut comps: std::collections::HashMap<usize, (usize, [f32; 3], [f32; 3], f32)> =
        Default::default();
    for &q in &rock {
        for &v in &m.quad_indices[q] {
            let p = m.positions[v as usize];
            let r = find(&mut parent, v as usize);
            let e = comps
                .entry(r)
                .or_insert((0, [f32::MAX; 3], [f32::MIN; 3], f32::MAX));
            e.0 += 1;
            for a in 0..3 {
                e.1[a] = e.1[a].min(p[a]);
                e.2[a] = e.2[a].max(p[a]);
            }
            e.3 = e.3.min(p[1] - baked.field.sand_height(p[0], p[2]));
        }
    }
    let mut v: Vec<_> = comps.into_values().collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.0));
    println!("coarse mesh: {} rock pieces", v.len());
    for (cnt, lo, hi, gap) in v {
        println!(
            "  {cnt:>7} quad-corners  x {:.3}-{:.3} y {:.3}-{:.3} z {:.3}-{:.3}  lowest gap {:.1} mm",
            lo[0], hi[0], lo[1], hi[1], lo[2], hi[2], gap * 1e3
        );
    }
}

/// Lobes of the final mesh held by necks thinner than about `2 r`: voxelize the mesh by ray
/// parity along x, erode by `r`, split into 6-connected parts and list those well above the sand.
fn mesh_lobes(field: &AquascapeField, pos: &[[f32; 3]], idx: &[u32], r: f32) {
    let ds = 0.0012f32;
    let t = field.tank;
    let (nx, ny, nz) = (
        (t.length_x / ds) as usize,
        (t.water_surface_y / ds) as usize,
        (t.depth_z / ds) as usize,
    );
    // x crossings per (j, k) ray
    let mut hits: Vec<Vec<f32>> = vec![Vec::new(); ny * nz];
    for tri in idx.chunks(3) {
        let [a, b, c] = [
            pos[tri[0] as usize],
            pos[tri[1] as usize],
            pos[tri[2] as usize],
        ];
        let (ylo, yhi) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        let (zlo, zhi) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
        let j0 = ((ylo / ds - 0.5).ceil().max(0.0)) as usize;
        let k0 = ((zlo / ds - 0.5).ceil().max(0.0)) as usize;
        let mut j = j0;
        while j < ny && (j as f32 + 0.5) * ds <= yhi {
            let y = (j as f32 + 0.5) * ds;
            let mut k = k0;
            while k < nz && (k as f32 + 0.5) * ds <= zhi {
                let z = (k as f32 + 0.5) * ds;
                // barycentric in the yz plane
                let d = (b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2]);
                if d.abs() > 1e-14 {
                    let u = ((y - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (z - a[2])) / d;
                    let v = ((b[1] - a[1]) * (z - a[2]) - (y - a[1]) * (b[2] - a[2])) / d;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        hits[j + ny * k].push(a[0] + u * (b[0] - a[0]) + v * (c[0] - a[0]));
                    }
                }
                k += 1;
            }
            j += 1;
        }
    }
    let id = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
    let mut inside = vec![false; nx * ny * nz];
    for k in 0..nz {
        for j in 0..ny {
            let h = &mut hits[j + ny * k];
            h.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in h.chunks(2) {
                if pair.len() < 2 {
                    break;
                }
                let i0 = ((pair[0] / ds - 0.5).ceil().max(0.0)) as usize;
                let i1 = ((pair[1] / ds - 0.5).floor()) as isize;
                for i in i0..=(i1.max(-1) as usize).min(nx - 1) {
                    if (i1 as i64) < i0 as i64 {
                        break;
                    }
                    inside[id(i, j, k)] = true;
                }
            }
        }
    }
    let rv = (r / ds).ceil() as isize;
    let mut stencil = Vec::new();
    for dk in -rv..=rv {
        for dj in -rv..=rv {
            for di in -rv..=rv {
                if ((di * di + dj * dj + dk * dk) as f32).sqrt() * ds <= r {
                    stencil.push((di, dj, dk));
                }
            }
        }
    }
    use rayon::prelude::*;
    let core: Vec<bool> = (0..inside.len())
        .into_par_iter()
        .map(|c| {
            if !inside[c] {
                return false;
            }
            let (i, j, k) = (
                (c % nx) as isize,
                ((c / nx) % ny) as isize,
                (c / (nx * ny)) as isize,
            );
            stencil.iter().all(|&(a, b, d)| {
                let (x, y, z) = (i + a, j + b, k + d);
                x >= 0
                    && y >= 0
                    && z >= 0
                    && (x as usize) < nx
                    && (y as usize) < ny
                    && (z as usize) < nz
                    && inside[id(x as usize, y as usize, z as usize)]
            })
        })
        .collect();
    let mut seen = vec![false; core.len()];
    let mut out = Vec::new();
    for s in 0..core.len() {
        if !core[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        let mut st = vec![s];
        let (mut n, mut gap, mut lo, mut hi) = (0usize, f32::MAX, [f32::MAX; 3], [f32::MIN; 3]);
        while let Some(c) = st.pop() {
            n += 1;
            let (i, j, k) = (c % nx, (c / nx) % ny, c / (nx * ny));
            let p = [
                (i as f32 + 0.5) * ds,
                (j as f32 + 0.5) * ds,
                (k as f32 + 0.5) * ds,
            ];
            gap = gap.min(p[1] - field.sand_height(p[0], p[2]));
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
            let nb = [
                (i > 0).then(|| c - 1),
                (i + 1 < nx).then(|| c + 1),
                (j > 0).then(|| c - nx),
                (j + 1 < ny).then(|| c + nx),
                (k > 0).then(|| c - nx * ny),
                (k + 1 < nz).then(|| c + nx * ny),
            ];
            for q in nb.into_iter().flatten() {
                if core[q] && !seen[q] {
                    seen[q] = true;
                    st.push(q);
                }
            }
        }
        out.push((n, gap, lo, hi));
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.0));
    let lobes: Vec<_> = out.iter().filter(|c| c.1 > 0.01).collect();
    println!(
        "mesh eroded by {:.1} mm: {} parts, {} lobes above 1 cm",
        r * 1e3,
        out.len(),
        lobes.len()
    );
    for (n, gap, lo, hi) in lobes.iter().take(8) {
        println!(
            "  lobe {:.2} cm3 x {:.3}-{:.3} y {:.3}-{:.3} z {:.3}-{:.3} lowest {:.1} mm above sand",
            *n as f32 * ds.powi(3) * 1e6,
            lo[0],
            hi[0],
            lo[1],
            hi[1],
            lo[2],
            hi[2],
            gap * 1e3
        );
    }
}
