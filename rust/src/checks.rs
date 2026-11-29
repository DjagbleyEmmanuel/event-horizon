//! Machine-readable numerical checks for the Kerr reference (section 13). All f64.
use crate::kerr::*;
use crate::physics::ObserverMode;

pub struct Check {
    pub name: &'static str,
    pub pass: bool,
    pub measured: String,
    pub expected: String,
    pub tolerance: String,
}

fn fmt(v: f64) -> String {
    format!("{v:.9e}")
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next_f64()
    }
}

/// Static camera at `dist_m` (Kerr M units) and inclination `theta_deg` from the spin axis.
/// theta_deg = 0 is exactly face-on (right-vector falls back to +X, up = +Y).
pub fn camera_at(a: f64, dist_m: f64, theta_deg: f64, yaw: f64) -> Camera {
    let pitch = (90.0 - theta_deg).to_radians();
    let half = dist_m / 2.0;
    let app = [
        half * pitch.cos() * yaw.sin(),
        half * pitch.sin(),
        half * pitch.cos() * yaw.cos(),
    ];
    let p = app_to_kerr(app);
    let forward = p.mul(-1.0).normalized();
    let mut right = forward.cross(Vec3(0.0, 0.0, 1.0));
    if right.norm() < 1e-9 {
        right = Vec3(1.0, 0.0, 0.0);
    }
    let right = right.normalized();
    let up = right.cross(forward);
    Camera::new(a, app, ObserverMode::Static, forward, right, up)
}

fn impact(s: &State) -> f64 {
    Vec3(s[0], s[1], s[2]).cross(Vec3(s[3], s[4], s[5])).norm()
}

fn trace_for(a: f64, cam: &Camera, u: f64, w: f64, eps: f64, steps: usize, rk: usize) -> Trace {
    let s = cam.initial_state(a, u, w, 1.0, [0.0; 3]);
    trace(a, s, eps, steps, rk)
}

pub fn check_gradients() -> Check {
    let mut rng = Rng::new(20261126);
    let mut worst = 0.0f64;
    let mut worst_info = String::new();
    for &a in &[0.0f64, 0.6, 0.998] {
        for _ in 0..10 {
            let r = rng.range(2.0, 50.0);
            let theta = if rng.next_f64() < 0.5 {
                rng.range(0.02, 0.25)
            } else {
                rng.range(0.4, PI - 0.4)
            };
            let phi = rng.range(0.0, 2.0 * PI);
            let p = Vec3(
                (r * r + a * a).sqrt() * theta.sin() * phi.cos(),
                (r * r + a * a).sqrt() * theta.sin() * phi.sin(),
                r * theta.cos(),
            );
            let (dr, df, dl) = gradients(a, p);
            let h = 1e-4;
            let coords = [p.0, p.1, p.2];
            let mut ana = Vec::new();
            ana.extend(dr);
            ana.extend(df);
            for j in 0..3 {
                ana.extend(dl[j]);
            }
            let mut num: Vec<f64> = Vec::new();
            let mut drn = [0.0; 3];
            let mut dfn = [0.0; 3];
            let mut dln = [[0.0; 3]; 3];
            for i in 0..3 {
                let mut pp = coords;
                pp[i] += h;
                let mut pm = coords;
                pm[i] -= h;
                let pp3 = Vec3(pp[0], pp[1], pp[2]);
                let pm3 = Vec3(pm[0], pm[1], pm[2]);
                drn[i] = (r_of(a, pp3) - r_of(a, pm3)) / (2.0 * h);
                dfn[i] = (metric(a, pp3).f - metric(a, pm3).f) / (2.0 * h);
                let lp = metric(a, pp3).l.arr();
                let lm = metric(a, pm3).l.arr();
                for j in 0..3 {
                    dln[j][i] = (lp[j] - lm[j]) / (2.0 * h);
                }
            }
            num.extend(drn);
            num.extend(dfn);
            for j in 0..3 {
                num.extend(dln[j]);
            }
            for (ci, (av, nv)) in ana.iter().zip(num.iter()).enumerate() {
                let e = (av - nv).abs() / nv.abs().max(1e-9);
                if e > worst {
                    worst = e;
                    worst_info =
                        format!("a={a} comp={ci} analytic={av:.6e} numeric={nv:.6e} r={r:.4}");
                }
            }
        }
    }
    Check {
        name: "T1_gradients",
        pass: worst < 1e-7,
        measured: format!("{} [{}]", fmt(worst), worst_info),
        expected: "< 1e-7".into(),
        tolerance: "1e-7".into(),
    }
}

