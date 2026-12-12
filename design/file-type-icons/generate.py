"""RarkZip 文件类型图标生成器。

单一数据源：改这里的几何、图形或色板，重新运行即可产出
  - svg/<slug>.svg      标准版（>=28px）
  - svg/<slug>-sm.svg   紧凑版（<=24px）
  - ../file-type-icons.html  设计规范页

结构：白纸（+折角）→ 顶部色签（族色 + 白字扩展名）→ 下半区主体图形（同族色）。
全部为实色填充：无渐变、无投影、无高光。

运行：python design/file-type-icons/generate.py
"""

from __future__ import annotations

import json
import pathlib

HERE = pathlib.Path(__file__).parent
OUT_SVG = HERE / "svg"
OUT_HTML = HERE.parent / "file-type-icons.html"

# ---------------------------------------------------------------- 纸张（128 网格）

# 92 x 120，圆角 8，右上折角 26。整套图标唯一的轮廓。
# 宽高比 0.77——比“近正方形”的文档窄一档，和 7-Zip 一类归档图标同形，
# 在文件列表的一列里读起来是“纸”，不是“卡片”。改这里，全部图标一起变。
PAGE_X, PAGE_Y = 18.0, 4.0
PAGE_W, PAGE_H = 92.0, 120.0
PAGE_R, FOLD_SIZE = 8.0, 26.0
PAGE_RIGHT = PAGE_X + PAGE_W
PAGE_BOTTOM = PAGE_Y + PAGE_H
FOLD_X = PAGE_RIGHT - FOLD_SIZE
_K = PAGE_R * 0.55  # 圆角的贝塞尔控制点偏移

PAGE = (
    f"M{PAGE_X + PAGE_R:g} {PAGE_Y:g}H{FOLD_X:g}L{PAGE_RIGHT:g} {PAGE_Y + FOLD_SIZE:g}"
    f"V{PAGE_BOTTOM - PAGE_R:g}"
    f"C{PAGE_RIGHT:g} {PAGE_BOTTOM - _K:g} {PAGE_RIGHT - _K:g} {PAGE_BOTTOM:g} {PAGE_RIGHT - PAGE_R:g} {PAGE_BOTTOM:g}"
    f"H{PAGE_X + PAGE_R:g}"
    f"C{PAGE_X + _K:g} {PAGE_BOTTOM:g} {PAGE_X:g} {PAGE_BOTTOM - _K:g} {PAGE_X:g} {PAGE_BOTTOM - PAGE_R:g}"
    f"V{PAGE_Y + PAGE_R:g}"
    f"C{PAGE_X:g} {PAGE_Y + _K:g} {PAGE_X + _K:g} {PAGE_Y:g} {PAGE_X + PAGE_R:g} {PAGE_Y:g}Z"
)
FOLD = f"M{FOLD_X:g} {PAGE_Y:g}L{PAGE_RIGHT:g} {PAGE_Y + FOLD_SIZE:g}H{FOLD_X:g}Z"

# 色签：悬在纸面左上的一条标签，右端收成一段小弧，像“贴上去的一枚签”。
# 扩展名写在里面——文件列表里第一眼就落在纸顶，而不是纸底。
# 纸窄了以后，右端的弧只能收到 R10：R14 的大弧会在字的高度上吃掉 10 个单位，
# 四个字符的字标就会贴着弧边。
TAG_TOP, TAG_BOTTOM = 30.0, 52.0
TAG_GAP = 6.0                      # 色签右端与折角之间留的空气
TAG_RIGHT = FOLD_X - TAG_GAP
TAG_CENTER_Y = (TAG_TOP + TAG_BOTTOM) / 2
TAG_TEXT_X = (PAGE_X + TAG_RIGHT) / 2
TAG = (f"M{PAGE_X:g} {TAG_TOP:g}H{TAG_RIGHT:g}V42"
       f"A10 10 0 0 1 {TAG_RIGHT - 10:g} 52H{PAGE_X:g}Z")
