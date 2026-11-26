"""Pure physics helpers. G = c = 1, Rs = 1, M = 0.5."""
from __future__ import annotations

import math
from dataclasses import dataclass

RS_KM_PER_MSUN = 2.953
ISCO_PERIOD_FACTOR = 4.548e-4
HAWKING_FACTOR = 6.17e-8
TIDAL_FACTOR = 8.988e16
G0 = 9.81
AU_KM = 1.496e8

STATIC, ORBITING, FREEFALL = 0, 1, 2
OBSERVER_LABELS = ("Static", "Orbiting (aberration)", "Free-fall plunge")


def isco_rs(a: float) -> float:
    a = min(abs(float(a)), 0.9999)
    z1 = 1.0 + math.cbrt(1.0 - a * a) * (math.cbrt(1.0 + a) + math.cbrt(1.0 - a))
    z2 = math.sqrt(3.0 * a * a + z1 * z1)
    return (3.0 + z2 - math.sqrt((3.0 - z1) * (3.0 + z1 + 2.0 * z2))) / 2.0


def horizon_rs(a: float) -> float:
    a = min(abs(float(a)), 1.0)
    return (1.0 + math.sqrt(max(0.0, 1.0 - a * a))) / 2.0


def schwarzschild_km(log10_mass: float) -> float:
    return RS_KM_PER_MSUN * 10.0 ** log10_mass


def isco_period_s(log10_mass: float) -> float:
    return ISCO_PERIOD_FACTOR * 10.0 ** log10_mass


def hawking_temp_k(log10_mass: float) -> float:
    return HAWKING_FACTOR / 10.0 ** log10_mass


def tidal_g(log10_mass: float, dist_rs: float) -> float:
    rs_m = schwarzschild_km(log10_mass) * 1000.0
    return TIDAL_FACTOR * 2.0 / (rs_m * rs_m * max(dist_rs, 1e-9) ** 3) / G0


def escape_velocity_fraction(r: float) -> float:
    return min(1.0, math.sqrt(1.0 / max(r, 1e-9)))


def clock_rate(obs: int, r: float) -> float:
    if r <= 0.0:
        return 0.0
    if obs == STATIC:
        return math.sqrt(max(0.0, 1.0 - 1.0 / r))
    if obs == ORBITING:
        return math.sqrt(max(0.0, 1.0 - 1.5 / r))
    return max(0.0, 1.0 - 1.0 / r)


def observer_beta(obs: int, pos) -> tuple[float, float, float]:
    r = math.sqrt(sum(float(x) * float(x) for x in pos))
    if r < 1e-9:
        return (0.0, 0.0, 0.0)
    if obs == STATIC:
        return (0.0, 0.0, 0.0)
    if obs == ORBITING:
        b = min(0.9, math.sqrt(0.5 / max(r - 1.0, 0.3)))
        l = max(1e-9, math.sqrt(pos[0] ** 2 + pos[2] ** 2))
        return (pos[2] / l * b, 0.0, -pos[0] / l * b)
    b = min(0.98, math.sqrt(1.0 / r))
    return (-pos[0] / r * b, -pos[1] / r * b, -pos[2] / r * b)


def sig3(v: float) -> str:
    if not math.isfinite(v) or v == 0.0:
        return "0"
    a = abs(v)
    if a >= 100.0:
        s = f"{v:.0f}"
    elif a >= 10.0:
        s = f"{v:.1f}"
    elif a >= 1.0:
        s = f"{v:.2f}"
    elif a >= 0.1:
        s = f"{v:.3f}"
    else:
        s = f"{v:.4f}"
    if "." in s:
        s = s.rstrip("0").rstrip(".")
    return s


def fmt_distance_km(km: float) -> str:
    if not math.isfinite(km):
        return "n/a"
    a = abs(km)
    if a >= 1.5e7:
        return f"{sig3(km / AU_KM)} AU"
    if a >= 1e6:
        return f"{sig3(km / 1e6)} million km"
    return f"{sig3(km)} km"


def fmt_time(seconds: float) -> str:
    if not math.isfinite(seconds):
        return "n/a"
    a = abs(seconds)
    if a < 1.0:
        return f"{seconds * 1000:.0f} ms"
    if a < 120.0:
        return f"{seconds:.1f} s"
    if a < 7200.0:
        return f"{seconds / 60:.1f} min"
    if a < 172800.0:
        return f"{seconds / 3600:.2f} h"
    return f"{seconds / 86400:.2f} d"


def fmt_g(g: float) -> str:
    if not math.isfinite(g):
        return "n/a"
    return f"{g:.2f} g" if abs(g) < 1000.0 else f"{g:.2e} g"