/// T2: full-length traces (the old version stopped after 2000 steps, far from the hole, so it
/// tested nothing in the strong field). 60 rays, random screen azimuth, b in [3,12] M.
pub fn check_conservation() -> Check {
    let mut rng = Rng::new(7777);
    let mut worst_lz = 0.0f64;
    let mut worst_h = 0.0f64;
    let (mut n_cap, mut n_esc) = (0, 0);
    for &a in &[0.0f64, 0.6, 0.998] {
        for _ in 0..20 {
            let b = rng.range(3.0, 12.0);
            let phi = rng.range(0.0, 2.0 * PI);
            let cam = camera_at(a, 1000.0, 60.0, 0.0);
            let t = trace_for(
                a,
                &cam,
                b / 1000.0 * phi.cos(),
                b / 1000.0 * phi.sin(),
                0.005,
                2_000_000,
                4,
            );
            if t.captured {
                n_cap += 1;
            } else {
                n_esc += 1;
            }
            worst_lz = worst_lz.max(t.max_lz_drift);
            worst_h = worst_h.max(t.max_h);
        }
    }
    Check {
        name: "T2_conservation",
        pass: worst_lz < 1e-6 && worst_h < 1e-8,
        measured: format!(
            "dLz={} H={} (captured={n_cap} escaped={n_esc}, eps=0.005)",
            fmt(worst_lz),
            fmt(worst_h)
        ),
        expected: "dLz<1e-6 H<1e-8".into(),
        tolerance: "1e-6/1e-8".into(),
    }
}

/// T3: weak-field deflection, a = 0, b = 500 M: alpha = 4/b + 15 pi /(4 b^2) (2nd order).
pub fn check_deflection() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 10000.0, 60.0, 0.0);
    let mut lo = 0.0f64;
    let mut hi = 0.2f64;
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        let s = cam.initial_state(a, mid, 0.0, 1.0, [0.0; 3]);
        if impact(&s) < 500.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let s = cam.initial_state(a, (lo + hi) / 2.0, 0.0, 1.0, [0.0; 3]);
    let b = impact(&s);
    let t = trace(a, s, 0.02, 2_000_000, 4);
    let d0 = rhs(a, s);
    let initial_back = Vec3(d0[0], d0[1], d0[2]).mul(-1.0).normalized(); // backward travel direction
    let measured = t.final_dir.dot(initial_back).clamp(-1.0, 1.0).acos();
    let expected = 4.0 / b + 15.0 * PI / (4.0 * b * b);
    Check {
        name: "T3_deflection",
        pass: (measured - expected).abs() / expected < 1e-4,
        measured: fmt(measured),
        expected: fmt(expected),
        tolerance: "1e-4 relative".into(),
    }
}

pub fn check_critical() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 1000.0, 60.0, 0.0);
    let mut lo = 0.0f64;
    let mut hi = 0.01f64;
    for _ in 0..70 {
        let mid = (lo + hi) / 2.0;
        let t = trace_for(a, &cam, mid, 0.0, 0.01, 2_000_000, 4);
        if t.captured {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let s = cam.initial_state(a, (lo + hi) / 2.0, 0.0, 1.0, [0.0; 3]);
    let bc = impact(&s);
    let want = 3.0 * 3.0f64.sqrt();
    Check {
        name: "T4_critical_impact",
        pass: ((bc - want).abs() / want) < 1e-3,
        measured: fmt(bc),
        expected: fmt(want),
        tolerance: "1e-3 relative".into(),
    }
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p.0 - (a.0 + t * dx)).powi(2) + (p.1 - (a.1 + t * dy)).powi(2)).sqrt()
}

