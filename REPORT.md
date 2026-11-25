# VERIFICATION REPORT

ROOT: `/media/ghost/Pride/event-horizon/`
Machine: Linux, Intel HD Graphics 630 + NVIDIA GTX 1050 (4 GB), 1280×720 display (`:0`),
Rust 1.93, GCC 13.3, Python 3.12, local .NET 8.0.428 SDK. Build-time network was available;
runtime is fully offline. The fallback-folder clause of section 1 did **not** apply.

## Build status

| Language | Build command | Result |
|---|---|---|
| Rust | `rust/build.sh` | PASS — `cargo build --release`, wgpu 29 / WGSL |
| C++20 | `cpp/build.sh` | PASS — CMake 3.28, `event-horizon` + `event-horizon-tests` |
| Python | `python/build.sh` | PASS — venv + pinned wheels, 6 unittests |
| C# | `csharp/build.sh` | PASS — .NET 8, Silk.NET 2.22, ImageSharp 3.1.12 |

## Section 14 — executed checks

### 1. Physics unit tests (all four languages)

20/20 checks PASS in each language: `isco(0)=3`, `rh(0)=1`, `isco(0.998)=0.618485`,
`rh(0.998)=0.531607`; Sgr A\* Rs = 12,596,893 km, ISCO period = 1940.08 s,
Hawking T = 1.4464e-14 K; M87\* Rs = 1.9066e10 km (127 AU); Cyg X-1 tidal = 178,293 g;
clock rates at r=4 = 0.866025 / 0.790569 / 0.750000; all eight formatter examples.
Rust additionally passed 6 `#[cfg(test)]` physics tests. Commands:
`rust/run.sh --print-physics`, `cpp/run.sh --print-physics`, `python/run.sh --print-physics`,
`csharp/run.sh --print-physics` (plus `cargo test`, `cpp/build.sh`, `python/build.sh`).

### 2. Shadow size — PASS

Command (each language, with its prefix): `--a 0 --pitch 1.5 --dist 14 --fov 60
--width 1280 --height 720 --steps 420 --quality 3 --no-disk --no-stars --test-sky`.

| Implementation | Measured dark-disc radius | Expected range |
|---|---|---|
| Rust | 231.97 px | 215–238 px |
| C++ | 231.97 px | 215–238 px |
| Python | 231.97 px | 215–238 px |
| C# | 231.97 px | 215–238 px |
| CPU fallback (all) | 228.26 px (213×120 → 1280×720) | 215–238 px |

Shadow centre (640.0, 359.5) = image centre. The analytic expectation is 226 px
(`b = sqrt(27)/2 = 2.598 Rs`, `theta = asin((b/dist)·sqrt(1-1/dist))`,
`radius = H·F·tan(theta)`); the 2.6 % excess is the finite-step pseudo-Newtonian integrator.
See README deviation 1 for why the reference's per-step velocity renormalisation could not be
kept. Screenshots: `screenshots/{rust,cpp,python,csharp}-shadow.png`.

### 3. Face-on disk — PASS (with documented jet caveat)

`--a 0 --pitch 1.5 --dist 14 --jet 0`: centre luminance 0.000, surrounding ring 0.326–0.329
for every language; dark centre surrounded by a bright ring. With the default `jet = 0.5`
the literal command gives a bright pole-on jet core (min luminance 0.546) — README deviation 3.
Screenshots: `screenshots/<lang>-faceon.png`; `screenshots/rust-faceon-jetdefault.png`
shows the unmodified command.

### 4. Edge-on disk — PASS

`--a 0 --pitch 0.1 --dist 14`; disk band (32–68 % of image height), bright pixels:

| Implementation | Left mean | Right mean | Right/Left | Left B/R | Right B/R |
|---|---|---|---|---|---|
| Rust | 0.516 | 0.773 | 1.498 | 0.769 | 0.987 |
| C++ | 0.516 | 0.773 | 1.497 | 0.769 | 0.987 |
| Python | 0.516 | 0.773 | 1.497 | 0.769 | 0.987 |
| C# | 0.516 | 0.773 | 1.497 | 0.769 | 0.987 |

The approaching (right) side is ~50 % brighter and bluer (B/R +0.217). The lensed disk is
visibly bent above and below the shadow. Screenshots: `screenshots/<lang>-edgeon.png`;
full data in `screenshots/<lang>-metrics.json`.

### 5. Lensing off — PASS

`--no-lens --pitch 0.4`: plain small black disc with a flat tilted disk and no photon arcs
(verified by image inspection and by comparison with the lensed renders).
Screenshots: `screenshots/<lang>-nolens.png`.

### 6. Spin — PASS

`--a 0.9 --pitch 0.3` vs `--a 0` in `--test-sky` mode (1280×720):

- a=0: shadow centroid (639.5, 359.5), axis ratio 1.000, area 168,994 px.
- a=0.9: centroid (731.2, 358.9) → **91.7 px off-centre**, axis ratio 1.780, area 141,316 px.

All four implementations agree to <0.1 px. The shadow is visibly off-centre and flattened.
Screenshots: `screenshots/<lang>-spin.png`, `<lang>-spin-sky.png`, `<lang>-spin0-sky.png`.

