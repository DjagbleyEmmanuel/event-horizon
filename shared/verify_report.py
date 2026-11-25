#!/usr/bin/env python3
"""Section 14 image metrics for one implementation.

Usage: verify_report.py <prefix> <screenshot-dir> [--json out.json]

Expects these files produced by the implementation:
  <prefix>-shadow.png <prefix>-faceon.png <prefix>-edgeon.png
  <prefix>-nolens.png <prefix>-spin.png <prefix>-thickjet.png
  <prefix>-freefall.png
"""
import json
import math
import os
import sys

from PIL import Image

import numpy as np


def load(path):
    im = Image.open(path).convert("RGB")
    a = np.asarray(im).astype(np.float64) / 255.0
    lum = 0.2126 * a[:, :, 0] + 0.7152 * a[:, :, 1] + 0.0722 * a[:, :, 2]
    return a, lum


def blank(path):
    a, lum = load(path)
    return {
        "min": float(lum.min()),
        "max": float(lum.max()),
        "mean": float(lum.mean()),
        "std": float(lum.std()),
        "all_black": bool(lum.max() < 0.02),
        "single_colour": bool(lum.std() < 1e-6),
        "nan_pixels": int(np.count_nonzero(~np.isfinite(a))),
    }


def shadow(path, threshold=0.05):
    a, lum = load(path)
    h, w = lum.shape
    mask = lum < threshold
    n = int(mask.sum())
    if n == 0:
        return {"area": 0, "radius_px": 0.0, "centre": [0.0, 0.0]}
    ys, xs = np.nonzero(mask)
    cx, cy = float(xs.mean()), float(ys.mean())
    cov = np.cov(np.vstack([xs - cx, ys - cy]))
    ev = np.linalg.eigvalsh(cov)
    return {
        "area": n,
        "radius_px": math.sqrt(n / math.pi),
        "centre": [cx, cy],
        "sigma_x": float(math.sqrt(max(cov[0, 0], 0))),
        "sigma_y": float(math.sqrt(max(cov[1, 1], 0))),
        "eigen": [float(ev[0]), float(ev[1])],
        "width": w,
        "height": h,
    }


def halves(path, band=(0.32, 0.68), bright=0.12):
    a, lum = load(path)
    h, w = lum.shape
    cx = w / 2.0
    xx = np.arange(w)[None, :].repeat(h, axis=0)
    rows = np.zeros((h, w), dtype=bool)
    rows[int(h * band[0]):int(h * band[1]), :] = True
    mask = rows & (lum > bright)
    left = mask & (xx < cx)
    right = mask & (xx >= cx)

    def stats(sel):
        if sel.sum() == 0:
            return {"n": 0, "mean": 0.0, "R": 0.0, "G": 0.0, "B": 0.0, "B_over_R": 0.0}
        r = float(a[:, :, 0][sel].mean())
        g = float(a[:, :, 1][sel].mean())
        b = float(a[:, :, 2][sel].mean())
        return {
            "n": int(sel.sum()),
            "mean": float(lum[sel].mean()),
            "R": r,
            "G": g,
            "B": b,
            "B_over_R": (b / r) if r > 0 else 0.0,
        }

    l = stats(left)
    r = stats(right)
    return {
        "left": l,
        "right": r,
        "brightness_ratio_right_over_left": (r["mean"] / l["mean"]) if l["mean"] else 0.0,
        "blueness_right_minus_left": r["B_over_R"] - l["B_over_R"],
    }


def faceon(path):
    a, lum = load(path)
    h, w = lum.shape
    cy, cx = h // 2, w // 2
    # central disc of radius 6% of the height
    yy, xx = np.mgrid[0:h, 0:w]
    centre = (xx - cx) ** 2 + (yy - cy) ** 2 < (0.06 * h) ** 2
    ring = ((xx - cx) ** 2 + (yy - cy) ** 2 > (0.30 * h) ** 2) & (
        (xx - cx) ** 2 + (yy - cy) ** 2 < (0.45 * h) ** 2
    )
    return {
        "centre_mean_luminance": float(lum[centre].mean()),
        "ring_mean_luminance": float(lum[ring].mean()),
        "ring_over_centre": float(lum[ring].mean() / max(lum[centre].mean(), 1e-6)),
    }


def diff(path_a, path_b):
    a, _ = load(path_a)
    b, _ = load(path_b)
    if a.shape != b.shape:
        ib = Image.open(path_b).convert("RGB").resize(
            (a.shape[1], a.shape[0]), Image.Resampling.BILINEAR
        )
        b = np.asarray(ib).astype(np.float64) / 255.0
    return float(np.mean(np.abs(a - b)))


def main():
    prefix = sys.argv[1]
    d = sys.argv[2] if len(sys.argv) > 2 else "screenshots"
    out = {}
    names = ["shadow", "faceon", "edgeon", "nolens", "spin", "thickjet", "freefall"]
    for n in names:
        p = os.path.join(d, f"{prefix}-{n}.png")
        if not os.path.exists(p):
            out[n] = {"missing": True}
            continue
        entry = {"blank": blank(p)}
        if n == "shadow":
            entry["shadow"] = shadow(p)
        if n == "faceon":
            entry["faceon"] = faceon(p)
        if n == "edgeon":
            entry["halves"] = halves(p)
        if n == "spin":
            entry["shadow"] = shadow(p)
        out[n] = entry
    # spin comparison against the a=0 spin-state render if present
    p0 = os.path.join(d, f"{prefix}-spin0-sky.png")
    p9 = os.path.join(d, f"{prefix}-spin-sky.png")
    if os.path.exists(p0) and os.path.exists(p9):
        out["spin_compare_testsky"] = {
            "a0_shadow": shadow(p0),
            "a09_shadow": shadow(p9),
            "centre_shift_px": float(
                abs(shadow(p9)["centre"][0] - shadow(p0)["centre"][0])
            ),
            "axis_ratio_a0": float(
                max(shadow(p0)["eigen"]) / max(min(shadow(p0)["eigen"]), 1e-9)
            ),
            "axis_ratio_a09": float(
                max(shadow(p9)["eigen"]) / max(min(shadow(p9)["eigen"]), 1e-9)
            ),
        }
    print(json.dumps(out, indent=2))
    if "--json" in sys.argv:
        target = sys.argv[sys.argv.index("--json") + 1]
        with open(target, "w") as f:
            json.dump(out, f, indent=2)


if __name__ == "__main__":
    main()