# 紧凑版：色签向下延长到 64，顶部位置不变——小尺寸下要更大的颜色面积。
TAG_SM = (f"M{PAGE_X:g} {TAG_TOP:g}H{TAG_RIGHT:g}V44"
          f"A20 20 0 0 1 {TAG_RIGHT - 20:g} 64H{PAGE_X:g}Z")

PAPER_STROKE = "#CBD2DD"
FOLD_FILL = "#E9EDF3"
GLYPH_FILL = "#C2C9D4"   # 图形词表的基色；真实图标里换成族色

FONT_SIZE = {1: 24, 2: 20, 3: 18, 4: 16}
TRACKING = 0.01  # em
FONT_STACK = "'Segoe UI Variable Display','Segoe UI','Microsoft YaHei UI',sans-serif"

# ---------------------------------------------------------------- 主体图形词表

def _rect(x, y, w, h, r, fill="G"):
    f = GLYPH_FILL if fill == "G" else fill
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{f}"/>'


def _circle(cx, cy, r, fill="G"):
    f = GLYPH_FILL if fill == "G" else fill
    return f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{f}"/>'


def _path(d, stroke_w=0, fill="none", stroke="G"):
    s = GLYPH_FILL if stroke == "G" else stroke
    if stroke_w:
        return (f'<path d="{d}" fill="{fill}" stroke="{s}" stroke-width="{stroke_w}" '
                f'stroke-linecap="round" stroke-linejoin="round"/>')
    f = GLYPH_FILL if fill == "G" else fill
    return f'<path d="{d}" fill="{f}"/>'


def g_zipper():
    """拉链：交错齿 + 拉头。ZIP 的本义。"""
    out = [_rect(61, 18, 6, 34, 3)]
    for i in range(5):
        y = 20 + i * 7
        out.append(_rect(52, y, 12, 5, 2.5))
        out.append(_rect(64, y + 3.5, 12, 5, 2.5))
    out.append(_rect(52, 55, 24, 16, 8))
    out.append(_rect(58, 59, 12, 8, 4, "#FFFFFF"))
    out.append(_rect(61.5, 71, 5, 7, 2.5))
    return "".join(out)


def g_arrows():
    """两条相向的粗箭头：压缩。"""
    return (_path("M40 24L56 46L40 68", 9.5) + _path("M88 24L72 46L88 68", 9.5))


def g_book():
    """一本书：RAR 的既有形象。"""
    out = [_rect(34, 18, 60, 52, 8), _rect(50, 18, 4.5, 52, 0, "#FFFFFF")]
    for y in (30, 40, 50):
        out.append(_rect(60, y, 24, 4.5, 2.25, "#FFFFFF"))
    return "".join(out)


def g_stack():
    """三层纸堆：一摞文件，就是归档。"""
    return (_rect(40, 20, 48, 13, 5) + _rect(34, 36, 60, 13, 5) + _rect(28, 52, 72, 13, 5))


def g_disc():
    """光盘：圆盘 + 中心孔。"""
    return _circle(64, 44, 24) + _circle(64, 44, 8.5, "#FFFFFF")


def g_slices():
    """三片并列：分卷。"""
    return (_rect(32, 22, 16, 46, 6) + _rect(56, 22, 16, 46, 6) + _rect(80, 22, 16, 46, 6))


def g_into():
    """向下箭头落入托盘：压进去。"""
    return (_rect(59, 16, 10, 20, 5) + _path("M44 36L64 58L84 36", 11) + _rect(40, 64, 48, 8, 4))


def g_bars():
    """两条被压扁的横带。"""
    return _rect(34, 26, 60, 15, 7.5) + _rect(34, 47, 60, 15, 7.5)


def g_cross():
    """交叉双杠。"""
    return ('<g transform="rotate(45 64 44)">' + _rect(38, 37, 52, 14, 7) + "</g>"
            '<g transform="rotate(-45 64 44)">' + _rect(38, 37, 52, 14, 7) + "</g>")


def g_bolt():
    """闪电：zstd 主打快。"""
    return _path("M70 16L46 50H61L54 74L82 40H66Z", 0, "G")


