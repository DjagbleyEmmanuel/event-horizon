"""Multithreaded CPU fallback renderer (numba parallel ray marcher)."""
from __future__ import annotations

import math

import numpy as np
from numba import njit, prange

from params import RenderParams, TIER_FRACTIONS


def cpu_dims(render_scale: float, aspect: float) -> tuple[int, int]:
    ch = max(40, round(200.0 * min(render_scale, 0.8)))
    cw = max(32, min(480, round(ch * aspect)))
    return cw, ch


@njit(cache=True)
def h31(x, y, z):
    x = (x * 0.3183099 + 0.1) % 1.0
    y = (y * 0.3183099 + 0.1) % 1.0
    z = (z * 0.3183099 + 0.1) % 1.0
    x *= 17.0
    y *= 17.0
    z *= 17.0
    q = x * y * z * (x + y + z)
    return q - math.floor(q)


@njit(cache=True)
def n3(x, y, z):
    ix, iy, iz = math.floor(x), math.floor(y), math.floor(z)
    fx, fy, fz = x - ix, y - iy, z - iz
    fx = fx * fx * (3.0 - 2.0 * fx)
    fy = fy * fy * (3.0 - 2.0 * fy)
    fz = fz * fz * (3.0 - 2.0 * fz)
    h000 = h31(ix, iy, iz)
    h100 = h31(ix + 1, iy, iz)
    h010 = h31(ix, iy + 1, iz)
    h110 = h31(ix + 1, iy + 1, iz)
    h001 = h31(ix, iy, iz + 1)
    h101 = h31(ix + 1, iy, iz + 1)
    h011 = h31(ix, iy + 1, iz + 1)
    h111 = h31(ix + 1, iy + 1, iz + 1)
    a0 = h000 + (h100 - h000) * fx
    a1 = h010 + (h110 - h010) * fx
    b0 = h001 + (h101 - h001) * fx
    b1 = h011 + (h111 - h011) * fx
    return ((a0 + (a1 - a0) * fy) + ((b0 + (b1 - b0) * fy) - (a0 + (a1 - a0) * fy)) * fz)


@njit(cache=True)
def fbm(x, y, z):
    a = 0.5
    s = 0.0
    for _ in range(4):
        s += a * n3(x, y, z)
        x = x * 2.03 + 7.1
        y = y * 2.03 + 7.1
        z = z * 2.03 + 7.1
        a *= 0.5
    return s


@njit(cache=True)
def bb(k):
    t = min(max(k, 1000.0), 40000.0) / 100.0
    r = 1.0 if t <= 66.0 else 1.292936 * max(t - 60.0, 1.0) ** -0.1332047
    g = 0.390081 * math.log(t) - 0.631841 if t <= 66.0 else 1.12989 * max(t - 60.0, 1.0) ** -0.0755148
    if t >= 66.0:
        b = 1.0
    elif t <= 19.0:
        b = 0.0
    else:
        b = 0.543206 * math.log(max(t - 10.0, 1.0)) - 1.196254
    return (min(max(r, 0.0), 1.0) ** 2.2,
            min(max(g, 0.0), 1.0) ** 2.2,
            min(max(b, 0.0), 1.0) ** 2.2)


@njit(cache=True)
def starf(dx, dy, dz):
    cr, cg, cb = 0.0, 0.0, 0.0
    for i in range(3):
        sc = 60.0 + i * 55.0
        qx, qy, qz = dx * sc, dy * sc, dz * sc
        ix, iy, iz = math.floor(qx), math.floor(qy), math.floor(qz)
        fx, fy, fz = qx - ix - 0.5, qy - iy - 0.5, qz - iz - 0.5
        h = h31(ix + i * 13.0, iy + i * 13.0, iz + i * 13.0)
        if h > 0.93:
            ox = h31(ix + 1.7, iy + 1.7, iz + 1.7) - 0.5
            oy = h31(ix + 3.1, iy + 3.1, iz + 3.1) - 0.5
            oz = h31(ix + 5.9, iy + 5.9, iz + 5.9) - 0.5
            dist = math.sqrt((fx - ox * 0.6) ** 2 + (fy - oy * 0.6) ** 2 + (fz - oz * 0.6) ** 2)
            t = min(max(dist / 0.13, 0.0), 1.0)
            s = 1.0 - t * t * (3.0 - 2.0 * t)
            mixv = h31(ix + 9.0, iy + 9.0, iz + 9.0)
            tr = 1.0 + (0.6 - 1.0) * mixv
            tg = 0.7 + (0.75 - 0.7) * mixv
            tb = 0.5 + (1.0 - 0.5) * mixv
            v = s * (0.4 + 2.0 * ((h * 91.0) - math.floor(h * 91.0))) * (2.0 if h > 0.99 else 1.0)
            cr += tr * v
            cg += tg * v
            cb += tb * v
    return cr, cg, cb


