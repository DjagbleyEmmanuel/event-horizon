#!/usr/bin/env python3
"""Event Horizon - Python implementation (moderngl + glfw + imgui)."""
from __future__ import annotations

import argparse
import math
import sys

import glfw
import moderngl

import physics
from params import AppState, RenderParams

ENTRY_MODES = {"static": physics.STATIC, "orbit": physics.ORBITING,
               "orbiting": physics.ORBITING, "fall": physics.FREEFALL,
               "freefall": physics.FREEFALL, "free-fall": physics.FREEFALL}


def cli():
    ap = argparse.ArgumentParser(prog="event-horizon", description="Event Horizon - native black hole simulator")
    ap.add_argument("--screenshot", type=str)
    ap.add_argument("--yaw", type=float, default=0.6)
    ap.add_argument("--pitch", type=float, default=0.16)
    ap.add_argument("--dist", type=float, default=14.0)
    ap.add_argument("--a", type=float, default=0.6)
    ap.add_argument("--fov", type=float, default=60.0)
    ap.add_argument("--steps", type=int, default=220)
    ap.add_argument("--quality", type=int, default=3)
    ap.add_argument("--thick", type=float, default=0.0)
    ap.add_argument("--jet", type=float, default=0.5)
    ap.add_argument("--obs", type=str, default="static")
    ap.add_argument("--view", type=int, default=0)
    ap.add_argument("--no-disk", action="store_true")
    ap.add_argument("--no-stars", action="store_true")
    ap.add_argument("--no-lens", action="store_true")
    ap.add_argument("--test-sky", action="store_true")
    ap.add_argument("--width", type=int, default=1280)
    ap.add_argument("--height", type=int, default=720)
    ap.add_argument("--cpu", action="store_true")
    ap.add_argument("--print-physics", action="store_true")
    ap.add_argument("--log-mass", type=float, default=6.63)
    ap.add_argument("--temp", type=float, default=6500.0)
    ap.add_argument("--brightness", type=float, default=1.2)
    ap.add_argument("--exposure", type=float, default=1.1)
    ap.add_argument("--bloom", type=float, default=0.0)
    ap.add_argument("--render-scale", type=float, default=0.6)
    ap.add_argument("--smoke", type=float, default=-1.0)
    ap.add_argument("--integrator", default="kerr", choices=("kerr","legacy"))
    ap.add_argument("--rk", type=int, default=4)
    ap.add_argument("--eps", type=float, default=0.06)
    ap.add_argument("--ring-quality", action="store_true")
    ap.add_argument("--ring-boost", type=float, default=1.0)
    ap.add_argument("--time", type=float, default=0.0)
    ap.add_argument("--turb", type=float, default=0.7)
    ap.add_argument("--corr", type=float, default=1.5)
    ap.add_argument("--flares", type=float, default=1.5)
    ap.add_argument("--flare-brightness", type=float, default=3.0)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--test-flat-disk", action="store_true")
    return ap.parse_args()


def params_from(args, w, h):
    st = AppState()
    st.yaw = args.yaw
    st.pitch = args.pitch
    st.dist = args.dist
    st.spin = args.a
    st.fov = args.fov
    st.steps = args.steps
    st.tier = max(0, min(3, args.quality))
    st.thick = args.thick
    st.jet = args.jet
    st.observer = ENTRY_MODES.get(args.obs.lower(), physics.STATIC)
    st.view = max(0, min(2, args.view))
    st.disk = not args.no_disk
    st.stars = not args.no_stars
    st.lensing = not args.no_lens
    st.log_mass = args.log_mass
    st.temp = args.temp
    st.brightness = args.brightness
    st.exposure = args.exposure
    st.bloom = args.bloom
    st.render_scale = args.render_scale
    st.auto_orbit = False
    p = st.params(w, h, 0.0)
    p.test_sky = args.test_sky
    p.integrator_kerr = args.integrator == "kerr"
    p.rk_order = args.rk
    p.eps_s = args.eps
    p.ring_quality = args.ring_quality
    p.ring_boost = args.ring_boost
    p.t_sim = args.time
    p.turb_sigma = args.turb
    p.turb_corr = args.corr
    p.flare_rate = args.flares
    p.flare_brightness = args.flare_brightness
    p.seed = args.seed
    p.test_flat_disk = args.test_flat_disk
    return p


def check(name, got, want, tol, failures):
    ok = abs(got - want) <= tol
    if not ok:
        failures.append(name)
    print(f"{name:<26} {'PASS' if ok else 'FAIL':<4} measured {got:.8g} expected {want:.8g} tol {tol:.3g}")


