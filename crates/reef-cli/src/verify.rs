//! `reef-cli verify`: long runs whose outcome is known from Jaubert's reports, from physics or from experience.

use std::fs;
use std::path::Path;
use std::time::Instant;

use reef_core::snapshot::{load_checkpoint, save_checkpoint};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_procgen::AquascapePreset;

use crate::args::{VerifyArgs, VerifyGroup, VerifyTank};

const PERCENT: f32 = 100.0;
const MMOL_PER_MOL: f64 = 1000.0;
/// Least share of the sand that Jaubert's rule leaves free of rock.
const OPEN_SAND: f32 = 0.60;

/// One large pump aimed down at the sand, which flushes oxygen into the bed; it has a wide outlet (radius, m).
const BLAST_LPH: f32 = 2200.0;
const BLAST_NOZZLE_M: f32 = 0.015;
const BLAST_AIM: [f32; 3] = [0.75, -0.58, 0.32];
/// Fine sand (mm), some 100 times less permeable than the usual one, and little flow over it.
const CLOGGED_GRAIN_MM: f32 = 0.35;
const CLOGGED_LPH: f32 = 120.0;
/// Organic overload (mol of dissolved organic carbon per day).
const CLOGGED_DOC_MOL_PER_DAY: f32 = 0.045;
/// Food (g/day): usual, and too much for a tank with little flow (L/h).
const FEED_G: f32 = 0.25;
const OVERFED_G: f32 = 0.45;
const STAGNANT_LPH: f32 = 70.0;
/// Snails of each kind in the grazed tank.
const SNAILS: usize = 6;

/// Fewer rays than usual do for what is checked here. The flow gets no shortcut: the bed scenarios need the pressure
/// on the sand to have settled.
fn light() -> LightSolveOptions {
    LightSolveOptions {
        direct_samples: 12,
        bounce_samples: 16,
        volume_samples: 6,
        ..Default::default()
    }
}

impl VerifyTank {
    fn group(self) -> VerifyGroup {
        match self {
            Self::Healthy | Self::Blast => VerifyGroup::Jaubert,
            Self::Clogged => VerifyGroup::Clogged,
            Self::Ungrazed | Self::Grazed | Self::Stagnant => VerifyGroup::Ecology,
        }
    }

    fn config(self) -> TankConfig {
        let mut cfg = TankConfig::default();
        match self {
            Self::Healthy => {}
            Self::Blast => {
                cfg.pumps.truncate(1);
                cfg.pumps[0].flow_rate_lph = BLAST_LPH;
                cfg.pumps[0].nozzle_radius_m = BLAST_NOZZLE_M;
                cfg.pumps[0].aim_dir = BLAST_AIM;
            }
            Self::Clogged => {
                cfg.bed.grain_diameter_mm = CLOGGED_GRAIN_MM;
                cfg.set_total_flow_lph(CLOGGED_LPH);
            }
            Self::Ungrazed | Self::Grazed => {
                let snails = if self == Self::Grazed { SNAILS } else { 0 };
                cfg.feeding.daily_feed_grams = FEED_G;
                cfg.cleanup_crew.trochus_count = snails;
                cfg.cleanup_crew.cerith_count = snails;
            }
            Self::Stagnant => {
                cfg.set_total_flow_lph(STAGNANT_LPH);
                cfg.feeding.daily_feed_grams = OVERFED_G;
                cfg.cleanup_crew.trochus_count = 0;
                cfg.cleanup_crew.cerith_count = 0;
            }
        }
        cfg
    }

    fn days(self) -> f32 {
        match self.group() {
            VerifyGroup::Jaubert => 60.0,
            VerifyGroup::Clogged => 35.0,
            _ => 40.0,
        }
    }

    fn file_name(self) -> String {
        format!("{self:?}.reef").to_lowercase()
    }

    fn grow(self) -> ReefWorld {
        let mut w = ReefWorld::build(self.config(), FlowSolveOptions::default(), light());
        if self == Self::Clogged {
            w.bulk_chem.input_cfg.ambient_doc_mol_per_day = CLOGGED_DOC_MOL_PER_DAY;
        }
        w.step_days(self.days());
        w
    }

