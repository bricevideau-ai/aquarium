//! Bridge for the snails, their eggs, and what they eat.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;

use reef_core::shrimp::RemainsOf;
use reef_core::worker::Tweak;
use reef_core::{ReefWorld, SnailSpecies};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;

use reef_procgen::proc_mesh::{cross, normalize, smoothstep};

use crate::paint::{own_number, unit_8};
use crate::{procvis, ReefController};
#[godot_api(secondary)]
impl ReefController {
    /// Put this much nori (`g/day`) on the glass, for snails, urchins and tangs.
    #[func]
    fn set_daily_nori_grams(&mut self, grams: f32) {
        self.sim.tweak(Tweak::DailyNoriGrams(grams));
    }

    /// Advance 60 FPS smooth snail crawling along the 2D `SurfacePatchGraph` edges.
    #[func]
    fn advance_snails(&mut self, dt_real_s: f32) {
        if let Some(world) = self.sim.view.as_mut() {
            world.advance_snails_visual(dt_real_s);
        }
    }

    /// `MultiMesh` of the snails of a species (index into `SnailSpecies::SHELLED`). The emerald
    /// crab and the brittle star are not among them: see `crab_poses` and `star_poses`.
    #[func]
    fn build_snail_multimesh(&mut self, species: i32) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        mm.set_mesh(&procvis::snail_array_mesh(species));
        self.snail_drapes.clear();
        self.update_snail_multimesh(species, mm.clone());
        mm
    }

    /// Procedural snail (`0` = Trochus, `1` = Cerith): surface 0 is the grown shell, surface 1
    /// the soft body. Shell `UV` indexes the pigment atlas from `build_shell_texture`.
    #[func]
    fn build_snail_mesh(species: i32) -> Gd<ArrayMesh> {
        procvis::snail_array_mesh(species)
    }

    /// Reaction-diffusion pigment atlas for a species (`shell_variant_count` individuals stacked).
    #[func]
    fn build_shell_texture(species: i32) -> Gd<godot::classes::ImageTexture> {
        procvis::shell_texture(species)
    }

    /// Number of individuals in the shell pigment atlas of a species.
    #[func]
    fn shell_variant_count(species: i32) -> i32 {
        procvis::shell_variants(species) as i32
    }

    /// Fast per-frame transform refresh without rebuilding geometry.
    #[func]
    fn update_snail_multimesh(&mut self, species: i32, mut mm: Gd<MultiMesh>) {
        if let Some(&species) = SnailSpecies::SHELLED.get(species as usize) {
            self.populate_snail_multimesh(&mut mm, species);
        }
    }

    /// `MultiMesh` of the skins that hermit crabs have cast, none at first.
    #[func]
    fn build_hermit_skins() -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        mm.set_mesh(&procvis::bare_body_mesh(SnailSpecies::HermitCrab as i32));
        mm
    }

    /// Lay out the skins that hermit crabs have cast lately.
    #[func]
    fn update_hermit_skins(&self, mut mm: Gd<MultiMesh>) {
        let Some(w) = self.sim.view.as_ref() else {
            mm.set_instance_count(0);
            return;
        };
        let species = SnailSpecies::HermitCrab;
        let remains = w.shrimps.remains.iter();
        let skins: Vec<_> = remains.filter(|r| r.of == RemainsOf::HermitMolt).collect();
        mm.set_instance_count(skins.len() as i32);
        let p = &w.baked.patches;
        for (k, r) in skins.iter().enumerate() {
            let size = r.length_m / species.traits().length_m;
            let up = r.normal;
            let right = normalize(cross(up, r.heading));
            let ahead = cross(right, up);
            let lift = rough_m(species) * size.min(1.0);
            let col = |v: [f32; 3]| Vector3::new(v[0], v[1], v[2]) * size;
            let i = r.patch;
            let at = Vector3::new(
                p.pos_x[i] + up[0] * lift,
                p.pos_y[i] + up[1] * lift,
                p.pos_z[i] + up[2] * lift,
            );
            let turned = Basis::from_cols(col(right), col(up), col(ahead));
            mm.set_instance_transform(k as i32, Transform3D::new(turned, at));
            let own = own_number(i as u32) as f32;
            mm.set_instance_custom_data(k as i32, Color::from_rgba(0.0, own, 0.0, 1.0));
        }
    }

    /// How the bodies of a species lie on the ground, for `snail_body.gdshader`: a row per
    /// instance of its multimesh.
    #[func]
    fn snail_drape_texture(&self, species: i32) -> Option<Gd<godot::classes::ImageTexture>> {
        let species = SnailSpecies::SHELLED.get(species as usize)?;
        self.snail_drapes.texture(*species)
    }

    /// Half the length of the foot of a species (m).
    #[func]
    fn snail_half_length(species: i32) -> f32 {
        0.5 * procvis::snail_model(species).foot_length
    }

    /// The mouth of a species that grazes: how far it is ahead of the middle of the foot, and the
    /// radius of the face around it (m). Zero for the others.
    #[func]
    fn snail_mouth(species: i32) -> Vector2 {
        let [ahead, radius] = procvis::snail_model(species).mouth;
        Vector2::new(ahead, radius)
    }

    /// How far the roots of the tentacles are ahead of the middle of the foot (m).
    #[func]
    fn snail_head_ahead(species: i32) -> f32 {
        procvis::snail_model(species).head_ahead
    }

    /// Where the snails' nori is and how much of it is left (g): `(x, y, z, g)`.
    #[func]
    fn nori_sheet(&self) -> Vector4 {
        let left = |w: &ReefWorld| {
            let i = w.ecology.nori_patch(&w.baked)?;
            let p = &w.baked.patches;
            let g = w.ecology.life.nori_g;
            Some(Vector4::new(p.pos_x[i], p.pos_y[i], p.pos_z[i], g))
        };
        self.sim.view.as_ref().and_then(left).unwrap_or_default()
    }

    /// The sheet of nori as it hangs on the glass where `nori_sheet` says.
    #[func]
    fn build_nori_mesh(&self) -> Gd<ArrayMesh> {
        procvis::nori_mesh()
    }

    /// Where the egg masses that can be seen now are: one patch index each.
    #[func]
    fn egg_masses(&self) -> PackedInt32Array {
        let Some(w) = &self.sim.view else {
            return PackedInt32Array::new();
        };
        let broods = w.ecology.life.broods.iter();
        let seen = broods.filter(|b| b.eggs_visible());
        seen.map(|b| b.patch as i32).collect()
    }

    /// All of `egg_masses` as one mesh.
    #[func]
    fn build_egg_mesh(&self) -> Gd<ArrayMesh> {
        let Some(w) = &self.sim.view else {
            return ArrayMesh::new_gd();
        };
        let (field, p) = (&w.baked.field, &w.baked.patches);
        let broods = w.ecology.life.broods.iter();
        let at: Vec<_> = broods
            .filter(|b| b.eggs_visible())
            .map(|b| {
                let i = b.patch;
                let pos = p.pos(i);
                let normal = p.normal(i);
                let on_rock = PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock;
                let site = procvis::EggSite {
                    pos,
                    normal,
                    on_rock,
                    seed: i as u32,
                };
                (b.species, site)
            })
            .collect();
        let of = |kind: SnailSpecies| -> Vec<_> {
            let mine = at.iter().filter(|(s, _)| *s == kind);
            mine.map(|(_, site)| *site).collect()
        };
        let rock = |p| field.eval_rock_sdf(p);
        let mut eggs = procvis::egg_strings(rock, &of(SnailSpecies::Cerith));
        procvis::push_capsules(&mut eggs, rock, &of(SnailSpecies::Columbella));
        procvis::array_mesh(&eggs)
    }

    /// The pieces of food on the sand: patch index and size of each, to tell when they change.
    #[func]
    fn morsels(&self) -> PackedInt32Array {
        let Some(w) = &self.sim.view else {
            return PackedInt32Array::new();
        };
        /// Steps in width, for each cube root of a gram.
        const STEPS: f32 = 40.0;
        let pieces = w.ecology.life.morsels.iter();
        pieces
            .flat_map(|m| [m.patch as i32, (STEPS * m.grams.cbrt()) as i32])
            .collect()
    }

    /// All of `morsels` as one mesh.
    #[func]
    fn build_morsel_mesh(&self) -> Gd<ArrayMesh> {
        let Some(w) = &self.sim.view else {
            return ArrayMesh::new_gd();
        };
        let p = &w.baked.patches;
        let pieces = w.ecology.life.morsels.iter();
        let at: Vec<_> = pieces
            .map(|m| {
                let i = m.patch;
                (p.pos(i), m.grams, i as u32)
            })
            .collect();
        procvis::array_mesh(&procvis::morsels(&at))
    }
}

