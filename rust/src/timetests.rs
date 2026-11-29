//! T11 time-domain checks on the f64 reference (deterministic flares, shear, orbital period, echo, light travel).
use crate::checks::Check;
use crate::kerr::*;
use crate::scene::*;

fn fmt(v: f64) -> String {
    format!("{v:.6e}")
}

fn quiet_scene() -> Scene {
    let mut sc = Scene::default_scene();
    sc.sigma = 0.0;
    sc.flares = vec![];
    sc.spot = None;
    sc.sky_mode = 2;
    sc
}

pub fn lightcurve(base: &Scene, ts: &[f64]) -> Vec<[f64; 4]> {
    ts.iter()
        .map(|&t| {
            let mut sc = base.clone();
            sc.t_sim = t;
            let img = render(&sc);
            let mut l = [0.0; 4];
            for p in &img.px {
                for k in 0..4 {
                    l[k] += p.lum[k];
                }
            }
            l
        })
        .collect()
}

/// local maxima (parabolic interpolation) above `frac` of the series maximum
fn peaks(t: &[f64], y: &[f64], frac: f64) -> Vec<f64> {
    let ymax = y.iter().cloned().fold(f64::MIN, f64::max);
    let ymin = y.iter().cloned().fold(f64::MAX, f64::min);
    let thr = ymin + frac * (ymax - ymin);
    let mut out = Vec::new();
    for i in 1..y.len() - 1 {
        if y[i] > y[i - 1] && y[i] >= y[i + 1] && y[i] > thr {
            let (a, b, c) = (y[i - 1], y[i], y[i + 1]);
            let d = a - 2.0 * b + c;
            let off = if d.abs() > 1e-300 {
                0.5 * (a - c) / d
            } else {
                0.0
            };
            out.push(t[i] + off * (t[i + 1] - t[i]));
        }
    }
    out
}

pub fn t11a_determinism() -> Check {
    let s1 = flare_schedule(7, 0.6, 3.0, 3.0, 400.0);
    let s2 = flare_schedule(7, 0.6, 3.0, 3.0, 400.0);
    let s3 = flare_schedule(8, 0.6, 3.0, 3.0, 400.0);
    let same_sched = s1.len() == s2.len()
        && s1.iter().zip(&s2).all(|(a, b)| {
            a.r0.to_bits() == b.r0.to_bits()
                && a.t0.to_bits() == b.t0.to_bits()
                && a.amp.to_bits() == b.amp.to_bits()
        });
    let differs = s1.len() != s3.len() || s1.iter().zip(&s3).any(|(a, b)| a.r0 != b.r0);
    let mut sc = Scene::default_scene();
    sc.w = 24;
    sc.h = 14;
    sc.t_sim = 30.0;
    sc.flares = active_flares(&s1, 30.0);
    let i1 = render(&sc);
    let i2 = render(&sc);
    let bitwise = i1
        .px
        .iter()
        .zip(&i2.px)
        .all(|(a, b)| (0..3).all(|k| a.rgb[k].to_bits() == b.rgb[k].to_bits()));
    Check {
        name: "T11a_determinism",
        pass: same_sched && differs && bitwise && !s1.is_empty(),
        measured: format!(
            "events={} same_seed_identical={} other_seed_differs={} image_bitwise_identical={}",
            s1.len(),
            same_sched,
            differs,
            bitwise
        ),
        expected: "all true".into(),
        tolerance: "exact".into(),
    }
}

/// circular standard deviation (radians) of the intensity-weighted azimuth about the image centre
fn azimuth_spread(d: &[f64], w: usize, h: usize) -> f64 {
    let (mut sc, mut ss, mut sw) = (0.0, 0.0, 0.0);
    for j in 0..h {
        for i in 0..w {
            let x = i as f64 + 0.5 - 0.5 * w as f64;
            let y = 0.5 * h as f64 - j as f64 - 0.5;
            let v = d[j * w + i].max(0.0);
            let phi = y.atan2(x);
            sc += v * phi.cos();
            ss += v * phi.sin();
            sw += v;
        }
    }
    let rbar = ((sc * sc + ss * ss).sqrt() / sw.max(1e-300)).min(1.0 - 1e-12);
    (-2.0 * rbar.ln()).sqrt()
}

