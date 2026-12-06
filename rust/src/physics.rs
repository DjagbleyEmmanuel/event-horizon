//! Pure physics / telemetry functions for Event Horizon.
//! G = c = 1, Rs = 1, M = 0.5 in geometric units.

pub const RS_KM_PER_MSUN: f64 = 2.953;
pub const AU_KM: f64 = 1.496e8;
pub const ISCO_PERIOD_FACTOR: f64 = 4.548e-4;
pub const HAWKING_FACTOR: f64 = 6.17e-8;
pub const TIDAL_FACTOR: f64 = 8.988e16;
pub const G0: f64 = 9.81;
pub const C_KM_S: f64 = 299792.458;
/// Geometric time mass unit (GM/c^3) for one solar mass, in seconds.
pub const M_TIME_PER_SOLAR_S: f64 = 4.925490947e-6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ObserverMode {
    Static,
    Orbiting,
    FreeFall,
}

impl ObserverMode {
    pub fn label(self) -> &'static str {
        match self {
            ObserverMode::Static => "Static",
            ObserverMode::Orbiting => "Orbiting (aberration)",
            ObserverMode::FreeFall => "Free-fall plunge",
        }
    }
}

/// Kerr ISCO in units of Rs (exact Kerr formula, converted from M to Rs).
pub fn isco_rs(a: f64) -> f64 {
    let a = a.clamp(0.0, 0.998);
    let z1 = 1.0 + (1.0 - a * a).cbrt() * ((1.0 + a).cbrt() + (1.0 - a).cbrt());
    let z2 = (3.0 * a * a + z1 * z1).sqrt();
    let r_isco_m = 3.0 + z2 - ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).sqrt();
    r_isco_m / 2.0
}

/// Outer event horizon in units of Rs.
pub fn horizon_rs(a: f64) -> f64 {
    let a = a.clamp(0.0, 0.998);
    (1.0 + (1.0 - a * a).sqrt()) / 2.0
}

/// Observer clock rate dtau/dt.
pub fn clock_rate(obs: ObserverMode, r: f64) -> f64 {
    match obs {
        ObserverMode::Static => (1.0 - 1.0 / r).max(0.0).sqrt(),
        ObserverMode::Orbiting => (1.0 - 1.5 / r).max(0.0).sqrt(),
        ObserverMode::FreeFall => (1.0 - 1.0 / r).max(0.0),
    }
}

/// Schwarzschild critical impact parameter in Rs units: 3√3 M = (3√3/2) Rs.
pub fn critical_impact_rs() -> f64 {
    3.0 * 3.0f64.sqrt() / 2.0
}

/// Equatorial circular photon-orbit radius in Rs units.
/// `r_ph = 2M [1 + cos((2/3) arccos(∓a/M))]`, with the upper sign for prograde orbits.
pub fn photon_orbit_rs(a: f64, prograde: bool) -> f64 {
    let a = a.clamp(0.0, 0.998);
    let arg = if prograde { -a } else { a };
    (1.0 + ((2.0 / 3.0) * arg.acos()).cos()) // in M units (2M factor / 2 for Rs is already below)
}

/// Circular equatorial orbit timing at radius `r_rs` (Rs units).
/// Returns `(coordinate period s, proper period s, dτ/dt)` for a prograde circular geodesic,
/// or `None` where no timelike circular orbit exists (e.g. inside the photon orbit).
pub fn circular_orbit_timing_rs(r_rs: f64, a: f64, log10_mass: f64) -> Option<(f64, f64, f64)> {
    let a = a.clamp(0.0, 0.998);
    let r = 2.0 * r_rs; // M units
    if !(r > 0.0) || !r.is_finite() {
        return None;
    }
    let omega = 1.0 / (r.powf(1.5) + a);
    // g(∂t + Ω∂φ, ∂t + Ω∂φ) on the Kerr equator (Boyer–Lindquist).
    let gv =
        -(1.0 - 2.0 / r) - 4.0 * a * omega / r + omega * omega * (r * r + a * a + 2.0 * a * a / r);
    if gv >= 0.0 {
        return None;
    }
    let u_t = 1.0 / (-gv).sqrt();
    let coord_m = 2.0 * std::f64::consts::PI / omega;
    let sec_per_m = M_TIME_PER_SOLAR_S * 10f64.powf(log10_mass);
    let coord_s = coord_m * sec_per_m;
    Some((coord_s, coord_s / u_t, 1.0 / u_t))
}

