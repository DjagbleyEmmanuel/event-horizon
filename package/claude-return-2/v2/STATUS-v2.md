# Event Horizon v2: status (measured in a Linux sandbox, software GPU)

All numbers below were produced by the commands in `run_verification.sh` (rustc 1.75, g++, Python 3.12, Mesa llvmpipe
for OpenGL 4.5 and Vulkan). **Nothing here ran on a real GPU, and none of it ran inside your `/media/ghost/Pride`
repository or its Rust 1.93 toolchain.** Integration into your app (`gpu.rs`, `cpu.rs`, `app.rs`, HUD, CLI, governor) is NOT done.

## Results

| Test | Result | Measured |
|---|---|---|
| T1 gradients | PASS | 2.75e-8 |
| T2 conservation (full-length traces, eps 0.005) | PASS | dLz 3.8e-10, H 1.5e-9 (60 rays, 11 captured) |
| T3 weak deflection | PASS | 8.047308e-3 vs 4/b+15pi/(4b^2) = 8.047124e-3 (tol 1e-4) |
| T4 critical impact | PASS | 5.196152423 |
| T5 Kerr shadow vs analytic, 9 cases (a=.6,.9,.998 x 30/60/90 deg) | PASS | worst 0.164 % of diameter (tol 0.5 %) |
| T6 v1 regression | NOT RUN | v1 repo not reachable |
| T7 ring widths (face-on, Schwarzschild) | PASS | d3/d4 = 23.49, d4/d5 = 23.16 vs e^pi = 23.14 (d2/d3 = 30.5, pre-asymptotic) |
| T8 image orders, face-on | PASS | ring edges within 0.15 px of bisection; first lensed ring 6.00 px (pred. 6.05); order-2 sliver 0.21 px (sub-pixel) |
| T9 finite-distance shadow (analytic) | PASS | 3e-12 relative. Legacy-vs-Kerr comparison NOT RUN |
| T10 convergence | PASS | outline shift 4.5e-8 M |
| T11a determinism | PASS | same seed identical, other seed differs, image bitwise identical |
| T11b shear | PASS | azimuthal spread 0.135 -> 0.457 rad, ratio 3.39 (>= 1.5) |
| T11c orbital period | PASS | 96.09 M vs 96.11 M (6 peaks) |
| T11d echo | PASS | n>=1 peak 26.4 M after n=0; secondary weaker (0.032 of primary) |
| T11e light-travel time | PASS | far side of r~10 ring emitted 23.1 M earlier |
| T12 redshift identity | PASS | 2.1e-16 |
| T13 GPU vs f64 reference | PASS | GLSL and WGSL: 0.0001 % mean display difference, image order and capture flag identical in 100 % of pixels (a06, faceon, a0998, ergo60, a0pitch); worst case ergo_out 0.044 % |
| T14 cross-implementation | PARTIAL | C++/OSMesa, Python/moderngl, Rust/wgpu(WGSL) agree to <= 0.023 %. All run on the same llvmpipe, so this proves portability of the shader and the host code, not cross-vendor agreement. **C# not built** (NuGet is blocked in the sandbox) |
| T15 progressive vs 2x2 | PASS | 0.134 % (tol 2 %); ring-band roughness: single 0.0859, 2x2 0.0693, 64-frame 0.0619 |
| T16 NaN / blank | PASS | 7 scenes incl. a=0.998 at 1.9 M inside the ergosphere with an outward camera (Eulerian tetrad): all finite, none blank. An inward-looking camera that deep is black, which is physical |
| T17 smoke test of the app | NOT RUN | no app/HUD in the sandbox |
| T18 performance | SOFTWARE ONLY | llvmpipe, 1 core, 160x90: Kerr RK4 165 ms, RK2 86 ms (0.52x), RK4 at eps 0.06 140 ms. RK2 differs from RK4 by 0.005 % (eps .03) / 0.015 % (eps .06). Real-GPU fps unknown |

## Corrections to the earlier spec (copy into shared/reference_v2_notes.md)

1. Backward tracing uses the **outgoing** Kerr-Schild chart (`CH = -1`). Ingoing is singular for backward rays.
2. T2 needs eps_s = 0.005 (|H| reaches 4e-7 at 0.02), and full-length traces.
3. T7 pass criterion applies to d3/d4 and d4/d5; d2/d3 is reported as pre-asymptotic.
4. The **persistent hot spot is rigid**: it orbits at Omega(r0) at every radius. A spot following Omega(r) is sheared into a
   ring within about one orbit and has no period (T11c failed until this was changed).
5. Noise uses an integer hash (PCG3). A float hash gave different random fields on f32 and f64.
6. Scene escape radius is 120 M (spec value), capture margin r_plus + 0.01.
7. Output encoding: order count + 100 when captured; luminance split into total / order 0 / order 1 / order >= 2.

## What exists

- `rust-reference/` f64 reference: Kerr-Schild integrator, tetrad, redshift, scene model (disk, turbulence, shearing flares,
  rigid spot, image orders, light-curve luminances), CPU renderer, all checks. Run: `rcheck`, `rcheck time`, `rcheck gen <name> <preset>`.
- `shaders/reference_v2.glsl` Kerr shader (GLSL 330): RK4/RK2, image orders, turbulence, flares, spot, views 0-3, ring boost,
  jitter input for SSAA/progressive accumulation, sky modes. Hosts: `harness/harness.cpp` (C++, OSMesa), `harness/harness.py` (Python, moderngl).
- `wgpu/` Rust host (wgpu 0.19.4, compute) and `wgpu/src/kerr.wgsl`. `trace_pixel(fx, fy)` is reusable from a fragment shader.
  Cargo pins: `indexmap = 2.2.6` (newer releases need edition 2024; with Rust 1.93 you can use a current wgpu).
- `plots/` light curves (CSV + PNG), `screenshots/` four renders from the WGSL path.

## NOT done (be careful before reporting v2 complete)

- Integration into the real app: HUD controls, telemetry rows, CLI flags, quality governor, GPU-failure fallback to the Kerr CPU path,
  the 96x54 light-curve pass with async readback and the HUD plot (the shader already emits the per-order luminance channels it needs).
- Features not in the Kerr shader: thick/volumetric disk, jet, observer aberration (orbiting / free-fall modes), bloom, tone-map
  toggle. These still exist only in the legacy v1 path.
- C++ and C# apps (only test harnesses exist); Python app. C# has no code at all.
- T6, T9 legacy comparison, T17, real-GPU T18, and cross-vendor T14.
