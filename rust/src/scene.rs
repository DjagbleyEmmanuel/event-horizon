//! Scene model shared (formula for formula) with shared/reference_v2.glsl:
//! Kerr thin disk with image orders, lognormal turbulence, shearing flares, light-curve luminances.
//! All f64. Noise uses an integer hash so the GPU (f32) and this reference see the same random field.
use crate::checks::{camera_at, camera_out};
use crate::kerr::*;
use std::io::Write;

#[derive(Clone, Debug)]
pub struct Flare {
    pub r0: f64,
    pub phi0: f64,
    pub t0: f64,
    pub tau_r: f64,
    pub tau_d: f64,
    pub sig_r: f64,
    pub sig_phi: f64,
    pub amp: f64, /* already divided by the envelope maximum */
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub a: f64,
    pub dist_m: f64,
    pub theta_deg: f64,
    pub yaw: f64,
    pub focal: f64,
    pub eps: f64,
    pub steps: usize,
    pub rk: usize,
    pub t_sim: f64,
    pub sigma: f64,
    pub corr: f64,
    pub flares: Vec<Flare>,
    pub spot: Option<[f64; 4]>, // r0, phi0, sigma_r, amp (persistent, no decay)
    pub ring_boost: f64,
    pub view: i32,
    pub br: f64,
    pub tk: f64,
    pub dop: f64,
    pub sky_mode: i32, // 1 = constant 0.5, 2 = black
    pub w: usize,
    pub h: usize,
    pub disk_on: bool,
    pub rout: f64,
    pub look_out: bool,
}

impl Scene {
    pub fn default_scene() -> Scene {
        Scene {
            a: 0.6,
            dist_m: 40.0,
            theta_deg: 60.0,
            yaw: 0.0,
            focal: 1.7320508075688772,
            eps: 0.03,
            steps: 1400,
            rk: 4,
            t_sim: 0.0,
            sigma: 0.7,
            corr: 1.5,
            flares: vec![],
            spot: None,
            ring_boost: 1.0,
            view: 0,
            br: 1.2,
            tk: 6500.0,
            dop: 1.0,
            sky_mode: 2,
            w: 160,
            h: 90,
            disk_on: true,
            rout: 26.0,
            look_out: false,
        }
    }
}

pub fn env_max(tau_r: f64, tau_d: f64) -> f64 {
    let q = tau_r / (tau_r + tau_d);
    (1.0 - q) * q.powf(tau_r / tau_d)
}