/// Coordinate period of an equatorial photon orbit in seconds.
pub fn photon_orbit_period_s(a: f64, prograde: bool, log10_mass: f64) -> f64 {
    let a = a.clamp(0.0, 0.998);
    let r_ph_m = 2.0 * photon_orbit_rs(a, prograde);
    let coord_m = 2.0 * std::f64::consts::PI * (r_ph_m.powf(1.5) + a);
    coord_m * M_TIME_PER_SOLAR_S * 10f64.powf(log10_mass)
}

/// Light-travel time across `distance_rs` Schwarzschild radii at the given mass.
pub fn light_travel_s(distance_rs: f64, log10_mass: f64) -> f64 {
    distance_rs * schwarzschild_km(log10_mass) / C_KM_S
}

/// Observer beta vector in the static frame, given camera position.
pub fn observer_beta(obs: ObserverMode, pos: [f64; 3]) -> [f64; 3] {
    let r = (pos[0] * pos[0] + pos[1] * pos[1] + pos[2] * pos[2]).sqrt();
    if r < 1e-9 {
        return [0.0; 3];
    }
    match obs {
        ObserverMode::Static => [0.0; 3],
        ObserverMode::Orbiting => {
            let b = (0.5 / (r - 1.0).max(0.3)).sqrt().min(0.9);
            let l = (pos[0] * pos[0] + pos[2] * pos[2]).sqrt().max(1e-9);
            [pos[2] / l * b, 0.0, -pos[0] / l * b]
        }
        ObserverMode::FreeFall => {
            let b = (1.0 / r).sqrt().min(0.98);
            [-pos[0] / r * b, -pos[1] / r * b, -pos[2] / r * b]
        }
    }
}

pub fn schwarzschild_km(log10_mass: f64) -> f64 {
    RS_KM_PER_MSUN * 10f64.powf(log10_mass)
}

pub fn isco_period_s(log10_mass: f64) -> f64 {
    ISCO_PERIOD_FACTOR * 10f64.powf(log10_mass)
}

pub fn hawking_temp_k(log10_mass: f64) -> f64 {
    HAWKING_FACTOR / 10f64.powf(log10_mass)
}

/// Tidal acceleration on a 2 m body at `dist` Rs, in g.
pub fn tidal_g(log10_mass: f64, dist: f64) -> f64 {
    let rs_km = schwarzschild_km(log10_mass);
    TIDAL_FACTOR * 2.0 / ((rs_km * 1000.0).powi(2) * dist.powi(3)) / G0
}

pub fn escape_velocity_fraction(dist: f64) -> f64 {
    (1.0 / dist).sqrt().min(1.0)
}

/// Format a number with 3 significant digits (fixed notation for ordinary values).
pub fn sig3(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let a = v.abs();
    if a >= 1000.0 {
        format!("{v:.0}")
    } else if a >= 100.0 {
        format!("{v:.0}")
    } else if a >= 10.0 {
        format!("{v:.1}")
    } else if a >= 1.0 {
        format!("{v:.2}")
    } else if a >= 0.1 {
        format!("{v:.3}")
    } else {
        format!("{v:.2e}")
    }
}

/// Distance formatter: km / million km / AU, 3 significant digits.
pub fn fmt_distance_km(km: f64) -> String {
    if km >= 1.5e7 {
        format!("{} AU", sig3(km / AU_KM))
    } else if km >= 1.0e6 {
        format!("{} million km", sig3(km / 1.0e6))
    } else {
        format!("{} km", sig3(km))
    }
}

