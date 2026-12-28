//! The oily film on the water. Mucus of corals floats up with gas in it, and some of what drifts in the
//! water sticks to its surface. The film slows the exchange of gases with the air. Currents break it up and
//! mix it back in, an overflow takes it to the skimmer, a surface skimmer in the tank mixes it in again.
//! Sources in `docs/sources/surface-film.md`.

use crate::ecology::EcologyState;
use crate::flow::FlowFieldCache;
use crate::world::ReefWorld;
use reef_kernels::units::{SECONDS_PER_DAY, SECONDS_PER_HOUR};

/// Nitrogen that stony corals give off in solid mucus (`mol/m^2/s`): 4.2 nmol/cm^2/h by day in
/// summer and 1.8 in winter (Kurihara et al. 2018, *Acropora tenuis*).
pub(crate) const MUCUS_N: f64 = 3.0e-5 / SECONDS_PER_HOUR as f64;
/// Part of that mucus that floats up before it sinks (assumed).
pub(crate) const FLOATS: f64 = 0.5;
/// Speed at which what drifts in the water gets to its surface and sticks there (m/s): that of oxygen,
/// 8.5e-5, times the square root of the ratio of diffusivities, 6e-11 for a protein against 2e-9 `m^2/s`.
const RISES_M_S: f32 = 1.5e-5;
/// Water at this speed under the surface breaks up the film within an hour (m/s, assumed).
const BREAKS_AT_M_S: f32 = 0.10;
/// Slowest that a film goes on its own (per second): bacteria eat it within some days (assumed).
const FADES_PER_S: f32 = 0.3 / SECONDS_PER_DAY;
/// A thick film slows the exchange of gases by this share (Mustaffa et al. 2020), half of it with this much
/// film (`g/m^2`): about one layer of protein.
const SLOWS_MOST: f32 = 0.62;
const HALF_AT_G_M2: f32 = 0.002;
/// An overflow or a surface skimmer draws the topmost water, this deep (m, assumed).
const DRAWN_DEPTH_M: f32 = 0.005;
/// What a skimmer keeps of the film that comes down to it (assumed: it is what sticks to bubbles).
const FILM_CAUGHT: f32 = 0.8;

/// Open surface (m^2) and how fast its film breaks up (per second). A film gathers where the water is calm,
/// so the calm places count most.
fn surface(flow: &FlowFieldCache) -> (f32, f32) {
    let (nx, ny, nz) = (flow.bulk_dims.nx, flow.bulk_dims.ny, flow.bulk_dims.nz);
    let (mut cells, mut calm) = (0.0_f32, 0.0_f32);
    for i in 0..(nx * nz) as usize {
        let (ix, iz) = (i as u32 % nx, i as u32 / nx);
        let top = (ix + nx * ((ny - 1) + ny * iz)) as usize;
        if flow.bulk_fluid_frac[top] > 0.05 {
            let u = flow.surface_agitation_ms[i] / BREAKS_AT_M_S;
            cells += 1.0;
            calm += 1.0 / (FADES_PER_S + u * u / 3600.0);
        }
    }
    let area = cells * flow.bulk_dims.dx.powi(2);
    (area, cells / calm.max(1e-9))
}

impl EcologyState {
    /// Corals give off solid mucus with `n` of nitrogen (`mol`), made of what drifting waste is made of:
    /// part of it floats, the rest drifts. Returns its carbon and phosphorus.
    pub(crate) fn shed_solid_mucus(&mut self, n: f64) -> [f64; 2] {
        let g = n / self.detritus_params.mol_n_per_g as f64;
        self.film_g += (FLOATS * g) as f32;
        self.drifting_waste_g += ((1.0 - FLOATS) * g) as f32;
        let p = self.detritus_params;
        [g * p.mol_c_per_g as f64, g * p.mol_p_per_g as f64]
    }
}

impl ReefWorld {
    /// Film on the surface (`g/m^2` dry).
    pub fn film_g_m2(&self) -> f32 {
        self.ecology.film_g / surface(&self.flow).0.max(1e-6)
    }

    /// Let the film form, break up and be skimmed for `dt_s`.
    pub(crate) fn step_film(&mut self, dt_s: f32) {
        let (area, breaks) = surface(&self.flow);
        let water_m3 = crate::ecology::water_l(&self.baked, &self.flow) * 1e-3;
        let rises = 1.0 - (-RISES_M_S * area * dt_s / water_m3).exp();
        let risen = self.ecology.drifting_waste_g * rises;
        self.ecology.drifting_waste_g -= risen;
        self.ecology.film_g += risen;

        let drawn = |lph: f32| lph * 1e-3 / SECONDS_PER_HOUR / (area * DRAWN_DEPTH_M).max(1e-6);
        let skimmer = self.config.skimmer.filter(|s| s.overflow);
        let over = drawn(skimmer.map_or(0.0, |s| s.flow_lph));
        let back = breaks + drawn(self.config.surface_skimmer_lph);
        // Implicit, so that a film that comes and goes within one step keeps its true thickness
        let going = (over + back) * dt_s;
        let gone = self.ecology.film_g * going / (1.0 + going);
        let down = gone * over / (over + back);
        self.ecology.film_g -= gone;
        self.skimmate.waste_g += (FILM_CAUGHT * down) as f64;
        self.ecology.drifting_waste_g += gone - FILM_CAUGHT * down;
    }

    /// Let the film slow the exchange of gases with the air.
    pub(crate) fn slow_air(&mut self) {
        let thick = self.film_g_m2();
        self.bulk_chem.air_slowed = SLOWS_MOST * thick / (thick + HALF_AT_G_M2);
    }
}
