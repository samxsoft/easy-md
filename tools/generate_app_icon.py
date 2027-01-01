"""Generate Easy MD app icons: SVG, 512px anti-aliased PNG, and multi-size Windows ICO."""

from pathlib import Path
import math
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
PNG_OUT = ROOT / "crates" / "ui" / "assets" / "app-icon.png"
SVG_OUT = ROOT / "crates" / "ui" / "assets" / "app-icon.svg"
ICO_OUT = ROOT / "crates" / "app" / "assets" / "easy-md.ico"

SIZE = 512

SVG_TEMPLATE = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>
    <linearGradient id="bg" x1="0.12" y1="0.06" x2="0.88" y2="0.96">
      <stop offset="0%" stop-color="#1b3a6b"/>
      <stop offset="52%" stop-color="#102344"/>
      <stop offset="100%" stop-color="#081326"/>
    </linearGradient>
    <radialGradient id="glow" cx="0.24" cy="0.18" r="0.62">
      <stop offset="0%" stop-color="#60a5fa" stop-opacity="0.28"/>
      <stop offset="100%" stop-color="#60a5fa" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="paper" x1="0.15" y1="0.05" x2="0.85" y2="0.95">
      <stop offset="0%" stop-color="#ffffff"/>
      <stop offset="100%" stop-color="#e4eefb"/>
    </linearGradient>
    <linearGradient id="fold" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#93c5fd"/>
      <stop offset="100%" stop-color="#3b82f6"/>
    </linearGradient>
    <linearGradient id="mgrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#2563eb"/>
      <stop offset="100%" stop-color="#1d4ed8"/>
    </linearGradient>
    <linearGradient id="agrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#38bdf8"/>
      <stop offset="100%" stop-color="#0284c7"/>
    </linearGradient>
  </defs>
  <rect x="32" y="32" width="448" height="448" rx="104" fill="url(#bg)"/>
  <rect x="32" y="32" width="448" height="448" rx="104" fill="url(#glow)"/>
  <rect x="33.5" y="33.5" width="445" height="445" rx="102.5" fill="none" stroke="#93c5fd" stroke-opacity="0.25" stroke-width="3"/>
  <path d="M158 92 H304 L380 168 V398 Q380 424 354 424 H158 Q132 424 132 398 V118 Q132 92 158 92 Z" fill="#040a14" fill-opacity="0.34" transform="translate(0 12)"/>
  <path d="M158 92 H304 L380 168 V398 Q380 424 354 424 H158 Q132 424 132 398 V118 Q132 92 158 92 Z" fill="url(#paper)"/>
  <path d="M304 92 L380 168 H324 Q304 168 304 148 Z" fill="url(#fold)"/>
  <path d="M172 314 V222 L222 278 L272 222 V314" fill="none" stroke="url(#mgrad)" stroke-width="24" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M324 220 V308 M296 282 L324 314 L352 282" fill="none" stroke="url(#agrad)" stroke-width="24" stroke-linecap="round" stroke-linejoin="round"/>
  <line x1="172" y1="360" x2="314" y2="360" stroke="#64748b" stroke-opacity="0.48" stroke-width="12" stroke-linecap="round"/>
  <line x1="172" y1="388" x2="262" y2="388" stroke="#64748b" stroke-opacity="0.32" stroke-width="12" stroke-linecap="round"/>
</svg>
"""


def clamp(v: float, lo: float = 0.0, hi: float = 1.0) -> float:
    return lo if v < lo else hi if v > hi else v


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = clamp((x - edge0) / (edge1 - edge0))
    return t * t * (3.0 - 2.0 * t)


def sd_rounded_box(px: float, py: float, cx: float, cy: float, hx: float, hy: float, r: float) -> float:
    dx = abs(px - cx) - (hx - r)
    dy = abs(py - cy) - (hy - r)
    outside = math.hypot(max(dx, 0.0), max(dy, 0.0))
    inside = min(max(dx, dy), 0.0)
    return outside + inside - r


def sd_segment(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    denom = vx * vx + vy * vy
    t = clamp((wx * vx + wy * vy) / denom) if denom > 0.0 else 0.0
    return math.hypot(wx - vx * t, wy - vy * t)


def sd_paper(px: float, py: float, y_offset: float = 0.0) -> float:
    # Base rounded rect: x in [132, 380], y in [92, 424], r = 26
    base = sd_rounded_box(px, py - y_offset, 256.0, 258.0, 124.0, 166.0, 26.0)
    # Cut diagonal top-right corner: plane passing through (304, 92) and (380, 168)
    # Normal pointing out toward top-right is (1, -1) / sqrt(2)
    cut = ((px - 304.0) - ((py - y_offset) - 92.0)) * 0.7071067811865475
    return max(base, cut)


def over(dst: tuple[float, float, float, float], src: tuple[float, float, float, float]) -> tuple[float, float, float, float]:
    sr, sg, sb, sa = src
    if sa <= 0.0:
        return dst
    dr, dg, db, da = dst
    out_a = sa + da * (1.0 - sa)
    if out_a <= 1e-6:
        return (0.0, 0.0, 0.0, 0.0)
    inv = 1.0 - sa
    return (
        (sr * sa + dr * da * inv) / out_a,
        (sg * sa + dg * da * inv) / out_a,
        (sb * sa + db * da * inv) / out_a,
        out_a,
    )


def sample_pixel(x: float, y: float) -> tuple[float, float, float, float]:
    # 1. Squircle badge
    d_badge = sd_rounded_box(x, y, 256.0, 256.0, 224.0, 224.0, 104.0)
    a_badge = clamp(0.5 - d_badge)
    if a_badge <= 0.0:
        return (0.0, 0.0, 0.0, 0.0)

    t = clamp((x * 0.42 + y * 0.58 - 32.0) / 448.0)
    if t < 0.52:
        k = t / 0.52
        br = lerp(27.0, 16.0, k)
        bg = lerp(58.0, 35.0, k)
        bb = lerp(107.0, 68.0, k)
    else:
        k = (t - 0.52) / 0.48
        br = lerp(16.0, 8.0, k)
        bg = lerp(35.0, 19.0, k)
        bb = lerp(68.0, 38.0, k)

    # Subtle top-left radial sky glow
    g_dist = math.hypot((x - 135.0) / 280.0, (y - 110.0) / 280.0)
    g_alpha = (1.0 - smoothstep(0.0, 1.0, g_dist)) * 0.26
    col = (br, bg, bb, a_badge)
    if g_alpha > 0.0:
        col = over(col, (96.0, 165.0, 250.0, g_alpha * a_badge))

    # Crisp inner rim highlight
    rim = clamp(1.0 - abs(d_badge + 1.8) / 1.5) * 0.24 * a_badge
    if rim > 0.0:
        col = over(col, (147.0, 197.0, 253.0, rim))

    # 2. Soft drop shadow under document sheet
    d_shadow = sd_paper(x, y, y_offset=12.0)
    if d_shadow < 28.0:
        sh_alpha = (1.0 - smoothstep(-2.0, 26.0, d_shadow)) * 0.34 * a_badge
        col = over(col, (4.0, 10.0, 20.0, sh_alpha))

    # 3. Document paper
    d_paper = sd_paper(x, y)
    a_paper = clamp(0.5 - d_paper)
    if a_paper > 0.0:
        pt = clamp((x - 132.0) / 248.0 * 0.35 + (y - 92.0) / 332.0 * 0.65)
        pr = lerp(255.0, 228.0, pt)
        pg = lerp(255.0, 238.0, pt)
        pb = lerp(255.0, 251.0, pt)
        col = over(col, (pr, pg, pb, a_paper))

        # Subtle shadow cast below the folded corner
        if x >= 298.0 and y >= 164.0 and y <= 186.0:
            fold_sh = (1.0 - smoothstep(166.0, 184.0, y)) * smoothstep(298.0, 310.0, x) * 0.14 * a_paper
            col = over(col, (15.0, 35.0, 72.0, fold_sh))

        # 4. Folded corner flap: x >= 304, y <= 168, below the cut line, with bottom-left corner radius 18
        d_flap_box = sd_rounded_box(x, y, 342.0, 130.0, 38.0, 38.0, 18.0)
        # Keep inside paper & only the bottom-left rounded corner (top/right clipped by diagonal cut)
        d_flap = max(d_flap_box, d_paper)
        a_flap = clamp(0.5 - d_flap)
        if a_flap > 0.0:
            ft = clamp(((x - 304.0) + (y - 92.0)) / 120.0)
            fr = lerp(147.0, 59.0, ft)
            fg = lerp(197.0, 130.0, ft)
            fb = lerp(253.0, 246.0, ft)
            col = over(col, (fr, fg, fb, a_flap))

        # 5. Bold geometric "M" (left)
        m_dist = min(
            sd_segment(x, y, 172.0, 314.0, 172.0, 222.0),
            sd_segment(x, y, 172.0, 222.0, 222.0, 278.0),
            sd_segment(x, y, 222.0, 278.0, 272.0, 222.0),
            sd_segment(x, y, 272.0, 222.0, 272.0, 314.0),
        ) - 12.0
        a_m = clamp(0.5 - m_dist) * a_paper
        if a_m > 0.0:
            mt = clamp((y - 210.0) / 116.0)
            col = over(col, (lerp(37.0, 29.0, mt), lerp(99.0, 78.0, mt), lerp(235.0, 216.0, mt), a_m))

        # 6. Bold downward arrow "↓" (right)
        a_dist = min(
            sd_segment(x, y, 324.0, 220.0, 324.0, 308.0),
            sd_segment(x, y, 296.0, 282.0, 324.0, 314.0),
            sd_segment(x, y, 324.0, 314.0, 352.0, 282.0),
        ) - 12.0
        a_arrow = clamp(0.5 - a_dist) * a_paper
        if a_arrow > 0.0:
            at = clamp((y - 210.0) / 116.0)
            col = over(col, (lerp(56.0, 2.0, at), lerp(189.0, 132.0, at), lerp(248.0, 199.0, at), a_arrow))

        # 7. Subtle writing lines below emblem
        l1 = sd_segment(x, y, 172.0, 360.0, 314.0, 360.0) - 6.0
        a_l1 = clamp(0.5 - l1) * 0.48 * a_paper
        if a_l1 > 0.0:
            col = over(col, (100.0, 116.0, 139.0, a_l1))

        l2 = sd_segment(x, y, 172.0, 388.0, 262.0, 388.0) - 6.0
        a_l2 = clamp(0.5 - l2) * 0.32 * a_paper
        if a_l2 > 0.0:
            col = over(col, (100.0, 116.0, 139.0, a_l2))

    return col


def encode_png(pixels: bytes, size: int) -> bytes:
    raw = b"".join(b"\0" + pixels[y * size * 4:(y + 1) * size * 4] for y in range(size))

    def chunk(name: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def downsample_half(src: bytearray, size: int) -> tuple[bytearray, int]:
    half = size // 2
    dst = bytearray(half * half * 4)
    for y in range(half):
        for x in range(half):
            r = g = b = a = 0.0
            for dy in (0, 1):
                for dx in (0, 1):
                    idx = ((y * 2 + dy) * size + (x * 2 + dx)) * 4
                    pa = src[idx + 3] / 255.0
                    r += src[idx] * pa
                    g += src[idx + 1] * pa
                    b += src[idx + 2] * pa
                    a += pa
            out_idx = (y * half + x) * 4
            if a > 1e-6:
                dst[out_idx] = min(255, round(r / a))
                dst[out_idx + 1] = min(255, round(g / a))
                dst[out_idx + 2] = min(255, round(b / a))
                dst[out_idx + 3] = min(255, round((a / 4.0) * 255.0))
    return dst, half


def downsample_to(src: bytearray, src_size: int, target: int) -> bytearray:
    dst = bytearray(target * target * 4)
    scale = src_size / target
    for y in range(target):
        y0 = int(y * scale)
        y1 = max(y0 + 1, int((y + 1) * scale))
        for x in range(target):
            x0 = int(x * scale)
            x1 = max(x0 + 1, int((x + 1) * scale))
            r = g = b = a = 0.0
            count = 0
            for sy in range(y0, min(y1, src_size)):
                for sx in range(x0, min(x1, src_size)):
                    idx = (sy * src_size + sx) * 4
                    pa = src[idx + 3] / 255.0
                    r += src[idx] * pa
                    g += src[idx + 1] * pa
                    b += src[idx + 2] * pa
                    a += pa
                    count += 1
            out_idx = (y * target + x) * 4
            if a > 1e-6 and count > 0:
                dst[out_idx] = min(255, round(r / a))
                dst[out_idx + 1] = min(255, round(g / a))
                dst[out_idx + 2] = min(255, round(b / a))
                dst[out_idx + 3] = min(255, round((a / count) * 255.0))
    return dst


def write_ico(frames: list[tuple[int, bytes]]) -> None:
    ICO_OUT.parent.mkdir(parents=True, exist_ok=True)
    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries = bytearray()
    payload = bytearray()
    for dim, png_bytes in frames:
        bdim = 0 if dim >= 256 else dim
        entries += struct.pack("<BBBBHHII", bdim, bdim, 0, 0, 1, 32, len(png_bytes), offset)
        payload += png_bytes
        offset += len(png_bytes)
    ICO_OUT.write_bytes(header + bytes(entries) + bytes(payload))


def main() -> None:
    pixels = bytearray(SIZE * SIZE * 4)
    for y in range(SIZE):
        for x in range(SIZE):
            r, g, b, a = sample_pixel(x + 0.5, y + 0.5)
            i = (y * SIZE + x) * 4
            pixels[i] = min(255, max(0, round(r)))
            pixels[i + 1] = min(255, max(0, round(g)))
            pixels[i + 2] = min(255, max(0, round(b)))
            pixels[i + 3] = min(255, max(0, round(a * 255.0)))

    PNG_OUT.parent.mkdir(parents=True, exist_ok=True)
    PNG_OUT.write_bytes(encode_png(bytes(pixels), SIZE))
    SVG_OUT.write_text(SVG_TEMPLATE, encoding="utf-8")

    p256, _ = downsample_half(pixels, SIZE)
    p128, _ = downsample_half(p256, 256)
    p64, _ = downsample_half(p128, 128)
    p48 = downsample_to(p256, 256, 48)
    p32, _ = downsample_half(p64, 64)
    p16, _ = downsample_half(p32, 32)
    frames = [
        (16, encode_png(bytes(p16), 16)),
        (32, encode_png(bytes(p32), 32)),
        (48, encode_png(bytes(p48), 48)),
        (64, encode_png(bytes(p64), 64)),
        (128, encode_png(bytes(p128), 128)),
        (256, encode_png(bytes(p256), 256)),
    ]
    write_ico(frames)
    print(f"Generated {PNG_OUT}, {SVG_OUT}, and {ICO_OUT}")


if __name__ == "__main__":
    main()
