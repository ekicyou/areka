"""測る検体のシェル 5 つ（絵と surfaces.txt・descript.txt）を、このファイルの隣に作り直す。

使い方: python generate.py（Pillow が要る）。絵は 5 つで同じバイト列になる。
"""

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
W, H = 382, 547  # emo2 の立ち絵と同じ大きさ
FAR = (max(W, H) + 1) // 2  # 外形の長い辺の半分
SS = 4  # 縁をなめらかにするために大きく描いて縮める倍率

SKIN, HAIR, DRESS, TRIM, INK = "#f6d3bc", "#3f6f73", "#d9a441", "#f4ead2", "#2b2333"


def paint(shapes):
    image = Image.new("RGBA", (W * SS, H * SS))
    draw = ImageDraw.Draw(image)
    for kind, xy, fill in shapes:
        if kind == "polygon":
            draw.polygon([(x * SS, y * SS) for x, y in xy], fill=fill)
        else:
            getattr(draw, kind)([v * SS for v in xy], fill=fill)
    return image.resize((W, H), Image.BOX)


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


def keyframe(name, target, *frames, extra=()):
    rows = [f"target,{target}", "time,4s", "iteration-count,infinite", "easing,ease-in-out", *extra]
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


def main():
    pictures = images()
    assert pictures["arm.png"].getextrema()[3][1] == 128, "肩掛けが半透明でない"
    for name, text in SHELLS.items():
        folder = HERE / name
        folder.mkdir(exist_ok=True)
        for file, picture in pictures.items():
            assert picture.size == (W, H)
            picture.save(folder / file, optimize=True)
        (folder / "surfaces.txt").write_text(text, encoding="utf-8", newline="\n")
        descript = f"charset,UTF-8\ntype,shell\nname,keyframe-{name}\nseriko.use_self_alpha,1\nsakura.bindgroup10.default,1\n"
        (folder / "descript.txt").write_text(descript, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
