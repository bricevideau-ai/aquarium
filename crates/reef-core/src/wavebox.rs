//! Wave box: a pump that pushes water back and forth at the tank's sloshing (seiche) frequency,
//! building a standing wave (e.g. Tunze Wavebox 6208/6214: single wave at ~1 s period, the level
//! rocking from one end of the tank to the other while the centre barely moves).
//!
//! Modelled with linear standing-wave theory in a rectangular basin of length `L` and mean water
//! depth `h` (Lamb, *Hydrodynamics* §257; Dean & Dalrymple, *Water Wave Mechanics*):
//!
//! - mode `n` has wavenumber `k = n pi / L` and frequency `omega^2 = g k tanh(k h)` (finite-depth
//!   dispersion; the shallow-water limit is Merian's `T = 2 L / (n sqrt(g h))`);
//! - with `s` the distance along the wave axis from one end wall and `z <= 0` the depth below the
//!   mean surface, the velocity potential is
//!   `phi = (a omega / k) cosh(k (z + h)) / sinh(k h) cos(k s) sin(omega t)`, so
//!   - surface: `eta = -a cos(k s) cos(omega t)` (amplitude `a` at the end walls, a node mid-tank),
//!   - along-axis velocity: `u = -a omega cosh(k (z + h)) / sinh(k h) sin(k s) sin(omega t)`,
//!   - vertical velocity: `w = a omega sinh(k (z + h)) / sinh(k h) cos(k s) sin(omega t)`.
//!
//! Driving away from resonance gives a smaller wave: the amplitude follows a damped oscillator
//! with damping ratio [`DAMPING_RATIO`], normalized so that `amplitude_m` is reached at resonance.
//! Second-order effects (steady streaming, Stokes drift) are ignored.

use reef_kernels::seawater::GRAVITY as G;
use serde::{Deserialize, Serialize};

use reef_procgen::TankDimensions;

/// Damping ratio of the sloshing mode (wall friction, meniscus, rockwork), used only to scale the
/// amplitude for an off-resonance drive.
pub const DAMPING_RATIO: f32 = 0.05;

/// Wave box settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaveBoxConfig {
    /// Surface amplitude at the end walls (m), at resonance: half the peak-to-trough level swing.
    pub amplitude_m: f32,
    /// Standing-wave mode: 1 = single wave (level rocks end to end), 2 = double wave.
    pub mode: u32,
    /// Axis of the wave: `false` = along X (tank length), `true` = along Z (front to back).
    pub along_z: bool,
    /// Drive period (s). `None` = the mode's resonant period (what the Tunze auto-adjust finds).
    pub period_s: Option<f32>,
}

impl Default for WaveBoxConfig {
    /// A gentle single wave: 4 mm at the end walls, at resonance, along the tank's length.
    fn default() -> Self {
        Self {
            amplitude_m: 0.004,
            mode: 1,
            along_z: false,
            period_s: None,
        }
    }
}

/// A linear standing wave in the tank (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StandingWave {
    /// Effective surface amplitude at the end walls (m), after the resonance response.
    pub amplitude_m: f32,
    /// Wavenumber (rad/m).
    pub k: f32,
    /// Angular frequency of the drive (rad/s).
    pub omega: f32,
    /// Mean water depth over the bed (m).
    pub depth_m: f32,
    /// Basin length along the wave axis (m).
    pub length_m: f32,
    pub along_z: bool,
    /// Mean surface height (world Y, m).
    pub surface_y: f32,
}

/// Resonant angular frequency of sloshing mode `mode` in a basin `length` long, `depth` deep.
pub fn seiche_omega(mode: u32, length: f32, depth: f32) -> f32 {
    let k = mode.max(1) as f32 * std::f32::consts::PI / length;
    (G * k * (k * depth).tanh()).sqrt()
}

impl StandingWave {
    /// `mean_bed_y` is the mean height of the sand (the bottom the wave feels).
    pub fn new(cfg: &WaveBoxConfig, dims: &TankDimensions, mean_bed_y: f32) -> Self {
        let length = if cfg.along_z {
            dims.depth_z
        } else {
            dims.length_x
        };
        let depth = (dims.water_surface_y - mean_bed_y).max(0.02);
        let mode = cfg.mode.max(1);
        let omega0 = seiche_omega(mode, length, depth);
        let omega = cfg
            .period_s
            .filter(|p| *p > 0.05)
            .map(|p| std::f32::consts::TAU / p)
            .unwrap_or(omega0);
        let r = omega / omega0;
        let z = DAMPING_RATIO;
        let response = 1.0 / ((1.0 - r * r).powi(2) + (2.0 * z * r).powi(2)).sqrt();
        let amplitude_m = cfg.amplitude_m.max(0.0) * response * (2.0 * z);
        Self {
            amplitude_m,
            k: mode as f32 * std::f32::consts::PI / length,
            omega,
            depth_m: depth,
            length_m: length,
            along_z: cfg.along_z,
            surface_y: dims.water_surface_y,
        }
    }

