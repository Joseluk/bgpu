"""Draws SVG images in the style of the page: black, red ink that runs at the edges, and bars of dithered blood.

An SVG image cannot load anything, so the fonts and the dithered bars are inside it. `site/bars.js` fills the bars of the
page in the same way.
"""
import base64
import html
import math
import pathlib
import re
import struct
import zlib

FONTS = pathlib.Path(__file__).resolve().parent.parent / "site/fonts"
FACES = {"text": "openmono-kinky-400", "bold": "openmono-brand-500", "stamp": "openmono-brand-700", "head": "openmono-cond-500"}
# How wide a character is, for a size of 1.
ADVANCE = {"text": 0.6, "bold": 0.6, "stamp": 0.6, "head": 0.525}
BLACK, WHITE, GREY, DIM = "#0c0c0c", "#f2f2f2", "#8a8a8a", "#7c7c7c"
RED = "#dc1f3a"
# Small text needs more light than an area does.
RED_TEXT = "#e8324c"


def png(width, height, depth, color, rows, palette=b"", alpha=b""):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, depth, color, 0, 0, 0))
    out += (chunk(b"PLTE", palette) if palette else b"") + (chunk(b"tRNS", alpha) if alpha else b"")
    return out + chunk(b"IDAT", zlib.compress(b"".join(b"\0" + r for r in rows), 9)) + chunk(b"IEND", b"")


def uri(kind, data):
    return f"data:{kind};base64,{base64.b64encode(data).decode()}"


def lattice(x, y, seed):
    h = (x * 374761393 + y * 668265263 + seed * 2246822519) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFF) / 65535


def noise(x, y, seed):
    """From 0 to 1, smooth."""
    i, j = math.floor(x), math.floor(y)
    u, v = x - i, y - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    top = lattice(i, j, seed) * (1 - u) + lattice(i + 1, j, seed) * u
    bottom = lattice(i, j + 1, seed) * (1 - u) + lattice(i + 1, j + 1, seed) * u
    return top * (1 - v) + bottom * v


def clamp(x):
    return min(1.0, max(0.0, x))


def threshold(x, y):
    """Interleaved gradient noise (Jimenez, 2014): how much ink it takes to print a cell. It leans to the right."""
    return 52.9829189 * ((0.06711056 * x + 0.00583715 * y) % 1) % 1


def layered(x, y, seed):
    return 0.55 * noise(x, y, seed) + 0.30 * noise(x * 2.1 + 9, y * 2.1, seed + 1) + 0.15 * noise(x * 4.3, y * 4.3 + 5, seed + 2)


def density(x, y, seed):
    """How much ink a cell of a bar gets: two waves, each bent by noise, that thicken where they meet."""
    u, v = x / 29 + seed * 3.7, y / 13.5 + seed * 1.9
    across = math.sin(u * 2.1 + layered(u, v, seed) * 3.7)
    down = math.sin(v * 2.8 + layered(u * 1.2, v * 1.2, seed + 4) * 3.1)
    return 0.44 + 0.62 * (0.5 + 0.5 * across * down) ** 1.3


