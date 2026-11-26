// Event Horizon - WGSL port of shared/reference.glsl
// Uniform packing (8 x vec4, 128 bytes):
//   R.xy = render size          C.xyz = camera position
//   p0 = (phase, F, innerTempK, brightness)
//   p1 = (doppler, lensing, exposure, stars)
//   p2 = (effectiveSteps, diskOn, rh, rin)
//   p3 = (spin, thickness, jet, hotspot)
//   p4 = (aces, view, testSky, unused)
//   bv.xyz = observer beta

struct U {
    r_size: vec4<f32>,
    cam: vec4<f32>,
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    p3: vec4<f32>,
    p4: vec4<f32>,
    bv: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;

fn h31(p_in: vec3<f32>) -> f32 {
    var p = fract(p_in * 0.3183099 + 0.1);
    p = p * 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn n3(x: vec3<f32>) -> f32 {
    let i = floor(x);
    let f0 = fract(x);
    let f = f0 * f0 * (3.0 - 2.0 * f0);
    let a = mix(mix(h31(i), h31(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
                mix(h31(i + vec3<f32>(0.0, 1.0, 0.0)), h31(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y);
    let b = mix(mix(h31(i + vec3<f32>(0.0, 0.0, 1.0)), h31(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
                mix(h31(i + vec3<f32>(0.0, 1.0, 1.0)), h31(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y);
    return mix(a, b, f.z);
}

fn fbm(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var a = 0.5;
    var s = 0.0;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        s = s + a * n3(p);
        p = p * 2.03 + 7.1;
        a = a * 0.5;
    }
    return s;
}

fn bb(K: f32) -> vec3<f32> {
    let t = clamp(K, 1000.0, 40000.0) / 100.0;
    var c: vec3<f32>;
    c.r = select(1.292936 * pow(max(t - 60.0, 1.0), -0.1332047), 1.0, t <= 66.0);
    c.g = select(1.12989 * pow(max(t - 60.0, 1.0), -0.0755148), 0.390081 * log(t) - 0.631841, t <= 66.0);
    let cb_low = 0.543206 * log(max(t - 10.0, 1.0)) - 1.196254;
    let cb_mid = select(cb_low, 0.0, t <= 19.0);
    c.b = select(cb_mid, 1.0, t >= 66.0);
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

fn starf(d: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i: i32 = 0; i < 3; i = i + 1) {
        let sc = 60.0 + f32(i) * 55.0;
        let q = d * sc;
        let id = floor(q);
        let f = fract(q) - vec3<f32>(0.5);
        let h = h31(id + f32(i) * 13.0);
        if (h > 0.93) {
            let o = vec3<f32>(h31(id + 1.7), h31(id + 3.1), h31(id + 5.9)) - vec3<f32>(0.5);
            let s = 1.0 - smoothstep(0.0, 0.13, length(f - o * 0.6));
            let tn = mix(vec3<f32>(1.0, 0.7, 0.5), vec3<f32>(0.6, 0.75, 1.0), h31(id + 9.0));
            let boost = select(1.0, 2.0, h > 0.99);
            c = c + tn * s * (0.4 + 2.0 * fract(h * 91.0)) * boost;
        }
    }
    return c;
}

fn sky(d: vec3<f32>) -> vec3<f32> {
    let b = dot(d, normalize(vec3<f32>(0.35, 0.8, 0.3)));
    let m = exp(-b * b * 14.0) * (0.25 + 0.9 * fbm(d * 5.0));
    return u.p1.w * (vec3<f32>(0.55, 0.5, 0.7) * m * 0.22 + vec3<f32>(0.9, 0.55, 0.4) * m * m * 0.12 + starf(d));
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(pts[vi], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // @builtin(position) is top-left; flip to match GLSL's bottom-left gl_FragCoord.
    let frag = vec2<f32>(pos.x, u.r_size.y - pos.y);
    let uv = (frag - 0.5 * u.r_size.xy) / u.r_size.y;

    let ro = u.cam.xyz;
    let fwd = -normalize(ro);
    let rt = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fwd);
    var v = normalize(fwd * u.p0.y + rt * uv.x + up * uv.y);
    var p = ro;

    let bm = length(u.bv.xyz);
    if (bm > 1e-4) {
        let bh = u.bv.xyz / bm;
        let pa = dot(v, bh);
        let gm = 1.0 / sqrt(1.0 - bm * bm);
        v = normalize(bh * ((pa + bm) / (1.0 + bm * pa)) + (v - bh * pa) / (gm * (1.0 + bm * pa)));
    }

    let L = cross(p, v);
    let h2 = dot(L, L) * u.p1.y;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var hor = false;
    let rout = 13.0;
    let rh = u.p2.z;
    let rin = u.p2.w;

    for (var i: i32 = 0; i < 420; i = i + 1) {
        if (f32(i) >= u.p2.x) { break; }
        let r = length(p);
        if (r < rh) { hor = true; break; }
        if (r > 90.0 && dot(p, v) > 0.0) { break; }

        var dt = clamp(0.07 * (r - rh + 0.15), 0.015, 2.5);
        if (u.p3.y > 0.01 && r < rout + 2.0) { dt = min(dt, 0.22); }

        var a = -1.5 * h2 * p / (r * r * r * r * r);
        a = a + u.p1.y * u.p3.x * 0.5 * cross(v, (3.0 * p.y / r * p / r - vec3<f32>(0.0, 1.0, 0.0)) / (r * r * r));
        // NOTE: keep the un-normalized velocity for the position step. The reference's
        // `p += normalize(v + a*dt)*dt` loses angular momentum and inflates the shadow.
        let vraw = v + a * dt;
        let vn = normalize(vraw);
        let pn = p + vraw * dt;

        if (u.p3.z > 0.0 && u.p4.z < 0.5) {
            let ay = abs(p.y);
            let rho = length(p.xz);
            let w = 0.12 * ay + 0.3;
            if (ay > rin * 0.6) {
                let Dj = 0.436 / (1.0 + 0.9 * sign(p.y) * vn.y);
                col = col + tr * vec3<f32>(0.3, 0.5, 1.0) * u.p3.z * exp(-rho * rho / (w * w)) / (1.0 + 0.3 * ay) * Dj * Dj * Dj * dt * 0.15;
            }
        }

        if (u.p2.y > 0.5 && u.p3.y > 0.01 && u.p4.z < 0.5) {
            let rr = length(p.xz);
            let H = u.p3.y * rr * 0.45 + 0.05;
            let y2 = p.y / H;
            if (rr > rin * 0.7 && rr < rout && abs(y2) < 3.0) {
                let om = sqrt(0.5 / (rr * rr * rr));
                let a2 = atan2(p.z, p.x) + u.p0.x * om;
                let n = fbm(vec3<f32>(rr * cos(a2) * 1.2, p.y * 2.5, rr * sin(a2) * 1.2));
                let dn = exp(-y2 * y2) * smoothstep(rin * 0.7, rin + 0.6, rr) * (1.0 - smoothstep(rout * 0.5, rout, rr)) * (0.4 + 1.2 * n);
                let Tm = pow(rin / rr, 0.75);
                let vk = min(sqrt(0.5 / rr), 0.9);
                let vel = vec3<f32>(p.z, 0.0, -p.x) / rr;
                let sh = mix(1.0, sqrt(1.0 - vk * vk) / (1.0 + vk * dot(vel, vn)), u.p1.x) * sqrt(max(1.0 - 1.0 / rr, 0.03));
                let em = bb(u.p0.z * Tm * sh) * pow(sh, 4.0) * Tm * Tm * u.p0.w * 2.8;
                let al = 1.0 - exp(-dn * dt * 1.6);
                col = col + tr * al * em;
                tr = tr * (1.0 - al);
            }
        }

        if (u.p2.y > 0.5 && u.p3.y < 0.01 && p.y * pn.y < 0.0 && u.p4.z < 0.5) {
            let hp = mix(p, pn, p.y / (p.y - pn.y));
            let rr = length(hp.xz);
            if (rr > rh && rr < rout) {
                let om = sqrt(0.5 / (rr * rr * rr));
                let a2 = atan2(hp.z, hp.x) + u.p0.x * om;
                let q = rr * vec2<f32>(cos(a2), sin(a2));
                let n = fbm(vec3<f32>(q * 1.6, 0.3));
                let bd = n3(vec3<f32>(rr * 7.0, 0.0, 2.0));
                let dens = mix(0.22 * exp(min(rr - rin, 0.0) * 2.0), 1.0, smoothstep(rin, rin + 0.5, rr))
                    * (1.0 - smoothstep(rout * 0.55, rout, rr)) * (0.35 + 1.1 * n) * (0.7 + 0.6 * bd);
                let Tm = pow(rin / rr, 0.75) * pow(1.0 - sqrt(min(rin / rr, 1.0)) + 0.03, 0.25) * 2.05;
                let vk = min(sqrt(0.5 / rr), 0.8);
                let vel = vec3<f32>(hp.z, 0.0, -hp.x) / rr;
                let D = sqrt(1.0 - vk * vk) / (1.0 + vk * dot(vel, vn));
                let sh = mix(1.0, D, u.p1.x) * sqrt(max(1.0 - 1.0 / rr, 0.03));
                let hc = 5.0 * vec2<f32>(cos(u.p0.x * 0.0632), -sin(u.p0.x * 0.0632));
                var em = bb(u.p0.z * Tm * sh) * pow(sh, 4.0) * Tm * Tm * u.p0.w * 2.6 * (0.6 + 0.8 * n)
                    * (1.0 + u.p3.w * 5.0 * exp(-dot(hp.xz - hc, hp.xz - hc) / 0.5));
                if (u.p4.y > 0.5) {
                    if (u.p4.y < 1.5) {
                        em = mix(vec3<f32>(0.1, 0.3, 1.0), vec3<f32>(1.0, 0.2, 0.1), clamp((sh - 0.5) / 1.0, 0.0, 1.0)) * (0.4 + 0.6 * dens);
                    } else {
                        em = bb(u.p0.z * Tm * sh) * (0.4 + 0.6 * dens);
                    }
                }
                let al = clamp(dens * 0.9, 0.0, 1.0);
                col = col + tr * al * em;
                tr = tr * (1.0 - al * 0.9);
            }
        }

        p = pn;
        v = vraw;
    }

    if (!hor) {
        if (u.p4.z > 0.5) {
            col = col + tr * vec3<f32>(0.5);
        } else {
            col = col + tr * sky(normalize(v));
        }
    }

    if (u.p4.z > 0.5) {
        return vec4<f32>(col, 1.0);
    }

    col = col * u.p1.z;
    if (u.p4.x > 0.5) {
        col = clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    } else {
        col = vec3<f32>(1.0) - exp(-col);
    }
    col = pow(col, vec3<f32>(1.0 / 2.2));
    col = col * (1.0 - 0.3 * dot(uv, uv));
    col = col + (h31(vec3<f32>(frag, u.p0.x)) - 0.5) / 255.0;
    return vec4<f32>(col, 1.0);
}
