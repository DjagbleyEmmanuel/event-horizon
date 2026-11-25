// Entry point: CLI, physics table, headless screenshots and the native window.
using System.Runtime.InteropServices;
using EventHorizon;
using ImGuiNET;
using Silk.NET.Input;
using Silk.NET.OpenGL;
using Silk.NET.Windowing;
using SixLabors.ImageSharp;
using SixLabors.ImageSharp.PixelFormats;

internal static class Program
{
    sealed class Args
    {
        public string? Screenshot;
        public float Yaw = 0.6f, Pitch = 0.16f, Dist = 14.0f, A = 0.6f, Fov = 60.0f;
        public int Steps = 220, Quality = 3, View = 0;
        public float Thick = 0.0f, Jet = 0.5f, LogMass = 6.63f, Temp = 6500.0f;
        public float Brightness = 1.2f, Exposure = 1.1f, Bloom = 0.0f, RenderScale = 0.6f;
        public string Obs = "static";
        public bool NoDisk, NoStars, NoLens, TestSky, Cpu, PrintPhysics;
        public int Width = 1280, Height = 720;
        public float Smoke = -1.0f;
    }

    static Args Parse(string[] argv)
    {
        var a = new Args();
        for (int i = 0; i < argv.Length; i++)
        {
            string Next() => i + 1 < argv.Length ? argv[++i] : "";
            switch (argv[i])
            {
                case "--screenshot": a.Screenshot = Next(); break;
                case "--yaw": a.Yaw = float.Parse(Next()); break;
                case "--pitch": a.Pitch = float.Parse(Next()); break;
                case "--dist": a.Dist = float.Parse(Next()); break;
                case "--a": a.A = float.Parse(Next()); break;
                case "--fov": a.Fov = float.Parse(Next()); break;
                case "--steps": a.Steps = int.Parse(Next()); break;
                case "--quality": a.Quality = int.Parse(Next()); break;
                case "--thick": a.Thick = float.Parse(Next()); break;
                case "--jet": a.Jet = float.Parse(Next()); break;
                case "--obs": a.Obs = Next(); break;
                case "--view": a.View = int.Parse(Next()); break;
                case "--width": a.Width = int.Parse(Next()); break;
                case "--height": a.Height = int.Parse(Next()); break;
                case "--log-mass": a.LogMass = float.Parse(Next()); break;
                case "--temp": a.Temp = float.Parse(Next()); break;
                case "--brightness": a.Brightness = float.Parse(Next()); break;
                case "--exposure": a.Exposure = float.Parse(Next()); break;
                case "--bloom": a.Bloom = float.Parse(Next()); break;
                case "--render-scale": a.RenderScale = float.Parse(Next()); break;
                case "--smoke": a.Smoke = float.Parse(Next()); break;
                case "--no-disk": a.NoDisk = true; break;
                case "--no-stars": a.NoStars = true; break;
                case "--no-lens": a.NoLens = true; break;
                case "--test-sky": a.TestSky = true; break;
                case "--cpu": a.Cpu = true; break;
                case "--print-physics": a.PrintPhysics = true; break;
                case "--help":
                case "-h":
                    Console.WriteLine("Event Horizon (C#)\n  --screenshot out.png [--yaw Y] [--pitch P] [--dist D] [--a SPIN]\n  [--fov F] [--steps N] [--quality 0..3] [--thick T] [--jet J]\n  [--obs static|orbit|fall] [--view 0|1|2] [--no-disk] [--no-stars]\n  [--no-lens] [--test-sky] [--width W] [--height H] [--cpu]\n  [--print-physics] [--smoke SECONDS]");
                    Environment.Exit(0); break;
            }
        }
        return a;
    }

    static ObserverMode ParseObs(string s) => s.ToLowerInvariant() switch
    {
        "orbit" or "orbiting" => ObserverMode.Orbiting,
        "fall" or "freefall" or "free-fall" => ObserverMode.FreeFall,
        _ => ObserverMode.Static,
    };

