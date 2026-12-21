//! Where can the clean-up crew go, and where does cyanobacteria grow?
//! `cargo run --release -p reef-core --example grazer_access -- <state.reef>`
use reef_core::ecology::SnailSpecies;
use reef_kernels::PatchMaterial;
use reef_procgen::TankDimensions;

fn main() {
    let path = std::env::args().nth(1).expect("state.reef path");
    let w = reef_core::snapshot::load_checkpoint(&path).expect("load");
    let p = &w.baked.patches;
    let eco = &w.ecology;
    let n = p.len();
    let tank: TankDimensions = w.config.dimensions;
    for sp in [SnailSpecies::Trochus, SnailSpecies::Cerith] {
        let walk = eco.walkable_mask(sp);
        let mut seen = vec![false; n];
        let mut stack: Vec<usize> = eco
            .snails
            .iter()
            .filter(|s| s.species == sp)
            .map(|s| s.patch_idx)
            .collect();
        for &s in &stack {
            seen[s] = true;
        }
        while let Some(i) = stack.pop() {
            for e in p.nbr_offsets[i] as usize..p.nbr_offsets[i + 1] as usize {
                let j = p.nbr_indices[e] as usize;
                if walk[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        let mut by_mat = std::collections::BTreeMap::new();
        for i in 0..n {
            let m = format!("{:?}", PatchMaterial::from_u8(p.material[i]));
            let e = by_mat.entry(m).or_insert([0.0f32; 3]);
            e[0] += p.area_m2[i];
            if walk[i] {
                e[1] += p.area_m2[i];
            }
            if seen[i] {
                e[2] += p.area_m2[i];
            }
        }
        println!("{sp:?}: material  total_cm2  walkable%  reached%");
        for (m, a) in by_mat {
            println!(
                "  {m:10} {:8.0} {:6.1} {:6.1}",
                a[0] * 1e4,
                100.0 * a[1] / a[0],
                100.0 * a[2] / a[0]
            );
        }
    }
    // Glass rows off-limits to Trochus
    {
        let tw = eco.walkable_mask(SnailSpecies::Trochus);
        let mut rows = std::collections::BTreeMap::new();
        for i in 0..n {
            if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::GlassBack {
                continue;
            }
            let e = rows.entry((p.pos_y[i] * 1000.0) as i32).or_insert((0, 0));
            e.0 += 1;
            if tw[i] {
                e.1 += 1;
            }
        }
        println!("back glass rows (y mm: walkable/total): {:?}", rows);
    }
    // Why rock is off-limits to Trochus
    let tw0 = eco.walkable_mask(SnailSpecies::Trochus);
    let (mut low, mut tight, mut inv, mut tot) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut gaps = Vec::new();
    for i in 0..n {
        if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock || tw0[i] {
            continue;
        }
        let a = p.area_m2[i];
        tot += a;
        let ys = w.baked.field.sand_height(p.pos_x[i], p.pos_z[i]);
        if p.pos_y[i] <= ys + 0.005 {
            low += a;
            continue;
        }
        if p.norm_y[i] <= -0.95 {
            inv += a;
            continue;
        }
        tight += a;
        // free distance along the normal
        let mut d = 0.0f32;
        while d < 0.05 {
            let q = [
                p.pos_x[i] + p.norm_x[i] * d,
                p.pos_y[i] + p.norm_y[i] * d,
                p.pos_z[i] + p.norm_z[i] * d,
            ];
            if d > 0.003
                && (w.baked.field.eval_rock_sdf(q) < 0.0
                    || q[1] < w.baked.field.sand_height(q[0], q[2]))
            {
                break;
            }
            d += 0.002;
        }
        gaps.push(d);
    }
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |f: f32| {
        gaps.get(((gaps.len() as f32 - 1.0) * f) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    println!("rock off-limits {:.0} cm2: at sand {:.0}, inverted {:.0}, tight {:.0} (free gap p10 {:.3} p50 {:.3} p90 {:.3} m)", tot*1e4, low*1e4, inv*1e4, tight*1e4, q(0.1), q(0.5), q(0.9));
    // Cyano hot spots
    let cy = &eco.algae_cover[2 * n..3 * n];
    let mut idx: Vec<usize> = (0..n).filter(|&i| cy[i] > 0.2).collect();
    idx.sort_by(|a, b| cy[*b].partial_cmp(&cy[*a]).unwrap());
    let tw = eco.walkable_mask(SnailSpecies::Trochus);
    let cw = eco.walkable_mask(SnailSpecies::Cerith);
    println!(
        "cyano>20%: {} patches, {:.1} cm2",
        idx.len(),
        idx.iter().map(|&i| p.area_m2[i]).sum::<f32>() * 1e4
    );
    for &i in idx.iter().take(25) {
        let wall = p.pos_x[i]
            .min(tank.length_x - p.pos_x[i])
            .min(p.pos_z[i])
            .min(tank.depth_z - p.pos_z[i]);
        println!("  cy {:.2} {:?} pos ({:.3},{:.3},{:.3}) ny {:.2} wall {:.3} shear {:.4} dbl {:.5} det {:.2} walk T{} C{}",
            cy[i], PatchMaterial::from_u8(p.material[i]), p.pos_x[i], p.pos_y[i], p.pos_z[i], p.norm_y[i], wall,
            w.flow.patch_wall_shear_pa[i], w.flow.patch_dbl_thickness_m[i], eco.detritus_g_m2[i], tw[i] as u8, cw[i] as u8);
    }
}
