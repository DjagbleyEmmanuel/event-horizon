// Physics helpers shared by the C++ implementation.
// G = c = 1, Rs = 1, M = 0.5 throughout the simulation.
#pragma once

#include <string>

namespace eh {

enum class ObserverMode { Static, Orbiting, FreeFall };

// Kerr ISCO and horizon radii in units of Rs (section 5).
double isco_rs(double a);
double horizon_rs(double a);

double schwarzschild_km(double log10_mass_solar);
double isco_period_s(double log10_mass_solar);
double hawking_temp_k(double log10_mass_solar);
double tidal_g(double log10_mass_solar, double dist_rs);
double escape_velocity_fraction(double r_rs);
double clock_rate(ObserverMode obs, double r_rs);
// Observer velocity beta vector in Cartesian coordinates.
void observer_beta(ObserverMode obs, const double pos[3], double out[3]);

// Formatters from section 11.
std::string sig3(double v);
std::string fmt_distance_km(double km);
std::string fmt_time(double seconds);
std::string fmt_g(double g);

const char* observer_label(ObserverMode obs);

}  // namespace eh