pub fn t11b_shear() -> Check {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 0.0;
    sc.w = 80;
    sc.h = 80;
    sc.focal = 2.0;
    sc.steps = 1500;
    let fl = Flare {
        r0: 6.0,
        phi0: 0.0,
        t0: 0.0,
        tau_r: 5.0,
        tau_d: 400.0,
        sig_r: 0.6,
        sig_phi: 0.1,
        amp: 4.0 / env_max(5.0, 400.0),
    };
    let mut spreads = Vec::new();
    for &t in &[50.0f64, 85.0] {
        // observer times; emission-epoch ages are about 5 and 40 (light travel ~ 45 M)
        let mut base = sc.clone();
        base.t_sim = t;
        let mut withf = base.clone();
        withf.flares = vec![fl.clone()];
        let ia = render(&base);
        let ib = render(&withf);
        let d: Vec<f64> = ib
            .px
            .iter()
            .zip(&ia.px)
            .map(|(b, a)| b.lum[0] - a.lum[0])
            .collect();
        spreads.push(azimuth_spread(&d, sc.w, sc.h));
    }
    let ratio = spreads[1] / spreads[0];
    Check {
        name: "T11b_shear",
        pass: ratio >= 1.5,
        measured: format!(
            "azimuthal_spread(age~5)={:.4} rad  azimuthal_spread(age~40)={:.4} rad  ratio={:.3}",
            spreads[0], spreads[1], ratio
        ),
        expected: "ratio >= 1.5".into(),
        tolerance: "1.5".into(),
    }
}

pub fn t11c_period() -> Check {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 87.0;
    sc.w = 96;
    sc.h = 54;
    sc.focal = 2.0;
    sc.steps = 1200;
    sc.spot = Some([6.0, 0.0, 1.0, 20.0]); // sigma_r = 1 M so the spot spans several pixels (a 0.5 M spot aliased with the pixel grid)
    sc.br = 0.2; // keep the quiet disk dim so the spot dominates the modulation
    let ts: Vec<f64> = (0..200).map(|i| 3.0 * i as f64).collect();
    let lc = lightcurve(&sc, &ts);
    let y: Vec<f64> = lc.iter().map(|l| l[1]).collect();
    let pk = peaks(&ts, &y, 0.5);
    let want = 2.0 * std::f64::consts::PI * (6.0f64.powf(1.5) + 0.6);
    let (period, n) = if pk.len() >= 3 {
        ((pk[pk.len() - 1] - pk[0]) / (pk.len() - 1) as f64, pk.len())
    } else {
        (f64::NAN, pk.len())
    };
    Check {
        name: "T11c_orbital_period",
        pass: pk.len() >= 4 && ((period - want) / want).abs() < 0.05,
        measured: format!("peaks={} measured_period={:.3} M", n, period),
        expected: format!("{:.3} M (2 pi (6^1.5 + a), a=0.6)", want),
        tolerance: "5%".into(),
    }
}

pub fn t11d_echo() -> Check {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 0.0;
    sc.w = 48;
    sc.h = 48;
    sc.focal = 2.0;
    sc.steps = 3500;
    sc.eps = 0.03;
    let fl = Flare {
        r0: 6.0,
        phi0: 0.0,
        t0: 0.0,
        tau_r: 3.0,
        tau_d: 20.0,
        sig_r: 0.7,
        sig_phi: 0.12,
        amp: 30.0 / env_max(3.0, 20.0),
    };
    sc.flares = vec![fl];
    sc.br = 0.05;
    let ts: Vec<f64> = (0..60).map(|i| 30.0 + 2.0 * i as f64).collect();
    let lc = lightcurve(&sc, &ts);
    let n0: Vec<f64> = lc.iter().map(|l| l[1]).collect();
    let n1: Vec<f64> = lc.iter().map(|l| l[2] + l[3]).collect();
    let p0 = peaks(&ts, &n0, 0.5);
    let p1 = peaks(&ts, &n1, 0.5);
    let (d, ok) = if !p0.is_empty() && !p1.is_empty() {
        (p1[0] - p0[0], true)
    } else {
        (f64::NAN, false)
    };
    let amp_ratio =
        n1.iter().cloned().fold(f64::MIN, f64::max) / n0.iter().cloned().fold(f64::MIN, f64::max);
    Check { name: "T11d_echo", pass: ok && d > 8.0 && d < 60.0 && amp_ratio < 1.0,
        measured: format!("peak_n0_at={:.2} M  peak_n1+_at={:.2} M  delay={:.2} M  amplitude_ratio(n>=1 / n=0)={:.4}", p0.first().unwrap_or(&f64::NAN), p1.first().unwrap_or(&f64::NAN), d, amp_ratio),
        expected: "8 M < delay < 60 M, secondary weaker than primary".into(), tolerance: "8..60 M".into() }
}