def blood(width, height, seed):
    """A picture of `width` by `height` cells, each red or nothing."""
    rows = []
    for y in range(height):
        row = bytearray((width + 7) // 8)
        for x in range(width):
            # The end of a bar is wetter.
            if density(x, y, seed) + 0.28 * clamp((x / width - 0.7) / 0.3) > threshold(x, y):
                row[x >> 3] |= 0x80 >> (x & 7)
        rows.append(bytes(row))
    red = bytes.fromhex(RED[1:])
    return uri("image/png", png(width, height, 1, 3, rows, b"\0\0\0" + red, b"\0"))


def smoke(width, height):
    """Dark blood that runs down the right side, small: whoever shows it makes it larger and blurs it."""
    rows = []
    for j in range(height):
        row = bytearray()
        for i in range(width):
            x, y = i / width, j / height
            bend = (noise(x * 3, y * 3, 11) - 0.5) * 0.30
            stream = noise((x + bend) * 6.5, y * 1.5, 5) * 0.7 + noise((x + bend) * 13, y * 3.2, 6) * 0.3
            where = clamp((x - 0.42) * 2.6) * clamp((1.12 - x) * 5) * (1 - 0.35 * y)
            drop = clamp(1 - math.hypot((x - 0.86) * 5.2, (y + 0.03) * 4.4)) ** 1.3
            v = clamp(clamp((stream - 0.46) * 3.2) * where * 0.42 + drop * 1.15)
            row += bytes(round(a + (b - a) * v) for a, b in zip((12, 12, 12), (92, 10, 26)))
        rows.append(bytes(row))
    return uri("image/png", png(width, height, 8, 2, rows))


class Image:
    def __init__(self, width, height, title, with_smoke=False):
        self.width, self.height, self.title, self.body, self.used, self.inks = width, height, title, [], set(), {}
        if with_smoke:
            self.body.append(
                '<filter id="soft" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="11"/></filter>'
                f'<image x="-50" y="-50" width="{width + 100}" height="{height + 100}" preserveAspectRatio="none" filter="url(#soft)" href="{smoke(170, 96)}"/>'
            )

    def text(self, x, y, text, size, fill=WHITE, face="text", end=False):
        """Writes from x, or up to it. Answers where it ends."""
        self.used.add(face)
        width = len(text) * ADVANCE[face] * size
        anchor = ' text-anchor="end"' if end else ""
        self.body.append(f'<text class="{face}" x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}"{anchor} xml:space="preserve">{html.escape(text, quote=False)}</text>')
        return x if end else x + width

    def stamp(self, x, y, text, size):
        """Black capitals on red ink. `y` is the line that the text around it is on."""
        self.used.add("stamp")
        track, pad = 0.04 * size, 0.33 * size
        width = len(text) * (0.6 * size + track) - track + 2 * pad
        ink = f"ink{len(self.inks) % 4}-{size}"
        self.inks[len(self.inks)] = ink
        k = 15 / size
        seed = 7 + 12 * ((len(self.inks) - 1) % 4)
        self.body.append(
            f'<filter id="{ink}" x="-6%" y="-20%" width="112%" height="140%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="{0.055 * k:.4f} {0.085 * k:.4f}" numOctaves="2" seed="{seed}"/>'
            f'<feDisplacementMap in="SourceGraphic" scale="{3.4 / k:.2f}" xChannelSelector="R" yChannelSelector="G"/></filter>'
            f'<rect x="{x:.1f}" y="{y - 0.99 * size:.1f}" width="{width:.1f}" height="{1.36 * size:.1f}" rx="{2 / k:.1f}" fill="{RED}" filter="url(#{ink})"/>'
            f'<text class="stamp" x="{x + pad:.1f}" y="{y:.1f}" font-size="{size}" letter-spacing="{track:.2f}" fill="#0a0a0a" xml:space="preserve">{html.escape(text.upper(), quote=False)}</text>'
        )
        return x + width

    def line(self, x, y, parts, size):
        """Text and stamps one after another: a stamp is a list of one string."""
        for part in parts:
            if isinstance(part, list):
                x = self.stamp(x, y, part[0], size)
            else:
                part, fill = part if isinstance(part, tuple) else (part, WHITE)
                x = self.text(x, y, part, size, fill)

    def bar(self, x, y, width, height, ours, seed, cell):
        """`ours`, from 0 to 1, of an empty track."""
        full = round(width * ours / cell) * cell
        step = cell * 4
        self.body.append(
            f'<pattern id="void{seed}" width="{step}" height="{step}" patternUnits="userSpaceOnUse" patternTransform="translate({x} {y})">'
            f'<path d="M-1 1 1 -1M0 {step} {step} 0M{step - 1} {step + 1} {step + 1} {step - 1}" stroke="#343434" stroke-width="{cell * 0.55:.2f}"/></pattern>'
            f'<rect x="{x + 0.5}" y="{y + 0.5}" width="{width - 1}" height="{height - 1}" fill="url(#void{seed})" stroke="#343434"/>'
            f'<rect x="{x}" y="{y}" width="{full}" height="{height}" fill="{BLACK}"/>'
            f'<image x="{x}" y="{y}" width="{full}" height="{height}" preserveAspectRatio="none" style="image-rendering:pixelated" href="{blood(round(full / cell), round(height / cell), seed)}"/>'
        )

    def picture(self, x, y, height, path):
        """Another SVG image, as it is."""
        text = path.read_text(encoding="utf-8")
        box = [float(v) for v in re.search(r'viewBox="([^"]*)"', text)[1].split()]
        width = height * box[2] / box[3]
        inner = re.search(r"<svg[^>]*>(.*)</svg>", text, re.S)[1].replace(re.search(r"<title>.*?</title>", text)[0], "")
        self.body.append(f'<svg x="{x}" y="{y}" width="{width:.1f}" height="{height}" viewBox="{" ".join(map(str, box))}">{inner}</svg>')
        return x + width

    def svg(self):
        faces = "".join(f'@font-face{{font-family:{f};src:url({uri("font/woff2", (FONTS / (FACES[f] + ".woff2")).read_bytes())})}}.{f}{{font-family:{f},ui-monospace,Menlo,Consolas,monospace}}' for f in sorted(self.used))
        grain = (
            '<filter id="grain" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="0.8" numOctaves="2" seed="4"/>'
            '<feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0.05 0 0 0 -0.0195"/></filter><rect width="100%" height="100%" filter="url(#grain)"/>'
        )
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.width}" height="{self.height}" viewBox="0 0 {self.width} {self.height}" role="img"><title>{html.escape(self.title)}</title>'
            f'<style>{faces}</style><rect width="100%" height="100%" fill="{BLACK}"/>' + "\n".join(self.body) + grain + "</svg>\n"
        )