fn pcg3(mut v: [u32; 3]) -> u32 {
    v[0] = v[0].wrapping_mul(1664525).wrapping_add(1013904223);
    v[1] = v[1].wrapping_mul(1664525).wrapping_add(1013904223);
    v[2] = v[2].wrapping_mul(1664525).wrapping_add(1013904223);
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    v[0] ^= v[0] >> 16;
    v[1] ^= v[1] >> 16;
    v[2] ^= v[2] >> 16;
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    v[0]
}
fn hv(c: [i32; 3]) -> f64 {
    pcg3([c[0] as u32, c[1] as u32, c[2] as u32]) as f64 * (1.0 / 4294967296.0)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn vn3(x: [f64; 3]) -> f64 {
    let i = [x[0].floor(), x[1].floor(), x[2].floor()];
    let mut f = [x[0] - i[0], x[1] - i[1], x[2] - i[2]];
    for k in 0..3 {
        f[k] = f[k] * f[k] * (3.0 - 2.0 * f[k]);
    }
    let c = [i[0] as i32, i[1] as i32, i[2] as i32];
    let h = |dx: i32, dy: i32, dz: i32| hv([c[0] + dx, c[1] + dy, c[2] + dz]);
    lerp(
        lerp(
            lerp(h(0, 0, 0), h(1, 0, 0), f[0]),
            lerp(h(0, 1, 0), h(1, 1, 0), f[0]),
            f[1],
        ),
        lerp(
            lerp(h(0, 0, 1), h(1, 0, 1), f[0]),
            lerp(h(0, 1, 1), h(1, 1, 1), f[0]),
            f[1],
        ),
        f[2],
    )
}
fn fbm3(mut p: [f64; 3]) -> f64 {
    let (mut a, mut s) = (0.5, 0.0);
    for _ in 0..4 {
        s += a * vn3(p);
        for k in 0..3 {
            p[k] = p[k] * 2.03 + 7.1;
        }
        a *= 0.5;
    }
    s
}
pub fn bb(k: f64) -> [f64; 3] {
    let t = k.clamp(1000.0, 40000.0) / 100.0;
    let p = (t - 60.0).max(1.0);
    let r = if t <= 66.0 {
        1.0
    } else {
        1.292936 * p.powf(-0.1332047)
    };
    let g = if t <= 66.0 {
        0.390081 * t.ln() - 0.631841
    } else {
        1.12989 * p.powf(-0.0755148)
    };
    let b = if t >= 66.0 {
        1.0
    } else if t <= 19.0 {
        0.0
    } else {
        0.543206 * (t - 10.0).max(1.0).ln() - 1.196254
    };
    [
        r.clamp(0.0, 1.0).powf(2.2),
        g.clamp(0.0, 1.0).powf(2.2),
        b.clamp(0.0, 1.0).powf(2.2),
    ]
}
fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn omega_k(r: f64, a: f64) -> f64 {
    1.0 / (r.powf(1.5) + a)
}
fn wrap_pi(x: f64) -> f64 {
    x.sin().atan2(x.cos())
}

/// Emissivity multiplier (turbulence + flares + persistent spot) at disk point (r, phi) and emission epoch t_e.
pub fn emissivity(sc: &Scene, r: f64, phi: f64, t_e: f64) -> f64 {
    let om = omega_k(r, sc.a);
    let php = phi - om * t_e;
    let q = [r * php.cos() / sc.corr, r * php.sin() / sc.corr, t_e * 0.02];
    let turb = (sc.sigma * (2.0 * fbm3(q) - 1.0) - 0.5 * sc.sigma * sc.sigma).exp();
    let mut tot = turb;
    for f in &sc.flares {
        let dt = t_e - f.t0;
        if dt < 0.0 {
            continue;
        }
        let dphi = wrap_pi(phi - f.phi0 - om * dt);
        let env = (1.0 - (-dt / f.tau_r).exp()) * (-dt / f.tau_d).exp();
        tot += f.amp
            * env
            * (-0.5 * ((r - f.r0) / f.sig_r).powi(2) - 0.5 * (dphi / f.sig_phi).powi(2)).exp();
    }
    if let Some(s) = sc.spot {
        // the persistent spot is RIGID: it orbits at Omega(r0) at every radius (a coherent hot spot);
        // a spot that followed Omega(r) would be sheared into a ring within a few orbits
        let dphi = wrap_pi(phi - s[1] - omega_k(s[0], sc.a) * t_e);
        let sp = s[2] / s[0];
        tot += s[3] * (-0.5 * ((r - s[0]) / s[2]).powi(2) - 0.5 * (dphi / sp).powi(2)).exp();
    }
    tot
}

pub struct PixelOut {
    pub rgb: [f64; 3],
    pub lum: [f64; 4],
    pub orders: usize,
    pub captured: bool,
    pub t_hit0: f64,
    pub hit0: [f64; 3],
}

fn luminance(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn shade(sc: &Scene, cam: &Camera, risco: f64, rplus: f64, tr0: &Trace) -> PixelOut {
    let a = sc.a;
    let mut col = [0.0; 3];
    let mut lum = [0.0; 4];
    let mut tr = 1.0;
    let cam_ut = cam.u[0];
    for h in &tr0.hits {
        if !sc.disk_on {
            continue;
        }
        let r = h.r;
        if r <= rplus || r >= sc.rout {
            continue;
        }
        let pos = Vec3(h.x, h.y, 0.0);
        let m = metric(a, pos);
        let g = if r >= risco {
            let om = omega_k(r, a);
            let v = [1.0, -om * h.y, om * h.x, 0.0];
            let g4 = g_cov(a, pos);
            let ut = 1.0 / (-inner(&g4, v, v)).max(1e-9).sqrt();
            cam_ut / (ut * (1.0 - om * h.lz))
        } else {
            let ut = (1.0 + m.f).sqrt();
            let ui = [
                -CH * m.f * m.l.0 / ut,
                -CH * m.f * m.l.1 / ut,
                -CH * m.f * m.l.2 / ut,
            ];
            cam_ut / (ut - (ui[0] * h.p[0] + ui[1] * h.p[1] + ui[2] * h.p[2]))
        };
        let g_eff = g.abs().max(1e-6).powf(sc.dop);
        let inn = (risco / r).min(1.0);
        let tm = (risco / r).powf(0.75) * (1.0 - inn.sqrt() + 0.03).powf(0.25) * 2.05;
        let dens = (0.22 * (((r - risco).min(0.0)) * 2.0).exp())
            * (1.0 - smoothstep(risco, risco + 1.0, r))
            + smoothstep(risco, risco + 1.0, r);
        let dens = dens * (1.0 - smoothstep(sc.rout * 0.55, sc.rout, r));
        let phi = h.y.atan2(h.x);
        let t_e = sc.t_sim + h.t_ray;
        let emis = emissivity(sc, r, phi, t_e);
        let mut em = [0.0; 3];
        let bbc = bb(sc.tk * tm * g_eff);
        let amp = g_eff.powi(4) * tm * tm * sc.br * 2.6 * emis;
        for k in 0..3 {
            em[k] = bbc[k] * amp;
        }
        match sc.view {
            1 => {
                let w = ((g_eff - 0.5) / 1.0).clamp(0.0, 1.0);
                let c0 = [0.1, 0.3, 1.0];
                let c1 = [1.0, 0.2, 0.1];
                for k in 0..3 {
                    em[k] = (c0[k] + (c1[k] - c0[k]) * w) * (0.4 + 0.6 * dens);
                }
            }
            2 => {
                for k in 0..3 {
                    em[k] = bbc[k] * (0.4 + 0.6 * dens);
                }
            }
            3 => {
                let oc = match h.order {
                    0 => [1.0, 0.7, 0.4],
                    1 => [0.3, 0.9, 1.0],
                    2 => [1.0, 0.3, 1.0],
                    _ => [0.4, 1.0, 0.4],
                };
                for k in 0..3 {
                    em[k] = oc[k] * (0.4 + 0.6 * dens);
                }
            }
            _ => {}
        }
        let alpha = (dens * 0.9).clamp(0.0, 1.0);
        let boost = if h.order >= 1 { sc.ring_boost } else { 1.0 };
        let mut contrib = [0.0; 3];
        for k in 0..3 {
            contrib[k] = tr * alpha * em[k] * boost;
            col[k] += contrib[k];
        }
        let l = luminance(contrib);
        lum[0] += l;
        let oi = if h.order == 0 {
            1
        } else if h.order == 1 {
            2
        } else {
            3
        };
        lum[oi] += l;
        tr *= 1.0 - alpha * 0.9;
    }
    if !tr0.captured {
        let sky = match sc.sky_mode {
            1 => 0.5,
            _ => 0.0,
        };
        for k in 0..3 {
            col[k] += tr * sky;
        }
    }
    PixelOut {
        rgb: col,
        lum,
        orders: tr0.hits.len(),
        captured: tr0.captured,
        t_hit0: tr0.hits.first().map(|h| h.t_ray).unwrap_or(0.0),
        hit0: tr0
            .hits
            .first()
            .map(|h| [h.x, h.y, h.t_ray])
            .unwrap_or([0.0; 3]),
    }
}

pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<PixelOut>,
}

pub fn render(sc: &Scene) -> Image {
    let cam = if sc.look_out {
        camera_out(sc.a, sc.dist_m, sc.theta_deg, sc.yaw)
    } else {
        camera_at(sc.a, sc.dist_m, sc.theta_deg, sc.yaw)
    };
    let risco = isco_m(sc.a);
    let rplus = horizon_rs_m(sc.a);
    let mut px = Vec::with_capacity(sc.w * sc.h);
    for j in 0..sc.h {
        for i in 0..sc.w {
            let uu = (i as f64 + 0.5 - 0.5 * sc.w as f64) / sc.h as f64;
            let ww = (0.5 * sc.h as f64 - j as f64 - 0.5) / sc.h as f64;
            let s = cam.initial_state(sc.a, uu, ww, sc.focal, [0.0; 3]);
            let t = trace_ex(sc.a, s, sc.eps, sc.steps, sc.rk, 120.0);
            px.push(shade(sc, &cam, risco, rplus, &t));
        }
    }
    Image {
        w: sc.w,
        h: sc.h,
        px,
    }
}

/// Deterministic flare schedule (xorshift64*). Each event consumes exactly 8 draws.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64) / ((1u64 << 53) as f64)
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

pub fn flare_schedule(
    seed: u64,
    a: f64,
    rate_per_100m: f64,
    brightness: f64,
    t_end: f64,
) -> Vec<Flare> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let risco = isco_m(a);
    let mut out = Vec::new();
    if rate_per_100m <= 0.0 {
        return out;
    }
    let mut t = 0.0;
    loop {
        let u = rng.next().max(1e-12);
        t += -u.ln() * 100.0 / rate_per_100m;
        let r0 = rng.range(risco + 0.5, 10.0);
        let phi0 = rng.range(0.0, 2.0 * std::f64::consts::PI);
        let sig_r = rng.range(0.4, 1.0);
        let tau_r = rng.range(3.0, 8.0);
        let tau_d = rng.range(15.0, 40.0);
        let amp = rng.range(2.0, 8.0) * brightness;
        let _spare = rng.next();
        if t > t_end {
            break;
        }
        out.push(Flare {
            r0,
            phi0,
            t0: t,
            tau_r,
            tau_d,
            sig_r,
            sig_phi: sig_r / r0,
            amp: amp / env_max(tau_r, tau_d),
        });
    }
    out
}

