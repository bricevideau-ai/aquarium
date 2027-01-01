//! Rock, glass, sand and pebbles follow what happens in the tank without holding up a picture.
//!
//! All of them have hundreds of thousands of corners, and to work them out takes far longer than a picture may. A thread
//! of its own does that from a copy of the world ([`Redraw::begin`]) and finds out what has changed. Each picture then
//! writes as much of it over the old as fits in [`TAKES`] ([`Redraw::go_on`]), so for a moment some of it is newer than
//! the rest; that is hard to see, as it changes little from one time to the next.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use godot::classes::{ArrayMesh, MultiMesh, RenderingServer};
use godot::prelude::*;
use reef_core::threads::step_back;
use reef_core::ReefWorld;

use crate::bedvis::bed_faces;
use crate::faces::{Faces, Stored};
use crate::loose_sand::{LooseSand, TankBed, Tops};
use crate::pebbles::strew;
use crate::procvis::VisualRock;
use crate::surfacevis::{surface_faces, SurfaceLook};
use crate::ReefController;

/// Time that a picture spends on this at most, and a little more.
const TAKES: Duration = Duration::from_micros(700);
/// Bytes that are written at once, and grains that the engine sends to the graphics card at once.
const WRITES: usize = 1 << 16;
const GRAINS: usize = 512;

/// Pebbles as they are drawn.
pub(crate) struct Scattered {
    pub at: Vec<Transform3D>,
    pub colors: Vec<Color>,
    pub films: Vec<Color>,
}

/// The surfaces that are written over: rock with the back glass, and the sand, both of one mesh, and the bed.
const ROCK: usize = 0;
const SAND: usize = 1;
const BED: usize = 2;

/// A surface that is drawn now.
struct Drawn {
    len: usize,
    corners: Vec<i32>,
    /// What is in it, if that is known.
    stored: Option<Stored>,
}

impl Drawn {
    fn of(faces: Faces) -> Arc<Self> {
        Arc::new(Self {
            len: faces.verts.len(),
            corners: faces.corners,
            stored: None,
        })
    }
}

#[derive(Default)]
pub(crate) struct Redraw {
    surface: Option<Gd<ArrayMesh>>,
    bed: Option<Gd<ArrayMesh>>,
    parts: [Option<Arc<Drawn>>; 3],
    pebbles: Option<Gd<MultiMesh>>,
    /// The pebbles that are drawn now, if they are known.
    scattered: Option<Arc<Scattered>>,
    /// Pebbles that an animal had when they should have been drawn elsewhere.
    missed: HashSet<usize>,
    coming: Option<Receiver<Ready>>,
    todo: VecDeque<Todo>,
    /// What is drawn once all is done.
    then: Option<Then>,
}

struct Then {
    parts: [Arc<Drawn>; 3],
    scattered: Option<Arc<Scattered>>,
}

struct Ready {
    todo: VecDeque<Todo>,
    then: Then,
}

enum Todo {
    /// New meshes, where the faces are others than before.
    Surface(Box<[Faces; 2]>),
    Bed(Box<Faces>),
    /// Places or looks of a surface from this byte on.
    Write {
        part: usize,
        places: bool,
        from: usize,
        bytes: Vec<u8>,
    },
    Tops(Tops),
    Grains(Vec<Grain>),
}

/// What is new about a grain.
struct Grain {
    slot: usize,
    at: Option<Transform3D>,
    color: Option<Color>,
    film: Option<Color>,
}

impl Redraw {
    /// The surface was made anew for the picture that comes.
    pub fn surface_is(&mut self, mesh: &Gd<ArrayMesh>, faces: [Faces; 2]) {
        self.stop();
        self.surface = Some(mesh.clone());
        let [rock, sand] = faces;
        self.parts[ROCK] = Some(Drawn::of(rock));
        self.parts[SAND] = Some(Drawn::of(sand));
    }

    pub fn bed_is(&mut self, mesh: &Gd<ArrayMesh>, faces: Faces) {
        self.stop();
        self.bed = Some(mesh.clone());
        self.parts[BED] = Some(Drawn::of(faces));
    }

    pub fn pebbles_are(&mut self, drawn: Option<(&Gd<MultiMesh>, Scattered)>) {
        self.stop();
        self.missed.clear();
        (self.pebbles, self.scattered) = match drawn {
            Some((mm, s)) => (Some(mm.clone()), Some(Arc::new(s))),
            None => (None, None),
        };
    }

    /// Leave what is under way.
    fn stop(&mut self) {
        self.coming = None;
        self.then = None;
        if self.todo.is_empty() {
            return;
        }
        // Some has been written and some not
        self.todo.clear();
        self.scattered = None;
        for drawn in self.parts.iter_mut().flatten() {
            *drawn = Arc::new(Drawn {
                len: drawn.len,
                corners: drawn.corners.clone(),
                stored: None,
            });
        }
    }

