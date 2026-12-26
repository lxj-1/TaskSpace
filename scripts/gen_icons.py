"""Generate TaskSpace application icons (PNG / ICO / ICNS) without external deps."""
import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "src-tauri" / "icons"
ICONS.mkdir(parents=True, exist_ok=True)


def png_chunk(tag: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


def encode_png(width: int, height: int, rgba: bytes) -> bytes:
    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba[y * stride:(y + 1) * stride])

    def chunk(tag, data):
        return png_chunk(tag, data)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def dist_to_segment(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    length2 = vx * vx + vy * vy
    t = 0.0 if length2 == 0 else max(0.0, min(1.0, (wx * vx + wy * vy) / length2))
    cx, cy = ax + t * vx, ay + t * vy
    return math.hypot(px - cx, py - cy)


def sample(u, v):
    """Return (r,g,b,a) for normalized coordinate u,v in [0,1]."""
    # Rounded square background
    radius = 0.215
    margin = 0.06
    lo, hi = margin, 1.0 - margin
    cx = min(max(u, lo + radius), hi - radius)
    cy = min(max(v, lo + radius), hi - radius)
    d = math.hypot(u - cx, v - cy)
    if d > radius:
        return (0, 0, 0, 0)
    # Diagonal gradient indigo -> violet
    t = (u + v) / 2.0
    r = int(79 + (109 - 79) * t)
    g = int(70 + (76 - 70) * t)
    b = int(229 + (244 - 229) * t)

    # Checkmark
    thick = 0.052
    d1 = dist_to_segment(u, v, 0.29, 0.54, 0.44, 0.69)
    d2 = dist_to_segment(u, v, 0.44, 0.69, 0.72, 0.36)
    dist = min(d1, d2)
    if dist < thick + 0.012:
        edge = max(0.0, min(1.0, (thick + 0.012 - dist) / 0.024))
        a = int(255 * edge)
        if a > 0:
            return (255, 255, 255, a)
    return (r, g, b, 255)


def render(size: int, ss: int = 2) -> bytes:
    out = bytearray(size * size * 4)
    inv = 1.0 / (size * ss)
    for y in range(size):
        for x in range(size):
            ar = ag = ab = aa = 0.0
            for sy in range(ss):
                for sx in range(ss):
                    u = (x * ss + sx + 0.5) * inv
                    v = (y * ss + sy + 0.5) * inv
                    r, g, b, a = sample(u, v)
                    af = a / 255.0
                    ar += r * af
                    ag += g * af
                    ab += b * af
                    aa += af
            n = ss * ss
            idx = (y * size + x) * 4
            if aa <= 0:
                out[idx:idx + 4] = b"\x00\x00\x00\x00"
            else:
                out[idx] = int(round(ar / aa))
                out[idx + 1] = int(round(ag / aa))
                out[idx + 2] = int(round(ab / aa))
                out[idx + 3] = int(round(255 * aa / n))
    return bytes(out)


def main():
    sizes = {}
    for s in [16, 32, 48, 128, 256, 512]:
        rgba = render(s, ss=2 if s <= 256 else 2)
        sizes[s] = encode_png(s, s, rgba)

    (ICONS / "32x32.png").write_bytes(sizes[32])
    (ICONS / "128x128.png").write_bytes(sizes[128])
    (ICONS / "128x128@2x.png").write_bytes(sizes[256])
    (ICONS / "icon.png").write_bytes(sizes[512])

    # ICO with embedded PNG images
    ico_sizes = [16, 32, 48, 128, 256]
    header = struct.pack("<HHH", 0, 1, len(ico_sizes))
    entries = b""
    offset = 6 + 16 * len(ico_sizes)
    data = b""
    for s in ico_sizes:
        blob = sizes[s]
        w = 0 if s >= 256 else s
        entries += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
        data += blob
    (ICONS / "icon.ico").write_bytes(header + entries + data)

    # ICNS with PNG payloads (ic07=128, ic08=256, ic09=512)
    parts = b""
    for tag, s in [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512)]:
        blob = sizes[s]
        parts += tag + struct.pack(">I", len(blob) + 8) + blob
    (ICONS / "icon.icns").write_bytes(b"icns" + struct.pack(">I", len(parts) + 8) + parts)
    print("icons written:", sorted(p.name for p in ICONS.iterdir()))


if __name__ == "__main__":
    main()