pub fn active_flares(all: &[Flare], t: f64) -> Vec<Flare> {
    all.iter()
        .filter(|f| t >= f.t0 && t - f.t0 <= 6.0 * f.tau_d)
        .cloned()
        .collect()
}

/// Dump uniforms for the GLSL harness (key value...).
pub fn write_scene(sc: &Scene, path: &str) {
    let cam = if sc.look_out {
        camera_out(sc.a, sc.dist_m, sc.theta_deg, sc.yaw)
    } else {
        camera_at(sc.a, sc.dist_m, sc.theta_deg, sc.yaw)
    };
    let mut f = std::fs::File::create(path).unwrap();
    let mut w = |k: &str, v: &[f64]| {
        let s: Vec<String> = v.iter().map(|x| format!("{:.17e}", x)).collect();
        writeln!(f, "{} {}", k, s.join(" ")).unwrap();
    };
    w("W", &[sc.w as f64]);
    w("H", &[sc.h as f64]);
    w("camPos", &[cam.pos.0, cam.pos.1, cam.pos.2]);
    w("camU", &cam.u);
    w("camEf", &cam.ef);
    w("camEr", &cam.er);
    w("camEu", &cam.eu);
    w("A", &[sc.a]);
    w("RPLUS", &[horizon_rs_m(sc.a)]);
    w("RISCO", &[isco_m(sc.a)]);
    w("F", &[sc.focal]);
    w("EPS", &[sc.eps]);
    w("STEPS", &[sc.steps as f64]);
    w("RK", &[sc.rk as f64]);
    w("TSIM", &[sc.t_sim]);
    w("SIGMA", &[sc.sigma]);
    w("CORR", &[sc.corr]);
    w("NFL", &[sc.flares.len() as f64]);
    w("RINGB", &[sc.ring_boost]);
    w("BR", &[sc.br]);
    w("TK", &[sc.tk]);
    w("DOP", &[sc.dop]);
    w("ROUT", &[sc.rout]);
    w("DISKON", &[if sc.disk_on { 1.0 } else { 0.0 }]);
    w("VIEW", &[sc.view as f64]);
    w("SKYMODE", &[sc.sky_mode as f64]);
    match sc.spot {
        Some(s) => {
            w("SPOT", &s);
            w("SPOTON", &[1.0]);
        }
        None => {
            w("SPOT", &[0.0, 0.0, 1.0, 0.0]);
            w("SPOTON", &[0.0]);
        }
    }
    for (i, fl) in sc.flares.iter().enumerate().take(16) {
        w(&format!("FL{}", 2 * i), &[fl.r0, fl.phi0, fl.t0, fl.amp]);
        w(
            &format!("FL{}", 2 * i + 1),
            &[fl.tau_r, fl.tau_d, fl.sig_r, fl.sig_phi],
        );
    }
}

pub fn write_ref(img: &Image, path: &str) {
    let mut f = std::fs::File::create(path).unwrap();
    for p in &img.px {
        for v in [
            p.rgb[0],
            p.rgb[1],
            p.rgb[2],
            p.orders as f64 + if p.captured { 100.0 } else { 0.0 },
            p.lum[0],
            p.lum[1],
            p.lum[2],
            p.lum[3],
        ] {
            f.write_all(&(v as f32).to_le_bytes()).unwrap();
        }
    }
}
