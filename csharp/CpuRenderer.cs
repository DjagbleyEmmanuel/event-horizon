// Multithreaded CPU fallback (Parallel.For over rows). Thick disk, jet and map
// views are not implemented here (documented approximation).
using System.Threading.Tasks;

namespace EventHorizon;

internal static class CpuRenderer
{
    readonly struct V3
    {
        public readonly float X, Y, Z;
        public V3(float x, float y, float z) { X = x; Y = y; Z = z; }
        public static V3 S(float v) => new V3(v, v, v);
        public float Dot(V3 o) => X * o.X + Y * o.Y + Z * o.Z;
        public V3 Cross(V3 o) => new V3(Y * o.Z - Z * o.Y, Z * o.X - X * o.Z, X * o.Y - Y * o.X);
        public float Len() => MathF.Sqrt(Dot(this));
        public V3 Norm() { float l = MathF.Max(Len(), 1e-20f); return new V3(X / l, Y / l, Z / l); }
        public V3 Frac() => new V3(X - MathF.Floor(X), Y - MathF.Floor(Y), Z - MathF.Floor(Z));
        public V3 Floor() => new V3(MathF.Floor(X), MathF.Floor(Y), MathF.Floor(Z));
        public static V3 operator +(V3 a, V3 b) => new V3(a.X + b.X, a.Y + b.Y, a.Z + b.Z);
        public static V3 operator -(V3 a, V3 b) => new V3(a.X - b.X, a.Y - b.Y, a.Z - b.Z);
        public static V3 operator *(V3 a, float s) => new V3(a.X * s, a.Y * s, a.Z * s);
        public static V3 operator *(V3 a, V3 b) => new V3(a.X * b.X, a.Y * b.Y, a.Z * b.Z);
        public static V3 operator /(V3 a, float s) => new V3(a.X / s, a.Y / s, a.Z / s);
        public static V3 operator -(V3 a) => new V3(-a.X, -a.Y, -a.Z);
    }

    static V3 Mix(V3 a, V3 b, float t) => a * (1 - t) + b * t;
    static float MixF(float a, float b, float t) => a * (1 - t) + b * t;
    static float Clamp(float x, float a, float b) => MathF.Max(a, MathF.Min(b, x));
    static float Smooth(float e0, float e1, float x) { float t = Clamp((x - e0) / (e1 - e0), 0, 1); return t * t * (3 - 2 * t); }

    static float H31(V3 p)
    {
        p = (p * 0.3183099f + V3.S(0.1f)).Frac() * 17.0f;
        float q = p.X * p.Y * p.Z * (p.X + p.Y + p.Z);
        return q - MathF.Floor(q);
    }

    static float N3(V3 x)
    {
        V3 i = x.Floor(), f = x.Frac();
        f = f * f * (V3.S(3.0f) - f * 2.0f);
        float h000 = H31(i), h100 = H31(i + new V3(1, 0, 0));
        float h010 = H31(i + new V3(0, 1, 0)), h110 = H31(i + new V3(1, 1, 0));
        float h001 = H31(i + new V3(0, 0, 1)), h101 = H31(i + new V3(1, 0, 1));
        float h011 = H31(i + new V3(0, 1, 1)), h111 = H31(i + new V3(1, 1, 1));
        V3 a = Mix(Mix(V3.S(h000), V3.S(h100), f.X), Mix(V3.S(h010), V3.S(h110), f.X), f.Y);
        V3 b = Mix(Mix(V3.S(h001), V3.S(h101), f.X), Mix(V3.S(h011), V3.S(h111), f.X), f.Y);
        return Mix(a, b, f.Z).X;
    }

    static float Fbm(V3 p)
    {
        float a = 0.5f, s = 0;
        for (int i = 0; i < 4; i++) { s += a * N3(p); p = p * 2.03f + V3.S(7.1f); a *= 0.5f; }
        return s;
    }

    static V3 Bb(float k)
    {
        float t = Clamp(k, 1000.0f, 40000.0f) / 100.0f;
        float r = t <= 66.0f ? 1.0f : 1.292936f * MathF.Pow(MathF.Max(t - 60.0f, 1.0f), -0.1332047f);
        float g = t <= 66.0f ? 0.390081f * MathF.Log(t) - 0.631841f
            : 1.12989f * MathF.Pow(MathF.Max(t - 60.0f, 1.0f), -0.0755148f);
        float b = t >= 66.0f ? 1.0f : t <= 19.0f ? 0.0f
            : 0.543206f * MathF.Log(MathF.Max(t - 10.0f, 1.0f)) - 1.196254f;
        return new V3(MathF.Pow(Clamp(r, 0, 1), 2.2f), MathF.Pow(Clamp(g, 0, 1), 2.2f), MathF.Pow(Clamp(b, 0, 1), 2.2f));
    }

