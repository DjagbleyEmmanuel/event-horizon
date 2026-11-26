// Native window, ImGui HUD, telemetry and frame loop.
using System.Numerics;
using ImGuiNET;
using Silk.NET.Input;
using Silk.NET.OpenGL;
using Silk.NET.Windowing;
using Silk.NET.OpenGL.Extensions.ImGui;

namespace EventHorizon;

internal sealed class App
{
    readonly IWindow _window;
    readonly GL _gl;
    readonly IInputContext _input;
    readonly ImGuiController _imgui;
    readonly AppState _state = new();
    GpuRenderer? _gpu;
    bool _cpuMode, _forceCpu;
    string _gpuError = "", _adapter = "OpenGL renderer";
    uint _displayTex;
    (int, int) _renderSize = (0, 0);
    double _lastTime, _startTime;
    float _fps = 60.0f, _govTimer, _telTimer = 1.0f;
    double _tau, _t, _phase;
    bool _plunging, _showHud = true, _closeRequested;
    float _smokeSeconds;
    ulong _frames;
    bool _hWasDown, _dragging, _spaceWasDown;
    float _scrollY;
    Vector2 _lastMouse;
    readonly List<(string label, string value, int color)> _telemetry = new();

    static readonly Vector4 TextC = new(207 / 255f, 230 / 255f, 255 / 255f, 1.0f);
    static readonly Vector4 DimC = new(127 / 255f, 155 / 255f, 184 / 255f, 1.0f);
    static readonly Vector4 AccentC = new(255 / 255f, 179 / 255f, 92 / 255f, 1.0f);
    static readonly Vector4 PanelC = new(8 / 255f, 12 / 255f, 20 / 255f, 0.84f);
    static readonly Vector4 BorderC = new(120 / 255f, 190 / 255f, 255 / 255f, 0.28f);
    static readonly Vector4 FillC = new(18 / 255f, 28 / 255f, 42 / 255f, 0.86f);

    public App(IWindow window, GL gl, IInputContext input, bool forceCpu, float smoke)
    {
        _window = window; _gl = gl; _input = input;
        _forceCpu = forceCpu; _cpuMode = forceCpu; _smokeSeconds = smoke;
        _startTime = _lastTime = DateTime.UtcNow.Ticks / 1e7;

        if (forceCpu) _gpuError = "CPU mode forced on the command line";
        else
        {
            try { _gpu = new GpuRenderer(gl); }
            catch (Exception e) { _gpuError = e.Message; Console.Error.WriteLine(e); _cpuMode = true; }
        }

        ImGui.CreateContext();
        _imgui = new ImGuiController(gl, window, input);
        if (_input.Mice.Count > 0) _input.Mice[0].Scroll += (m, wheel) => _scrollY += wheel.Y;
        RefreshTelemetry();
    }

