//! List the separate pieces of the fine visual rock mesh for the default tank (or a preset):
//! `cargo run --release -p reef-core --example rock_fragments -- [preset 0..2] [seed]`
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
    let mesh = build_visual_rock_mesh(&field, &VisualRockOptions::default());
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
