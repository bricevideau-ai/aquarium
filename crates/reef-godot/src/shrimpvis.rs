//! Shrimps for the viewer: their rigs, when a cleaner dances, shed shells and the dead.

use std::collections::HashMap;

use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::shrimp::{RemainsOf, Shrimp};
use reef_core::{ReefWorld, ShrimpSpecies};
use reef_procgen::fish_rig::seen_from;
use reef_procgen::proc_mesh::add;
use reef_procgen::shrimp::{Build, ALPHEUS, LYSMATA, STENOPUS};
use reef_procgen::shrimp_rig::{Drive, Rig};
use reef_procgen::stepping::Place;

use crate::crabvis::strewn_on;
use crate::fishvis::grains_in;
use crate::loose_sand::{Load, LooseSand, Raised, Stones, RAISED_M};
use crate::paint::{own_number, LONGEST_FRAME_S};

fn build(species: ShrimpSpecies) -> &'static Build {
    match species {
        ShrimpSpecies::Hispidus => &STENOPUS,
        ShrimpSpecies::Bellulus => &ALPHEUS,
        ShrimpSpecies::Amboinensis | ShrimpSpecies::Debelius | ShrimpSpecies::Wurdemanni => {
            &LYSMATA
        }
    }
}

fn numbered(species: i64) -> ShrimpSpecies {
    ShrimpSpecies::ALL[(species.max(0) as usize).min(ShrimpSpecies::ALL.len() - 1)]
}

/// Body of the species with this number.
pub fn mesh(species: i64) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let body = reef_procgen::shrimp::shrimp_mesh(build(numbered(species)), 1);
    crate::procvis::add_proc_surface(&mut mesh, &body);
    mesh
}

/// Two entries per bone for `shrimp.gdshaderinc`: quaternion, then shift.
pub(crate) fn packed(bones: &[[f32; 8]]) -> PackedVector4Array {
    bones
        .iter()
        .flat_map(|b| {
            [
                Vector4::new(b[0], b[1], b[2], b[3]),
                Vector4::new(b[4], b[5], b[6], b[7]),
            ]
        })
        .collect()
}

/// Part of its resting time that a shrimp dances. Cleaners rock from side to side to be noticed by
/// fish, hungry ones about twice as much (measured for *Urocaridella*, Becker et al. 2005); the
/// shares themselves are assumed. Peppermint shrimps do not advertise.
fn dance_share(s: &Shrimp, light_mult: f32, asked: bool) -> f32 {
    /// With a client in sight.
    const IN_SIGHT: f32 = 0.95;
    /// No dance under this share of the light of noon.
    const DARK: f32 = 0.1;
    /// Missing condition at which one is as hungry as can be.
    const HUNGRY: f32 = 0.25;
    let keen = match s.species {
        ShrimpSpecies::Amboinensis => 0.30,
        ShrimpSpecies::Debelius => 0.08,
        ShrimpSpecies::Wurdemanni | ShrimpSpecies::Hispidus | ShrimpSpecies::Bellulus => 0.0,
    };
    if keen == 0.0 || !s.route.is_empty() || s.shell_is_soft() || light_mult < DARK {
        return 0.0;
    }
    if asked {
        return IN_SIGHT;
    }
    let hunger = ((1.0 - s.condition()) / HUNGRY).clamp(0.0, 1.0);
    keen * (1.0 + hunger)
}

/// Bouts of some ten seconds that take up `share` of the time.
fn in_bout(clock: f32, share: f32) -> bool {
    /// Two waves (rad/s, 27 and 44 s long) that do not repeat together.
    const WAVES: [f32; 2] = [0.23, 0.143];
    let wave = 0.5 * ((clock * WAVES[0]).sin() + (clock * WAVES[1] + 1.0).sin());
    // The sum of two such waves is spread nearly evenly between -1 and 1
    share > 0.0 && wave > 1.0 - 2.0 * share
}

/// The grains so far around a shrimp bear on it (body lengths).
const NEAR: f32 = 1.1;

/// How far (m) a shrimp has to be raised for its body and claws to clear the grains under them.
fn rides_up(species: ShrimpSpecies, at: &Place, stones: &Stones) -> f32 {
    /// Places along it, from tail to claws, and beside its middle (body lengths).
    const ALONG: [f32; 8] = [-0.45, -0.3, -0.15, 0.0, 0.15, 0.3, 0.45, 0.6];
    const BESIDE: [f32; 3] = [-0.09, 0.0, 0.09];
    stones.raise(at, &ALONG, &BESIDE, build(species).room_under())
}

