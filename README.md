# EVENT HORIZON — native black-hole simulator

Four native, offline implementations of the same GPU fragment-shader ray tracer with a
multithreaded CPU fallback: **Rust (wgpu/WGSL)**, **C++20 (OpenGL 4.3/GLSL)**,
**Python (moderngl/GLSL)** and **C# (.NET 8, Silk.NET/GLSL)**.

ROOT: `/media/ghost/Pride/event-horizon/`

Units: `G = c = 1`, `Rs = 1`, `M = 0.5`. The canonical shader is
`shared/reference.glsl`; each language ports it (see the one documented deviation below).
No network access at runtime, no external simulation assets, no web views.

## Build and run (one command each)

```bash
# Rust
/media/ghost/Pride/event-horizon/rust/build.sh
/media/ghost/Pride/event-horizon/rust/run.sh            # opens the window

# C++20
/media/ghost/Pride/event-horizon/cpp/build.sh            # builds + runs unit tests
/media/ghost/Pride/event-horizon/cpp/run.sh

# Python
/media/ghost/Pride/event-horizon/python/build.sh         # creates venv + runs unit tests
/media/ghost/Pride/event-horizon/python/run.sh

# C# (.NET 8)
/media/ghost/Pride/event-horizon/csharp/build.sh
/media/ghost/Pride/event-horizon/csharp/run.sh
```

All builds, dependency caches (Python venv, .NET SDK/NuGet) and screenshots stay under ROOT.
The C# SDK was installed locally because `dotnet` was not on the machine.

Headless examples (all flags are identical in every language):

```bash
rust/run.sh --screenshot ../../screenshots/rust-shadow.png \
  --a 0 --pitch 1.5 --dist 14 --fov 60 --width 1280 --height 720 \
  --steps 420 --quality 3 --no-disk --no-stars --test-sky
rust/run.sh --print-physics
rust/run.sh --screenshot /tmp/frame.png --obs fall --dist 2 --fov 110 --cpu
```

`--smoke N` runs the window for N seconds, prints a `SMOKE ...` line (frames, fps, disk phase,
both clocks, render size, CPU flag) and exits; it is used for the interactive verification.

## v2 Kerr upgrade (work in progress on branch `kerr-upgrade`)

Phase 0 (prograde `+Y` disk convention) is complete and committed. The Rust f64 Kerr reference
(`rust/src/kerr.rs`) and its CLI checks (`--kerr-checks`, `--check-gradients`,
`--check-conservation`, `--check-deflection`, `--check-redshift`, `--ring-widths`,
`--shadow-outline`) are implemented. Measured status: all nine executed f64 checks PASS
(T1/T2/T3/T4/T5/T7/T9/T10/T12); T8/T11/T13–T18 NOT DONE. The GPU shader, new HUD controls, photon-ring views,
turbulence/flares/light curve and the C++/Python/C# v2 ports are not implemented yet.

The live Rust GPU path now uses the Kerr WGSL shader; the Rust CPU Kerr renderer is available with `--integrator kerr --cpu` and exposes
`--time`, `--seed`, `--turb`, `--corr`, `--flares`, `--flare-brightness`, `--view 3`,
`--test-flat-disk`, `--ring-quality`, `--eps`, `--rk` and `--ring-boost`.
A separate `kerr-v2/` tree contains the f64 reference, scene/time checks, GLSL/WGSL Kerr
shaders and GPU comparison harnesses. See `REPORT-v2.md` for the measured numbers, the numerical corrections made to the hand-derived
equations, and the honest list of unfinished items.

## Debian package

A single `.deb` bundles all four implementations, the local Python venv, the .NET 8 SDK and
NuGet cache, docs, shared specs and screenshots:

```bash
/media/ghost/Pride/event-horizon/package/build_deb.sh    # rebuilds the package
/media/ghost/Pride/event-horizon/package/verify_deb.sh   # verifies it without installing
sudo dpkg -i /media/ghost/Pride/event-horizon/package/event-horizon_1.0.8_amd64.deb
```

It installs a desktop-menu entry named **Event Horizon** (with a procedural icon in
`/usr/share/icons/hicolor`), plus launchers `event-horizon` (Rust),
`event-horizon-rust`, `event-horizon-cpp`, `event-horizon-python` and
`event-horizon-csharp` in `/usr/local/bin`. Installation was **not** performed here (no root);
the archive integrity, control metadata, all four staged `--print-physics` runs and a staged
CPU screenshot (shadow radius 228.26 px) were verified instead.

## Settings and performance (v2 fixes)

Settings are persisted automatically to `$HOME/.event-horizon-v2/settings.txt` and restored on
startup (override with `EVENT_HORIZON_SETTINGS`). This file is deliberately outside ROOT so
settings survive reboots and installed-deb runs — the original ROOT-only rule is relaxed for
this one user-preferences file.