def g_box():
    """归档盒：盖 + 箱体 + 抽手槽。"""
    return (_rect(30, 24, 68, 13, 5) + _rect(38, 40, 52, 33, 7)
            + _rect(55, 49, 18, 7, 3.5, "#FFFFFF"))


def g_discplate():
    """一张盘压着一摞层：映像。"""
    return (_circle(64, 30, 18) + _circle(64, 30, 6, "#FFFFFF")
            + _rect(36, 54, 56, 10, 5) + _rect(42, 66, 44, 10, 5))


def g_app():
    """圆角方块 + 运行箭头：应用包。"""
    return _rect(34, 18, 60, 52, 13) + _path("M54 30L74 44L54 58", 10, "none", "#FFFFFF")


def g_lock():
    """锁：加密容器。"""
    return (_path("M50 44V34A14 14 0 0 1 78 34V44", 8)
            + _rect(40, 44, 48, 30, 7)
            + _circle(64, 56, 4.5, "#FFFFFF")
            + _rect(61.5, 56, 5, 8, 2.5, "#FFFFFF"))


GLYPHS = {
    "zipper": g_zipper, "arrows": g_arrows, "book": g_book, "stack": g_stack,
    "disc": g_disc, "slices": g_slices, "into": g_into, "bars": g_bars,
    "cross": g_cross, "bolt": g_bolt, "box": g_box, "discplate": g_discplate,
    "app": g_app, "lock": g_lock,
}
GLYPH_NAME = {
    "zipper": "拉链", "arrows": "压缩箭头", "book": "书", "stack": "纸堆",
    "disc": "光盘", "slices": "分卷", "into": "压入", "bars": "压条",
    "cross": "交叉", "bolt": "闪电", "box": "归档盒", "discplate": "盘堆",
    "app": "应用块", "lock": "锁",
}
GLYPH_GROUP = {
    "拉链": "容器标识", "书": "容器标识", "纸堆": "容器标识", "归档盒": "容器标识",
    "光盘": "容器标识", "盘堆": "容器标识", "分卷": "容器标识", "应用块": "容器标识",
    "压缩箭头": "压缩动作", "压入": "压缩动作", "压条": "压缩动作",
    "交叉": "压缩动作", "闪电": "压缩动作",
    "锁": "功能",
}

# ---------------------------------------------------------------- 色板

ZL = "#2F6FED"  # 蓝：产品强调色，主力格式
VI = "#5B3FD4"  # 紫：7z
RO = "#C63B58"  # 玫瑰：rar
SL = "#5A6573"  # 石板：tar
IS = "#3E4756"  # 深岩：iso
TE = "#0C7C72"  # 青绿：gz
OC = "#A66A0F"  # 赭：bz2
GR = "#2E7D4F"  # 绿：xz
CY = "#0E6E8E"  # 蓝青：zst
NE = "#6B7280"  # 中性灰：兼容格式
CH = "#23262B"  # 近黑：加密容器

# ---------------------------------------------------------------- 图标表