@njit(cache=True)
def sky(dx, dy, dz, stars):
    il = 1.0 / math.sqrt(0.35 ** 2 + 0.8 ** 2 + 0.3 ** 2)
    b = (dx * 0.35 + dy * 0.8 + dz * 0.3) * il
    m = math.exp(-b * b * 14.0) * (0.25 + 0.9 * fbm(dx * 5.0, dy * 5.0, dz * 5.0))
    sr, sg, sb = starf(dx, dy, dz)
    return (stars * (0.55 * m * 0.22 + 0.9 * m * m * 0.12 + sr),
            stars * (0.5 * m * 0.22 + 0.55 * m * m * 0.12 + sg),
            stars * (0.7 * m * 0.22 + 0.4 * m * m * 0.12 + sb))


@njit(parallel=True, cache=True)
def _render(out, cw, ch, cam, fwd, rt, up, f, bv, bm, steps, rh, rin, spin,
            lens, disk, stars, dop, br, t_k, ph, exposure, aces_on, test_sky, hotspot_on):
    for y in prange(ch):
        for x in range(cw):
            uvx = ((x + 0.5) - 0.5 * cw) / ch
            uvy = (0.5 * ch - (y + 0.5)) / ch
            vx = fwd[0] * f + rt[0] * uvx + up[0] * uvy
            vy = fwd[1] * f + rt[1] * uvx + up[1] * uvy
            vz = fwd[2] * f + rt[2] * uvx + up[2] * uvy
            vl = math.sqrt(vx * vx + vy * vy + vz * vz)
            vx /= vl; vy /= vl; vz /= vl
            px, py, pz = cam[0], cam[1], cam[2]

            if bm > 1e-4:
                bhx, bhy, bhz = bv[0] / bm, bv[1] / bm, bv[2] / bm
                pa = vx * bhx + vy * bhy + vz * bhz
                gm = 1.0 / math.sqrt(1.0 - bm * bm)
                den = 1.0 + bm * pa
                nx = bhx * ((pa + bm) / den) + (vx - bhx * pa) / (gm * den)
                ny = bhy * ((pa + bm) / den) + (vy - bhy * pa) / (gm * den)
                nz = bhz * ((pa + bm) / den) + (vz - bhz * pa) / (gm * den)
                nl = math.sqrt(nx * nx + ny * ny + nz * nz)
                vx, vy, vz = nx / nl, ny / nl, nz / nl

            lx = py * vz - pz * vy
            ly = pz * vx - px * vz
            lz = px * vy - py * vx
            h2 = (lx * lx + ly * ly + lz * lz) * lens
            cr, cg, cb = 0.0, 0.0, 0.0
            tr = 1.0
            hor = False
            rout = 13.0

            for i in range(steps):
                r = math.sqrt(px * px + py * py + pz * pz)
                if r < rh:
                    hor = True
                    break
                if r > 90.0 and px * vx + py * vy + pz * vz > 0.0:
                    break
                dt = min(max(0.07 * (r - rh + 0.15), 0.015), 2.5)
                r5 = r * r * r * r * r
                k = -1.5 * h2 / r5
                ax, ay, az = px * k, py * k, pz * k
                gyro = lens * spin * 0.5
                gx = vy * (3.0 * py / r * pz / r) - vz * (3.0 * py / r * py / r - 1.0)
                gy = vz * (3.0 * py / r * px / r) - vx * (3.0 * py / r * pz / r)
                gz = vx * (3.0 * py / r * py / r - 1.0) - vy * (3.0 * py / r * px / r)
                inv = 1.0 / (r * r * r)
                ax += gyro * gx * inv
                ay += gyro * gy * inv
                az += gyro * gz * inv
                vrx = vx + ax * dt
                vry = vy + ay * dt
                vrz = vz + az * dt
                vrlen = math.sqrt(vrx * vrx + vry * vry + vrz * vrz)
                vnx, vny, vnz = vrx / vrlen, vry / vrlen, vrz / vrlen
                npx, npy, npz = px + vrx * dt, py + vry * dt, pz + vrz * dt

                if disk > 0.5 and not test_sky and py * npy < 0.0:
                    t = py / (py - npy)
                    hpx = px + (npx - px) * t
                    hpy = py + (npy - py) * t
                    hpz = pz + (npz - pz) * t
                    rr = math.sqrt(hpx * hpx + hpz * hpz)
                    if rr > rh and rr < rout:
                        om = math.sqrt(0.5 / (rr * rr * rr))
                        a2 = math.atan2(hpz, hpx) - ph * om
                        qx, qz = rr * math.cos(a2), rr * math.sin(a2)
                        n = fbm(qx * 1.6, 0.3, qz * 1.6)
                        bd = n3(rr * 7.0, 0.0, 2.0)
                        s0 = min(max((rr - rin) / 0.5, 0.0), 1.0)
                        s0 = s0 * s0 * (3.0 - 2.0 * s0)
                        s1 = min(max((rr - rout * 0.55) / (rout - rout * 0.55), 0.0), 1.0)
                        s1 = s1 * s1 * (3.0 - 2.0 * s1)
                        dens = ((0.22 * math.exp(min(rr - rin, 0.0) * 2.0)) * (1.0 - s0) + s0) \
                            * (1.0 - s1) * (0.35 + 1.1 * n) * (0.7 + 0.6 * bd)
                        tm = (rin / rr) ** 0.75 * (1.0 - math.sqrt(min(rin / rr, 1.0)) + 0.03) ** 0.25 * 2.05
                        vk = min(math.sqrt(0.5 / rr), 0.8)
                        veldot = (-hpz * vnx + hpx * vnz) / rr
                        d = math.sqrt(1.0 - vk * vk) / (1.0 + vk * veldot)
                        sh = (1.0 + (d - 1.0) * dop) * math.sqrt(max(1.0 - 1.0 / rr, 0.03))
                        hcx = 5.0 * math.cos(ph * 0.0632)
                        hcz = 5.0 * math.sin(ph * 0.0632)
                        if hotspot_on:
                            hd2 = (hpx - hcx) ** 2 + (hpz - hcz) ** 2
                            hs = 1.0 + 5.0 * math.exp(-hd2 / 0.5)
                        else:
                            hs = 1.0
                        brr, bgg, bbb = bb(t_k * tm * sh)
                        scale = sh ** 4 * tm * tm * br * 2.6 * (0.6 + 0.8 * n) * hs
                        al = min(max(dens * 0.9, 0.0), 1.0)
                        cr += brr * scale * tr * al
                        cg += bgg * scale * tr * al
                        cb += bbb * scale * tr * al
                        tr *= 1.0 - al * 0.9

                px, py, pz = npx, npy, npz
                vx, vy, vz = vrx, vry, vrz

            if not hor:
                vl = math.sqrt(vx * vx + vy * vy + vz * vz)
                if test_sky:
                    cr += 0.5 * tr; cg += 0.5 * tr; cb += 0.5 * tr
                else:
                    sr, sg, sb = sky(vx / vl, vy / vl, vz / vl, stars)
                    cr += sr * tr; cg += sg * tr; cb += sb * tr

            if test_sky:
                rr = min(max(cr, 0.0), 1.0)
                gg = min(max(cg, 0.0), 1.0)
                bbv = min(max(cb, 0.0), 1.0)
            else:
                cr *= exposure; cg *= exposure; cb *= exposure
                if aces_on:
                    cr = min(max((cr * (2.51 * cr + 0.03)) / (cr * (2.43 * cr + 0.59) + 0.14), 0.0), 1.0)
                    cg = min(max((cg * (2.51 * cg + 0.03)) / (cg * (2.43 * cg + 0.59) + 0.14), 0.0), 1.0)
                    cb = min(max((cb * (2.51 * cb + 0.03)) / (cb * (2.43 * cb + 0.59) + 0.14), 0.0), 1.0)
                else:
                    cr = 1.0 - math.exp(-cr); cg = 1.0 - math.exp(-cg); cb = 1.0 - math.exp(-cb)
                cr = cr ** (1.0 / 2.2); cg = cg ** (1.0 / 2.2); cb = cb ** (1.0 / 2.2)
                vig = 1.0 - 0.3 * (uvx * uvx + uvy * uvy)
                frag_y = ch - (y + 0.5)
                dither = (h31(x + 0.5, frag_y, ph) - 0.5) / 255.0
                rr = min(max(cr * vig + dither, 0.0), 1.0)
                gg = min(max(cg * vig + dither, 0.0), 1.0)
                bbv = min(max(cb * vig + dither, 0.0), 1.0)

            o = (y * cw + x) * 4
            out[o] = np.uint8(rr * 255.0)
            out[o + 1] = np.uint8(gg * 255.0)
            out[o + 2] = np.uint8(bbv * 255.0)
            out[o + 3] = 255