/// What a pistol shrimp pushes ahead of it.
fn load(w: &ReefWorld, s: &Shrimp, over: f32) -> Option<Load> {
    /// Radius of the heap between its claws (body lengths), by eye.
    const HEAP: f32 = 0.12;
    let den = s.den.filter(|d| d.holds())?;
    let (grains, size_m) = grains_in(w, reef_core::burrow::shrimp_load_m3(s.length_m));
    Some(Load {
        key: s.id as u64,
        at: add(s.claws(), [0.0, over, 0.0]),
        ahead: s.heading,
        up: s.normal,
        radius_m: HEAP * s.length_m,
        grains,
        size_m,
        seed: s.id.wrapping_mul(0x9e37_79b9) ^ den.loads(),
    })
}

#[derive(Default)]
pub struct Troupe {
    rigs: HashMap<u32, Rig>,
    /// How far the grains raise them.
    raised: HashMap<u32, Raised>,
    /// Sand that they carry now.
    pub loads: Vec<Load>,
}

impl Troupe {
    /// Move on by `dt` seconds. A dictionary for each shrimp, shed shell and dead shrimp: `bones`,
    /// `species`, `length`, `eggs` (how full the brood, 0..1), `ripe` (their age, 0..1), `seed`,
    /// `state` (0 alive, 1 empty shell, 2 dead) and `age` (of the remains, days).
    pub fn poses(&mut self, world: Option<&ReefWorld>, sand: &LooseSand, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        /// Eggs that fill the space under the tail.
        const FULL_BROOD: f32 = 1000.0;
        let ground = |p| crate::snaildrape::ground(w, p);
        let light = w
            .config
            .light
            .photoperiod
            .intensity_at_hour(w.hour_of_day());
        self.rigs
            .retain(|id, _| w.shrimps.shrimps.iter().any(|s| s.id == *id));
        self.raised
            .retain(|id, _| w.shrimps.shrimps.iter().any(|s| s.id == *id));
        self.loads.clear();
        for s in &w.shrimps.shrimps {
            let stones = sand.stones(s.pos, NEAR * s.length_m);
            let over = self.raised.entry(s.id).or_default();
            let at = Place {
                pos: s.pos,
                normal: s.normal,
                heading: s.heading,
                length_m: s.length_m,
            };
            let to = if s.swim.is_some() {
                0.0
            } else {
                rides_up(s.species, &at, &stones)
            };
            let over = over.follow(to, dt);
            self.loads.extend(load(w, s, over));
            // One that cleans a fish stands on that
            let fishes = &w.fishes.fishes;
            let on = s.client.filter(|c| c.on);
            let client = on.and_then(|c| fishes.iter().find(|f| f.id == c.fish));
            let client = client.map(|f| f.drive());
            let underfoot = |p| match &client {
                Some(d) => {
                    let skin = d.shape.body_distance(seen_from(d, p)) * d.length_m;
                    skin.min(ground(p))
                }
                None => ground(p).min(stones.distance(p)),
            };
            let asked = fishes.iter().any(|f| f.asks() == Some(s.id));
            let rig = self
                .rigs
                .entry(s.id)
                .or_insert_with(|| Rig::new(build(s.species), s.id));
            let drive = Drive {
                pos: add(s.pos, [0.0, over, 0.0]),
                normal: s.normal,
                heading: s.heading,
                length_m: s.length_m,
                swimming: s.swim.is_some(),
                fold: s.swim.as_ref().map_or(0.0, |w| w.fold()),
                touches: s.touches(),
                carried: over > RAISED_M,
                dancing: s.swim.is_none()
                    && s.client.is_none()
                    && in_bout(rig.time, dance_share(s, light, asked)),
                brooding: s.clutch.is_some(),
            };
            let bones = rig.advance(&drive, &underfoot, dt.clamp(0.0, LONGEST_FRAME_S));
            let mut d = VarDictionary::new();
            d.set("bones", &packed(&bones));
            d.set("species", s.species as i64);
            d.set("length", s.length_m);
            let eggs = s
                .clutch
                .as_ref()
                .map_or(0.0, |c| (c.eggs as f32 / FULL_BROOD).min(1.0));
            d.set("eggs", eggs);
            d.set("ripe", s.clutch.as_ref().map_or(0.0, |c| c.ripe));
            d.set("seed", own_number(s.id));
            d.set("state", 0_i64);
            d.set("age", 0.0_f32);
            out.push(&d.to_variant());
        }
        for r in &w.shrimps.remains {
            let (species, state) = match r.of {
                RemainsOf::Molt(s) => (s, 1_i64),
                RemainsOf::Shrimp(s) => (s, 2),
                RemainsOf::Snail
                | RemainsOf::CrabMolt
                | RemainsOf::HermitMolt
                | RemainsOf::Firefish
                | RemainsOf::Fish(_)
                | RemainsOf::Coral => continue,
            };
            let p = &w.baked.patches;
            let i = r.patch;
            let stones = sand.stones(p.pos(i), NEAR * r.length_m);
            let underfoot = |p| ground(p).min(stones.distance(p));
            let top = stones.top(p.pos_x[i], p.pos_z[i]);
            let over = top.map_or(0.0, |t| (t - p.pos_y[i]).clamp(0.0, 0.2 * r.length_m));
            let drive = Drive {
                pos: add(p.pos(i), [0.0, over, 0.0]),
                normal: r.normal,
                heading: r.heading,
                length_m: r.length_m,
                dancing: false,
                brooding: false,
                swimming: false,
                fold: 0.0,
                touches: None,
                carried: false,
            };
            let mut d = VarDictionary::new();
            d.set(
                "bones",
                &packed(&Rig::fallen(build(species), &drive, i as u32, &underfoot)),
            );
            d.set("species", species as i64);
            d.set("length", r.length_m);
            d.set("eggs", 0.0_f32);
            d.set("ripe", 0.0_f32);
            d.set("seed", 0.5_f32);
            d.set("state", state);
            d.set("age", r.age);
            out.push(&d.to_variant());
        }
        out
    }
}

