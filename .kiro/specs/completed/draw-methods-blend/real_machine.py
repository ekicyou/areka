"""draw-methods-blend タスク 6 の実機の確かめ: 試験のシェルを書く（shell）と、撮った物を見本と照らす（check）。

python real_machine.py shell <シェルの置き場>   試験の絵と surfaces.txt の書き足しを書く
python real_machine.py check <回の置き場>        dumps\・screen\・clicks.txt・run.log を読んで照らす
python real_machine.py selftest                  PNG の書きと読みの往復・見本の式の点検（机は要らない）

見本は crates/areka-emo-present の draw_methods_blend_warp_tests.rs と draw_methods_composite_warp_tests.rs と
同じ入力・同じ式（BGRA・乗算済み・各成分 ±1）。標準のモジュールだけを使う。
"""
import json
import os
import re
import struct
import sys
import zlib

F = (204, 102, 51)
B1 = (179, 77, 153)
B2_PREMUL = (51, 115, 39)
B2_ALPHA = 128
# 乗算の丸めが四捨五入でも切り捨てでも B2_PREMUL になる straight の値（BGR）。
B2_STRAIGHT = (102, 230, 78)
F_HALF = 130
XS = (5, 15, 25, 35, 45, 55)

BLEND = [  # (D2D の名, ukadoc の別名, -source-atop の有無)
    ("multiply", "multiply"), ("screen", "screen"), ("darken", "darken"), ("lighten", "lighten"),
    ("dissolve", "dither"), ("color-burn", "color-burn"), ("linear-burn", "linear-burn"),
    ("darker-color", "darker-color"), ("lighter-color", "lighter-color"), ("color-dodge", "color-dodge"),
    ("linear-dodge", "add"), ("overlay", "overlay"), ("soft-light", "soft-light"),
    ("hard-light", "hard-light"), ("vivid-light", "vivid-light"), ("linear-light", "linear-light"),
    ("pin-light", "pin-light"), ("hard-mix", "hard-mix"), ("difference", "difference"),
    ("exclusion", "exclusion"), ("hue", "hue"), ("saturation", "saturation"), ("color", "color"),
    ("luminosity", "luminosity"), ("subtract", "subtract"), ("division", "divide"),
]
DISSOLVE = 4
RULES = ["source-over", "destination-over", "source-in", "destination-in", "source-out",
         "destination-out", "source-atop", "destination-atop", "xor", "plus", "source-copy",
         "bounded-source-copy", "mask-invert"]
SAMPLES = [
    ((143, 31, 31), (142, 97, 33)), ((240, 148, 173), (214, 171, 82)), ((179, 77, 51), (153, 102, 51)),
    ((204, 102, 153), (204, 166, 64)), ((204, 102, 51), (204, 102, 51)), ((160, 0, 0), (133, 146, 25)),
    ((128, 0, 0), (127, 89, 25)), ((204, 102, 51), (204, 102, 51)), ((179, 77, 153), (153, 166, 64)),
    ((255, 128, 191), (230, 179, 74)), ((255, 179, 204), (230, 179, 90)), ((225, 62, 92), (183, 163, 41)),
    ((200, 66, 116), (170, 163, 48)), ((225, 62, 61), (199, 143, 41)), ((255, 33, 0), (229, 163, 25)),
    ((255, 26, 0), (229, 140, 25)), ((179, 77, 102), (178, 153, 64)), ((255, 0, 0), (230, 179, 25)),
    ((25, 25, 102), (153, 115, 39)), ((97, 117, 143), (173, 125, 74)), ((182, 114, 80), (230, 138, 92)),
    ((213, 60, 174), (152, 166, 64)), ((217, 115, 64), (230, 138, 92)), ((166, 64, 140), (117, 130, 28)),
    ((0, 0, 102), (102, 115, 39)), ((224, 192, 255), (165, 179, 153)),
]
ALIASES = [("overlay", "d2d-source-over"), ("overlay-fast", "d2d-source-atop"),
           ("overlayfast", "d2d-source-atop"), ("interpolate", "d2d-destination-over"),
           ("reduce", "d2d-destination-in"), ("replace", "d2d-bounded-source-copy"),
           ("blend-add", "d2d-linear-dodge"), ("blend-divide-fast", "d2d-division-source-atop"),
           ("overlaymultiply", "d2d-multiply-source-atop")]
