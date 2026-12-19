"""Slyy Writer icon: white macOS squircle, petrol dot (#1F5F6B), white page with text lines inside the dot.
Usage: python3 Tools/release/make_icon.py App/Resources/Assets.xcassets/AppIcon.appiconset"""
import os
import sys
from PIL import Image, ImageDraw, ImageFilter

PETROL = (31, 95, 107, 255)
WHITE = (255, 255, 255, 255)
SS = 4  # supersampling


def mac_icon(size):
    S = size * SS
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    body = 824 / 1024 * S  # Big Sur grid
    off = (S - body) / 2
    radius = 185 / 1024 * S
    shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([off, off + 12 * SS, off + body, off + body + 12 * SS],
                                             radius=radius, fill=(0, 0, 0, 70))
    img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(18 * SS)))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([off, off, off + body, off + body], radius=radius, fill=WHITE,
                        outline=(226, 226, 226, 255), width=2 * SS)
    cx = cy = S / 2
    dot = body * 0.66
    d.ellipse([cx - dot / 2, cy - dot / 2, cx + dot / 2, cy + dot / 2], fill=PETROL)
    w, h = dot * 0.40, dot * 0.50
    d.rounded_rectangle([cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2], radius=dot * 0.03, fill=WHITE)
    for i, frac in enumerate([0.7, 0.85, 0.6, 0.8]):
        y = cy - h / 2 + h * (0.2 + i * 0.18)
        d.rounded_rectangle([cx - w * 0.36, y, cx - w * 0.36 + w * 0.72 * frac, y + h * 0.06],
                            radius=h * 0.03, fill=PETROL)
    return img.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    out = sys.argv[1]
    images = []
    for pt in [16, 32, 128, 256, 512]:
        for sc in [1, 2]:
            name = f"mac-{pt}@{sc}x.png"
            mac_icon(pt * sc).save(os.path.join(out, name))
            images.append(f'    {{ "idiom": "mac", "size": "{pt}x{pt}", "scale": "{sc}x", "filename": "{name}" }}')
    with open(os.path.join(out, "Contents.json"), "w") as f:
        f.write('{\n  "images": [\n' + ",\n".join(images) + '\n  ],\n  "info": { "author": "xcode", "version": 1 }\n}\n')
