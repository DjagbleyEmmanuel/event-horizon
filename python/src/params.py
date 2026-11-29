"""Shared render parameters and default application state."""
from __future__ import annotations

import dataclasses
import math

from physics import OBSERVER_LABELS, STATIC, horizon_rs, isco_rs, observer_beta

TIER_FRACTIONS = (0.3, 0.55, 0.8, 1.0)


@dataclasses.dataclass
class RenderParams:
    width: int = 1280
    height: int = 720
    yaw: float = 0.6
    pitch: float = 0.16
    dist: float = 14.0
    spin: float = 0.6
    fov_deg: float = 60.0
    log_mass: float = 6.63
    temp: float = 6500.0
    thick: float = 0.0
    jet: float = 0.5
    brightness: float = 1.2
    doppler: float = 1.0
    rotation: float = 4.0
    exposure: float = 1.1
    bloom: float = 0.0
    render_scale: float = 0.6
    steps: int = 220
    lensing: bool = True
    disk: bool = True
    stars: bool = True
    hotspot: bool = False
    aces: bool = False
    observer: int = STATIC
    view: int = 0
    test_sky: bool = False
    phase: float = 0.0
    tier: int = 0
    integrator_kerr: bool = True
    rk_order: int = 4
    eps_s: float = 0.06
    ring_quality: bool = False
    ring_boost: float = 1.0
    ssaa: int = 2
    t_sim: float = 0.0
    time_rate: float = 8.0
    paused: bool = False
    turb_sigma: float = 0.7
    turb_corr: float = 1.5
    flare_rate: float = 1.5
    flare_brightness: float = 3.0
    seed: int = 1

    @property
    def camera_pos(self):
        cp = math.cos(self.pitch)
        return (self.dist * cp * math.sin(self.yaw),
                self.dist * math.sin(self.pitch),
                self.dist * cp * math.cos(self.yaw))

    @property
    def beta(self):
        return observer_beta(self.observer, self.camera_pos)

    @property
    def rin(self):
        return isco_rs(self.spin)

    @property
    def rh(self):
        return horizon_rs(self.spin)

    @property
    def effective_steps(self):
        frac = TIER_FRACTIONS[max(0, min(3, self.tier))]
        return max(1, round(self.steps * (0.5 + 0.5 * frac)))


@dataclasses.dataclass
class AppState:
    dist: float = 14.0
    log_mass: float = 6.63
    fov: float = 60.0
    spin: float = 0.6
    temp: float = 6500.0
    thick: float = 0.0
    jet: float = 0.5
    brightness: float = 1.2
    doppler: float = 1.0
    rotation: float = 4.0
    lensing: bool = True
    disk: bool = True
    stars: bool = True
    auto_orbit: bool = True
    hotspot: bool = False
    aces: bool = False
    observer: int = STATIC
    view: int = 0
    exposure: float = 1.1
    bloom: float = 0.0
    render_scale: float = 0.6
    steps: int = 220
    yaw: float = 0.6
    pitch: float = 0.16
    tier: int = 0
    integrator_kerr: bool = True
    rk_order: int = 4
    eps_s: float = 0.06
    ring_quality: bool = False
    ring_boost: float = 1.0
    ssaa: int = 2
    t_sim: float = 0.0
    time_rate: float = 8.0
    paused: bool = False
    turb_sigma: float = 0.7
    turb_corr: float = 1.5
    flare_rate: float = 1.5
    flare_brightness: float = 3.0
    seed: int = 1

    def params(self, w: int, h: int, phase: float) -> RenderParams:
        d = dataclasses.asdict(self)
        d.pop("auto_orbit", None)
        d["fov_deg"] = d.pop("fov")
        d.update(width=w, height=h, phase=phase, test_sky=False)
        return RenderParams(**d)

    OBSERVER_LABELS = OBSERVER_LABELS