/// One shrimp on a floor at height 0, for the gallery.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct ShrimpPuppet {
    #[init(val = Rig::new(&LYSMATA, 7))]
    rig: Rig,
    #[init(val = ShrimpSpecies::Amboinensis)]
    species: ShrimpSpecies,
    sand: LooseSand,
    raised: Raised,
}

#[godot_api]
impl ShrimpPuppet {
    /// Lay grains of sand on a tray of half this width (m) around the origin, for it to walk on.
    #[func]
    fn strew(&mut self, wide: f32) -> Gd<MultiMesh> {
        strewn_on(&mut self.sand, wide)
    }

    /// Start over as another individual of the species with this number.
    #[func]
    fn reset(&mut self, species: i64, seed: i64) {
        self.species = numbered(species);
        self.raised = Raised::default();
        self.rig = Rig::new(build(self.species), seed as u32);
    }

    /// Move on by `dt` seconds and return its bones.
    #[func]
    fn pose(
        &mut self,
        pos: Vector3,
        heading: Vector3,
        length: f32,
        dancing: bool,
        brooding: bool,
        fold: f32,
        dt: f32,
    ) -> PackedVector4Array {
        // Held off the floor, it swims
        let swimming = pos.y > 0.0;
        let mut drive = Drive {
            swimming,
            fold,
            ..drive(pos, heading, length, dancing, brooding)
        };
        let stones = self.sand.stones(drive.pos, NEAR * length);
        let at = Place {
            pos: drive.pos,
            normal: drive.normal,
            heading: drive.heading,
            length_m: length,
        };
        let to = if swimming {
            0.0
        } else {
            rides_up(self.species, &at, &stones)
        };
        let over = self.raised.follow(to, dt);
        drive.pos[1] += over;
        drive.carried = over > RAISED_M;
        let ground = |p: [f32; 3]| p[1].min(stones.distance(p));
        packed(&self.rig.advance(&drive, &ground, dt))
    }

    /// Bones of its empty shell on the floor.
    #[func]
    fn fallen(
        species: i64,
        pos: Vector3,
        heading: Vector3,
        length: f32,
        seed: i64,
    ) -> PackedVector4Array {
        let drive = drive(pos, heading, length, false, false);
        packed(&Rig::fallen(
            build(numbered(species)),
            &drive,
            seed as u32,
            &|p| p[1],
        ))
    }
}

fn drive(pos: Vector3, heading: Vector3, length_m: f32, dancing: bool, brooding: bool) -> Drive {
    Drive {
        pos: [pos.x, pos.y, pos.z],
        normal: [0.0, 1.0, 0.0],
        heading: [heading.x, heading.y, heading.z],
        length_m,
        dancing,
        brooding,
        swimming: false,
        fold: 0.0,
        touches: None,
        carried: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bouts_take_their_share_of_the_time() {
        for share in [0.0, 0.08, 0.3, 0.6] {
            let n = 200_000;
            let on = (0..n).filter(|i| in_bout(*i as f32 * 0.1, share)).count();
            let part = on as f32 / n as f32;
            assert!((part - share).abs() < 0.12, "{share}: {part}");
        }
    }
}
