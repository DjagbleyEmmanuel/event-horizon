//! Machine-readable numerical checks for the Kerr reference (section 13).
use crate::kerr::*;
use crate::physics::ObserverMode;

pub struct Check {
    pub name: &'static str,
    pub pass: bool,
    pub measured: String,
    pub expected: String,
    pub tolerance: String,
}

fn fmt(v: f64) -> String { format!("{v:.9e}") }

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self { Self(seed) }
    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn range(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next_f64() }
}

fn camera_at(a: f64, dist_m: f64, theta_deg: f64, yaw: f64) -> Camera {
    let pitch = (90.0 - theta_deg).to_radians();
    let half = dist_m / 2.0;
    let app = [half * pitch.cos() * yaw.sin(), half * pitch.sin(), half * pitch.cos() * yaw.cos()];
    let p = app_to_kerr(app);
    let forward = p.mul(-1.0).normalized();
    let mut right = forward.cross(Vec3(0.0, 0.0, 1.0));
    if right.norm() < 1e-9 { right = Vec3(1.0, 0.0, 0.0); }
    let right = right.normalized();
    let up = right.cross(forward);
    Camera::new(a, app, ObserverMode::Static, forward, right, up)
}

fn impact(s: &State) -> f64 {
    Vec3(s[0], s[1], s[2]).cross(Vec3(s[3], s[4], s[5])).norm()
}

fn trace_for(a: f64, cam: &Camera, u: f64, w: f64, eps: f64, steps: usize, rk: usize) -> Trace {
    let f = 1.0f64; // wide camera: u ~ impact / distance
    let s = cam.initial_state(a, u, w, f, [0.0; 3]);
    trace(a, s, eps, steps, rk)
}

pub fn check_gradients() -> Check {
    let mut rng = Rng(20261126);
    let mut worst = 0.0f64;
    let mut worst_info = String::new();
    for &a in &[0.0f64, 0.6, 0.998] {
        for _ in 0..10 {
            let r = rng.range(2.0, 50.0);
            let theta = if rng.next_f64() < 0.5 { rng.range(0.02, 0.25) } else { rng.range(0.4, PI - 0.4) };
            let phi = rng.range(0.0, 2.0 * PI);
            let p = Vec3((r * r + a * a).sqrt() * theta.sin() * phi.cos(),
                         (r * r + a * a).sqrt() * theta.sin() * phi.sin(),
                         r * theta.cos());
            let (dr, df, dl) = gradients(a, p);
            let h = 1e-4;
            let coords = [p.0, p.1, p.2];
            let mut ana = Vec::new();
            ana.extend(dr);
            ana.extend(df);
            for j in 0..3 { ana.extend(dl[j]); }
            let mut num: Vec<f64> = Vec::new();
            let mut drn = [0.0; 3];
            let mut dfn = [0.0; 3];
            let mut dln = [[0.0; 3]; 3];
            for i in 0..3 {
                let mut pp = coords; pp[i] += h;
                let mut pm = coords; pm[i] -= h;
                let pp3 = Vec3(pp[0], pp[1], pp[2]);
                let pm3 = Vec3(pm[0], pm[1], pm[2]);
                drn[i] = (r_of(a, pp3) - r_of(a, pm3)) / (2.0 * h);
                dfn[i] = (metric(a, pp3).f - metric(a, pm3).f) / (2.0 * h);
                let lp = metric(a, pp3).l.arr();
                let lm = metric(a, pm3).l.arr();
                for j in 0..3 { dln[j][i] = (lp[j] - lm[j]) / (2.0 * h); }
            }
            num.extend(drn); num.extend(dfn);
            for j in 0..3 { num.extend(dln[j]); }
            for (ci, (av, nv)) in ana.iter().zip(num.iter()).enumerate() {
                let e = (av - nv).abs() / nv.abs().max(1e-9);
                if e > worst {
                    worst = e;
                    worst_info = format!("a={a} comp={ci} analytic={av:.6e} numeric={nv:.6e} r={r:.4} p=({:.3},{:.3},{:.3})", p.0,p.1,p.2);
                }
            }
        }
    }
    Check { name: "T1_gradients", pass: worst < 1e-7,
        measured: format!("{} [{}]", fmt(worst), worst_info), expected: "< 1e-7".into(), tolerance: "1e-7".into() }
}

