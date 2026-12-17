#!/usr/bin/env python3
"""生成 wb-switcher 原创图标（不依赖任何第三方素材）。

输出到 crates/wb-switch-app/assets/：
  icon.png        1024x1024 无损 PNG
  icon.ico        16/24/32/48/64/128/256 多尺寸 ICO
  icon-128.rgba   128x128 RGBA 原始像素（窗口图标与顶栏纹理使用）

设计：蓝紫渐变圆角方块 + 白色双向切换箭头，纯几何图形，小尺寸可辨。
运行：python scripts/make_icon.py
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates" / "wb-switch-app" / "assets"

# 超采样画布，最后 LANCZOS 缩到 1024
S = 2048
OUT = 1024

TOP_LEFT = (59, 130, 246)      # #3B82F6 蓝
BOTTOM_RIGHT = (109, 40, 217)  # #6D28D9 紫
WHITE = (255, 255, 255)


def gradient(size: int) -> Image.Image:
    """对角线性渐变（先画小图再放大，平滑且快）。"""
    n = 96
    small = Image.new("RGB", (n, n))
    pixels = []
    for y in range(n):
        for x in range(n):
            t = (x + y) / (2 * (n - 1))
            pixels.append(tuple(round(a + (b - a) * t) for a, b in zip(TOP_LEFT, BOTTOM_RIGHT)))
    small.putdata(pixels)
    return small.resize((size, size), Image.Resampling.BICUBIC)


def rounded_mask(size: int, radius: int) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def draw_arrow(draw: ImageDraw.ImageDraw, yc: float, direction: int, color: tuple[int, int, int, int]) -> None:
    """一条粗箭头：direction=+1 向右，-1 向左。"""
    t = 0.112 * S          # 杆粗
    head_h = 0.255 * S     # 箭头底边高
    x_tail = 0.205 * S
    x_neck = 0.665 * S     # 杆与箭头连接处
    x_tip = 0.800 * S
    if direction < 0:
        x_tail, x_neck, x_tip = S - x_tail, S - x_neck, S - x_tip
    # 箭杆（两端圆角）
    draw.rounded_rectangle(
        (min(x_tail, x_neck), yc - t / 2, max(x_tail, x_neck), yc + t / 2),
        radius=t / 2,
        fill=color,
    )
    # 箭头（三角），略向杆内收一点避免接缝
    back = x_neck - direction * (t * 0.35)
    draw.polygon(
        [(back, yc - head_h / 2), (x_tip, yc), (back, yc + head_h / 2)],
        fill=color,
    )


def build_master() -> Image.Image:
    base = gradient(S).convert("RGBA")

    # 圆角方形底
    canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    canvas.paste(base, (0, 0), rounded_mask(S, int(S * 0.225)))

    # 顶部柔和高光，增加一点层次
    highlight = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(highlight).ellipse((-S * 0.35, -S * 0.55, S * 0.95, S * 0.42), fill=(255, 255, 255, 38))
    highlight = highlight.filter(ImageFilter.GaussianBlur(S * 0.06))
    canvas = Image.alpha_composite(canvas, Image.composite(highlight, Image.new("RGBA", (S, S), (0, 0, 0, 0)), rounded_mask(S, int(S * 0.225))))

    # 箭头投影
    shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    draw_arrow(sd, 0.372 * S + S * 0.018, +1, (15, 23, 42, 70))
    draw_arrow(sd, 0.628 * S + S * 0.018, -1, (15, 23, 42, 70))
    shadow = shadow.filter(ImageFilter.GaussianBlur(S * 0.014))
    canvas = Image.alpha_composite(canvas, shadow)

    # 白色双箭头
    arrows = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ad = ImageDraw.Draw(arrows)
    draw_arrow(ad, 0.372 * S, +1, (*WHITE, 252))
    draw_arrow(ad, 0.628 * S, -1, (*WHITE, 252))
    canvas = Image.alpha_composite(canvas, arrows)

    return canvas.resize((OUT, OUT), Image.Resampling.LANCZOS)


def main() -> int:
    ASSETS.mkdir(parents=True, exist_ok=True)
    master = build_master()

    png_path = ASSETS / "icon.png"
    master.save(png_path, format="PNG", optimize=True)

    ico_path = ASSETS / "icon.ico"
    master.save(
        ico_path,
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    rgba_path = ASSETS / "icon-128.rgba"
    rgba_path.write_bytes(master.resize((128, 128), Image.Resampling.LANCZOS).convert("RGBA").tobytes())

    for path in (png_path, ico_path, rgba_path):
        print(f"{path.relative_to(ROOT)}  {path.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
