// Multithreaded CPU fallback. Same structure as the reference shader.
// Thick disk, jet and map views are not implemented here (documented approximation).
#include "cpu.hpp"

#include <algorithm>
#include <cmath>

namespace eh {

namespace {

struct V3 {
    float x = 0, y = 0, z = 0;
    V3() = default;
    V3(float a, float b, float c) : x(a), y(b), z(c) {}
    static V3 splat(float v) { return {v, v, v}; }
    float dot(const V3& o) const { return x * o.x + y * o.y + z * o.z; }
    V3 cross(const V3& o) const { return {y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x}; }
    float length() const { return std::sqrt(dot(*this)); }
    V3 normalized() const { float l = std::max(length(), 1e-20f); return {x / l, y / l, z / l}; }
    V3 fract() const { return {x - std::floor(x), y - std::floor(y), z - std::floor(z)}; }
    V3 floor() const { return {std::floor(x), std::floor(y), std::floor(z)}; }
    V3 operator+(const V3& o) const { return {x + o.x, y + o.y, z + o.z}; }
    V3 operator-(const V3& o) const { return {x - o.x, y - o.y, z - o.z}; }
    V3 operator*(float s) const { return {x * s, y * s, z * s}; }
    V3 operator*(const V3& o) const { return {x * o.x, y * o.y, z * o.z}; }
    V3 operator/(float s) const { return {x / s, y / s, z / s}; }
    V3 operator-() const { return {-x, -y, -z}; }
};

inline V3 mix(const V3& a, const V3& b, float t) { return a * (1 - t) + b * t; }
inline float mixf(float a, float b, float t) { return a * (1 - t) + b * t; }
inline float clampf(float x, float a, float b) { return std::max(a, std::min(b, x)); }
inline float smoothstepf(float e0, float e1, float x) {
    float t = clampf((x - e0) / (e1 - e0), 0, 1);
    return t * t * (3 - 2 * t);
}

float h31(V3 p) {
    p = (p * 0.3183099f + V3::splat(0.1f)).fract();
    p = p * 17.0f;
    float q = p.x * p.y * p.z * (p.x + p.y + p.z);
    return q - std::floor(q);
}

float n3(V3 x) {
    V3 i = x.floor(), f = x.fract();
    f = f * f * (V3::splat(3.0f) - f * 2.0f);
    float h000 = h31(i);
    float h100 = h31(i + V3(1, 0, 0));
    float h010 = h31(i + V3(0, 1, 0));
    float h110 = h31(i + V3(1, 1, 0));
    float h001 = h31(i + V3(0, 0, 1));
    float h101 = h31(i + V3(1, 0, 1));
    float h011 = h31(i + V3(0, 1, 1));
    float h111 = h31(i + V3(1, 1, 1));
    V3 a = mix(mix(V3::splat(h000), V3::splat(h100), f.x), mix(V3::splat(h010), V3::splat(h110), f.x), f.y);
    V3 b = mix(mix(V3::splat(h001), V3::splat(h101), f.x), mix(V3::splat(h011), V3::splat(h111), f.x), f.y);
    return mix(a, b, f.z).x;
}

float fbm(V3 p) {
    float a = 0.5f, s = 0;
    for (int i = 0; i < 4; i++) {
        s += a * n3(p);
        p = p * 2.03f + V3::splat(7.1f);
        a *= 0.5f;
    }
    return s;
}

V3 bb(float k) {
    float t = clampf(k, 1000.0f, 40000.0f) / 100.0f;
    float r = t <= 66.0f ? 1.0f : 1.292936f * std::pow(std::max(t - 60.0f, 1.0f), -0.1332047f);
    float g = t <= 66.0f ? 0.390081f * std::log(t) - 0.631841f
                         : 1.12989f * std::pow(std::max(t - 60.0f, 1.0f), -0.0755148f);
    float b;
    if (t >= 66.0f) b = 1.0f;
    else if (t <= 19.0f) b = 0.0f;
    else b = 0.543206f * std::log(std::max(t - 10.0f, 1.0f)) - 1.196254f;
    V3 c(clampf(r, 0, 1), clampf(g, 0, 1), clampf(b, 0, 1));
    return {std::pow(c.x, 2.2f), std::pow(c.y, 2.2f), std::pow(c.z, 2.2f)};
}

V3 starf(V3 d) {
    V3 c(0, 0, 0);
    for (int i = 0; i < 3; i++) {
        float sc = 60.0f + float(i) * 55.0f;
        V3 q = d * sc;
        V3 id = q.floor();
        V3 f = q.fract() - V3::splat(0.5f);
        float h = h31(id + V3::splat(float(i) * 13.0f));
        if (h > 0.93f) {
            V3 o = V3(h31(id + V3::splat(1.7f)), h31(id + V3::splat(3.1f)), h31(id + V3::splat(5.9f))) - V3::splat(0.5f);
            float s = 1.0f - smoothstepf(0.0f, 0.13f, (f - o * 0.6f).length());
            V3 tn = mix(V3(1.0f, 0.7f, 0.5f), V3(0.6f, 0.75f, 1.0f), h31(id + V3::splat(9.0f)));
            float boost = h > 0.99f ? 2.0f : 1.0f;
            c = c + tn * (s * (0.4f + 2.0f * std::fmod(h * 91.0f, 1.0f)) * boost);
        }
    }
    return c;
}

V3 sky(V3 d, float stars) {
    float b = d.dot(V3(0.35f, 0.8f, 0.3f).normalized());
    float m = std::exp(-b * b * 14.0f) * (0.25f + 0.9f * fbm(d * 5.0f));
    return (V3(0.55f, 0.5f, 0.7f) * (m * 0.22f) + V3(0.9f, 0.55f, 0.4f) * (m * m * 0.12f) + starf(d)) * stars;
}

}  // namespace

void cpu_dims(float render_scale, float aspect, int& out_w, int& out_h) {
    out_h = std::max(40, static_cast<int>(std::lround(200.0f * std::min(render_scale, 0.8f))));
    out_w = std::max(32, std::min(480, static_cast<int>(std::lround(float(out_h) * aspect))));
}

std::vector<uint8_t> render_cpu(const RenderParams& p, int cw, int ch) {
    std::vector<uint8_t> out(size_t(cw) * ch * 4, 0);
    const float wf = float(cw), hf = float(ch);
    const auto cam = p.camera_pos();
    const V3 ro(cam[0], cam[1], cam[2]);
    const V3 fwd = (-ro).normalized();
    const V3 rt = fwd.cross(V3(0, 1, 0)).normalized();
    const V3 up = rt.cross(fwd);
    const float f = 1.0f / std::tan(p.fov_deg * 0.017453292519943295f * 0.5f);
    const auto bv = p.beta();
    const V3 bvec(bv[0], bv[1], bv[2]);
    const float bm = bvec.length();
    const int steps = std::min(p.effective_steps(), 150);
    const float rh = p.rh(), rin = p.rin();
    const float rout = 13.0f;
    const float disk_on = p.disk ? 1.0f : 0.0f;
    const float stars = p.stars ? 1.0f : 0.0f;
    const float lens = p.lensing ? 1.0f : 0.0f;
    const float dop = p.doppler;
    const float br = p.brightness;
    const float t_k = p.temp;
    const float ph = p.phase;
    const bool hotspot = p.hotspot;
    const bool test_sky = p.test_sky;

#pragma omp parallel for schedule(dynamic, 4)
    for (int y = 0; y < ch; y++) {
        for (int x = 0; x < cw; x++) {
            const float uvx = ((float(x) + 0.5f) - 0.5f * wf) / hf;
            const float uvy = (0.5f * hf - (float(y) + 0.5f)) / hf;
            V3 v = (fwd * f + rt * uvx + up * uvy).normalized();
            V3 pos = ro;

            if (bm > 1e-4f) {
                V3 bh = bvec / bm;
                float pa = v.dot(bh);
                float gm = 1.0f / std::sqrt(1.0f - bm * bm);
                v = (bh * ((pa + bm) / (1.0f + bm * pa)) + (v - bh * pa) / (gm * (1.0f + bm * pa))).normalized();
            }

            V3 lvec = pos.cross(v);
            float h2 = lvec.dot(lvec) * lens;
            V3 col(0, 0, 0);
            float tr = 1.0f;
            bool hor = false;

            for (int i = 0; i < 420; i++) {
                if (i >= steps) break;
                float r = pos.length();
                if (r < rh) { hor = true; break; }
                if (r > 90.0f && pos.dot(v) > 0.0f) break;
                float dt = clampf(0.07f * (r - rh + 0.15f), 0.015f, 2.5f);
                V3 a = pos * (-1.5f * h2 / (r * r * r * r * r));
                a = a + v.cross((pos * (3.0f * pos.y / r) / r - V3(0, 1, 0)) / (r * r * r)) * (lens * p.spin * 0.5f);
                V3 vraw = v + a * dt;
                V3 vn = vraw.normalized();
                V3 pn = pos + vraw * dt;

                if (disk_on > 0.5f && !test_sky && pos.y * pn.y < 0.0f) {
                    float t = pos.y / (pos.y - pn.y);
                    V3 hp = mix(pos, pn, t);
                    float rr = std::sqrt(hp.x * hp.x + hp.z * hp.z);
                    if (rr > rh && rr < rout) {
                        float om = std::sqrt(0.5f / (rr * rr * rr));
                        float a2 = std::atan2(hp.z, hp.x) + ph * om;
                        float qx = rr * std::cos(a2);
                        float qz = rr * std::sin(a2);
                        float n = fbm(V3(qx * 1.6f, 0.3f, qz * 1.6f));
                        float bd = n3(V3(rr * 7.0f, 0.0f, 2.0f));
                        float dens = mixf(0.22f * std::exp(std::min(rr - rin, 0.0f) * 2.0f), 1.0f,
                                          smoothstepf(rin, rin + 0.5f, rr)) *
                                     (1.0f - smoothstepf(rout * 0.55f, rout, rr)) *
                                     (0.35f + 1.1f * n) * (0.7f + 0.6f * bd);
                        float tm = std::pow(rin / rr, 0.75f) *
                                   std::pow(1.0f - std::sqrt(std::min(rin / rr, 1.0f)) + 0.03f, 0.25f) * 2.05f;
                        float vk = std::min(std::sqrt(0.5f / rr), 0.8f);
                        V3 vel = V3(hp.z, 0.0f, -hp.x) / rr;
                        float d = std::sqrt(1.0f - vk * vk) / (1.0f + vk * vel.dot(vn));
                        float sh = mixf(1.0f, d, dop) * std::sqrt(std::max(1.0f - 1.0f / rr, 0.03f));
                        V3 hc = V3(std::cos(ph * 0.0632f), 0.0f, -std::sin(ph * 0.0632f)) * 5.0f;
                        V3 hd = V3(hp.x - hc.x, 0.0f, hp.z - hc.z);
                        float hotspot_f = hotspot ? 1.0f + 5.0f * std::exp(-hd.dot(hd) / 0.5f) : 1.0f;
                        V3 em = bb(t_k * tm * sh) * (std::pow(sh, 4.0f) * tm * tm * br * 2.6f *
                                                     (0.6f + 0.8f * n) * hotspot_f);
                        float al = clampf(dens * 0.9f, 0.0f, 1.0f);
                        col = col + em * (tr * al);
                        tr *= 1.0f - al * 0.9f;
                    }
                }

                pos = pn;
                v = vraw;
            }

            if (!hor) {
                if (test_sky) {
                    col = col + V3::splat(0.5f) * tr;
                } else {
                    col = col + sky(v.normalized(), stars) * tr;
                }
            }

            float cr, cg, cb;
            if (test_sky) {
                cr = col.x; cg = col.y; cb = col.z;
            } else {
                col = col * p.exposure;
                auto tm = [&](float c) {
                    float r = p.aces
                        ? clampf((c * (2.51f * c + 0.03f)) / (c * (2.43f * c + 0.59f) + 0.14f), 0.0f, 1.0f)
                        : 1.0f - std::exp(-c);
                    return std::pow(r, 1.0f / 2.2f);
                };
                float vig = 1.0f - 0.3f * (uvx * uvx + uvy * uvy);
                float frag_y = hf - (float(y) + 0.5f);
                float dither = (h31(V3(float(x) + 0.5f, frag_y, ph)) - 0.5f) / 255.0f;
                cr = clampf(tm(col.x) * vig + dither, 0.0f, 1.0f);
                cg = clampf(tm(col.y) * vig + dither, 0.0f, 1.0f);
                cb = clampf(tm(col.z) * vig + dither, 0.0f, 1.0f);
            }

            size_t o = (size_t(y) * cw + x) * 4;
            out[o + 0] = uint8_t(clampf(cr * 255.0f, 0, 255));
            out[o + 1] = uint8_t(clampf(cg * 255.0f, 0, 255));
            out[o + 2] = uint8_t(clampf(cb * 255.0f, 0, 255));
            out[o + 3] = 255;
        }
    }
    return out;
}

}  // namespace eh
