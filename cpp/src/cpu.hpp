#pragma once

#include <cstdint>
#include <vector>

#include "params.hpp"

namespace eh {

// CPU fallback dimensions: CH = round(200*min(renderScale,0.8)), width from aspect, max 480.
void cpu_dims(float render_scale, float aspect, int& out_w, int& out_h);

// Renders RGBA8 pixels (top-left origin), row-major.
std::vector<uint8_t> render_cpu(const RenderParams& p, int w, int h);

}  // namespace eh
