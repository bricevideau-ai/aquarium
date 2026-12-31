//! The pecking order in a shoal of chromis. The largest bullies the others, the smallest most of all. It has only so
//! much time for that: in a larger group each gets less of it, and other big fishes keep it busy. The bullied eat less
//! and need more, so they stay thin and grow slowly; one that finds too little on top of that starves.

use crate::fish::Fish;

/// Others count as big from this share of the length of the bully on, and each takes this much of its
/// attention relative to that for its own shoal (assumed).
const BIG: f32 = 1.5;
const BUSY: f32 = 0.5;
/// How often the bully chases another when nothing else keeps it busy (1/s, assumed).
const CHASES_S: f32 = 3.0 / 60.0;

/// Between how much a bullied fish and one left alone of its shoal use at rest and what they use in it: a shoal
/// saves 25.9% (Nadler et al. 2016, *Chromis viridis*).
const LONELY: f32 = 1.0 / (1.0 - 0.259) - 1.0;
/// What bullying all the time takes from the food it finds, from the flesh it puts on (relative to a normal fish of
/// its length) and from its growth (assumed).
const SHUT_OUT: f32 = 0.5;
const THINNER: f32 = 0.35;
const SLOWER: f32 = 0.6;

/// The place of a fish in its shoal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Standing {
    /// How much the largest one bothers it, 0..1.
    pub bullied: f32,
    /// It should live in a shoal and has none.
    pub alone: bool,
    /// It is the largest, and chases the others this often (1/s).
    pub(crate) chases_s: f32,
}

impl Standing {
    /// How much more it breathes for that.
    pub(crate) fn breathes(&self) -> f32 {
        1.0 + LONELY * if self.alone { 1.0 } else { self.bullied }
    }

    /// The part of the food it would find alone that the others leave it.
    pub(crate) fn finds(&self) -> f32 {
        1.0 - SHUT_OUT * self.bullied
    }

    /// How much less flesh than others it puts on before it has enough.
    pub(crate) fn thinner(&self) -> f32 {
        THINNER * self.bullied
    }

    pub(crate) fn grows(&self) -> f32 {
        1.0 - SLOWER * self.bullied
    }
}

/// Work out the standing of all fishes.
pub(crate) fn rank(fishes: &mut [Fish]) {
    for i in 0..fishes.len() {
        fishes[i].standing = standing(fishes, i);
    }
}

fn standing(fishes: &[Fish], i: usize) -> Standing {
    let me = &fishes[i];
    if !me.species.traits().habit.schools {
        return Standing::default();
    }
    let kin = || fishes.iter().filter(|o| o.species == me.species);
    let above = kin().filter(|o| o.outranks(me)).count();
    let below = kin().count() - 1 - above;
    if above + below == 0 {
        return Standing {
            alone: true,
            ..Default::default()
        };
    }
    let largest = kin().map(|o| o.length_m).fold(0.0, f32::max);
    let big = |o: &&Fish| o.species != me.species && o.length_m > BIG * largest;
    let attention = 1.0 / (1.0 + BUSY * fishes.iter().filter(big).count() as f32);
    // The second gets one part, the third two, and so on
    let n = above + below;
    let parts = (n * (n + 1) / 2) as f32;
    Standing {
        bullied: attention * above as f32 / parts,
        alone: false,
        chases_s: if above == 0 {
            attention * CHASES_S
        } else {
            0.0
        },
    }
}
