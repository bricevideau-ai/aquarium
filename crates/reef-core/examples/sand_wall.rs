//! Print the layered record of a few wall columns of a saved tank.
//! `cargo run --release -p reef-core --example sand_wall -- state.reef`
fn main() {
    let path = std::env::args().nth(1).expect("state.reef path");
    let w = reef_core::snapshot::load_checkpoint(&path).expect("load");
    let s = &w.sand;
    for i in [20usize, 60, 120, 180, 220] {
        let c = reef_kernels::idx_2d(i, s.nz - 1, s.nx);
        let Some((fines, age)) = s.wall_column(c) else {
            continue;
        };
        let top = ((s.h[c] - s.base_y) / reef_core::sandbed::WALL_BIN_M).ceil() as usize;
        println!(
            "front wall x={:.3} m, surface {:.1} mm above screen, open {}, D_b {:.2e}",
            (i as f32 + 0.5) * s.dx,
            (s.h[c] - s.base_y) * 1e3,
            s.open[c],
            s.db_surface[c]
        );
        let mut line = String::new();
        for b in (0..top.min(fines.len())).rev().step_by(3) {
            line += &format!(" {:.1}%/{:.0}d", fines[b] * 100.0, age[b] / 86_400.0);
        }
        println!("  top->bottom fines/age:{line}");
    }
}
