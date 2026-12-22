//! Where the sand bed makes hydrogen sulfide and why: carbon supply, redox state and H2S by
//! column group (open centre, open near glass, under rock) from a checkpoint.
//! `cargo run --release -p reef-core --example h2s_budget -- <state.reef> [days to continue]`
use reef_kernels::chem::*;
use reef_kernels::{idx_2d, idx_sand, PatchMaterial};

fn main() {
    let path = std::env::args().nth(1).expect("state.reef path");
    let days: f32 = std::env::args().nth(2).map_or(0.0, |d| d.parse().unwrap());
    let mut w = reef_core::snapshot::load_checkpoint(&path).expect("load");
    if days > 0.0 {
        w.step_days(days);
    }
    let sc = &w.sand_chem;
    let d = sc.dims;
    let (nx, nz, nl, n) = (d.nx as usize, d.nz as usize, d.total_layers(), d.len());
    let open = &w.baked.sand_open_fraction;
    // Detritus and wall shear per sand column
    let p = &w.baked.patches;
    let mut det = vec![0.0f32; nx * nz];
    let mut shear = vec![0.0f32; nx * nz];
    let mut area = vec![0.0f32; nx * nz];
    for i in 0..p.len() {
        if PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop {
            let ix = ((p.pos_x[i] / d.dx_horiz) as usize).min(nx - 1);
            let iz = ((p.pos_z[i] / d.dx_horiz) as usize).min(nz - 1);
            let c = idx_2d(ix, iz, nx);
            let a = p.area_m2[i];
            det[c] += w.ecology.detritus_g_m2[i] * a;
            shear[c] += w.flow.patch_wall_shear_pa[i] * a;
            area[c] += a;
        }
    }
    let group = |ix: usize, iz: usize| -> usize {
        let edge = ix < 2 || iz < 2 || ix + 2 >= nx || iz + 2 >= nz;
        match open[idx_2d(ix, iz, nx)] {
            o if o <= 0.05 => 0,
            o if o < 0.9 => 1,
            _ if edge => 2,
            _ => 3,
        }
    };
    let names = [
        "under rock",
        "rock edge",
        "open, <4cm from glass",
        "open, centre",
    ];
    for (g, name) in names.iter().enumerate() {
        let cols: Vec<(usize, usize)> = (0..nz)
            .flat_map(|z| (0..nx).map(move |x| (x, z)))
            .filter(|&(x, z)| group(x, z) == g)
            .collect();
        let m = cols.len().max(1) as f32;
        let col_mean = |f: &dyn Fn(usize) -> f32| {
            cols.iter().map(|&(x, z)| f(idx_2d(x, z, nx))).sum::<f32>() / m
        };
        println!(
            "\n{name}: {} columns | detritus {:.2} g/m2 | shear {:.4} Pa | infauna {:.2}",
            cols.len(),
            col_mean(&|c| if area[c] > 0.0 { det[c] / area[c] } else { 0.0 }),
            col_mean(&|c| if area[c] > 0.0 {
                shear[c] / area[c]
            } else {
                0.0
            }),
            col_mean(&|c| w.ecology.infauna_density[c]),
        );
        println!(
            "  depth cm    O2 mg/L   NO3 mg/L   DOC umol/L  H2S mg/L (max)   pH   denit guild"
        );
        for k in (0..nl).rev().filter(|k| *k == 0 || (nl - 1 - k) % 3 == 0) {
            let mean = |sp: usize| {
                cols.iter()
                    .map(|&(x, z)| sc.conc[sp * n + idx_sand(x, k, z, nx, nz)])
                    .sum::<f32>()
                    / m
            };
            let max = cols
                .iter()
                .map(|&(x, z)| sc.conc[SP_H2S * n + idx_sand(x, k, z, nx, nz)])
                .fold(0.0, f32::max);
            let ph = cols
                .iter()
                .map(|&(x, z)| sc.ph[idx_sand(x, k, z, nx, nz)])
                .sum::<f32>()
                / m;
            let gd = cols
                .iter()
                .map(|&(x, z)| sc.guilds[GUILD_DENIT * n + idx_sand(x, k, z, nx, nz)])
                .sum::<f32>()
                / m;
            let depth = if k == 0 {
                "plenum".into()
            } else {
                format!(
                    "{:.1}",
                    ((nl - 1 - k) as f32 + 0.5) * w.config.bed.sand_mean_depth_m * 100.0
                        / d.n_sand_layers as f32
                )
            };
            println!(
                "  {depth:>8} {:10.2} {:10.2} {:10.1} {:10.4} ({:.3}) {:6.2} {:8.2}",
                mean(SP_O2) * 32.0,
                mean(SP_NO3) * 62.0,
                mean(SP_DOC) * 1000.0,
                mean(SP_H2S) * 34.08,
                max * 34.08,
                ph,
                gd
            );
        }
    }
    println!("\ncolumn max H2S (mg/L x100), rows back to front; '..' = under rock and < 0.005");
    for z in 0..nz {
        let row: Vec<String> = (0..nx)
            .map(|x| {
                let h = (0..nl)
                    .map(|k| sc.conc[SP_H2S * n + idx_sand(x, k, z, nx, nz)] * 34.08)
                    .fold(0.0, f32::max);
                if h < 0.005 && group(x, z) == 0 {
                    " ..".into()
                } else {
                    format!("{:3.0}", h * 100.0)
                }
            })
            .collect();
        println!("{}", row.join(""));
    }
    let w_top: Vec<f32> = w
        .darcy
        .q_top
        .iter()
        .map(|q| q / (d.dx_horiz * d.dx_horiz) * 86400.0 * 100.0)
        .collect();
    println!("\nseepage out of the sand (mm/day; negative = drawn in)");
    for z in 0..nz {
        println!(
            "{}",
            (0..nx)
                .map(|x| format!("{:5.0}", w_top[idx_2d(x, z, nx)] * 10.0))
                .collect::<String>()
        );
    }
    let (mut up, mut dn) = ((0.0, 0), (0.0, 0));
    for c in 0..nx * nz {
        if open[c] > 0.9 {
            let h = (0..nl)
                .map(|k| sc.conc[SP_H2S * n + k * nx * nz + c] * 34.08)
                .fold(0.0, f32::max);
            let e = if w_top[c] > 0.0 { &mut up } else { &mut dn };
            e.0 += h;
            e.1 += 1;
        }
    }
    println!(
        "open columns: seeping out mean max-H2S {:.3} (n={}), drawing in {:.3} (n={})",
        up.0 / up.1 as f32,
        up.1,
        dn.0 / dn.1 as f32,
        dn.1
    );
    println!("\nsettled detritus (g/m2 x10)");
    for z in 0..nz {
        let row: Vec<String> = (0..nx)
            .map(|x| {
                let c = idx_2d(x, z, nx);
                if area[c] > 0.0 {
                    format!("{:3.0}", det[c] / area[c] * 10.0)
                } else {
                    " ..".into()
                }
            })
            .collect();
        println!("{}", row.join(""));
    }
}
