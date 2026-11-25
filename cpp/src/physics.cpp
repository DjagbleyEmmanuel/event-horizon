#include "physics.hpp"

#include <cmath>
#include <cstdio>
#include <cstring>

namespace eh {

namespace {
constexpr double kRsKmPerMsun = 2.953;
constexpr double kIsoPeriodFactor = 4.548e-4;
constexpr double kHawkingFactor = 6.17e-8;
constexpr double kTidalFactor = 8.988e16;
constexpr double kG0 = 9.81;
constexpr double kAuKm = 1.496e8;
}  // namespace

double isco_rs(double a) {
    a = std::fabs(a);
    if (a > 0.9999) a = 0.9999;
    const double cbrt1ma2 = std::cbrt(1.0 - a * a);
    const double z1 = 1.0 + cbrt1ma2 * (std::cbrt(1.0 + a) + std::cbrt(1.0 - a));
    const double z2 = std::sqrt(3.0 * a * a + z1 * z1);
    const double risco_m = 3.0 + z2 - std::sqrt((3.0 - z1) * (3.0 + z1 + 2.0 * z2));
    return risco_m / 2.0;
}

double horizon_rs(double a) {
    a = std::fabs(a);
    if (a > 1.0) a = 1.0;
    return (1.0 + std::sqrt(std::max(0.0, 1.0 - a * a))) / 2.0;
}

double schwarzschild_km(double log10_mass_solar) {
    return kRsKmPerMsun * std::pow(10.0, log10_mass_solar);
}

double isco_period_s(double log10_mass_solar) {
    return kIsoPeriodFactor * std::pow(10.0, log10_mass_solar);
}

double hawking_temp_k(double log10_mass_solar) {
    return kHawkingFactor / std::pow(10.0, log10_mass_solar);
}

double tidal_g(double log10_mass_solar, double dist_rs) {
    const double rs_km = schwarzschild_km(log10_mass_solar);
    const double rs_m = rs_km * 1000.0;
    return kTidalFactor * 2.0 / (rs_m * rs_m * std::pow(dist_rs, 3.0)) / kG0;
}

double escape_velocity_fraction(double r_rs) {
    if (r_rs <= 0.0) return 1.0;
    return std::min(1.0, std::sqrt(1.0 / r_rs));
}

double clock_rate(ObserverMode obs, double r_rs) {
    if (r_rs <= 0.0) return 0.0;
    switch (obs) {
        case ObserverMode::Static:
            return std::sqrt(std::max(0.0, 1.0 - 1.0 / r_rs));
        case ObserverMode::Orbiting:
            return std::sqrt(std::max(0.0, 1.0 - 1.5 / r_rs));
        case ObserverMode::FreeFall:
            return std::max(0.0, 1.0 - 1.0 / r_rs);
    }
    return 0.0;
}

void observer_beta(ObserverMode obs, const double pos[3], double out[3]) {
    const double r = std::sqrt(pos[0] * pos[0] + pos[1] * pos[1] + pos[2] * pos[2]);
    out[0] = out[1] = out[2] = 0.0;
    if (r < 1e-9) return;
    switch (obs) {
        case ObserverMode::Static:
            break;
        case ObserverMode::Orbiting: {
            const double b = std::min(0.9, std::sqrt(0.5 / std::max(r - 1.0, 0.3)));
            const double l = std::max(1e-9, std::sqrt(pos[0] * pos[0] + pos[2] * pos[2]));
            out[0] = -pos[2] / l * b;
            out[1] = 0.0;
            out[2] = pos[0] / l * b;
            break;
        }
        case ObserverMode::FreeFall: {
            const double b = std::min(0.98, std::sqrt(1.0 / r));
            out[0] = -pos[0] / r * b;
            out[1] = -pos[1] / r * b;
            out[2] = -pos[2] / r * b;
            break;
        }
    }
}

std::string sig3(double v) {
    if (!std::isfinite(v)) return "0";
    if (v == 0.0) return "0";
    char buf[64];
    const double a = std::fabs(v);
    if (a >= 100.0) {
        std::snprintf(buf, sizeof(buf), "%.0f", v);
    } else if (a >= 10.0) {
        std::snprintf(buf, sizeof(buf), "%.1f", v);
    } else if (a >= 1.0) {
        std::snprintf(buf, sizeof(buf), "%.2f", v);
    } else if (a >= 0.1) {
        std::snprintf(buf, sizeof(buf), "%.3f", v);
    } else {
        std::snprintf(buf, sizeof(buf), "%.4f", v);
    }
    // trim trailing zeros after a decimal point
    std::string s(buf);
    if (s.find('.') != std::string::npos) {
        while (!s.empty() && s.back() == '0') s.pop_back();
        if (!s.empty() && s.back() == '.') s.pop_back();
    }
    return s;
}

std::string fmt_distance_km(double km) {
    if (!std::isfinite(km)) return "n/a";
    const double a = std::fabs(km);
    char buf[96];
    if (a >= 1.5e7) {
        std::snprintf(buf, sizeof(buf), "%s AU", sig3(km / kAuKm).c_str());
    } else if (a >= 1e6) {
        std::snprintf(buf, sizeof(buf), "%s million km", sig3(km / 1e6).c_str());
    } else {
        std::snprintf(buf, sizeof(buf), "%s km", sig3(km).c_str());
    }
    return buf;
}

std::string fmt_time(double seconds) {
    if (!std::isfinite(seconds)) return "n/a";
    char buf[64];
    const double a = std::fabs(seconds);
    if (a < 1.0) {
        std::snprintf(buf, sizeof(buf), "%.0f ms", seconds * 1000.0);
    } else if (a < 120.0) {
        std::snprintf(buf, sizeof(buf), "%.1f s", seconds);
    } else if (a < 7200.0) {
        std::snprintf(buf, sizeof(buf), "%.1f min", seconds / 60.0);
    } else if (a < 172800.0) {
        std::snprintf(buf, sizeof(buf), "%.2f h", seconds / 3600.0);
    } else {
        std::snprintf(buf, sizeof(buf), "%.2f d", seconds / 86400.0);
    }
    return buf;
}

std::string fmt_g(double g) {
    char buf[64];
    if (!std::isfinite(g)) return "n/a";
    if (std::fabs(g) < 1000.0) {
        std::snprintf(buf, sizeof(buf), "%.2f g", g);
    } else {
        std::snprintf(buf, sizeof(buf), "%.2e g", g);
    }
    return buf;
}

const char* observer_label(ObserverMode obs) {
    switch (obs) {
        case ObserverMode::Static: return "Static";
        case ObserverMode::Orbiting: return "Orbiting (aberration)";
        case ObserverMode::FreeFall: return "Free-fall plunge";
    }
    return "Static";
}

}  // namespace eh
