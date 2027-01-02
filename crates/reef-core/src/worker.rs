//! Background simulation thread for interactive front-ends (the Godot viewer).
//!
//! The worker thread owns the simulated [`ReefWorld`]. The front-end keeps its own copy for
//! drawing and sends commands; long work (building a tank, re-solving the flow, stepping hours
//! or days, saving and loading checkpoints) runs on the worker, and each finished job sends back
//! a fresh copy of the world. The front-end's frame loop never waits on the simulation.
//!
//! Small live tweaks (feeding, snail counts, glass cleaning) are applied by the front-end to its
//! own copy right away and also queued to the worker. Every command carries a sequence number,
//! and every reply says which command it answers, so the front-end can re-apply tweaks the reply
//! has not seen yet ([`Tweak::apply`]).
//!
//! When corals have grown or sand has moved, the flow is solved again on yet another thread
//! ([`crate::obstruction`]) while the worker goes on; it takes over between two jobs and is
//! reported as [`JobKind::FlowFollowed`].

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use reef_procgen::RockPiece;

use crate::config::{PanePolicy, TankConfig};
use crate::ecology::SnailAgent;
use crate::fish::Fish;
use crate::flow::FlowSolveOptions;
use crate::light::LightSolveOptions;
use crate::mat_coral::MatCoralConfig;
use crate::planting::CoralId;
use crate::pumps::PumpConfig;
use crate::refugium::RefugiumConfig;
use crate::rockwork::Rider;
use crate::sand_star::SandStar;
use crate::shrimp::Shrimp;
use crate::snapshot::{load_checkpoint, save_checkpoint};
use crate::stock::Kind;
use crate::urchin::Urchin;
use crate::world::{ReefWorld, WorldTelemetry};

/// A small live change that the front-end applies to its own copy and the worker to its world.
#[derive(Clone, Debug)]
pub enum Tweak {
    DailyFeedGrams(f32),
    FeedPinch(f32),
    /// Nori put in for the snails (g/day).
    DailyNoriGrams(f32),
    /// Number of animals, colonies or fragments of one [`Entry`](crate::stock::Entry) of the stock.
    Stock(Kind, usize),
    /// Put a coral on a surface patch, in a colour form.
    PlantCoral(Kind, usize, u8),
    /// Move a coral to another patch.
    MoveCoral(CoralId, usize),
    /// Take out a coral, of a mat with all that grew from the same fragment or only the one head.
    TakeOutCoral(CoralId, bool),
    BackGlassCleaned(bool),
    /// Scrape the back glass every so many days (0 = never).
    ScrapeBackGlassDays(f32),
    /// How often the panes kept clean are wiped (days, 0 keeps them bare).
    WipeGlassDays(f32),
    WaveBox(Option<crate::wavebox::WaveBoxConfig>),
    WaterChange(crate::water_care::WaterChangeConfig),
    Dosing(crate::water_care::DosingConfig),
    /// Water through the skimmer (L/h), 0 for none.
    SkimmerLph(f32),
    /// Water drawn through a surface skimmer that stands in the tank (L/h).
    SurfaceSkimmerLph(f32),
    /// Whether pieces of *Zoanthus* put in from now on mix colour forms.
    ZoanthusMixed(bool),
    /// How wide leather corals are that are put in from now on (cm).
    LeatherCm(f32),
    /// Plant or take out the *Sargassum*.
    Sargassum(bool),
    /// Peak light of the lamp per band (µmol/s).
    LampSpectrum([f32; crate::light::N_BANDS]),
    /// UV-A of the lamp at midday (`µmol/s`).
    LampUv(f32),
    Moonlight(crate::Moonlight),
}

