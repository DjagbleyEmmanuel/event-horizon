"""Native ImGui window, controls, telemetry and frame loop (Python)."""
from __future__ import annotations

import math
import time

import glfw
import imgui
import numpy as np
import moderngl
from imgui.integrations.glfw import GlfwRenderer

import physics
from cpu import cpu_dims, render_cpu
from params import AppState, TIER_FRACTIONS, RenderParams

TEXT = (207 / 255, 230 / 255, 255 / 255, 1.0)
DIM = (127 / 255, 155 / 255, 184 / 255, 1.0)
ACCENT = (255 / 255, 179 / 255, 92 / 255, 1.0)
PANEL = (8 / 255, 12 / 255, 20 / 255, 0.84)
BORDER = (120 / 255, 190 / 255, 255 / 255, 0.28)
FILL = (18 / 255, 28 / 255, 42 / 255, 0.86)


class App:
    def __init__(self, window, ctx: moderngl.Context, force_cpu: bool, smoke_seconds: float):
        self.window = window
        self.ctx = ctx
        self.state = AppState()
        self.gpu = None
        self.gpu_error = ""
        self.adapter = "moderngl / OpenGL"
        self.cpu_mode = bool(force_cpu)
        if force_cpu:
            self.gpu_error = "CPU mode forced on the command line"
        else:
            try:
                from gpu import GpuRenderer
                self.gpu = GpuRenderer(ctx)
            except Exception as exc:
                self.gpu_error = f"GPU pipeline failed: {exc}"
                print(self.gpu_error, flush=True)
                self.cpu_mode = True

        self.display_tex = None
        self.render_size = (0, 0)
        self.last_time = time.monotonic()
        self.start_time = self.last_time
        self.fps = 60.0
        self.gov_timer = 0.0
        self.tel_timer = 1.0
        self.tau = 0.0
        self.t = 0.0
        self.phase = 0.0
        self.plunging = False
        self.show_hud = True
        self.smoke_seconds = smoke_seconds
        self.frame_count = 0
        self.close_requested = False
        self.telemetry = []
        self.last_mx = 0.0
        self.last_my = 0.0
        self.dragging = False
        self.h_was_down = False
        self.refresh_telemetry()

        imgui.create_context()
        io = imgui.get_io()
        io.ini_file_name = None
        mono = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
        try:
            io.fonts.add_font_from_file_ttf(mono, 13.0)
        except Exception:
            io.fonts.add_font_default()
        self.impl = GlfwRenderer(window)

    # ------------------------------------------------------------------
    def refresh_telemetry(self):
        s = self.state
        rs_km = physics.schwarzschild_km(s.log_mass)
        rh = physics.horizon_rs(s.spin)
        rin = physics.isco_rs(s.spin)
        rate = physics.clock_rate(s.observer, s.dist)
        tidal = physics.tidal_g(s.log_mass, s.dist)
        crossed = s.dist < rh or (s.observer == physics.FREEFALL and s.dist < 0.97)

        rows = []
        def add(label, value, color=TEXT):
            rows.append((label, value, color))
        add("Schwarzschild radius", physics.fmt_distance_km(rs_km))
        add("Distance", f"{physics.sig3(s.dist)} Rs - {physics.fmt_distance_km(rs_km * s.dist)}")
        add("Inclination", f"{90.0 - abs(math.degrees(s.pitch)):.1f} deg")
        add("Azimuth", f"{math.degrees(s.yaw) % 360.0:.1f} deg")
        add("Clock rate dtau/dt", f"{rate:.4f}", ACCENT if rate < 0.5 else TEXT)
        add("Escape velocity", f"{physics.escape_velocity_fraction(s.dist) * 100:.1f} % c")
        add("Horizon", f"{rh:.3f} Rs")
        add("ISCO (disk edge)", f"{rin:.3f} Rs")
        add("Photon sphere", "1.50 Rs")
        add("Tidal, 2 m body", physics.fmt_g(tidal), ACCENT if tidal > 10.0 else TEXT)
        add("Status", "HORIZON CROSSED" if crossed else "stable orbit", ACCENT if crossed else DIM)
        add("ISCO orbit period", physics.fmt_time(physics.isco_period_s(s.log_mass)))
        add("Hawking temp", f"{physics.hawking_temp_k(s.log_mass):.2e} K")
        add("Your clock", physics.fmt_time(self.tau))
        add("Far-away clock", physics.fmt_time(self.t))
        add("Frame rate", f"{self.fps:.0f} fps - {self.render_size[0]}x{self.render_size[1]}")
        add("Quality tier", f"{s.tier + 1} / 4")
        add("GPU", "CPU safe mode" if self.cpu_mode else self.adapter, ACCENT if self.cpu_mode else DIM)
        self.telemetry = rows

    def reset(self):
        self.state = AppState()
        self.tau = self.t = 0.0
        self.phase = 0.0
        self.plunging = False
        self.tel_timer = 1.0

    def retry_gpu(self):
        if self.gpu is None:
            return
        from gpu import GpuRenderer
        try:
            self.gpu = GpuRenderer(self.ctx)
            self.cpu_mode = False
            self.gpu_error = ""
        except Exception as exc:
            self.gpu_error = str(exc)
            print(f"GPU retry failed: {exc}", flush=True)
            self.cpu_mode = True

    def update_simulation(self, dt):
        s = self.state
        if s.observer == physics.ORBITING:
            s.yaw += dt * s.rotation * 0.5 * math.sqrt(0.5 / max(s.dist ** 3, 1e-6))
        elif s.auto_orbit:
            s.yaw += 0.06 * dt
        self.phase += dt * s.rotation * 0.5
        self.tau += dt * physics.clock_rate(s.observer, s.dist)
        self.t += dt
        if self.plunging:
            if s.observer == physics.FREEFALL:
                s.dist -= math.sqrt(1.0 / s.dist) * dt * 3.0
                if s.dist < 0.97:
                    s.dist = 0.96
            else:
                l = math.log(s.dist)
                s.dist = max(1.32, math.exp(l + (math.log(1.3) - l) * min(1.0, dt * 0.3)))
        s.dist = max(0.9, min(60.0, s.dist))

    # ------------------------------------------------------------------
    def frame(self):
        now = time.monotonic()
        raw_dt = now - self.last_time
        self.last_time = now
        dt = max(0.0, min(raw_dt, 0.05))
        if raw_dt > 1e-5:
            self.fps += (1.0 / raw_dt - self.fps) * 0.05

        self.impl.io.display_size = glfw.get_framebuffer_size(self.window)
        imgui.new_frame()
        io = imgui.get_io()

        # input (only when not over the HUD)
        mx, my = glfw.get_cursor_pos(self.window)
        if not io.want_capture_mouse and glfw.get_mouse_button(self.window, glfw.MOUSE_BUTTON_LEFT) == glfw.PRESS:
            if self.dragging:
                self.state.yaw -= (mx - self.last_mx) * 0.005
                self.state.pitch = max(-1.5, min(1.5, self.state.pitch + (my - self.last_my) * 0.005))
                self.plunging = False
            self.dragging = True
        else:
            self.dragging = False
        self.last_mx, self.last_my = mx, my
        if not io.want_capture_mouse and abs(io.mouse_wheel) > 1e-6:
            self.state.dist = max(1.3, min(60.0, self.state.dist * math.exp(io.mouse_wheel * 0.0012)))
        if imgui.is_key_pressed(imgui.KEY_SPACE):
            self.state.auto_orbit = not self.state.auto_orbit
        h_down = glfw.get_key(self.window, glfw.KEY_H) == glfw.PRESS
        if h_down and not self.h_was_down:
            self.show_hud = not self.show_hud
        self.h_was_down = h_down

        self.update_simulation(dt)

        fbw, fbh = glfw.get_framebuffer_size(self.window)
        aspect = max(0.1, fbw / max(1, fbh))
        tier_frac = TIER_FRACTIONS[max(0, min(3, self.state.tier))]
        rw = max(1, round(fbw * self.state.render_scale))
        rh = max(1, round(fbh * self.state.render_scale))
        budget = int(700000 * tier_frac)
        if rw * rh > budget:
            sc = math.sqrt(budget / (rw * rh))
            rw, rh = max(1, round(rw * sc)), max(1, round(rh * sc))

        black = self.state.observer == physics.FREEFALL and self.state.dist < 0.97
        p = self.state.params(rw, rh, self.phase)
        self.display_tex = None
        if not black:
            if not self.cpu_mode and self.gpu is not None:
                try:
                    if p.integrator_kerr:
                        data = self.gpu.render_kerr(p)
                        self.display_tex = self.gpu.upload_cpu(
                            np.frombuffer(data, dtype=np.uint8).reshape((rh, rw, 4)))
                    else:
                        self.display_tex = self.gpu.render(p)
                except Exception as exc:
                    self.gpu_error = f"GPU render failed: {exc}"
                    print(self.gpu_error, flush=True)
                    self.cpu_mode = True
                    self.display_tex = None
            if self.cpu_mode:
                cw, ch = cpu_dims(self.state.render_scale, aspect)
                pixels = render_cpu(p, cw, ch)
                self.display_tex = self.gpu.upload_cpu(pixels) if self.gpu is not None else None
                self.render_size = (cw, ch)
            else:
                self.render_size = (rw, rh)
        else:
            self.render_size = (0, 0)

        self.ctx.clear(0.0, 0.0, 0.0, 1.0)
        if self.show_hud:
            self.build_ui(fbw, fbh)

        self.tel_timer += dt
        if self.tel_timer >= 0.2:
            self.tel_timer = 0.0
            self.refresh_telemetry()
        self.gov_timer += dt
        if self.gov_timer >= 1.5:
            self.gov_timer = 0.0
            if self.fps > 45.0 and self.state.tier < 3:
                self.state.tier += 1
            elif self.fps < 20.0 and self.state.tier > 0:
                self.state.tier -= 1

        if self.smoke_seconds > 0 and now - self.start_time >= self.smoke_seconds:
            self.smoke_seconds = -1.0
            print(f"SMOKE frames={self.frame_count + 1} fps={self.fps:.1f} "
                  f"phase={self.phase:.4f} tau={self.tau:.4f} t={self.t:.4f} "
                  f"render={self.render_size[0]}x{self.render_size[1]} "
                  f"cpu={1 if self.cpu_mode else 0}", flush=True)
            self.close_requested = True
        self.frame_count += 1

        imgui.render()
        self.impl.render(imgui.get_draw_data())

    # ------------------------------------------------------------------
    def build_ui(self, fbw, fbh):
        dl = imgui.get_background_draw_list()
        if self.display_tex is not None:
            tex_id = getattr(self.display_tex, "glo", None)
            if tex_id is None:
                tex_id = int(self.display_tex)
            dl.add_image(tex_id, (0.0, 0.0), (float(fbw), float(fbh)), (0.0, 1.0), (1.0, 0.0))
        cx, cy = fbw * 0.5, fbh * 0.5
        reticle_col = (91 << 24) | (255 << 16) | (220 << 8) | 180  # AABBGGRR
        dl.add_circle(cx, cy, 42.0, reticle_col, 48, 1.0)
        dl.add_line(cx - 7, cy, cx + 7, cy, reticle_col, 1.0)
        dl.add_line(cx, cy - 7, cx, cy + 7, reticle_col, 1.0)

        imgui.push_style_var(imgui.STYLE_WINDOW_PADDING, (12.0, 12.0))
        imgui.push_style_color(imgui.COLOR_WINDOW_BACKGROUND, *PANEL)
        imgui.push_style_color(imgui.COLOR_BORDER, *BORDER)
        imgui.push_style_color(imgui.COLOR_TEXT, *TEXT)
        imgui.push_style_color(imgui.COLOR_FRAME_BACKGROUND, *FILL)
        imgui.push_style_color(imgui.COLOR_BUTTON, *FILL)

        imgui.set_next_window_position(12.0, 12.0, imgui.ALWAYS)
        imgui.set_next_window_size(300.0, fbh - 24.0, imgui.ALWAYS)
        flags = (imgui.WINDOW_NO_DECORATION | imgui.WINDOW_NO_MOVE |
                 imgui.WINDOW_NO_SAVED_SETTINGS | imgui.WINDOW_NO_BRING_TO_FRONT_ON_FOCUS)
        imgui.begin("Controls", flags=flags)
        self.left_panel()
        imgui.end()

        imgui.set_next_window_position(fbw - 312.0, 12.0, imgui.ALWAYS)
        imgui.set_next_window_size(300.0, fbh - 24.0, imgui.ALWAYS)
        imgui.begin("Telemetry", flags=flags)
        self.right_panel()
        imgui.end()

        imgui.set_next_window_position(cx, fbh - 22.0, imgui.ALWAYS, 0.5, 0.5)
        imgui.begin("Footer", flags=flags | imgui.WINDOW_NO_BACKGROUND | imgui.WINDOW_ALWAYS_AUTO_RESIZE)
        imgui.push_style_color(imgui.COLOR_TEXT, *DIM)
        imgui.text("drag: orbit - wheel/pinch: distance - space: pause orbit - H: hide HUD")
        imgui.pop_style_color()
        imgui.end()

        for _ in range(5):
            imgui.pop_style_color()
        imgui.pop_style_var()

    def left_panel(self):
        s = self.state
        imgui.push_style_color(imgui.COLOR_TEXT, *ACCENT)
        imgui.set_window_font_scale(1.5)
        imgui.text("EVENT HORIZON")
        imgui.set_window_font_scale(1.0)
        imgui.pop_style_color()
        imgui.push_style_color(imgui.COLOR_TEXT, *DIM)
        imgui.text("native black hole - G = c = 1 - Rs = 1")
        imgui.pop_style_color()
        imgui.spacing()
        if imgui.button("Sgr A*"):
            s.log_mass = 6.63
        imgui.same_line()
        if imgui.button("M87*"):
            s.log_mass = 9.81
        imgui.same_line()
        if imgui.button("Cyg X-1"):
            s.log_mass = 1.32
        if imgui.button("Plunge"):
            self.plunging = True
        imgui.same_line()
        if imgui.button("Reset"):
            self.reset()
        imgui.same_line()
        if imgui.button("GPU mode" if self.cpu_mode else "CPU mode"):
            if self.cpu_mode:
                self.retry_gpu()
            else:
                self.cpu_mode = True
        if self.gpu_error:
            imgui.push_style_color(imgui.COLOR_TEXT, *ACCENT)
            imgui.text_wrapped(f"GPU: {self.gpu_error}")
            imgui.pop_style_color()

        def section(title):
            imgui.spacing()
            imgui.push_style_color(imgui.COLOR_TEXT, *ACCENT)
            imgui.text(title)
            imgui.pop_style_color()
            imgui.spacing()

        section("OBSERVER")
        _, s.dist = imgui.slider_float("Distance (Rs)", s.dist, 1.3, 60.0, "%.2f", imgui.SLIDER_FLAGS_LOGARITHMIC)
        _, s.log_mass = imgui.slider_float("Mass log10(Msun)", s.log_mass, 0.5, 10.0, "%.2f")
        _, s.fov = imgui.slider_float("Field of view", s.fov, 35.0, 110.0, "%.0f")
        _, s.spin = imgui.slider_float("Spin a/M", s.spin, 0.0, 0.998, "%.3f")
        _, s.observer = imgui.combo("Observer", s.observer, list(physics.OBSERVER_LABELS))

        section("ACCRETION DISK")
        _, s.temp = imgui.slider_float("Inner temp (K)", s.temp, 3000.0, 12000.0, "%.0f")
        label = "Disk thickness (thin)" if s.thick < 0.01 else "Disk thickness"
        _, s.thick = imgui.slider_float(label, s.thick, 0.0, 1.5, "%.2f")
        _, s.jet = imgui.slider_float("Jet power", s.jet, 0.0, 2.0, "%.2f")
        _, s.brightness = imgui.slider_float("Brightness", s.brightness, 0.2, 3.0, "%.2f")
        _, s.doppler = imgui.slider_float("Doppler beaming", s.doppler, 0.0, 1.0, "%.2f")
        _, s.rotation = imgui.slider_float("Disk rotation rate", s.rotation, 0.0, 20.0, "%.1f")

        section("PHYSICS")
        _, s.lensing = imgui.checkbox("Gravitational lensing", s.lensing)
        _, s.disk = imgui.checkbox("Accretion disk", s.disk)
        _, s.stars = imgui.checkbox("Starfield", s.stars)
        _, s.auto_orbit = imgui.checkbox("Auto orbit", s.auto_orbit)
        _, s.hotspot = imgui.checkbox("Orbiting hot spot", s.hotspot)
        _, s.aces = imgui.checkbox("Photographic tone map", s.aces)
        _, s.view = imgui.combo("View", s.view, ["Realistic", "Redshift map", "Temperature map"])

        section("RENDER")
        _, s.exposure = imgui.slider_float("Exposure", s.exposure, 0.3, 3.0, "%.2f")
        _, s.bloom = imgui.slider_float("Bloom", s.bloom, 0.0, 1.2, "%.2f")
        _, s.render_scale = imgui.slider_float("Render scale", s.render_scale, 0.3, 1.0, "%.2f")
        _, s.steps = imgui.slider_int("Ray steps", s.steps, 80, 420)
        imgui.push_style_color(imgui.COLOR_TEXT, *DIM)
        imgui.text(f"pixel budget {TIER_FRACTIONS[s.tier] * 0.7:.2f} MPix - "
                   f"eff steps {round(s.steps * (0.5 + 0.5 * TIER_FRACTIONS[s.tier]))}")
        imgui.pop_style_color()

    def right_panel(self):
        imgui.push_style_color(imgui.COLOR_TEXT, *ACCENT)
        imgui.text("TELEMETRY")
        imgui.pop_style_color()
        imgui.spacing()
        for label, value, color in self.telemetry:
            imgui.push_style_color(imgui.COLOR_TEXT, *DIM)
            imgui.text(label)
            imgui.pop_style_color()
            imgui.push_style_color(imgui.COLOR_TEXT, *color)
            imgui.same_line(150.0)
            imgui.text(value)
            imgui.pop_style_color()
        imgui.spacing()
        imgui.push_style_color(imgui.COLOR_TEXT, *DIM)
        imgui.text_wrapped("Approximations: gravitomagnetic spin term, analytic disk, "
                           "phenomenological jet, procedural sky.")
        imgui.pop_style_color()

    def shutdown(self):
        self.impl.shutdown()  # also destroys the ImGui context