    fn begin(
        &mut self,
        world: Receiver<Box<ReefWorld>>,
        rock: Option<Arc<VisualRock>>,
        look: SurfaceLook,
        bed_mode: i32,
    ) {
        self.stop();
        let [Some(a), Some(b), Some(c)] = self.parts.clone() else {
            return;
        };
        let old = [a, b, c];
        let pebbles = self.pebbles.is_some().then(|| self.scattered.clone());
        let missed = std::mem::take(&mut self.missed);
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("reef-redraw".into())
            .spawn(move || {
                step_back();
                // Nothing comes if the tank is gone
                if let Ok(world) = world.recv() {
                    let ready = prepare(
                        &world,
                        rock.as_deref(),
                        &look,
                        bed_mode,
                        old,
                        pebbles,
                        missed,
                    );
                    let _ = tx.send(ready);
                }
            });
        if spawned.is_ok() {
            self.coming = Some(rx);
        }
    }

    /// Do some of what there is to do. Whether there is more to come.
    fn go_on(&mut self, sand: &mut LooseSand, world: Option<&ReefWorld>) -> bool {
        if let Some(rx) = &self.coming {
            match rx.try_recv() {
                Ok(ready) => {
                    self.todo = ready.todo;
                    self.then = Some(ready.then);
                    self.coming = None;
                }
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => self.coming = None,
            }
        }
        let begun = Instant::now();
        while begun.elapsed() < TAKES {
            let Some(next) = self.todo.pop_front() else {
                break;
            };
            self.carry_out(next, sand, world);
        }
        if self.todo.is_empty() {
            if let Some(then) = self.then.take() {
                let old = std::mem::replace(&mut self.parts, then.parts.map(Some));
                let old = (old, std::mem::replace(&mut self.scattered, then.scattered));
                drop_aside(old);
            }
        }
        !self.todo.is_empty()
    }

    fn carry_out(&mut self, todo: Todo, sand: &mut LooseSand, world: Option<&ReefWorld>) {
        match todo {
            Todo::Surface(faces) => {
                if let Some(mesh) = &mut self.surface {
                    mesh.clear_surfaces();
                    faces.iter().for_each(|f| f.add_to(mesh));
                }
                drop_aside(faces);
            }
            Todo::Bed(faces) => {
                if let Some(mesh) = &mut self.bed {
                    mesh.clear_surfaces();
                    faces.add_to(mesh);
                }
                drop_aside(faces);
            }
            Todo::Write {
                part,
                places,
                from,
                bytes,
            } => {
                let mesh = if part == BED {
                    &self.bed
                } else {
                    &self.surface
                };
                let Some(mesh) = mesh else { return };
                // Without rock and glass there is no surface for them
                let rock = self.then.as_ref().is_some_and(|t| t.parts[ROCK].len > 0);
                let surface = i32::from(part == SAND && rock);
                let bytes = PackedByteArray::from(bytes);
                let (rid, from) = (mesh.get_rid(), from as i32);
                let mut server = RenderingServer::singleton();
                if places {
                    server.mesh_surface_update_vertex_region(rid, surface, from, &bytes);
                } else {
                    server.mesh_surface_update_attribute_region(rid, surface, from, &bytes);
                }
            }
            Todo::Tops(tops) => {
                if let Some(world) = world {
                    drop_aside(sand.strewn(tops, &TankBed(world)));
                }
            }
            Todo::Grains(grains) => {
                let Some(mm) = &mut self.pebbles else { return };
                for g in grains {
                    let i = g.slot as i32;
                    if let Some(at) = g.at {
                        if sand.is_moved(g.slot) {
                            self.missed.insert(g.slot);
                        } else {
                            mm.set_instance_transform(i, at);
                        }
                    }
                    if let Some(color) = g.color {
                        mm.set_instance_color(i, color);
                    }
                    if let Some(film) = g.film {
                        mm.set_instance_custom_data(i, film);
                    }
                }
            }
        }
    }
}

/// Free something large on a thread of its own.
fn drop_aside<T: Send + 'static>(old: T) {
    // Without a thread it is freed here
    let _ = std::thread::Builder::new().spawn(move || {
        step_back();
        drop(old);
    });
}

