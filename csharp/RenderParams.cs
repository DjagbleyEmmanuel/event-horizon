namespace EventHorizon;

internal sealed class RenderParams
{
    public int Width = 1280, Height = 720;
    public float Yaw = 0.6f, Pitch = 0.16f, Dist = 14.0f, Spin = 0.6f, FovDeg = 60.0f;
    public float LogMass = 6.63f, Temp = 6500.0f, Thick = 0.0f, Jet = 0.5f;
    public float Brightness = 1.2f, Doppler = 1.0f, Rotation = 4.0f;
    public float Exposure = 1.1f, Bloom = 0.0f, RenderScale = 0.6f;
    public int Steps = 220;
    public bool Lensing = true, Disk = true, Stars = true, Hotspot = false, Aces = false;
    public ObserverMode Observer = ObserverMode.Static;
    public int View = 0;
    public bool TestSky = false;
    public float Phase = 0.0f;
    public int Tier = 0;

    public static readonly float[] TierFractions = { 0.3f, 0.55f, 0.8f, 1.0f };

    public (float, float, float) CameraPos()
    {
        float cp = MathF.Cos(Pitch);
        return (Dist * cp * MathF.Sin(Yaw), Dist * MathF.Sin(Pitch), Dist * cp * MathF.Cos(Yaw));
    }

    public (float, float, float) Beta()
    {
        var p = CameraPos();
        var b = Physics.ObserverBeta(Observer, p.Item1, p.Item2, p.Item3);
        return ((float)b.Item1, (float)b.Item2, (float)b.Item3);
    }

    public float Rin() => (float)Physics.IsCoRs(Spin);
    public float Rh() => (float)Physics.HorizonRs(Spin);
    public int EffectiveSteps()
    {
        float frac = TierFractions[Math.Clamp(Tier, 0, 3)];
        return Math.Max(1, (int)MathF.Round(Steps * (0.5f + 0.5f * frac)));
    }
}

internal sealed class AppState
{
    public float Dist = 14.0f, LogMass = 6.63f, Fov = 60.0f, Spin = 0.6f;
    public float Temp = 6500.0f, Thick = 0.0f, Jet = 0.5f, Brightness = 1.2f;
    public float Doppler = 1.0f, Rotation = 4.0f;
    public bool Lensing = true, Disk = true, Stars = true, AutoOrbit = true;
    public bool Hotspot = false, Aces = false;
    public ObserverMode Observer = ObserverMode.Static;
    public int View = 0;
    public float Exposure = 1.1f, Bloom = 0.0f, RenderScale = 0.6f;
    public int Steps = 220;
    public float Yaw = 0.6f, Pitch = 0.16f;
    public int Tier = 0;

    public RenderParams Params(int w, int h, float phase) => new RenderParams
    {
        Width = w, Height = h, Yaw = Yaw, Pitch = Pitch, Dist = Dist, Spin = Spin,
        FovDeg = Fov, LogMass = LogMass, Temp = Temp, Thick = Thick, Jet = Jet,
        Brightness = Brightness, Doppler = Doppler, Rotation = Rotation,
        Exposure = Exposure, Bloom = Bloom, RenderScale = RenderScale, Steps = Steps,
        Lensing = Lensing, Disk = Disk, Stars = Stars, Hotspot = Hotspot, Aces = Aces,
        Observer = Observer, View = View, Phase = phase, Tier = Tier, TestSky = false,
    };
}
