#include "app.hpp"

#include <GL/glew.h>
#include <GLFW/glfw3.h>
#include <imgui.h>
#include <imgui_impl_glfw.h>
#include <imgui_impl_opengl3.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>

namespace eh {

namespace {
const ImVec4 kText(207 / 255.0f, 230 / 255.0f, 255 / 255.0f, 1.0f);
const ImVec4 kDim(127 / 255.0f, 155 / 255.0f, 184 / 255.0f, 1.0f);
const ImVec4 kAccent(255 / 255.0f, 179 / 255.0f, 92 / 255.0f, 1.0f);
const ImVec4 kPanel(8 / 255.0f, 12 / 255.0f, 20 / 255.0f, 0.84f);
const ImVec4 kBorder(120 / 255.0f, 190 / 255.0f, 255 / 255.0f, 0.28f);
const ImVec4 kFill(18 / 255.0f, 28 / 255.0f, 42 / 255.0f, 0.86f);

void section(const char* text) {
    ImGui::Spacing();
    ImGui::PushStyleColor(ImGuiCol_Text, kAccent);
    ImGui::TextUnformatted(text);
    ImGui::PopStyleColor();
    ImGui::Spacing();
}

ImVec4 color_for(int c) { return c == 1 ? kDim : (c == 2 ? kAccent : kText); }
}  // namespace

RenderParams AppState::params(int w, int h, float phase) const {
    RenderParams p;
    p.width = w;
    p.height = h;
    p.yaw = yaw;
    p.pitch = pitch;
    p.dist = dist;
    p.spin = spin;
    p.fov_deg = fov;
    p.log_mass = log_mass;
    p.temp = temp;
    p.thick = thick;
    p.jet = jet;
    p.brightness = brightness;
    p.doppler = doppler;
    p.rotation = rotation;
    p.exposure = exposure;
    p.bloom = bloom;
    p.render_scale = render_scale;
    p.steps = steps;
    p.lensing = lensing;
    p.disk = disk;
    p.stars = stars;
    p.hotspot = hotspot;
    p.aces = aces;
    p.observer = observer;
    p.view = view;
    p.test_sky = false;
    p.phase = phase;
    p.tier = tier;
    p.integrator_kerr = integrator_kerr; p.rk_order = rk_order; p.eps_s = eps_s;
    p.ring_quality = ring_quality; p.ring_boost = ring_boost; p.t_sim = t_sim;
    p.turb_sigma = turb_sigma; p.turb_corr = turb_corr;
    p.flare_rate = flare_rate; p.flare_brightness = flare_brightness; p.seed = seed;
    return p;
}

App::App(GLFWwindow* window, bool force_cpu, float smoke_seconds)
    : window_(window), force_cpu_(force_cpu), smoke_seconds_(smoke_seconds) {
    start_time_ = std::chrono::steady_clock::now();
    last_time_ = glfwGetTime();
    glfwGetWindowSize(window_, &win_w_, &win_h_);

    const char* renderer = reinterpret_cast<const char*>(glGetString(GL_RENDERER));
    if (renderer) adapter_name_ = renderer;

    cpu_mode_ = force_cpu;
    if (force_cpu) {
        gpu_error_ = "CPU mode forced on the command line";
    } else {
        std::string err;
        if (!gpu_.init(err)) {
            gpu_error_ = err;
            cpu_mode_ = true;
        } else {
            gpu_ok_ = true;
        }
    }
    refresh_telemetry();
}

App::~App() = default;

void App::refresh_telemetry() {
    const auto& s = state_;
    const double rs_km = schwarzschild_km(s.log_mass);
    const double rh = horizon_rs(s.spin);
    const double rin = isco_rs(s.spin);
    const double rate = clock_rate(s.observer, s.dist);
    const double tidal = tidal_g(s.log_mass, s.dist);
    const bool crossed = s.dist < rh || (s.observer == ObserverMode::FreeFall && s.dist < 0.97);

    telemetry_.clear();
    auto add = [&](const std::string& label, const std::string& value, int color = 0) {
        telemetry_.push_back({label, value, color});
    };
    add("Schwarzschild radius", fmt_distance_km(rs_km));
    add("Distance", sig3(s.dist) + " Rs - " + fmt_distance_km(rs_km * s.dist));
    add("Inclination", std::to_string(90.0 - std::fabs(s.pitch * 180.0 / 3.14159265358979)).substr(0, 5) + " deg");
    double az = std::fmod(s.yaw * 180.0 / 3.14159265358979, 360.0);
    if (az < 0) az += 360.0;
    add("Azimuth", std::to_string(az).substr(0, 5) + " deg");
    add("Clock rate dtau/dt", std::to_string(rate).substr(0, 6), rate < 0.5 ? 2 : 0);
    add("Escape velocity", std::to_string(escape_velocity_fraction(s.dist) * 100.0).substr(0, 5) + " % c");
    char buf[128];
    std::snprintf(buf, sizeof(buf), "%.3f Rs", rh);
    add("Horizon", buf);
    std::snprintf(buf, sizeof(buf), "%.3f Rs", rin);
    add("ISCO (disk edge)", buf);
    add("Photon sphere", "1.50 Rs");
    add("Tidal, 2 m body", fmt_g(tidal), tidal > 10.0 ? 2 : 0);
    add("Status", crossed ? "HORIZON CROSSED" : "stable orbit", crossed ? 2 : 1);
    add("ISCO orbit period", fmt_time(isco_period_s(s.log_mass)));
    std::snprintf(buf, sizeof(buf), "%.2e K", hawking_temp_k(s.log_mass));
    add("Hawking temp", buf);
    add("Your clock", fmt_time(tau_));
    add("Far-away clock", fmt_time(t_));
    std::snprintf(buf, sizeof(buf), "%.0f fps - %dx%d", fps_, last_render_w_, last_render_h_);
    add("Frame rate", buf);
    std::snprintf(buf, sizeof(buf), "%d / 4", state_.tier + 1);
    add("Quality tier", buf);
    add("T_sim", std::to_string((long long)state_.t_sim) + " M", 0);
    add("Integrator", state_.integrator_kerr ? ("Kerr RK" + std::to_string(state_.rk_order)) : "Legacy", 0);
    add("GPU", cpu_mode_ ? "CPU safe mode" : adapter_name_, cpu_mode_ ? 2 : 1);
}

void App::reset() {
    state_ = AppState();
    tau_ = t_ = 0.0;
    phase_ = 0.0f;
    plunging_ = false;
    tel_timer_ = 1.0f;
}

void App::try_gpu_retry() {
    if (!gpu_ok_) return;
    std::string err;
    if (gpu_.init(err)) {
        cpu_mode_ = false;
        gpu_error_.clear();
    } else {
        gpu_error_ = err;
        cpu_mode_ = true;
    }
}

void App::update_simulation(float dt) {
    auto& s = state_;
    if (s.observer == ObserverMode::Orbiting) {
        s.yaw += dt * s.rotation * 0.5f * std::sqrt(0.5f / std::pow(s.dist, 3.0f));
    } else if (s.auto_orbit) {
        s.yaw += 0.06f * dt;
    }
    phase_ += dt * s.rotation * 0.5f;
    const double rate = clock_rate(s.observer, s.dist);
    tau_ += dt * rate;
    t_ += dt;

    if (plunging_) {
        if (s.observer == ObserverMode::FreeFall) {
            s.dist -= std::sqrt(1.0f / s.dist) * dt * 3.0f;
            if (s.dist < 0.97f) s.dist = 0.96f;
        } else {
            const float l = std::log(s.dist);
            const float nl = l + (std::log(1.3f) - l) * std::min(1.0f, dt * 0.3f);
            s.dist = std::exp(nl);
            if (s.dist < 1.32f) s.dist = 1.32f;
        }
    }
    s.dist = std::max(0.9f, std::min(60.0f, s.dist));
}

void App::frame() {
    const double now = glfwGetTime();
    float raw_dt = float(now - last_time_);
    last_time_ = now;
    const float dt = std::max(0.0f, std::min(raw_dt, 0.05f));
    if (raw_dt > 1e-5f) fps_ += (1.0f / raw_dt - fps_) * 0.05f;

    ImGui_ImplOpenGL3_NewFrame();
    ImGui_ImplGlfw_NewFrame();
    ImGui::NewFrame();
    ImGuiIO& io = ImGui::GetIO();

    // --- input ---------------------------------------------------------
    double mx, my;
    glfwGetCursorPos(window_, &mx, &my);
    if (!io.WantCaptureMouse && glfwGetMouseButton(window_, GLFW_MOUSE_BUTTON_LEFT) == GLFW_PRESS) {
        if (dragging_) {
            state_.yaw -= float(mx - last_mx_) * 0.005f;
            state_.pitch = std::max(-1.5f, std::min(1.5f, state_.pitch + float(my - last_my_) * 0.005f));
            plunging_ = false;
        }
        dragging_ = true;
    } else {
        dragging_ = false;
    }
    last_mx_ = mx;
    last_my_ = my;
    if (!io.WantCaptureMouse && std::fabs(io.MouseWheel) > 1e-6f) {
        state_.dist = std::max(1.3f, std::min(60.0f,
            state_.dist * std::exp(io.MouseWheel * 0.0012f)));
    }
    if (!io.WantTextInput && ImGui::IsKeyPressed(ImGuiKey_Space)) {
        state_.auto_orbit = !state_.auto_orbit;
    }
    if (!io.WantTextInput && ImGui::IsKeyPressed(ImGuiKey_H)) {
        show_hud_ = !show_hud_;
    }

    update_simulation(dt);

    // --- render target -------------------------------------------------
    int fbw, fbh;
    glfwGetFramebufferSize(window_, &fbw, &fbh);
    win_w_ = fbw;
    win_h_ = fbh;
    const float aspect = std::max(0.1f, float(fbw) / std::max(1, fbh));
    const float tier_frac = kTierFractions[std::max(0, std::min(3, state_.tier))];
    int rw = std::max(1, int(std::lround(fbw * state_.render_scale)));
    int rh = std::max(1, int(std::lround(fbh * state_.render_scale)));
    const unsigned budget = unsigned(700000 * tier_frac);
    if (unsigned(rw) * unsigned(rh) > budget && rw > 0 && rh > 0) {
        const float sc = std::sqrt(float(budget) / float(rw * rh));
        rw = std::max(1, int(std::lround(rw * sc)));
        rh = std::max(1, int(std::lround(rh * sc)));
    }

    const bool black = state_.observer == ObserverMode::FreeFall && state_.dist < 0.97f;
    const RenderParams p = state_.params(rw, rh, phase_);
    if (black) {
        display_tex_ = 0;
        last_render_w_ = last_render_h_ = 0;
    } else if (!cpu_mode_) {
        unsigned int tex = 0;
        if (p.integrator_kerr) {
            auto px = gpu_.render_kerr(p);
            tex = gpu_.upload_cpu(px, p.width, p.height);
        } else {
            tex = gpu_.render(p);
        }
        if (tex == 0) {
            gpu_error_ = "GPU render failed; switched to CPU renderer";
            std::fprintf(stderr, "%s\n", gpu_error_.c_str());
            cpu_mode_ = true;
            display_tex_ = 0;
        } else {
            display_tex_ = tex;
            last_render_w_ = rw;
            last_render_h_ = rh;
        }
    }
    if (!black && cpu_mode_) {
        int cw, ch;
        cpu_dims(state_.render_scale, aspect, cw, ch);
        const auto pixels = render_cpu(p, cw, ch);
        display_tex_ = gpu_.upload_cpu(pixels, cw, ch);
        last_render_w_ = cw;
        last_render_h_ = ch;
    }

    // --- paint ---------------------------------------------------------
    glViewport(0, 0, fbw, fbh);
    glClearColor(0, 0, 0, 1);
    glClear(GL_COLOR_BUFFER_BIT);
    if (display_tex_) {
        ImGui::GetBackgroundDrawList()->AddImage(
            static_cast<ImTextureID>(display_tex_),
            ImVec2(0, 0), ImVec2(float(fbw), float(fbh)), ImVec2(0, 1), ImVec2(1, 0));
    }

    build_ui();

    tel_timer_ += dt;
    if (tel_timer_ >= 0.2f) {
        tel_timer_ = 0.0f;
        refresh_telemetry();
    }
    gov_timer_ += dt;
    if (gov_timer_ >= 1.5f) {
        gov_timer_ = 0.0f;
        if (fps_ > 45.0f && state_.tier < 3) state_.tier++;
        else if (fps_ < 20.0f && state_.tier > 0) state_.tier--;
    }

    if (smoke_seconds_ > 0.0f) {
        const float elapsed = float(std::chrono::duration<double>(
            std::chrono::steady_clock::now() - start_time_).count());
        if (elapsed >= smoke_seconds_) {
            smoke_seconds_ = -1.0f;
            std::printf("SMOKE frames=%llu fps=%.1f phase=%.4f tau=%.4f t=%.4f render=%dx%d cpu=%d\n",
                        frame_count_ + 1, fps_, phase_, tau_, t_, last_render_w_, last_render_h_,
                        cpu_mode_ ? 1 : 0);
            std::fflush(stdout);
            close_requested_ = true;
        }
    }
    frame_count_++;

    ImGui::Render();
    ImGui_ImplOpenGL3_RenderDrawData(ImGui::GetDrawData());
}

void App::left_panel() {
    const float h = float(win_h_) - 24.0f;
    ImGui::SetNextWindowPos(ImVec2(12, 12), ImGuiCond_Always);
    ImGui::SetNextWindowSize(ImVec2(300, h), ImGuiCond_Always);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(12, 12));
    ImGui::PushStyleColor(ImGuiCol_WindowBg, kPanel);
    ImGui::PushStyleColor(ImGuiCol_Border, kBorder);
    ImGui::PushStyleColor(ImGuiCol_Text, kText);
    ImGui::PushStyleColor(ImGuiCol_FrameBg, kFill);
    ImGui::PushStyleColor(ImGuiCol_Button, kFill);
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(6, 5));
    if (ImGui::Begin("Controls", nullptr,
                     ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove |
                     ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoBringToFrontOnFocus)) {
        ImGui::PushStyleColor(ImGuiCol_Text, kAccent);
        ImGui::SetWindowFontScale(1.5f);
        ImGui::TextUnformatted("EVENT HORIZON");
        ImGui::SetWindowFontScale(1.0f);
        ImGui::PopStyleColor();
        ImGui::PushStyleColor(ImGuiCol_Text, kDim);
        ImGui::TextUnformatted("native black hole - G = c = 1 - Rs = 1");
        ImGui::PopStyleColor();
        ImGui::Spacing();

        if (ImGui::Button("Sgr A*")) state_.log_mass = 6.63f;
        ImGui::SameLine();
        if (ImGui::Button("M87*")) state_.log_mass = 9.81f;
        ImGui::SameLine();
        if (ImGui::Button("Cyg X-1")) state_.log_mass = 1.32f;
        if (ImGui::Button("Plunge")) plunging_ = true;
        ImGui::SameLine();
        if (ImGui::Button("Reset")) reset();
        ImGui::SameLine();
        if (ImGui::Button(cpu_mode_ ? "GPU mode" : "CPU mode")) {
            if (cpu_mode_) try_gpu_retry();
            else cpu_mode_ = true;
        }
        if (!gpu_error_.empty()) {
            ImGui::PushStyleColor(ImGuiCol_Text, kAccent);
            ImGui::TextWrapped("GPU: %s", gpu_error_.c_str());
            ImGui::PopStyleColor();
        }

        section("OBSERVER");
        ImGui::SliderFloat("Distance (Rs)", &state_.dist, 1.3f, 60.0f, "%.2f", ImGuiSliderFlags_Logarithmic);
        ImGui::SliderFloat("Mass log10(Msun)", &state_.log_mass, 0.5f, 10.0f, "%.2f");
        ImGui::SliderFloat("Field of view", &state_.fov, 35.0f, 110.0f, "%.0f");
        ImGui::SliderFloat("Spin a/M", &state_.spin, 0.0f, 0.998f, "%.3f");
        const char* obs_items[] = {"Static", "Orbiting (aberration)", "Free-fall plunge"};
        int obs = int(state_.observer);
        if (ImGui::Combo("Observer", &obs, obs_items, 3)) state_.observer = ObserverMode(obs);

        section("ACCRETION DISK");
        ImGui::SliderFloat("Inner temp (K)", &state_.temp, 3000.0f, 12000.0f, "%.0f");
        ImGui::SliderFloat(state_.thick < 0.01f ? "Disk thickness (thin)" : "Disk thickness",
                           &state_.thick, 0.0f, 1.5f, "%.2f");
        ImGui::SliderFloat("Jet power", &state_.jet, 0.0f, 2.0f, "%.2f");
        ImGui::SliderFloat("Brightness", &state_.brightness, 0.2f, 3.0f, "%.2f");
        ImGui::SliderFloat("Doppler beaming", &state_.doppler, 0.0f, 1.0f, "%.2f");
        ImGui::SliderFloat("Disk rotation rate", &state_.rotation, 0.0f, 20.0f, "%.1f");

        section("PHYSICS");
        ImGui::Checkbox("Gravitational lensing", &state_.lensing);
        ImGui::Checkbox("Accretion disk", &state_.disk);
        ImGui::Checkbox("Starfield", &state_.stars);
        ImGui::Checkbox("Auto orbit", &state_.auto_orbit);
        ImGui::Checkbox("Orbiting hot spot", &state_.hotspot);
        ImGui::Checkbox("Photographic tone map", &state_.aces);
        const char* view_items[] = {"Realistic", "Redshift map", "Temperature map"};
        if (ImGui::Combo("View", &state_.view, view_items, 3)) { /* value already updated */ }

        section("RENDER");
        ImGui::SliderFloat("Exposure", &state_.exposure, 0.3f, 3.0f, "%.2f");
        ImGui::SliderFloat("Bloom", &state_.bloom, 0.0f, 1.2f, "%.2f");
        ImGui::SliderFloat("Render scale", &state_.render_scale, 0.3f, 1.0f, "%.2f");
        ImGui::SliderInt("Ray steps", &state_.steps, 80, 420);
        ImGui::PushStyleColor(ImGuiCol_Text, kDim);
        ImGui::Text("pixel budget %.2f MPix - eff steps %d",
                    kTierFractions[state_.tier] * 0.7f,
                    int(std::lround(state_.steps * (0.5 + 0.5 * kTierFractions[state_.tier]))));
        ImGui::PopStyleColor();
    }
    ImGui::End();
    ImGui::PopStyleVar();
    ImGui::PopStyleVar();
    for (int i = 0; i < 5; i++) ImGui::PopStyleColor();
}