/// How far (m) the foot of a snail of usual size is drawn above rock and sand, whose drawn knobs and pebbles stand
/// out from the ground of the simulation (by eye).
fn rough_m(species: SnailSpecies) -> f32 {
    match species {
        SnailSpecies::Trochus => 0.0022,
        SnailSpecies::Cerith => 0.0036,
        SnailSpecies::Stomatella => 0.0014,
        SnailSpecies::Columbella => 0.0014,
        SnailSpecies::Nassarius => 0.0030,
        SnailSpecies::HermitCrab => 0.0010,
        SnailSpecies::Collonista => 0.0006,
        SnailSpecies::Astraea | SnailSpecies::StarSnail => 0.0022,
        SnailSpecies::Turbo => 0.0026,
        // On legs of their own: see crabvis
        SnailSpecies::EmeraldCrab | SnailSpecies::BrittleStar | SnailSpecies::SerpentStar => 0.0,
    }
}

/// How much coralline crust the shells of a species get at most: a *Nassarius* scours its own in the sand, and a cerith
/// digs in by day too. By eye.
fn crusts(species: SnailSpecies) -> f32 {
    match species {
        SnailSpecies::Nassarius => 0.0,
        SnailSpecies::Cerith | SnailSpecies::Columbella => 0.6,
        SnailSpecies::Collonista => 0.7,
        _ => 1.0,
    }
}