impl Tweak {
    pub fn apply(&self, world: &mut ReefWorld) {
        match *self {
            Tweak::DailyFeedGrams(g) => world.set_daily_feed_grams(g),
            Tweak::FeedPinch(g) => world.feed_pinch(g),
            Tweak::DailyNoriGrams(g) => world.set_daily_nori_grams(g),
            Tweak::Stock(kind, n) => kind.set(world, n),
            Tweak::PlantCoral(kind, patch, form) => {
                world.plant_coral(kind, patch, form);
            }
            Tweak::MoveCoral(id, patch) => {
                world.move_coral(id, patch);
            }
            Tweak::TakeOutCoral(id, all) => world.take_out_coral(id, all),
            Tweak::ZoanthusMixed(on) => world.config.mat_corals.zoanthus_mixed = on,
            Tweak::LeatherCm(cm) => {
                let [least, most] = MatCoralConfig::LEATHER_M;
                world.config.mat_corals.leather_m = (0.01 * cm).clamp(least, most);
            }
            Tweak::Sargassum(on) => world.set_sargassum(on),
            Tweak::LampSpectrum(flux) => world.set_lamp_spectrum(flux),
            Tweak::LampUv(flux) => world.config.light.uv_umol_s = flux.max(0.0),
            Tweak::Moonlight(moon) => world.config.light.moon = moon,
            Tweak::WaterChange(change) => {
                world.config.water_change =
                    (change.share > 0.0 && change.every_days > 0.0).then_some(change)
            }
            Tweak::Dosing(dosing) => {
                world.config.dosing = (dosing != Default::default()).then_some(dosing)
            }
            Tweak::SkimmerLph(flow_lph) => {
                world.config.skimmer = (flow_lph > 0.0).then_some(crate::skimmer::SkimmerConfig {
                    flow_lph,
                    overflow: true,
                })
            }
            Tweak::SurfaceSkimmerLph(lph) => world.config.surface_skimmer_lph = lph.max(0.0),
            Tweak::WaveBox(cfg) => world.set_wavebox(cfg),
            Tweak::WipeGlassDays(days) => world.set_wipe_glass_days(days),
            Tweak::ScrapeBackGlassDays(days) => world.config.scrape_back_glass_days = days.max(0.0),
            Tweak::BackGlassCleaned(clean) => {
                world.config.glass_algae_policy.back = if clean {
                    PanePolicy::Cleaned
                } else {
                    PanePolicy::Natural
                }
            }
        }
    }
}

/// Work the simulation thread can be asked to do.
#[derive(Debug)]
pub enum Job {
    Build {
        config: Box<TankConfig>,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
        start_hour_of_day: f32,
        /// Corals that come with the rocks.
        riders: Vec<Rider>,
    },
    /// Step `steps` times by `step_s` seconds. `motion` is how the animals move on the screen, so that they go on that way in
    /// the simulated world; [`SimSession::submit`] fills it in.
    Advance {
        steps: u32,
        step_s: f32,
        motion: Motion,
    },
    /// Fast-forward with [`ReefWorld::MACRO_STEP_S`] steps.
    AdvanceDays(f32),
    /// See [`ReefWorld::set_pumps`].
    SetPumps {
        pumps: Vec<PumpConfig>,
        flow_opts: FlowSolveOptions,
    },
    /// See [`ReefWorld::rearrange_rocks`]. Tweaks that name a surface patch must wait until it is done.
    RearrangeRocks {
        pieces: Vec<RockPiece>,
        riders: Vec<Rider>,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    },
    /// Add a refugium of this size (length, height of the water, depth in m) with so much water running
    /// through it (L/h), or change that flow if there is one. 0 takes the refugium out.
    Refugium {
        size_m: [f32; 3],
        flow_lph: f32,
        /// Lit while the main tank is dark, instead of at the same time.
        opposite: bool,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    },
    /// Put the other tank in front ([`ReefWorld::switch_tanks`]).
    SwitchTanks,
    Save(PathBuf),
    Load(PathBuf),
}

/// The animals of a tank on the screen, which move there from frame to frame, much finer than in the simulation.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    snails: Vec<SnailAgent>,
    urchins: Vec<Urchin>,
    sand_stars: Vec<SandStar>,
    shrimps: Vec<Shrimp>,
    fishes: Vec<Fish>,
}

impl Motion {
    fn of(w: &ReefWorld) -> Self {
        Self {
            snails: w.ecology.snails.clone(),
            urchins: w.urchins.urchins.clone(),
            sand_stars: w.sand_stars.stars.clone(),
            shrimps: w.shrimps.shrimps.clone(),
            fishes: w.fishes.fishes.clone(),
        }
    }

    /// The animals of `w` go on from here.
    fn hand_to(&self, w: &mut ReefWorld) {
        w.ecology.adopt_snail_motion(&self.snails);
        w.urchins.adopt_motion(&self.urchins);
        w.sand_stars.adopt_motion(&self.sand_stars);
        w.shrimps.adopt_motion(&self.shrimps);
        w.fishes.adopt_motion(&self.fishes);
    }
}