    public void Update(double delta)
    {
        double now = DateTime.UtcNow.Ticks / 1e7;
        float rawDt = (float)(now - _lastTime);
        _lastTime = now;
        float dt = MathF.Max(0.0f, MathF.Min(rawDt, 0.05f));
        if (rawDt > 1e-5f) _fps += (1.0f / rawDt - _fps) * 0.05f;

        _imgui.Update(dt);
        ImGui.NewFrame();
        var io = ImGui.GetIO();

        // input
        if (_input.Mice.Count > 0)
        {
            var mouse = _input.Mice[0];
            Vector2 mp = mouse.Position;
            bool down = mouse.IsButtonPressed(MouseButton.Left);
            if (!io.WantCaptureMouse && down)
            {
                if (_dragging)
                {
                    _state.Yaw -= (mp.X - _lastMouse.X) * 0.005f;
                    _state.Pitch = Math.Clamp(_state.Pitch + (mp.Y - _lastMouse.Y) * 0.005f, -1.5f, 1.5f);
                    _plunging = false;
                }
                _dragging = true;
            }
            else _dragging = false;
            _lastMouse = mp;
            if (!io.WantCaptureMouse && MathF.Abs(_scrollY) > 1e-6f)
            {
                _state.Dist = Math.Clamp(_state.Dist * MathF.Exp(_scrollY * 0.0012f), 1.3f, 60.0f);
                _scrollY = 0;
            }
        }
        if (_input.Keyboards.Count > 0)
        {
            var kb = _input.Keyboards[0];
            bool space = kb.IsKeyPressed(Key.Space);
            if (space && !_spaceWasDown) _state.AutoOrbit = !_state.AutoOrbit;
            _spaceWasDown = space;
            bool h = kb.IsKeyPressed(Key.H);
            if (h && !_hWasDown) _showHud = !_showHud;
            _hWasDown = h;
        }
        UpdateSimulation(dt);

        var fb = _window.FramebufferSize;
        int fbw = Math.Max(1, (int)fb.X), fbh = Math.Max(1, (int)fb.Y);
        float aspect = MathF.Max(0.1f, (float)fbw / fbh);
        float tierFrac = RenderParams.TierFractions[Math.Clamp(_state.Tier, 0, 3)];
        int rw = Math.Max(1, (int)MathF.Round(fbw * _state.RenderScale));
        int rh = Math.Max(1, (int)MathF.Round(fbh * _state.RenderScale));
        int budget = (int)(700000 * tierFrac);
        if (rw * rh > budget)
        {
            float sc = MathF.Sqrt((float)budget / (rw * rh));
            rw = Math.Max(1, (int)MathF.Round(rw * sc));
            rh = Math.Max(1, (int)MathF.Round(rh * sc));
        }

        bool black = _state.Observer == ObserverMode.FreeFall && _state.Dist < 0.97f;
        RenderParams p = _state.Params(rw, rh, (float)_phase);
        _displayTex = 0;
        if (!black)
        {
            if (!_cpuMode && _gpu != null)
            {
                try { _displayTex = _gpu.Render(p); }
                catch (Exception e)
                {
                    _gpuError = "GPU render failed: " + e.Message;
                    Console.Error.WriteLine(_gpuError);
                    _cpuMode = true; _displayTex = 0;
                }
            }
            if (_cpuMode)
            {
                CpuRenderer.Dims(_state.RenderScale, aspect, out int cw, out int ch);
                byte[] px = CpuRenderer.Render(p, cw, ch);
                _displayTex = _gpu?.UploadCpu(px, cw, ch) ?? 0;
                _renderSize = (cw, ch);
            }
            else _renderSize = (rw, rh);
        }
        else _renderSize = (0, 0);

        _telTimer += dt;
        if (_telTimer >= 0.2f) { _telTimer = 0; RefreshTelemetry(); }
        _govTimer += dt;
        if (_govTimer >= 1.5f)
        {
            _govTimer = 0;
            if (_fps > 45.0f && _state.Tier < 3) _state.Tier++;
            else if (_fps < 20.0f && _state.Tier > 0) _state.Tier--;
        }

        if (_smokeSeconds > 0 && now - _startTime >= _smokeSeconds)
        {
            _smokeSeconds = -1;
            Console.WriteLine($"SMOKE frames={_frames + 1} fps={_fps:F1} phase={(float)_phase:F4} " +
                              $"tau={_tau:F4} t={_t:F4} render={_renderSize.Item1}x{_renderSize.Item2} cpu={(_cpuMode ? 1 : 0)}");
            Console.Out.Flush();
            _closeRequested = true;
        }
        _frames++;
    }

    public void Render(double delta)
    {
        _gl.Viewport(0, 0, (uint)_window.FramebufferSize.X, (uint)_window.FramebufferSize.Y);
        _gl.ClearColor(0, 0, 0, 1);
        _gl.Clear(ClearBufferMask.ColorBufferBit);
        if (_showHud) BuildUi(_window.FramebufferSize.X, _window.FramebufferSize.Y);
        ImGui.Render();
        _imgui.Render();
    }

    public bool CloseRequested => _closeRequested;

