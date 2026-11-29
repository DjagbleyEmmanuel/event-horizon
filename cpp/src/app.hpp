#pragma once

#include <array>
#include <chrono>
#include <string>
#include <vector>

#include "cpu.hpp"
#include "gpu.hpp"
#include "params.hpp"

struct GLFWwindow;

namespace eh {

struct AppState {
    float dist = 14.0f;
    float log_mass = 6.63f;
    float fov = 60.0f;
    float spin = 0.6f;
    float temp = 6500.0f;
    float thick = 0.0f;
    float jet = 0.5f;
    float brightness = 1.2f;
    float doppler = 1.0f;
    float rotation = 4.0f;
    bool lensing = true;
    bool disk = true;
    bool stars = true;
    bool auto_orbit = true;
    bool hotspot = false;
    bool aces = false;
    ObserverMode observer = ObserverMode::Static;
    int view = 0;
    float exposure = 1.1f;
    float bloom = 0.0f;
    float render_scale = 0.6f;
    int steps = 220;
    float yaw = 0.6f;
    float pitch = 0.16f;
    int tier = 0;
    bool integrator_kerr = true;
    int rk_order = 4;
    float eps_s = 0.06f;
    bool ring_quality = false;
    float ring_boost = 1.0f;
    double t_sim = 0.0;
    float time_rate = 8.0f;
    bool paused = false;
    float turb_sigma = 0.7f, turb_corr = 1.5f;
    float flare_rate = 1.5f, flare_brightness = 3.0f;
    unsigned seed = 1;

    RenderParams params(int w, int h, float phase) const;
};

class App {
public:
    App(GLFWwindow* window, bool force_cpu, float smoke_seconds);
    ~App();

    void frame();  // one frame; returns false via should_close()
    bool should_close() const { return close_requested_; }
    void request_close() { close_requested_ = true; }
    const std::string& adapter_name() const { return adapter_name_; }

private:
    void build_ui();
    void left_panel();
    void right_panel();
    void refresh_telemetry();
    void reset();
    void try_gpu_retry();
    void update_simulation(float dt);

    GLFWwindow* window_ = nullptr;
    AppState state_;
    GpuRenderer gpu_;
    bool gpu_ok_ = false;
    bool cpu_mode_ = false;
    bool force_cpu_ = false;
    std::string gpu_error_;
    std::string adapter_name_ = "unknown adapter";

    unsigned int display_tex_ = 0;
    int last_render_w_ = 0, last_render_h_ = 0;
    int win_w_ = 1280, win_h_ = 720;

    double last_time_ = 0.0;
    float fps_ = 60.0f;
    float gov_timer_ = 0.0f;
    float tel_timer_ = 1.0f;
    double tau_ = 0.0, t_ = 0.0;
    float phase_ = 0.0f;
    bool plunging_ = false;
    bool show_hud_ = true;
    bool close_requested_ = false;

    struct TelRow {
        std::string label;
        std::string value;
        int color = 0;  // 0 text, 1 dim, 2 accent
    };
    std::vector<TelRow> telemetry_;

    std::chrono::steady_clock::time_point start_time_;
    float smoke_seconds_ = -1.0f;
    unsigned long long frame_count_ = 0;

    // ImGui input smoothing
    double last_mx_ = 0.0, last_my_ = 0.0;
    bool dragging_ = false;
};

}  // namespace eh