    static V3 Starf(V3 d)
    {
        V3 c = V3.S(0);
        for (int i = 0; i < 3; i++)
        {
            float sc = 60.0f + i * 55.0f;
            V3 q = d * sc, id = q.Floor(), f = q.Frac() - V3.S(0.5f);
            float h = H31(id + V3.S(i * 13.0f));
            if (h > 0.93f)
            {
                V3 o = new V3(H31(id + V3.S(1.7f)), H31(id + V3.S(3.1f)), H31(id + V3.S(5.9f))) - V3.S(0.5f);
                float s = 1.0f - Smooth(0.0f, 0.13f, (f - o * 0.6f).Len());
                V3 tn = Mix(new V3(1.0f, 0.7f, 0.5f), new V3(0.6f, 0.75f, 1.0f), H31(id + V3.S(9.0f)));
                float boost = h > 0.99f ? 2.0f : 1.0f;
                c = c + tn * (s * (0.4f + 2.0f * (h * 91.0f - MathF.Floor(h * 91.0f))) * boost);
            }
        }
        return c;
    }

    static V3 Sky(V3 d, float stars)
    {
        float b = d.Dot(new V3(0.35f, 0.8f, 0.3f).Norm());
        float m = MathF.Exp(-b * b * 14.0f) * (0.25f + 0.9f * Fbm(d * 5.0f));
        return (new V3(0.55f, 0.5f, 0.7f) * (m * 0.22f) + new V3(0.9f, 0.55f, 0.4f) * (m * m * 0.12f) + Starf(d)) * stars;
    }

    public static void Dims(float renderScale, float aspect, out int w, out int h)
    {
        h = Math.Max(40, (int)MathF.Round(200.0f * MathF.Min(renderScale, 0.8f)));
        w = Math.Clamp((int)MathF.Round(h * aspect), 32, 480);
    }