FIRST_WORDS = ["blend-multiply-fast", "d2d-multiply-source-atop", "d2d-source-atop", "d2d-source-in"]
FRAME_WORDS = ["d2d-source-in", "d2d-xor", "d2d-mask-invert", "d2d-multiply",
               "d2d-multiply-source-atop", "blend-screen-fast"]
OVERHANG_WORDS = ["overlay", "d2d-multiply", "d2d-multiply-source-atop", "d2d-source-in"]
GLOW_ROWS = [(12800, "blend-add-glow"), (12801, "blend-color-dodge-glow-fast")]

NEW_FACE, BLEND_S, BLEND_ALIAS_S, ATOP_S, ATOP_ALIAS_S = 90, 10000, 10100, 11000, 11100
RULE_S, ALIAS_S, NEST_S, FIRST_S = 12000, 12100, 12200, 12300
ELEMENT_S, FRAME_S, DRESS_S, OVERHANG_S, CLICK_S = 12400, 12500, 12600, 12700, 13000
BIND_BASE = 40
# 画面で出して撮る面（ブレンド・-source-atop・dissolve・重ね方・入れ子・最初の element・コマ・着せ替え・クリック）。
SCREEN_SURFACES = ([BLEND_S, ATOP_S, BLEND_S + DISSOLVE, RULE_S + 2, RULE_S + 8, NEST_S + 1, NEST_S + 2,
                    FIRST_S, FIRST_S + 3]
                   + [FRAME_S + j for j in range(6)] + [DRESS_S + j for j in range(6)] + [CLICK_S])


# ---- PNG（8 bit の RGB・RGBA・飛び越し無し） -------------------------------------------------
def png_write(path, w, h, rgba_rows):
    raw = b"".join(b"\x00" + bytes(row) for row in rgba_rows)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
    with open(path, "wb") as f:
        f.write(data)


