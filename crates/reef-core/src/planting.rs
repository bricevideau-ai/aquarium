//! Landscaping by hand: what a pointer meets in the tank, how a spot on the rock suits a coral, and
//! corals put in, moved and taken out one by one.

use reef_kernels::PatchMaterial;
use reef_procgen::leather;

use crate::coral::{Size, StonySpecies, MAX_COLONIES};
use crate::current::{speed_at, CurrentTaste};
use crate::mat_coral::{speed_over, Form, MatSpecies};
use crate::stock::Kind;
use crate::vec3::{dist, dot, normalize, sub, V3};
use crate::world::ReefWorld;

/// A coral in the tank, by the seed that stays with it: a colony, or one head of a mat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoralId {
    Stony(u32),
    Mat(u32),
}

/// What a pointer meets first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Coral(CoralId, V3),
    /// A surface patch of the rock or the sand, and the point met.
    Patch(usize, V3),
}

/// Why a coral cannot stand on a spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotOnRock,
    FacesDown,
    InTheSand,
    AtTheSurface,
    AtTheGlass,
    AtAPump,
    NoRoom,
    /// As many of this species as there can be.
    TooMany,
}

/// How a spot suits a coral.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: V3,
    pub normal: V3,
    pub refusal: Option<Refusal>,
    /// Light at midday, and between which it does well (`umol/m^2/s`; infinite if no harm from bright
    /// light is known).
    pub par: f32,
    pub par_range: [f32; 2],
    /// Speed of the water that passes it (m/s), and what the species makes of it.
    pub speed: f32,
    pub current: CurrentTaste,
    /// Way to the nearest other coral (m), at most [`FAR_M`].
    pub room_m: f32,
}

pub const FAR_M: f32 = 0.30;
/// How near a pointer has to pass to the middle of a thin branch or a flat polyp (m).
const GRIP_M: f32 = 0.004;
/// A stony coral keeps this from the others, to begin with (m).
const GAP_M: f32 = 0.015;
/// And the heads of a mat this from stony corals (m).
const MAT_GAP_M: f32 = 0.018;

/// Following a pointer (m): step outside the tank, distance at which it has met the ground, and the least step on the
/// way there, otherwise this share of the distance to it, as those to eroded rock are not exact.
const OUTSIDE_STEP_M: f32 = 0.004;
const MET_M: f32 = 0.0005;
const LEAST_STEP_M: f32 = 0.0004;
const STEP: f32 = 0.6;
/// Radius of the ball that stands for the crown of a head, relative to it.
const CROWN_BALL: f32 = 0.7;
/// Light on a spot is looked up this far off the rock and this much higher (m).
const LIGHT_OFF_M: f32 = 0.015;
const LIGHT_UP_M: f32 = 0.01;

/// Room that a coral needs (m): to the glass, to the surface, and height at which it must be free of rock.
struct Needs {
    wall_m: f32,
    headroom_m: f32,
    tall_m: f32,
}
/// A colony grows wide.
const STONY_NEEDS: Needs = Needs {
    wall_m: 0.040,
    headroom_m: 0.070,
    tall_m: 0.040,
};
/// It stands clear of the rock, under a wide crown.
const LEATHER_NEEDS: Needs = Needs {
    wall_m: 0.040,
    headroom_m: 0.080,
    tall_m: 0.040,
};
/// A mat keeps to the rock.
const MAT_NEEDS: Needs = Needs {
    wall_m: 0.022,
    headroom_m: 0.060,
    tall_m: 0.022,
};
/// For all of them: how far off the rock that height is taken, and how far from rock it is there; distance to
/// the pumps and to the sand (m); and how far the ground may overhang (y of its normal).
const OFF_ROCK_M: f32 = 0.012;
const FREE_M: f32 = 0.006;
const PUMP_M: f32 = 0.06;
const SAND_M: f32 = 0.010;
const OVERHANG: f32 = -0.1;

impl ReefWorld {
    /// What the ray from `from` in direction `dir` meets first, within `reach_m`.
    pub fn point_at(&self, from: V3, dir: V3, reach_m: f32) -> Option<Target> {
        let dir = normalize(dir);
        let along = |t: f32| -> V3 { std::array::from_fn(|k| from[k] + t * dir[k]) };
        let mut best: Option<(f32, CoralId)> = None;
        for (id, at, r) in self.coral_balls() {
            let r = r.max(GRIP_M);
            let to = sub(at, from);
            let t = dot(to, dir);
            let aside2 = dot(to, to) - t * t;
            if t > 0.0 && aside2 < r * r {
                let hit = t - (r * r - aside2).sqrt();
                if best.is_none_or(|(b, _)| hit < b) {
                    best = Some((hit, id));
                }
            }
        }
        let field = &self.baked.field;
        let tank = &field.tank;
        let inside = |p: V3| {
            (0.0..=tank.length_x).contains(&p[0])
                && (0.0..=tank.depth_z).contains(&p[2])
                && p[1] >= 0.0
                && p[1] <= tank.water_surface_y
        };
        let mut t = 0.0;
        let ground = loop {
            let p = along(t);
            if t > reach_m || best.is_some_and(|(b, _)| t > b) {
                break None;
            }
            if !inside(p) {
                t += OUTSIDE_STEP_M;
                continue;
            }
            let gap = field
                .eval_rock_sdf(p)
                .min(p[1] - field.sand_height(p[0], p[2]));
            if gap < MET_M {
                break Some(p);
            }
            t += (STEP * gap).max(LEAST_STEP_M);
        };
        match (ground, best) {
            (Some(p), _) => Some(Target::Patch(self.patch_near(p), p)),
            (None, Some((t, id))) => Some(Target::Coral(id, along(t))),
            _ => None,
        }
    }

