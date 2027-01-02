"""検体のシェル（絵と surfaces.txt・descript.txt）を、このファイルの隣に作り直す。

使い方: python generate.py（Pillow が要る）。測る 5 つ（still〜wide）の絵は同じバイト列になる。
"""

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
W, H = 382, 547  # emo2 の立ち絵と同じ大きさ
FAR = (max(W, H) + 1) // 2  # 外形の長い辺の半分
SS = 4  # 縁をなめらかにするために大きく描いて縮める倍率

SKIN, HAIR, DRESS, TRIM, INK = "#f6d3bc", "#3f6f73", "#d9a441", "#f4ead2", "#2b2333"


def paint(shapes, size=(W, H)):
    image = Image.new("RGBA", (size[0] * SS, size[1] * SS))
    draw = ImageDraw.Draw(image)
    for kind, xy, fill in shapes:
        if kind == "polygon":
            draw.polygon([(x * SS, y * SS) for x, y in xy], fill=fill)
        else:
            getattr(draw, kind)([v * SS for v in xy], fill=fill)
    return image.resize(size, Image.BOX)


def images():
    body = paint([
        ("ellipse", (96, 70, 286, 290), HAIR),
        ("rectangle", (150, 470, 176, 540), SKIN),
        ("rectangle", (206, 470, 232, 540), SKIN),
        ("ellipse", (138, 522, 182, 546), INK),
        ("ellipse", (200, 522, 244, 546), INK),
        ("polygon", [(156, 244), (226, 244), (300, 490), (82, 490)], DRESS),
        ("polygon", [(88, 470), (294, 470), (300, 490), (82, 490)], TRIM),
        ("ellipse", (116, 98, 266, 254), SKIN),
        ("polygon", [(116, 160), (130, 100), (190, 84), (252, 100), (266, 160), (214, 122), (176, 140), (160, 120)], HAIR),
        ("ellipse", (146, 164, 168, 196), INK),
        ("ellipse", (214, 164, 236, 196), INK),
        ("ellipse", (151, 169, 159, 179), "white"),
        ("ellipse", (219, 169, 227, 179), "white"),
        ("ellipse", (178, 214, 204, 228), "#b4535c"),
        ("ellipse", (162, 244, 220, 268), TRIM),
    ])
    # 半透明の肩掛け。blend-dither は不透明な画素では点を散らさないので、透過度を半分にする。
    arm = paint([
        ("polygon", [(150, 262), (232, 262), (340, 410), (286, 436), (191, 330), (96, 436), (42, 410)], (116, 160, 214, 128)),
        ("ellipse", (36, 394, 100, 448), (116, 160, 214, 128)),
        ("ellipse", (282, 394, 346, 448), (116, 160, 214, 128)),
    ])
    ribbon = paint([
        ("polygon", [(240, 112), (196, 80), (204, 132)], "#c0455a"),
        ("polygon", [(240, 112), (284, 84), (276, 140)], "#c0455a"),
        ("ellipse", (226, 98, 254, 126), "#8e2f44"),
    ])
    return {"body.png": body, "arm.png": arm, "ribbon.png": ribbon}


def keyframe(name, target, *frames, extra=(), time="4s", count="infinite", easing="ease-in-out"):
    rows = [f"target,{target}", f"time,{time}", f"iteration-count,{count}", f"easing,{easing}", *extra]
    rows += [f"frame,{at},{value}" for at, value in frames]
    return f"keyframe.{name}\n{{\n" + "\n".join(rows) + "\n}\n\n"


# 値の幅と周期は overflow-probe の loop: の正弦に合わせる。
BREATH = keyframe("呼吸", "scaling-y", ("0%", "0.98"), ("25%", "1"), ("75%", "0.96"), ("100%", "0.98"))
BOB = keyframe("揺れ", "translate-y", ("0%", "0"), ("25%", "4"), ("75%", "-4"), ("100%", "0"))
TILT = keyframe("傾き", "rotate", ("0%", "0deg"), ("25%", "3deg"), ("75%", "-3deg"), ("100%", "0deg"))
# 1 時間後まで動かない。見積もる余白だけを 4 辺とも広げる。
REACH = keyframe(
    "遠出", "translate",
    ("0%", "0 0"), ("20%", f"{FAR} 0"), ("40%", f"0 -{FAR}"), ("60%", f"-{FAR} 0"), ("80%", f"0 {FAR}"), ("100%", "0 0"),
    extra=("delay,3600s",),
)


def surfaces(definitions="", own=None, method="overlay", element="", group=None):
    own_row = f"keyframe,{own}\n" if own else ""
    group_row = f"animation10.keyframe,{group}\n" if group else ""
    return (
        "charset,UTF-8\n// generate.py が作る。手で直さない。\n\n"
        "descript\n{\nversion,1\n}\n\n"
        f"{definitions}"
        f"surface0\n{{\n{own_row}element0,overlay,body.png,0,0\nelement1,{method},arm.png,0,0{element}\n"
        f"animation10.interval,bind\nanimation10.pattern0,overlay,10,0,0,0\n{group_row}}}\n\n"
        "surface10\n{\nelement0,overlay,ribbon.png,0,0\n}\n"
    )


SHELLS = {
    "still": surfaces(),
    "breath": surfaces(BREATH, own="呼吸"),
    "parts": surfaces(BREATH + BOB + TILT, own="呼吸", element=",--keyframe,揺れ", group="傾き"),
    "dither": surfaces(BREATH, own="呼吸", method="blend-dither"),
    "wide": surfaces(BREATH + REACH, own="呼吸,--keyframe,遠出"),
}


# ここから下は、見え方を確かめる look と、余白の見積もりを測る 2 つ。
LOOK_W, LOOK_H = 200, 300


