"""把 file-type-icons 的设计稿导出成 Windows 可用的多尺寸 .ico。

设计稿是 SVG（`generate.py` 生成），浏览器负责栅格化：
  · 512px 画布渲染 → LANCZOS 降采样，先超采样再缩小，边缘才干净
  · 纸边按输出尺寸反算：屏幕上恒定约 0.9px，否则 32px 下白纸在白底会消失
  · 16–24 用紧凑版：去掉图形与字标，纸面填极浅灰，色签向下延长
  · 等比放进正方形帧并居中（`fit_square`）：纸是 0.77 的竖长比例，`resize((size,size))`
    会把它硬拉成方块，等于把设计稿的宽高比原地抹掉
  · 所有帧写 RGBA PNG（Vista+ 支持；DIB 帧同样的图要 60 KB，PNG 只要 1/5）
  · 不做调色板量化：Pillow 的 FASTOCTREE 会把透明像素压成黑

输出：crates/rarkzip-shell/assets/file-icons/<ext>.ico
"""

from __future__ import annotations

import io
import struct
import subprocess
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import generate as g  # noqa: E402

HERE = Path(__file__).parent
ROOT = HERE.parent.parent
OUT = ROOT / "crates" / "rarkzip-shell" / "assets" / "file-icons"
CHROME = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")

CELL = 512
COLS = 6

# 扩展名 → (族色, 图形)。色签上的字就是扩展名本身，最多 4 个字符。
ICON_MAP: list[tuple[str, str, str]] = [
    # 主力归档
    ("zip", g.ZL, "zipper"),
    ("zipx", g.ZL, "zipper"),
    ("rar", g.RO, "book"),
    ("r00", g.RO, "book"),
    ("7z", g.VI, "arrows"),
    ("tar", g.SL, "stack"),
    # 镜像与分卷
    ("iso", g.IS, "disc"),
    ("img", g.IS, "disc"),
    ("isz", g.IS, "disc"),
    ("udf", g.IS, "disc"),
    ("bin", g.IS, "disc"),
    ("001", g.ZL, "slices"),
    ("i00", g.ZL, "slices"),
    # 单流压缩
    ("gz", g.TE, "into"),
    ("tgz", g.TE, "into"),
    ("bz", g.OC, "bars"),
    ("bz2", g.OC, "bars"),
    ("tbz", g.OC, "bars"),
    ("tbz2", g.OC, "bars"),
    ("xz", g.GR, "cross"),
    ("txz", g.GR, "cross"),
    ("lzma", g.GR, "cross"),
    ("tlz", g.GR, "cross"),
    ("lz", g.OC, "bars"),
    ("br", g.OC, "bars"),
    ("zst", g.CY, "bolt"),
    ("zstd", g.CY, "bolt"),
    ("lz4", g.CY, "bolt"),
    ("tzst", g.CY, "bolt"),
    ("uu", g.TE, "into"),
    ("uue", g.TE, "into"),
    ("xxe", g.TE, "into"),
    ("z", g.TE, "into"),
    # 兼容格式
    ("cab", g.NE, "box"),
    ("bh", g.NE, "box"),
    ("alz", g.NE, "box"),
    ("egg", g.NE, "box"),
    ("ace", g.NE, "box"),
    ("arc", g.NE, "box"),
    ("pma", g.NE, "box"),
    ("pea", g.NE, "box"),
    ("wim", g.NE, "discplate"),
    ("swm", g.NE, "discplate"),
    ("lzh", g.NE, "stack"),
    ("lha", g.NE, "stack"),
    ("zpaq", g.NE, "stack"),
    ("arj", g.NE, "stack"),
    # 软件包
    ("asar", g.NE, "app"),
    ("jar", g.ZL, "app"),
    ("war", g.ZL, "app"),
    ("apk", g.GR, "app"),
    ("ipa", g.IS, "app"),
    ("xpi", g.OC, "app"),
    ("deb", g.RO, "app"),
    # 加密容器
    ("aes", g.CH, "lock"),
    ("enc", g.CH, "lock"),
]

# 每档纸边宽度对应哪些输出尺寸：目标是屏幕上约 0.9px（0.9 × 128 / size）。
FULL_BUCKETS = ((1.4, (256, 128)), (2.2, (64, 48)), (3.6, (40, 32)))
SMALL_FRAMES = (16, 20, 24)


def icon_of(ext: str, color: str, glyph: str) -> dict:
    label = ext.upper()
    assert 1 <= len(label) <= 4, label
    return dict(slug=ext, label=label, color=color, glyph=glyph, name=f"{label} 归档")


