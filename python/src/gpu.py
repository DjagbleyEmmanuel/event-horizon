"""ModernGL offscreen renderer: black-hole FBO, bloom/present, CPU upload."""
from __future__ import annotations

import math

import moderngl
import numpy as np

from params import RenderParams
from shaders import kBlackHoleFS, kBloomFS, kDisplayFS, kFullscreenVS, kPresentFS


class GpuRenderer:
    def __init__(self, ctx: moderngl.Context):
        self.ctx = ctx
        self.prog_main = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kBlackHoleFS)
        self.prog_bloom = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kBloomFS)
        self.prog_present = ctx.program(vertex_shader=kFullscreenVS, fragment_shader=kPresentFS)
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