def print_physics():
    failures = []
    check("isco(a=0)", physics.isco_rs(0), 3.0, 1e-6, failures)
    check("rh(a=0)", physics.horizon_rs(0), 1.0, 1e-6, failures)
    check("isco(a=0.998)", physics.isco_rs(0.998), 0.62, 0.02, failures)
    check("rh(a=0.998)", physics.horizon_rs(0.998), 0.53, 0.01, failures)
    check("Sgr A* Rs [km]", physics.schwarzschild_km(6.63), 1.26e7, 1.26e7 * 0.02, failures)
    check("Sgr A* ISCO period [s]", physics.isco_period_s(6.63), 1940.0, 1940.0 * 0.02, failures)
    check("Sgr A* Hawking T [K]", physics.hawking_temp_k(6.63), 1.45e-14, 1.45e-14 * 0.02, failures)
    check("M87* Rs [km]", physics.schwarzschild_km(9.81), 1.9e10, 1.9e10 * 0.03, failures)
    check("Cyg X-1 tidal [g]", physics.tidal_g(1.32, 3.0), 1.8e5, 1.8e5 * 0.05, failures)
    check("clock static r=4", physics.clock_rate(physics.STATIC, 4), 0.8660254038, 1e-3, failures)
    check("clock orbiting r=4", physics.clock_rate(physics.ORBITING, 4), 0.7905694150, 1e-3, failures)
    check("clock freefall r=4", physics.clock_rate(physics.FREEFALL, 4), 0.75, 1e-3, failures)
    fmts = [("fmt km", physics.fmt_distance_km(950.0), "950 km"),
            ("fmt million km", physics.fmt_distance_km(1.26e7), "12.6 million km"),
            ("fmt AU", physics.fmt_distance_km(1.9e10), "127 AU"),
            ("fmt ms", physics.fmt_time(0.5), "500 ms"),
            ("fmt s", physics.fmt_time(32.3), "32.3 s"),
            ("fmt min", physics.fmt_time(1940.0), "32.3 min"),
            ("fmt h", physics.fmt_time(7200.0), "2.00 h"),
            ("fmt d", physics.fmt_time(172800.0), "2.00 d")]
    for name, got, want in fmts:
        ok = got == want
        if not ok:
            failures.append(name)
        print(f"{name:<26} {'PASS' if ok else 'FAIL':<4} got {got!r} want {want!r}")
    print(f"\n20 checks, {20 - len(failures)} passed, {len(failures)} failed")
    return 0 if not failures else 1


def screenshot(args):
    from PIL import Image
    w, h = max(16, args.width), max(16, args.height)
    p = params_from(args, w, h)
    pixels = None
    used_gpu = False
    if not args.cpu and glfw.init():
        glfw.window_hint(glfw.VISIBLE, glfw.FALSE)
        glfw.window_hint(glfw.CONTEXT_VERSION_MAJOR, 4)
        glfw.window_hint(glfw.CONTEXT_VERSION_MINOR, 3)
        glfw.window_hint(glfw.OPENGL_PROFILE, glfw.OPENGL_CORE_PROFILE)
        window = glfw.create_window(w, h, "event-horizon-headless", None, None)
        if window:
            glfw.make_context_current(window)
            try:
                ctx = moderngl.create_context(require=430)
                from gpu import GpuRenderer
                renderer = GpuRenderer(ctx)
                if p.integrator_kerr:
                    data = renderer.render_kerr(p)
                    pixels = Image.frombytes("RGBA", (w, h), data)
                else:
                    renderer.render(p)
                    gw, gh, data = renderer.read_main()
                    pixels = Image.frombytes("RGBA", (gw, gh), data)
                used_gpu = True
                print("headless GPU:", ctx.info["GL_RENDERER"])
            except Exception as exc:
                print(f"GPU renderer failed: {exc}", file=sys.stderr)
                print("Falling back to the multithreaded CPU renderer.", file=sys.stderr)
            finally:
                glfw.destroy_window(window)
        glfw.terminate()
    if not used_gpu:
        from cpu import cpu_dims, render_cpu
        cw, ch = cpu_dims(args.render_scale, w / h)
        arr = render_cpu(p, cw, ch)
        pixels = Image.fromarray(arr, "RGBA").resize((w, h), Image.Resampling.BILINEAR)
        print(f"CPU renderer: {cw}x{ch} upscaled to {w}x{h}")
    pixels.save(args.screenshot)
    print(f"wrote {args.screenshot} ({w}x{h}, {p.effective_steps} effective steps)")
    return 0


def main():
    args = cli()
    if args.print_physics:
        return print_physics()
    if args.screenshot:
        return screenshot(args)

    if not glfw.init():
        print("GLFW initialisation failed", file=sys.stderr)
        return 1
    glfw.window_hint(glfw.CONTEXT_VERSION_MAJOR, 4)
    glfw.window_hint(glfw.CONTEXT_VERSION_MINOR, 3)
    glfw.window_hint(glfw.OPENGL_PROFILE, glfw.OPENGL_CORE_PROFILE)
    window = glfw.create_window(1280, 720, "Event Horizon", None, None)
    if not window:
        print("window creation failed", file=sys.stderr)
        glfw.terminate()
        return 1
    glfw.make_context_current(window)
    glfw.swap_interval(1)
    ctx = moderngl.create_context(require=430)
    from app import App
    app = App(window, ctx, args.cpu, args.smoke)
    while not glfw.window_should_close(window) and not app.close_requested:
        glfw.poll_events()
        app.frame()
        glfw.swap_buffers(window)
    app.shutdown()
    glfw.destroy_window(window)
    glfw.terminate()
    return 0


if __name__ == "__main__":
    sys.exit(main())
