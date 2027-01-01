//! The pebbles on the sand as the graphics card moves them (`loose_grains.glsl`, run by `grain_push.gd`), for
//! [`LooseSand`](crate::loose_sand::LooseSand). It can move so many more than the physics engine that not only animals
//! that dig get grains to push, but all that are heavy enough.
//!
//! Every picture it is told where the animals are and which grains were laid somewhere by other means, and some pictures
//! later it tells where the grains lie that it has moved.

use std::collections::HashMap;

use godot::prelude::*;
use reef_procgen::loose_sand::{Block, Work};
use reef_procgen::proc_mesh::{length, sub};

use crate::loose_sand::{Digger, Lying};

/// As in `loose_grains.glsl`, which reckons in mm: the most animals it knows, and for how many pictures a grain has
/// been still that sleeps.
const MOST_ANIMALS: usize = 128;
const SLEEPS: f32 = 1e6;
const MM: f32 = 1000.0;
/// Grains that it takes in one picture, and parts of animals it knows. As in `grain_push.gd`.
const NEWS: usize = 8192;
const MOST_PARTS: usize = 1024;
/// A part that moves further in a picture was put there (m).
const JUMP_M: f32 = 0.020;
/// Less than this in a picture is no motion (m).
const STILL_M: f32 = 2e-6;
/// With nothing to do it goes on for so many pictures, for grains to come to rest.
const GOES_ON: u32 = 30;

/// Size of the solid ellipsoid of a grain against the one that its drawn corners keep within. Their mean radius would be
/// `FILLS`, but smooth ellipsoids of that size lie closer together than corners let them, and the sand would sink. By eye.
const FILLED: f32 = 0.97;

/// A grain that the card has moved.
pub struct Moved {
    pub slot: usize,
    pub at: Transform3D,
}

/// A grain as the card has to know it.
#[derive(Clone, Copy)]
struct Laid {
    /// `None` for one that is gone.
    lies: Option<Lying>,
    /// Height of the bed there (m).
    bed: f32,
    pace: Vector3,
    asleep: bool,
}

#[derive(Default)]
pub struct Card {
    /// How many grains there are, by their drawn numbers.
    slots: usize,
    /// What it has not been told yet, and in which order it will be.
    news: HashMap<u32, Laid>,
    queue: std::collections::VecDeque<u32>,
    /// In which picture it was last told where a grain lies.
    told: Vec<u64>,
    picture: u64,
    /// Parts of the animals in the last picture, by animal.
    before: HashMap<u64, Vec<Block>>,
    animals: Vec<Digger>,
    /// What came back: the picture it belongs to and the bytes.
    back: Vec<(u64, PackedByteArray)>,
    awake: usize,
    idle: u32,
}

impl Card {
    /// Begin anew with so many grains, none of them laid.
    pub fn begin(&mut self, slots: usize) {
        *self = Self {
            slots,
            told: vec![self.picture + 1; slots],
            picture: self.picture + 1,
            ..Self::default()
        };
    }

    /// A grain lies here now, and sleeps until something touches it. `None`: it is gone.
    pub fn lay(&mut self, slot: usize, lies: Option<Lying>, bed: f32) {
        self.tell(slot, lies, bed, Vector3::ZERO, true);
    }

    /// A grain is let go here at `pace` (m/s).
    pub fn let_go(&mut self, slot: usize, lies: Lying, bed: f32, pace: Vector3) {
        self.tell(slot, Some(lies), bed, pace, false);
    }

    fn tell(&mut self, slot: usize, lies: Option<Lying>, bed: f32, pace: Vector3, asleep: bool) {
        if slot >= self.slots {
            return;
        }
        let laid = Laid {
            lies,
            bed,
            pace,
            asleep,
        };
        if self.news.insert(slot as u32, laid).is_none() {
            self.queue.push_back(slot as u32);
        }
        // What is still on its way back is older than this
        self.told[slot] = u64::MAX;
        self.idle = 0;
    }

    /// The animals that move grains, as they are now.
    pub fn push_by(&mut self, animals: Vec<Digger>) {
        self.animals = animals;
        self.animals.truncate(MOST_ANIMALS);
    }

