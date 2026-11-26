// Pure physics helpers. G = c = 1, Rs = 1, M = 0.5.
namespace EventHorizon;

internal enum ObserverMode { Static, Orbiting, FreeFall }

internal static class Physics
{
    const double RsKmPerMsun = 2.953;
    const double IscoPeriodFactor = 4.548e-4;
    const double HawkingFactor = 6.17e-8;
    const double TidalFactor = 8.988e16;
    const double G0 = 9.81;
    const double AuKm = 1.496e8;

    public static double IsCoRs(double a)
    {
        a = Math.Min(Math.Abs(a), 0.9999);
        double z1 = 1.0 + Math.Cbrt(1.0 - a * a) * (Math.Cbrt(1.0 + a) + Math.Cbrt(1.0 - a));
        double z2 = Math.Sqrt(3.0 * a * a + z1 * z1);
        return (3.0 + z2 - Math.Sqrt((3.0 - z1) * (3.0 + z1 + 2.0 * z2))) / 2.0;
    }

    public static double HorizonRs(double a)
    {
        a = Math.Min(Math.Abs(a), 1.0);
        return (1.0 + Math.Sqrt(Math.Max(0.0, 1.0 - a * a))) / 2.0;
    }

    public static double SchwarzschildKm(double logMass) => RsKmPerMsun * Math.Pow(10.0, logMass);
    public static double IscoPeriodS(double logMass) => IscoPeriodFactor * Math.Pow(10.0, logMass);
    public static double HawkingTempK(double logMass) => HawkingFactor / Math.Pow(10.0, logMass);

    public static double TidalG(double logMass, double distRs)
    {
        double rsM = SchwarzschildKm(logMass) * 1000.0;
        return TidalFactor * 2.0 / (rsM * rsM * Math.Pow(distRs, 3.0)) / G0;
    }

    public static double EscapeVelocityFraction(double r) => Math.Min(1.0, Math.Sqrt(1.0 / Math.Max(r, 1e-9)));

    public static double ClockRate(ObserverMode obs, double r)
    {
        if (r <= 0.0) return 0.0;
        return obs switch
        {
            ObserverMode.Static => Math.Sqrt(Math.Max(0.0, 1.0 - 1.0 / r)),
            ObserverMode.Orbiting => Math.Sqrt(Math.Max(0.0, 1.0 - 1.5 / r)),
            _ => Math.Max(0.0, 1.0 - 1.0 / r),
        };
    }

    public static (double, double, double) ObserverBeta(ObserverMode obs, double x, double y, double z)
    {
        double r = Math.Sqrt(x * x + y * y + z * z);
        if (r < 1e-9) return (0, 0, 0);
        if (obs == ObserverMode.Static) return (0, 0, 0);
        if (obs == ObserverMode.Orbiting)
        {
            double b = Math.Min(0.9, Math.Sqrt(0.5 / Math.Max(r - 1.0, 0.3)));
            double l = Math.Max(1e-9, Math.Sqrt(x * x + z * z));
            return (z / l * b, 0.0, -x / l * b);
        }
        double bf = Math.Min(0.98, Math.Sqrt(1.0 / r));
        return (-x / r * bf, -y / r * bf, -z / r * bf);
    }

    public static string Sig3(double v)
    {
        if (!double.IsFinite(v) || v == 0.0) return "0";
        double a = Math.Abs(v);
        string s = a >= 100.0 ? v.ToString("0") : a >= 10.0 ? v.ToString("0.0")
                 : a >= 1.0 ? v.ToString("0.00") : a >= 0.1 ? v.ToString("0.000") : v.ToString("0.0000");
        return s.Contains('.') ? s.TrimEnd('0').TrimEnd('.') : s;
    }

    public static string FmtDistanceKm(double km)
    {
        if (!double.IsFinite(km)) return "n/a";
        double a = Math.Abs(km);
        if (a >= 1.5e7) return $"{Sig3(km / AuKm)} AU";
        if (a >= 1e6) return $"{Sig3(km / 1e6)} million km";
        return $"{Sig3(km)} km";
    }

    public static string FmtTime(double seconds)
    {
        if (!double.IsFinite(seconds)) return "n/a";
        double a = Math.Abs(seconds);
        if (a < 1.0) return $"{seconds * 1000.0:0} ms";
        if (a < 120.0) return $"{seconds:0.0} s";
        if (a < 7200.0) return $"{seconds / 60.0:0.0} min";
        if (a < 172800.0) return $"{seconds / 3600.0:0.00} h";
        return $"{seconds / 86400.0:0.00} d";
    }

    public static string FmtG(double g) => !double.IsFinite(g) ? "n/a"
        : Math.Abs(g) < 1000.0 ? $"{g:0.00} g" : $"{g:0.00e+00} g";
}
