#pragma once

#include <array>
#include <cmath>

#include "physics.hpp"

namespace eh {

constexpr float kTierFractions[4] = {0.3f, 0.55f, 0.8f, 1.0f};

struct RenderParams {
    int width = 1280;
    int height = 720;
    float yaw = 0.6f;
    float pitch = 0.16f;
    float dist = 14.0f;
    float spin = 0.6f;
    float fov_deg = 60.0f;
    float log_mass = 6.63f;
    float temp = 6500.0f;
    float thick = 0.0f;
    float jet = 0.5f;
    float brightness = 1.2f;
    float doppler = 1.0f;
    float rotation = 4.0f;
    float exposure = 1.1f;
    float bloom = 0.0f;
    float render_scale = 0.6f;
    int steps = 220;
    bool lensing = true;
    bool disk = true;
    bool stars = true;
    bool hotspot = false;
    bool aces = false;
    ObserverMode observer = ObserverMode::Static;
    int view = 0;
    bool test_sky = false;
    float phase = 0.0f;
    int tier = 0;
    bool integrator_kerr = true;
    int rk_order = 4;
    float eps_s = 0.06f;
    bool ring_quality = false;
    float ring_boost = 1.0f;
    double t_sim = 0.0;
    float turb_sigma = 0.7f, turb_corr = 1.5f;
    float flare_rate = 1.5f, flare_brightness = 3.0f;
    unsigned seed = 1;

    std::array<float, 3> camera_pos() const {
        const float cp = std::cos(pitch);
        return {dist * cp * std::sin(yaw), dist * std::sin(pitch), dist * cp * std::cos(yaw)};
    }

    std::array<float, 3> beta() const {
        const auto p = camera_pos();
        const double pos[3] = {p[0], p[1], p[2]};
        double b[3];
        observer_beta(observer, pos, b);
        return {static_cast<float>(b[0]), static_cast<float>(b[1]), static_cast<float>(b[2])};
    }

    float rin() const { return static_cast<float>(isco_rs(spin)); }
    float rh() const { return static_cast<float>(horizon_rs(spin)); }

    int effective_steps() const {
        const float frac = kTierFractions[std::max(0, std::min(3, tier))];
        return std::max(1, static_cast<int>(std::lround(steps * (0.5 + 0.5 * frac))));
    }
};

}  // namespace eh
