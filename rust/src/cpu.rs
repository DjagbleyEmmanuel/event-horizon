//! Multithreaded CPU fallback renderer.
//! Same structure as the reference shader; thick disk, jet and map views are not
//! implemented here (documented approximation). Thin disk, lensing, spin term,
//! Doppler/redshift, hot spot, starfield and tone mapping are supported.

use crate::params::RenderParams;
use rayon::prelude::*;

#[derive(Copy, Clone, Debug)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn splat(v: f32) -> Self {
        Self::new(v, v, v)
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn normalize(self) -> Self {
        self / self.length().max(1e-20)
    }
    pub fn fract(self) -> Self {
        Self::new(
            self.x - self.x.floor(),
            self.y - self.y.floor(),
            self.z - self.z.floor(),
        )
    }
    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor(), self.z.floor())
    }
    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
}

impl std::ops::Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl std::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl std::ops::Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
}
impl std::ops::Mul<V3> for V3 {
    type Output = V3;
    fn mul(self, o: V3) -> V3 {
        V3::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl std::ops::Div<f32> for V3 {
    type Output = V3;
    fn div(self, s: f32) -> V3 {
        V3::new(self.x / s, self.y / s, self.z / s)
    }
}
impl std::ops::Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        V3::new(-self.x, -self.y, -self.z)
    }
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    a * (1.0 - t) + b * t
}

