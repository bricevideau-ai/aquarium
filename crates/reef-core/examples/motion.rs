//! Moves the animals of a checkpoint as the viewer does, and prints a hash of where that leaves each group. For
//! `scripts/check_same_results.sh`, since `reef-cli` never moves them.
//!
//! Only the numbers count, in order, not the names of types and fields, so that these can be changed.
//! Usage: `cargo run --release -p reef-core --example motion -- state.reef`

use reef_core::snapshot::load_checkpoint;
use std::fmt::{Debug, Write};
use std::hash::{DefaultHasher, Hasher};

/// Time between two frames (s), frames between two steps of the simulation, and steps.
const FRAME_S: f32 = 1.0 / 30.0;
const FRAMES: usize = 1200;
const STEP_S: f32 = 20.0;
const STEPS: usize = 4;

/// Hashes the numbers in what is written to it.
#[derive(Default)]
struct Numbers {
    hash: DefaultHasher,
    in_name: bool,
    in_number: bool,
}

impl Write for Numbers {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for c in s.bytes() {
            let exponent = c == b'e' && self.in_number;
            let of_number = c.is_ascii_digit() || matches!(c, b'.' | b'-') || exponent;
            self.in_name =
                !exponent && (c.is_ascii_alphabetic() || c == b'_') || self.in_name && of_number;
            self.in_number = of_number && !self.in_name;
            if !self.in_name {
                self.hash.write_u8(if of_number { c } else { b' ' });
            }
        }
        Ok(())
    }
}

fn show(name: &str, what: &dyn Debug) {
    let mut numbers = Numbers::default();
    write!(numbers, "{what:?}").expect("hash");
    println!("{name}: {:016x}", numbers.hash.finish());
}

fn main() {
    let path = std::env::args().nth(1).expect("a .reef checkpoint");
    let mut w = load_checkpoint(path).expect("load checkpoint");
    for _ in 0..STEPS {
        for _ in 0..FRAMES {
            w.advance_snails_visual(FRAME_S);
        }
        w.step_seconds(STEP_S);
        show("snails", &w.ecology.snails);
        show("urchins", &w.urchins.urchins);
        show("sand stars", &w.sand_stars.stars);
        show("cucumbers", &w.cucumbers.cucumbers);
        show("shrimps", &w.shrimps.shrimps);
        show("fishes", &w.fishes.fishes);
        show("settled", &w.settled.animals);
        show("sand", &w.sand.h);
    }
}