void App::right_panel() {
    const float h = float(win_h_) - 24.0f;
    ImGui::SetNextWindowPos(ImVec2(float(win_w_) - 312, 12), ImGuiCond_Always);
    ImGui::SetNextWindowSize(ImVec2(300, h), ImGuiCond_Always);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(12, 12));
    ImGui::PushStyleColor(ImGuiCol_WindowBg, kPanel);
    ImGui::PushStyleColor(ImGuiCol_Border, kBorder);
    ImGui::PushStyleColor(ImGuiCol_Text, kText);
    if (ImGui::Begin("Telemetry", nullptr,
                     ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove |
                     ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoBringToFrontOnFocus)) {
        ImGui::PushStyleColor(ImGuiCol_Text, kAccent);
        ImGui::TextUnformatted("TELEMETRY");
        ImGui::PopStyleColor();
        ImGui::Spacing();
        if (ImGui::BeginTable("telemetry", 2, ImGuiTableFlags_SizingFixedFit)) {
            for (const auto& row : telemetry_) {
                ImGui::TableNextRow();
                ImGui::TableSetColumnIndex(0);
                ImGui::PushStyleColor(ImGuiCol_Text, kDim);
                ImGui::TextUnformatted(row.label.c_str());
                ImGui::PopStyleColor();
                ImGui::TableSetColumnIndex(1);
                ImGui::PushStyleColor(ImGuiCol_Text, color_for(row.color));
                ImGui::TextUnformatted(row.value.c_str());
                ImGui::PopStyleColor();
            }
            ImGui::EndTable();
        }
        ImGui::Spacing();
        ImGui::PushStyleColor(ImGuiCol_Text, kDim);
        ImGui::TextWrapped("Approximations: gravitomagnetic spin term, analytic disk, phenomenological jet, procedural sky.");
        ImGui::PopStyleColor();
    }
    ImGui::End();
    ImGui::PopStyleColor();
    ImGui::PopStyleColor();
    ImGui::PopStyleColor();
    ImGui::PopStyleVar();
}