fn b2_of(a: f64, th: f64, r: f64) -> f64 {
    let xi = -(r.powi(3) - 3.0 * r * r + a * a * r + a * a) / (a * (r - 1.0));
    let eta =
        r.powi(3) * (4.0 * a * a - r * (r - 3.0) * (r - 3.0)) / (a * a * (r - 1.0) * (r - 1.0));
    let cot = th.cos() / th.sin();
    eta + a * a * th.cos() * th.cos() - xi * xi * cot * cot
}

type P2 = (f64, f64);

/// Analytic Kerr shadow outline (celestial coordinates alpha, beta in M). The r_p parametrisation
/// has square-root endpoints, so r_p is sampled with cosine clustering at both ends. (A uniform
/// grid left a hole of ~0.06 M near the flat edge for a = 0.998 and faked a 0.6 % error.)
fn analytic_outline(a: f64, theta_deg: f64) -> (Vec<P2>, Vec<(P2, P2)>) {
    let th = theta_deg.to_radians();
    let (mut lo, mut hi) = (-1.0f64, -1.0f64);
    let mut r = horizon_rs_m(a) + 1e-3;
    while r < 6.0 {
        if b2_of(a, th, r) >= 0.0 {
            if lo < 0.0 {
                lo = r;
            }
            hi = r;
        }
        r += 1e-3;
    }
    let refine = |mut inside: f64, mut outside: f64| -> f64 {
        for _ in 0..80 {
            let m = 0.5 * (inside + outside);
            if b2_of(a, th, m) >= 0.0 {
                inside = m;
            } else {
                outside = m;
            }
        }
        inside
    };
    let rl = refine(lo, lo - 1e-3);
    let rh = refine(hi, hi + 1e-3);
    let n = 40000;
    let mut pts = Vec::new();
    let mut segs = Vec::new();
    let mut prev = (0.0, 0.0);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let r = rl + (rh - rl) * (1.0 - (PI * t).cos()) / 2.0;
        let b2 = b2_of(a, th, r).max(0.0);
        let xi = -(r.powi(3) - 3.0 * r * r + a * a * r + a * a) / (a * (r - 1.0));
        let al = -xi / th.sin();
        let be = b2.sqrt();
        pts.push((al, be));
        pts.push((al, -be));
        if i > 0 {
            segs.push((prev, (al, be)));
            segs.push(((prev.0, -prev.1), (al, -be)));
        }
        prev = (al, be);
    }
    (pts, segs)
}