    /// The tank as `verify --grow` left it in `dir`, or else grown here.
    fn get(self, dir: Option<&Path>) -> ReefWorld {
        match dir {
            Some(dir) => {
                let path = dir.join(self.file_name());
                load_checkpoint(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            }
            None => self.grow(),
        }
    }
}

/// Several tanks side by side: 1.6 times as fast on 4 cores as one after the other.
fn all_of<const N: usize>(tanks: [VerifyTank; N], dir: Option<&Path>) -> [ReefWorld; N] {
    std::thread::scope(|sc| {
        tanks
            .map(|t| sc.spawn(move || t.get(dir)))
            .map(|j| j.join().unwrap())
    })
}

pub fn run(args: &VerifyArgs) {
    let t0 = Instant::now();
    if let (Some(tank), Some(dir)) = (args.grow, &args.tanks) {
        fs::create_dir_all(dir).expect("make the folder for the tanks");
        save_checkpoint(&tank.grow(), dir.join(tank.file_name())).expect("save the tank");
        println!(
            "Grew the {tank:?} tank for {} days in {:.2}s",
            tank.days(),
            t0.elapsed().as_secs_f32()
        );
        return;
    }
    let dir = args.tanks.as_deref();
    let group = args.group;
    let asked = |g: VerifyGroup| group == VerifyGroup::All || group == g;
    println!(
        "Running Phase 0-3 physics, percolation, biogeochemistry, CCA & ecology verification ({:?})...",
        group
    );

    // 1. All 3 aquascape presets satisfy Jaubert open-sand rule (see `OPEN_SAND`)
    if asked(VerifyGroup::Presets) {
        verify_presets();
    }

    // Scenarios are independent worlds: run them side by side
    std::thread::scope(|sc| {
        let mut jobs = Vec::new();
        if asked(VerifyGroup::Jaubert) {
            jobs.push(sc.spawn(move || verify_jaubert(dir)));
        }
        if asked(VerifyGroup::Clogged) {
            jobs.push(sc.spawn(move || verify_clogged(dir)));
        }
        if asked(VerifyGroup::Ecology) {
            jobs.push(sc.spawn(move || verify_ecology(dir)));
        }
        for j in jobs {
            if let Err(e) = j.join() {
                std::panic::resume_unwind(e);
            }
        }
    });

    println!("All checks passed in {:.2}s!", t0.elapsed().as_secs_f32());
}

fn verify_presets() {
    for preset in [
        AquascapePreset::CentralBommie,
        AquascapePreset::TwinIslandCanyon,
        AquascapePreset::ReefSlopeLedge,
    ] {
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        let field = reef_procgen::AquascapeField::from_config(
            cfg.dimensions,
            cfg.bed.clone(),
            &cfg.aquascape,
        );
        let baked = reef_procgen::bake_aquascape(field);
        assert!(baked.total_open_sand_fraction >= OPEN_SAND);
        println!(
            "  [OK] Preset {:?}: {} patches, {:.1}% open sand",
            preset,
            baked.patches.len(),
            baked.total_open_sand_fraction * PERCENT
        );
    }
}

fn verify_jaubert(dir: Option<&Path>) {
    /// Most mass of water that the flow solver may gain or lose.
    const MASS_DRIFT: f32 = 0.01;
    /// The plenum has less than this share of the oxygen of the water, and its pH is lower by more than this. Without
    /// fish or corals little feeds the bed, so its plenum keeps more oxygen than Jaubert's 0.5 to 1.5 mg/L, which
    /// stocked tanks reach (docs/sources/sand-bed.md). The pH differs by 0.14 in this nearly empty tank, where
    /// little rots in the bed (0.16 before mats needed iron).
    const PLENUM_O2: f32 = 0.5;
    const PLENUM_PH_DROP: f32 = 0.10;
    /// Least cover of the rock (%) with coralline, purple and burgundy forms. From 0.35% on the first day. How far it
    /// spreads in 60 days without fish hangs on what little nitrogen there is, for which turf needs far less than
    /// coralline does.
    const CORALLINE_PCT: f32 = 3.0;
    const PURPLE_PCT: f32 = 1.0;
    const BURGUNDY_PCT: f32 = 0.2;
    /// The blast raises the pressure on the sand and the flow through it more than so many times.
    const BLAST_TIMES: f32 = 3.0;
    /// Least difference between day and night: oxygen (mg/L) and pH.
    const O2_SWING: f32 = 0.005;
    const PH_SWING: f32 = 0.0002;

    // 2. Healthy 60-day Jaubert startup (default pumps)
    // 3. Aggressive downward flow breakdown
    let [mut w_healthy, w_blast] = all_of([VerifyTank::Healthy, VerifyTank::Blast], dir);
    let (t_healthy, t_blast) = (w_healthy.telemetry(), w_blast.telemetry());
    println!(
        "  [Healthy 60d] O2={:.2}->Plenum {:.2} mg/L, pH={:.2}->Plenum {:.2}, Alk={:.2} dKH, TAN={:.3}, NO3={:.2} mg/L, Arag={:.3} mmol, CCA Rock={:.1}% (Back Glass={:.1}%)",
        t_healthy.chem.o2_mg_l,
        t_healthy.chem.plenum_o2_mg_l,
        t_healthy.chem.ph,
        t_healthy.chem.plenum_ph,
        t_healthy.chem.ta_dkh,
        t_healthy.chem.tan_mg_l,
        t_healthy.chem.no3_mg_l,
        w_healthy.sand_chem.cumulative_arag_dissolved_mol * MMOL_PER_MOL,
        t_healthy.cca.rock_total_cover_pct,
        t_healthy.cca.back_glass_cover_pct
    );
    assert!(w_healthy.flow.mass_drift_rel < MASS_DRIFT);
    assert!(t_healthy.chem.plenum_o2_mg_l < t_healthy.chem.o2_mg_l * PLENUM_O2);
    assert!(t_healthy.chem.plenum_ph < t_healthy.chem.ph - PLENUM_PH_DROP);
    assert!(w_healthy.sand_chem.cumulative_arag_dissolved_mol > 0.0);
    assert!(t_healthy.cca.rock_total_cover_pct > CORALLINE_PCT);
    assert!(
        t_healthy.cca.rock_purple_pct > PURPLE_PCT
            && t_healthy.cca.rock_burgundy_pct > BURGUNDY_PCT
    );

    assert!(w_blast.flow.bed_pressure_std_pa > w_healthy.flow.bed_pressure_std_pa * BLAST_TIMES);
    assert!(w_blast.darcy.mean_vp_ms > w_healthy.darcy.mean_vp_ms * BLAST_TIMES);
    assert!(
        t_blast.chem.plenum_o2_mg_l > t_healthy.chem.plenum_o2_mg_l,
        "Over-flushed bed must push more O2 into plenum"
    );
    println!(
        "  [OK] High-Flow Breakdown (2200 L/h down): bed_P_std={:.2} Pa, Plenum O2={:.2} mg/L, NO3={:.2} mg/L (vs healthy {:.2} mg/L)",
        w_blast.flow.bed_pressure_std_pa,
        t_blast.chem.plenum_o2_mg_l,
        t_blast.chem.no3_mg_l,
        t_healthy.chem.no3_mg_l
    );

    // 5. Diurnal 24-hour O2 & pH oscillation on matured CCA tank + snapshot round-trip
    let mut min_o2 = f32::INFINITY;
    let mut max_o2 = f32::NEG_INFINITY;
    let mut min_ph = f32::INFINITY;
    let mut max_ph = f32::NEG_INFINITY;
    for _ in 0..24 {
        let wt = w_healthy.step_seconds(ReefWorld::MACRO_STEP_S);
        min_o2 = min_o2.min(wt.chem.o2_mg_l);
        max_o2 = max_o2.max(wt.chem.o2_mg_l);
        min_ph = min_ph.min(wt.chem.ph);
        max_ph = max_ph.max(wt.chem.ph);
    }
    assert!(
        max_o2 > min_o2 + O2_SWING,
        "Expected measurable diurnal O2 swing: [{:.4}..{:.4}]",
        min_o2,
        max_o2
    );
    assert!(
        max_ph > min_ph + PH_SWING,
        "Expected positive diurnal pH swing from CCA-only tank: [{:.4}..{:.4}]",
        min_ph,
        max_ph
    );

    let tmp_snap = std::env::temp_dir().join("reef_verify_test.reef");
    save_checkpoint(&w_healthy, &tmp_snap).expect("save checkpoint");
    let mut loaded = load_checkpoint(&tmp_snap).expect("load checkpoint");
    let _ = fs::remove_file(&tmp_snap);
    let a = w_healthy.clone().step_seconds(ReefWorld::MACRO_STEP_S);
    let b = loaded.step_seconds(ReefWorld::MACRO_STEP_S);
    assert_eq!(
        (a.chem.ph, a.chem.o2_mg_l, a.chem.no3_mg_l),
        (b.chem.ph, b.chem.o2_mg_l, b.chem.no3_mg_l),
        "Resumed checkpoint must continue exactly like the saved world"
    );

    println!(
        "  [OK] Diurnal CCA Swing: O2 [{:.2}..{:.2}] mg/L, pH [{:.3}..{:.3}]",
        min_o2, max_o2, min_ph, max_ph,
    );
}

fn verify_clogged(dir: Option<&Path>) {
    /// Least sulfide in the sand (mg/L).
    const H2S_MG_L: f32 = 0.2;

    // 4. Fine clogged sand + organic overload -> strictly anoxic H2S breakdown sentinel!
    let t_clogged = VerifyTank::Clogged.get(dir).telemetry();
    assert!(
        t_clogged.chem.sand_max_h2s_mg_l > H2S_MG_L,
        "Fine clogged high-DOC sand must trigger H2S breakdown sentinel, got {:.4} mg/L",
        t_clogged.chem.sand_max_h2s_mg_l
    );
    println!(
        "  [OK] Clogged Fine-Sand Breakdown (0.35mm + high DOC): Max Sand H2S={:.2} mg/L",
        t_clogged.chem.sand_max_h2s_mg_l
    );
}

fn verify_ecology(dir: Option<&Path>) {
    /// Without snails there are more algae than so many times those with them, and this much cover (%).
    const UNGRAZED_TIMES: f32 = 1.35;
    const UNGRAZED_MORE_PCT: f32 = 1.5;
    /// Least mixing of the sand by animals (1e-9 m^2/s).
    const MIXING_E9: f32 = 0.4;
    /// The stagnant tank has so many times the detritus and the mats of the grazed one. Mats grow by a fifth a day at
    /// most, and share the ground with turf that nothing grazes here.
    const DETRITUS_TIMES: f32 = 1.4;
    const MATS_TIMES: f32 = 1.2;

    // 6. Phase 3 Ecological Verification: Grazing Suppression & Low-Flow Detrital Cyano Emergence
    let [t_ungrazed, t_grazed, t_stagnant] = all_of(
        [
            VerifyTank::Ungrazed,
            VerifyTank::Grazed,
            VerifyTank::Stagnant,
        ],
        dir,
    )
    .map(|w| w.telemetry());

    let alg_ungrazed = t_ungrazed.ecology.diatom_cover_pct + t_ungrazed.ecology.turf_cover_pct;
    let alg_grazed = t_grazed.ecology.diatom_cover_pct + t_grazed.ecology.turf_cover_pct;
    assert!(
        alg_ungrazed > alg_grazed * UNGRAZED_TIMES + UNGRAZED_MORE_PCT,
        "Clean-up crew must suppress lower algae: ungrazed={:.1}% vs grazed={:.1}%",
        alg_ungrazed,
        alg_grazed
    );
    assert!(
        t_grazed.ecology.mean_bioturbation_e9 > MIXING_E9,
        "Meiofauna + Cerith snails must drive measurable sand bioturbation, got {:.2}e-9 m^2/s",
        t_grazed.ecology.mean_bioturbation_e9
    );
    println!(
        "  [OK] Phase 3 Grazing Control (0.25 g/d): Ungrazed Diat+Turf={:.1}% (CCA={:.1}%) vs 6T+6C Snails={:.1}% (CCA={:.1}%, Db={:.2}e-9)",
        alg_ungrazed,
        t_ungrazed.cca.rock_total_cover_pct,
        alg_grazed,
        t_grazed.cca.rock_total_cover_pct,
        t_grazed.ecology.mean_bioturbation_e9,
    );

    assert!(
        t_stagnant.ecology.mean_detritus_g_m2 > t_grazed.ecology.mean_detritus_g_m2 * DETRITUS_TIMES,
        "Stagnant overfed tank must accumulate more benthic detritus: stag={:.2} vs grazed={:.2} g/m^2",
        t_stagnant.ecology.mean_detritus_g_m2,
        t_grazed.ecology.mean_detritus_g_m2,
    );
    assert!(
        t_stagnant.ecology.cyano_cover_pct > t_grazed.ecology.cyano_cover_pct * MATS_TIMES,
        "Stagnant overfed dead-zones must favour cyano: stag={:.1}% vs grazed={:.1}%",
        t_stagnant.ecology.cyano_cover_pct,
        t_grazed.ecology.cyano_cover_pct
    );
    println!(
        "  [OK] Phase 3 Dead-Zone Cyano (70 L/h, 0.45 g/d): Detritus={:.2} g/m2 (vs grazed {:.2}), Cyano={:.1}% (vs grazed {:.1}%)",
        t_stagnant.ecology.mean_detritus_g_m2,
        t_grazed.ecology.mean_detritus_g_m2,
        t_stagnant.ecology.cyano_cover_pct,
        t_grazed.ecology.cyano_cover_pct,
    );
}
