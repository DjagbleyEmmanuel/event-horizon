#include "gpu.hpp"

#include <GL/glew.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>

#include "shaders.hpp"

namespace eh {

namespace {

GLuint compile(GLenum type, const char* src, const char* name, std::string& error) {
    GLuint s = glCreateShader(type);
    glShaderSource(s, 1, &src, nullptr);
    glCompileShader(s);
    GLint ok = 0;
    glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        GLint len = 0;
        glGetShaderiv(s, GL_INFO_LOG_LENGTH, &len);
        std::string log(size_t(std::max(len, 1)), '\0');
        glGetShaderInfoLog(s, len, nullptr, log.data());
        error = std::string("shader compile failed (") + name + "):\n" + log;
        std::fprintf(stderr, "%s\n", error.c_str());
        glDeleteShader(s);
        return 0;
    }
    return s;
}

GLuint link(const char* vs, const char* fs, const char* name, std::string& error) {
    GLuint v = compile(GL_VERTEX_SHADER, vs, name, error);
    if (!v) return 0;
    GLuint f = compile(GL_FRAGMENT_SHADER, fs, name, error);
    if (!f) { glDeleteShader(v); return 0; }
    GLuint p = glCreateProgram();
    glAttachShader(p, v);
    glAttachShader(p, f);
    glLinkProgram(p);
    glDeleteShader(v);
    glDeleteShader(f);
    GLint ok = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    if (!ok) {
        GLint len = 0;
        glGetProgramiv(p, GL_INFO_LOG_LENGTH, &len);
        std::string log(size_t(std::max(len, 1)), '\0');
        glGetProgramInfoLog(p, len, nullptr, log.data());
        error = std::string("program link failed (") + name + "):\n" + log;
        std::fprintf(stderr, "%s\n", error.c_str());
        glDeleteProgram(p);
        return 0;
    }
    return p;
}

unsigned int make_tex(int w, int h) {
    GLuint t = 0;
    glGenTextures(1, &t);
    glBindTexture(GL_TEXTURE_2D, t);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    return t;
}

unsigned int make_fbo(unsigned int tex) {
    GLuint f = 0;
    glGenFramebuffers(1, &f);
    glBindFramebuffer(GL_FRAMEBUFFER, f);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
    GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    if (status != GL_FRAMEBUFFER_COMPLETE) return 0;
    return f;
}

}  // namespace

GpuRenderer::~GpuRenderer() { shutdown(); }

bool GpuRenderer::init(std::string& error) {
    prog_main_ = link(kFullscreenVS, kBlackHoleFS, "black-hole", error);
    if (!prog_main_) return false;
    prog_bloom_ = link(kFullscreenVS, kBloomFS, "bloom", error);
    if (!prog_bloom_) return false;
    prog_present_ = link(kFullscreenVS, kPresentFS, "present", error);
    if (!prog_present_) return false;

    glGenVertexArrays(1, &vao_);

    loc_.R = glGetUniformLocation(prog_main_, "R");
    loc_.C = glGetUniformLocation(prog_main_, "C");
    loc_.ph = glGetUniformLocation(prog_main_, "ph");
    loc_.fov = glGetUniformLocation(prog_main_, "fov");
    loc_.tK = glGetUniformLocation(prog_main_, "tK");
    loc_.br = glGetUniformLocation(prog_main_, "br");
    loc_.dop = glGetUniformLocation(prog_main_, "dop");
    loc_.lens = glGetUniformLocation(prog_main_, "lens");
    loc_.ex = glGetUniformLocation(prog_main_, "ex");
    loc_.stars = glGetUniformLocation(prog_main_, "stars");
    loc_.steps = glGetUniformLocation(prog_main_, "steps");
    loc_.diskOn = glGetUniformLocation(prog_main_, "diskOn");
    loc_.rh = glGetUniformLocation(prog_main_, "rh");
    loc_.rin = glGetUniformLocation(prog_main_, "rin");
    loc_.spin = glGetUniformLocation(prog_main_, "spin");
    loc_.thick = glGetUniformLocation(prog_main_, "thick");
    loc_.jet = glGetUniformLocation(prog_main_, "jet");
    loc_.hs = glGetUniformLocation(prog_main_, "hs");
    loc_.aces = glGetUniformLocation(prog_main_, "aces");
    loc_.view = glGetUniformLocation(prog_main_, "view");
    loc_.testSky = glGetUniformLocation(prog_main_, "testSky");
    loc_.bv = glGetUniformLocation(prog_main_, "bv");
    return true;
}