### 7. Thick disk + jet, free-fall plunge — PASS (no NaNs)

`--thick 0.6 --jet 1 --pitch 0.3`: non-blank in every language (mean luminance 0.337,
std 0.138); the volumetric disk produces a broad brown haze, which is the reference model's
behaviour. Screenshots: `screenshots/<lang>-thickjet.png`.
`--obs fall --dist 2 --fov 110`: non-blank (max luminance 0.071), no NaNs.
Screenshots: `screenshots/<lang>-freefall.png`. With the default 60° FOV the image is fully
black because forward aberration enlarges the shadow past the field of view
(`screenshots/rust-freefall-default.png`); documented in README deviation 4.

### 8. NaN / blank check — PASS

`shared/verify_report.py` reports `nan_pixels = 0`, `all_black = false`, `single_colour = false`
and non-zero variance for every delivered screenshot in all four languages. PNG is 8-bit, so
NaN cannot be represented; both GPU and CPU paths clamp before writing.

### 9. Cross-implementation check — PASS (limit 4 %)

Same state `--a 0.6 --pitch 0.3 --dist 14`, 1280×720, mean absolute RGB difference as a
fraction of full scale:

| Pair | Difference |
|---|---|
| Rust / C++ | 0.1468 % |
| Rust / Python | 0.1468 % |
| Rust / C# | 0.1468 % |
| C++ / Python | 0.00016 % |
| C++ / C# | 0.0000 % |
| Python / C# | 0.00016 % |

All GPU paths are effectively identical; the small Rust offset is antialiasing/present-path
differences (wgpu samples the presented texture with a linear filter, GL displays the FBO
texture directly). Screenshots: `screenshots/<lang>-cross.png`.

### 10. Interactive smoke test — PASS

Every language ran a native window for ≥6 s (`--smoke N`); frames, disk phase and both clocks
all advanced monotonically:

| Language | Path | Frames | Reported fps | Render size |
|---|---|---|---|---|
| Rust | GPU, display :0 | 482 / 8 s | 60.8 | 768×432 |
| Rust | GPU, Xvfb | 306 / 8 s | 39.2 | 611×344 |
| Rust | CPU forced | 182 / 8 s | 24.1 | 213×120 |
| C++ | GPU, display :0 | 281 / 8 s | 34.6 | 611×344 |
| C++ | CPU forced | 125 / 8 s | 17.1 | 213×120 |
| Python | GPU, Xvfb | 80 / 6 s | 14.0 | 611×344 |
| Python | CPU forced | 93 / 6 s | 16.7 | 213×120 |
| C# | GPU, display :0 | 282 / 8 s | 35.5 | 611×344 |
| C# | CPU forced | 91 / 6 s | 17.0 | 213×120 |

Memory (Rust, 20 s GPU session, RSS sampled from `/proc`): 202.7 MB → 205.0 MB during the
first 6 s of warm-up, then 205.05 → 205.13 MB over the remaining 12 s (~+80 kB, flat).
The other three implementations ran the same frame loop without growth being observed, but
only the Rust session was sampled at 2 s intervals. A screenshot of the live C++ window
confirmed the disk orientation, reticle and both HUD panels.

### 11. Forced CPU / GPU-failure fallback — PASS

`--cpu` in every language starts the multithreaded CPU renderer (213×120 rayon / OpenMP /
numba `prange` / `Parallel.For`, ≤150 steps), displays it linearly upscaled, keeps the disk
phase and telemetry clocks advancing, and prints a `SMOKE ... cpu=1` line. All four apps also
implement automatic fallback: a GPU pipeline/GL initialisation or render exception is logged
to stderr and switches to CPU, and the "GPU mode" button rebuilds the pipeline. Only the
`--cpu` forced path was deliberately exercised; a corrupted-shader failure was not injected.
(The Python headless run did exercise the fallback once, after an early moderngl API error,
and produced a valid CPU screenshot.)

## Known issues / limitations

- The un-normalised position step (README deviation 1) is required by the spec's own shadow
  number; the shader is otherwise a verbatim port.
- Default `jet = 0.5` obscures the pole-on shadow centre; see the face-on caveat above.
- The CPU fallback omits thick disk, jet, map views and aberration (allowed by section 13).
- ImageSharp 3.1.12 has NuGet advisory warnings; 4.x requires a paid licence, so 3.1.12 was
  pinned. It is only used to write PNG bytes produced by our own renderer.
- C++ uses GLEW rather than glad; Python needs PyOpenGL for the ImGui backend.
- Headless GL picks the Intel device in C++/Python/C# and Vulkan/GTX 1050 in Rust; the
  cross-implementation diff shows this has no measurable effect on the image.

## Files

- Source: `rust/`, `cpp/`, `python/`, `csharp/`
- Specs: `shared/reference.glsl`, `shared/spec_constants.json`, `shared/test_vectors.json`
- Tools: `shared/verify_images.py`, `shared/verify_report.py`
- Screenshots and measured metrics: `screenshots/` (`<lang>-*.png`, `<lang>-metrics.json`)

Milestone commits are recorded in `git log` (spec + each language + final docs).