/// What a finished job reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Built,
    Advanced,
    AdvancedDays,
    FlowUpdated,
    /// Not asked for by any job: the corals or the sand have changed enough that the flow was solved
    /// again, in the background.
    FlowFollowed,
    Rearranged,
    /// The refugium was added, taken out or given another flow.
    RefugiumSet,
    TanksSwitched,
    Saved,
    Loaded,
}

#[derive(Debug)]
pub struct JobResult {
    /// Sequence number of the last command the worker had applied when this job finished.
    pub seq: u64,
    pub kind: JobKind,
    /// The simulated world after the job, or `None` for jobs that do not change it (save) and for
    /// failures.
    pub world: Option<Box<ReefWorld>>,
    pub telemetry: Option<WorldTelemetry>,
    /// Set when the job failed (no tank yet, bad file...).
    pub error: Option<String>,
    /// The job stopped early because a newer build or load was requested.
    pub cancelled: bool,
    /// The steps were too short for the simulation to move the snails itself: they are where the
    /// viewer had them when it handed in the job.
    pub snails_stayed: bool,
}

enum Msg {
    Job(u64, Job),
    Tweak(u64, Tweak),
    /// Send a copy of the world there, between two jobs.
    Copy(Sender<Box<ReefWorld>>),
    /// Free it.
    Old(#[allow(dead_code)] Box<ReefWorld>),
}

/// Handle to the background simulation thread. Dropping it stops the thread after its current
/// step.
pub struct SimWorker {
    tx: Option<Sender<Msg>>,
    rx: Receiver<JobResult>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
    handle: Option<JoinHandle<()>>,
    next_seq: u64,
    in_flight: usize,
}

impl Default for SimWorker {
    fn default() -> Self {
        Self::spawn()
    }
}

impl SimWorker {
    pub fn spawn() -> Self {
        let (tx, worker_rx) = mpsc::channel::<Msg>();
        let (worker_tx, rx) = mpsc::channel::<JobResult>();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        crate::threads::a_viewer_draws();
        let (c, p) = (cancel.clone(), progress.clone());
        let handle = std::thread::Builder::new()
            .name("reef-sim".into())
            .spawn(move || {
                // The drawing goes first
                crate::threads::step_back();
                worker_loop(worker_rx, worker_tx, c, p)
            })
            .expect("spawn reef simulation thread");
        Self {
            tx: Some(tx),
            rx,
            cancel,
            progress,
            handle: Some(handle),
            next_seq: 0,
            in_flight: 0,
        }
    }

    fn send(&mut self, msg: impl FnOnce(u64) -> Msg) -> u64 {
        self.next_seq += 1;
        let seq = self.next_seq;
        if let Some(tx) = &self.tx {
            // A send only fails if the thread died; `poll` reports that.
            let _ = tx.send(msg(seq));
        }
        seq
    }

    /// Queue a job. Build and load first cancel whatever long job is running.
    pub fn submit(&mut self, job: Job) -> u64 {
        if matches!(job, Job::Build { .. } | Job::Load(_)) {
            self.cancel.store(true, Ordering::SeqCst);
        }
        self.in_flight += 1;
        self.send(|seq| Msg::Job(seq, job))
    }

    /// Queue a live tweak for the simulated world. Returns its sequence number.
    pub fn tweak(&mut self, tweak: Tweak) -> u64 {
        self.send(|seq| Msg::Tweak(seq, tweak))
    }

    /// A copy of the simulated world for a helper thread, once the jobs handed in so far are done. Nothing comes without
    /// a tank.
    pub fn copy(&self) -> Receiver<Box<ReefWorld>> {
        let (to, from) = mpsc::channel();
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Copy(to));
        }
        from
    }

    /// Let the thread free a world: that takes milliseconds.
    fn give_back(&self, old: Box<ReefWorld>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Old(old));
        }
    }

    /// True while a submitted job has not reported back.
    pub fn is_busy(&self) -> bool {
        self.in_flight > 0
    }

    /// Fraction `0..1` of the running job done (meaningful for multi-step jobs).
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed) as u32)
    }

    /// Take a finished job's result, if any, without waiting.
    pub fn poll(&mut self) -> Result<Option<JobResult>, String> {
        match self.rx.try_recv() {
            Ok(r) => {
                self.answered(&r);
                Ok(Some(r))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                self.in_flight = 0;
                Err("simulation thread stopped".into())
            }
        }
    }

    /// Wait for the next finished job (for tests and scripted runs).
    pub fn wait(&mut self) -> Result<JobResult, String> {
        let r = self
            .rx
            .recv()
            .map_err(|_| "simulation thread stopped".to_string())?;
        self.answered(&r);
        Ok(r)
    }

    fn answered(&mut self, r: &JobResult) {
        if r.kind != JobKind::FlowFollowed {
            self.in_flight = self.in_flight.saturating_sub(1);
        }
    }
}