New RENDER controls: **Frame rate cap**, **CPU budget %** (default 50%), **Eco mode**
(tier 0, ≤30 fps), **Auto quality governor**, **Quality tier**, and
**Auto zoom (keep hole visible)**. The telemetry panel shows a live frame-time graph and the
active CPU thread count. CPU mode now uses the smooth legacy renderer by default;
enable **Kerr on CPU (slow)** only if you want the accurate integrator on CPU. Auto zoom
compensates the field of view when zooming past ~14 Rs so the hole never disappears.

See `REPORT-v2.md` for measured before/after numbers.

### Sci-fi labels (new)

Turn on **SCI-FI LABELS** in the left panel (or press `A`). Projected labels then track the
shadow corners, photon ring, ISCO, approaching/receding disk gas, outer disk and jet poles in
real time, with live timing readouts for each point (coordinate period, proper period, clock
rate, light-travel time and tidal field). Hover the primary to scan any region; click to pin
the target and read its full explanation in the right-hand **SCI-FI TARGET** card. Density can
be **Essential** or **Full** (adds diagonal shadow corners and outer-disk points); timings can
be hidden from the canvas labels while remaining in the target card. The switch and density
persist in the settings file. Screenshot: `screenshots/rust-v2-scifi-labels.png`.

### Surveyor pins, fly-to and guided tour

Click once to drop survey pin **A**, click again for pin **B** — a segmented measuring line
shows their 3D separation, light-travel Δt, orbital-period differences and clock ratio, and
the pins track their 3D points as you orbit. **Double-click** any point (or press `F`, or use
Fly to A/B in the telemetry card) to fly the camera to it. Press `T` or **Start tour** for a
guided flight (Overview → Photon Sphere → Polar Pass → ISCO → Jet Axis → Far Survey) with
narration cards; Prev/Next/Stop live in the SCI-FI SCAN panel. Screenshot:
`screenshots/rust-v2-tour.png`.

### Photon sandbox, object lab, observer race and EHT panel
Tracked-object details now live at the top of the right panel and update every frame;
clicking a craft in the viewport selects it (click-to-spawn takes precedence when that tool
is on). See REPORT-v2.md.


- **Photon sandbox**: enable the tool, drag in the viewport to aim, release to fire a photon
  integrated on exact Kerr geodesics; trails show capture/escape and equatorial crossings.
- **Object Lab**: spawn seven craft types (Orca Interceptor, Survey Drone, Asteroid, Comet,
  Cargo Hauler, Photon Sail, Escape Pod) by button or click-to-spawn. Modes: **Autonomous**
  (guidance law burns outward + prograde to escape velocity), **Manual** (arrow keys / PgUp/PgDn
  or hold-buttons), **Ballistic**. Watch trails, fuel and outcome (ESCAPED / LOST) live.
  Object gravity is Newtonian point-mass (documented approximation); photons are exact Kerr.
- **Full 3D camera**: left-drag orbit, wheel zoom, Shift+drag pans the look-at target,
  Ctrl/right-drag rolls the camera. (Kerr paths honour pan/roll; legacy path looks at origin.)
- **Observer race**: split insets render the other two observer modes with their dτ/dt clocks.
- **EHT Observatory**: uv-coverage plot, baseline/beam stats and a schematic reconstruction
  (labelled as not sampled from the frame).

### Live object telemetry, binary theatre, inclined spawns

Selected craft show live sci-fi telemetry (velocity, radial/tangential components, escape
margin, Kepler period, hull temperature estimate, thrust, fuel/Δv) both on-canvas and in the
right-hand **TRACKED OBJECT** card; craft near the hole stretch (spaghettification) and their
labels redshift. Spawns can be inclined (0–180°, retrograde included) so orbits are no longer
confined to the disk plane. **Binary companion (theatre)** adds an orbiting second hole whose
gravity also pulls spawned objects, with Peters inspiral, a GW strain plot, merger flash and
ringdown — the overlay is labelled approximate; the ray tracer remains single-hole. Viewpoint
buttons and a KEYS & PRECEDENCE help header are in the panels; manual thrust keys only act
off-panel, and click-to-spawn takes precedence over pinning.

## Controls

| Input | Action |
|---|---|
| Drag (not over HUD) | yaw -= dx·0.005, pitch += dy·0.005 (clamped ±1.5) |
| Wheel / pinch | distance × exp(delta·0.0012), clamped 1.3–60 Rs |
| Space | toggle auto orbit |
| H | hide/show the whole HUD |
| A | toggle sci-fi labels |