def svg_page(icons: list[dict], compact: bool, paper: str, stroke_w: float) -> str:
    cells = []
    for icon in icons:
        body = g.compact(icon) if compact else g.body(icon)
        body = (
            body.replace('stroke-width="1.4"', f'stroke-width="{stroke_w}"')
            .replace('stroke="#CBD2DD"', 'stroke="#BFC9D8"')
            .replace('fill="#FFFFFF"', f'fill="{paper}"')
        )
        cells.append(
            f'<div class="c"><svg width="{CELL}" height="{CELL}" viewBox="0 0 128 128">'
            f"{body}</svg></div>"
        )
    return (
        '<!DOCTYPE html><html><head><meta charset="utf-8"><style>'
        "html,body{margin:0;padding:0;background:transparent}"
        f".g{{display:grid;grid-template-columns:repeat({COLS},{CELL}px);width:{COLS * CELL}px}}"
        f".c{{width:{CELL}px;height:{CELL}px;line-height:0}}"
        "svg{display:block}"
        "</style></head><body>"
        f'<div class="g">{"".join(cells)}</div>'
        "</body></html>"
    )


def shoot(html: str, name: str, rows: int) -> Image.Image:
    page = HERE / f"_{name}.html"
    page.write_text(html, encoding="utf-8")
    png = HERE / f"_{name}.png"
    png.unlink(missing_ok=True)
    subprocess.run(
        [
            str(CHROME),
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--default-background-color=00000000",
            "--force-device-scale-factor=1",
            f"--screenshot={png}",
            f"--window-size={COLS * CELL},{rows * CELL}",
            page.as_uri(),
        ],
        check=False,
        capture_output=True,
    )
    if not png.exists():
        raise SystemExit(f"截图失败：{png}")
    return Image.open(png).convert("RGBA")


def cell_at(sheet: Image.Image, index: int) -> Image.Image:
    """裁出一格并收紧到图形边界，保证不同扩展名的图标视觉大小一致。"""
    col, row = index % COLS, index // COLS
    box = (col * CELL, row * CELL, (col + 1) * CELL, (row + 1) * CELL)
    img = sheet.crop(box)
    bbox = img.getchannel("A").point(lambda v: 255 if v > 6 else 0).getbbox()
    return img.crop(bbox) if bbox else img


def fit_square(img: Image.Image, size: int) -> Image.Image:
    """等比例放进正方形帧并居中，四周留透明。

    不能直接 `resize((size, size))`：纸比正方形窄，硬拉会把 0.77 的宽高比
    拉成 1.0——资源管理器里看到的就还是“方块纸”。ICO 的每一帧都是正方形
    画布，比例只能靠透明边留出来。
    """
    scale = size / max(img.size)
    width = max(1, round(img.width * scale))
    height = max(1, round(img.height * scale))
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    canvas.paste(img.resize((width, height), Image.LANCZOS),
                 ((size - width) // 2, (size - height) // 2))
    return canvas


def png_bytes(img: Image.Image) -> bytes:
    """RGBA PNG。

    不要用 `quantize`：Pillow 的 FASTOCTREE 会把透明像素压成不透明黑，
    图标的圆角和折角外侧会变成四块黑三角。体积多几百 KB 也值得保真。
    """
    extrema = img.getchannel("A").getextrema()
    assert extrema[0] == 0 and extrema[1] == 255, f"alpha 通道异常：{extrema}"
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def write_ico(path: Path, frames: list[tuple[int, bytes]]) -> None:
    frames = sorted(frames, key=lambda item: item[0])
    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries = bytearray()
    for size, blob in frames:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    path.write_bytes(header + bytes(entries) + b"".join(blob for _, blob in frames))


def main() -> None:
    icons = [icon_of(*item) for item in ICON_MAP]
    rows = (len(icons) + COLS - 1) // COLS

    sheets = {}
    for stroke_w, _ in FULL_BUCKETS:
        sheets[stroke_w] = shoot(
            svg_page(icons, compact=False, paper="#FFFFFF", stroke_w=stroke_w),
            f"full{stroke_w}".replace(".", "_"),
            rows,
        )
    small_sheet = shoot(
        svg_page(icons, compact=True, paper="#EFF2F7", stroke_w=5),
        "small",
        rows,
    )

    OUT.mkdir(parents=True, exist_ok=True)
    for index, icon in enumerate(icons):
        frames: list[tuple[int, bytes]] = []
        for stroke_w, sizes in FULL_BUCKETS:
            cell = cell_at(sheets[stroke_w], index)
            for size in sizes:
                frames.append((size, png_bytes(fit_square(cell, size))))
        small = cell_at(small_sheet, index)
        for size in SMALL_FRAMES:
            frames.append((size, png_bytes(fit_square(small, size))))
        write_ico(OUT / f"{icon['slug']}.ico", frames)

    total = sum(p.stat().st_size for p in OUT.glob("*.ico"))
    # 截图中间件只是过程产物，别留在设计目录里。
    for junk in HERE.glob("_*.html"):
        junk.unlink(missing_ok=True)
    for junk in HERE.glob("_*.png"):
        junk.unlink(missing_ok=True)
    print(f"写出 {len(icons)} 个 .ico → {OUT}（合计 {total / 1024:.1f} KB）")


if __name__ == "__main__":
    main()
