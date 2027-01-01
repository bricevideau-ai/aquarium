//! The background simulation thread gives the same results as stepping on the caller's thread,
//! keeps live tweaks, and drops results superseded by a rebuild.

use reef_core::config::TankConfig;
use reef_core::ecology::SnailSpecies;
use reef_core::flow::FlowSolveOptions;
use reef_core::light::LightSolveOptions;
use reef_core::stock::Kind;
use reef_core::worker::{Job, JobKind, SimSession, Tweak};
use reef_core::world::ReefWorld;

fn opts() -> (FlowSolveOptions, LightSolveOptions) {
    (
        FlowSolveOptions::steps(900, 160, 45),
        LightSolveOptions::samples(4, 4, 4),
    )
}

fn build_job() -> Job {
    let (flow_opts, light_opts) = opts();
    Job::Build {
        config: Box::new(TankConfig::default()),
        flow_opts,
        light_opts,
        start_hour_of_day: 12.0,
        riders: Vec::new(),
    }
}

#[test]
fn worker_matches_direct_stepping_and_keeps_tweaks() {
    let mut s = SimSession::new();
    s.submit(build_job());
    let ev = s.wait_idle().unwrap();
    assert_eq!(ev.last().unwrap().kind, JobKind::Built);

    let (flow_opts, light_opts) = opts();
    let mut direct = ReefWorld::build(TankConfig::default(), flow_opts, light_opts);
    direct.start_hour_of_day = 12.0;

    // Tweak, then step 6 h, both ways.
    s.tweak(Tweak::DailyFeedGrams(0.2));
    direct.set_daily_feed_grams(0.2);
    assert_eq!(
        s.view.as_ref().unwrap().config.feeding.daily_feed_grams,
        0.2
    );
    s.submit(Job::Advance {
        steps: 6,
        step_s: 3600.0,
        motion: Default::default(),
    });
    // A tweak sent while the job runs must survive the reply.
    s.tweak(Tweak::Stock(Kind::Snail(SnailSpecies::Trochus), 2));
    s.tweak(Tweak::Stock(Kind::Snail(SnailSpecies::Cerith), 1));
    for _ in 0..6 {
        direct.step_seconds(3600.0);
    }
    direct.set_snails(SnailSpecies::Trochus, 2);
    direct.set_snails(SnailSpecies::Cerith, 1);
    s.wait_idle().unwrap();
    let view = s.view.as_ref().unwrap();
    assert_eq!(
        view.config.cleanup_crew.snails[SnailSpecies::Trochus as usize],
        2
    );
    assert_eq!(view.sim_time_s, direct.sim_time_s);
    assert_eq!(view.bulk_chem.conc, direct.bulk_chem.conc);
    assert!(s.last_telemetry.is_some());

    // Snails crawl on in the viewer while a second is simulated, and are not set back by it...
    let advance = |step_s| Job::Advance {
        steps: 1,
        step_s,
        motion: Default::default(),
    };
    let places = |s: &SimSession| -> Vec<[f32; 3]> {
        let snails = &s.view.as_ref().unwrap().ecology.snails;
        snails.iter().map(|x| x.pos).collect()
    };
    s.submit(advance(1.0));
    let before = places(&s);
    for _ in 0..40 {
        s.view.as_mut().unwrap().advance_snails_visual(0.05);
    }
    let crawled = places(&s);
    assert_ne!(before, crawled);
    s.wait_idle().unwrap();
    assert_eq!(places(&s), crawled);
    // ...but an hour of foraging takes them elsewhere
    s.submit(advance(3600.0));
    s.wait_idle().unwrap();
    assert_ne!(places(&s), crawled);

    // Save and load through the worker.
    let path = std::env::temp_dir().join(format!("reef_worker_{}.reef", std::process::id()));
    let saved = s.view.as_ref().unwrap().bulk_chem.conc.clone();
    s.submit(Job::Save(path.clone()));
    s.submit(Job::Load(path.clone()));
    let ev = s.wait_idle().unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(ev.iter().all(|e| e.error.is_none()), "{ev:?}");
    assert_eq!(s.view.as_ref().unwrap().bulk_chem.conc, saved);
}

#[test]
fn rebuild_cancels_and_supersedes_a_long_run() {
    let mut s = SimSession::new();
    s.submit(build_job());
    s.wait_idle().unwrap();
    s.submit(Job::AdvanceDays(60.0));
    std::thread::sleep(std::time::Duration::from_millis(300));
    s.submit(build_job());
    let ev = s.wait_idle().unwrap();
    // The 60-day run's reply is dropped; only the rebuild is reported.
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert_eq!(ev[0].kind, JobKind::Built);
    assert_eq!(s.view.as_ref().unwrap().sim_time_s, 0.0);
}

#[test]
fn a_copy_shows_the_world_after_the_jobs_before_it() {
    let mut s = SimSession::new();
    // Without a tank nothing comes, and nobody waits for ever
    assert!(s.copy().recv().is_err());
    s.submit(build_job());
    s.submit(Job::Advance {
        steps: 2,
        step_s: 3600.0,
        motion: Default::default(),
    });
    let copy = s.copy().recv().expect("there is a tank");
    s.wait_idle().unwrap();
    let view = s.view.as_ref().unwrap();
    assert_eq!(copy.sim_time_s, 7200.0);
    assert_eq!(copy.bulk_chem.conc, view.bulk_chem.conc);
}