def png_read(path):
    """(幅, 高さ, 行ごとの [(R,G,B,A), …])。"""
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", path
    pos, idat, w = 8, b"", None
    while pos < len(data):
        n, = struct.unpack(">I", data[pos:pos + 4])
        t, d = data[pos + 4:pos + 8], data[pos + 8:pos + 8 + n]
        pos += 12 + n
        if t == b"IHDR":
            w, h, depth, ctype, _, _, inter = struct.unpack(">IIBBBBB", d)
            assert depth == 8 and ctype in (2, 6) and inter == 0, (path, depth, ctype, inter)
        elif t == b"IDAT":
            idat += d
    bpp = 4 if ctype == 6 else 3
    raw, stride, rows, prev = zlib.decompress(idat), w * bpp, [], bytearray(w * bpp)
    for y in range(h):
        ft, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], (prev[i - bpp] if i >= bpp else 0)
            if ft == 1: line[i] = (line[i] + a) & 255
            elif ft == 2: line[i] = (line[i] + b) & 255
            elif ft == 3: line[i] = (line[i] + (a + b) // 2) & 255
            elif ft == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append([tuple(line[x * bpp:x * bpp + bpp]) + ((255,) if bpp == 3 else ()) for x in range(w)])
        prev = line
    return w, h, rows


def bgr_to_rgba(c, a):
    return (c[2], c[1], c[0], a)


def column_rows(w, cols):
    return [[v for x in range(w) for v in cols[x // 10]] for _ in range(10)]


# ---- 試験のシェル ------------------------------------------------------------------------------
def pair(sid, word, src="dmb_new.png", x=0):
    return f"surface{sid}\n{{\nelement0,overlay,dmb_base.png,0,0\nelement1,{word},{src},{x},0\n}}\n"


def shell_text():
    t = ["// draw-methods-blend の実機の確かめ（target の下の写しだけに書き足す）\n",
         f"surface{NEW_FACE}\n{{\nelement0,overlay,dmb_new.png,0,0\n}}\n"]
    for i, (name, alias) in enumerate(BLEND):
        t.append(pair(BLEND_S + i, f"d2d-{name}"))
        t.append(pair(BLEND_ALIAS_S + i, f"blend-{alias}"))
        if i != DISSOLVE:
            t.append(pair(ATOP_S + i, f"d2d-{name}-source-atop"))
            t.append(pair(ATOP_ALIAS_S + i, f"blend-{alias}-fast"))
    for i, rule in enumerate(RULES):
        t.append(pair(RULE_S + i, f"d2d-{rule}"))
    for k, (alias, canonical) in enumerate(ALIASES):
        t.append(pair(ALIAS_S + 2 * k, alias))
        t.append(pair(ALIAS_S + 2 * k + 1, canonical))
    t.append(f"surface{NEST_S}\n{{\nelement0,overlay,dmb_new.png,0,0\nelement1,overlay,dmb_new.png,0,0\n}}\n")
    for k, word in enumerate(["d2d-multiply", "d2d-multiply-source-atop"]):
        t.append(pair(NEST_S + 1 + k, word, src=str(NEST_S)))
    for j, word in enumerate(FIRST_WORDS):
        t.append(f"surface{FIRST_S + j}\n{{\nelement0,{word},dmb_new.png,0,0\n}}\n")
    for j, word in enumerate(FRAME_WORDS):
        t.append(pair(ELEMENT_S + j, word))
        t.append(f"surface{FRAME_S + j}\n{{\nelement0,overlay,dmb_base.png,0,0\n"
                 f"animation{30 + j}.interval,always\nanimation{30 + j}.pattern0,{word},{NEW_FACE},0,0,0\n}}\n")
        t.append(f"surface{DRESS_S + j}\n{{\nelement0,overlay,dmb_base.png,0,0\n"
                 f"animation{BIND_BASE + j}.interval,bind\n"
                 f"animation{BIND_BASE + j}.pattern0,{word},{NEW_FACE},0,0,0\n}}\n")
    for j, word in enumerate(OVERHANG_WORDS):
        t.append(pair(OVERHANG_S + j, word, x=40))
    t.append(pair(GLOW_ROWS[0][0], GLOW_ROWS[0][1]))
    t.append(f"surface{GLOW_ROWS[1][0]}\n{{\nelement0,overlay,dmb_base.png,0,0\n"
             f"animation50.interval,always\nanimation50.pattern0,{GLOW_ROWS[1][1]},{NEW_FACE},0,0,0\n}}\n")
    # クリックの面: 左 40 は不透明のベース、x 40〜79 は -source-atop で切り抜かれる所、x 80〜119 は
    # 透明のベースの上の d2d-dissolve（α130 の F）。
    t.append(f"surface{CLICK_S}\n{{\nelement0,overlay,dmb_ck_base.png,0,0\n"
             "element1,d2d-multiply-source-atop,dmb_ck_f.png,0,0\n"
             "element2,d2d-dissolve,dmb_ck_half.png,80,0\ncollision0,0,0,120,60,Dmb\n}\n")
    return "".join(t)


def descript_text():
    lines = ["", "// draw-methods-blend の実機の確かめ", "seriko.dpi,192"]
    for j in range(6):
        g = BIND_BASE + j
        lines += [f"sakura.bindgroup{g}.name,dmb{g},on", f"sakura.bindgroup{g}.default,1"]
    return "\r\n".join(lines) + "\r\n"


def write_shell(shell_dir):
    b1, b2 = bgr_to_rgba(B1, 255), bgr_to_rgba(B2_STRAIGHT, B2_ALPHA)
    f, half, clear = bgr_to_rgba(F, 255), bgr_to_rgba(F, F_HALF), (0, 0, 0, 0)
    png_write(os.path.join(shell_dir, "dmb_base.png"), 60, 10, column_rows(60, [b1, b2, clear, b1, b1, b1]))
    png_write(os.path.join(shell_dir, "dmb_new.png"), 50, 10, column_rows(50, [f, f, f, half, clear]))
    png_write(os.path.join(shell_dir, "dmb_ck_base.png"), 120, 60,
              [[v for x in range(120) for v in (b1 if x < 40 else clear)] for _ in range(60)])
    png_write(os.path.join(shell_dir, "dmb_ck_f.png"), 80, 60, [list(f) * 80 for _ in range(60)])
    png_write(os.path.join(shell_dir, "dmb_ck_half.png"), 40, 60, [list(half) * 40 for _ in range(60)])
    with open(os.path.join(shell_dir, "surfaces.txt"), "ab") as fh:
        fh.write(("\n" + shell_text()).replace("\n", "\r\n").encode("utf-8"))
    with open(os.path.join(shell_dir, "descript.txt"), "ab") as fh:
        fh.write(descript_text().encode("utf-8"))


# ---- 見本（WARP の檻と同じ式） ------------------------------------------------------------------
def unit(c):
    return [v / 255.0 for v in c]


def premul(c, a):
    return [(v * a + 127) // 255 for v in c] + [a]


def to_px(c, a):
    q = lambda v: max(0, min(255, round(v * 255.0)))
    return [q(c[0]), q(c[1]), q(c[2]), q(a)]


def f_of(i):
    on_b1, on_b2 = SAMPLES[i]
    ba, fs, s2 = B2_ALPHA / 255.0, unit(F), unit(on_b2)
    return unit(on_b1), [(s2[c] - fs[c] * (1 - ba)) / ba for c in range(3)]


def points(i):
    f1, f2 = f_of(i)
    ba2 = B2_ALPHA / 255.0
    b1, b2 = unit(B1), [c / ba2 for c in unit(B2_PREMUL)]
    half = F_HALF / 255.0
    return [dict(f=f1, fa=1.0, b=b1, ba=1.0), dict(f=f2, fa=1.0, b=b2, ba=ba2),
            dict(f=f1, fa=1.0, b=[0.0] * 3, ba=0.0), dict(f=f1, fa=half, b=b1, ba=1.0),
            dict(f=f1, fa=0.0, b=b1, ba=1.0), dict(f=f1, fa=0.0, b=b1, ba=1.0)]


def basic(p):
    fs = unit(F)
    c = [p["f"][k] * p["fa"] * p["ba"] + fs[k] * p["fa"] * (1 - p["ba"]) + p["b"][k] * p["ba"] * (1 - p["fa"])
         for k in range(3)]
    return to_px(c, p["fa"] + p["ba"] - p["fa"] * p["ba"])


def f2(p):
    fs = unit(F)
    c = [p["fa"] * p["ba"] * (1 - p["ba"]) * fs[k] + p["fa"] * p["ba"] ** 2 * p["f"][k]
         + (1 - p["fa"]) * p["b"][k] * p["ba"] for k in range(3)]
    return to_px(c, p["ba"])


def rule_inputs():
    b1, b2 = unit(premul(B1, 255)), unit(list(B2_PREMUL) + [B2_ALPHA])
    f, half, clear = unit(premul(F, 255)), unit(premul(F, F_HALF)), [0.0] * 4
    return [(f, b1), (f, b2), (f, clear), (half, b1), (clear, b1), (clear, b1)]


def rule_px(rule, s, d, outside):
    sa, da = s[3], d[3]
    if rule == "mask-invert":
        out = [(1 - d[k]) * s[k] + (1 - sa) * d[k] for k in range(3)] + [da]
    elif rule == "bounded-source-copy" and outside:
        out = d
    else:
        fs, fd = {"source-over": (1, 1 - sa), "destination-over": (1 - da, 1), "source-in": (da, 0),
                  "destination-in": (0, sa), "source-out": (1 - da, 0), "destination-out": (0, 1 - sa),
                  "source-atop": (da, 1 - sa), "destination-atop": (1 - da, sa), "xor": (1 - da, 1 - sa),
                  "plus": (1, 1)}.get(rule, (1, 0))
        out = [fs * s[k] + fd * d[k] for k in range(4)]
    return [max(0, min(255, round(v * 255.0))) for v in out]


# ---- 照らし --------------------------------------------------------------------------------------
def premul_bgra(rgba):
    r, g, b, a = rgba
    m = lambda v: (v * a + 127) // 255
    return [m(b), m(g), m(r), a]


class Report:
    def __init__(self):
        self.checked, self.failed, self.maxdiff, self.lines = 0, 0, 0, []

    def px(self, what, got, want):
        diff = max(abs(g - w) for g, w in zip(got, want))
        self.checked += 1
        self.maxdiff = max(self.maxdiff, diff)
        if diff > 1:
            self.failed += 1
            self.lines.append(f"FAIL {what}: got {got} want {want} (BGRA premul)")

    def same(self, what, a, b):
        self.checked += 1
        if a != b:
            self.failed += 1
            n = sum(1 for ra, rb in zip(a[2], b[2]) for pa, pb in zip(ra, rb) if pa != pb)
            self.lines.append(f"FAIL {what}: {n} pixels differ")

    def fail(self, what):
        self.checked += 1
        self.failed += 1
        self.lines.append(f"FAIL {what}")


def load(run, kind, sid):
    p = os.path.join(run, kind, f"{sid}.png")
    return png_read(p) if os.path.exists(p) else None


def at(img, x, y=5):
    return premul_bgra(img[2][y][x])


def dump_repr(px):
    """dump_surface の PNG が持てる形（乗算を戻すとき色を α で頭打ちにし、α0 は色を捨てる）。
    MASK_INVERT は D2D の定義で色 > α の画素を作るので、その画素はこの形で比べる。"""
    a = px[3]
    return [0, 0, 0, 0] if a == 0 else [min(c, a) for c in px[:3]] + [a]


MASK_INVERT_SCREEN = {FRAME_S + FRAME_WORDS.index("d2d-mask-invert"), DRESS_S + FRAME_WORDS.index("d2d-mask-invert")}


def screen_want(sid, x, y, cur):
    """画面の 1 画素の見本（マゼンタの窓の上・RGB）。mask-invert の面は WARP の式（乗算済み）を DWM の
    足し算で重ね、ほかは今の絵（乗算を戻した RGBA）を重ねる。"""
    if sid in MASK_INVERT_SCREEN:
        s, d = rule_inputs()[x // 10]
        b, g, r, a = rule_px("mask-invert", s, d, x // 10 == 5)
        return [min(255, r + 255 - a), g, min(255, b + 255 - a)]
    r, g, b, a = cur[2][y][x]
    return [round((c * a + m * (255 - a)) / 255) for c, m in ((r, 255), (g, 0), (b, 255))]


def check_dumps(run, rep):
    for i, (name, alias) in enumerate(BLEND):
        img = load(run, "dumps", BLEND_S + i)
        if img is None:
            rep.fail(f"dump {BLEND_S + i} missing"); continue
        pts = points(i)
        ks = [0, 1, 2, 4, 5] if i == DISSOLVE else range(6)
        for k in ks:
            rep.px(f"d2d-{name} x={XS[k]}", at(img, XS[k]), basic(pts[k]))
        rep.same(f"blend-{alias} = d2d-{name}", load(run, "dumps", BLEND_ALIAS_S + i), img)
        if i == DISSOLVE:
            rep.same("d2d-dissolve twice", load(run, "dumps", f"{BLEND_S + i}b"), img)
            continue
        atop = load(run, "dumps", ATOP_S + i)
        if atop is None:
            rep.fail(f"dump {ATOP_S + i} missing"); continue
        for k in range(6):
            rep.px(f"d2d-{name}-source-atop x={XS[k]}", at(atop, XS[k]), f2(pts[k]))
        rep.same(f"blend-{alias}-fast = d2d-{name}-source-atop", load(run, "dumps", ATOP_ALIAS_S + i), atop)
    for i, rule in enumerate(RULES):
        img = load(run, "dumps", RULE_S + i)
        if img is None:
            rep.fail(f"dump {RULE_S + i} missing"); continue
        for k, (s, d) in enumerate(rule_inputs()):
            want = rule_px(rule, s, d, k == 5)
            rep.px(f"d2d-{rule} x={XS[k]}", at(img, XS[k]), dump_repr(want) if rule == "mask-invert" else want)
    for k, (alias, canonical) in enumerate(ALIASES):
        rep.same(f"{alias} = {canonical}", load(run, "dumps", ALIAS_S + 2 * k), load(run, "dumps", ALIAS_S + 2 * k + 1))
    mult = 0
    half = F_HALF / 255.0
    for k, (formula, word) in enumerate([(basic, "d2d-multiply"), (f2, "d2d-multiply-source-atop")]):
        img = load(run, "dumps", NEST_S + 1 + k)
        if img is None:
            rep.fail(f"dump {NEST_S + 1 + k} missing"); continue
        pts = points(mult)
        pts[3]["fa"] = 1 - (1 - half) * (1 - half)
        for x, p in zip(XS, pts):
            rep.px(f"nested {word} x={x}", at(img, x), formula(p))
    f, hf = premul(F, 255), premul(F, F_HALF)
    for j, word in enumerate(FIRST_WORDS):
        img = load(run, "dumps", FIRST_S + j)
        if img is None:
            rep.fail(f"dump {FIRST_S + j} missing"); continue
        for x, w in zip(XS, [f, f, f, hf, [0, 0, 0, 0]]):
            rep.px(f"first {word} x={x}", at(img, x), w)
    b1 = premul(B1, 255)
    on_b1 = points(mult)[0]
    want = [(b1, f), (b1, basic(on_b1)), (b1, f2(on_b1)), ([0, 0, 0, 0], f)]
    for j, (word, (left, inside)) in enumerate(zip(OVERHANG_WORDS, want)):
        img = load(run, "dumps", OVERHANG_S + j)
        if img is None:
            rep.fail(f"dump {OVERHANG_S + j} missing"); continue
        if (img[0], img[1]) != (60, 10):
            rep.fail(f"overhang {word} extent {img[0]}x{img[1]}")
        rep.px(f"overhang {word} x=35", at(img, 35), left)
        rep.px(f"overhang {word} x=45", at(img, 45), inside)
    # コマと着せ替えは画面に出した後の今の絵（current）で、element で書いた面と同じ画素。
    for j, word in enumerate(FRAME_WORDS):
        element = load(run, "dumps", ELEMENT_S + j)
        for kind, sid in (("frame", FRAME_S + j), ("dress", DRESS_S + j)):
            cur = load(run, "current", sid)
            if element is None or cur is None:
                rep.fail(f"{kind} {word}: dump missing"); continue
            for x in XS:
                rep.px(f"{kind} {word} x={x}", at(cur, x), at(element, x))


def check_screen(run, rep, k=1):
    """画面の撮り（マゼンタの窓の上）と、同じ時の今の絵をマゼンタの上に重ねた値の比べ。"""
    lines = []
    for sid in SCREEN_SURFACES:
        shot, cur = load(run, "screen", sid), load(run, "current", sid)
        if shot is None or cur is None:
            rep.fail(f"screen {sid}: missing"); continue
        if (shot[0], shot[1]) != (cur[0] * k, cur[1] * k):
            rep.fail(f"screen {sid}: shot {shot[0]}x{shot[1]} vs dump {cur[0]}x{cur[1]}"); continue
        n = bad = worst = 0
        for y in range(shot[1]):
            for x in range(shot[0]):
                want = screen_want(sid, x // k, y // k, cur)
                got = shot[2][y][x][:3]
                d = max(abs(p - q) for p, q in zip(got, want))
                n += 1
                worst = max(worst, d)
                bad += d > 1
        rep.checked += 1
        if bad:
            rep.failed += 1
            rep.lines.append(f"FAIL screen {sid}: {bad}/{n} pixels differ by >1 (max {worst})")
        lines.append(f"screen {sid}: {n - bad}/{n} match (max diff {worst})")
    return lines


def check_log(run):
    """読み込みの記録の「描けない描画メソッド」の行（語ごとの数）と、読み込みの回数。"""
    text = ""
    for name in ("run.log", "run.err.log"):
        path = os.path.join(run, name)
        if os.path.exists(path):
            text += open(path, encoding="utf-8", errors="replace").read()
    rows = [l for l in text.splitlines() if "描けない描画メソッド" in l]
    by = {}
    for l in rows:
        m = re.search(r'method="?([^"\s]+)"?', l)
        key = m.group(1) if m else "?"
        by[key] = by.get(key, 0) + 1
    return rows, by


def check(run):
    rep = Report()
    check_dumps(run, rep)
    screen = check_screen(run, rep)
    rows, by = check_log(run)
    glow = {w for _, w in GLOW_ROWS}
    out = {"checked": rep.checked, "failed": rep.failed, "max_px_diff": rep.maxdiff,
           "fails": rep.lines, "screen": screen, "undrawn_warn_rows": len(rows),
           "undrawn_by_method": by,
           "undrawn_drawable_words": sum(v for m, v in by.items() if m not in glow)}
    clicks = os.path.join(run, "clicks.txt")
    if os.path.exists(clicks):
        out["clicks"] = open(clicks, encoding="utf-8").read().splitlines()
    print(json.dumps(out, ensure_ascii=True, indent=1))
    return 0 if rep.failed == 0 else 1


def selftest():
    import tempfile
    d = tempfile.mkdtemp(dir=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target"))
    write_shell_dir = os.path.join(d, "shell")
    os.makedirs(write_shell_dir)
    open(os.path.join(write_shell_dir, "surfaces.txt"), "w").close()
    open(os.path.join(write_shell_dir, "descript.txt"), "w").close()
    write_shell(write_shell_dir)
    w, h, rows = png_read(os.path.join(write_shell_dir, "dmb_base.png"))
    assert (w, h) == (60, 10)
    assert premul_bgra(rows[5][15]) == list(B2_PREMUL) + [B2_ALPHA], premul_bgra(rows[5][15])
    assert premul_bgra(rows[5][5]) == premul(B1, 255)
    w, h, rows = png_read(os.path.join(write_shell_dir, "dmb_new.png"))
    assert premul_bgra(rows[5][35]) == premul(F, F_HALF)
    # 見本の式の点検: multiply の不透明の所は見本そのもの、全透明の所は F、範囲の外は B1。
    p = points(0)
    assert basic(p[0]) == list(SAMPLES[0][0]) + [255], basic(p[0])
    assert basic(p[2]) == list(F) + [255]
    assert basic(p[5]) == list(B1) + [255]
    assert f2(p[2]) == [0, 0, 0, 0]
    assert rule_px("source-in", *rule_inputs()[2], False) == [0, 0, 0, 0]
    text = shell_text()
    assert text.count("surface") >= 26 * 2 + 25 * 2 + 13 + 18 + 3 + 4 + 18 + 4 + 2 + 2
    for word in ("d2d-dissolve-source-atop", "blend-dither-fast"):
        assert word not in text, word
    print("ok selftest", d)
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "shell":
        write_shell(sys.argv[2]); print("ok shell", sys.argv[2])
    elif cmd == "check":
        sys.exit(check(sys.argv[2]))
    elif cmd == "ids":
        dumps = sorted({int(m) for m in re.findall(r"^surface(\d+)$", shell_text(), re.M)})
        print(json.dumps({"dumps": dumps, "dissolve": BLEND_S + DISSOLVE, "screen": SCREEN_SURFACES,
                          "click": CLICK_S}))
    elif cmd == "selftest":
        sys.exit(selftest())
    else:
        print(__doc__); sys.exit(2)