void GpuRenderer::destroy_targets() {
    if (fbo_main_) glDeleteFramebuffers(1, &fbo_main_);
    if (fbo_bloom_) glDeleteFramebuffers(1, &fbo_bloom_);
    if (fbo_out_) glDeleteFramebuffers(1, &fbo_out_);
    if (tex_main_) glDeleteTextures(1, &tex_main_);
    if (tex_bloom_) glDeleteTextures(1, &tex_bloom_);
    if (tex_out_) glDeleteTextures(1, &tex_out_);
    fbo_main_ = fbo_bloom_ = fbo_out_ = 0;
    tex_main_ = tex_bloom_ = tex_out_ = 0;
    w_ = h_ = 0;
    display_tex_ = 0;
}

bool GpuRenderer::ensure_targets(int w, int h, std::string& error) {
    if (w_ == w && h_ == h && fbo_main_ && fbo_out_ && fbo_bloom_) return true;
    destroy_targets();
    w_ = w;
    h_ = h;
    tex_main_ = make_tex(w, h);
    fbo_main_ = make_fbo(tex_main_);
    const int bw = std::max(1, w / 8), bh = std::max(1, h / 8);
    tex_bloom_ = make_tex(bw, bh);
    fbo_bloom_ = make_fbo(tex_bloom_);
    tex_out_ = make_tex(w, h);
    fbo_out_ = make_fbo(tex_out_);
    if (!fbo_main_ || !fbo_bloom_ || !fbo_out_) {
        error = "failed to create framebuffers";
        return false;
    }
    return true;
}

