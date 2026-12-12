"""Builds the NSIS installer bitmaps from the "Saut" icon.

    python app/src-tauri/installer/make_images.py

Writes app/src-tauri/icons/installer-sidebar.bmp (164x314, welcome and
finish pages) and installer-header.bmp (150x57, other pages): 24-bit BMP,
the only format NSIS accepts.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[3]
ICON = ROOT / "app/src-tauri/icons/icon.png"
OUT = ROOT / "app/src-tauri/icons"
NIGHT = (0x1B, 0x26, 0x56)
TEXT = (0xE6, 0xEA, 0xF5)
MUTED = (0x9A, 0xA6, 0xCC)
FONTS = Path("C:/Windows/Fonts")


def icon(size: int) -> Image.Image:
    return Image.open(ICON).convert("RGBA").resize((size, size), Image.LANCZOS)


def font(name: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS / name), size)


def centered(draw: ImageDraw.ImageDraw, y: int, text: str, f, fill, width: int) -> None:
    w = draw.textlength(text, font=f)
    draw.text(((width - w) / 2, y), text, font=f, fill=fill)


def sidebar() -> Image.Image:
    # Drawn at 4x, then reduced, for smooth edges.
    s = 4
    w, h = 164 * s, 314 * s
    img = Image.new("RGBA", (w, h), NIGHT + (255,))
    # On the night background the icon's own square disappears: only the
    # ship, its streaks and the destination remain.
    mark = icon(150 * s)
    img.alpha_composite(mark, ((w - mark.width) // 2, 40 * s))
    d = ImageDraw.Draw(img)
    centered(d, 200 * s, "SC Rich", font("segoeuib.ttf", 21 * s), TEXT, w)
    centered(d, 226 * s, "Presence", font("segoeuib.ttf", 21 * s), TEXT, w)
    centered(d, 262 * s, "Star Citizen", font("segoeui.ttf", 12 * s), MUTED, w)
    centered(d, 278 * s, "Discord Rich Presence", font("segoeui.ttf", 12 * s), MUTED, w)
    return img.resize((164, 314), Image.LANCZOS).convert("RGB")


def header() -> Image.Image:
    # The header of the installer pages is white: the full rounded icon.
    s = 4
    w, h = 150 * s, 57 * s
    img = Image.new("RGBA", (w, h), (255, 255, 255, 255))
    mark = icon(45 * s)
    img.alpha_composite(mark, (w - mark.width - 6 * s, (h - mark.height) // 2))
    return img.resize((150, 57), Image.LANCZOS).convert("RGB")


if __name__ == "__main__":
    sidebar().save(OUT / "installer-sidebar.bmp")
    header().save(OUT / "installer-header.bmp")
    print("ok")