/// Time formatter: ms / s / min / h / d.
pub fn fmt_time(s: f64) -> String {
    if !s.is_finite() {
        return format!("{s}");
    }
    if s < 1.0 {
        format!("{} ms", sig3(s * 1000.0))
    } else if s < 120.0 {
        format!("{s:.1} s")
    } else if s < 7200.0 {
        format!("{:.1} min", s / 60.0)
    } else if s < 172800.0 {
        format!("{:.2} h", s / 3600.0)
    } else {
        format!("{:.2} d", s / 86400.0)
    }
}

pub fn fmt_g(g: f64) -> String {
    if g < 1000.0 {
        format!("{g:.2} g")
    } else {
        format!("{g:.2e} g")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn test_isco_and_horizon() {
        assert!(close(isco_rs(0.0), 3.0, 1e-6), "isco(0)={}", isco_rs(0.0));
        assert!(close(horizon_rs(0.0), 1.0, 1e-6));
        assert!(
            close(isco_rs(0.998), 0.62, 0.02),
            "isco(0.998)={}",
            isco_rs(0.998)
        );
        assert!(close(horizon_rs(0.998), 0.53, 0.01));
    }

    #[test]
    fn test_sgra() {
        assert!(close(schwarzschild_km(6.63) / 1.26e7, 1.0, 0.02));
        assert!(close(isco_period_s(6.63) / 1940.0, 1.0, 0.02));
        assert!(close(hawking_temp_k(6.63) / 1.45e-14, 1.0, 0.02));
    }

    #[test]
    fn test_m87() {
        assert!(close(schwarzschild_km(9.81) / 1.9e10, 1.0, 0.03));
    }

    #[test]
    fn test_cygx1_tidal() {
        let g = tidal_g(1.32, 3.0);
        assert!(close(g / 1.8e5, 1.0, 0.05), "tidal={g}");
    }

    #[test]
    fn test_clock_rates() {
        assert!(close(
            clock_rate(ObserverMode::Static, 4.0),
            0.8660254,
            1e-3
        ));
        assert!(close(
            clock_rate(ObserverMode::Orbiting, 4.0),
            0.7905694,
            1e-3
        ));
        assert!(close(clock_rate(ObserverMode::FreeFall, 4.0), 0.75, 1e-3));
    }

    #[test]
    fn test_annotation_timing_helpers() {
        assert!(close(critical_impact_rs(), 2.598076211353316, 1e-12));
        assert!(close(photon_orbit_rs(0.0, true), 1.5, 1e-12));
        assert!(close(photon_orbit_rs(0.0, false), 1.5, 1e-12));
        assert!(photon_orbit_rs(0.998, true) < photon_orbit_rs(0.998, false));

        let (coord, proper, rate) = circular_orbit_timing_rs(3.0, 0.0, 0.0).unwrap();
        assert!(close(coord, 4.548e-4, 4.548e-4 * 0.01), "coord={coord}");
        assert!(close(rate, 0.70710678, 1e-6), "rate={rate}");
        assert!(proper < coord);
        assert!(circular_orbit_timing_rs(1.5, 0.0, 0.0).is_none());
        assert!(light_travel_s(14.0, 6.63) > 500.0);
    }

    #[test]
    fn test_formatters() {
        assert_eq!(fmt_distance_km(950.0), "950 km");
        assert_eq!(fmt_distance_km(1.26e7), "12.6 million km");
        assert_eq!(fmt_distance_km(1.9e10), "127 AU");
        assert_eq!(fmt_time(0.5), "500 ms");
        assert_eq!(fmt_time(32.3), "32.3 s");
        assert_eq!(fmt_time(1940.0), "32.3 min");
        assert_eq!(fmt_time(7200.0), "2.00 h");
        assert_eq!(fmt_time(172800.0), "2.00 d");
    }
}
