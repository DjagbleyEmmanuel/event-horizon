//! f64 Kerr reference: null geodesics in Kerr-Schild Cartesian coordinates (M = 1).
//! This is the numerical reference that all GPU ports are compared against.
//! Spin axis is +Z here; app coordinates use +Y (see `app_to_kerr`).

use crate::physics::ObserverMode;

pub const PI: f64 = std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Vec3(pub f64, pub f64, pub f64);

impl Vec3 {
    pub fn add(self, o: Self) -> Self { Self(self.0 + o.0, self.1 + o.1, self.2 + o.2) }
    pub fn sub(self, o: Self) -> Self { Self(self.0 - o.0, self.1 - o.1, self.2 - o.2) }
    pub fn mul(self, s: f64) -> Self { Self(self.0 * s, self.1 * s, self.2 * s) }
    pub fn dot(self, o: Self) -> f64 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    pub fn cross(self, o: Self) -> Self {
        Self(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn norm2(self) -> f64 { self.dot(self) }
    pub fn norm(self) -> f64 { self.norm2().sqrt() }
    pub fn normalized(self) -> Self { let n = self.norm(); self.mul(1.0 / n.max(1e-30)) }
    pub fn arr(self) -> [f64; 3] { [self.0, self.1, self.2] }
}

/// App (Rs units, spin +Y) -> Kerr (M units, spin +Z): X=x, Y=-z, Z=y, scale 2.
pub fn app_to_kerr(p: [f64; 3]) -> Vec3 { Vec3(2.0 * p[0], -2.0 * p[2], 2.0 * p[1]) }
/// Kerr -> app, inverse of `app_to_kerr`.
pub fn kerr_to_app(p: Vec3) -> [f64; 3] { [p.0 / 2.0, p.2 / 2.0, -p.1 / 2.0] }

pub fn horizon_rs_m(a: f64) -> f64 { 1.0 + (1.0 - a * a).max(0.0).sqrt() }

pub fn isco_m(a: f64) -> f64 {
    let a = a.min(0.9999);
    let z1 = 1.0 + (1.0 - a * a).cbrt() * ((1.0 + a).cbrt() + (1.0 - a).cbrt());
    let z2 = (3.0 * a * a + z1 * z1).sqrt();
    3.0 + z2 - ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).sqrt()
}

/// Boyer-Lindquist r from Kerr-Schild Cartesian coordinates (positive root).
pub fn r_of(a: f64, p: Vec3) -> f64 {
    let rho2 = p.norm2();
    let q = rho2 - a * a;
    let r2 = 0.5 * q + (0.25 * q * q + a * a * p.2 * p.2).sqrt();
    r2.sqrt().max(1e-12)
}

pub struct Metric {
    pub r: f64,
    pub f: f64,
    pub l: Vec3,
}

pub fn metric(a: f64, p: Vec3) -> Metric {
    let r = r_of(a, p);
    let d = r.powi(4) + a * a * p.2 * p.2;
    let f = 2.0 * r.powi(3) / d;
    let den = r * r + a * a;
    let l = Vec3((r * p.0 + a * p.1) / den, (r * p.1 - a * p.0) / den, p.2 / r);
    Metric { r, f, l }
}

/// Analytic gradients of r, f and l_j (section 4.2), returned as dr/di, df/di, dl/di (3x3 rows j).
pub fn gradients(a: f64, p: Vec3) -> ([f64; 3], [f64; 3], [[f64; 3]; 3]) {
    let m = metric(a, p);
    let r = m.r;
    let d = r.powi(4) + a * a * p.2 * p.2;
    let coords = [p.0, p.1, p.2];
    let mut dr = [0.0; 3];
    dr[0] = r.powi(3) * p.0 / d;
    dr[1] = r.powi(3) * p.1 / d;
    dr[2] = r * (r * r + a * a) * p.2 / d;
    let mut df = [0.0; 3];
    for i in 0..3 {
        let delta_iz = if i == 2 { 1.0 } else { 0.0 };
        let dd = 4.0 * r.powi(3) * dr[i] + 2.0 * a * a * p.2 * delta_iz;
        df[i] = (6.0 * r * r * dr[i] * d - 2.0 * r.powi(3) * dd) / (d * d);
    }
    let den = r * r + a * a;
    let num_x = r * p.0 + a * p.1;
    let num_y = r * p.1 - a * p.0;
    let mut dl = [[0.0; 3]; 3];
    for i in 0..3 {
        let dx = if i == 0 { 1.0 } else { 0.0 };
        let dy = if i == 1 { 1.0 } else { 0.0 };
        let dz = if i == 2 { 1.0 } else { 0.0 };
        dl[0][i] = ((dr[i] * p.0 + r * dx + a * dy) * den - num_x * (2.0 * r * dr[i])) / (den * den);
        dl[1][i] = ((dr[i] * p.1 + r * dy - a * dx) * den - num_y * (2.0 * r * dr[i])) / (den * den);
        dl[2][i] = dz / r - p.2 * dr[i] / (r * r);
    }
    let _ = coords;
    (dr, df, dl)
}

/// Covariant metric g_mu_nu = eta + f l_mu l_nu, l_t = 1.
pub fn g_cov(a: f64, p: Vec3) -> [[f64; 4]; 4] {
    let m = metric(a, p);
    let l4 = [-1.0, m.l.0, m.l.1, m.l.2]; // contravariant
    let lc = [1.0, m.l.0, m.l.1, m.l.2];  // covariant
    let eta = [-1.0, 1.0, 1.0, 1.0];
    let mut g = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let base = if i == j { eta[i] } else { 0.0 };
            g[i][j] = base + m.f * lc[i] * lc[j];
        }
    }
    debug_assert!(g[0][0] < 0.0);
    let _ = l4;
    g
}

