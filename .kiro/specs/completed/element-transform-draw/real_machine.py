"""element-transform-draw の実機の確かめ: 検体のシェルを書く（shell）・見本と照らす（check）・記録を数える（log）。

python -P real_machine.py shell <シェルの置き場>
python -P real_machine.py check <書き出しの置き場> [<画面の撮りの置き場>]
python -P real_machine.py log <run.log>
python -P real_machine.py ids

見本は surfaces.txt と同じ内容を numpy で手計算し直したもの。areka のコードは使わない。
"""
import collections
import ctypes
import json
import os
import re
import sys

import numpy as np
from PIL import Image

W, H = 320, 200
BACK = np.array([255, 0, 255], float)  # 画面の撮りで窓の後ろに置く色
F_ROWS = ["11111", "10000", "11110", "10000", "10000", "10000"]


def solid(w, h, rgb, a=255):
    p = np.zeros((h, w, 4), float)
    p[...] = (*rgb, a)
    return p


def base_png():
    """薄い灰色の地に 40 px ごとの帯。右下だけ水色（上下左右が分かる）。"""
    p = solid(W, H, (225, 225, 225))
    for y in range(0, H, 40):
        p[y:y + 4, :, :3] = 150
    p[160:, 260:, :3] = (90, 190, 230)
    return p


def part_png():
    """60×40。左上 赤・右上 緑・左下 青・右下 黄。左上に寄せた黒い F。"""
    p = solid(60, 40, (220, 40, 40))
    p[:20, 30:, :3] = (40, 170, 60)
    p[20:, :30, :3] = (50, 80, 220)
    p[20:, 30:, :3] = (240, 210, 40)
    for r, row in enumerate(F_ROWS):
        for c, v in enumerate(row):
            if v == "1":
                p[5 + r * 5:10 + r * 5, 5 + c * 5:10 + c * 5, :3] = 0
    return p


def mask_png():
    """80×50 の L 字（左の縦棒と下の横棒が不透明・ほかは透明）。"""
    p = np.zeros((50, 80, 4), float)
    p[5:45, 5:25] = (255, 255, 255, 255)
    p[33:45, 5:75] = (255, 255, 255, 255)
    return p


PNGS = {"base.png": base_png(), "part.png": part_png(), "square.png": solid(30, 30, (150, 60, 190)),
        "mask.png": mask_png()}

# 面 → 行の列。行は（描画メソッド, 元, x, y, --scaling の欄, 描く幅・高さ（負は反転）, --alpha の値）。
# 元が整数なら入れ子の面。描く幅・高さは ukadoc の決まりから手で求めた値。
SURFACES = {
    0: [("overlay", "base.png", 0, 0, None, None, None)],
    10: [("overlay", "square.png", 0, 0, None, None, None)],
    100: [("overlay", "base.png", 0, 0, None, None, None), ("overlay", "part.png", 20, 20, None, None, None)],
    101: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", "part.png", 20, 20, "180,0", (180, 120), None)],
    102: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", "part.png", 20, 20, "50%,50%", (30, 20), None)],
    103: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", "part.png", 20, 20, "-60,40", (-60, 40), None),
          ("overlay", "part.png", 120, 20, "60,-40", (60, -40), None)],
    104: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", "part.png", 20, 20, None, None, 128),
          ("overlay", "part.png", 120, 20, None, None, 255),
          ("overlay", "part.png", 220, 20, None, None, 0)],
    110: [("overlay", "part.png", 0, 0, None, None, None), ("overlay", "square.png", 45, 25, None, None, None)],
    111: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", 110, 20, 20, "200%,200%", (150, 110), None)],
    112: [("overlay", "base.png", 0, 0, None, None, None), ("overlay", 110, 20, 20, None, None, 128)],
    113: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", 110, 20, 20, "-200%,200%", (-150, 110), 128)],
    120: [("overlay", "base.png", 0, 0, None, None, None),
          ("reduce", "mask.png", 0, 0, "300%,300%", (240, 150), None)],
    121: [("overlay", "base.png", 0, 0, None, None, None),
          ("reduce", "mask.png", 0, 0, "-320,200", (-320, 200), 128)],
    122: [("overlay", "base.png", 0, 0, None, None, None),
          ("overlay", "part.png", 20, 60, "180,0", (180, 120), None),
          ("overlay", 110, 170, 110, "-150%,150%", (-112, 82), 128),
          ("reduce", "mask.png", 0, 0, "320,200", (320, 200), None)],
}
DUMPS = [s for s in SURFACES if s != 10]
SCREEN = [s for s in SURFACES if s not in (0, 10, 110)]
ZOOM = [101, 122]


