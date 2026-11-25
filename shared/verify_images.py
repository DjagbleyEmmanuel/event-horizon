#!/usr/bin/env python3
"""Image checks for the Event Horizon verification step."""
import json
import math
import os
import sys

from PIL import Image


def load_rgb(path):
    im = Image.open(path).convert("RGB")
    return im, im.load(), im.size


def luminance(r, g, b):
    return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0


def shadow_radius(path):
    im, px, (w, h) = load_rgb(path)
    count = 0
    xs = 0.0
    ys = 0.0
    for y in range(h):
        for x in range(w):
            r, g, b = px[x, y]
            if luminance(r, g, b) < 0.05:
                count += 1
                xs += x + 0.5
                ys += y + 0.5
    if count == 0:
        return 0.0, 0.0, 0.0
    return math.sqrt(count / math.pi), xs / count, ys / count


def half_brightness(path, band=0.35, skip_center=0.06):
    im, px, (w, h) = load_rgb(path)
    cx, cy = w / 2.0, h / 2.0
    left = []
    right = []
    for y in range(h):
        if abs(y + 0.5 - cy) > band * h:
            continue
        for x in range(w):
            if abs(x + 0.5 - cx) < skip_center * w:
                continue
            r, g, b = px[x, y]
            v = luminance(r, g, b)
            if x < cx:
                left.append(v)
            else:
                right.append(v)
    lm = sum(left) / len(left) if left else 0.0
    rm = sum(right) / len(right) if right else 0.0
    return lm, rm


def blank_check(path):
    im, px, (w, h) = load_rgb(path)
    lo = 1.0
    hi = 0.0
    total = 0.0
    total2 = 0.0
    n = 0
    for y in range(0, h, 2):
        for x in range(0, w, 2):
            r, g, b = px[x, y]
            v = luminance(r, g, b)
            lo = min(lo, v)
            hi = max(hi, v)
            total += v
            total2 += v * v
            n += 1
    mean = total / n
    var = max(0.0, total2 / n - mean * mean)
    return {
        "min": lo,
        "max": hi,
        "mean": mean,
        "std": math.sqrt(var),
        "all_black": hi < 0.02,
        "single_colour": var < 1e-6,
    }


def mean_abs_diff(a, b):
    ia, pa, sa = load_rgb(a)
    ib, pb, sb = load_rgb(b)
    if sa != sb:
        # resize b to a
        ib = ib.resize(sa, Image.Resampling.BILINEAR)
        pb = ib.load()
    w, h = sa
    total = 0.0
    n = 0
    for y in range(0, h, 2):
        for x in range(0, w, 2):
            ra, ga, ba = pa[x, y]
            rb, gb, bb = pb[x, y]
            total += abs(ra - rb) + abs(ga - gb) + abs(ba - bb)
            n += 3
    return total / n / 255.0


def main():
    cmd = sys.argv[1]
    if cmd == "shadow":
        rad, cx, cy = shadow_radius(sys.argv[2])
        print(json.dumps({"radius_px": rad, "centre": [cx, cy]}))
    elif cmd == "halves":
        lm, rm = half_brightness(sys.argv[2])
        print(json.dumps({"left_mean": lm, "right_mean": rm, "ratio": (rm / lm if lm else 0.0)}))
    elif cmd == "blank":
        print(json.dumps(blank_check(sys.argv[2])))
    elif cmd == "diff":
        print(json.dumps({"mean_abs_diff_fraction": mean_abs_diff(sys.argv[2], sys.argv[3])}))
    elif cmd == "all":
        for p in sys.argv[2:]:
            b = blank_check(p)
            print(p, json.dumps(b))
    else:
        raise SystemExit("unknown command")


if __name__ == "__main__":
    main()