fn prepare(
    world: &ReefWorld,
    rock: Option<&VisualRock>,
    look: &SurfaceLook,
    bed_mode: i32,
    old: [Arc<Drawn>; 3],
    pebbles: Option<Option<Arc<Scattered>>>,
    missed: HashSet<usize>,
) -> Ready {
    let mut todo = VecDeque::new();
    let scattered = pebbles.and_then(|old| {
        let (new, tops) = strew(world, look.data_cutaway)?;
        todo.push_back(Todo::Tops(tops));
        let old = old.filter(|o| o.at.len() == new.at.len());
        Some(Arc::new(scatter(old.as_deref(), new, &missed, &mut todo)))
    });
    let same = |faces: &Faces, part: usize| {
        faces.verts.len() == old[part].len && faces.corners == old[part].corners
    };
    let faces = surface_faces(world, rock, look);
    let bed = bed_faces(world, bed_mode, old[BED].len);
    let stored = [faces[ROCK].stored(), faces[SAND].stored(), bed.stored()];
    let drawn = |faces: &Faces, stored| {
        Arc::new(Drawn {
            len: faces.verts.len(),
            corners: faces.corners.clone(),
            stored: Some(stored),
        })
    };
    // Both are of one mesh
    let same_surface = same(&faces[ROCK], ROCK) && same(&faces[SAND], SAND);
    let same_bed = same(&bed, BED);
    if same_surface {
        write(&old[ROCK], &stored[ROCK], ROCK, &mut todo);
        write(&old[SAND], &stored[SAND], SAND, &mut todo);
    }
    if same_bed {
        write(&old[BED], &stored[BED], BED, &mut todo);
    }
    let [a, b, c] = stored;
    let parts = [
        drawn(&faces[ROCK], a),
        drawn(&faces[SAND], b),
        drawn(&bed, c),
    ];
    if !same_surface {
        todo.push_back(Todo::Surface(Box::new(faces)));
    }
    if !same_bed {
        todo.push_back(Todo::Bed(Box::new(bed)));
    }
    Ready {
        todo,
        then: Then { parts, scattered },
    }
}

/// Write over what differs, or all if it is not known what is there.
fn write(old: &Drawn, new: &Stored, part: usize, todo: &mut VecDeque<Todo>) {
    let old = old.stored.as_ref();
    for (places, old, new) in [
        (true, old.map(|o| &o.places), &new.places),
        (false, old.map(|o| &o.looks), &new.looks),
    ] {
        for (k, bytes) in new.chunks(WRITES).enumerate() {
            let from = k * WRITES;
            if old.is_none_or(|o| o[from..from + bytes.len()] != *bytes) {
                todo.push_back(Todo::Write {
                    part,
                    places,
                    from,
                    bytes: bytes.to_vec(),
                });
            }
        }
    }
}

/// Grains that lie or look otherwise than before. Returns how they are drawn then.
fn scatter(
    old: Option<&Scattered>,
    mut new: Scattered,
    missed: &HashSet<usize>,
    todo: &mut VecDeque<Todo>,
) -> Scattered {
    /// Differences in films (share of a grain) and in the depth of buried grains (m) that nobody sees.
    const SAME_FILM: f32 = 1.0 / 256.0;
    const SAME_DEPTH_M: f32 = 2e-4;
    let parts = |c: Color| [c.r, c.g, c.b, c.a];
    let like = |a: Color, b: Color| {
        // Buried grains have a depth below 0
        let least = if a.a < 0.0 || b.a < 0.0 {
            SAME_DEPTH_M
        } else {
            SAME_FILM
        };
        let (a, b) = (parts(a), parts(b));
        (0..4).all(|k| (a[k] - b[k]).abs() < least)
    };
    for from in (0..new.at.len()).step_by(GRAINS) {
        let mut grains = Vec::new();
        for slot in from..(from + GRAINS).min(new.at.len()) {
            let (at, color, film) = (new.at[slot], new.colors[slot], new.films[slot]);
            let differs = match old {
                None => [true; 3],
                Some(o) => [
                    o.at[slot] != at || missed.contains(&slot),
                    !like(o.colors[slot], color),
                    !like(o.films[slot], film),
                ],
            };
            if let Some(o) = old {
                if !differs[1] {
                    new.colors[slot] = o.colors[slot];
                }
                if !differs[2] {
                    new.films[slot] = o.films[slot];
                }
            }
            if differs.contains(&true) {
                grains.push(Grain {
                    slot,
                    at: differs[0].then_some(at),
                    color: differs[1].then_some(color),
                    film: differs[2].then_some(film),
                });
            }
        }
        if !grains.is_empty() {
            todo.push_back(Todo::Grains(grains));
        }
    }
    new
}

#[godot_api(secondary)]
impl ReefController {
    /// Work out the surface, the bed and the pebbles anew on a thread of its own, with the same settings as they were
    /// built with. `redraw_goes_on` then takes them over.
    #[func]
    fn redraw_soon(&mut self, overlay_mode: i32, show_back_glass: bool, bed_mode: i32) {
        let look = SurfaceLook {
            overlay_mode,
            back_glass: show_back_glass,
            data_cutaway: bed_mode != 0,
            drafted: self.draft.shown,
        };
        let world = self.sim.copy();
        let rock = self.visual_rock.clone();
        self.redraw.begin(world, rock, look, bed_mode);
    }

    /// Take over some of what has changed, in every picture. Whether there is more to come.
    #[func]
    fn redraw_goes_on(&mut self) -> bool {
        self.redraw
            .go_on(&mut self.loose_sand, self.sim.view.as_ref())
    }
}
