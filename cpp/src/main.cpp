#include <GL/glew.h>
#include <GLFW/glfw3.h>
#include <imgui.h>
#include <imgui_impl_glfw.h>
#include <imgui_impl_opengl3.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"

#include "app.hpp"
#include "cpu.hpp"
#include "gpu.hpp"
#include "params.hpp"
#include "physics.hpp"

namespace {

struct Args {
    std::string screenshot;
    float yaw = 0.6f, pitch = 0.16f, dist = 14.0f, a = 0.6f, fov = 60.0f;
    int steps = 220, quality = 3, view = 0;
    float thick = 0.0f, jet = 0.5f, log_mass = 6.63f, temp = 6500.0f;
    float brightness = 1.2f, exposure = 1.1f, bloom = 0.0f, render_scale = 0.6f;
    std::string obs = "static";
    bool no_disk = false, no_stars = false, no_lens = false, test_sky = false;
    int width = 1280, height = 720;
    bool cpu = false, print_physics = false;
    float smoke = -1.0f;
    bool integrator_kerr = true;
    int rk = 4;
    float eps = 0.06f, ring_boost = 1.0f, turb = 0.7f, corr = 1.5f, flares = 1.5f, flare_brightness = 3.0f;
    bool ring_quality = false, test_flat_disk = false;
    double time = 0.0;
    unsigned seed = 1;
};

float getf(const std::string& s) { return std::strtof(s.c_str(), nullptr); }
int geti(const std::string& s) { return std::atoi(s.c_str()); }

Args parse(int argc, char** argv) {
    Args a;
    for (int i = 1; i < argc; i++) {
        std::string k = argv[i];
        auto next = [&]() -> std::string { return (i + 1 < argc) ? argv[++i] : std::string(); };
        if (k == "--screenshot") a.screenshot = next();
        else if (k == "--yaw") a.yaw = getf(next());
        else if (k == "--pitch") a.pitch = getf(next());
        else if (k == "--dist") a.dist = getf(next());
        else if (k == "--a") a.a = getf(next());
        else if (k == "--fov") a.fov = getf(next());
        else if (k == "--steps") a.steps = geti(next());
        else if (k == "--quality") a.quality = geti(next());
        else if (k == "--thick") a.thick = getf(next());
        else if (k == "--jet") a.jet = getf(next());
        else if (k == "--obs") a.obs = next();
        else if (k == "--view") a.view = geti(next());
        else if (k == "--width") a.width = geti(next());
        else if (k == "--height") a.height = geti(next());
        else if (k == "--log-mass") a.log_mass = getf(next());
        else if (k == "--temp") a.temp = getf(next());
        else if (k == "--brightness") a.brightness = getf(next());
        else if (k == "--exposure") a.exposure = getf(next());
        else if (k == "--bloom") a.bloom = getf(next());
        else if (k == "--render-scale") a.render_scale = getf(next());
        else if (k == "--smoke") a.smoke = getf(next());
        else if (k == "--integrator") a.integrator_kerr = next() != "legacy";
        else if (k == "--rk") a.rk = geti(next());
        else if (k == "--eps") a.eps = getf(next());
        else if (k == "--ring-quality") a.ring_quality = true;
        else if (k == "--ring-boost") a.ring_boost = getf(next());
        else if (k == "--time") a.time = std::strtod(next().c_str(), nullptr);
        else if (k == "--turb") a.turb = getf(next());
        else if (k == "--corr") a.corr = getf(next());
        else if (k == "--flares") a.flares = getf(next());
        else if (k == "--flare-brightness") a.flare_brightness = getf(next());
        else if (k == "--seed") a.seed = (unsigned)geti(next());
        else if (k == "--test-flat-disk") a.test_flat_disk = true;
        else if (k == "--no-disk") a.no_disk = true;
        else if (k == "--no-stars") a.no_stars = true;
        else if (k == "--no-lens") a.no_lens = true;
        else if (k == "--test-sky") a.test_sky = true;
        else if (k == "--cpu") a.cpu = true;
        else if (k == "--print-physics") a.print_physics = true;
        else if (k == "--help" || k == "-h") {
            std::printf("Event Horizon (C++20)\n"
                        "  --screenshot out.png [--yaw Y] [--pitch P] [--dist D] [--a SPIN]\n"
                        "  [--fov F] [--steps N] [--quality 0..3] [--thick T] [--jet J]\n"
                        "  [--obs static|orbit|fall] [--view 0|1|2] [--no-disk] [--no-stars]\n"
                        "  [--no-lens] [--test-sky] [--width W] [--height H] [--cpu]\n"
                        "  [--print-physics] [--smoke SECONDS]\n");
            std::exit(0);
        }
    }
    return a;
}

eh::ObserverMode parse_obs(const std::string& s) {
    if (s == "orbit" || s == "orbiting") return eh::ObserverMode::Orbiting;
    if (s == "fall" || s == "freefall" || s == "free-fall") return eh::ObserverMode::FreeFall;
    return eh::ObserverMode::Static;
}

eh::RenderParams params_from(const Args& a, int w, int h) {
    eh::RenderParams p;
    p.width = w;
    p.height = h;
    p.yaw = a.yaw;
    p.pitch = a.pitch;
    p.dist = a.dist;
    p.spin = a.a;
    p.fov_deg = a.fov;
    p.steps = a.steps;
    p.tier = std::max(0, std::min(3, a.quality));
    p.thick = a.thick;
    p.jet = a.jet;
    p.log_mass = a.log_mass;
    p.temp = a.temp;
    p.brightness = a.brightness;
    p.exposure = a.exposure;
    p.bloom = a.bloom;
    p.render_scale = a.render_scale;
    p.observer = parse_obs(a.obs);
    p.view = std::max(0, std::min(3, a.view));
    p.disk = !a.no_disk;
    p.stars = !a.no_stars;
    p.lensing = !a.no_lens;
    p.test_sky = a.test_sky;
    p.integrator_kerr = a.integrator_kerr;
    p.rk_order = (unsigned)a.rk;
    p.eps_s = a.eps;
    p.ring_quality = a.ring_quality;
    p.ring_boost = a.ring_boost;
    p.t_sim = a.time;
    p.turb_sigma = a.turb;
    p.turb_corr = a.corr;
    p.flare_rate = a.flares;
    p.flare_brightness = a.flare_brightness;
    p.seed = a.seed;
    (void)a.test_flat_disk;
    return p;
}

void check(const char* name, double got, double want, double tol, int& failures) {
    const bool ok = std::fabs(got - want) <= tol;
    if (!ok) failures++;
    std::printf("%-26s %-4s  measured %.8g expected %.8g tol %.3g\n",
                name, ok ? "PASS" : "FAIL", got, want, tol);
}

int print_physics() {
    int failures = 0;
    check("isco(a=0)", eh::isco_rs(0.0), 3.0, 1e-6, failures);
    check("rh(a=0)", eh::horizon_rs(0.0), 1.0, 1e-6, failures);
    check("isco(a=0.998)", eh::isco_rs(0.998), 0.62, 0.02, failures);
    check("rh(a=0.998)", eh::horizon_rs(0.998), 0.53, 0.01, failures);
    check("Sgr A* Rs [km]", eh::schwarzschild_km(6.63), 1.26e7, 1.26e7 * 0.02, failures);
    check("Sgr A* ISCO period [s]", eh::isco_period_s(6.63), 1940.0, 1940.0 * 0.02, failures);
    check("Sgr A* Hawking T [K]", eh::hawking_temp_k(6.63), 1.45e-14, 1.45e-14 * 0.02, failures);
    check("M87* Rs [km]", eh::schwarzschild_km(9.81), 1.9e10, 1.9e10 * 0.03, failures);
    check("Cyg X-1 tidal [g]", eh::tidal_g(1.32, 3.0), 1.8e5, 1.8e5 * 0.05, failures);
    check("clock static r=4", eh::clock_rate(eh::ObserverMode::Static, 4.0), 0.8660254038, 1e-3, failures);
    check("clock orbiting r=4", eh::clock_rate(eh::ObserverMode::Orbiting, 4.0), 0.7905694150, 1e-3, failures);
    check("clock freefall r=4", eh::clock_rate(eh::ObserverMode::FreeFall, 4.0), 0.75, 1e-3, failures);
    struct FmtCheck { const char* name; std::string got; std::string want; };
    FmtCheck fmt[] = {
        {"fmt km", eh::fmt_distance_km(950.0), "950 km"},
        {"fmt million km", eh::fmt_distance_km(1.26e7), "12.6 million km"},
        {"fmt AU", eh::fmt_distance_km(1.9e10), "127 AU"},
        {"fmt ms", eh::fmt_time(0.5), "500 ms"},
        {"fmt s", eh::fmt_time(32.3), "32.3 s"},
        {"fmt min", eh::fmt_time(1940.0), "32.3 min"},
        {"fmt h", eh::fmt_time(7200.0), "2.00 h"},
        {"fmt d", eh::fmt_time(172800.0), "2.00 d"},
    };
    for (const auto& f : fmt) {
        const bool ok = f.got == f.want;
        if (!ok) failures++;
        std::printf("%-26s %-4s  got \"%s\" want \"%s\"\n", f.name, ok ? "PASS" : "FAIL",
                    f.got.c_str(), f.want.c_str());
    }
    std::printf("\n%d checks, %d passed, %d failed\n", 20, 20 - failures, failures);
    return failures == 0 ? 0 : 1;
}

std::vector<uint8_t> upscale(const std::vector<uint8_t>& src, int sw, int sh, int dw, int dh) {
    std::vector<uint8_t> out(size_t(dw) * dh * 4);
    for (int y = 0; y < dh; y++) {
        const float sy = (float(y) + 0.5f) * sh / dh - 0.5f;
        const int y0 = std::max(0, int(std::floor(sy)));
        const int y1 = std::min(sh - 1, y0 + 1);
        const float fy = std::max(0.0f, std::min(1.0f, sy - y0));
        for (int x = 0; x < dw; x++) {
            const float sx = (float(x) + 0.5f) * sw / dw - 0.5f;
            const int x0 = std::max(0, int(std::floor(sx)));
            const int x1 = std::min(sw - 1, x0 + 1);
            const float fx = std::max(0.0f, std::min(1.0f, sx - x0));
            for (int c = 0; c < 4; c++) {
                const float a = float(src[(size_t(y0) * sw + x0) * 4 + c]) * (1 - fx) +
                                float(src[(size_t(y0) * sw + x1) * 4 + c]) * fx;
                const float b = float(src[(size_t(y1) * sw + x0) * 4 + c]) * (1 - fx) +
                                float(src[(size_t(y1) * sw + x1) * 4 + c]) * fx;
                out[(size_t(y) * dw + x) * 4 + c] = uint8_t(std::max(0.0f, std::min(255.0f, a * (1 - fy) + b * fy)));
            }
        }
    }
    return out;
}

int screenshot(const Args& a) {
    const int w = std::max(16, a.width), h = std::max(16, a.height);
    const auto p = params_from(a, w, h);
    std::vector<uint8_t> pixels;

    bool used_gpu = false;
    if (!a.cpu) {
        if (glfwInit()) {
            glfwWindowHint(GLFW_CONTEXT_VERSION_MAJOR, 4);
            glfwWindowHint(GLFW_CONTEXT_VERSION_MINOR, 3);
            glfwWindowHint(GLFW_OPENGL_PROFILE, GLFW_OPENGL_CORE_PROFILE);
            glfwWindowHint(GLFW_VISIBLE, GLFW_FALSE);
            GLFWwindow* window = glfwCreateWindow(w, h, "event-horizon-headless", nullptr, nullptr);
            if (window) {
                glfwMakeContextCurrent(window);
                if (glewInit() == GLEW_OK) {
                    eh::GpuRenderer gpu;
                    std::string err;
                    if (gpu.init(err)) {
                        if (p.integrator_kerr) {
                            pixels = gpu.render_kerr(p);
                            used_gpu = true;
                            std::printf("headless GPU: Kerr GLSL\n");
                        } else {
                        gpu.render(p);
                        int gw = 0, gh = 0;
                        std::string rerr;
                        if (gpu.read_main(gw, gh, pixels, rerr)) {
                            used_gpu = true;
                            std::printf("headless GPU: %s\n", reinterpret_cast<const char*>(glGetString(GL_RENDERER)));
                        } else {
                            std::fprintf(stderr, "GPU readback failed: %s\n", rerr.c_str());
                        }
                        }
                    } else {
                        std::fprintf(stderr, "GPU init failed: %s\nFalling back to the CPU renderer.\n", err.c_str());
                    }
                }
                glfwDestroyWindow(window);
            }
            glfwTerminate();
        }
    }
    if (!used_gpu) {
        const float aspect = float(w) / float(h);
        int cw, ch;
        eh::cpu_dims(a.render_scale, aspect, cw, ch);
        const auto low = eh::render_cpu(p, cw, ch);
        pixels = upscale(low, cw, ch, w, h);
        std::printf("CPU renderer: %dx%d upscaled to %dx%d\n", cw, ch, w, h);
    }

    if (pixels.size() != size_t(w) * h * 4) {
        std::fprintf(stderr, "pixel buffer size mismatch\n");
        return 1;
    }
    if (stbi_write_png(a.screenshot.c_str(), w, h, 4, pixels.data(), w * 4) == 0) {
        std::fprintf(stderr, "failed to write %s\n", a.screenshot.c_str());
        return 1;
    }
    std::printf("wrote %s (%dx%d, %d effective steps)\n", a.screenshot.c_str(), w, h, p.effective_steps());
    return 0;
}

void error_callback(int, const char* desc) { std::fprintf(stderr, "GLFW: %s\n", desc); }

}  // namespace

