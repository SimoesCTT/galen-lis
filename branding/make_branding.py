#!/usr/bin/env python3
"""Galen branding: Greek temple columns, centre column as a test tube.
Deep teal #0d4f4a, gold #c9a227, cream #f4f1ea. Renders PNGs from the
same geometry as the hand-written SVGs beside this script."""
from PIL import Image, ImageDraw, ImageFont

TEAL_D = (8, 58, 54)
TEAL = (13, 79, 74)
TEAL_L = (20, 104, 97)
GOLD = (201, 162, 39)
GOLD_L = (226, 193, 90)
CREAM = (244, 241, 234)
CREAM_DIM = (214, 219, 208)
SERIF = "/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf"
SERIF_R = "/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf"
SANS = "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"
SANS_B = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
SS = 3  # supersample


def gradient(w, h):
    img = Image.new("RGB", (w, h), TEAL)
    px = img.load()
    for y in range(h):
        t = y / max(h - 1, 1)
        for x in range(0, w, 4):
            u = x / max(w - 1, 1)
            k = max(0.0, 1.0 - (u * 0.55 + t * 0.75))
            c = tuple(int(TEAL_D[i] + (TEAL_L[i] - TEAL_D[i]) * k) for i in range(3))
            for dx in range(4):
                if x + dx < w:
                    px[x + dx, y] = c
    return img


def mark(d, cx, cy, s):
    """Temple mark centred at cx,cy; s = half-width of pediment."""
    u = s / 100.0
    top = cy - 88 * u
    # pediment
    d.polygon([(cx - 100 * u, top + 34 * u), (cx + 100 * u, top + 34 * u),
               (cx, top - 22 * u)], fill=GOLD)
    d.polygon([(cx - 78 * u, top + 27 * u), (cx + 78 * u, top + 27 * u),
               (cx, top - 8 * u)], fill=TEAL_D)
    # small gold disc (sun / sample drop) in pediment
    r = 9 * u
    d.ellipse([cx - r, top + 6 * u, cx + r, top + 6 * u + 2 * r], fill=GOLD_L)
    # entablature
    d.rectangle([cx - 100 * u, top + 40 * u, cx + 100 * u, top + 52 * u], fill=GOLD)
    col_top, col_bot = top + 60 * u, cy + 62 * u
    # side columns, fluted
    for off in (-72, 72):
        x = cx + off * u
        d.rectangle([x - 13 * u, col_top, x + 13 * u, col_bot], fill=CREAM)
        for f in (-6.5, 0, 6.5):
            d.line([x + f * u, col_top + 6 * u, x + f * u, col_bot - 6 * u],
                   fill=TEAL, width=max(1, int(2.4 * u)))
        d.rectangle([x - 17 * u, col_top - 2 * u, x + 17 * u, col_top + 5 * u], fill=GOLD)
        d.rectangle([x - 17 * u, col_bot - 5 * u, x + 17 * u, col_bot + 2 * u], fill=GOLD)
    # centre column = test tube
    tw = 21 * u
    lw = max(2, int(6 * u))
    d.line([cx - tw, col_top + 2 * u, cx - tw, col_bot - tw + 4 * u], fill=CREAM, width=lw)
    d.line([cx + tw, col_top + 2 * u, cx + tw, col_bot - tw + 4 * u], fill=CREAM, width=lw)
    d.arc([cx - tw, col_bot + 4 * u - 2 * tw, cx + tw, col_bot + 4 * u], 0, 180, fill=CREAM, width=lw)
    # liquid
    liq = cy + 18 * u
    d.pieslice([cx - tw + 5 * u, col_bot + 4 * u - 2 * (tw - 5 * u),
                cx + tw - 5 * u, col_bot + 4 * u], 0, 180, fill=GOLD)
    d.rectangle([cx - tw + 5 * u, liq, cx + tw - 5 * u, col_bot - tw + 9 * u], fill=GOLD)
    d.ellipse([cx - tw + 5 * u, liq - 5 * u, cx + tw - 5 * u, liq + 5 * u], fill=GOLD_L)
    for bx, by, br in ((-7, 34, 4.5), (6, 46, 3.2), (2, 28, 2.4)):
        d.ellipse([cx + (bx - br) * u, cy + (by - br) * u,
                   cx + (bx + br) * u, cy + (by + br) * u], fill=CREAM)
    # tube rim
    d.rectangle([cx - tw - 6 * u, col_top - 6 * u, cx + tw + 6 * u, col_top + 3 * u],
                fill=GOLD)
    # base steps
    d.rectangle([cx - 100 * u, cy + 70 * u, cx + 100 * u, cy + 80 * u], fill=GOLD)
    d.rectangle([cx - 112 * u, cy + 84 * u, cx + 112 * u, cy + 94 * u], fill=GOLD)


