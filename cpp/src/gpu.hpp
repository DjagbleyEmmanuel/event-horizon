#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "params.hpp"

namespace eh {

// GL 4.3 renderer: black-hole FBO, optional bloom/present, CPU texture upload.
class GpuRenderer {
public:
    GpuRenderer() = default;
    ~GpuRenderer();
    GpuRenderer(const GpuRenderer&) = delete;
    GpuRenderer& operator=(const GpuRenderer&) = delete;

    bool init(std::string& error);
    // Renders at p.width x p.height. Returns the GL texture to display.
    unsigned int render(const RenderParams& p);
    // Kerr shader render; returns RGBA8 pixels (top-down).
    std::vector<uint8_t> render_kerr(const RenderParams& p);
    // Reads the main (pre-bloom) RGBA8 image, top-left origin.
    bool read_main(int& w, int& h, std::vector<uint8_t>& rgba, std::string& error);
    unsigned int upload_cpu(const std::vector<uint8_t>& rgba, int w, int h);
    unsigned int display_texture() const { return display_tex_; }
    int render_w() const { return w_; }
    int render_h() const { return h_; }
    void shutdown();

private:
    bool ensure_targets(int w, int h, std::string& error);
    void destroy_targets();

    unsigned int prog_main_ = 0, prog_bloom_ = 0, prog_present_ = 0;
    unsigned int vao_ = 0;
    unsigned int fbo_main_ = 0, tex_main_ = 0;
    unsigned int fbo_bloom_ = 0, tex_bloom_ = 0;
    unsigned int fbo_out_ = 0, tex_out_ = 0;
    unsigned int cpu_tex_ = 0;
    int cpu_w_ = 0, cpu_h_ = 0;
    int w_ = 0, h_ = 0;
    unsigned int display_tex_ = 0;
    unsigned int prog_kerr_ = 0, fbo_kerr_ = 0, tex_kerr_ = 0;
    int kerr_w_ = 0, kerr_h_ = 0;

    struct MainLoc {
        int R = -1, C = -1, ph = -1, fov = -1, tK = -1, br = -1, dop = -1, lens = -1,
            ex = -1, stars = -1, steps = -1, diskOn = -1, rh = -1, rin = -1, spin = -1,
            thick = -1, jet = -1, hs = -1, aces = -1, view = -1, testSky = -1, bv = -1;
    } loc_;
};

}  // namespace eh