def render_cpu(p: RenderParams, cw: int, ch: int) -> np.ndarray:
    cam = p.camera_pos
    bv = p.beta
    bm = math.sqrt(sum(v * v for v in bv))
    rlen = math.sqrt(sum(v * v for v in cam))
    fwd = tuple(-v / rlen for v in cam)
    rx, ry, rz = -fwd[2], 0.0, fwd[0]
    rlen = math.sqrt(rx * rx + rz * rz)
    rt = (rx / rlen, ry, rz / rlen)
    up = (rt[1] * fwd[2] - rt[2] * fwd[1],
          rt[2] * fwd[0] - rt[0] * fwd[2],
          rt[0] * fwd[1] - rt[1] * fwd[0])
    f = 1.0 / math.tan(math.radians(p.fov_deg) * 0.5)
    out = np.empty((cw * ch * 4,), dtype=np.uint8)
    _render(out, cw, ch, cam, fwd, rt, up, f, bv, bm, min(p.effective_steps, 150),
            p.rh, p.rin, p.spin, 1.0 if p.lensing else 0.0,
            1.0 if p.disk else 0.0, 1.0 if p.stars else 0.0,
            p.doppler, p.brightness, p.temp, p.phase, p.exposure,
            1 if p.aces else 0, bool(p.test_sky), bool(p.hotspot))
    return out.reshape((ch, cw, 4))