void App::build_ui() {
    if (show_hud_) {
        left_panel();
        right_panel();
        // reticle + footer on the background draw list
        const ImVec2 c(float(win_w_) * 0.5f, float(win_h_) * 0.5f);
        ImDrawList* dl = ImGui::GetBackgroundDrawList();
        const ImU32 col = IM_COL32(180, 220, 255, 90);
        dl->AddCircle(c, 42.0f, col, 48, 1.0f);
        dl->AddLine(ImVec2(c.x - 7, c.y), ImVec2(c.x + 7, c.y), col, 1.0f);
        dl->AddLine(ImVec2(c.x, c.y - 7), ImVec2(c.x, c.y + 7), col, 1.0f);
        ImGui::SetNextWindowPos(ImVec2(c.x, float(win_h_) - 22), ImGuiCond_Always, ImVec2(0.5f, 0.5f));
        ImGui::Begin("Footer", nullptr, ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove |
                     ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoBackground |
                     ImGuiWindowFlags_NoBringToFrontOnFocus | ImGuiWindowFlags_AlwaysAutoResize);
        ImGui::PushStyleColor(ImGuiCol_Text, kDim);
        ImGui::TextUnformatted("drag: orbit - wheel/pinch: distance - space: pause orbit - H: hide HUD");
        ImGui::PopStyleColor();
        ImGui::End();
    }
}

}  // namespace eh
