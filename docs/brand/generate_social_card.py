#!/usr/bin/env python3
"""Generate the 1200x630 Open Graph / Twitter social preview card for Spheradian.

Run: python3 docs/brand/generate_social_card.py
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

BRAND_DIR = Path(__file__).resolve().parent
DOCS_DIR = BRAND_DIR.parent
OUT_PATH = BRAND_DIR / "spheradian-social-card.png"

WIDTH, HEIGHT = 1200, 630

BG = (11, 16, 32)         # #0B1020
GLOW = (22, 36, 71)       # #162447
PANEL = (20, 27, 45)      # #141B2D
LINE = (35, 48, 77)       # #23304D
TEXT = (232, 237, 245)    # #E8EDF5
MUTED = (154, 167, 189)   # #9AA7BD
ACCENT = (79, 209, 197)   # #4FD1C5

TRUST_PILLS = [
    ("CORE-VAULT", (194, 82, 255)),   # #C252FF
    ("TRUSTED", (46, 255, 133)),      # #2EFF85
    ("ISOLATED", (36, 199, 255)),     # #24C7FF
    ("UNTRUSTED", (255, 173, 31)),    # #FFAD1F
    ("DISP-RED", (255, 41, 56)),      # #FF2938
]


def load_font(candidates: list[str], size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for path in candidates:
        p = Path(path)
        if p.exists():
            return ImageFont.truetype(str(p), size=size)
    return ImageFont.load_default()


def wrap_text(draw: ImageDraw.ImageDraw, text: str, font: ImageFont.ImageFont, max_width: int) -> list[str]:
    words = text.split()
    lines: list[str] = []
    cur = ""
    for w in words:
        trial = f"{cur} {w}".strip()
        bbox = draw.textbbox((0, 0), trial, font=font)
        if bbox[2] - bbox[0] <= max_width:
            cur = trial
        else:
            if cur:
                lines.append(cur)
            cur = w
    if cur:
        lines.append(cur)
    return lines


def lerp_rgb(c0: tuple[int, int, int], c1: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(int(c0[i] + (c1[i] - c0[i]) * t) for i in range(3))


def make_background() -> Image.Image:
    base = Image.new("RGB", (WIDTH, HEIGHT), BG)
    glow = Image.new("RGBA", (WIDTH, HEIGHT), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    # Soft radial zenith highlight matching docs/index.html
    cx, cy = 420, 40
    for step in range(40, 0, -1):
        frac = step / 40.0
        alpha = int(115 * (1.0 - frac) ** 1.7)
        rx = int(680 * frac)
        ry = int(420 * frac)
        gd.ellipse((cx - rx, cy - ry, cx + rx, cy + ry), fill=(GLOW[0], GLOW[1], GLOW[2], alpha))
    return Image.alpha_composite(base.convert("RGBA"), glow)


def main() -> None:
    canvas = make_background()
    draw = ImageDraw.Draw(canvas)

    # Outer card container
    pad = 24
    draw.rounded_rectangle(
        (pad, pad, WIDTH - pad, HEIGHT - pad),
        radius=22,
        fill=(PANEL[0], PANEL[1], PANEL[2], 210),
        outline=LINE,
        width=2,
    )

    # Top spectrum accent bar inside card (#2EFF85 -> #4FD1C5 -> #C252FF)
    bar_x0, bar_x1, bar_y0, bar_y1 = pad + 2, WIDTH - pad - 2, pad + 2, pad + 7
    span = bar_x1 - bar_x0
    c_start, c_mid, c_end = (46, 255, 133), (79, 209, 197), (194, 82, 255)
    for x in range(span):
        t = x / max(span - 1, 1)
        col = lerp_rgb(c_start, c_mid, t * 2.0) if t < 0.5 else lerp_rgb(c_mid, c_end, (t - 0.5) * 2.0)
        draw.line((bar_x0 + x, bar_y0, bar_x0 + x, bar_y1), fill=col)

    sans_bold = load_font(
        ["/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
        46,
    )
    sans_sub = load_font(
        ["/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
        22,
    )
    mono_eyebrow = load_font(
        ["/usr/share/fonts/truetype/ubuntu/UbuntuMono-B.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"],
        20,
    )
    mono_pill = load_font(
        ["/usr/share/fonts/truetype/ubuntu/UbuntuMono-B.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"],
        15,
    )
    mono_footer = load_font(
        ["/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"],
        18,
    )

    left_x = 64
    left_max_w = 576

    # Brand mark + eyebrow
    logo_path = BRAND_DIR / "spheradian-logo-transparent-1024.png"
    logo = Image.open(logo_path).convert("RGBA").resize((76, 76), Image.Resampling.LANCZOS)
    canvas.paste(logo, (left_x, 58), logo)
    draw.text((left_x + 92, 84), "S P H E R A D I A N", font=mono_eyebrow, fill=ACCENT)

    # Headline
    y = 158
    for line in wrap_text(draw, "Where every window has its place in space.", sans_bold, left_max_w):
        draw.text((left_x, y), line, font=sans_bold, fill=TEXT)
        y += 56

    # Subtitle
    y += 14
    sub_text = (
        "Spherical spatial shell and Wayland compositor prototype for Linux in safe Rust, "
        "wgpu, and Smithay — with live 2D Planisphere mode."
    )
    for line in wrap_text(draw, sub_text, sans_sub, left_max_w):
        draw.text((left_x, y), line, font=sans_sub, fill=MUTED)
        y += 31

    # 5 canonical trust-domain badges
    pill_y = 472
    px = left_x
    for label, col in TRUST_PILLS:
        tb = draw.textbbox((0, 0), label, font=mono_pill)
        pw = (tb[2] - tb[0]) + 26
        ph = 30
        if px + pw > left_x + left_max_w + 40:
            break
        draw.rounded_rectangle((px, pill_y, px + pw, pill_y + ph), radius=7, fill=BG, outline=col, width=2)
        draw.ellipse((px + 9, pill_y + 11, px + 17, pill_y + 19), fill=col)
        draw.text((px + 22, pill_y + 7), label, font=mono_pill, fill=TEXT)
        px += pw + 8

    # Footer URL + badge
    draw.text((left_x, 540), "spheradian.github.io/spheradian   ·   Rust + wgpu + Wayland", font=mono_footer, fill=MUTED)

    # Right showcase frame with screenshot.webp
    shot_x, shot_y, shot_w, shot_h = 674, 72, 466, 486
    draw.rounded_rectangle(
        (shot_x - 2, shot_y - 2, shot_x + shot_w + 2, shot_y + shot_h + 2),
        radius=16,
        fill=BG,
        outline=LINE,
        width=2,
    )

    shot = Image.open(DOCS_DIR / "screenshot.webp").convert("RGBA")
    # Center-crop slightly to keep curved windows + Mini-Globe sharp at 466x486 aspect
    sw, sh = shot.size
    crop_w = int(sh * (shot_w / shot_h))
    if crop_w < sw:
        cx0 = (sw - crop_w) // 2 + 70
        cx0 = min(cx0, sw - crop_w)
        shot = shot.crop((cx0, 0, cx0 + crop_w, sh))
    shot = shot.resize((shot_w, shot_h), Image.Resampling.LANCZOS)

    mask = Image.new("L", (shot_w, shot_h), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle((0, 0, shot_w, shot_h), radius=14, fill=255)
    canvas.paste(shot, (shot_x, shot_y), mask)

    # Window mode chip on preview frame (auto-sized to text width)
    chip_text = "3D SPHERE <-> F2 2D PLANISPHERE"
    cb = draw.textbbox((0, 0), chip_text, font=mono_pill)
    cw = (cb[2] - cb[0]) + 22
    draw.rounded_rectangle(
        (shot_x + 14, shot_y + shot_h - 42, shot_x + 14 + cw, shot_y + shot_h - 14),
        radius=6,
        fill=(11, 16, 32, 225),
        outline=ACCENT,
        width=1,
    )
    draw.text((shot_x + 25, shot_y + shot_h - 35), chip_text, font=mono_pill, fill=TEXT)

    canvas.convert("RGB").save(OUT_PATH, format="PNG", optimize=True)
    print(f"Wrote {OUT_PATH} ({OUT_PATH.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
