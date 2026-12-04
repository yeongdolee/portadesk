"""Generate PortaDesk placeholder icons with PIL (v0.1 skeleton).

Design: blue rounded square, white "window" inside, shortcut arrow badge
bottom-right. Pure placeholder — replace with a real icon before release.
Outputs: icon.png (512), 128x128.png, 128x128@2x.png (256), 32x32.png,
icon.ico (16/32/48/256 PNG entries).
"""
import struct
from PIL import Image, ImageDraw

import os
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                   "src-tauri", "icons")
BLUE = (47, 111, 178, 255)      # #2f6fb2
BLUE_DARK = (36, 90, 146, 255)  # #245a92
WHITE = (255, 255, 255, 255)


def draw_icon(size: int) -> Image.Image:
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    r = int(size * 0.20)
    # Background rounded square.
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=r, fill=BLUE)
    # White "window" inside.
    m = int(size * 0.26)
    w = size - 2 * m
    d.rounded_rectangle([m, m, m + w, m + w], radius=int(size * 0.06), fill=WHITE)
    # Title bar of the window.
    bar_h = int(w * 0.22)
    d.rounded_rectangle([m, m, m + w, m + bar_h], radius=int(size * 0.06), fill=BLUE_DARK)
    d.rectangle([m, m + bar_h // 2, m + w, m + bar_h], fill=BLUE_DARK)
    # Two dots in the title bar.
    dot = max(2, int(size * 0.035))
    d.ellipse([m + dot * 2, m + bar_h // 2 - dot // 2,
               m + dot * 3, m + bar_h // 2 + dot // 2], fill=WHITE)
    # App square inside the window body.
    sq = int(w * 0.34)
    cx, cy = m + w // 2, m + bar_h + (w - bar_h) // 2
    d.rounded_rectangle([cx - sq // 2, cy - sq // 2, cx + sq // 2, cy + sq // 2],
                        radius=int(size * 0.03), fill=BLUE)
    # Shortcut arrow badge (bottom-right, overlapping the edge).
    badge_r = int(size * 0.20)
    bx, by = size - badge_r, size - badge_r
    d.ellipse([bx - badge_r, by - badge_r, bx + badge_r, by + badge_r],
              fill=WHITE, outline=BLUE, width=max(2, size // 64))
    # Arrow: simple diagonal arrow inside the badge.
    ar = badge_r // 2
    d.line([bx - ar, by + ar, bx + ar, by - ar], fill=BLUE_DARK, width=max(2, size // 32))
    d.line([bx + ar, by - ar, bx + ar // 3, by - ar], fill=BLUE_DARK, width=max(2, size // 32))
    d.line([bx + ar, by - ar, bx + ar, by - ar // 3], fill=BLUE_DARK, width=max(2, size // 32))
    return img


def save_ico(images, path: str) -> None:
    """Minimal ICO writer: PNG-compressed entries (Vista+ compatible)."""
    import io
    entries = []
    blob = b""
    for img in images:
        buf = io.BytesIO()
        img.save(buf, format="PNG")
        data = buf.getvalue()
        entries.append((img.width, img.height, len(blob), len(data)))
        blob += data
    header = struct.pack("<HHH", 0, 1, len(entries))
    dir_size = 16 * len(entries)
    out = bytearray(header)
    for w, h, off, size in entries:
        out += struct.pack("<BBBBHHII", w % 256, h % 256, 0, 0, 1, 32,
                           size, 6 + dir_size + off)
    out += blob
    with open(path, "wb") as f:
        f.write(bytes(out))


os.makedirs(OUT, exist_ok=True)

base = draw_icon(512)
base.save(f"{OUT}/icon.png")
draw_icon(256).save(f"{OUT}/128x128@2x.png")
draw_icon(128).save(f"{OUT}/128x128.png")
draw_icon(32).save(f"{OUT}/32x32.png")
save_ico([draw_icon(256), draw_icon(48), draw_icon(32), draw_icon(16)],
         f"{OUT}/icon.ico")
print("icons written")