    /// How many grains moved when it was last heard of.
    pub fn awake(&self) -> usize {
        self.awake
    }

    /// The card has done the work of this `picture`.
    pub fn hear(&mut self, picture: i64, bytes: PackedByteArray) {
        self.back.push((picture as u64, bytes));
    }

    /// The grains that it has moved since this was last asked.
    pub fn moved(&mut self) -> Vec<Moved> {
        /// Numbers before the first grain, and for each.
        const HEAD: usize = 4;
        const EACH: usize = 8;
        let mut latest = HashMap::new();
        for (picture, bytes) in std::mem::take(&mut self.back) {
            let word = |k: usize| {
                let b = &bytes.as_slice()[4 * k..4 * k + 4];
                u32::from_le_bytes([b[0], b[1], b[2], b[3]])
            };
            if bytes.len() < 4 * HEAD {
                continue;
            }
            let n = (word(0) as usize).min((bytes.len() / 4 - HEAD) / EACH);
            self.awake = n;
            if n > 0 {
                self.idle = 0;
            }
            for k in 0..n {
                let at = HEAD + EACH * k;
                let slot = word(at + 3);
                // It may have been put elsewhere, or the card begun anew
                let known = self.told.get(slot as usize).is_some_and(|t| *t <= picture);
                if !known {
                    continue;
                }
                let v: [f32; 8] = std::array::from_fn(|i| f32::from_bits(word(at + i)));
                let turn = Quaternion::new(v[4], v[5], v[6], v[7]);
                if !(v[0] + v[1] + v[2]).is_finite() || !turn.is_normalized() {
                    continue;
                }
                let middle = Vector3::new(v[0], v[1], v[2]) / MM;
                latest.insert(slot, Transform3D::new(Basis::from_quaternion(turn), middle));
            }
        }
        let moved = |(slot, at)| Moved {
            slot: slot as usize,
            at,
        };
        latest.into_iter().map(moved).collect()
    }