    public static byte[] Render(RenderParams p, int cw, int ch)
    {
        byte[] outPx = new byte[cw * ch * 4];
        float wf = cw, hf = ch;
        var cam = p.CameraPos();
        V3 ro = new V3(cam.Item1, cam.Item2, cam.Item3);
        V3 fwd = (-ro).Norm();
        V3 rt = fwd.Cross(new V3(0, 1, 0)).Norm();
        V3 up = rt.Cross(fwd);
        float f = 1.0f / MathF.Tan(p.FovDeg * MathF.PI / 360.0f);
        var bv = p.Beta();
        V3 bvec = new V3(bv.Item1, bv.Item2, bv.Item3);
        float bm = bvec.Len();
        int steps = Math.Min(p.EffectiveSteps(), 150);
        float rh = p.Rh(), rin = p.Rin(), rout = 13.0f;
        float diskOn = p.Disk ? 1.0f : 0.0f, stars = p.Stars ? 1.0f : 0.0f;
        float lens = p.Lensing ? 1.0f : 0.0f, dop = p.Doppler, br = p.Brightness, tk = p.Temp;
        float ph = p.Phase;
        bool hotspot = p.Hotspot, testSky = p.TestSky;

        Parallel.For(0, ch, y =>
        {
            for (int x = 0; x < cw; x++)
            {
                float uvx = ((x + 0.5f) - 0.5f * wf) / hf;
                float uvy = (0.5f * hf - (y + 0.5f)) / hf;
                V3 v = (fwd * f + rt * uvx + up * uvy).Norm();
                V3 pos = ro;
                if (bm > 1e-4f)
                {
                    V3 bh = bvec / bm;
                    float pa = v.Dot(bh), gm = 1.0f / MathF.Sqrt(1.0f - bm * bm), den = 1.0f + bm * pa;
                    v = (bh * ((pa + bm) / den) + (v - bh * pa) / (gm * den)).Norm();
                }
                V3 lvec = pos.Cross(v);
                float h2 = lvec.Dot(lvec) * lens;
                V3 col = V3.S(0);
                float tr = 1.0f;
                bool hor = false;
                for (int i = 0; i < 420 && i < steps; i++)
                {
                    float r = pos.Len();
                    if (r < rh) { hor = true; break; }
                    if (r > 90.0f && pos.Dot(v) > 0.0f) break;
                    float dt = Clamp(0.07f * (r - rh + 0.15f), 0.015f, 2.5f);
                    V3 a = pos * (-1.5f * h2 / (r * r * r * r * r));
                    a = a + v.Cross((pos * (3.0f * pos.Y / r) / r - new V3(0, 1, 0)) / (r * r * r)) * (lens * p.Spin * 0.5f);
                    V3 vraw = v + a * dt;
                    V3 vn = vraw.Norm();
                    V3 pn = pos + vraw * dt;
                    if (diskOn > 0.5f && !testSky && pos.Y * pn.Y < 0.0f)
                    {
                        float t = pos.Y / (pos.Y - pn.Y);
                        V3 hp = Mix(pos, pn, t);
                        float rr = MathF.Sqrt(hp.X * hp.X + hp.Z * hp.Z);
                        if (rr > rh && rr < rout)
                        {
                            float om = MathF.Sqrt(0.5f / (rr * rr * rr));
                            float a2 = MathF.Atan2(hp.Z, hp.X) + ph * om;
                            float n = Fbm(new V3(rr * MathF.Cos(a2) * 1.6f, 0.3f, rr * MathF.Sin(a2) * 1.6f));
                            float bd = N3(new V3(rr * 7.0f, 0.0f, 2.0f));
                            float dens = MixF(0.22f * MathF.Exp(MathF.Min(rr - rin, 0.0f) * 2.0f), 1.0f, Smooth(rin, rin + 0.5f, rr))
                                       * (1.0f - Smooth(rout * 0.55f, rout, rr)) * (0.35f + 1.1f * n) * (0.7f + 0.6f * bd);
                            float tm = MathF.Pow(rin / rr, 0.75f) * MathF.Pow(1.0f - MathF.Sqrt(MathF.Min(rin / rr, 1.0f)) + 0.03f, 0.25f) * 2.05f;
                            float vk = MathF.Min(MathF.Sqrt(0.5f / rr), 0.8f);
                            V3 vel = new V3(hp.Z, 0.0f, -hp.X) / rr;
                            float d = MathF.Sqrt(1.0f - vk * vk) / (1.0f + vk * vel.Dot(vn));
                            float sh = MixF(1.0f, d, dop) * MathF.Sqrt(MathF.Max(1.0f - 1.0f / rr, 0.03f));
                            V3 hc = new V3(MathF.Cos(ph * 0.0632f), 0.0f, -MathF.Sin(ph * 0.0632f)) * 5.0f;
                            V3 hd = new V3(hp.X - hc.X, 0.0f, hp.Z - hc.Z);
                            float hs = hotspot ? 1.0f + 5.0f * MathF.Exp(-hd.Dot(hd) / 0.5f) : 1.0f;
                            V3 em = Bb(tk * tm * sh) * (MathF.Pow(sh, 4.0f) * tm * tm * br * 2.6f * (0.6f + 0.8f * n) * hs);
                            float al = Clamp(dens * 0.9f, 0.0f, 1.0f);
                            col = col + em * (tr * al);
                            tr *= 1.0f - al * 0.9f;
                        }
                    }
                    pos = pn;
                    v = vraw;
                }
                if (!hor) col = testSky ? col + V3.S(0.5f) * tr : col + Sky(v.Norm(), stars) * tr;

                float cr, cg, cb;
                if (testSky) { cr = col.X; cg = col.Y; cb = col.Z; }
                else
                {
                    col = col * p.Exposure;
                    float Tone(float c) => MathF.Pow(p.Aces
                        ? Clamp((c * (2.51f * c + 0.03f)) / (c * (2.43f * c + 0.59f) + 0.14f), 0, 1)
                        : 1.0f - MathF.Exp(-c), 1.0f / 2.2f);
                    float vig = 1.0f - 0.3f * (uvx * uvx + uvy * uvy);
                    float fragY = hf - (y + 0.5f);
                    float dither = (H31(new V3(x + 0.5f, fragY, ph)) - 0.5f) / 255.0f;
                    cr = Clamp(Tone(col.X) * vig + dither, 0, 1);
                    cg = Clamp(Tone(col.Y) * vig + dither, 0, 1);
                    cb = Clamp(Tone(col.Z) * vig + dither, 0, 1);
                }
                int o = (y * cw + x) * 4;
                outPx[o] = (byte)Clamp(cr * 255.0f, 0, 255);
                outPx[o + 1] = (byte)Clamp(cg * 255.0f, 0, 255);
                outPx[o + 2] = (byte)Clamp(cb * 255.0f, 0, 255);
                outPx[o + 3] = 255;
            }
        });
        return outPx;
    }
}