fn mixf(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn clampf(x: f32, a: f32, b: f32) -> f32 {
    x.max(a).min(b)
}

#[allow(clippy::approx_constant)]
fn h31(p_in: V3) -> f32 {
    let mut p = (p_in * 0.3183099 + V3::splat(0.1)).fract();
    p = p * 17.0;
    (p.x * p.y * p.z * (p.x + p.y + p.z)).fract()
}

fn n3(x: V3) -> f32 {
    let i = x.floor();
    let f0 = x.fract();
    let f = f0 * f0 * (V3::splat(3.0) - f0 * 2.0);
    let h000 = h31(i);
    let h100 = h31(i + V3::new(1.0, 0.0, 0.0));
    let h010 = h31(i + V3::new(0.0, 1.0, 0.0));
    let h110 = h31(i + V3::new(1.0, 1.0, 0.0));
    let h001 = h31(i + V3::new(0.0, 0.0, 1.0));
    let h101 = h31(i + V3::new(1.0, 0.0, 1.0));
    let h011 = h31(i + V3::new(0.0, 1.0, 1.0));
    let h111 = h31(i + V3::new(1.0, 1.0, 1.0));
    let a = mix(
        mix(V3::splat(h000), V3::splat(h100), f.x),
        mix(V3::splat(h010), V3::splat(h110), f.x),
        f.y,
    );
    let b = mix(
        mix(V3::splat(h001), V3::splat(h101), f.x),
        mix(V3::splat(h011), V3::splat(h111), f.x),
        f.y,
    );
    mix(a, b, f.z).x
}

fn fbm(p_in: V3) -> f32 {
    let mut p = p_in;
    let mut a = 0.5;
    let mut s = 0.0;
    for _ in 0..4 {
        s += a * n3(p);
        p = p * 2.03 + V3::splat(7.1);
        a *= 0.5;
    }
    s
}

fn bb(k: f32) -> V3 {
    let t = clampf(k, 1000.0, 40000.0) / 100.0;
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
    let c = V3::new(
        clampf(r, 0.0, 1.0),
        clampf(g, 0.0, 1.0),
        clampf(b, 0.0, 1.0),
    );
    V3::new(c.x.powf(2.2), c.y.powf(2.2), c.z.powf(2.2))
}

fn starf(d: V3) -> V3 {
    let mut c = V3::splat(0.0);
    for i in 0..3 {
        let sc = 60.0 + i as f32 * 55.0;
        let q = d * sc;
        let id = q.floor();
        let f = q.fract() - V3::splat(0.5);
        let h = h31(id + V3::splat(i as f32 * 13.0));
        if h > 0.93 {
            let o = V3::new(
                h31(id + V3::splat(1.7)),
                h31(id + V3::splat(3.1)),
                h31(id + V3::splat(5.9)),
            ) - V3::splat(0.5);
            let s = 1.0 - smoothstep(0.0, 0.13, (f - o * 0.6).length());
            let tn = mix(
                V3::new(1.0, 0.7, 0.5),
                V3::new(0.6, 0.75, 1.0),
                h31(id + V3::splat(9.0)),
            );
            let boost = if h > 0.99 { 2.0 } else { 1.0 };
            c = c + tn * (s * (0.4 + 2.0 * (h * 91.0).fract()) * boost);
        }
    }
    c
}

fn sky(d: V3, stars: f32) -> V3 {
    let b = d.dot(V3::new(0.35, 0.8, 0.3).normalize());
    let m = (-b * b * 14.0).exp() * (0.25 + 0.9 * fbm(d * 5.0));
    (V3::new(0.55, 0.5, 0.7) * (m * 0.22) + V3::new(0.9, 0.55, 0.4) * (m * m * 0.12) + starf(d))
        * stars
}

pub fn cpu_dims(render_scale: f32, aspect: f32) -> (usize, usize) {
    let ch = (200.0 * render_scale.min(0.8)).round().max(40.0) as usize;
    let cw = ((ch as f32 * aspect).round() as usize).clamp(32, 480);
    (cw, ch)
}

pub fn render_cpu(p: &RenderParams, cw: usize, ch: usize) -> Vec<u8> {
    let mut out = vec![0u8; cw * ch * 4];
    let wf = cw as f32;
    let hf = ch as f32;
    let cam = p.camera_pos();
    let ro = V3::new(cam[0], cam[1], cam[2]);
    let fwd = -ro.normalize();
    let rt = fwd.cross(V3::new(0.0, 1.0, 0.0)).normalize();
    let up = rt.cross(fwd);
    let f = 1.0 / (p.fov_deg.to_radians() * 0.5).tan();
    let bv = p.beta();
    let bvec = V3::new(bv[0], bv[1], bv[2]);
    let bm = bvec.length();
    let steps = (p.effective_steps() as f32).min(150.0) as usize;
    let rh = p.rh();
    let rin = p.rin();
    let rout = 13.0f32;
    let disk_on = if p.disk { 1.0 } else { 0.0 };
    let stars = if p.stars { 1.0 } else { 0.0 };
    let lens = if p.lensing { 1.0 } else { 0.0 };
    let dop = p.doppler;
    let br = p.brightness;
    let t_k = p.temp;
    let ph = p.phase;

    let mut work = || {
        out.par_chunks_mut(cw * 4).enumerate().for_each(|(y, row)| {
            for x in 0..cw {
                let uvx = ((x as f32 + 0.5) - 0.5 * wf) / hf;
                let uvy = (0.5 * hf - (y as f32 + 0.5)) / hf;
                let mut v = (fwd * f + rt * uvx + up * uvy).normalize();
                let mut pos = ro;

                if bm > 1e-4 {
                    let bh = bvec / bm;
                    let pa = v.dot(bh);
                    let gm = 1.0 / (1.0 - bm * bm).sqrt();
                    v = (bh * ((pa + bm) / (1.0 + bm * pa))
                        + (v - bh * pa) / (gm * (1.0 + bm * pa)))
                        .normalize();
                }

                let lvec = pos.cross(v);
                let h2 = lvec.dot(lvec) * lens;
                let mut col = V3::splat(0.0);
                let mut tr = 1.0f32;
                let mut hor = false;

                for i in 0..420usize {
                    if i >= steps {
                        break;
                    }
                    let r = pos.length();
                    if r < rh {
                        hor = true;
                        break;
                    }
                    if r > 90.0 && pos.dot(v) > 0.0 {
                        break;
                    }
                    let dt = clampf(0.07 * (r - rh + 0.15), 0.015, 2.5);
                    let mut a = pos * (-1.5 * h2 / (r * r * r * r * r));
                    a = a + v.cross(
                        (pos * (3.0 * pos.y / r) / r - V3::new(0.0, 1.0, 0.0)) / (r * r * r),
                    ) * (lens * p.spin * 0.5);
                    let vraw = v + a * dt;
                    let vn = vraw.normalize();
                    let pn = pos + vraw * dt;

                    if disk_on > 0.5 && !p.test_sky && pos.y * pn.y < 0.0 {
                        let t = pos.y / (pos.y - pn.y);
                        let hp = mix(pos, pn, t);
                        let rr = (hp.x * hp.x + hp.z * hp.z).sqrt();
                        if rr > rh && rr < rout {
                            let om = (0.5 / (rr * rr * rr)).sqrt();
                            let a2 = hp.z.atan2(hp.x) + ph * om;
                            let qx = rr * a2.cos();
                            let qz = rr * a2.sin();
                            let n = fbm(V3::new(qx * 1.6, 0.3, qz * 1.6));
                            let bd = n3(V3::new(rr * 7.0, 0.0, 2.0));
                            let dens = mixf(
                                0.22 * (2.0 * (rr - rin).min(0.0)).exp(),
                                1.0,
                                smoothstep(rin, rin + 0.5, rr),
                            ) * (1.0 - smoothstep(rout * 0.55, rout, rr))
                                * (0.35 + 1.1 * n)
                                * (0.7 + 0.6 * bd);
                            let tm = (rin / rr).powf(0.75)
                                * (1.0 - (rin / rr).min(1.0).sqrt() + 0.03).powf(0.25)
                                * 2.05;
                            let vk = (0.5 / rr).sqrt().min(0.8);
                            let vel = V3::new(hp.z, 0.0, -hp.x) / rr;
                            let d = (1.0 - vk * vk).sqrt() / (1.0 + vk * vel.dot(vn));
                            let sh = mixf(1.0, d, dop) * (1.0 - 1.0 / rr).max(0.03).sqrt();
                            let hc = V3::new((ph * 0.0632).cos(), 0.0, -(ph * 0.0632).sin()) * 5.0;
                            let hd = V3::new(hp.x - hc.x, 0.0, hp.z - hc.z);
                            let hotspot = if p.hotspot {
                                1.0 + 5.0 * (-hd.dot(hd) / 0.5).exp()
                            } else {
                                1.0
                            };
                            let em = bb(t_k * tm * sh)
                                * (sh.powf(4.0) * tm * tm * br * 2.6 * (0.6 + 0.8 * n) * hotspot);
                            let al = clampf(dens * 0.9, 0.0, 1.0);
                            col = col + em * (tr * al);
                            tr *= 1.0 - al * 0.9;
                        }
                    }

                    pos = pn;
                    v = vraw;
                }

                if !hor {
                    if p.test_sky {
                        col = col + V3::splat(0.5) * tr;
                    } else {
                        col = col + sky(v.normalize(), stars) * tr;
                    }
                }

                let (mut cr, mut cg, mut cb);
                if p.test_sky {
                    cr = col.x;
                    cg = col.y;
                    cb = col.z;
                } else {
                    col = col * p.exposure;
                    let tm = |c: f32| {
                        let c = if p.aces {
                            clampf(
                                (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14),
                                0.0,
                                1.0,
                            )
                        } else {
                            1.0 - (-c).exp()
                        };
                        c.powf(1.0 / 2.2)
                    };
                    let vig = 1.0 - 0.3 * (uvx * uvx + uvy * uvy);
                    let frag_y = hf - (y as f32 + 0.5);
                    let dither = (h31(V3::new(x as f32 + 0.5, frag_y, ph)) - 0.5) / 255.0;
                    cr = (tm(col.x) * vig + dither).clamp(0.0, 1.0);
                    cg = (tm(col.y) * vig + dither).clamp(0.0, 1.0);
                    cb = (tm(col.z) * vig + dither).clamp(0.0, 1.0);
                }

                let o = x * 4;
                row[o] = (cr * 255.0).round().clamp(0.0, 255.0) as u8;
                row[o + 1] = (cg * 255.0).round().clamp(0.0, 255.0) as u8;
                row[o + 2] = (cb * 255.0).round().clamp(0.0, 255.0) as u8;
                row[o + 3] = 255;
            }
        });
    };
    crate::params::with_thread_budget(p.cpu_threads, work);

    out
}