    static RenderParams ParamsFrom(Args a, int w, int h) => new RenderParams
    {
        Width = w, Height = h, Yaw = a.Yaw, Pitch = a.Pitch, Dist = a.Dist, Spin = a.A,
        FovDeg = a.Fov, Steps = a.Steps, Tier = Math.Clamp(a.Quality, 0, 3),
        Thick = a.Thick, Jet = a.Jet, LogMass = a.LogMass, Temp = a.Temp,
        Brightness = a.Brightness, Exposure = a.Exposure, Bloom = a.Bloom, RenderScale = a.RenderScale,
        Observer = ParseObs(a.Obs), View = Math.Clamp(a.View, 0, 2),
        Disk = !a.NoDisk, Stars = !a.NoStars, Lensing = !a.NoLens, TestSky = a.TestSky,
    };

    static int Check(string name, double got, double want, double tol, List<string> failures)
    {
        bool ok = Math.Abs(got - want) <= tol;
        if (!ok) failures.Add(name);
        Console.WriteLine($"{name,-26} {(ok ? "PASS" : "FAIL"),-4} measured {got:F8} expected {want:F8} tol {tol:E2}");
        return ok ? 0 : 1;
    }

    static int PrintPhysics()
    {
        var bad = new List<string>();
        Check("isco(a=0)", Physics.IsCoRs(0), 3.0, 1e-6, bad);
        Check("rh(a=0)", Physics.HorizonRs(0), 1.0, 1e-6, bad);
        Check("isco(a=0.998)", Physics.IsCoRs(0.998), 0.62, 0.02, bad);
        Check("rh(a=0.998)", Physics.HorizonRs(0.998), 0.53, 0.01, bad);
        Check("Sgr A* Rs [km]", Physics.SchwarzschildKm(6.63), 1.26e7, 1.26e7 * 0.02, bad);
        Check("Sgr A* ISCO period [s]", Physics.IscoPeriodS(6.63), 1940.0, 1940.0 * 0.02, bad);
        Check("Sgr A* Hawking T [K]", Physics.HawkingTempK(6.63), 1.45e-14, 1.45e-14 * 0.02, bad);
        Check("M87* Rs [km]", Physics.SchwarzschildKm(9.81), 1.9e10, 1.9e10 * 0.03, bad);
        Check("Cyg X-1 tidal [g]", Physics.TidalG(1.32, 3.0), 1.8e5, 1.8e5 * 0.05, bad);
        Check("clock static r=4", Physics.ClockRate(ObserverMode.Static, 4), 0.8660254038, 1e-3, bad);
        Check("clock orbiting r=4", Physics.ClockRate(ObserverMode.Orbiting, 4), 0.7905694150, 1e-3, bad);
        Check("clock freefall r=4", Physics.ClockRate(ObserverMode.FreeFall, 4), 0.75, 1e-3, bad);
        var fmts = new (string name, string got, string want)[]
        {
            ("fmt km", Physics.FmtDistanceKm(950.0), "950 km"),
            ("fmt million km", Physics.FmtDistanceKm(1.26e7), "12.6 million km"),
            ("fmt AU", Physics.FmtDistanceKm(1.9e10), "127 AU"),
            ("fmt ms", Physics.FmtTime(0.5), "500 ms"),
            ("fmt s", Physics.FmtTime(32.3), "32.3 s"),
            ("fmt min", Physics.FmtTime(1940.0), "32.3 min"),
            ("fmt h", Physics.FmtTime(7200.0), "2.00 h"),
            ("fmt d", Physics.FmtTime(172800.0), "2.00 d"),
        };
        foreach (var f in fmts)
        {
            bool ok = f.got == f.want;
            if (!ok) bad.Add(f.name);
            Console.WriteLine($"{f.name,-26} {(ok ? "PASS" : "FAIL"),-4} got \"{f.got}\" want \"{f.want}\"");
        }
        Console.WriteLine($"\n20 checks, {20 - bad.Count} passed, {bad.Count} failed");
        return bad.Count == 0 ? 0 : 1;
    }