impl Drop for SimWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.tx.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn worker_loop(
    rx: Receiver<Msg>,
    tx: Sender<JobResult>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
) {
    let mut world: Option<ReefWorld> = None;
    // Messages read ahead while collecting tweaks after a job, handled before the channel.
    let mut backlog: VecDeque<Msg> = VecDeque::new();
    let set_progress = |f: f32| progress.store(f.to_bits() as u64, Ordering::Relaxed);
    /// Steps take one in so many threads. All of them make a step a fifth shorter, but the drawing waits for the memory
    /// then (7800X3D).
    const FOR_STEPS: usize = 8;
    let all = crate::threads::pool("reef-job", 1);
    let few = crate::threads::pool("reef-step", FOR_STEPS);
    let some = crate::threads::pool("reef-pumps", crate::threads::FOR_FLOW);
    let mut last_seq = 0;
    loop {
        let msg = match backlog.pop_front() {
            Some(m) => m,
            None => {
                // Corals may have been put in, moved or taken out
                if let Some(w) = world.as_mut() {
                    w.watch_shape();
                }
                match next_msg(&rx, &mut world) {
                    Ok(Some(m)) => m,
                    Ok(None) => {
                        let followed = JobResult {
                            seq: last_seq,
                            kind: JobKind::FlowFollowed,
                            world: world.as_ref().map(|w| Box::new(w.clone())),
                            telemetry: None,
                            error: None,
                            cancelled: false,
                            snails_stayed: false,
                        };
                        if tx.send(followed).is_err() {
                            return;
                        }
                        continue;
                    }
                    Err(_) => return,
                }
            }
        };
        let (seq, job) = match msg {
            Msg::Tweak(seq, t) => {
                if let Some(w) = world.as_mut() {
                    t.apply(w);
                }
                last_seq = seq;
                continue;
            }
            Msg::Copy(to) => {
                if let Some(w) = &world {
                    let _ = to.send(Box::new(w.clone()));
                }
                continue;
            }
            Msg::Old(_) => continue,
            Msg::Job(seq, job) => (seq, job),
        };
        set_progress(0.0);
        let pool = match job {
            Job::Advance { .. } => &few,
            Job::SetPumps { .. } => &some,
            _ => &all,
        };
        let mut result = pool.install(|| run_job(job, &mut world, &cancel, &set_progress));

        // Tweaks queued while the job ran (and before any later job) are applied before the
        // world is sent back, so the reply is as current as possible.
        last_seq = seq;
        if backlog.is_empty() {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Msg::Tweak(s, t) if backlog.is_empty() => {
                        if let Some(w) = world.as_mut() {
                            t.apply(w);
                        }
                        last_seq = s;
                    }
                    Msg::Old(_) => {}
                    other => backlog.push_back(other),
                }
            }
        }
        result.seq = last_seq;
        if result.kind != JobKind::Saved && result.error.is_none() {
            result.world = world.as_ref().map(|w| Box::new(w.clone()));
        }
        set_progress(1.0);
        if tx.send(result).is_err() {
            return;
        }
    }
}