/// How readily coralline settles on shells here (0..1): spores come from that on the rock. Some of it came with the
/// snails.
fn coralline_around(w: &ReefWorld) -> f32 {
    /// So many places are looked at; rock that is covered so far sheds spores enough, and the share that came along
    /// (assumed).
    const LOOKS: usize = 400;
    const ENOUGH: f32 = 0.25;
    const CAME_ALONG: f32 = 0.35;
    let p = &w.baked.patches;
    let rock = (0..p.material.len()).step_by((p.material.len() / LOOKS).max(1));
    let rock = rock.filter(|i| PatchMaterial::from_u8(p.material[*i]) == PatchMaterial::LiveRock);
    let (n, sum) = rock.fold((0, 0.0), |(n, sum), i| (n + 1, sum + w.cca.total_cover[i]));
    let cover = sum / n.max(1) as f32;
    CAME_ALONG + (1.0 - CAME_ALONG) * (cover / ENOUGH).min(1.0)
}

impl ReefController {
    pub(crate) fn populate_snail_multimesh(
        &mut self,
        mm: &mut Gd<MultiMesh>,
        species: SnailSpecies,
    ) {
        /// Two odd numbers that scramble the number of the animal.
        const SCRAMBLE: [u32; 2] = [0x2c1b_3c6d, 0x51ed_270b];
        let Some(world) = self.sim.view.as_ref() else {
            mm.set_instance_count(0);
            return;
        };
        let matching: Vec<_> = world
            .ecology
            .snails
            .iter()
            .filter(|s| s.alive && s.species == species)
            .collect();
        mm.set_instance_count(matching.len() as i32);
        /// A shell of this size (against the usual one) is too young to bear any crust, and from this one on it has had time.
        const YOUNG: [f32; 2] = [0.35, 0.85];
        let crusts = crusts(species) * coralline_around(world);
        let variants = procvis::shell_variants(
            SnailSpecies::SHELLED
                .iter()
                .position(|s| *s == species)
                .unwrap_or(0) as i32,
        );
        let seats = self.snail_drapes.place(world, species, &matching);
        let mut lifts = Vec::with_capacity(seats.len());
        for (i, (s, seat)) in matching.iter().zip(&seats).enumerate() {
            let [foot, right, up, fwd_orth] = *seat;
            let sc = s.shell_scale;
            let basis = Basis::from_cols(
                Vector3::new(right[0] * sc, right[1] * sc, right[2] * sc),
                Vector3::new(up[0] * sc, up[1] * sc, up[2] * sc),
                Vector3::new(fwd_orth[0] * sc, fwd_orth[1] * sc, fwd_orth[2] * sc),
            );
            let lift = crate::snaildrape::lift(world, foot, rough_m(species) * sc.min(1.0));
            lifts.push(lift);
            let origin = Vector3::new(
                foot[0] + up[0] * lift,
                foot[1] + up[1] * lift,
                foot[2] + up[2] * lift,
            );
            mm.set_instance_transform(i as i32, Transform3D::new(basis, origin));
            // Per-individual look: pigment variant, colour jitter, algal fouling and coralline crust of the shell
            let h = hash_u32(s.id.wrapping_mul(SCRAMBLE[0]) ^ SCRAMBLE[1]);
            let variant = (h % variants as u32) as f32;
            let jitter = unit_8(h >> 8);
            let fouling = unit_8(h >> 16);
            // Few are clean, and few are covered all over
            let crust =
                crusts * (0.25 + 0.75 * unit_8(h >> 24)) * smoothstep(YOUNG[0], YOUNG[1], sc);
            mm.set_instance_custom_data(
                i as i32,
                Color::from_rgba(variant, jitter, fouling, crust),
            );
        }
        let all = matching.iter().zip(seats).zip(lifts);
        let all = all.map(|((s, seat), lift)| ((*s).clone(), seat, lift));
        self.snail_drapes.tread(world, species, all);
    }
}