pub fn check_conservation() -> Check {
    let mut rng = Rng(7777);
    let mut worst_lz = 0.0f64;
    let mut worst_h = 0.0f64;
    let mut n_debug = 0;
    for &a in &[0.0f64, 0.6, 0.998] {
        for _ in 0..20 {
            let b = rng.range(3.0, 12.0);
            let cam = camera_at(a, 1000.0, 60.0, 0.0);
            // scale u so that the asymptotic impact parameter is close to b
            let u = b / 1000.0;
            let s0 = cam.initial_state(a, u, 0.0, 1.0/(0.4_f64.to_radians()/2.0).tan(), [0.0;3]);
            let t = trace_for(a, &cam, u, 0.0, 0.02, 2000, 4);
            worst_lz = worst_lz.max(t.max_lz_drift);
            worst_h = worst_h.max(t.max_h);
        }
    }
    let pass = worst_lz < 1e-6 && worst_h < 1e-8;
    Check { name: "T2_conservation", pass,
        measured: format!("dLz={} H={}", fmt(worst_lz), fmt(worst_h)),
        expected: "dLz<1e-6 H<1e-8".into(), tolerance: "1e-6/1e-8".into() }
}

pub fn check_deflection() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 10000.0, 60.0, 0.0);
    let f = 1.0f64;
    // Find u giving asymptotic b = 500 by bisection on |L|.
    let mut lo = 0.0f64; let mut hi = 0.4f64;
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        let s = cam.initial_state(a, mid, 0.0, f, [0.0; 3]);
        if impact(&s) < 500.0 { lo = mid; } else { hi = mid; }
    }
    let u = (lo + hi) / 2.0;
    let s = cam.initial_state(a, u, 0.0, f, [0.0; 3]);
    let t = trace(a, s, 0.02, 30000, 4);
    let rhs0 = rhs(a, s);
    let initial = Vec3(rhs0[0], rhs0[1], rhs0[2]).normalized();
    // Backward travel direction reverses; outgoing deflection is angle(final, -initial).
    let dot = t.final_dir.dot(initial.mul(-1.0)).clamp(-1.0, 1.0);
    let measured = dot.acos();
    Check { name: "T3_deflection", pass: (measured - 0.008).abs() / 0.008 < 0.01,
        measured: fmt(measured), expected: "0.008".into(), tolerance: "1%".into() }
}

pub fn check_critical() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 1000.0, 60.0, 0.0);
    let f = 1.0f64;
    let mut lo = 0.0f64; let mut hi = 0.01f64;
    for _ in 0..70 {
        let mid = (lo + hi) / 2.0;
        let s = cam.initial_state(a, mid, 0.0, f, [0.0; 3]);
        let t = trace(a, s, 0.01, 20000, 4);
        if t.captured { lo = mid; } else { hi = mid; }
    }
    let s = cam.initial_state(a, (lo + hi) / 2.0, 0.0, f, [0.0; 3]);
    let bc = impact(&s);
    let want = 3.0 * 3.0f64.sqrt();
    Check { name: "T4_critical_impact", pass: ((bc - want).abs() / want) < 1e-3,
        measured: fmt(bc), expected: fmt(want), tolerance: "1e-3 relative".into() }
}

fn analytic_outline(a: f64, theta_deg: f64) -> Vec<(f64, f64)> {
    let th = theta_deg.to_radians();
    let mut pts = Vec::new();
    let mut r = horizon_rs_m(a) + 0.01;
    while r < 8.0 {
        let den = a * (r - 1.0);
        if den.abs() > 1e-9 {
            let xi = -(r.powi(3) - 3.0*r*r + a*a*r + a*a) / den;
            let eta = r.powi(3) * (4.0*a*a - r*(r-3.0)*(r-3.0)) / (a*a*(r-1.0)*(r-1.0));
            let b2 = eta + a*a*th.cos()*th.cos() - xi*xi/(th.tan()*th.tan());
            if b2 >= 0.0 {
                let alpha = -xi / th.sin();
                let beta = b2.sqrt();
                pts.push((alpha, beta)); pts.push((alpha, -beta));
            }
        }
        r += 0.02;
    }
    pts
}