ICONS = [
    dict(slug="zip", label="ZIP", color=ZL, family="主力归档", glyph="zipper",
         name="ZIP 压缩包", exts=[".zip", ".zipx", "SFX"],
         note="产品原生格式。拉链是“zip”的本义，也是唯一一个用拉链的。"),
    dict(slug="7z", label="7Z", color=VI, family="主力归档", glyph="arrows",
         name="7Z 归档", exts=[".7z"],
         note="高压比主力，用相向箭头表示“压”。紫比蓝冷一档，同排不打架。"),
    dict(slug="rar", label="RAR", color=RO, family="主力归档", glyph="book",
         name="RAR 归档", exts=[".rar", ".r00"],
         note="只读格式。书的形象接住 WinRAR 的既有认知，玫瑰色同理。"),
    dict(slug="tar", label="TAR", color=SL, family="通用容器", glyph="stack",
         name="TAR 归档", exts=[".tar"],
         note="一摞文件捆在一起，就是 TAR。中性石板色，不抢注意力。"),
    dict(slug="iso", label="ISO", color=IS, family="通用容器", glyph="disc",
         name="ISO 光盘映像", exts=[".iso"],
         note="整盘映像用光盘。最深的一档，和大宗归档区分开。"),
    dict(slug="001", label="001", color=ZL, family="通用容器", glyph="slices",
         name="分卷包", exts=[".001", ".002", ".part1"],
         note="三片并列 = 一份文件被切开。共用 ZIP 蓝，靠字标说清是哪一段。"),
    dict(slug="gz", label="GZ", color=TE, family="单流压缩", glyph="into",
         name="GZip 压缩流", exts=[".gz", ".tgz", ".tar.gz"],
         note="压入托盘：单流压缩只做“压进去”一件事。"),
    dict(slug="bz2", label="BZ2", color=OC, family="单流压缩", glyph="bars",
         name="BZip2 压缩流", exts=[".bz2", ".tbz2", ".tar.bz2"],
         note="两条被压扁的横带。琥珀色是四档单流里唯一的暖色。"),
    dict(slug="xz", label="XZ", color=GR, family="单流压缩", glyph="cross",
         name="XZ 压缩流", exts=[".xz", ".txz", ".tar.xz"],
         note="交叉双杠取 X，和四档单流的其他三枚不重叠。"),
    dict(slug="zst", label="ZST", color=CY, family="单流压缩", glyph="bolt",
         name="Zstandard 压缩流", exts=[".zst", ".tzst", ".tar.zst"],
         note="闪电取 zstd 的“快”，是这个家族里唯一不对齐的图形。"),
    dict(slug="cab", label="CAB", color=NE, family="兼容格式", glyph="box",
         name="CAB 安装包", exts=[".cab"],
         note="归档盒。微软安装包，浏览与解压依赖 7-Zip / NanaZip。"),
    dict(slug="wim", label="WIM", color=NE, family="兼容格式", glyph="discplate",
         name="WIM 映像", exts=[".wim", ".swm"],
         note="一张盘压着一摞层 = 多卷映像，可按卷提取。"),
    dict(slug="lzh", label="LZH", color=NE, family="兼容格式", glyph="stack",
         name="LZH 归档", exts=[".lzh", ".lha"],
         note="日系老归档，和 TAR 共用纸堆：都是“一摞文件”。"),
    dict(slug="zpaq", label="ZPAQ", color=NE, family="兼容格式", glyph="stack",
         name="ZPAQ 归档", exts=[".zpaq"],
         note="实验性高压缩比归档，只做读取。"),
    dict(slug="arj", label="ARJ", color=NE, family="兼容格式", glyph="stack",
         name="ARJ 归档", exts=[".arj"],
         note="DOS 时代归档，只做读取。"),
    dict(slug="asar", label="ASAR", color=NE, family="兼容格式", glyph="app",
         name="ASAR 包", exts=[".asar"],
         note="应用块。Electron 应用包；四个字符，字标自动降一档。"),
    dict(slug="enc", label="ENC", color=CH, family="加密容器", glyph="lock",
         name="RarkZip 加密容器", exts=[".enc"],
         note="锁。近黑不参与色相环：它属于功能，不属于格式族。"),
]

FAM_NOTE = {
    "主力归档": "RarkZip 原生读写，在文件列表里排第一顺位",
    "通用容器": "整包归档；分卷碎片共用主格式色",
    "单流压缩": "只压一个文件；同一族用四种不同图形",
    "兼容格式": "需系统安装 7-Zip 或 NanaZip；统一降为中性灰",
    "加密容器": "RarkZip 自有容器 v4，向下兼容 v2 / v3",
}

# ---------------------------------------------------------------- SVG 片段


def glyph(icon: dict) -> str:
    """主体图形：词表里的形状，换成族色——和色签同色，图形与名字互相印证。"""
    return GLYPHS[icon["glyph"]]().replace(GLYPH_FILL, icon["color"])


def _text(label: str) -> str:
    fs = FONT_SIZE[len(label)]
    baseline = TAG_CENTER_Y + fs * 0.35
    return (
        f'<text x="{TAG_TEXT_X}" y="{baseline:.1f}" text-anchor="middle" '
        f'font-family="{FONT_STACK}" font-size="{fs}" font-weight="700" '
        f'letter-spacing="{fs * TRACKING:.2f}" fill="#FFFFFF">{label}</text>'
    )