Left panel: mass presets (Sgr A\* 6.63, M87\* 9.81, Cyg X-1 1.32), Plunge, Reset,
CPU/GPU mode, sliders for distance, mass, FOV, spin, disk temperature/thickness/jet/
brightness/Doppler/rotation, physics toggles and observer/view dropdowns, exposure, bloom,
render scale and ray steps. Right panel: 18 telemetry rows refreshed at 5 Hz.

## CLI (identical in all four languages)

```
--screenshot out.png   --yaw Y --pitch P --dist D --a SPIN --fov F --steps N
--quality 0..3        --thick T --jet J --obs static|orbit|fall --view 0|1|2
--no-disk --no-stars --no-lens --test-sky
--width W --height H  (default 1280x720)   --cpu
--print-physics       --smoke SECONDS
```

`--test-sky` replaces the sky with constant grey 0.5 and bypasses tone mapping, vignette and
dither (and disk/jet emission), so the shadow radius is measured exactly.

## Dependency versions (pinned)

| Language | Versions |
|---|---|
| Rust 1.93.0 | eframe 0.35.0, egui/egui-wgpu 0.35.0, wgpu 29.0.4, winit 0.30.13, rayon 1.12.0, image 0.25.10, bytemuck 1.25.2, pollster 0.4.0, clap 4.6.10, anyhow 1.0.105 (see `rust/Cargo.lock`) |
| C++20 | CMake 3.28.3, g++ 13.3.0, GLFW 3.3.10, GLEW 2.2.0, Dear ImGui 1.91.8 (vendored), stb_image_write (public domain), OpenMP 4.5 |
| Python 3.12 | moderngl 5.13.0, glfw 2.9.0, imgui 2.0.0, numpy 2.1.3, numba 0.61.2, pillow 11.0.0, PyOpenGL 3.1.7 (`python/requirements.txt`) |
| C# | .NET SDK 8.0.428, Silk.NET 2.22.0, ImGui.NET 1.90.8.1 (transitive), SixLabors.ImageSharp 3.1.12 |

## Known approximations (section 16)

- Spin is a gravitomagnetic frame-dragging term on Schwarzschild bending plus exact Kerr ISCO
  and horizon radii — **not** full Kerr geodesic integration.
- Thin/thick disks are analytic emission models (temperature profile, Doppler beaming,
  gravitational redshift, procedural turbulence), not GRMHD. The CPU fallback additionally
  approximates the thick disk as thin and omits the jet, observer aberration and map views
  (explicitly allowed by the prompt).
- The jet is a phenomenological beamed glow; the sky is procedural, not a star catalogue.
- Observer aberration is applied to camera rays; starlight is not Doppler-shifted in colour.
- Bloom is one 1/8-resolution 5×5 blur pass, additively composited; disabled at bloom = 0.

## Assumptions and deviations (read this)

1. **Single shader-math deviation.** The canonical reference sets `vn = normalize(v + a*dt)`
   and advances `p += vn*dt`. That renormalisation loses angular momentum on every step and
   produces a ~368 px shadow at `dist = 14`, not the 226 px required by section 14(2). To meet
   the specified verification we keep the **un-normalised** velocity for the position step
   (`p += (v + a*dt)*dt`, conserving `|r × v|`) and use the normalised direction only for
   Doppler, sky lookup and emission. This is applied identically in all four languages and is
   the only intentional change to the reference math.
2. `--test-sky` also suppresses disk and jet emission. With the default `jet = 0.5` a
   pole-on view looks straight down the jet; without this the shadow measurement is not a
   plain disc.
3. The literal face-on command (`--a 0 --pitch 1.5 --dist 14`) keeps the default jet, which
   fills the pole-on centre with a blue-white glow (measured minimum luminance 0.546). The
   delivered `*-faceon.png` screenshots add `--jet 0` to expose the required dark centre and
   bright ring.
4. `--obs fall --dist 2` with the default 60° FOV is **entirely black**: after forward
   aberration the shadow covers the whole field. This is physical, not a NaN/blank failure.
   The delivered `*-freefall.png` screenshots use `--fov 110` so the plunge view is visible.
5. C++ uses system GLEW 2.2 instead of glad (an equivalent OpenGL loader; glad generation was
   not available offline). ImGui and stb_image_write are vendored under `cpp/third_party`.
6. The C# SDK and NuGet packages are installed under ROOT; C# uses ImageSharp 3.1.12 (Apache-2.0)
   because 4.x requires a paid licence. NuGet reports advisory warnings for 3.1.12; the tool
   only decodes/encodes our own PNG buffers.
7. Cargo's registry cache lives in `~/.cargo` (build-time dependency download only); no work,
   build output or screenshots are written outside ROOT. The UI uses the system
   DejaVuSansMono font when present, falling back to the built-in ImGui font.
8. `REPORT.md` records every section-14 measurement, including the cases above.