    void UpdateSimulation(float dt)
    {
        var s = _state;
        if (s.Observer == ObserverMode.Orbiting)
            s.Yaw += dt * s.Rotation * 0.5f * MathF.Sqrt(0.5f / MathF.Pow(s.Dist, 3.0f));
        else if (s.AutoOrbit) s.Yaw += 0.06f * dt;
        _phase += dt * s.Rotation * 0.5f;
        _tau += dt * Physics.ClockRate(s.Observer, s.Dist);
        _t += dt;
        if (_plunging)
        {
            if (s.Observer == ObserverMode.FreeFall)
            {
                s.Dist -= MathF.Sqrt(1.0f / s.Dist) * dt * 3.0f;
                if (s.Dist < 0.97f) s.Dist = 0.96f;
            }
            else
            {
                float l = MathF.Log(s.Dist);
                s.Dist = Math.Max(1.32f, MathF.Exp(l + (MathF.Log(1.3f) - l) * MathF.Min(1.0f, dt * 0.3f)));
            }
        }
        s.Dist = Math.Clamp(s.Dist, 0.9f, 60.0f);
    }

    void RefreshTelemetry()
    {
        var s = _state;
        double rsKm = Physics.SchwarzschildKm(s.LogMass);
        double rh = Physics.HorizonRs(s.Spin), rin = Physics.IsCoRs(s.Spin);
        double rate = Physics.ClockRate(s.Observer, s.Dist), tidal = Physics.TidalG(s.LogMass, s.Dist);
        bool crossed = s.Dist < rh || (s.Observer == ObserverMode.FreeFall && s.Dist < 0.97);
        void Add(string label, string value, int color = 0) => _telemetry.Add((label, value, color));
        _telemetry.Clear();
        Add("Schwarzschild radius", Physics.FmtDistanceKm(rsKm));
        Add("Distance", $"{Physics.Sig3(s.Dist)} Rs - {Physics.FmtDistanceKm(rsKm * s.Dist)}");
        Add("Inclination", $"{90.0 - Math.Abs(s.Pitch * 180.0 / Math.PI):F1} deg");
        Add("Azimuth", $"{(s.Yaw * 180.0 / Math.PI) % 360.0:F1} deg");
        Add("Clock rate dtau/dt", rate.ToString("F4"), rate < 0.5 ? 2 : 0);
        Add("Escape velocity", $"{Physics.EscapeVelocityFraction(s.Dist) * 100.0:F1} % c");
        Add("Horizon", $"{rh:F3} Rs");
        Add("ISCO (disk edge)", $"{rin:F3} Rs");
        Add("Photon sphere", "1.50 Rs");
        Add("Tidal, 2 m body", Physics.FmtG(tidal), tidal > 10.0 ? 2 : 0);
        Add("Status", crossed ? "HORIZON CROSSED" : "stable orbit", crossed ? 2 : 1);
        Add("ISCO orbit period", Physics.FmtTime(Physics.IscoPeriodS(s.LogMass)));
        Add("Hawking temp", $"{Physics.HawkingTempK(s.LogMass):E2} K");
        Add("Your clock", Physics.FmtTime(_tau));
        Add("Far-away clock", Physics.FmtTime(_t));
        Add("Frame rate", $"{_fps:F0} fps - {_renderSize.Item1}x{_renderSize.Item2}");
        Add("Quality tier", $"{_state.Tier + 1} / 4");
        Add("GPU", _cpuMode ? "CPU safe mode" : _adapter, _cpuMode ? 2 : 1);
    }

    void Reset()
    {
        _state.Dist = 14.0f; _state.LogMass = 6.63f; _state.Fov = 60.0f; _state.Spin = 0.6f;
        _state.Temp = 6500.0f; _state.Thick = 0; _state.Jet = 0.5f; _state.Brightness = 1.2f;
        _state.Doppler = 1.0f; _state.Rotation = 4.0f; _state.Lensing = true; _state.Disk = true;
        _state.Stars = true; _state.AutoOrbit = true; _state.Hotspot = false; _state.Aces = false;
        _state.Observer = ObserverMode.Static; _state.View = 0; _state.Exposure = 1.1f;
        _state.Bloom = 0; _state.RenderScale = 0.6f; _state.Steps = 220; _state.Yaw = 0.6f;
        _state.Pitch = 0.16f; _state.Tier = 0;
        _tau = _t = _phase = 0; _plunging = false; _telTimer = 1.0f;
    }

    void RetryGpu()
    {
        if (_gpu == null) return;
        try { _gpu = new GpuRenderer(_gl); _cpuMode = false; _gpuError = ""; }
        catch (Exception e) { _gpuError = e.Message; _cpuMode = true; }
    }