pub fn t11e_light_travel() -> Check {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 87.0;
    sc.w = 96;
    sc.h = 54;
    sc.focal = 2.0;
    sc.steps = 1200;
    let img = render(&sc);
    // first equatorial hit near r ~ 10 M: split into the camera side (y < 0 in Kerr coords: camera at -Y) and the far side
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for p in &img.px {
        if p.orders == 0 || p.captured {
            continue;
        }
        let r = (p.hit0[0] * p.hit0[0] + p.hit0[1] * p.hit0[1]).sqrt();
        if r < 8.0 || r > 12.0 {
            continue;
        }
        if p.hit0[1] < -4.0 {
            near.push(p.hit0[2]);
        } else if p.hit0[1] > 4.0 {
            far.push(p.hit0[2]);
        }
    }
    let mean = |v: &Vec<f64>| {
        if v.is_empty() {
            f64::NAN
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let (mn, mf) = (mean(&near), mean(&far));
    // t_ray is negative (backward in time): the far side is farther from the camera, so its t_ray is MORE negative
    Check { name: "T11e_light_travel_time", pass: near.len() > 3 && far.len() > 3 && mf < mn,
        measured: format!("near-side mean t_ray={:.2} M (n={})  far-side mean t_ray={:.2} M (n={})  extra delay far-near={:.2} M", mn, near.len(), mf, far.len(), mn - mf),
        expected: "far side emitted earlier (more negative t_ray) by about the extra path length".into(), tolerance: "sign".into() }
}

pub fn run_time_checks() -> i32 {
    let cs = vec![
        t11a_determinism(),
        t11b_shear(),
        t11c_period(),
        t11d_echo(),
        t11e_light_travel(),
    ];
    let mut fails = 0;
    for c in &cs {
        println!(
            "CHECK {} {} {} {} {}",
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.measured,
            c.expected,
            c.tolerance
        );
        if !c.pass {
            fails += 1;
        }
    }
    fails
}

pub fn dump_echo_curve() {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 0.0;
    sc.w = 48;
    sc.h = 48;
    sc.focal = 2.0;
    sc.steps = 3500;
    sc.eps = 0.03;
    sc.flares = vec![Flare {
        r0: 6.0,
        phi0: 0.0,
        t0: 0.0,
        tau_r: 3.0,
        tau_d: 20.0,
        sig_r: 0.7,
        sig_phi: 0.12,
        amp: 30.0 / env_max(3.0, 20.0),
    }];
    sc.br = 0.05;
    let ts: Vec<f64> = (0..60).map(|i| 30.0 + 2.0 * i as f64).collect();
    for (t, l) in ts.iter().zip(&lightcurve(&sc, &ts)) {
        println!("{},{},{},{},{}", t, l[0], l[1], l[2], l[3]);
    }
}

pub fn dump_period_curve() {
    let mut sc = quiet_scene();
    sc.a = 0.6;
    sc.theta_deg = 87.0;
    sc.w = 96;
    sc.h = 54;
    sc.focal = 2.0;
    sc.steps = 1200;
    sc.spot = Some([6.0, 0.0, 1.0, 20.0]);
    sc.br = 0.2;
    let ts: Vec<f64> = (0..200).map(|i| 3.0 * i as f64).collect();
    let lc = lightcurve(&sc, &ts);
    for (t, l) in ts.iter().zip(&lc) {
        println!("{},{},{},{},{}", t, l[0], l[1], l[2], l[3]);
    }
}
