//! Kerr CPU reference renderer (f64 RK2/RK4). Used for headless v2 screenshots
//! and as the fallback renderer. The GPU path is a f32 port of this logic.
use crate::kerr::*;
use crate::params::RenderParams;
use crate::physics;
use rayon::prelude::*;

#[derive(Clone, Copy)]
pub struct Flare {
    pub r0: f64,
    pub phi0: f64,
    pub t0: f64,
    pub amp: f64,
    pub tau_r: f64,
    pub tau_d: f64,
    pub sig_r: f64,
    pub sig_phi: f64,
}

struct Rng(u64);
impl Rng {
    fn new(s: u64) -> Self {
        Self(s.max(1))
    }
    fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545f4914f6cd3d1) >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

pub fn make_flares(p: &RenderParams) -> Vec<Flare> {
    let mut rng = Rng::new(p.seed);
    let mut out = Vec::new();
    let rate = (p.flare_rate / 100.0) as f64; // per M
    if rate <= 0.0 {
        return out;
    }
    let mut t = 0.0f64;
    while t <= p.t_sim {
        t += -rng.next().ln() / rate;
        if t > p.t_sim {
            break;
        }
        let r0 = rng.range(isco_m(p.spin as f64) + 0.5, 10.0);
        let sig_r = rng.range(0.4, 1.0);
        out.push(Flare {
            r0,
            phi0: rng.range(0.0, 2.0 * PI),
            t0: t,
            amp: rng.range(2.0, 8.0) * p.flare_brightness as f64,
            tau_r: rng.range(3.0, 8.0),
            tau_d: rng.range(15.0, 40.0),
            sig_r,
            sig_phi: sig_r / r0,
        });
    }
    if out.len() > 16 {
        out.drain(0..out.len() - 16);
    }
    out
}

#[allow(clippy::approx_constant)]
fn h31(x: f64, y: f64, z: f64) -> f64 {
    let px = (x * 0.3183099 + 0.1).fract();
    let py = (y * 0.3183099 + 0.1).fract();
    let pz = (z * 0.3183099 + 0.1).fract();
    let q = px * 17.0 * py * 17.0 * pz * 17.0 * (px * 17.0 + py * 17.0 + pz * 17.0);
    q.fract()
}

fn n3(x: f64, y: f64, z: f64) -> f64 {
    let (ix, iy, iz) = (x.floor(), y.floor(), z.floor());
    let (mut fx, mut fy, mut fz) = (x - ix, y - iy, z - iz);
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    fz = fz * fz * (3.0 - 2.0 * fz);
    let h = |a: f64, b: f64, c: f64| h31(ix + a, iy + b, iz + c);
    let a0 = h(0.0, 0.0, 0.0) + (h(1.0, 0.0, 0.0) - h(0.0, 0.0, 0.0)) * fx;
    let a1 = h(0.0, 1.0, 0.0) + (h(1.0, 1.0, 0.0) - h(0.0, 1.0, 0.0)) * fx;
    let b0 = h(0.0, 0.0, 1.0) + (h(1.0, 0.0, 1.0) - h(0.0, 0.0, 1.0)) * fx;
    let b1 = h(0.0, 1.0, 1.0) + (h(1.0, 1.0, 1.0) - h(0.0, 1.0, 1.0)) * fx;
    ((a0 + (a1 - a0) * fy) + ((b0 + (b1 - b0) * fy) - (a0 + (a1 - a0) * fy)) * fz)
}

fn fbm3(x: f64, y: f64, z: f64) -> f64 {
    let (mut x, mut y, mut z, mut a, mut s) = (x, y, z, 0.5, 0.0);
    for _ in 0..4 {
        s += a * n3(x, y, z);
        x = x * 2.03 + 7.1;
        y = y * 2.03 + 7.1;
        z = z * 2.03 + 7.1;
        a *= 0.5;
    }
    s
}

fn bb(k: f64) -> (f64, f64, f64) {
    let t = k.clamp(1000.0, 40000.0) / 100.0;
    let r = if t <= 66.0 {
        1.0
    } else {
        1.292936 * (t - 60.0).max(1.0).powf(-0.1332047)
    };
    let g = if t <= 66.0 {
        0.390081 * t.ln() - 0.631841
    } else {
        1.12989 * (t - 60.0).max(1.0).powf(-0.0755148)
    };
    let b = if t >= 66.0 {
        1.0
    } else if t <= 19.0 {
        0.0
    } else {
        0.543206 * (t - 10.0).max(1.0).ln() - 1.196254
    };
    (
        r.clamp(0.0, 1.0).powf(2.2),
        g.clamp(0.0, 1.0).powf(2.2),
        b.clamp(0.0, 1.0).powf(2.2),
    )
}