/// Wait for the next message, or until a flow solved in the background has taken over (`None`).
fn next_msg(
    rx: &Receiver<Msg>,
    world: &mut Option<ReefWorld>,
) -> Result<Option<Msg>, RecvTimeoutError> {
    loop {
        let Some(w) = world.as_mut().filter(|w| w.upkeep.is_solving()) else {
            return rx
                .recv()
                .map(Some)
                .map_err(|_| RecvTimeoutError::Disconnected);
        };
        if w.upkeep.is_ready() {
            w.take_solved_flow();
            return Ok(None);
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(m) => return Ok(Some(m)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(e) => return Err(e),
        }
    }
}

fn run_job(
    job: Job,
    world: &mut Option<ReefWorld>,
    cancel: &AtomicBool,
    set_progress: &dyn Fn(f32),
) -> JobResult {
    let mut result = JobResult {
        seq: 0,
        kind: JobKind::Advanced,
        world: None,
        telemetry: None,
        error: None,
        cancelled: false,
        snails_stayed: false,
    };
    let no_tank = || Some("No tank initialized".to_string());
    // Step `n` times, stopping early if a newer build or load cancels the job.
    let run_steps = |w: &mut ReefWorld, n: u32, step_s: f32, result: &mut JobResult| {
        for i in 0..n {
            if cancel.load(Ordering::Relaxed) {
                result.cancelled = true;
                break;
            }
            result.telemetry = Some(w.step_seconds(step_s));
            set_progress((i + 1) as f32 / n.max(1) as f32);
        }
    };
    match job {
        Job::Build {
            config,
            flow_opts,
            light_opts,
            start_hour_of_day,
            riders,
        } => {
            cancel.store(false, Ordering::SeqCst);
            result.kind = JobKind::Built;
            match world.as_mut().filter(|w| w.is_refugium()) {
                Some(w) => w.rebuild(*config, flow_opts, light_opts),
                None => {
                    let w = world.insert(ReefWorld::build(*config, flow_opts, light_opts));
                    w.start_hour_of_day = start_hour_of_day;
                }
            }
            if let Some(w) = world {
                w.plant_riders(&riders);
            }
        }
        Job::Load(path) => {
            cancel.store(false, Ordering::SeqCst);
            result.kind = JobKind::Loaded;
            match load_checkpoint(&path) {
                Ok(w) => *world = Some(w),
                Err(e) => result.error = Some(format!("Could not load {}: {e}", path.display())),
            }
        }
        Job::Save(path) => {
            result.kind = JobKind::Saved;
            match world.as_mut() {
                Some(w) => {
                    let refugium = w.is_refugium();
                    if refugium {
                        w.switch_tanks();
                    }
                    let saved = save_checkpoint(w, &path);
                    if refugium {
                        w.switch_tanks();
                    }
                    if let Err(e) = saved {
                        result.error = Some(format!("Could not save {}: {e}", path.display()));
                    }
                }
                None => result.error = no_tank(),
            }
        }
        Job::Advance {
            steps,
            step_s,
            motion,
        } => {
            result.kind = JobKind::Advanced;
            match world.as_mut() {
                Some(w) => {
                    motion.hand_to(w);
                    run_steps(w, steps, step_s.max(0.1), &mut result);
                    result.snails_stayed = w.ecology.snails_are_where(&motion.snails);
                }
                None => result.error = no_tank(),
            }
        }
        Job::AdvanceDays(days) => {
            result.kind = JobKind::AdvancedDays;
            match world.as_mut() {
                Some(w) => {
                    let step_s = ReefWorld::MACRO_STEP_S;
                    let n = ((days.max(0.0) * 86_400.0) / step_s).round().max(1.0) as u32;
                    run_steps(w, n, step_s, &mut result);
                }
                None => result.error = no_tank(),
            }
        }
        Job::SetPumps { pumps, flow_opts } => {
            result.kind = JobKind::FlowUpdated;
            match world.as_mut() {
                Some(w) => w.set_pumps(pumps, flow_opts),
                None => result.error = no_tank(),
            }
        }
        Job::Refugium {
            size_m,
            flow_lph,
            opposite,
            flow_opts,
            light_opts,
        } => {
            result.kind = JobKind::RefugiumSet;
            match world.as_mut() {
                Some(w) if flow_lph <= 0.0 => {
                    if w.is_refugium() {
                        w.switch_tanks();
                    }
                    w.set_refugium(None, flow_opts, light_opts);
                }
                Some(w) if w.refugium.is_some() => w.set_refugium_flow(flow_lph, flow_opts),
                Some(w) => {
                    let mut refugium = RefugiumConfig::sized(size_m, flow_lph);
                    let main = &w.config.light.photoperiod;
                    if opposite {
                        refugium.light_opposite(main);
                    } else {
                        refugium.tank.light.photoperiod = *main;
                    }
                    w.set_refugium(Some(refugium), flow_opts, light_opts);
                }
                None => result.error = no_tank(),
            }
        }
        Job::SwitchTanks => {
            result.kind = JobKind::TanksSwitched;
            match world.as_mut() {
                Some(w) => w.switch_tanks(),
                None => result.error = no_tank(),
            }
        }
        Job::RearrangeRocks {
            pieces,
            riders,
            flow_opts,
            light_opts,
        } => {
            result.kind = JobKind::Rearranged;
            match world.as_mut() {
                Some(w) => w.rearrange_rocks(pieces, &riders, flow_opts, light_opts),
                None => result.error = no_tank(),
            }
        }
    }
    result
}

/// What [`SimSession::poll`] reports after taking a job's result.
#[derive(Debug)]
pub struct SessionEvent {
    pub kind: JobKind,
    pub error: Option<String>,
    pub cancelled: bool,
}

/// Front-end side of the worker: the copy of the world to draw from, plus the bookkeeping that
/// keeps it in step with the simulated world.
pub struct SimSession {
    worker: SimWorker,
    /// The world the front-end reads (meshes, overlays, particles, visual snail crawl).
    pub view: Option<ReefWorld>,
    /// Telemetry from the last finished step, if any.
    pub last_telemetry: Option<WorldTelemetry>,
    pending_tweaks: Vec<(u64, Tweak)>,
    /// Results answering commands older than the latest build or load are dropped.
    accept_from_seq: u64,
}

impl Default for SimSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SimSession {
    pub fn new() -> Self {
        Self {
            worker: SimWorker::spawn(),
            view: None,
            last_telemetry: None,
            pending_tweaks: Vec::new(),
            accept_from_seq: 0,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.worker.is_busy()
    }

    /// See [`SimWorker::copy`].
    pub fn copy(&self) -> Receiver<Box<ReefWorld>> {
        self.worker.copy()
    }

    pub fn progress(&self) -> f32 {
        self.worker.progress()
    }

    /// Queue a job. Advance jobs pick up the view's snail motion automatically.
    pub fn submit(&mut self, mut job: Job) -> u64 {
        if let (Job::Advance { motion, .. }, Some(view)) = (&mut job, self.view.as_ref()) {
            *motion = Motion::of(view);
        }
        let resets = matches!(job, Job::Build { .. } | Job::Load(_));
        let seq = self.worker.submit(job);
        if resets {
            self.accept_from_seq = seq;
            self.pending_tweaks.clear();
        }
        seq
    }

    /// Apply a live tweak to the view now and to the simulated world in order.
    pub fn tweak(&mut self, tweak: Tweak) {
        if let Some(view) = self.view.as_mut() {
            tweak.apply(view);
        }
        let seq = self.worker.tweak(tweak.clone());
        self.pending_tweaks.push((seq, tweak));
    }

    /// Take a finished job, swap in its world, and report it. Returns `Ok(None)` when nothing
    /// new has finished.
    pub fn poll(&mut self) -> Result<Option<SessionEvent>, String> {
        while let Some(r) = self.worker.poll()? {
            if let Some(ev) = self.absorb(r) {
                return Ok(Some(ev));
            }
        }
        Ok(None)
    }

    /// Block until every submitted job has finished, applying their results.
    pub fn wait_idle(&mut self) -> Result<Vec<SessionEvent>, String> {
        let mut events = Vec::new();
        while self.worker.is_busy() {
            let r = self.worker.wait()?;
            events.extend(self.absorb(r));
        }
        Ok(events)
    }

    fn absorb(&mut self, r: JobResult) -> Option<SessionEvent> {
        if r.seq < self.accept_from_seq {
            return None;
        }
        if let Some(mut w) = r.world {
            self.pending_tweaks.retain(|(s, _)| *s > r.seq);
            for (_, t) in &self.pending_tweaks {
                t.apply(&mut w);
            }
            // They have walked on since the job was handed in, too fast to be set back
            if let (JobKind::Advanced, Some(old)) = (r.kind, &self.view) {
                w.shrimps.adopt_motion(&old.shrimps.shrimps);
                w.fishes.adopt_motion(&old.fishes.fishes);
                if r.snails_stayed {
                    w.ecology.adopt_snail_motion(&old.ecology.snails);
                }
            }
            let old = match (r.kind, &mut self.view) {
                (JobKind::FlowFollowed, Some(view)) => {
                    view.take_flow_of(&mut w);
                    Some(w)
                }
                (_, view) => view.replace(*w).map(Box::new),
            };
            if let Some(old) = old {
                self.worker.give_back(old);
            }
        }
        if r.telemetry.is_some() {
            self.last_telemetry = r.telemetry;
        } else if matches!(
            r.kind,
            JobKind::Built | JobKind::Loaded | JobKind::TanksSwitched | JobKind::RefugiumSet
        ) && r.error.is_none()
        {
            self.last_telemetry = None;
        }
        Some(SessionEvent {
            kind: r.kind,
            error: r.error,
            cancelled: r.cancelled,
        })
    }
}