fn traced_outline(a: f64, theta_deg: f64, eps: f64) -> Vec<(f64, f64)> {
    let cam = camera_at(a, 2000.0, theta_deg, 0.0);
    let scale = 1.0f64;
    let mut pts = Vec::new();
    for k in 0..48 {
        let ang = 2.0 * PI * k as f64 / 48.0;
        let ca = ang.cos(); let sa = ang.sin();
        // First pass: find centre from a small radial scan.
        let mut lo = 0.0f64; let mut hi = 0.25f64;
        for _ in 0..14 {
            let mid = (lo+hi)/2.0;
            let s = cam.initial_state(a, mid*ca, mid*sa, scale, [0.0;3]);
            let t = trace(a, s, eps, 12000, 4);
            if t.captured { lo = mid; } else { hi = mid; }
        }
        let rad = (lo+hi)/2.0 * 2000.0; // image-plane u -> M at the camera distance
        pts.push((rad*ca, rad*sa));
    }
    pts
}

fn radial_hausdorff(p: &[(f64,f64)], q: &[(f64,f64)]) -> f64 {
    // Compare radial profiles r(angle) after an allowed rotation/mirror.
    let mut tr: Vec<(f64,f64)> = p.iter().map(|v| (v.1.atan2(v.0), (v.0*v.0+v.1*v.1).sqrt())).collect();
    tr.sort_by(|a,b| a.0.partial_cmp(&b.0).unwrap());
    let mut best = f64::INFINITY;
    for mirror in [1.0, -1.0] {
        for k in 0..180 {
            let shift = 2.0*PI*k as f64/180.0;
            let mut worst = 0.0f64;
            for &(u,v) in q {
                let rq = (u*u+v*v).sqrt();
                let mut ang = mirror*v.atan2(u) + shift;
                while ang < -PI { ang += 2.0*PI; }
                while ang > PI { ang -= 2.0*PI; }
                // interpolate traced radius at ang
                let mut rt = tr[0].1;
                for j in 0..tr.len() {
                    let a0 = tr[j].0;
                    let a1 = if j+1 < tr.len() { tr[j+1].0 } else { tr[0].0 + 2.0*PI };
                    let b1 = if j+1 < tr.len() { tr[j+1].1 } else { tr[0].1 };
                    let mut aa = ang;
                    if aa < a0 { aa += 2.0*PI; }
                    if aa >= a0 && aa <= a1 {
                        let t = (aa-a0)/(a1-a0).max(1e-12);
                        rt = tr[j].1*(1.0-t) + b1*t;
                        break;
                    }
                }
                worst = worst.max((rq-rt).abs());
            }
            best = best.min(worst);
        }
    }
    best
}

pub fn check_shadow_outline(eps: f64) -> Check {
    let mut worst_frac = 0.0f64;
    for &a in &[0.6f64, 0.9, 0.998] {
        for &th in &[30.0f64, 60.0, 90.0] {
            let an = analytic_outline(a, th);
            let tr = traced_outline(a, th, eps);
            let d = radial_hausdorff(&tr, &an);
            let diam = 2.0 * an.iter().map(|p| (p.0*p.0+p.1*p.1).sqrt()).fold(0.0, f64::max);
            worst_frac = worst_frac.max(d / diam);
        }
    }
    let tol = if eps < 0.03 { 0.005 } else { 0.015 };
    Check { name: "T5_shadow_outline", pass: worst_frac < tol,
        measured: format!("frac={}", fmt(worst_frac)), expected: format!("< {tol}"),
        tolerance: format!("{tol}") }
}

pub fn check_legacy_consistency(legacy_radius: f64) -> Check {
    let a = 0.0;
    let cam = camera_at(a, 14.0 * 2.0, 85.9, 0.6);
    let scale = 1.0 / (60.0_f64.to_radians() / 2.0).tan();
    let mut lo = 0.0f64; let mut hi = 0.5f64;
    for _ in 0..50 {
        let mid = (lo+hi)/2.0;
        let s = cam.initial_state(a, mid, 0.0, scale, [0.0;3]);
        let t = trace(a, s, 0.01, 20000, 4);
        if t.captured { lo = mid; } else { hi = mid; }
    }
    let r_m = (lo+hi)/2.0 * 14.0 * 2.0 / scale;
    let r_rs = r_m / 2.0;
    Check { name: "T9_legacy_consistency", pass: ((r_rs-legacy_radius)/legacy_radius).abs() < 0.01,
        measured: fmt(r_rs), expected: fmt(legacy_radius), tolerance: "1%".into() }
}