int main(int argc, char** argv) {
    const Args a = parse(argc, argv);
    if (a.print_physics) return print_physics();
    if (!a.screenshot.empty()) return screenshot(a);

    glfwSetErrorCallback(error_callback);
    if (!glfwInit()) {
        std::fprintf(stderr, "GLFW initialisation failed\n");
        return 1;
    }
    glfwWindowHint(GLFW_CONTEXT_VERSION_MAJOR, 4);
    glfwWindowHint(GLFW_CONTEXT_VERSION_MINOR, 3);
    glfwWindowHint(GLFW_OPENGL_PROFILE, GLFW_OPENGL_CORE_PROFILE);
    GLFWwindow* window = glfwCreateWindow(1280, 720, "Event Horizon", nullptr, nullptr);
    if (!window) {
        std::fprintf(stderr, "window creation failed (OpenGL 4.3 core required)\n");
        glfwTerminate();
        return 1;
    }
    glfwMakeContextCurrent(window);
    if (glewInit() != GLEW_OK) {
        std::fprintf(stderr, "GLEW initialisation failed\n");
        glfwDestroyWindow(window);
        glfwTerminate();
        return 1;
    }
    glfwSwapInterval(1);

    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO();
    io.IniFilename = nullptr;
    io.Fonts->AddFontDefault();
    const char* mono = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf";
    if (std::FILE* f = std::fopen(mono, "rb")) {
        std::fclose(f);
        io.Fonts->AddFontFromFileTTF(mono, 13.0f);
    }
    ImGui::StyleColorsDark();
    ImGui_ImplGlfw_InitForOpenGL(window, true);
    ImGui_ImplOpenGL3_Init("#version 430");

    eh::App app(window, a.cpu, a.smoke);
    while (!glfwWindowShouldClose(window) && !app.should_close()) {
        glfwPollEvents();
        app.frame();
        glfwSwapBuffers(window);
    }
    eh::GpuRenderer dummy;  // held by App; nothing to do here

    ImGui_ImplOpenGL3_Shutdown();
    ImGui_ImplGlfw_Shutdown();
    ImGui::DestroyContext();
    glfwDestroyWindow(window);
    glfwTerminate();
    return 0;
}