def surfaces_txt():
    out = ["charset,UTF-8\n"]
    for sid, rows in SURFACES.items():
        out.append(f"surface{sid}\n{{\n")
        for i, (method, src, x, y, scaling, _, alpha) in enumerate(rows):
            line = f"element{i},{method},{src},{x},{y}"
            if scaling:
                line += f",--scaling,{scaling}"
            if alpha is not None:
                line += f",--alpha,{alpha}"
            out.append(line + "\n")
        out.append("}\n")
    return "".join(out).replace("\n", "\r\n")


def primary_dpi():
    user, core = ctypes.windll.user32, ctypes.windll.shcore
    user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    x, y = ctypes.c_uint(), ctypes.c_uint()
    core.GetDpiForMonitor(ctypes.c_void_p(user.MonitorFromPoint(0, 1)), 0, ctypes.byref(x), ctypes.byref(y))
    return x.value


def write_shell(where):
    for name, px in PNGS.items():
        Image.fromarray(px.astype(np.uint8), "RGBA").save(os.path.join(where, name))
    dpi = primary_dpi()
    with open(os.path.join(where, "surfaces.txt"), "wb") as f:
        f.write(surfaces_txt().encode("utf-8"))
    with open(os.path.join(where, "descript.txt"), "wb") as f:
        f.write(("charset,UTF-8\r\ntype,shell\r\nname,etd-specimen\r\nseriko.use_self_alpha,1\r\n"
                 f"seriko.alignmenttodesktop,bottom\r\nseriko.dpi,{dpi}\r\n").encode("utf-8"))
    print(f"shell written seriko.dpi={dpi} surfaces={len(SURFACES)}")


def premul(px):
    a = px[..., 3:] / 255
    return np.concatenate([px[..., :3] * a, px[..., 3:]], axis=-1)