    void BuildUi(int fbw, int fbh)
    {
        var dl = ImGui.GetBackgroundDrawList();
        if (_displayTex != 0)
            dl.AddImage((IntPtr)_displayTex, new Vector2(0, 0), new Vector2(fbw, fbh), new Vector2(0, 1), new Vector2(1, 0));
        float cx = fbw * 0.5f, cy = fbh * 0.5f;
        uint rc = (91u << 24) | (255u << 16) | (220u << 8) | 180u;
        dl.AddCircle(new Vector2(cx, cy), 42.0f, rc, 48, 1.0f);
        dl.AddLine(new Vector2(cx - 7, cy), new Vector2(cx + 7, cy), rc, 1.0f);
        dl.AddLine(new Vector2(cx, cy - 7), new Vector2(cx, cy + 7), rc, 1.0f);

        ImGui.PushStyleVar(ImGuiStyleVar.WindowPadding, new Vector2(12, 12));
        ImGui.PushStyleColor(ImGuiCol.WindowBg, PanelC);
        ImGui.PushStyleColor(ImGuiCol.Border, BorderC);
        ImGui.PushStyleColor(ImGuiCol.Text, TextC);
        ImGui.PushStyleColor(ImGuiCol.FrameBg, FillC);
        ImGui.PushStyleColor(ImGuiCol.Button, FillC);
        var flags = ImGuiWindowFlags.NoDecoration | ImGuiWindowFlags.NoMove |
                    ImGuiWindowFlags.NoSavedSettings | ImGuiWindowFlags.NoBringToFrontOnFocus;

        ImGui.SetNextWindowPos(new Vector2(12, 12), ImGuiCond.Always);
        ImGui.SetNextWindowSize(new Vector2(300, fbh - 24), ImGuiCond.Always);
        ImGui.Begin("Controls", flags); LeftPanel(); ImGui.End();

        ImGui.SetNextWindowPos(new Vector2(fbw - 312, 12), ImGuiCond.Always);
        ImGui.SetNextWindowSize(new Vector2(300, fbh - 24), ImGuiCond.Always);
        ImGui.Begin("Telemetry", flags); RightPanel(); ImGui.End();

        ImGui.SetNextWindowPos(new Vector2(cx, fbh - 22), ImGuiCond.Always, new Vector2(0.5f, 0.5f));
        ImGui.Begin("Footer", flags | ImGuiWindowFlags.NoBackground | ImGuiWindowFlags.AlwaysAutoResize);
        ImGui.PushStyleColor(ImGuiCol.Text, DimC);
        ImGui.Text("drag: orbit - wheel/pinch: distance - space: pause orbit - H: hide HUD");
        ImGui.PopStyleColor();
        ImGui.End();

        for (int i = 0; i < 5; i++) ImGui.PopStyleColor();
        ImGui.PopStyleVar();
    }

    void Section(string title)
    {
        ImGui.Spacing();
        ImGui.PushStyleColor(ImGuiCol.Text, AccentC);
        ImGui.Text(title);
        ImGui.PopStyleColor();
        ImGui.Spacing();
    }