/// Contravariant metric g^mu_nu = eta - f l^mu l^nu.
pub fn g_contra(a: f64, p: Vec3) -> [[f64; 4]; 4] {
    let m = metric(a, p);
    let lu = [-1.0, m.l.0, m.l.1, m.l.2];
    let eta = [-1.0, 1.0, 1.0, 1.0];
    let mut g = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let base = if i == j { eta[i] } else { 0.0 };
            g[i][j] = base - m.f * lu[i] * lu[j];
        }
    }
    g
}

pub fn inner(g: &[[f64; 4]; 4], u: [f64; 4], v: [f64; 4]) -> f64 {
    let mut s = 0.0;
    for i in 0..4 { for j in 0..4 { s += g[i][j] * u[i] * v[j]; } }
    s
}

/// State: X,Y,Z,pX,pY,pZ,t.  p_t = -1 throughout.
pub type State = [f64; 7];

pub fn hamiltonian(a: f64, s: State) -> f64 {
    let p = Vec3(s[3], s[4], s[5]);
    let m = metric(a, Vec3(s[0], s[1], s[2]));
    0.5 * (-1.0 + p.norm2() - m.f * (1.0 + m.l.dot(p)).powi(2))
}

pub fn rhs(a: f64, s: State) -> State {
    let p = Vec3(s[3], s[4], s[5]);
    let pos = Vec3(s[0], s[1], s[2]);
    let m = metric(a, pos);
    let (_, df, dl) = gradients(a, pos);
    let q = 1.0 + m.l.dot(p);
    let mut out = [0.0; 7];
    out[0] = p.0 - m.f * q * m.l.0;
    out[1] = p.1 - m.f * q * m.l.1;
    out[2] = p.2 - m.f * q * m.l.2;
    for i in 0..3 {
        let mut dlp = 0.0;
        for j in 0..3 { dlp += p.arr()[j] * dl[j][i]; }
        out[3 + i] = 0.5 * q * q * df[i] + m.f * q * dlp;
    }
    out[6] = 1.0 + m.f * q;
    out
}

pub fn rk2(a: f64, s: State, h: f64) -> State {
    let k1 = rhs(a, s);
    let mut s2 = s;
    for i in 0..7 { s2[i] += 0.5 * h * k1[i]; }
    let k2 = rhs(a, s2);
    let mut out = s;
    for i in 0..7 { out[i] += h * k2[i]; }
    out
}