def body(icon: dict) -> str:
    """标准版：白纸 + 折角 + 主体图形 + 顶部色签 + 字标。"""
    out = [
        f'  <path d="{PAGE}" fill="#FFFFFF"/>',
        f'  <path d="{PAGE}" fill="none" stroke="{PAPER_STROKE}" stroke-width="1.4"/>',
        f'  <path d="{FOLD}" fill="{FOLD_FILL}"/>',
        f'  <g transform="translate(64,88) scale(0.86) translate(-64,-45)">{glyph(icon)}</g>',
        f'  <path d="{TAG}" fill="{icon["color"]}"/>',
        "  " + _text(icon["label"]),
    ]
    return "\n".join(out)


def compact(icon: dict) -> str:
    """紧凑版：保留白纸与色签（向下延长），去掉主体图形和字标。"""
    return "\n".join([
        f'  <path d="{PAGE}" fill="#FFFFFF"/>',
        f'  <path d="{PAGE}" fill="none" stroke="{PAPER_STROKE}" stroke-width="1.4"/>',
        f'  <path d="{FOLD}" fill="{FOLD_FILL}"/>',
        f'  <path d="{TAG_SM}" fill="{icon["color"]}"/>',
    ])


def standalone(icon: dict, inner: str) -> str:
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" '
        'width="128" height="128" role="img">\n'
        f"  <title>{icon['name']}</title>\n{inner}\n</svg>\n"
    )


def symbol(icon: dict) -> str:
    return (
        f'  <symbol id="ft-{icon["slug"]}" viewBox="0 0 128 128">\n{body(icon)}\n  </symbol>\n'
        f'  <symbol id="ft-{icon["slug"]}-sm" viewBox="0 0 128 128">\n{compact(icon)}\n  </symbol>\n'
        f'  <symbol id="gl-{icon["slug"]}" viewBox="0 0 128 128">\n  {glyph(icon)}\n  </symbol>'
    )


def build_svg() -> None:
    OUT_SVG.mkdir(parents=True, exist_ok=True)
    for icon in ICONS:
        (OUT_SVG / f"{icon['slug']}.svg").write_text(
            standalone(icon, body(icon)), encoding="utf-8")
        (OUT_SVG / f"{icon['slug']}-sm.svg").write_text(
            standalone(icon, compact(icon)), encoding="utf-8")


def build_html() -> None:
    template = (HERE / "template.html").read_text(encoding="utf-8")
    symbols = "\n".join(symbol(i) for i in ICONS)
    data = [
        {k: i[k] for k in ("slug", "label", "color", "family", "name", "exts", "note", "glyph")}
        for i in ICONS
    ]
    families = []
    for i in ICONS:
        if i["family"] not in families:
            families.append(i["family"])
    glyphs = []
    for i in ICONS:
        name = GLYPH_NAME[i["glyph"]]
        if name not in [g["name"] for g in glyphs]:
            glyphs.append(dict(name=name, slug=i["slug"], group=GLYPH_GROUP[name],
                               users=[j["label"] for j in ICONS if j["glyph"] == i["glyph"]]))
    html = (
        template.replace("<!--SYMBOLS-->", symbols)
        .replace("/*ICONS*/[]", json.dumps(data, ensure_ascii=False, indent=2))
        .replace("/*FAMILIES*/[]", json.dumps(families, ensure_ascii=False))
        .replace("/*FAMNOTES*/{}", json.dumps(FAM_NOTE, ensure_ascii=False))
        .replace("/*GLYPHS*/[]", json.dumps(glyphs, ensure_ascii=False))
    )
    OUT_HTML.write_text(html, encoding="utf-8")


if __name__ == "__main__":
    build_svg()
    build_html()
    print(f"{len(ICONS)} 标准版 + {len(ICONS)} 紧凑版 -> {OUT_SVG}")
    print(f"{len(GLYPHS)} 个主体图形 -> {OUT_HTML}")
