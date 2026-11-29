"""ModernGL offscreen renderer: black-hole FBO, bloom/present, CPU upload."""
from __future__ import annotations

import math

import moderngl
import numpy as np

from params import RenderParams
from shaders import kBlackHoleFS, kBloomFS, kDisplayFS, kFullscreenVS, kKerrFS, kPresentFS


class GpuRenderer:
    def __init__(self, ctx: moderngl.Context):
        self.ctx = ctx
        self.prog_main = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kBlackHoleFS)
        self.prog_bloom = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kBloomFS)
        self.prog_present = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kPresentFS)
        self.prog_kerr = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kKerrFS)
        self.vao_kerr = ctx.vertex_array(self.prog_kerr, [])
        self.prog_display = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kDisplayFS)
        self.vao_main = ctx.vertex_array(self.prog_main, [])
        self.vao_bloom = ctx.vertex_array(self.prog_bloom, [])
        self.vao_present = ctx.vertex_array(self.prog_present, [])
        self.vao_display = ctx.vertex_array(self.prog_display, [])
        self.fbo_main = self.fbo_bloom = self.fbo_out = None
        self.tex_main = self.tex_bloom = self.tex_out = None
        self.cpu_tex = None
        self.w = self.h = 0
        self.display_tex = None

    def _ensure(self, w: int, h: int):
        if self.w == w and self.h == h and self.fbo_main is not None:
            return
        for fbo in (self.fbo_main, self.fbo_bloom, self.fbo_out):
            if fbo is not None:
                fbo.release()
        for tex in (self.tex_main, self.tex_bloom, self.tex_out):
            if tex is not None:
                tex.release()
        self.w, self.h = w, h
        self.tex_main = self.ctx.texture((w, h), 4, dtype="f1")
        self.tex_main.filter = (moderngl.LINEAR, moderngl.LINEAR)
        self.fbo_main = self.ctx.framebuffer([self.tex_main])
        bw, bh = max(1, w // 8), max(1, h // 8)
        self.tex_bloom = self.ctx.texture((bw, bh), 4, dtype="f1")
        self.tex_bloom.filter = (moderngl.LINEAR, moderngl.LINEAR)
        self.fbo_bloom = self.ctx.framebuffer([self.tex_bloom])
        self.tex_out = self.ctx.texture((w, h), 4, dtype="f1")
        self.tex_out.filter = (moderngl.LINEAR, moderngl.LINEAR)
        self.fbo_out = self.ctx.framebuffer([self.tex_out])

    def render(self, p: RenderParams):
        w, h = max(1, p.width), max(1, p.height)
        self._ensure(w, h)
        cam = p.camera_pos
        bv = p.beta
        pr = self.prog_main
        pr["R"].value = (float(w), float(h))
        pr["C"].value = cam
        pr["ph"].value = p.phase
        pr["fov"].value = 1.0 / math.tan(math.radians(p.fov_deg) * 0.5)
        pr["tK"].value = p.temp
        pr["br"].value = p.brightness
        pr["dop"].value = p.doppler
        pr["lens"].value = 1.0 if p.lensing else 0.0
        pr["ex"].value = p.exposure
        pr["stars"].value = 1.0 if p.stars else 0.0
        pr["steps"].value = float(p.effective_steps)
        pr["diskOn"].value = 1.0 if p.disk else 0.0
        pr["rh"].value = p.rh
        pr["rin"].value = p.rin
        pr["spin"].value = p.spin
        pr["thick"].value = p.thick
        pr["jet"].value = p.jet
        pr["hs"].value = 1.0 if p.hotspot else 0.0
        pr["aces"].value = 1.0 if p.aces else 0.0
        pr["view"].value = float(p.view)
        pr["testSky"].value = 1.0 if p.test_sky else 0.0
        pr["bv"].value = bv

        self.fbo_main.use()
        self.ctx.viewport = (0, 0, w, h)
        self.vao_main.render(moderngl.TRIANGLES, vertices=3)

        self.display_tex = self.tex_main
        if p.bloom > 0.0:
            bw, bh = max(1, w // 8), max(1, h // 8)
            self.fbo_bloom.use()
            self.ctx.viewport = (0, 0, bw, bh)
            self.tex_main.use(0)
            bp = self.prog_bloom
            bp["uSrc"].value = 0
            bp["uTexel"].value = (1.0 / bw, 1.0 / bh)
            self.vao_bloom.render(moderngl.TRIANGLES, vertices=3)

            self.fbo_out.use()
            self.ctx.viewport = (0, 0, w, h)
            self.tex_main.use(0)
            self.tex_bloom.use(1)
            pp = self.prog_present
            pp["uMain"].value = 0
            pp["uBloom"].value = 1
            pp["uBloomStrength"].value = p.bloom
            self.vao_present.render(moderngl.TRIANGLES, vertices=3)
            self.display_tex = self.tex_out
        return self.display_tex

    def read_main(self):
        """Return (w, h, RGBA bytes) with row 0 at the top."""
        if self.fbo_main is None:
            raise RuntimeError("no render target")
        raw = self.fbo_main.read(components=4, dtype="f1")
        a = np.frombuffer(raw, dtype=np.uint8).reshape((self.h, self.w, 4))
        return self.w, self.h, np.ascontiguousarray(a[::-1]).tobytes()

    def upload_cpu(self, pixels: np.ndarray):
        h, w = pixels.shape[:2]
        if self.cpu_tex is None or self.cpu_tex.size != (w, h):
            if self.cpu_tex is not None:
                self.cpu_tex.release()
            self.cpu_tex = self.ctx.texture((w, h), 4, dtype="f1")
            self.cpu_tex.filter = (moderngl.LINEAR, moderngl.LINEAR)
        flipped = np.ascontiguousarray(pixels[::-1])
        self.cpu_tex.write(flipped.tobytes())
        return self.cpu_tex

    def render_kerr(self, p):
        """Render with the Kerr GLSL shader; return RGBA8 bytes (top-down)."""
        import numpy as np
        import kerr_camera as kc
        w, h = max(1, p.width), max(1, p.height)
        if getattr(self, "kerr_fbo", None) is None or self.kerr_size != (w, h):
            if getattr(self, "kerr_fbo", None) is not None:
                self.kerr_fbo.release(); self.kerr_tex.release()
            self.kerr_tex = self.ctx.texture((w, h), 4, dtype="f4")
            self.kerr_fbo = self.ctx.framebuffer([self.kerr_tex])
            self.kerr_size = (w, h)
        pr = self.prog_kerr
        ap = p.camera_pos
        a = float(p.spin)
        fwd = kc.app_to_kerr(ap)
        n = (fwd[0]**2 + fwd[1]**2 + fwd[2]**2) ** 0.5
        forward = tuple(-x/n for x in fwd)
        right0 = (forward[1], -forward[0], 0.0)
        rn = (right0[0]**2+right0[1]**2+right0[2]**2)**0.5
        right = tuple(x/rn for x in right0) if rn > 1e-9 else (1.0, 0.0, 0.0)
        up = (right[1]*forward[2]-right[2]*forward[1], right[2]*forward[0]-right[0]*forward[2], right[0]*forward[1]-right[1]*forward[0])
        pos, u, ef, er, eu = kc.make_camera(a, ap, forward, right, up)
        def setu(name, value):
            if name in pr: pr[name].value = value
        setu("R", (float(w), float(h)))
        setu("camPos", pos)
        setu("camU", u); setu("camEf", ef); setu("camEr", er); setu("camEu", eu)
        setu("A", a); setu("RPLUS", kc.horizon_rs_m(a)); setu("RISCO", kc.isco_m(a))
        setu("F", 1.0 / math.tan(math.radians(p.fov_deg)*0.5))
        setu("EPS", 0.03 if p.ring_quality else p.eps_s)
        setu("STEPS", float(900 if p.ring_quality else p.effective_steps))
        setu("TSIM", p.t_sim); setu("SIGMA", p.turb_sigma); setu("CORR", p.turb_corr)
        setu("NFL", 0.0); setu("RINGB", p.ring_boost); setu("BR", p.brightness)
        setu("TK", p.temp); setu("DOP", p.doppler); setu("ROUT", 26.0)
        setu("DISKON", 1.0 if p.disk else 0.0)
        setu("RK", p.rk_order); setu("VIEW", p.view)
        setu("SKYMODE", 1 if p.test_sky else (2 if not p.stars else 0))
        setu("OUTMODE", 0)
        setu("JIT", (0.0, 0.0))
        setu("SPOTON", 1.0 if p.hotspot else 0.0)
        setu("SPOT", (6.0, 1.0, 0.5, 2.0*p.flare_brightness) if p.hotspot else (0.0,0.0,0.0,0.0))
        if "FL" in pr: pr["FL"].write(np.zeros(32*4, dtype="f4").tobytes())
        self.ctx.viewport = (0, 0, w, h)
        self.kerr_fbo.use()
        self.ctx.viewport = (0, 0, w, h)
        self.vao_kerr.render(moderngl.TRIANGLES, vertices=3)
        self.ctx.finish()
        raw = self.kerr_fbo.read(components=4, dtype="f4")
        arr = np.frombuffer(raw, dtype=np.float32).reshape((h, w, 4))[::-1]
        lin = arr[:, :, :3].astype(np.float64) * p.exposure
        if p.aces:
            out = np.clip((lin*(2.51*lin+0.03))/(lin*(2.43*lin+0.59)+0.14), 0, 1) ** (1/2.2)
        else:
            out = (1-np.exp(-lin)) ** (1/2.2)
        rgba = np.empty((h, w, 4), dtype=np.uint8)
        rgba[:, :, :3] = np.clip(out*255, 0, 255).astype(np.uint8)
        rgba[:, :, 3] = 255
        return rgba.tobytes()

    def present(self, window_size, texture):
        """Draw the texture to the default framebuffer, then reset state."""
        self.ctx.screen.use()
        self.ctx.viewport = (0, 0, window_size[0], window_size[1])
        texture.use(0)
        dp = self.prog_display
        dp["uTex"].value = 0
        dp["uViewport"].value = (float(window_size[0]), float(window_size[1]))
        self.vao_display.render(moderngl.TRIANGLES, vertices=3)

    def release(self):
        self.fbo_main.release()
        self.fbo_bloom.release()
        self.fbo_out.release()
        self.tex_main.release()
        self.tex_bloom.release()
        self.tex_out.release()
        if self.cpu_tex is not None:
            self.cpu_tex.release()
