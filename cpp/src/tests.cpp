// Unit tests for the C++ physics and CPU renderer.
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

#include "cpu.hpp"
#include "params.hpp"
#include "physics.hpp"

namespace {
int failures = 0;

void check(const char* name, double got, double want, double tol) {
    const bool ok = std::fabs(got - want) <= tol;
    if (!ok) failures++;
    std::printf("%-28s %-4s measured %.9g expected %.9g\n",
                name, ok ? "PASS" : "FAIL", got, want);
}

void check_str(const char* name, const std::string& got, const std::string& want) {
    const bool ok = got == want;
    if (!ok) failures++;
    std::printf("%-28s %-4s got \"%s\" want \"%s\"\n", name, ok ? "PASS" : "FAIL",
                got.c_str(), want.c_str());
}
}  // namespace

int main() {
    check("isco(a=0)", eh::isco_rs(0.0), 3.0, 1e-6);
    check("rh(a=0)", eh::horizon_rs(0.0), 1.0, 1e-6);
    check("isco(a=0.998)", eh::isco_rs(0.998), 0.62, 0.02);
    check("rh(a=0.998)", eh::horizon_rs(0.998), 0.53, 0.01);
    check("Sgr A* Rs [km]", eh::schwarzschild_km(6.63), 1.26e7, 1.26e7 * 0.02);
    check("Sgr A* ISCO period [s]", eh::isco_period_s(6.63), 1940.0, 1940.0 * 0.02);
    check("Sgr A* Hawking T [K]", eh::hawking_temp_k(6.63), 1.45e-14, 1.45e-14 * 0.02);
    check("M87* Rs [km]", eh::schwarzschild_km(9.81), 1.9e10, 1.9e10 * 0.03);
    check("Cyg X-1 tidal [g]", eh::tidal_g(1.32, 3.0), 1.8e5, 1.8e5 * 0.05);
    check("clock static r=4", eh::clock_rate(eh::ObserverMode::Static, 4), 0.8660254038, 1e-3);
    check("clock orbiting r=4", eh::clock_rate(eh::ObserverMode::Orbiting, 4), 0.7905694150, 1e-3);
    check("clock freefall r=4", eh::clock_rate(eh::ObserverMode::FreeFall, 4), 0.75, 1e-3);

    check_str("fmt 950 km", eh::fmt_distance_km(950.0), "950 km");
    check_str("fmt 1.26e7 km", eh::fmt_distance_km(1.26e7), "12.6 million km");
    check_str("fmt 1.9e10 km", eh::fmt_distance_km(1.9e10), "127 AU");
    check_str("fmt 0.5 s", eh::fmt_time(0.5), "500 ms");
    check_str("fmt 32.3 s", eh::fmt_time(32.3), "32.3 s");
    check_str("fmt 1940 s", eh::fmt_time(1940.0), "32.3 min");
    check_str("fmt 7200 s", eh::fmt_time(7200.0), "2.00 h");
    check_str("fmt 172800 s", eh::fmt_time(172800.0), "2.00 d");

    // CPU renderer smoke: output must be finite, varied and alpha=255.
    eh::RenderParams p;
    p.width = 1280;
    p.height = 720;
    p.pitch = 0.1f;
    p.test_sky = false;
    const auto pixels = eh::render_cpu(p, 160, 90);
    bool finite = true;
    bool alpha_ok = true;
    double sum = 0.0;
    for (size_t i = 0; i < pixels.size(); i += 4) {
        if (!std::isfinite(double(pixels[i]))) finite = false;
        if (pixels[i + 3] != 255) alpha_ok = false;
        sum += pixels[i];
    }
    check("cpu finite", finite ? 1.0 : 0.0, 1.0, 0.0);
    check("cpu alpha 255", alpha_ok ? 1.0 : 0.0, 1.0, 0.0);
    check("cpu not blank", sum > 0.0 ? 1.0 : 0.0, 1.0, 0.0);

    std::printf("\n%d failures\n", failures);
    return failures == 0 ? 0 : 1;
}