fn wrap_pi(a: f64) -> f64 {
    let mut x = (a + PI) % (2.0 * PI);
    if x < 0.0 {
        x += 2.0 * PI;
    }
    x - PI
}

fn turbulence(p: &RenderParams, r: f64, phi_hit: f64, t_e: f64) -> f64 {
    if p.test_flat_disk || p.turb_sigma <= 0.0 {
        return 1.0;
    }
    let a = p.spin as f64;
    let om = 1.0 / (r.powf(1.5) + a);
    let phi_p = phi_hit - om * t_e;
    let corr = p.turb_corr as f64;
    let q = (r * phi_p.cos() / corr, r * phi_p.sin() / corr, t_e * 0.02);
    let s = p.turb_sigma as f64;
    (s * (2.0 * fbm3(q.0, q.1, q.2) - 1.0) - 0.5 * s * s).exp()
}

fn flares_total(flares: &[Flare], p: &RenderParams, r: f64, phi_hit: f64, t_e: f64) -> f64 {
    if p.test_flat_disk {
        return 0.0;
    }
    let a = p.spin as f64;
    let om = 1.0 / (r.powf(1.5) + a);
    let mut sum = 0.0;
    for f in flares {
        let dt = t_e - f.t0;
        if dt < 0.0 {
            continue;
        }
        let env0 = (1.0 - (-dt / f.tau_r).exp()) * (-dt / f.tau_d).exp();
        let peak = (1.0 - (-3.0 * f.tau_d / f.tau_r).exp()) * (-3.0f64).exp();
        let env = (env0 / peak.max(1e-9)).min(1.0);
        let dphi = wrap_pi(phi_hit - f.phi0 - om * dt);
        sum += f.amp
            * env
            * (-0.5 * ((r - f.r0) / f.sig_r).powi(2) - 0.5 * (dphi / f.sig_phi).powi(2)).exp();
    }
    sum
}

fn camera_for(p: &RenderParams) -> Camera {
    let a = p.spin as f64;
    let pos = p.camera_pos();
    let pk = app_to_kerr([pos[0] as f64, pos[1] as f64, pos[2] as f64]);
    let forward = pk.mul(-1.0).normalized();
    let mut right = forward.cross(Vec3(0.0, 0.0, 1.0));
    if right.norm() < 1e-9 {
        right = Vec3(1.0, 0.0, 0.0);
    }
    let right = right.normalized();
    let up = right.cross(forward);
    Camera::new(
        a,
        [pos[0] as f64, pos[1] as f64, pos[2] as f64],
        p.observer,
        forward,
        right,
        up,
    )
}

fn sky(dx: f64, dy: f64, dz: f64, stars: f64) -> (f64, f64, f64) {
    let il = 1.0 / (0.35f64.powi(2) + 0.8f64.powi(2) + 0.3f64.powi(2)).sqrt();
    let b = (dx * 0.35 + dy * 0.8 + dz * 0.3) * il;
    let m = (-b * b * 14.0).exp() * (0.25 + 0.9 * fbm3(dx * 5.0, dy * 5.0, dz * 5.0));
    (
        stars * (0.55 * m * 0.22 + 0.9 * m * m * 0.12),
        stars * (0.5 * m * 0.22 + 0.55 * m * m * 0.12),
        stars * (0.7 * m * 0.22 + 0.4 * m * m * 0.12),
    )
}

/// Higher-clarity CPU dimensions for the Kerr path: ~240 px tall at scale 0.6.
pub fn kerr_cpu_dims(render_scale: f32, aspect: f32) -> (usize, usize) {
    let ch = (400.0 * render_scale.min(0.8)).round().max(80.0) as usize;
    let cw = ((ch as f32 * aspect).round() as usize).clamp(64, 640);
    (cw, ch)
}