def hard(size, fill, line):
    """縁まで不透明な板に、1 px の枠と対角線を引く（縮めないので縁は硬いまま）。"""
    image = Image.new("RGBA", size, fill)
    draw = ImageDraw.Draw(image)
    w, h = size
    draw.rectangle((0, 0, w - 1, h - 1), outline=INK)
    draw.line((0, 0, w - 1, h - 1), fill="white")
    draw.line((0, h // 2, w - 1, h // 2), fill=INK)
    return image


def face(mouth):
    return paint([
        ("ellipse", (24, 14, 42, 40), INK),
        ("ellipse", (78, 14, 96, 40), INK),
        *mouth,
    ], (120, 80))


def look_images():
    body = paint([
        ("ellipse", (20, 4, 180, 150), INK),
        ("ellipse", (23, 7, 177, 147), SKIN),
        ("polygon", [(60, 136), (140, 136), (196, 299), (4, 299)], INK),
        ("polygon", [(62, 139), (138, 139), (192, 296), (8, 296)], DRESS),
    ], (LOOK_W, LOOK_H))
    ImageDraw.Draw(body).line((30, 262, 170, 262), fill=INK)  # 呼吸で途切れを見る 1 px の線
    return {
        "body.png": body,
        "face0.png": face([("rectangle", (48, 58, 72, 62), INK)]),
        "face1.png": face([("ellipse", (44, 46, 76, 72), "#b4535c")]),
        "face2.png": face([("polygon", [(44, 66), (60, 52), (76, 66)], INK)]),
        "card.png": hard((64, 64), HAIR, TRIM),
        "bar.png": hard((120, 20), "#c0455a", TRIM),
    }


def look_surface(number, face_file, own, parts):
    rows = [f"keyframe,{own}", "element0,overlay,body.png,0,0", f"element1,overlay,{face_file},40,40"]
    rows += [f"element{n},overlay,{row}" for n, row in enumerate(parts, 2)]
    return f"surface{number}\n{{\n" + "\n".join(rows) + "\n}\n\n"


def shell_text(definitions, blocks):
    return f"charset,UTF-8\n// generate.py が作る。手で直さない。\n\ndescript\n{{\nversion,1\n}}\n\n{definitions}{blocks.rstrip()}\n"


SWAY = keyframe("揺れ", "rotate", ("0%", "0deg"), ("25%", "12deg"), ("75%", "-12deg"), ("100%", "0deg"), time="2s")
HOP = keyframe(
    "跳ね", "translate-y", ("0%", "0"), ("40%", "-40"), ("70%", "0"), ("85%", "-10"), ("100%", "0"),
    time="700ms", count="1",
)
SPIN = keyframe("回る", "rotate", ("0%", "0deg"), ("100%", "360deg"), time="8s", easing="linear")
CROP = keyframe("切抜き", "clipping", ("0%", "0 0 100% 100%"), ("50%", "30% 20% 70% 55%"), ("100%", "0 0 100% 100%"), time="3s")
OUT = keyframe("はみ出し", "translate-x", ("0%", "0"), ("50%", "60"), ("100%", "0"), time="3s")

SWAYING = "card.png,68,190,--keyframe,揺れ,--transform-origin,50%,100%"
LOOK = shell_text(
    BREATH + SWAY + HOP + SPIN + CROP + OUT,
    look_surface(0, "face0.png", "呼吸", [SWAYING])
    + look_surface(1, "face1.png", "呼吸,--keyframe,跳ね", [SWAYING])
    + look_surface(2, "face2.png", "呼吸", [
        "card.png,24,180,--keyframe,回る",
        "card.png,112,180,--keyframe,切抜き",
        "bar.png,80,124,--keyframe,はみ出し",
    ])
    + look_surface(3, "face1.png", "呼吸", [SWAYING])
    + look_surface(4, "face0.png", "呼吸", [SWAYING]).replace("\n}", "\nelement3,balloon,talk,46,146\n}")
    + "balloon.talk\n{\nsize,110,40\nfont.height,16\n}\n\n"
    # 相方の側の窓が使う番号。無いと起動の採寸が警告を出す。
    + "surface10\n{\nelement0,overlay,card.png,0,0\n}\n",
)
TILE_BLOCK = "{\nkeyframe,呼吸\nelement0,overlay,tile.png,0,0\n}\n\n"
MANY = shell_text(BREATH, "".join(f"surface{n}\n{TILE_BLOCK}" for n in range(1000)))
SHARED = shell_text(BREATH, f"surface0-999\n{TILE_BLOCK}")


def write_shell(name, pictures, text, binds=""):
    folder = HERE / name
    folder.mkdir(exist_ok=True)
    for file, picture in pictures.items():
        picture.save(folder / file, optimize=True)
    (folder / "surfaces.txt").write_text(text, encoding="utf-8", newline="\n")
    descript = f"charset,UTF-8\ntype,shell\nname,keyframe-{name}\nseriko.use_self_alpha,1\n{binds}"
    (folder / "descript.txt").write_text(descript, encoding="utf-8", newline="\n")


def main():
    pictures = images()
    assert pictures["arm.png"].getextrema()[3][1] == 128, "肩掛けが半透明でない"
    for name, text in SHELLS.items():
        assert all(picture.size == (W, H) for picture in pictures.values())
        write_shell(name, pictures, text, "sakura.bindgroup10.default,1\n")
    write_shell("look", look_images(), LOOK)
    tile = {"tile.png": hard((100, 200), DRESS, TRIM)}
    write_shell("many-surfaces", tile, MANY)
    write_shell("shared-breath", tile, SHARED)


if __name__ == "__main__":
    main()
