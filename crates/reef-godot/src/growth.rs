//! Corals are drawn as they grow without holding up a picture.
//!
//! It takes up to a second to work out the mesh of a large colony, and something in a full tank grows all the time. A
//! thread of its own looks through a copy of the world for corals that have changed ([`Growth::begin`]) and works them
//! out one after the other. The viewer takes each over when it is ready and draws the old one until then.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use reef_core::threads::{pool, step_back};
use reef_core::ReefWorld;
use reef_procgen::proc_mesh::ProcMesh;

use crate::coralvis::{self, Walls};
use crate::{matvis, ReefController};

/// Time that a picture spends on taking a coral over at most, and a little more.
const TAKES: Duration = Duration::from_micros(700);
/// Corals that wait to be taken over at most.
const READY: usize = 2;

/// Puts something that another thread has worked out into what the scripts get.
pub(crate) type Say = Box<dyn FnOnce(&mut VarDictionary) + Send>;

pub(crate) fn say(f: impl FnOnce(&mut VarDictionary) + Send + 'static) -> Say {
    Box::new(f)
}

/// Add a mesh to the list `key`, as the arrays of its surface. Each of them is told apart, as they are large.
pub(crate) fn say_mesh(says: &mut Vec<Say>, key: &'static str, mesh: &ProcMesh) {
    says.push(say(move |d| {
        let mut list = d.get(key).map_or_else(VarArray::new, |v| v.to());
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        list.push(&arrays.to_variant());
        d.set(key, &list);
    }));
    let mut add = |kind: ArrayType, data: Box<dyn FnOnce() -> Variant + Send>| {
        says.push(say(move |d| {
            let list: VarArray = d.at(key).to();
            let mut arrays: VarArray = list.at(list.len() - 1).to();
            arrays.set(kind.ord() as usize, &data());
        }));
    };
    let v3 = |list: &[[f32; 3]]| -> Vec<Vector3> {
        list.iter().map(|a| Vector3::from_array(*a)).collect()
    };
    let v2 = |list: &[[f32; 2]]| -> Vec<Vector2> {
        list.iter().map(|a| Vector2::from_array(*a)).collect()
    };
    for (kind, list) in [
        (ArrayType::VERTEX, v3(&mesh.positions)),
        (ArrayType::NORMAL, v3(&mesh.normals)),
    ] {
        let data = move || PackedVector3Array::from(list.as_slice()).to_variant();
        add(kind, Box::new(data));
    }
    for (kind, list) in [
        (ArrayType::TEX_UV, v2(&mesh.uvs)),
        (ArrayType::TEX_UV2, v2(&mesh.uv2s)),
    ] {
        let data = move || PackedVector2Array::from(list.as_slice()).to_variant();
        add(kind, Box::new(data));
    }
    let colors = mesh.colors.iter();
    let colors: Vec<Color> = colors
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
        .collect();
    let data = move || PackedColorArray::from(colors.as_slice()).to_variant();
    add(ArrayType::COLOR, Box::new(data));
    // Godot takes clockwise triangles for front faces
    let faces = mesh.indices.chunks_exact(3);
    let corners: Vec<i32> = faces
        .flat_map(|t| [t[0], t[2], t[1]].map(|i| i as i32))
        .collect();
    let data = move || PackedInt32Array::from(corners.as_slice()).to_variant();
    add(ArrayType::INDEX, Box::new(data));
}

/// All of it at once.
pub(crate) fn told(says: Vec<Say>) -> VarDictionary {
    let mut d = VarDictionary::new();
    says.into_iter().for_each(|say| say(&mut d));
    d
}

/// Stony corals, and the heads of mat and leather corals.
const STONY: usize = 0;
const MATS: usize = 1;

enum News {
    /// One has another shape.
    Grown {
        kind: usize,
        seed: u32,
        key: i64,
        says: Vec<Say>,
    },
    /// The polyps of a head that touch others have other planes between them.
    Walls(u32, Walls),
    /// That was all. What lives now, and how well the stony corals do.
    All {
        seeds: [HashSet<u32>; 2],
        health: Vec<(u32, f32, f32)>,
    },
}

#[derive(Default)]
pub(crate) struct Growth {
    /// Shapes of the corals as they were last handed over, by seed.
    known: [HashMap<u32, i64>; 2],
    walls: HashMap<u32, Walls>,
    coming: Option<Receiver<News>>,
    /// The tank has changed since this began.
    again: bool,
    /// What is being handed over.
    half: VarDictionary,
    rest: VecDeque<Say>,
}