pub fn render_kerr(p: &RenderParams, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let a = p.spin as f64;
    let cam = camera_for(p);
    let beta = p.beta();
    let betaa = [beta[0] as f64, beta[1] as f64, beta[2] as f64];
    let f = 1.0 / (p.fov_deg.to_radians() * 0.5).tan() as f64;
    let eps = if p.ring_quality { 0.03 } else { p.eps_s as f64 };
    let steps = if p.ring_quality {
        900usize
    } else {
        (p.effective_steps() as usize)
            .max((p.dist as usize) * 8)
            .min(500)
    };
    let flares = make_flares(p);
    let risco = isco_m(a);
    let rout = 26.0f64;

    let mut work = || {
        out.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            for x in 0..w {
                let u = ((x as f64 + 0.5) - 0.5 * w as f64) / h as f64;
                let v = (0.5 * h as f64 - (y as f64 + 0.5)) / h as f64;
                let s0 = cam.initial_state(a, u, v, f, betaa);
                let t = trace(a, s0, eps, steps, p.rk_order as usize);
                let mut cr = 0.0;
                let mut cg = 0.0;
                let mut cb = 0.0;
                let mut max_order = 0usize;
                let mut tr = 1.0f64;
                for hit in &t.hits {
                    let rr = hit.r;
                    if rr <= a || rr > rout {
                        continue;
                    }
                    let g = redshift(a, hit, [1.0, 0.0, 0.0, 0.0]);
                    let tm = (risco / rr).powf(0.75)
                        * (1.0 - (risco / rr).min(1.0).sqrt() + 0.03).powf(0.25)
                        * 2.05;
                    let phi = hit.y.atan2(hit.x);
                    let turb = turbulence(p, rr, phi, p.t_sim + hit.t_ray);
                    let fl = flares_total(&flares, p, rr, phi, p.t_sim + hit.t_ray);
                    let dens0 = ((0.22 * (rr - risco).min(0.0).exp()) * 0.0 + 1.0)
                        * (1.0 - ((rr - rout * 0.55) / (rout - rout * 0.55)).clamp(0.0, 1.0))
                        * (0.35 + 1.1 * fbm3(rr * phi.cos() * 1.6, 0.3, rr * phi.sin() * 1.6))
                        * (0.18 + (turb + fl).max(0.0));
                    let al = (dens0.clamp(0.0, 1.0) * 0.85).min(0.82);
                    let (br, bg, bbv) = bb(p.temp as f64 * tm * g);
                    let boost = if hit.order >= 1 {
                        p.ring_boost as f64
                    } else {
                        1.0
                    };
                    let scale = g.powi(4) * tm * tm * p.brightness as f64 * 8.0 * boost;
                    if p.view == 3 {
                        let (or, og, ob) = match hit.order {
                            0 => (1.0, 0.6, 0.2),
                            1 => (0.1, 0.8, 1.0),
                            2 => (1.0, 0.1, 0.8),
                            _ => (0.1, 1.0, 0.2),
                        };
                        cr += or * al * tr;
                        cg += og * al * tr;
                        cb += ob * al * tr;
                    } else {
                        cr += br * scale * tr * al;
                        cg += bg * scale * tr * al;
                        cb += bbv * scale * tr * al;
                    }
                    tr *= 1.0 - al * 0.72;
                    max_order = max_order.max(hit.order);
                }
                if !t.captured && p.stars {
                    // sky direction in app coordinates
                    let d = t.final_dir;
                    let (sr, sg, sb) = sky(d.0, -d.2, d.1, 1.0);
                    cr += sr * tr;
                    cg += sg * tr;
                    cb += sb * tr;
                }
                if p.test_sky {
                    if !t.captured {
                        cr += 0.5 * tr;
                        cg += 0.5 * tr;
                        cb += 0.5 * tr;
                    }
                } else {
                    cr *= p.exposure as f64;
                    cg *= p.exposure as f64;
                    cb *= p.exposure as f64;
                    if p.aces {
                        let ac = |c: f64| {
                            ((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14))
                                .clamp(0.0, 1.0)
                                .powf(1.0 / 2.2)
                        };
                        cr = ac(cr);
                        cg = ac(cg);
                        cb = ac(cb);
                    } else {
                        cr = (1.0 - (-cr).exp()).powf(1.0 / 2.2);
                        cg = (1.0 - (-cg).exp()).powf(1.0 / 2.2);
                        cb = (1.0 - (-cb).exp()).powf(1.0 / 2.2);
                    }
                    let vig = 1.0 - 0.3 * (u * u + v * v);
                    cr = (cr * vig).clamp(0.0, 1.0);
                    cg = (cg * vig).clamp(0.0, 1.0);
                    cb = (cb * vig).clamp(0.0, 1.0);
                }
                let _ = max_order;
                let o = x * 4;
                row[o] = (cr * 255.0).clamp(0.0, 255.0) as u8;
                row[o + 1] = (cg * 255.0).clamp(0.0, 255.0) as u8;
                row[o + 2] = (cb * 255.0).clamp(0.0, 255.0) as u8;
                row[o + 3] = 255;
            }
        });
    };
    crate::params::with_thread_budget(p.cpu_threads, work);
    out
}