    /// What the card has to do for the next picture, for `GrainPush.run`; empty if nothing moves.
    pub fn orders(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if self.slots == 0 {
            return d;
        }
        let mut parts: Vec<f32> = Vec::new();
        let mut animals: Vec<u8> = Vec::new();
        let mut now = HashMap::new();
        let mut stirs = false;
        for a in &self.animals {
            let first = parts.len() / PART;
            if first + a.blocks.len() > MOST_PARTS {
                break;
            }
            let before = self.before.get(&a.key);
            let mut moves = false;
            for (k, b) in a.blocks.iter().enumerate() {
                let was = before.and_then(|w| w.get(k));
                let was = was.filter(|w| length(sub(w.at, b.at)) < JUMP_M);
                let was = was.unwrap_or(b);
                moves |= length(sub(was.at, b.at)) > STILL_M;
                part(&mut parts, was, b, a.round);
            }
            // What lies on its back slides off as it moves, and then stays
            let rests = a.work == Work::Rests || (a.work == Work::Sheds && !moves);
            stirs |= moves || !rests;
            let circle = [a.at[0], a.at[2], a.radius, a.bottom()].map(|v| v * MM);
            let work = match a.work {
                _ if rests => 0,
                Work::Rests => 0,
                Work::Digs => 1,
                Work::Covers => 2,
                Work::Sheds => 3,
            };
            animals.extend(circle.iter().flat_map(|v| v.to_le_bytes()));
            let whole = [first as u32, a.blocks.len() as u32, work, 0];
            animals.extend(whole.iter().flat_map(|v: &u32| v.to_le_bytes()));
            now.insert(a.key, a.blocks.clone());
        }
        // One that is new may stand in the grains
        stirs |= now.keys().any(|k| !self.before.contains_key(k));
        self.before = now;
        self.idle = if stirs { 0 } else { self.idle + 1 };
        if self.idle > GOES_ON && self.queue.is_empty() {
            return d;
        }
        self.picture += 1;
        let mut news: Vec<u8> = Vec::new();
        let mut count = 0;
        while count < NEWS as i64 {
            let Some(slot) = self.queue.pop_front() else {
                break;
            };
            let Some(laid) = self.news.remove(&slot) else {
                continue;
            };
            news.extend(laid.floats().iter().flat_map(|v| v.to_le_bytes()));
            news.extend([slot, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
            self.told[slot as usize] = self.picture;
            count += 1;
        }
        d.set("picture", self.picture as i64);
        d.set("slots", self.slots as i64);
        d.set("news", &PackedByteArray::from(news));
        d.set("news_n", count);
        let bytes: Vec<u8> = parts.iter().flat_map(|v| v.to_le_bytes()).collect();
        d.set("parts", &PackedByteArray::from(bytes));
        d.set("animals_n", (animals.len() / ANIMAL_BYTES) as i64);
        d.set("animals", &PackedByteArray::from(animals));
        d
    }
}

/// Numbers that tell of a part of an animal, and bytes of an animal.
const PART: usize = 20;
const ANIMAL_BYTES: usize = 32;

fn turn_of(b: &Block) -> [f32; 4] {
    let [x, y, z] = b.axes.map(Vector3::from_array);
    // The directions of an animal may be a mirror image: a box is its own
    let x = if x.cross(y).dot(z) < 0.0 { -x } else { x };
    let q = Basis::from_cols(x, y, z).orthonormalized().get_quaternion();
    [q.x, q.y, q.z, q.w]
}

fn part(out: &mut Vec<f32>, was: &Block, now: &Block, round: f32) {
    let place = |b: &Block, w: f32| [b.at[0] * MM, b.at[1] * MM, b.at[2] * MM, w];
    out.extend(place(was, round * MM));
    out.extend(place(now, 0.0));
    out.extend(turn_of(was));
    out.extend(turn_of(now));
    out.extend([now.half[0] * MM, now.half[1] * MM, now.half[2] * MM, 0.0]);
}

impl Laid {
    /// Middle and bed, turn, half the size and whether it is there, speed and how long it has been still.
    fn floats(&self) -> [f32; 16] {
        let Some(l) = self.lies else {
            return [0.0; 16];
        };
        let p = l.at.origin * MM;
        let q = l.at.basis.orthonormalized().get_quaternion();
        let h = l.half.map(|h| h * FILLED * MM);
        let v = self.pace * MM;
        let still = if self.asleep { SLEEPS } else { 0.0 };
        [
            p.x,
            p.y,
            p.z,
            self.bed * MM,
            q.x,
            q.y,
            q.z,
            q.w,
            h[0],
            h[1],
            h[2],
            1.0,
            v.x,
            v.y,
            v.z,
            still,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number that `name` stands for in a script or shader.
    fn number(text: &str, name: &str) -> f32 {
        let line = (text.lines()).find(|l| l.starts_with("const") && l.contains(name));
        let value = line.and_then(|l| l.split('=').nth(1)).expect("a constant");
        let digits = |c: char| c.is_ascii_digit() || c == '.';
        let end = value
            .trim()
            .find(|c| !digits(c))
            .unwrap_or(value.trim().len());
        value.trim()[..end].parse().expect("a number")
    }

    #[test]
    fn card_script_and_shader_agree() {
        let shader = include_str!("../../../godot/shaders/compute/loose_grains.glsl");
        let script = include_str!("../../../godot/scripts/grain_push.gd");
        for name in ["MOST", "IN_CELL", "BESIDE"] {
            assert_eq!(
                number(shader, &format!(" {name} ")),
                number(script, &format!(" {name} "))
            );
        }
        assert_eq!(number(script, " NEWS "), NEWS as f32);
        assert_eq!(number(script, " MOST_ANIMALS "), MOST_ANIMALS as f32);
        assert_eq!(number(script, " MOST_PARTS "), MOST_PARTS as f32);
        assert_eq!(number(script, " PART_BYTES "), 4.0 * PART as f32);
        assert_eq!(number(script, " ANIMAL_BYTES "), ANIMAL_BYTES as f32);
        // Grains that touch are never further apart than neighbouring cells
        let widest = 2.0 * crate::pebbles::WIDEST_M * FILLED * MM;
        assert!(number(shader, " CELL ") > widest, "{widest}");
    }
}