pub fn check_redshift() -> Check {
    let a = 0.6;
    let cam = camera_at(a, 1000.0, 60.0, 0.0);
    let mut rng = Rng(4242);
    let mut worst = 0.0f64;
    let mut n = 0;
    let mut attempts = 0;
    while n < 20 && attempts < 2000 {
        attempts += 1;
        let u = rng.range(-0.02, 0.02);
        let w = rng.range(-0.008, 0.008);
        let t = trace_for(a, &cam, u, w, 0.02, 15000, 4);
        for h in t.hits.iter() {
            if h.r < isco_m(a) + 0.1 || h.r > 20.0 { continue; }
            let g1 = redshift(a, h, [1.0, 0.0, 0.0, 0.0]);
            let g2 = redshift_identity(a, h);
            worst = worst.max((g1-g2).abs()/g2.abs().max(1e-12));
            n += 1;
            if n >= 20 { break; }
        }
    }
    Check { name: "T12_redshift_identity", pass: worst < 1e-6 && n >= 20,
        measured: format!("maxrel={} hits={}", fmt(worst), n), expected: "< 1e-6".to_string(), tolerance: "1e-6".into() }
}

pub fn ring_widths() -> Check {
    let a = 0.0;
    let cam = camera_at(a, 2000.0, 89.0, 0.0);
    let mut b3 = 0.0f64;
    let mut b2 = 0.0f64;
    let mut prev_count = 0usize;
    let mut b = 5.190f64;
    while b < 12.0 && b2 == 0.0 {
        let u = b / 2000.0;
        let s0 = cam.initial_state(a, u, 0.0, 1.0, [0.0;3]);
        let t = trace(a, s0, 0.005, 30000, 4);
        let c = if t.captured { 0 } else { t.hits.len() };
        if c == 2 && prev_count >= 3 && b3 == 0.0 { b3 = b; }
        if c == 1 && prev_count >= 2 && b2 == 0.0 { b2 = b; }
        prev_count = c;
        b += 0.01;
    }
    // refine the two transitions
    let count_at = |bb: f64| -> usize {
        let s0 = cam.initial_state(a, bb/2000.0, 0.0, 1.0, [0.0;3]);
        let t = trace(a, s0, 0.005, 30000, 4);
        if t.captured { 0 } else { t.hits.len() }
    };
    let mut b3f = b3;
    let mut x = (b3 - 0.01).max(5.1962);
    while x < b3 + 0.01 {
        if count_at(x) <= 2 && count_at(x - 0.0002) >= 3 { b3f = x; break; }
        x += 0.0002;
    }
    let mut b2f = b2;
    let mut x = b2 - 0.02;
    while x < b2 + 0.02 {
        if count_at(x) <= 1 && count_at(x - 0.002) >= 2 { b2f = x; break; }
        x += 0.002;
    }
    b2 = b2f;
    b3 = b3f;
    let d2 = b2 - 5.196152423;
    let d3 = b3 - 5.196152423;
    let ratio = if d3 != 0.0 { d2 / d3 } else { f64::NAN };
    Check { name: "T7_ring_widths", pass: ratio >= 19.0 && ratio <= 27.0,
        measured: format!("b2={} b3={} d2={} d3={} ratio={}", fmt(b2),fmt(b3),fmt(d2),fmt(d3),fmt(ratio)),
        expected: "ratio in [19,27]".into(), tolerance: "[19,27]".into() }
}

pub fn convergence() -> Check {
    let a = 0.9;
    let p1 = traced_outline(a, 60.0, 0.02);
    let p2 = traced_outline(a, 60.0, 0.01);
    let d = radial_hausdorff(&p1, &p2);
    Check { name: "T10_convergence", pass: d < 0.3,
        measured: format!("outline_shift_M={}", fmt(d)), expected: "< 0.3 px (M proxy)".to_string(), tolerance: "0.3".into() }
}

pub fn run_all() -> i32 {
    let checks = vec![
        check_gradients(),
        check_conservation(),
        check_deflection(),
        check_critical(),
        check_shadow_outline(0.02),
        ring_widths(),
        convergence(),
        check_redshift(),
    ];
    let mut fails = 0;
    for c in &checks {
        eprintln!("running {}", c.name);
        println!("CHECK {} {} {} {} {}", c.name, if c.pass {"PASS"} else {"FAIL"},
                 c.measured, c.expected, c.tolerance);
        if !c.pass { fails += 1; }
    }
    println!("{} checks, {} passed, {} failed", checks.len(), checks.len()-fails, fails);
    fails as i32
}