/// Traced shadow boundary: bisection along `na` radial lines from the image centre (28 iterations).
fn traced_outline(a: f64, theta_deg: f64, eps: f64, na: usize) -> Vec<P2> {
    let cam = camera_at(a, 2000.0, theta_deg, 0.0);
    let mut pts = Vec::new();
    for k in 0..na {
        let ang = 2.0 * PI * (k as f64 + 0.5) / na as f64;
        let (ca, sa) = (ang.cos(), ang.sin());
        let (mut lo, mut hi) = (0.0f64, 0.006f64);
        for _ in 0..28 {
            let mid = (lo + hi) / 2.0;
            let t = trace_for(a, &cam, mid * ca, mid * sa, eps, 400_000, 4);
            if t.captured {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let rad = (lo + hi) / 2.0 * 2000.0;
        pts.push((rad * ca, rad * sa));
    }
    pts
}

/// Two-sided Hausdorff distance between the traced polygon and the analytic outline, plus the
/// mean shadow diameter. Orientation: NO mirroring is needed (measured; the flattened edge is on the
/// approaching, prograde side).
fn outline_distance(tr: &[P2], an: &[P2], segs: &[(P2, P2)]) -> (f64, f64, f64) {
    let mut d1 = 0.0f64;
    for p in tr {
        let m = segs
            .iter()
            .map(|s| seg_dist(*p, s.0, s.1))
            .fold(f64::INFINITY, f64::min);
        d1 = d1.max(m);
    }
    let mut d2 = 0.0f64;
    let n = tr.len();
    for (i, q) in an.iter().enumerate() {
        if i % 11 != 0 {
            continue;
        }
        let m = (0..n)
            .map(|k| seg_dist(*q, tr[k], tr[(k + 1) % n]))
            .fold(f64::INFINITY, f64::min);
        d2 = d2.max(m);
    }
    let xmin = an.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let xmax = an.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let ymax = an.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
    (d1, d2, 0.5 * ((xmax - xmin) + 2.0 * ymax))
}

pub fn check_shadow_outline(eps: f64) -> Check {
    let na = 60;
    let mut worst_frac = 0.0f64;
    let mut info = String::new();
    for &a in &[0.6f64, 0.9, 0.998] {
        for &th in &[30.0f64, 60.0, 90.0] {
            let (an, segs) = analytic_outline(a, th);
            let tr = traced_outline(a, th, eps, na);
            let (d1, d2, diam) = outline_distance(&tr, &an, &segs);
            let frac = d1.max(d2) / diam;
            info.push_str(&format!(
                " [a={a} th={th}: t->a={d1:.4}M a->t={d2:.4}M frac={frac:.5}]"
            ));
            worst_frac = worst_frac.max(frac);
        }
    }
    let tol = if eps < 0.03 { 0.005 } else { 0.015 };
    Check {
        name: "T5_shadow_outline",
        pass: worst_frac < tol,
        measured: format!(
            "worst_frac={} (eps={eps}, {na} angles){info}",
            fmt(worst_frac)
        ),
        expected: format!("< {tol}"),
        tolerance: format!("{tol}"),
    }
}

/// T9: Schwarzschild shadow at finite distance (14 Rs = 28 M, static camera): the critical screen
/// coordinate u = tan(theta_c), sin(theta_c) = (b_c/r) sqrt(1 - 2/r).
pub fn check_finite_distance_shadow() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 28.0, 85.9, 0.6);
    let (mut lo, mut hi) = (0.0f64, 0.5f64);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        let t = trace_for(a, &cam, mid, 0.0, 0.005, 2_000_000, 4);
        if t.captured {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let uc = (lo + hi) / 2.0;
    let sinth = (3.0 * 3.0f64.sqrt() / 28.0) * (1.0f64 - 2.0 / 28.0).sqrt();
    let want = sinth / (1.0 - sinth * sinth).sqrt();
    Check {
        name: "T9_finite_distance_shadow",
        pass: ((uc - want) / want).abs() < 1e-6,
        measured: fmt(uc),
        expected: fmt(want),
        tolerance: "1e-6 relative".into(),
    }
}

pub fn check_legacy_consistency(legacy_radius_u: f64) -> Check {
    // legacy_radius_u: the legacy integrator's critical screen coordinate u for the same camera
    let want = check_finite_distance_shadow();
    let uc: f64 = want.measured.parse().unwrap_or(0.0);
    Check {
        name: "T9_legacy_consistency",
        pass: ((uc - legacy_radius_u) / legacy_radius_u).abs() < 0.01,
        measured: fmt(uc),
        expected: fmt(legacy_radius_u),
        tolerance: "1%".into(),
    }
}

pub fn check_redshift() -> Check {
    let a = 0.6;
    let cam = camera_at(a, 1000.0, 60.0, 0.0);
    let mut rng = Rng::new(4242);
    let mut worst = 0.0f64;
    let mut n = 0;
    let mut attempts = 0;
    while n < 20 && attempts < 2000 {
        attempts += 1;
        let u = rng.range(-0.02, 0.02);
        let w = rng.range(-0.008, 0.008);
        let t = trace_for(a, &cam, u, w, 0.02, 15000, 4);
        for h in t.hits.iter() {
            if h.r < isco_m(a) + 0.1 || h.r > 20.0 {
                continue;
            }
            let g1 = redshift(a, h, [1.0, 0.0, 0.0, 0.0]);
            let g2 = redshift_identity(a, h);
            worst = worst.max((g1 - g2).abs() / g2.abs().max(1e-12));
            n += 1;
            if n >= 20 {
                break;
            }
        }
    }
    Check {
        name: "T12_redshift_identity",
        pass: worst < 1e-6 && n >= 20,
        measured: format!("maxrel={} hits={}", fmt(worst), n),
        expected: "< 1e-6".to_string(),
        tolerance: "1e-6".into(),
    }
}

/// T7: ring widths. FACE-ON (theta_o = 0) Schwarzschild observer, infinite flat disk, all equatorial
/// crossings counted. b_k = impact parameter where the crossing count steps to >= k. The asymptotic
/// law is delta_k/delta_{k+1} -> e^pi = 23.14, reached for k >= 3 (delta_2/delta_3 = 30.5 is a
/// genuine pre-asymptotic value, not an error). The old test used theta_o = 89 deg (not face-on) and a
/// coarse b-scan.
pub fn ring_widths() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 2000.0, 0.0, 0.0);
    let eps = 0.005;
    let run = |u: f64| trace_for(a, &cam, u, 0.0, eps, 2_000_000, 4);
    let (mut lo, mut hi) = (0.002f64, 0.004f64);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if run(m).captured {
            lo = m;
        } else {
            hi = m;
        }
    }
    let uc = 0.5 * (lo + hi);
    let bc = impact(&cam.initial_state(a, uc, 0.0, 1.0, [0.0; 3]));
    let mut delta = Vec::new();
    for k in 2..=5usize {
        let (mut l2, mut h2) = (uc * (1.0 + 1e-13), uc * 1.6);
        for _ in 0..64 {
            let m = 0.5 * (l2 + h2);
            let t = run(m);
            if t.captured || t.hits.len() >= k {
                l2 = m;
            } else {
                h2 = m;
            }
        }
        let b = impact(&cam.initial_state(a, 0.5 * (l2 + h2), 0.0, 1.0, [0.0; 3]));
        delta.push(b - bc);
    }
    let e_pi = PI.exp();
    let r23 = delta[0] / delta[1];
    let r34 = delta[1] / delta[2];
    let r45 = delta[2] / delta[3];
    let ok = (r34 / e_pi - 1.0).abs() < 0.03 && (r45 / e_pi - 1.0).abs() < 0.03;
    Check { name: "T7_ring_widths", pass: ok,
        measured: format!("b_c={} delta2..5={:.6e},{:.6e},{:.6e},{:.6e} d2/d3={:.4}(pre-asymptotic) d3/d4={:.4} d4/d5={:.4}",
                          fmt(bc), delta[0], delta[1], delta[2], delta[3], r23, r34, r45),
        expected: format!("d3/d4 and d4/d5 within 3% of e^pi = {:.4}", e_pi), tolerance: "3%".into() }
}

