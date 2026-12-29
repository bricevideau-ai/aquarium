//! Headless CLI for running Phase 0–2 Jaubert reef simulations, physics & biogeochemistry
//! verification suites, and exporting `.reef` checkpoints, `.csv` telemetry, and VTK XML bundles.

mod args;
mod report;
mod run;
mod telemetry;
mod verify;

use clap::Parser;

use args::{Cli, Commands};

fn main() {
    match Cli::parse().command {
        Commands::Run(args) => run::run(&args),
        Commands::Verify { group } => verify::run(group),
    }
}
