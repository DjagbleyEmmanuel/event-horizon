// Kerr null-geodesic ray tracer in WGSL (compute). Port of shared/reference_v2.glsl, formula for formula.
// Outgoing Kerr-Schild chart (M = 1). One thread per pixel; writes 2 x vec4<f32> per pixel (top-down rows):
//   out[2i]   = (r, g, b, order_count + 100 * captured)
//   out[2i+1] = (L_total, L_order0, L_order1, L_order2plus)
struct U {
  rsz: vec4<f32>,      // W, H, 0, 0
  camPos: vec4<f32>,
  camU: vec4<f32>, camEf: vec4<f32>, camEr: vec4<f32>, camEu: vec4<f32>,
  p0: vec4<f32>,       // A, RPLUS, RISCO, F
  p1: vec4<f32>,       // EPS, STEPS, TSIM, SIGMA
  p2: vec4<f32>,       // CORR, NFL, RINGB, BR
  p3: vec4<f32>,       // TK, DOP, ROUT, DISKON
  p4: vec4<f32>,       // SPOTON, RK, VIEW, SKYMODE
  spot: vec4<f32>,
  jit: vec4<f32>,
  fl: array<vec4<f32>, 32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read_write> outbuf: array<vec4<f32>>;

const CH: f32 = -1.0;

fn pcg3(v: vec3<u32>) -> u32 {
  var w = v * 1664525u + vec3<u32>(1013904223u);
  w.x += w.y * w.z; w.y += w.z * w.x; w.z += w.x * w.y;
  w = w ^ (w >> vec3<u32>(16u));
  w.x += w.y * w.z; w.y += w.z * w.x; w.z += w.x * w.y;
  return w.x;
}
fn hv(c: vec3<i32>) -> f32 { return f32(pcg3(bitcast<vec3<u32>>(c))) * (1.0 / 4294967296.0); }
fn vn3(x: vec3<f32>) -> f32 {
  let i = floor(x); var f = fract(x); f = f * f * (3.0 - 2.0 * f); let c = vec3<i32>(i);
  return mix(mix(mix(hv(c), hv(c + vec3<i32>(1,0,0)), f.x), mix(hv(c + vec3<i32>(0,1,0)), hv(c + vec3<i32>(1,1,0)), f.x), f.y),
             mix(mix(hv(c + vec3<i32>(0,0,1)), hv(c + vec3<i32>(1,0,1)), f.x), mix(hv(c + vec3<i32>(0,1,1)), hv(c + vec3<i32>(1,1,1)), f.x), f.y), f.z);
}
fn fbm3(p0: vec3<f32>) -> f32 {
  var p = p0; var a = 0.5; var s = 0.0;
  for (var i = 0; i < 4; i++) { s += a * vn3(p); p = p * 2.03 + vec3<f32>(7.1); a *= 0.5; }
  return s;
}
fn bb(K: f32) -> vec3<f32> {
  let t = clamp(K, 1000.0, 40000.0) / 100.0; let p = max(t - 60.0, 1.0);
  let r = select(1.292936 * pow(p, -0.1332047), 1.0, t <= 66.0);
  let g = select(1.12989 * pow(p, -0.0755148), 0.390081 * log(t) - 0.631841, t <= 66.0);
  let b = select(select(0.543206 * log(max(t - 10.0, 1.0)) - 1.196254, 0.0, t <= 19.0), 1.0, t >= 66.0);
  return pow(clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}
fn sstep(e0: f32, e1: f32, x: f32) -> f32 { let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn omegaK(r: f32) -> f32 { return 1.0 / (pow(r, 1.5) + u.p0.x); }
fn wrapPi(x: f32) -> f32 { return atan2(sin(x), cos(x)); }

fn rOf(p: vec3<f32>) -> f32 {
  let A = u.p0.x; let q = dot(p, p) - A * A;
  let r2 = 0.5 * q + sqrt(0.25 * q * q + A * A * p.z * p.z);
  return sqrt(max(r2, 1e-12));
}
struct MF { r: f32, f: f32, l: vec3<f32> };
fn metricF(p: vec3<f32>) -> MF {
  let A = u.p0.x; let r = rOf(p); let d = r * r * r * r + A * A * p.z * p.z; let f = 2.0 * r * r * r / d;
  let den = r * r + A * A; let aa = CH * A;
  return MF(r, f, vec3<f32>((r * p.x + aa * p.y) / den, (r * p.y - aa * p.x) / den, p.z / r));
}
struct RH { dx: vec3<f32>, dp: vec3<f32>, dt: f32 };
fn rhs(x: vec3<f32>, p: vec3<f32>) -> RH {
  let A = u.p0.x; let m = metricF(x); let r = m.r; let f = m.f; let l = m.l;
  let d = r * r * r * r + A * A * x.z * x.z; let den = r * r + A * A; let aa = CH * A;
  let dr = vec3<f32>(r * r * r * x.x / d, r * r * r * x.y / d, r * den * x.z / d);
  let dd = 4.0 * r * r * r * dr + vec3<f32>(0.0, 0.0, 2.0 * A * A * x.z);
  let df = (6.0 * r * r * dr * d - 2.0 * r * r * r * dd) / (d * d);
  let nx = r * x.x + aa * x.y; let ny = r * x.y - aa * x.x;
  let dlx = ((dr * x.x + r * vec3<f32>(1.0,0.0,0.0) + aa * vec3<f32>(0.0,1.0,0.0)) * den - nx * 2.0 * r * dr) / (den * den);
  let dly = ((dr * x.y + r * vec3<f32>(0.0,1.0,0.0) - aa * vec3<f32>(1.0,0.0,0.0)) * den - ny * 2.0 * r * dr) / (den * den);
  let dlz = vec3<f32>(0.0, 0.0, 1.0) / r - x.z * dr / (r * r);
  let q = CH + dot(l, p);
  return RH(p - f * q * l, 0.5 * q * q * df + f * q * (p.x * dlx + p.y * dly + p.z * dlz), 1.0 + CH * f * q);
}
struct ST { x: vec3<f32>, p: vec3<f32>, t: f32 };
fn step4(s: ST, h: f32) -> ST {
  let k1 = rhs(s.x, s.p);
  let k2 = rhs(s.x + 0.5 * h * k1.dx, s.p + 0.5 * h * k1.dp);
  let k3 = rhs(s.x + 0.5 * h * k2.dx, s.p + 0.5 * h * k2.dp);
  let k4 = rhs(s.x + h * k3.dx, s.p + h * k3.dp);
  return ST(s.x + h * (k1.dx + 2.0 * k2.dx + 2.0 * k3.dx + k4.dx) / 6.0,
            s.p + h * (k1.dp + 2.0 * k2.dp + 2.0 * k3.dp + k4.dp) / 6.0,
            s.t + h * (k1.dt + 2.0 * k2.dt + 2.0 * k3.dt + k4.dt) / 6.0);
}
fn step2(s: ST, h: f32) -> ST {
  let k1 = rhs(s.x, s.p);
  let k2 = rhs(s.x + 0.5 * h * k1.dx, s.p + 0.5 * h * k1.dp);
  return ST(s.x + h * k2.dx, s.p + h * k2.dp, s.t + h * k2.dt);
}

fn emissivity(r: f32, phi: f32, te: f32) -> f32 {
  let SIGMA = u.p1.w; let CORR = u.p2.x; let NFL = u.p2.y;
  let om = omegaK(r); let php = phi - om * te;
  let q = vec3<f32>(r * cos(php) / CORR, r * sin(php) / CORR, te * 0.02);
  var tot = exp(SIGMA * (2.0 * fbm3(q) - 1.0) - 0.5 * SIGMA * SIGMA);
  for (var i = 0; i < 16; i++) {
    if (f32(i) >= NFL) { break; }
    let a0 = u.fl[2 * i]; let a1 = u.fl[2 * i + 1];
    let dt = te - a0.z;
    if (dt < 0.0) { continue; }
    let dphi = wrapPi(phi - a0.y - om * dt);
    let env = (1.0 - exp(-dt / a1.x)) * exp(-dt / a1.y);
    let e1 = (r - a0.x) / a1.z; let e2 = dphi / a1.w;
    tot += a0.w * env * exp(-0.5 * e1 * e1 - 0.5 * e2 * e2);
  }
  if (u.p4.x > 0.5) {
    let sp = u.spot;
    let dphi = wrapPi(phi - sp.y - omegaK(sp.x) * te); let sg = sp.z / sp.x;
    let e1 = (r - sp.x) / sp.z; let e2 = dphi / sg;
    tot += sp.w * exp(-0.5 * e1 * e1 - 0.5 * e2 * e2);
  }
  return tot;
}

fn skyColor(dK: vec3<f32>) -> vec3<f32> {
  let mode = i32(u.p4.w);
  if (mode == 1) { return vec3<f32>(0.5); }
  if (mode == 2) { return vec3<f32>(0.0); }
  let d = vec3<f32>(dK.x, dK.z, -dK.y);
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i++) {
    let sc = 60.0 + f32(i) * 55.0; let q = d * sc; let id = vec3<i32>(floor(q)); let f = fract(q) - 0.5;
    let h = hv(id + vec3<i32>(i * 13));
    if (h > 0.93) {
      let o = vec3<f32>(hv(id + vec3<i32>(1)), hv(id + vec3<i32>(3)), hv(id + vec3<i32>(5))) - 0.5;
      let s = 1.0 - sstep(0.0, 0.13, length(f - o * 0.6));
      c += mix(vec3<f32>(1.0, 0.7, 0.5), vec3<f32>(0.6, 0.75, 1.0), hv(id + vec3<i32>(9))) * s * (0.4 + 2.0 * fract(h * 91.0)) * select(1.0, 2.0, h > 0.99);
    }
  }
  let b = dot(d, normalize(vec3<f32>(0.35, 0.8, 0.3)));
  let m = exp(-b * b * 14.0) * (0.25 + 0.9 * fbm3(d * 5.0));
  return c + vec3<f32>(0.55, 0.5, 0.7) * m * 0.22 + vec3<f32>(0.9, 0.55, 0.4) * m * m * 0.12;
}

struct PO { a: vec4<f32>, b: vec4<f32> };
// Per-pixel entry usable from a compute OR fragment shader. fx, fy = pixel centre in GL convention (origin bottom-left, +0.5 centred).
fn trace_pixel(fx: f32, fy: f32) -> PO {
  let A = u.p0.x; let RPLUS = u.p0.y; let RISCO = u.p0.z; let F = u.p0.w;
  let EPS = u.p1.x; let STEPS = u.p1.y; let TSIM = u.p1.z;
  let RINGB = u.p2.z; let BR = u.p2.w;
  let TK = u.p3.x; let DOP = u.p3.y; let ROUT = u.p3.z; let DISKON = u.p3.w;
  let RK = i32(u.p4.y); let VIEW = i32(u.p4.z);
  let uu = (fx - 0.5 * u.rsz.x) / u.rsz.y; let ww = (fy - 0.5 * u.rsz.y) / u.rsz.y;
  let n = (F * u.camEf + uu * u.camEr + ww * u.camEu) / sqrt(F * F + uu * uu + ww * ww);
  let k = u.camU - n;
  let camPos = u.camPos.xyz;
  let m0 = metricF(camPos);
  let s0 = CH * k.x + dot(m0.l, k.yzw);
  let kt = -k.x + m0.f * CH * s0;
  var st = ST(camPos, (k.yzw + m0.f * m0.l * s0) * (-1.0 / kt), 0.0);
  var col = vec3<f32>(0.0); var tr = 1.0; var hor = false; var esc = false; var ord = 0;
  var L = vec4<f32>(0.0);
  for (var i = 0; i < 4000; i++) {
    if (f32(i) >= STEPS) { break; }
    let r = rOf(st.x);
    if (r < RPLUS + 0.01) { hor = true; break; }
    if (r > 120.0) { let dd = rhs(st.x, st.p); if (dot(st.x, dd.dx) < 0.0) { esc = true; break; } }
    let h = -min(clamp(EPS * max(r - RPLUS, 0.05), 1e-5, 0.1 * r), 0.5);
    var s1: ST;
    if (RK == 2) { s1 = step2(st, h); } else { s1 = step4(st, h); }
    if (rOf(s1.x) < RPLUS + 0.01) { hor = true; break; }
    if (st.x.z * s1.x.z < 0.0) {
      let ta = st.x.z / (st.x.z - s1.x.z);
      let hx = st.x + (s1.x - st.x) * ta; let hp = st.p + (s1.p - st.p) * ta; let ht = st.t + (s1.t - st.t) * ta;
      let rr = length(hx.xy);
      if (rr > A) {
        let rh = sqrt(rr * rr - A * A);
        let lz = hx.x * hp.y - hx.y * hp.x;
        if (DISKON > 0.5 && rh > RPLUS && rh < ROUT) {
          let mq = metricF(vec3<f32>(hx.xy, 0.0)); let fq = mq.f; let lq = mq.l;
          var g: f32;
          if (rh >= RISCO) {
            let om = omegaK(rh);
            let e = CH + om * (hx.x * lq.y - hx.y * lq.x);
            let gvv = -1.0 + om * om * rr * rr + fq * e * e;
            let ut = 1.0 / sqrt(max(-gvv, 1e-9));
            g = u.camU.x / (ut * (1.0 - om * lz));
          } else {
            let ut = sqrt(1.0 + fq); let ui = -CH * fq * lq / ut;
            g = u.camU.x / (ut - dot(ui, hp));
          }
          let ge = pow(max(abs(g), 1e-6), DOP);
          let tm = pow(RISCO / rh, 0.75) * pow(1.0 - sqrt(min(RISCO / rh, 1.0)) + 0.03, 0.25) * 2.05;
          let ss = sstep(RISCO, RISCO + 1.0, rh);
          let dens = (0.22 * exp(min(rh - RISCO, 0.0) * 2.0) * (1.0 - ss) + ss) * (1.0 - sstep(ROUT * 0.55, ROUT, rh));
          let phi = atan2(hx.y, hx.x); let te = TSIM + ht;
          let emis = emissivity(rh, phi, te);
          let bbc = bb(TK * tm * ge);
          var em = bbc * (pow(ge, 4.0) * tm * tm * BR * 2.6 * emis);
          if (VIEW == 1) {
            em = mix(vec3<f32>(0.1, 0.3, 1.0), vec3<f32>(1.0, 0.2, 0.1), clamp((ge - 0.5) / 1.0, 0.0, 1.0)) * (0.4 + 0.6 * dens);
          } else if (VIEW == 2) {
            em = bbc * (0.4 + 0.6 * dens);
          } else if (VIEW == 3) {
            var oc = vec3<f32>(0.4, 1.0, 0.4);
            if (ord == 0) { oc = vec3<f32>(1.0, 0.7, 0.4); } else if (ord == 1) { oc = vec3<f32>(0.3, 0.9, 1.0); } else if (ord == 2) { oc = vec3<f32>(1.0, 0.3, 1.0); }
            em = oc * (0.4 + 0.6 * dens);
          }
          let alpha = clamp(dens * 0.9, 0.0, 1.0);
          let boost = select(1.0, RINGB, ord >= 1);
          let contrib = tr * alpha * em * boost;
          col += contrib;
          let lm = dot(contrib, vec3<f32>(0.2126, 0.7152, 0.0722));
          L.x += lm;
          if (ord == 0) { L.y += lm; } else if (ord == 1) { L.z += lm; } else { L.w += lm; }
          tr *= 1.0 - alpha * 0.9;
        }
        ord += 1;
      }
    }
    st = s1;
  }
  if (!hor && !esc) { if (rOf(st.x) < 6.0) { hor = true; } }
  if (!hor) {
    let dd = rhs(st.x, st.p);
    col += tr * skyColor(normalize(-dd.dx));
  }
  return PO(vec4<f32>(col, f32(ord) + select(0.0, 100.0, hor)), vec4<f32>(L.x, L.y, L.z, L.w));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let W = u32(u.rsz.x); let H = u32(u.rsz.y);
  if (gid.x >= W || gid.y >= H) { return; }
  let po = trace_pixel(f32(gid.x) + 0.5 + u.jit.x, f32(H - 1u - gid.y) + 0.5 + u.jit.y);
  let idx = gid.y * W + gid.x;
  outbuf[2u * idx] = po.a;
  outbuf[2u * idx + 1u] = po.b;
}