pub fn rk4(a: f64, s: State, h: f64) -> State {
    let k1 = rhs(a, s);
    let mut s2 = s;
    for i in 0..7 { s2[i] += 0.5 * h * k1[i]; }
    let k2 = rhs(a, s2);
    let mut s3 = s;
    for i in 0..7 { s3[i] += 0.5 * h * k2[i]; }
    let k3 = rhs(a, s3);
    let mut s4 = s;
    for i in 0..7 { s4[i] += h * k3[i]; }
    let k4 = rhs(a, s4);
    let mut out = s;
    for i in 0..7 { out[i] += h * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]) / 6.0; }
    out
}

pub fn lapse_h(a: f64, s: State, eps: f64) -> f64 {
    let r = r_of(a, Vec3(s[0], s[1], s[2]));
    let rp = horizon_rs_m(a);
    (eps * (r - rp).max(0.05)).clamp(1e-5, 0.1 * r).min(0.5)
}

/// L_z / E with E = 1 (exact conserved quantity of the Hamiltonian).
pub fn angular_momentum(s: State) -> f64 { s[0] * s[4] - s[1] * s[3] }

/// Camera in Kerr coordinates with an orthonormal tetrad.
pub struct Camera {
    pub pos: Vec3,
    pub u: [f64; 4],
    pub ef: [f64; 4],
    pub er: [f64; 4],
    pub eu: [f64; 4],
    pub euclidean: bool,
}

fn vec4(v: Vec3) -> [f64; 4] { [0.0, v.0, v.1, v.2] }

impl Camera {
    /// `app_pos` in Rs; `forward/right/up` are Euclidean Kerr-space unit vectors.
    pub fn new(a: f64, app_pos: [f64; 3], observer: ObserverMode, forward: Vec3, right: Vec3, up: Vec3) -> Self {
        let pos = app_to_kerr(app_pos);
        let m = metric(a, pos);
        let g = g_cov(a, pos);
        let u = if m.f < 0.98 {
            let s = 1.0 / (1.0 - m.f).sqrt();
            [s, 0.0, 0.0, 0.0]
        } else {
            let s = (1.0 + m.f).sqrt();
            [s, -m.f * m.l.0 / s, -m.f * m.l.1 / s, -m.f * m.l.2 / s]
        };
        let euclidean = m.f >= 0.98;

        let proj = |v: [f64; 4]| -> [f64; 4] {
            let gu = inner(&g, v, u);
            let mut o = v;
            for i in 0..4 { o[i] += gu * u[i]; }
            o
        };
        let normalize = |v: [f64; 4]| -> [f64; 4] {
            let s = inner(&g, v, v).max(1e-30).sqrt();
            let mut o = v;
            for i in 0..4 { o[i] /= s; }
            o
        };
        let orthogonalize = |v: [f64; 4], basis: &[[f64; 4]]| -> [f64; 4] {
            let mut o = proj(v);
            for b in basis {
                let gb = inner(&g, o, *b);
                for i in 0..4 { o[i] -= gb * b[i]; }
            }
            o
        };

        let ef0 = normalize(orthogonalize(vec4(forward), &[]));
        let er0 = normalize(orthogonalize(vec4(right), &[ef0]));
        let eu0 = normalize(orthogonalize(vec4(up), &[ef0, er0]));
        Camera { pos, u, ef: ef0, er: er0, eu: eu0, euclidean }
    }