    void LeftPanel()
    {
        var s = _state;
        ImGui.PushStyleColor(ImGuiCol.Text, AccentC);
        ImGui.SetWindowFontScale(1.5f);
        ImGui.Text("EVENT HORIZON");
        ImGui.SetWindowFontScale(1.0f);
        ImGui.PopStyleColor();
        ImGui.PushStyleColor(ImGuiCol.Text, DimC);
        ImGui.Text("native black hole - G = c = 1 - Rs = 1");
        ImGui.PopStyleColor();
        ImGui.Spacing();
        if (ImGui.Button("Sgr A*")) s.LogMass = 6.63f;
        ImGui.SameLine();
        if (ImGui.Button("M87*")) s.LogMass = 9.81f;
        ImGui.SameLine();
        if (ImGui.Button("Cyg X-1")) s.LogMass = 1.32f;
        if (ImGui.Button("Plunge")) _plunging = true;
        ImGui.SameLine();
        if (ImGui.Button("Reset")) Reset();
        ImGui.SameLine();
        if (ImGui.Button(_cpuMode ? "GPU mode" : "CPU mode")) { if (_cpuMode) RetryGpu(); else _cpuMode = true; }
        if (_gpuError.Length > 0)
        {
            ImGui.PushStyleColor(ImGuiCol.Text, AccentC);
            ImGui.TextWrapped("GPU: " + _gpuError);
            ImGui.PopStyleColor();
        }
        Section("OBSERVER");
        ImGui.SliderFloat("Distance (Rs)", ref s.Dist, 1.3f, 60.0f, "%.2f");
        ImGui.SliderFloat("Mass log10(Msun)", ref s.LogMass, 0.5f, 10.0f, "%.2f");
        ImGui.SliderFloat("Field of view", ref s.Fov, 35.0f, 110.0f, "%.0f");
        ImGui.SliderFloat("Spin a/M", ref s.Spin, 0.0f, 0.998f, "%.3f");
        string[] obs = { "Static", "Orbiting (aberration)", "Free-fall plunge" };
        int o = (int)s.Observer;
        if (ImGui.Combo("Observer", ref o, obs, obs.Length)) s.Observer = (ObserverMode)o;
        Section("ACCRETION DISK");
        ImGui.SliderFloat("Inner temp (K)", ref s.Temp, 3000.0f, 12000.0f, "%.0f");
        ImGui.SliderFloat(s.Thick < 0.01f ? "Disk thickness (thin)" : "Disk thickness", ref s.Thick, 0.0f, 1.5f, "%.2f");
        ImGui.SliderFloat("Jet power", ref s.Jet, 0.0f, 2.0f, "%.2f");
        ImGui.SliderFloat("Brightness", ref s.Brightness, 0.2f, 3.0f, "%.2f");
        ImGui.SliderFloat("Doppler beaming", ref s.Doppler, 0.0f, 1.0f, "%.2f");
        ImGui.SliderFloat("Disk rotation rate", ref s.Rotation, 0.0f, 20.0f, "%.1f");
        Section("PHYSICS");
        ImGui.Checkbox("Gravitational lensing", ref s.Lensing);
        ImGui.Checkbox("Accretion disk", ref s.Disk);
        ImGui.Checkbox("Starfield", ref s.Stars);
        ImGui.Checkbox("Auto orbit", ref s.AutoOrbit);
        ImGui.Checkbox("Orbiting hot spot", ref s.Hotspot);
        ImGui.Checkbox("Photographic tone map", ref s.Aces);
        string[] views = { "Realistic", "Redshift map", "Temperature map" };
        ImGui.Combo("View", ref s.View, views, views.Length);
        Section("RENDER");
        ImGui.SliderFloat("Exposure", ref s.Exposure, 0.3f, 3.0f, "%.2f");
        ImGui.SliderFloat("Bloom", ref s.Bloom, 0.0f, 1.2f, "%.2f");
        ImGui.SliderFloat("Render scale", ref s.RenderScale, 0.3f, 1.0f, "%.2f");
        ImGui.SliderInt("Ray steps", ref s.Steps, 80, 420);
        ImGui.PushStyleColor(ImGuiCol.Text, DimC);
        ImGui.Text($"pixel budget {RenderParams.TierFractions[s.Tier] * 0.7f:F2} MPix - eff steps {MathF.Round(s.Steps * (0.5f + 0.5f * RenderParams.TierFractions[s.Tier]))}");
        ImGui.PopStyleColor();
    }

    void RightPanel()
    {
        ImGui.PushStyleColor(ImGuiCol.Text, AccentC);
        ImGui.Text("TELEMETRY");
        ImGui.PopStyleColor();
        ImGui.Spacing();
        foreach (var (label, value, color) in _telemetry)
        {
            ImGui.PushStyleColor(ImGuiCol.Text, DimC);
            ImGui.Text(label);
            ImGui.PopStyleColor();
            ImGui.PushStyleColor(ImGuiCol.Text, color == 1 ? DimC : color == 2 ? AccentC : TextC);
            ImGui.SameLine(150.0f);
            ImGui.Text(value);
            ImGui.PopStyleColor();
        }
        ImGui.Spacing();
        ImGui.PushStyleColor(ImGuiCol.Text, DimC);
        ImGui.TextWrapped("Approximations: gravitomagnetic spin term, analytic disk, phenomenological jet, procedural sky.");
        ImGui.PopStyleColor();
    }

    public void Dispose() { _imgui.Dispose(); _gpu?.Dispose(); }
}