def spaced(d, cx, y, text, font, fill, tracking):
    widths = [d.textlength(ch, font=font) for ch in text]
    total = sum(widths) + tracking * (len(text) - 1)
    x = cx - total / 2
    for ch, w in zip(text, widths):
        d.text((x, y), ch, font=font, fill=fill)
        x += w + tracking
    return total


def logo(size=1024):
    w = size * SS
    img = gradient(w, w)
    d = ImageDraw.Draw(img)
    m = 26 * SS
    d.rounded_rectangle([m, m, w - m, w - m], radius=64 * SS,
                        outline=GOLD, width=3 * SS)
    mark(d, w // 2, int(w * 0.40), int(w * 0.30))
    f = ImageFont.truetype(SERIF, int(w * 0.115))
    spaced(d, w // 2, int(w * 0.715), "GALEN", f, CREAM, int(w * 0.045))
    d.rectangle([w * 0.34, w * 0.862, w * 0.66, w * 0.862 + 3 * SS], fill=GOLD)
    f2 = ImageFont.truetype(SANS, int(w * 0.030))
    spaced(d, w // 2, int(w * 0.885), "FREE PATHOLOGY LABORATORY SYSTEM",
           f2, CREAM_DIM, int(w * 0.004))
    return img.resize((size, size), Image.LANCZOS)


def banner(w0=1280, h0=640):
    w, h = w0 * SS, h0 * SS
    img = gradient(w, h)
    d = ImageDraw.Draw(img)
    m = 18 * SS
    d.rectangle([m, m, w - m, h - m], outline=GOLD, width=2 * SS)
    mark(d, int(w * 0.172), int(h * 0.46), int(h * 0.255))
    x = int(w * 0.315)
    f = ImageFont.truetype(SERIF, int(h * 0.20))
    # left-aligned letterspaced wordmark
    cx = x
    for ch in "GALEN":
        d.text((cx, h * 0.13), ch, font=f, fill=CREAM)
        cx += d.textlength(ch, font=f) + h * 0.035
    d.rectangle([x + 4 * SS, h * 0.385, w * 0.93, h * 0.385 + 3 * SS], fill=GOLD)
    f2 = ImageFont.truetype(SANS_B, int(h * 0.048))
    d.text((x + 4 * SS, h * 0.425), "Completely free pathology laboratory system",
           font=f2, fill=GOLD_L)
    f3 = ImageFont.truetype(SANS, int(h * 0.042))
    lines = ["Analyzer interfacing (ASTM / HL7) — never typed in by hand.",
             "Every department, full stack. Collection centres and couriers.",
             "Billing and patient/doctor reporting. One Rust binary."]
    for i, ln in enumerate(lines):
        d.text((x + 4 * SS, h * (0.52 + i * 0.085)), ln, font=f3, fill=CREAM)
    f4 = ImageFont.truetype(SANS, int(h * 0.038))
    spaced(d, w // 2, int(h * 0.885),
           "NO LICENCE FEES  ·  NO PER-ANALYZER FEES  ·  NO CLOUD",
           f4, CREAM_DIM, int(w * 0.004))
    return img.resize((w0, h0), Image.LANCZOS)


if __name__ == "__main__":
    import os
    here = os.path.dirname(os.path.abspath(__file__))
    logo(1024).save(f"{here}/galen-logo.png")
    logo(512).save(f"{here}/galen-logo-512.png")
    logo(256).save(f"{here}/galen-logo-256.png")
    banner().save(f"{here}/galen-banner.png")
    logo(1080).save(f"{here}/galen-social-square.png")
    print("rendered")