unsigned int GpuRenderer::render(const RenderParams& p) {
    std::string err;
    if (!ensure_targets(std::max(1, p.width), std::max(1, p.height), err)) {
        std::fprintf(stderr, "GPU target creation failed: %s\n", err.c_str());
        return 0;
    }
    const auto cam = p.camera_pos();
    const auto bv = p.beta();

    glBindFramebuffer(GL_FRAMEBUFFER, fbo_main_);
    glViewport(0, 0, w_, h_);
    glDisable(GL_DEPTH_TEST);
    glUseProgram(prog_main_);
    glUniform2f(loc_.R, float(w_), float(h_));
    glUniform3f(loc_.C, cam[0], cam[1], cam[2]);
    glUniform1f(loc_.ph, p.phase);
    glUniform1f(loc_.fov, 1.0f / std::tan(p.fov_deg * 0.017453292519943295f * 0.5f));
    glUniform1f(loc_.tK, p.temp);
    glUniform1f(loc_.br, p.brightness);
    glUniform1f(loc_.dop, p.doppler);
    glUniform1f(loc_.lens, p.lensing ? 1.0f : 0.0f);
    glUniform1f(loc_.ex, p.exposure);
    glUniform1f(loc_.stars, p.stars ? 1.0f : 0.0f);
    glUniform1f(loc_.steps, float(p.effective_steps()));
    glUniform1f(loc_.diskOn, p.disk ? 1.0f : 0.0f);
    glUniform1f(loc_.rh, p.rh());
    glUniform1f(loc_.rin, p.rin());
    glUniform1f(loc_.spin, p.spin);
    glUniform1f(loc_.thick, p.thick);
    glUniform1f(loc_.jet, p.jet);
    glUniform1f(loc_.hs, p.hotspot ? 1.0f : 0.0f);
    glUniform1f(loc_.aces, p.aces ? 1.0f : 0.0f);
    glUniform1f(loc_.view, float(p.view));
    glUniform1f(loc_.testSky, p.test_sky ? 1.0f : 0.0f);
    glUniform3f(loc_.bv, bv[0], bv[1], bv[2]);
    glBindVertexArray(vao_);
    glDrawArrays(GL_TRIANGLES, 0, 3);

    display_tex_ = tex_main_;
    if (p.bloom > 0.0f) {
        glBindFramebuffer(GL_FRAMEBUFFER, fbo_bloom_);
        glViewport(0, 0, std::max(1, w_ / 8), std::max(1, h_ / 8));
        glUseProgram(prog_bloom_);
        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, tex_main_);
        glUniform1i(glGetUniformLocation(prog_bloom_, "uSrc"), 0);
        glUniform2f(glGetUniformLocation(prog_bloom_, "uTexel"), 1.0f / float(std::max(1, w_ / 8)),
                    1.0f / float(std::max(1, h_ / 8)));
        glDrawArrays(GL_TRIANGLES, 0, 3);

        glBindFramebuffer(GL_FRAMEBUFFER, fbo_out_);
        glViewport(0, 0, w_, h_);
        glUseProgram(prog_present_);
        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, tex_main_);
        glActiveTexture(GL_TEXTURE1);
        glBindTexture(GL_TEXTURE_2D, tex_bloom_);
        glUniform1i(glGetUniformLocation(prog_present_, "uMain"), 0);
        glUniform1i(glGetUniformLocation(prog_present_, "uBloom"), 1);
        glUniform1f(glGetUniformLocation(prog_present_, "uBloomStrength"), p.bloom);
        glDrawArrays(GL_TRIANGLES, 0, 3);
        glActiveTexture(GL_TEXTURE0);
        display_tex_ = tex_out_;
    }
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glUseProgram(0);
    glBindVertexArray(0);
    return display_tex_;
}

bool GpuRenderer::read_main(int& w, int& h, std::vector<uint8_t>& rgba, std::string& error) {
    if (!fbo_main_) {
        error = "no render target";
        return false;
    }
    w = w_;
    h = h_;
    std::vector<uint8_t> raw(size_t(w) * h * 4);
    glBindFramebuffer(GL_FRAMEBUFFER, fbo_main_);
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, raw.data());
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    rgba.resize(raw.size());
    for (int y = 0; y < h; y++) {
        std::memcpy(&rgba[size_t(y) * w * 4], &raw[size_t(h - 1 - y) * w * 4], size_t(w) * 4);
    }
    return true;
}

unsigned int GpuRenderer::upload_cpu(const std::vector<uint8_t>& rgba, int w, int h) {
    if (!cpu_tex_ || cpu_w_ != w || cpu_h_ != h) {
        if (cpu_tex_) glDeleteTextures(1, &cpu_tex_);
        cpu_tex_ = make_tex(w, h);
        cpu_w_ = w;
        cpu_h_ = h;
    }
    // Flip rows so the texture is stored bottom-up like GL render targets.
    std::vector<uint8_t> flipped(size_t(w) * h * 4);
    for (int y = 0; y < h; y++) {
        std::memcpy(&flipped[size_t(y) * w * 4], &rgba[size_t(h - 1 - y) * w * 4], size_t(w) * 4);
    }
    glBindTexture(GL_TEXTURE_2D, cpu_tex_);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, flipped.data());
    return cpu_tex_;
}

void GpuRenderer::shutdown() {
    destroy_targets();
    if (cpu_tex_) glDeleteTextures(1, &cpu_tex_);
    if (vao_) glDeleteVertexArrays(1, &vao_);
    if (prog_main_) glDeleteProgram(prog_main_);
    if (prog_bloom_) glDeleteProgram(prog_bloom_);
    if (prog_present_) glDeleteProgram(prog_present_);
    cpu_tex_ = vao_ = prog_main_ = prog_bloom_ = prog_present_ = 0;
}

}  // namespace eh