    static byte[] Upscale(byte[] src, int sw, int sh, int dw, int dh)
    {
        byte[] dst = new byte[dw * dh * 4];
        for (int y = 0; y < dh; y++)
        {
            float sy = (y + 0.5f) * sh / dh - 0.5f;
            int y0 = Math.Clamp((int)MathF.Floor(sy), 0, sh - 1), y1 = Math.Min(sh - 1, y0 + 1);
            float fy = Math.Clamp(sy - y0, 0, 1);
            for (int x = 0; x < dw; x++)
            {
                float sx = (x + 0.5f) * sw / dw - 0.5f;
                int x0 = Math.Clamp((int)MathF.Floor(sx), 0, sw - 1), x1 = Math.Min(sw - 1, x0 + 1);
                float fx = Math.Clamp(sx - x0, 0, 1);
                for (int c = 0; c < 4; c++)
                {
                    float a0 = src[(y0 * sw + x0) * 4 + c] * (1 - fx) + src[(y0 * sw + x1) * 4 + c] * fx;
                    float a1 = src[(y1 * sw + x0) * 4 + c] * (1 - fx) + src[(y1 * sw + x1) * 4 + c] * fx;
                    dst[(y * dw + x) * 4 + c] = (byte)Math.Clamp(a0 * (1 - fy) + a1 * fy, 0, 255);
                }
            }
        }
        return dst;
    }

    static int Screenshot(Args a)
    {
        int w = Math.Max(16, a.Width), h = Math.Max(16, a.Height);
        var p = ParamsFrom(a, w, h);
        byte[]? pixels = null;
        if (!a.Cpu)
        {
            try
            {
                var options = WindowOptions.Default;
                options.IsVisible = false;
                options.Size = new Silk.NET.Maths.Vector2D<int>(w, h);
                options.API = new GraphicsAPI(ContextAPI.OpenGL, ContextProfile.Core,
                    ContextFlags.Default, new APIVersion(4, 3));
                using var window = Window.Create(options);
                GL? gl = null;
                GpuRenderer? gpu = null;
                window.Load += () =>
                {
                    gl = GL.GetApi(window);
                    gpu = new GpuRenderer(gl);
                };
                window.Initialize();
                if (gpu != null && gl != null)
                {
                    gpu.Render(p);
                    pixels = gpu.ReadMain().Item3;
                    Console.WriteLine("headless GPU: Silk.NET OpenGL context");
                    gpu.Dispose();
                }
            }
            catch (Exception e)
            {
                Console.Error.WriteLine("GPU unavailable: " + e.Message);
                Console.Error.WriteLine("Falling back to the multithreaded CPU renderer.");
            }
        }
        if (pixels == null)
        {
            CpuRenderer.Dims(a.RenderScale, (float)w / h, out int cw, out int ch);
            pixels = Upscale(CpuRenderer.Render(p, cw, ch), cw, ch, w, h);
            Console.WriteLine($"CPU renderer: {cw}x{ch} upscaled to {w}x{h}");
        }
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(a.Screenshot!))!);
        using var img = Image.LoadPixelData<Rgba32>(MemoryMarshal.Cast<byte, Rgba32>(pixels), w, h);
        img.SaveAsPng(a.Screenshot);
        Console.WriteLine($"wrote {a.Screenshot} ({w}x{h}, {p.EffectiveSteps()} effective steps)");
        return 0;
    }

    static int Main(string[] argv)
    {
        var a = Parse(argv);
        if (a.PrintPhysics) return PrintPhysics();
        if (a.Screenshot != null) return Screenshot(a);

        var options = WindowOptions.Default;
        options.Size = new Silk.NET.Maths.Vector2D<int>(1280, 720);
        options.Title = "Event Horizon";
        options.API = new GraphicsAPI(ContextAPI.OpenGL, ContextProfile.Core,
            ContextFlags.Default, new APIVersion(4, 3));
        using var window = Window.Create(options);
        GL? gl = null;
        IInputContext? input = null;
        App? app = null;
        window.Load += () =>
        {
            gl = GL.GetApi(window);
            input = window.CreateInput();
            app = new App(window, gl, input, a.Cpu, a.Smoke);
        };
        window.Update += dt =>
        {
            app?.Update(dt);
            if (app?.CloseRequested == true) window.Close();
        };
        window.Render += dt => app?.Render(dt);
        window.Closing += () => app?.Dispose();
        window.Run();
        return 0;
    }
}
