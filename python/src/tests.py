#!/usr/bin/env python3
"""Physics + CPU unit tests (python -m unittest)."""
import math
import unittest

import physics
from cpu import cpu_dims, render_cpu
from params import RenderParams


class PhysicsTests(unittest.TestCase):
    def close(self, got, want, tol):
        self.assertLessEqual(abs(got - want), tol, f"{got} != {want}")

    def test_isco_horizon(self):
        self.close(physics.isco_rs(0), 3.0, 1e-6)
        self.close(physics.horizon_rs(0), 1.0, 1e-6)
        self.close(physics.isco_rs(0.998), 0.62, 0.02)
        self.close(physics.horizon_rs(0.998), 0.53, 0.01)

    def test_astrophysics(self):
        self.close(physics.schwarzschild_km(6.63), 1.26e7, 1.26e7 * 0.02)
        self.close(physics.isco_period_s(6.63), 1940.0, 1940.0 * 0.02)
        self.close(physics.hawking_temp_k(6.63), 1.45e-14, 1.45e-14 * 0.02)
        self.close(physics.schwarzschild_km(9.81), 1.9e10, 1.9e10 * 0.03)
        self.close(physics.tidal_g(1.32, 3.0), 1.8e5, 1.8e5 * 0.05)

    def test_clock_rates(self):
        self.close(physics.clock_rate(physics.STATIC, 4), 0.8660254038, 1e-3)
        self.close(physics.clock_rate(physics.ORBITING, 4), 0.7905694150, 1e-3)
        self.close(physics.clock_rate(physics.FREEFALL, 4), 0.75, 1e-3)

    def test_formatters(self):
        self.assertEqual(physics.fmt_distance_km(950.0), "950 km")
        self.assertEqual(physics.fmt_distance_km(1.26e7), "12.6 million km")
        self.assertEqual(physics.fmt_distance_km(1.9e10), "127 AU")
        self.assertEqual(physics.fmt_time(0.5), "500 ms")
        self.assertEqual(physics.fmt_time(32.3), "32.3 s")
        self.assertEqual(physics.fmt_time(1940.0), "32.3 min")
        self.assertEqual(physics.fmt_time(7200.0), "2.00 h")
        self.assertEqual(physics.fmt_time(172800.0), "2.00 d")


class CpuTests(unittest.TestCase):
    def test_dims(self):
        self.assertEqual(cpu_dims(0.6, 16 / 9), (213, 120))
        self.assertEqual(cpu_dims(1.0, 16 / 9), (284, 160))

    def test_render_finite(self):
        p = RenderParams(width=1280, height=720, pitch=0.1)
        cw, ch = cpu_dims(0.6, 16 / 9)
        arr = render_cpu(p, cw, ch)
        self.assertEqual(arr.shape, (ch, cw, 4))
        self.assertTrue(bool((arr[:, :, 3] == 255).all()))
        self.assertGreater(float(arr[:, :, 0].mean()), 0.0)
        self.assertTrue(math.isfinite(float(arr[:, :, 0].mean())))


if __name__ == "__main__":
    unittest.main(verbosity=2)
