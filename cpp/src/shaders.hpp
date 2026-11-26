// GLSL 430 shader sources. The black-hole fragment shader is a hand port of
// shared/reference.glsl with three deliberate additions required by the spec:
//   * `testSky` (constant 0.5 sky, no tone map / vignette / dither),
//   * `view` map modes already present in the reference,
//   * the position step keeps the un-normalised velocity so angular momentum
//     is conserved and the shadow radius matches section 14 (see README).
#pragma once

namespace eh {

static const char* kFullscreenVS = R"GLSL(
#version 430 core
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
)GLSL";

static const char* kBlackHoleFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform vec2 R;
uniform vec3 C;
uniform float ph, fov, tK, br, dop, lens, ex, stars, steps, diskOn, rh, rin, spin, thick, jet, hs, aces, view, testSky;
uniform vec3 bv;

float h31(vec3 p) { p = fract(p * .3183099 + .1); p *= 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float n3(vec3 x) {
    vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f);
    return mix(mix(mix(h31(i), h31(i + vec3(1,0,0)), f.x), mix(h31(i + vec3(0,1,0)), h31(i + vec3(1,1,0)), f.x), f.y),
               mix(mix(h31(i + vec3(0,0,1)), h31(i + vec3(1,0,1)), f.x), mix(h31(i + vec3(0,1,1)), h31(i + vec3(1,1,1)), f.x), f.y), f.z);
}
float fbm(vec3 p) { float a = .5, s = 0.; for (int i = 0; i < 4; i++) { s += a * n3(p); p = p * 2.03 + 7.1; a *= .5; } return s; }

vec3 bb(float K) {
    float t = clamp(K, 1000., 40000.) / 100.; vec3 c;
    c.r = t <= 66. ? 1. : 1.292936 * pow(max(t - 60., 1.), -.1332047);
    c.g = t <= 66. ? (.390081 * log(t) - .631841) : 1.12989 * pow(max(t - 60., 1.), -.0755148);
    c.b = t >= 66. ? 1. : (t <= 19. ? 0. : (.543206 * log(max(t - 10., 1.)) - 1.196254));
    return pow(clamp(c, 0., 1.), vec3(2.2));
}

vec3 starf(vec3 d) {
    vec3 c = vec3(0);
    for (int i = 0; i < 3; i++) {
        float sc = 60. + float(i) * 55.; vec3 q = d * sc, id = floor(q), f = fract(q) - .5;
        float h = h31(id + float(i) * 13.);
        if (h > .93) {
            vec3 o = vec3(h31(id + 1.7), h31(id + 3.1), h31(id + 5.9)) - .5;
            float s = 1. - smoothstep(0., .13, length(f - o * .6));
            vec3 tn = mix(vec3(1., .7, .5), vec3(.6, .75, 1.), h31(id + 9.));
            c += tn * s * (.4 + 2. * fract(h * 91.)) * (h > .99 ? 2. : 1.);
        }
    }
    return c;
}
vec3 sky(vec3 d) {
    float b = dot(d, normalize(vec3(.35, .8, .3)));
    float m = exp(-b * b * 14.) * (.25 + .9 * fbm(d * 5.));
    return stars * (vec3(.55, .5, .7) * m * .22 + vec3(.9, .55, .4) * m * m * .12 + starf(d));
}

