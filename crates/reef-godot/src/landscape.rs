//! Bridge for landscaping by hand: what the mouse points at, how a spot suits a coral, and corals put
//! in, moved and taken out one by one (`reef_core::planting`).

use godot::prelude::*;

use reef_core::current::Verdict;
use reef_core::planting::{CoralId, Refusal, Target};
use reef_core::stock::STOCK;
use reef_core::worker::Tweak;
use reef_core::ReefWorld;

use crate::ReefController;

fn vector(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

/// A coral as the scripts know it: 0 for a colony or 1 for a head of a mat, and its seed.
fn id_of(v: Vector2i) -> CoralId {
    let seed = v.y as u32;
    match v.x {
        0 => CoralId::Stony(seed),
        _ => CoralId::Mat(seed),
    }
}

fn id_for(id: CoralId) -> Vector2i {
    match id {
        CoralId::Stony(seed) => Vector2i::new(0, seed as i32),
        CoralId::Mat(seed) => Vector2i::new(1, seed as i32),
    }
}

fn words(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotOnRock => "Corals need rock to stand on",
        Refusal::FacesDown => "Faces down: it would fall off",
        Refusal::InTheSand => "Too close to the sand",
        Refusal::AtTheSurface => "Too close to the surface",
        Refusal::AtTheGlass => "Too close to the glass",
        Refusal::AtAPump => "Too close to a pump",
        Refusal::NoRoom => "No room here",
        Refusal::TooMany => "The tank holds no more of these",
    }
}

#[godot_api(secondary)]
impl ReefController {
    /// What a ray meets first: `at`, and `coral` (see `coral_card`) or `patch`. Empty if nothing.
    #[func]
    fn point_at(&self, from: Vector3, dir: Vector3) -> VarDictionary {
        let mut d = VarDictionary::new();
        let view = self.sim.view.as_ref();
        let hit = view.and_then(|w| w.point_at(from.to_array(), dir.to_array(), 4.0));
        match hit {
            Some(Target::Coral(id, at)) => {
                d.set("coral", id_for(id));
                d.set("at", vector(at));
            }
            Some(Target::Patch(i, at)) => {
                d.set("patch", i as i64);
                d.set("at", vector(at));
            }
            None => {}
        }
        d
    }

    /// How a patch suits entry `k` of `stock_list`, newly put in or, if `moving` is a coral in the tank,
    /// moved there: `at`, `normal`, `refusal` (empty if it can stand there), `par` with the light it
    /// likes (`par_low`, `par_high`), `speed` of the water (m/s) with
    /// `speed_low` and `speed_high` it likes, `current` (-1 too calm for it, 1 too strong),
    /// `current_growth` relative to the best current, and `room` to the next coral (m).
    #[func]
    fn coral_spot(&self, k: i64, patch: i64, moving: Vector2i) -> VarDictionary {
        let mut d = VarDictionary::new();
        let moving = (moving.x >= 0).then(|| id_of(moving));
        let spot = self.sim.view.as_ref().and_then(|w| {
            let i = usize::try_from(patch).ok()?;
            (i < w.baked.patches.len()).then_some(())?;
            w.spot_for(STOCK.get(k as usize)?.kind, i, moving)
        });
        let Some(s) = spot else { return d };
        d.set("at", vector(s.at));
        d.set("normal", vector(s.normal));
        d.set("refusal", s.refusal.map_or("", words));
        d.set("par", s.par);
        d.set("par_low", s.par_range[0]);
        d.set("par_high", s.par_range[1]);
        d.set("speed", s.speed);
        let verdict = match s.current.verdict(s.speed) {
            Verdict::TooCalm => -1,
            Verdict::Good => 0,
            Verdict::TooStrong => 1,
        };
        d.set("current", verdict);
        d.set("speed_low", s.current.best[0]);
        d.set("speed_high", s.current.best[1]);
        d.set("current_growth", s.current.growth(s.speed));
        d.set("room", s.room_m);
        d
    }

    /// Put a young coral, entry `k` of `stock_list`, on a patch in colour `form`.
    #[func]
    fn plant_coral(&mut self, k: i64, patch: i64, form: i64) {
        if let (Some(e), true) = (STOCK.get(k as usize), self.sim.view.is_some()) {
            self.sim
                .tweak(Tweak::PlantCoral(e.kind, patch as usize, form as u8));
        }
    }

    #[func]
    fn move_coral(&mut self, id: Vector2i, patch: i64) {
        if self.sim.view.is_some() {
            self.sim.tweak(Tweak::MoveCoral(id_of(id), patch as usize));
        }
    }

    /// Take a coral out; of a mat the one head, or all that grew from the same piece.
    #[func]
    fn take_out_coral(&mut self, id: Vector2i, all: bool) {
        if self.sim.view.is_some() {
            self.sim.tweak(Tweak::TakeOutCoral(id_of(id), all));
        }
    }

    /// About a coral in the tank: `entry` of `stock_list`, `patch`, `form`, `at`, `normal`, `radius`
    /// (m), `size` in words, `condition` (1 = healthy), `symbionts` and, for a mat, how many `heads`
    /// grew from the same piece. Empty if it is gone.
    #[func]
    fn coral_card(&self, id: Vector2i) -> VarDictionary {
        self.sim
            .view
            .as_ref()
            .and_then(|w| card(w, id_of(id)))
            .unwrap_or_default()
    }
}

fn card(w: &ReefWorld, id: CoralId) -> Option<VarDictionary> {
    let (kind, patch) = w.coral(id)?;
    let mut d = VarDictionary::new();
    let entry = STOCK.iter().position(|e| e.kind == kind)?;
    d.set("entry", entry as i64);
    d.set("patch", patch as i64);
    match id {
        CoralId::Stony(seed) => {
            let c = w.corals.colonies.iter().find(|c| c.seed == seed)?;
            let [high, wide] = c.size_m();
            d.set("form", c.form as i64);
            d.set("at", vector(c.anchor));
            d.set("normal", vector(c.normal));
            d.set("radius", 0.5 * wide);
            let size = format!("{:.1} cm high, {:.1} cm wide", high * 1e2, wide * 1e2);
            d.set("size", &GString::from(&size));
            d.set("condition", if c.alive { c.condition() } else { 0.0 });
            d.set("symbionts", c.symbionts);
            d.set("heads", 1);
        }
        CoralId::Mat(seed) => {
            let h = w.mat_corals.heads.iter().find(|h| h.seed == seed)?;
            let same =
                |o: &&reef_core::mat_coral::Head| o.species == h.species && o.founder == h.founder;
            d.set("form", (h.form() % 8) as i64);
            d.set("at", vector(h.anchor));
            d.set("normal", vector(h.normal));
            d.set("radius", h.crown_m());
            let polyps = h.polyps.round().max(1.0);
            let size = match polyps as i32 {
                _ if h.leather().is_some() => format!(
                    "{:.1} cm high, {:.1} cm wide",
                    (h.stalk_m() + h.rise_m()) * 1e2,
                    h.crown_m() * 2e2
                ),
                1 => format!("{:.1} cm across", h.crown_m() * 2e2),
                n => format!("{n} polyps, {:.1} cm across", h.crown_m() * 2e2),
            };
            d.set("size", &GString::from(&size));
            d.set("condition", h.condition());
            d.set("symbionts", h.symbionts);
            d.set(
                "heads",
                w.mat_corals.heads.iter().filter(same).count() as i64,
            );
        }
    }
    Some(d)
}