    pub fn period_s(&self) -> f32 {
        std::f32::consts::TAU / self.omega
    }

    /// Distance along the wave axis of a world position.
    pub fn axis_coord(&self, pos: [f32; 3]) -> f32 {
        if self.along_z {
            pos[2]
        } else {
            pos[0]
        }
    }

    /// Surface elevation (m) at axis coordinate `s` and time `t`.
    pub fn eta(&self, s: f32, t: f32) -> f32 {
        -self.amplitude_m * (self.k * s).cos() * (self.omega * t).cos()
    }

    /// Velocity amplitude (m/s) at a world position, as a world vector: the velocity is this
    /// times `sin(omega t)`. Zero below the bed and above the surface.
    pub fn velocity_amplitude(&self, pos: [f32; 3]) -> [f32; 3] {
        let z = pos[1] - self.surface_y;
        if z > 0.0 || z < -self.depth_m {
            return [0.0; 3];
        }
        let s = self.axis_coord(pos);
        let kh = self.k * self.depth_m;
        let scale = self.amplitude_m * self.omega / kh.sinh().max(1e-6);
        let arg = self.k * (z + self.depth_m);
        let u = -scale * arg.cosh() * (self.k * s).sin();
        let w = scale * arg.sinh() * (self.k * s).cos();
        if self.along_z {
            [0.0, w, u]
        } else {
            [u, w, 0.0]
        }
    }

    /// Vertical velocity of the surface (m/s) at axis coordinate `s` and time `t`.
    pub fn surface_velocity(&self, s: f32, t: f32) -> f32 {
        self.amplitude_m * self.omega * (self.k * s).cos() * (self.omega * t).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nano_tank_sloshes_at_about_one_second() {
        let dims = TankDimensions::default();
        let w = StandingWave::new(&WaveBoxConfig::default(), &dims, 0.12);
        // 0.6 m x 0.25 m: T = 2 pi / sqrt(g k tanh(k h)) ~ 0.94 s (Tunze: "about 1 s").
        assert!((0.85..1.05).contains(&w.period_s()), "T = {}", w.period_s());
        assert!((w.amplitude_m - 0.004).abs() < 1e-6);
        // The shallow-water (Merian) period is shorter: tanh(kh) < kh slows the finite-depth wave.
        let merian = 2.0 * dims.length_x / (G * w.depth_m).sqrt();
        assert!(merian < w.period_s());
    }

    #[test]
    fn kinematic_surface_condition_holds() {
        let dims = TankDimensions::default();
        let w = StandingWave::new(&WaveBoxConfig::default(), &dims, 0.12);
        // d(eta)/dt equals the vertical velocity at the surface.
        let (s, t, dt) = (0.11_f32, 0.3_f32, 1e-3_f32);
        let deta = (w.eta(s, t + dt) - w.eta(s, t - dt)) / (2.0 * dt);
        let a = w.velocity_amplitude([s, dims.water_surface_y - 1e-6, 0.2]);
        let vy = a[1] * (w.omega * t).sin();
        assert!(
            (deta - vy).abs() < 1e-3 * w.amplitude_m * w.omega + 1e-6,
            "{deta} vs {vy}"
        );
        // Mass: the net vertical surface velocity over the basin is zero.
        let n = 600;
        let net: f32 = (0..n)
            .map(|i| w.surface_velocity((i as f32 + 0.5) * dims.length_x / n as f32, t))
            .sum();
        assert!(net.abs() / n as f32 <= 1e-4 * w.amplitude_m * w.omega);
    }

    #[test]
    fn off_resonance_drive_makes_a_smaller_wave() {
        let dims = TankDimensions::default();
        let cfg = WaveBoxConfig {
            period_s: Some(2.0),
            ..Default::default()
        };
        let w = StandingWave::new(&cfg, &dims, 0.12);
        assert!(w.amplitude_m < 0.25 * cfg.amplitude_m);
    }
}