void main() {
    vec2 uv = (gl_FragCoord.xy - .5 * R) / R.y;
    vec3 ro = C, f = -normalize(ro), rt = normalize(cross(f, vec3(0, 1, 0))), up = cross(rt, f);
    vec3 v = normalize(f * fov + rt * uv.x + up * uv.y), p = ro;
    float bm = length(bv);
    if (bm > 1e-4) {
        vec3 bh = bv / bm; float pa = dot(v, bh), gm = 1. / sqrt(1. - bm * bm);
        v = normalize(bh * ((pa + bm) / (1. + bm * pa)) + (v - bh * pa) / (gm * (1. + bm * pa)));
    }
    vec3 L = cross(p, v); float h2 = dot(L, L) * lens;
    vec3 col = vec3(0); float tr = 1.; bool hor = false; const float rout = 13.;
    for (int i = 0; i < 420; i++) {
        if (float(i) >= steps) break;
        float r = length(p);
        if (r < rh) { hor = true; break; }
        if (r > 90. && dot(p, v) > 0.) break;
        float dt = clamp(.07 * (r - rh + .15), .015, 2.5);
        if (thick > .01 && r < rout + 2.) dt = min(dt, .22);
        vec3 a = -1.5 * h2 * p / (r * r * r * r * r);
        a += lens * spin * .5 * cross(v, (3. * p.y / r * p / r - vec3(0, 1, 0)) / (r * r * r));
        vec3 vraw = v + a * dt;          // un-normalised: conserves |p x v|
        vec3 vn = normalize(vraw);
        vec3 pn = p + vraw * dt;

        if (jet > 0. && testSky < .5) {
            float ay = abs(p.y), rho = length(p.xz), w = .12 * ay + .3;
            if (ay > rin * .6) {
                float Dj = .436 / (1. + .9 * sign(p.y) * vn.y);
                col += tr * vec3(.3, .5, 1.) * jet * exp(-rho * rho / (w * w)) / (1. + .3 * ay) * Dj * Dj * Dj * dt * .15;
            }
        }

        if (diskOn > .5 && thick > .01 && testSky < .5) {
            float rr = length(p.xz), H = thick * rr * .45 + .05, y2 = p.y / H;
            if (rr > rin * .7 && rr < rout && abs(y2) < 3.) {
                float om = sqrt(.5 / (rr * rr * rr)), a2 = atan(p.z, p.x) + ph * om;
                float n = fbm(vec3(rr * cos(a2) * 1.2, p.y * 2.5, rr * sin(a2) * 1.2));
                float dn = exp(-y2 * y2) * smoothstep(rin * .7, rin + .6, rr) * (1. - smoothstep(rout * .5, rout, rr)) * (.4 + 1.2 * n);
                float Tm = pow(rin / rr, .75), vk = min(sqrt(.5 / rr), .9);
                vec3 vel = vec3(p.z, 0., -p.x) / rr;
                float sh = mix(1., sqrt(1. - vk * vk) / (1. + vk * dot(vel, vn)), dop) * sqrt(max(1. - 1. / rr, .03));
                vec3 em = bb(tK * Tm * sh) * pow(sh, 4.) * Tm * Tm * br * 2.8;
                float al = 1. - exp(-dn * dt * 1.6);
                col += tr * al * em; tr *= 1. - al;
            }
        }

        if (diskOn > .5 && thick < .01 && p.y * pn.y < 0. && testSky < .5) {
            vec3 hp = mix(p, pn, p.y / (p.y - pn.y)); float rr = length(hp.xz);
            if (rr > rh && rr < rout) {
                float om = sqrt(.5 / (rr * rr * rr)), a2 = atan(hp.z, hp.x) + ph * om;
                vec2 q = rr * vec2(cos(a2), sin(a2));
                float n = fbm(vec3(q * 1.6, .3)), bd = n3(vec3(rr * 7., 0., 2.));
                float dens = mix(.22 * exp(min(rr - rin, 0.) * 2.), 1., smoothstep(rin, rin + .5, rr))
                           * (1. - smoothstep(rout * .55, rout, rr)) * (.35 + 1.1 * n) * (.7 + .6 * bd);
                float Tm = pow(rin / rr, .75) * pow(1. - sqrt(min(rin / rr, 1.)) + .03, .25) * 2.05;
                float vk = min(sqrt(.5 / rr), .8);
                vec3 vel = vec3(hp.z, 0., -hp.x) / rr;
                float D = sqrt(1. - vk * vk) / (1. + vk * dot(vel, vn));
                float sh = mix(1., D, dop) * sqrt(max(1. - 1. / rr, .03));
                vec2 hc = 5. * vec2(cos(ph * .0632), -sin(ph * .0632));
                vec3 em = bb(tK * Tm * sh) * pow(sh, 4.) * Tm * Tm * br * 2.6 * (.6 + .8 * n)
                        * (1. + hs * 5. * exp(-dot(hp.xz - hc, hp.xz - hc) / .5));
                if (view > .5) {
                    em = view < 1.5
                        ? mix(vec3(.1, .3, 1.), vec3(1., .2, .1), clamp((sh - .5) / 1., 0., 1.)) * (.4 + .6 * dens)
                        : bb(tK * Tm * sh) * (.4 + .6 * dens);
                }
                float al = clamp(dens * .9, 0., 1.);
                col += tr * al * em; tr *= 1. - al * .9;
            }
        }

        p = pn; v = vraw;
    }
    if (!hor) {
        if (testSky > .5) col += tr * vec3(.5);
        else col += tr * sky(normalize(v));
    }
    if (testSky > .5) { fragColor = vec4(col, 1.); return; }
    col *= ex;
    col = aces > .5 ? clamp((col * (2.51 * col + .03)) / (col * (2.43 * col + .59) + .14), 0., 1.) : 1. - exp(-col);
    col = pow(col, vec3(1. / 2.2));
    col *= 1. - .3 * dot(uv, uv);
    col += (h31(vec3(gl_FragCoord.xy, ph)) - .5) / 255.;
    fragColor = vec4(col, 1.);
}
)GLSL";

static const char* kBloomFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform sampler2D uSrc;
uniform vec2 uTexel;
void main() {
    vec2 uv = gl_FragCoord.xy * uTexel;
    vec3 c = vec3(0.);
    float wsum = 0.;
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            vec2 o = vec2(x, y);
            float w = exp(-dot(o, o) / 4.);
            c += texture(uSrc, uv + o * uTexel * 2.0).rgb * w;
            wsum += w;
        }
    }
    fragColor = vec4(c / wsum, 1.);
}
)GLSL";

static const char* kPresentFS = R"GLSL(
#version 430 core
out vec4 fragColor;
uniform sampler2D uMain;
uniform sampler2D uBloom;
uniform float uBloomStrength;
void main() {
    vec2 uv = gl_FragCoord.xy / vec2(textureSize(uMain, 0));
    vec3 c = texture(uMain, uv).rgb;
    c += texture(uBloom, uv).rgb * uBloomStrength;
    fragColor = vec4(c, 1.);
}
)GLSL";

}  // namespace eh