    /// Photon initial covariant spatial momentum for pixel direction (u_coeff, w_coeff), F.
    pub fn initial_state(&self, a: f64, uc: f64, wc: f64, fov: f64, beta_app: [f64; 3]) -> State {
        let g = g_cov(a, self.pos);
        let mut n = [0.0; 4];
        let scale = fov;
        for i in 0..4 {
            n[i] = scale * self.ef[i] + uc * self.er[i] + wc * self.eu[i];
        }
        let nn = inner(&g, n, n).max(1e-30).sqrt();
        for i in 0..4 { n[i] /= nn; }

        // Local-frame aberration (v1 formula) using beta projected into the tetrad.
        // Velocity direction maps as a rotation (no Rs->M scaling).
        let beta = Vec3(beta_app[0], -beta_app[2], beta_app[1]);
        let bm = beta.norm();
        if bm > 1e-4 {
            let bh = beta.mul(1.0 / bm);
            let b_local = [
                bh.dot(Vec3(self.er[1], self.er[2], self.er[3])),
                bh.dot(Vec3(self.eu[1], self.eu[2], self.eu[3])),
                bh.dot(Vec3(self.ef[1], self.ef[2], self.ef[3])),
            ];
            // coefficients of n are (u, w, -F) in (er,eu,ef); apply aberration per component.
            let coeff = [uc / nn, wc / nn, -scale / nn];
            let bb = b_local;
            let b2 = bb[0] * bb[0] + bb[1] * bb[1] + bb[2] * bb[2];
            if b2 > 1e-8 {
                let b = b2.sqrt();
                let gm = 1.0 / (1.0 - b * b).sqrt();
                let mut out = [0.0; 3];
                for i in 0..3 {
                    let pa = coeff[i] * bb[i];
                    out[i] = bb[i] * ((pa + b) / (1.0 + b * pa)) + (coeff[i] - bb[i] * pa) / (gm * (1.0 + b * pa));
                }
                let nn2 = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt();
                for i in 0..3 { out[i] /= nn2; }
                for i in 0..4 { n[i] = out[0] * self.er[i] + out[1] * self.eu[i] + out[2] * self.ef[i]; }
            }
        }

        // k^mu = u^mu - n^mu.
        let mut k = [0.0; 4];
        for i in 0..4 { k[i] = self.u[i] - n[i]; }
        let m = metric(a, self.pos);
        let s = k[0] + m.l.dot(Vec3(k[1], k[2], k[3]));
        let kt = -k[0] + m.f * s;
        let mut ki = [0.0; 3];
        for i in 0..3 { ki[i] = k[i + 1] + m.f * m.l.arr()[i] * s; }
        let scale = -1.0 / kt; // make k_t = -1, scale invariant
        let mut st = [0.0; 7];
        st[0] = self.pos.0; st[1] = self.pos.1; st[2] = self.pos.2;
        st[3] = ki[0] * scale; st[4] = ki[1] * scale; st[5] = ki[2] * scale;
        st
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub r: f64,
    pub x: f64,
    pub y: f64,
    pub t_ray: f64,
    pub order: usize,
    pub lz: f64,
    pub p: [f64; 3],
}

#[derive(Debug)]
pub struct Trace {
    pub captured: bool,
    pub escapes: bool,
    pub hits: Vec<Hit>,
    pub max_h: f64,
    pub max_lz_drift: f64,
    pub final_dir: Vec3,
    pub t_ray: f64,
    pub steps: usize,
}

/// Backward trace. `sign = -1` (backward in affine parameter).
pub fn trace(a: f64, mut s: State, eps: f64, max_steps: usize, rk: usize) -> Trace {
    let lz0 = angular_momentum(s);
    let mut hits = Vec::new();
    let mut max_h = hamiltonian(a, s).abs();
    let mut max_lz_drift: f64 = 0.0;
    let mut captured = false;
    let mut escapes = false;
    let mut steps = 0;
    let rp = horizon_rs_m(a);
    for _ in 0..max_steps {
        let r = r_of(a, Vec3(s[0], s[1], s[2]));
        if r < rp + 0.01 { captured = true; break; }
        if r > 5000.0 {
            let d = rhs(a, s);
            // Backward travel direction is -rhs; outward means pos . (-rhs) > 0,
            // equivalently pos . rhs < 0.
            if Vec3(s[0], s[1], s[2]).dot(Vec3(d[0], d[1], d[2])) < 0.0 || r > 20000.0 { escapes = true; break; }
        }
        let h = -lapse_h(a, s, eps);
        let prev = s;
        s = if rk == 2 { rk2(a, s, h) } else { rk4(a, s, h) };
        steps += 1;
        let r2 = r_of(a, Vec3(s[0], s[1], s[2]));
        if r2 < rp + 0.01 { captured = true; break; }
        max_h = max_h.max(hamiltonian(a, s).abs());
        max_lz_drift = max_lz_drift.max((angular_momentum(s) - lz0).abs());
        if prev[2] * s[2] < 0.0 {
            let t = prev[2] / (prev[2] - s[2]);
            let mut cross = prev;
            for i in 0..7 { cross[i] += (s[i] - prev[i]) * t; }
            let rr = (cross[0] * cross[0] + cross[1] * cross[1]).sqrt();
            if rr > a {
                let rh = (rr * rr - a * a).sqrt();
                if rh >= isco_m(a) - 1e-6 || rh > 0.0 {
                    hits.push(Hit {
                        r: rh,
                        x: cross[0], y: cross[1], t_ray: cross[6],
                        order: hits.len(), lz: angular_momentum(cross),
                        p: [cross[3], cross[4], cross[5]],
                    });
                }
            }
        }
    }
    if !captured && !escapes {
        if r_of(a, Vec3(s[0], s[1], s[2])) < 6.0 { captured = true; } else { escapes = true; }
    }
    let d = rhs(a, s);
    Trace {
        captured, escapes, hits, max_h, max_lz_drift,
        final_dir: Vec3(d[0], d[1], d[2]).mul(-1.0).normalized(),
        t_ray: s[6], steps,
    }
}

/// Contract covariant k_mu with contravariant u^mu (no metric: k is already covariant).
fn k_dot_u(k: [f64; 4], u: [f64; 4]) -> f64 {
    k[0] * u[0] + k[1] * u[1] + k[2] * u[2] + k[3] * u[3]
}

/// Circular prograde gas four-velocity and exact g-factor at an equatorial crossing.
pub fn redshift(a: f64, hit: &Hit, camera_u: [f64; 4]) -> f64 {
    let pos = Vec3(hit.x, hit.y, 0.0);
    let g4 = g_cov(a, pos);
    let r = hit.r.max(a + 1e-8);
    let risco = isco_m(a);
    if r < risco {
        // Eulerian fallback velocity (documented approximation).
        let m = metric(a, pos);
        let ut = (1.0 + m.f).sqrt();
        let ue = [ut, -m.f * m.l.0 / ut, -m.f * m.l.1 / ut, -m.f * m.l.2 / ut];
        let kc = [-1.0, hit.p[0], hit.p[1], hit.p[2]];
        return (k_dot_u(kc, camera_u) / k_dot_u(kc, ue)).abs();
    }
    let omega = 1.0 / (r.powf(1.5) + a);
    let dphi = [-hit.y, hit.x, 0.0];
    let v = [1.0, dphi[0] * omega, dphi[1] * omega, dphi[2] * omega];
    let vv = inner(&g4, v, v).min(-1e-9);
    let ut = 1.0 / (-vv).sqrt();
    let ue = [ut * v[0], ut * v[1], ut * v[2], ut * v[3]];
    let kc = [-1.0, hit.p[0], hit.p[1], hit.p[2]];
    (k_dot_u(kc, camera_u) / k_dot_u(kc, ue)).abs()
}

/// Distant static-camera identity: g = 1 / (ut (1 - Omega Lz)).
pub fn redshift_identity(a: f64, hit: &Hit) -> f64 {
    let r = hit.r.max(a + 1e-8);
    let omega = 1.0 / (r.powf(1.5) + a);
    let pos = Vec3(hit.x, hit.y, 0.0);
    let g4 = g_cov(a, pos);
    let dphi = [-hit.y, hit.x, 0.0];
    let v = [1.0, dphi[0] * omega, dphi[1] * omega, dphi[2] * omega];
    let ut = 1.0 / (-inner(&g4, v, v)).sqrt();
    1.0 / (ut * (1.0 - omega * hit.lz))
}