def fit(src, sure, size):
    """最も近い元の画素で描く大きさに写す。元の近くの画素がどれも同じ色の所だけ sure を立てる。"""
    if size is None:
        return src, sure
    (dw, dh), (sh, sw) = (abs(size[0]), abs(size[1])), src.shape[:2]
    fx, fy = (np.arange(dw) + .5) * sw / dw, (np.arange(dh) + .5) * sh / dh
    if size[0] < 0:
        fx = sw - fx
    if size[1] < 0:
        fy = sh - fy
    # 縮めるときの平均は、描く 1 画素の幅の 3 倍まで離れた元の画素を混ぜる（縁のそばに小さな波が出る）。
    reach = lambda s, d: range(0, 1) if d == s else range(-1, 2) if d > s else range(-3 * s // d, 3 * s // d + 1)
    pick = lambda f, n: np.clip(np.floor(f).astype(int), 0, n - 1)
    px, ok = src[np.ix_(pick(fy, sh), pick(fx, sw))], sure[np.ix_(pick(fy, sh), pick(fx, sw))]
    for oy in reach(sh, dh):
        for ox in reach(sw, dw):
            iy, ix = pick(fy + oy, sh), pick(fx + ox, sw)
            ok = ok & (np.abs(src[np.ix_(iy, ix)] - px).max(-1) < 1) & sure[np.ix_(iy, ix)]
    return px, ok


def expected(sid):
    """（乗算済み RGBA, その画素を手計算で言い切れるか）。"""
    layers = []
    for method, src, x, y, _, size, alpha in SURFACES[sid]:
        if isinstance(src, int):
            px, ok = expected(src)
        else:
            px = premul(PNGS[src])
            ok = np.ones(px.shape[:2], bool)
        px, ok = fit(px, ok, size)
        layers.append((method, px * (1 if alpha is None else alpha / 255), ok, x, y))
    w = max(x + p.shape[1] for _, p, _, x, _ in layers)
    h = max(y + p.shape[0] for _, p, _, _, y in layers)
    out, sure = np.zeros((h, w, 4)), np.ones((h, w), bool)
    for method, px, ok, x, y in layers:
        full, good = np.zeros((h, w, 4)), np.ones((h, w), bool)
        full[y:y + px.shape[0], x:x + px.shape[1]] = px
        good[y:y + px.shape[0], x:x + px.shape[1]] = ok
        if method == "reduce":
            out = out * full[..., 3:] / 255
        else:
            out = full + out * (1 - full[..., 3:] / 255)
        sure &= good
    return out, sure


def load(path):
    return np.asarray(Image.open(path).convert("RGBA"), float)


def verdict(name, diff, tol, extra=""):
    worst, bad = float(diff.max()), int((diff > tol).sum())
    ok = bad == 0
    print(f"{'OK' if ok else 'NG'} {name} max={worst:.1f} over{tol}={bad}/{diff.size}{extra}")
    return ok


def check(dumps, shots=None):
    ok = True
    for sid in DUMPS:
        want, sure = expected(sid)
        got = premul(load(os.path.join(dumps, f"{sid}.png")))
        if sid == 110 and got.shape == (H, W, 4):  # オフラインの書き出しはシェル全体の下地に置く
            room = ((0, H - want.shape[0]), (0, W - want.shape[1]))
            want, sure = np.pad(want, (*room, (0, 0))), np.pad(sure, room, constant_values=True)
        if got.shape != want.shape:
            print(f"NG dump {sid} size got={got.shape[1::-1]} want={want.shape[1::-1]}")
            ok = False
            continue
        ok &= verdict(f"dump-vs-hand {sid}", np.abs(got - want).max(-1)[sure], 2, f" sure={sure.mean():.0%}")
    for sid in SCREEN if shots else []:
        got = load(os.path.join(shots, f"{sid}.png"))[..., :3]
        for kind, where in (("dump", dumps), ("current", os.path.join(shots, "..", "current"))):
            src = premul(load(os.path.join(where, f"{sid}.png")))
            over = src[..., :3] + BACK * (1 - src[..., 3:] / 255)
            if got.shape != over.shape:
                print(f"NG screen-vs-{kind} {sid} size got={got.shape} want={over.shape}")
                ok = False
                continue
            ok &= verdict(f"screen-vs-{kind} {sid}", np.abs(got - over).max(-1), 2)
    print("RESULT:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


def log(path):
    text = re.sub(r"\x1b\[[0-9;]*m", "", open(path, encoding="utf-8", errors="replace").read())
    lines = text.splitlines()
    seen = collections.Counter()
    for line in lines:
        m = re.match(r"\S+\s+(WARN|ERROR)\s+(.*)", line)
        if m or "panicked at" in line:
            seen[(m[1], m[2]) if m else ("PANIC", line)] += 1
    print(f"lines={len(lines)} error={sum(n for (k, _), n in seen.items() if k == 'ERROR')} "
          f"warn={sum(n for (k, _), n in seen.items() if k == 'WARN')} "
          f"panic={sum(n for (k, _), n in seen.items() if k == 'PANIC')}")
    for (kind, body), n in seen.items():
        print(f"{n:4} {kind} {body}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "shell":
        write_shell(*args)
    elif cmd == "check":
        sys.exit(check(*args))
    elif cmd == "log":
        log(*args)
    elif cmd == "ids":
        print(json.dumps({"dumps": DUMPS, "screen": SCREEN, "zoom": ZOOM, "w": W, "h": H}))