impl Growth {
    fn begin(&mut self, world: Receiver<Box<ReefWorld>>, hurried: bool) {
        /// With somebody waiting all threads work on it, else one in so many, as the drawing needs the memory.
        const FOR_GROWTH: usize = 8;
        self.again = false;
        let (known, walls) = (self.known.clone(), self.walls.clone());
        let (tx, rx) = mpsc::sync_channel(READY);
        let work = move || {
            step_back();
            // Nothing comes if the tank is gone
            let Ok(world) = world.recv() else { return };
            let share = if hurried { 1 } else { FOR_GROWTH };
            pool("reef-growth", share).install(|| look_through(&world, &known, &walls, &tx));
        };
        let spawned = std::thread::Builder::new()
            .name("reef-growth".into())
            .spawn(work);
        self.coming = spawned.is_ok().then_some(rx);
    }

    fn take(&mut self, news: News) {
        self.half = VarDictionary::new();
        let d = &mut self.half;
        match news {
            News::Grown {
                kind,
                seed,
                key,
                says,
            } => {
                self.known[kind].insert(seed, key);
                d.set("what", if kind == STONY { "stony" } else { "mat" });
                d.set("seed", seed as i64);
                self.rest = says.into();
            }
            News::Walls(seed, walls) => {
                self.walls.insert(seed, walls);
                d.set("what", "walls");
                d.set("seed", seed as i64);
                let walls = walls.map(|w| w.to_variant());
                d.set("walls", &VarArray::from_iter(walls));
            }
            News::All { seeds, health } => {
                self.coming = None;
                for (known, seeds) in self.known.iter_mut().zip(&seeds) {
                    known.retain(|seed, _| seeds.contains(seed));
                }
                self.walls.retain(|seed, _| seeds[MATS].contains(seed));
                d.set("what", "all");
                let list = |s: &HashSet<u32>| -> PackedInt64Array {
                    s.iter().map(|seed| *seed as i64).collect()
                };
                d.set("stony", &list(&seeds[STONY]));
                d.set("mats", &list(&seeds[MATS]));
                let mut by_seed = VarDictionary::new();
                for (seed, symbionts, expansion) in health {
                    by_seed.set(seed as i64, Vector2::new(symbionts, expansion));
                }
                d.set("health", &by_seed);
            }
        }
    }

    /// The next thing there is to take over, or an empty dictionary.
    fn next(&mut self) -> VarDictionary {
        let begun = Instant::now();
        if self.half.is_empty() {
            let Some(rx) = &self.coming else {
                return VarDictionary::new();
            };
            match rx.try_recv() {
                Ok(news) => self.take(news),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.coming = None,
            }
        }
        while let Some(say) = self.rest.pop_front() {
            say(&mut self.half);
            if begun.elapsed() > TAKES && !self.rest.is_empty() {
                return VarDictionary::new();
            }
        }
        std::mem::take(&mut self.half)
    }
}

fn look_through(
    world: &ReefWorld,
    known: &[HashMap<u32, i64>; 2],
    walls: &HashMap<u32, Walls>,
    tx: &mpsc::SyncSender<News>,
) {
    let grown = |kind| {
        move |seed, key, says| {
            let news = News::Grown {
                kind,
                seed,
                key,
                says,
            };
            tx.send(news).is_ok()
        }
    };
    matvis::heads(world, &known[MATS], grown(MATS));
    for (seed, now) in matvis::walls(world) {
        if walls.get(&seed) != Some(&now) && tx.send(News::Walls(seed, now)).is_err() {
            return;
        }
    }
    coralvis::colonies(world, &known[STONY], grown(STONY));
    let (corals, heads) = (&world.corals.colonies, &world.mat_corals.heads);
    let _ = tx.send(News::All {
        seeds: [
            corals.iter().map(|c| c.seed).collect(),
            heads.iter().map(|h| h.seed).collect(),
        ],
        health: coralvis::health(world),
    });
}

#[godot_api(secondary)]
impl ReefController {
    /// Look on a helper thread for corals that have grown, appeared or gone. `anew`: none of them is drawn yet.
    #[func]
    fn watch_growth(&mut self, anew: bool) {
        if anew {
            self.growth = Growth::default();
        }
        if self.growth.coming.is_some() {
            self.growth.again = true;
        } else if self.sim.view.is_some() {
            self.growth.begin(self.sim.copy(), anew);
        }
    }

    /// What has changed about the corals, one thing at a time: `what` is "stony" or "mat" for the shape of one with this
    /// `seed` (see `coralvis::drawn`, `matvis::head`), "walls" between the polyps of a head, or "all" at the end, with
    /// the seeds of all corals. Empty if nothing is ready.
    #[func]
    fn next_growth(&mut self) -> VarDictionary {
        let next = self.growth.next();
        if self.growth.again && self.growth.coming.is_none() && self.growth.half.is_empty() {
            self.growth.begin(self.sim.copy(), false);
        }
        next
    }

    /// Whether there may be more to come.
    #[func]
    fn is_growing(&self) -> bool {
        self.growth.coming.is_some() || self.growth.again || !self.growth.half.is_empty()
    }
}