    /// Patch of rock or sand nearest to `p`.
    fn patch_near(&self, p: V3) -> usize {
        let q = &self.baked.patches;
        let on_ground = |i: &usize| {
            matches!(
                PatchMaterial::from_u8(q.material[*i]),
                PatchMaterial::LiveRock | PatchMaterial::SandTop
            )
        };
        let away = |i: usize| dist(q.pos(i), p);
        (0..q.len())
            .filter(on_ground)
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
            .unwrap_or(0)
    }

    /// Balls that fill all corals, with the coral each belongs to.
    fn coral_balls(&self) -> impl Iterator<Item = (CoralId, V3, f32)> + '_ {
        let stony = self.corals.colonies.iter().flat_map(|c| {
            let id = CoralId::Stony(c.seed);
            c.nodes().map(move |n| (id, n.pos, n.radius))
        });
        let mats = self.mat_corals.heads.iter().flat_map(|h| {
            let id = CoralId::Mat(h.seed);
            if let Some(shape) = h.leather() {
                let balls = leather::body(&shape).balls();
                return balls.into_iter().map(|(q, r)| (id, q, r)).collect();
            }
            let (a, l) = (h.axis(), h.stalk_m());
            let at = std::array::from_fn(|k| h.anchor[k] + l * a[k]);
            vec![(id, at, CROWN_BALL * h.crown_m())]
        });
        stony.chain(mats)
    }

    /// Species of a coral, and the patch it stands on.
    pub fn coral(&self, id: CoralId) -> Option<(Kind, usize)> {
        match id {
            CoralId::Stony(seed) => {
                let c = self.corals.colonies.iter().find(|c| c.seed == seed)?;
                Some((Kind::Stony(c.species), c.patch))
            }
            CoralId::Mat(seed) => {
                let h = self.mat_corals.heads.iter().find(|h| h.seed == seed)?;
                Some((Kind::Mat(h.species), h.patch))
            }
        }
    }

    /// How patch `i` suits a new coral of `kind`, or `moving`, one that is in the tank already.
    /// `None` if `kind` is no coral.
    pub fn spot_for(&self, kind: Kind, i: usize, moving: Option<CoralId>) -> Option<Spot> {
        let (at, normal) = self.ground_at(i);
        let above: V3 =
            std::array::from_fn(|k| at[k] + LIGHT_OFF_M * normal[k] + [0.0, LIGHT_UP_M, 0.0][k]);
        let cell = {
            let d = self.light.bulk_dims;
            let (x, y, z) = d.world_to_clamped_cell(above);
            d.idx(x, y, z)
        };
        let canopy = self.macroalga.canopy_light.get(cell).unwrap_or(&1.0);
        let (par_range, current, full) = match kind {
            Kind::Stony(s) => (
                s.traits().light_range(),
                s.traits().current,
                self.corals.count(s) >= MAX_COLONIES,
            ),
            Kind::Mat(s) => {
                let t = s.traits();
                let full = self.mat_corals.living_fragments(s) >= t.most_fragments;
                ([t.dim_par, t.glare_par], t.current, full)
            }
            _ => return None,
        };
        let others = || self.coral_balls().filter(|b| Some(b.0) != moving);
        let gap = |stony: bool| {
            others()
                .filter(|b| !stony || matches!(b.0, CoralId::Stony(_)))
                .map(|(_, q, r)| dist(q, at) - r)
                .fold(FAR_M, f32::min)
                .max(0.0)
        };
        let refusal = if full && moving.is_none() {
            Some(Refusal::TooMany)
        } else {
            self.refusal(kind, i).or_else(|| {
                let crowded = match kind {
                    // It is put in among the polyps of a mat, which make way
                    Kind::Stony(_) => gap(true) < GAP_M,
                    Kind::Mat(s) => {
                        let mut heads = self.mat_corals.heads.iter();
                        gap(true) < MAT_GAP_M
                            || heads.any(|h| {
                                let apart = 0.5 * s.traits().spacing_m[0] + h.foot_m();
                                Some(CoralId::Mat(h.seed)) != moving && dist(h.anchor, at) < apart
                            })
                    }
                    _ => false,
                };
                crowded.then_some(Refusal::NoRoom)
            })
        };
        Some(Spot {
            at,
            normal,
            refusal,
            par: self.light.bulk_peak_par[cell] * canopy,
            par_range,
            speed: match kind {
                Kind::Mat(s) => speed_over(&self.flow, s.traits(), at, normal),
                _ => speed_at(&self.flow, at, normal),
            },
            current,
            room_m: gap(false),
        })
    }

    /// Patch `i`, and the way off it; sand as it lies now.
    fn ground_at(&self, i: usize) -> (V3, V3) {
        let p = &self.baked.patches;
        let (at, normal) = (p.pos(i), p.normal(i));
        if p.material[i] != PatchMaterial::SandTop as u8 {
            return (at, normal);
        }
        let [x, _, z] = at;
        ([x, self.sand.height_at(x, z), z], self.sand.normal_at(x, z))
    }

    /// Why the tank leaves no place on patch `i`, other corals apart.
    fn refusal(&self, kind: Kind, i: usize) -> Option<Refusal> {
        let (p, field) = (&self.baked.patches, &self.baked.field);
        let tank = &field.tank;
        let (q, n) = self.ground_at(i);
        let material = PatchMaterial::from_u8(p.material[i]);
        let on_sand = matches!(kind, Kind::Mat(s) if s.traits().on_sand)
            && material == PatchMaterial::SandTop;
        let needs = match kind {
            Kind::Stony(_) => STONY_NEEDS,
            Kind::Mat(s) if matches!(s.traits().form, Form::Leather(_)) => LEATHER_NEEDS,
            _ => MAT_NEEDS,
        };
        let over: V3 =
            std::array::from_fn(|k| q[k] + OFF_ROCK_M * n[k] + [0.0, needs.tall_m, 0.0][k]);
        let side = q[0].min(tank.length_x - q[0]);
        let pump = |c: &crate::config::PumpConfig| dist(c.position, q) < PUMP_M;
        if material != PatchMaterial::LiveRock && !on_sand {
            Some(Refusal::NotOnRock)
        } else if n[1] < OVERHANG {
            Some(Refusal::FacesDown)
        } else if !on_sand && q[1] < field.sand_height(q[0], q[2]) + SAND_M {
            Some(Refusal::InTheSand)
        } else if q[1] > tank.water_surface_y - needs.headroom_m {
            Some(Refusal::AtTheSurface)
        } else if side.min(q[2]).min(tank.depth_z - q[2]) < needs.wall_m {
            Some(Refusal::AtTheGlass)
        } else if self.config.pumps.iter().any(pump) {
            Some(Refusal::AtAPump)
        } else if field.eval_rock_sdf(over) < FREE_M {
            Some(Refusal::NoRoom)
        } else {
            None
        }
    }

    /// Put a young coral of `kind` on patch `i`, in colour form `form`. Returns whether it could stand
    /// there.
    pub fn plant_coral(&mut self, kind: Kind, i: usize, form: u8) -> bool {
        let fits = i < self.baked.patches.len()
            && self
                .spot_for(kind, i, None)
                .is_some_and(|s| s.refusal.is_none());
        if !fits {
            return false;
        }
        let seed = self.config.aquascape.seed;
        match kind {
            Kind::Stony(species) => {
                let size = Size::fragment(self.config.corals.fragment_m);
                self.corals
                    .plant(species, i, Some(form), size, &self.baked, seed);
                self.corals.refresh(&self.baked);
            }
            Kind::Mat(species) => self.plant_mat(species, i, form, species.traits().fragment),
            _ => return false,
        }
        self.corals_rearranged();
        true
    }

    /// Move a coral to patch `i`: a colony whole, of a mat the one head. Returns whether it could.
    pub fn move_coral(&mut self, id: CoralId, i: usize) -> bool {
        let fits = i < self.baked.patches.len()
            && self
                .coral(id)
                .and_then(|(kind, _)| self.spot_for(kind, i, Some(id)))
                .is_some_and(|s| s.refusal.is_none());
        if !fits {
            return false;
        }
        match id {
            CoralId::Stony(seed) => self.corals.relocate(seed, i, &self.baked),
            CoralId::Mat(seed) => self.mat_corals.relocate(seed, i, &self.baked, &self.sand),
        }
        self.corals_rearranged();
        true
    }

    /// Take a coral out: a colony, or a head of a mat, with `all` that grew from the same fragment.
    pub fn take_out_coral(&mut self, id: CoralId, all: bool) {
        match id {
            CoralId::Stony(seed) => self.corals.take_out(seed, &self.baked),
            CoralId::Mat(seed) => self.mat_corals.take_out(seed, all, &self.baked),
        }
        self.corals_rearranged();
    }

    /// Keep the numbers in the tank's configuration right, and let mats and animals make way.
    pub(crate) fn corals_rearranged(&mut self) {
        for s in StonySpecies::ALL {
            *self.config.corals.colonies(s) = self.corals.count(s);
        }
        for s in MatSpecies::ALL {
            *self.config.mat_corals.fragments(s) = self.mat_corals.founders(s);
        }
        self.mat_corals
            .clear_around(&self.corals.obstacles(), &self.baked);
        self.make_room_for_corals();
    }
}