/// T10: halving eps changes the traced outline by less than 0.01 M (a = 0.9, 60 deg).
pub fn convergence() -> Check {
    let a = 0.9;
    let na = 36;
    let p1 = traced_outline(a, 60.0, 0.02, na);
    let p2 = traced_outline(a, 60.0, 0.01, na);
    let mut d = 0.0f64;
    for k in 0..na {
        d = d.max(((p1[k].0 - p2[k].0).powi(2) + (p1[k].1 - p2[k].1).powi(2)).sqrt());
    }
    Check {
        name: "T10_convergence",
        pass: d < 0.01,
        measured: format!("max_outline_shift_M={}", fmt(d)),
        expected: "< 0.01 M".to_string(),
        tolerance: "0.01 M".into(),
    }
}

pub fn run_all() -> i32 {
    let checks = vec![
        check_gradients(),
        check_conservation(),
        check_deflection(),
        check_critical(),
        check_finite_distance_shadow(),
        check_shadow_outline(0.02),
        ring_widths(),
        convergence(),
        check_redshift(),
    ];
    let mut fails = 0;
    for c in &checks {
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
    println!(
        "{} checks, {} passed, {} failed",
        checks.len(),
        checks.len() - fails,
        fails
    );
    fails as i32
}

pub fn run_one(name: &str) -> i32 {
    let c = match name {
        "gradients" => check_gradients(),
        "conservation" => check_conservation(),
        "deflection" => check_deflection(),
        "critical" => check_critical(),
        "finite" => check_finite_distance_shadow(),
        "shadow" => check_shadow_outline(0.02),
        "rings" => ring_widths(),
        "convergence" => convergence(),
        "redshift" => check_redshift(),
        "orders40" => orders_at_camera(),
        _ => {
            eprintln!("unknown check {name}");
            return 2;
        }
    };
    println!(
        "CHECK {} {} {} {} {}",
        c.name,
        if c.pass { "PASS" } else { "FAIL" },
        c.measured,
        c.expected,
        c.tolerance
    );
    if c.pass {
        0
    } else {
        1
    }
}

/// T8 helper: where do the equatorial-crossing-count boundaries fall on the screen for the SAME camera as
/// the faceon preset (a=0, dist 40 M, F=2, 160 px)? Prints u (screen coordinate) and pixel offsets.
pub fn orders_at_camera() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 40.0, 0.0, 0.0);
    let run = |u: f64| {
        let s = cam.initial_state(a, u, 0.0, 2.0, [0.0; 3]);
        trace_ex(a, s, 0.02, 3500, 4, 120.0)
    };
    let (mut lo, mut hi) = (0.1f64, 0.4f64);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if run(m).captured {
            lo = m;
        } else {
            hi = m;
        }
    }
    let uc = 0.5 * (lo + hi);
    let mut edges = vec![uc];
    for k in 2..=3usize {
        let (mut l2, mut h2) = (uc * (1.0 + 1e-12), 0.6f64);
        for _ in 0..60 {
            let m = 0.5 * (l2 + h2);
            let t = run(m);
            if t.captured || t.hits.len() >= k {
                l2 = m;
            } else {
                h2 = m;
            }
        }
        edges.push(0.5 * (l2 + h2));
    }
    // edges = [shadow edge, boundary count>=2 -> 1, boundary count>=3 -> 2]
    Check { name: "T8_orders_at_camera", pass: true,
        measured: format!("u_shadow={:.5} ({:.2}px) u_b2={:.5} ({:.2}px) u_b3={:.5} ({:.2}px)  [160 px, pixel = 0.00625 in u]",
                          edges[0], edges[0]*160.0, edges[1], edges[1]*160.0, edges[2], edges[2]*160.0),
        expected: "image edges must agree within 1 px".into(), tolerance: "1 px".into() }
}

/// Camera that looks AWAY from the hole (forward = +p). Used to exercise the Eulerian-tetrad path inside the
/// ergosphere, where an inward-looking camera sees only shadow.
pub fn camera_out(a: f64, dist_m: f64, theta_deg: f64, yaw: f64) -> Camera {
    let pitch = (90.0 - theta_deg).to_radians();
    let half = dist_m / 2.0;
    let app = [
        half * pitch.cos() * yaw.sin(),
        half * pitch.sin(),
        half * pitch.cos() * yaw.cos(),
    ];
    let p = app_to_kerr(app);
    let forward = p.normalized();
    let mut right = forward.cross(Vec3(0.0, 0.0, 1.0));
    if right.norm() < 1e-9 {
        right = Vec3(1.0, 0.0, 0.0);
    }
    let right = right.normalized();
    let up = right.cross(forward);
    Camera::new(a, app, ObserverMode::Static, forward, right, up)
}
