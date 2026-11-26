#!/usr/bin/env python3
"""Generate the application icon procedurally (no external assets)."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).parent / "icons" / "128x128" / "apps"
OUT.mkdir(parents=True, exist_ok=True)
S = 512
img = Image.new("RGBA", (S, S), (8, 12, 20, 255))
d = ImageDraw.Draw(img)

# subtle star field
import random
random.seed(7)
for _ in range(90):
    x, y = random.randrange(S), random.randrange(S)
    r = random.choice([1, 1, 2])
    d.ellipse((x - r, y - r, x + r, y + r), fill=(160, 190, 230, random.randrange(60, 170)))

# accretion disk ellipse, tilted
disk = Image.new("RGBA", (S, S), (0, 0, 0, 0))
dd = ImageDraw.Draw(disk)
dd.ellipse((70, 165, 442, 347), outline=(255, 179, 92, 235), width=34)
dd.ellipse((110, 185, 402, 327), outline=(255, 226, 180, 210), width=14)
disk = disk.rotate(-14, resample=Image.Resampling.BICUBIC, center=(S // 2, S // 2))
img = Image.alpha_composite(img, disk)

# photon ring and shadow
d = ImageDraw.Draw(img)
d.ellipse((150, 150, 362, 362), outline=(255, 205, 140, 255), width=13)
d.ellipse((164, 164, 348, 348), fill=(2, 3, 8, 255))
d.ellipse((170, 170, 342, 342), outline=(90, 150, 220, 110), width=5)

img = img.filter(ImageFilter.GaussianBlur(0.6)).resize((128, 128), Image.Resampling.LANCZOS)
img.save(OUT / "event-horizon.png")
print(OUT / "event-horizon.png")
