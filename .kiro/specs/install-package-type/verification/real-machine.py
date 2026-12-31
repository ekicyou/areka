"""パッケージの書庫の実機の確かめ（要件 8.5）。

  python real-machine.py check   根と書庫を target\\ipt\\ に作り直し、道具を点検する（窓も入力も出さない）
  python real-machine.py run     全部の場面を 1 回通す（窓を出し、SendInput でマウスを送る。机と帯が要る）

run は毎回、根と書庫を作り直してから始める。約 1 分。FAIL か STOPPED が 1 つでもあれば終了コード 1。
結果は target\\ipt\\out\\（steps.txt・areka の記録・画像）。

投げ込みは、自作の小さな窓から本物の OLE のドラッグを SendInput で行う（freeshell-install の道具を使う）。
撮るのは areka の窓の範囲だけ。キャラクターは、範囲の全部の点が areka の窓だと確かめてから画面から写す。
起こした areka だけを番号で閉じる。根・記憶・LOCALAPPDATA・TEMP は target\\ipt\\ の下へ向ける。

場面と合否（JUDGE の行）:
  a pair     起動中のゴーストへ、ゴースト 2 体のパッケージを落とす
             → 2 体とも置き場に在る・起動中のゴーストは替わらない・イベントは Begin → CompleteEx → Complete が
               1 回ずつで Reference が要件 4.2・4.4 どおり・警告の画面なし・書庫は残る
  b running  起動中のゴースト自身と、別の 1 体が入ったパッケージを落とす
             → 起動中のゴーストが新しい中身で起き直す・元からあったファイルは残る・別の 1 体も入る・
               完了のイベントは起き直した後に 1 回。窓が消えていた時間を記録する
  c partial  入るゴースト 1 体・宛先の違うシェル・扱わない種別・install.txt の無いフォルダのパッケージを落とす
             → 1 体だけ入る・警告の画面が 1 枚出て、題名と本文に全部並ぶ・断りと失敗のイベントは無い
  d boot     ゴーストの居ない置き場で、bootghost つきの initial_install.nar を写した exe の隣に置いて起こす
             → bootghost のゴーストが起きる（経路 Pointed）・2 体とも入る・initial_install.nar が消える
  e again    d と同じ根と記憶でもう一度起こす → 入れ直さず、同じゴーストが起きる（経路 Memory）
  f control  d と中身が同じで bootghost だけ無い書庫 → 既定のゴースト（emo2 の置き場）が起きる（経路 Default）
"""
import base64, ctypes as C, importlib.util, io, json, os, re, shutil, struct, subprocess, sys, threading, time, traceback, zipfile, zlib
from ctypes import wintypes as W
from pathlib import Path

WT = Path(__file__).resolve().parents[4]
# pwsh の下では利用者ごとの site-packages が見えず Pillow が無いことがある。そのときは SSP の測りで使った写しを読む。
sys.path.append(str(WT / "target/ssp-measure"))
import PIL
from PIL import Image, ImageGrab

spec = importlib.util.spec_from_file_location("fs", WT / ".kiro/specs/completed/freeshell-install/real-machine.py")
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)

BASE, OUT = WT / "target/ipt", WT / "target/ipt/out"
EXE = WT / "target/debug/areka.exe"
HELPER = WT / "target/i686-pc-windows-msvc/debug/areka-shiori-host.exe"
EMO2 = zipfile.ZipFile(WT / "vendors/sample_ghost/emo2.nar")
BALLOON = zipfile.ZipFile(WT / "vendors/sample_ghost/areka-balloon.nar")
M.BASE, M.OUT = BASE, OUT
M.COLORS = {"old": (40, 90, 230), "new": (240, 130, 20), "boot": (30, 170, 70), "default": (150, 50, 200)}
RUNNING, SAKURA = "記録ゴースト", "記録"
M.A = RUNNING
RUST_LOG = "info,kanade=trace,areka::install=debug"
note, judge, u32 = M.note, M.judge, M.u32

# ---------------------------------------------------------------- 根と書庫

def lines(*rows):
    return ("\r\n".join(("charset,UTF-8",) + rows) + "\r\n").encode()

def png(rgb, w, h):
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress((b"\0" + bytes((*rgb, 255)) * w) * h)) + chunk(b"IEND", b""))

BOOT_SCENES = "".join(f"＊{e}\n　記録：＠通常\n　相方：＠通常\n\n" for e in ("OnBoot", "OnFirstBoot", "OnGhostChanged"))

def ghost(directory, name, sakura, color, mark):
    """起動のイベントに面を出す台本だけを返し、ほかは 204 で答えるゴースト。

    areka は最初の `\\s` までシェルを出さない。インストールのイベントには答えないので、CompleteEx の後に Complete も届く。"""
    toml = EMO2.read("ghost/master/pasta.toml").decode()
    toml = toml.replace('[actor."むらさき"]', '[actor."記録"]').replace('[actor."エモ"]', '[actor."相方"]')
    assert '"記録"' in toml and '"相方"' in toml
    return {
        "install.txt": lines("type,ghost", f"name,{name}", f"directory,{directory}"),
        "mark.txt": mark.encode(),
        "ghost/master/descript.txt": lines("type,ghost", f"name,{name}", f"sakura.name,{sakura}", "kero.name,相方", "shiori,pasta.dll"),
        "ghost/master/pasta.dll": EMO2.read("ghost/master/pasta.dll"),
        "ghost/master/pasta.toml": toml.encode(),
        "ghost/master/dic/recorder.pasta": ("％記録\n　＠通常：\\s[0]\n\n％相方\n　＠通常：\\s[10]\n\n" + BOOT_SCENES).encode(),
        "shell/master/descript.txt": lines("type,shell", "name,master", "seriko.use_self_alpha,1"),
        "shell/master/surface0.png": png(M.COLORS[color], 240, 320),
        "shell/master/surface10.png": png(M.COLORS[color], 80, 100),
    }

def put(root, files):
    for rel, data in files.items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_bytes(data)

def nar(path, name, contents, *rows):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("install.txt", lines("type,package", f"name,{name}", *rows))
        for folder, files in contents.items():
            for rel, data in files.items():
                z.writestr(f"{folder}/{rel}", data)
    path_names = zipfile.ZipFile(path).namelist()
    assert len(path_names) == len(set(path_names)) and not any("\\" in n for n in path_names)
    return path

def prepare():
    shutil.rmtree(BASE, ignore_errors=True)
    for d in ("nar", "out", "bin", "bin-boot", "bin-control"):
        (BASE / d).mkdir(parents=True)
    for d in ("bin", "bin-boot", "bin-control"):
        shutil.copy2(EXE, BASE / d / "areka.exe")
        shutil.copy2(HELPER, BASE / d / "areka-shiori-host.x86.exe")
    for root in ("root", "root-boot", "root-control"):
        put(BASE / root / "balloon/areka-balloon", {n: BALLOON.read(n) for n in BALLOON.namelist() if not n.endswith("/")})
        (BASE / root / "ghost").mkdir()
    put(BASE / "root/ghost/ipt-running", ghost("ipt-running", RUNNING, SAKURA, "old", "installed before") | {"ghost/master/keep.txt": b"kept"})

    nar(BASE / "nar/pair.nar", "二体のたば", {
        "1_one": ghost("ipt-one", "一人目", "一", "new", "pair 1"), "2_two": ghost("ipt-two", "二人目", "二", "new", "pair 2")})
    nar(BASE / "nar/running.nar", "起動中を含むたば", {
        "1_running": ghost("ipt-running", RUNNING, SAKURA, "new", "from the package"),
        "2_other": ghost("ipt-other", "いっしょの一体", "同", "new", "running 2")})
    shell = {k.removeprefix("shell/master/"): v for k, v in ghost("x", "x", "x", "new", "x").items() if k.startswith("shell/")}
    nar(BASE / "nar/partial.nar", "一部だけのたば", {
        "1_ok": ghost("ipt-partial", "入る一体", "入", "new", "partial 1"),
        "2_shell": shell | {"install.txt": lines("type,shell", "name,宛先の違うシェル", "directory,ipt-shell", "accept,いないひと")},
        "3_plugin": {"install.txt": lines("type,plugin", "name,扱わない物", "directory,ipt-plugin"), "a.txt": b"a"},
        "4_plain": {"note.txt": b"no install.txt here"}})
    # 置き場 emo2 は、記憶が無いときの既定のゴースト。bootghost が無ければ必ずこちらが起きる。
    boot = {"1_default": ghost("emo2", "既定の役", "既", "default", "boot 1"),
            "2_boot": ghost("ipt-boot", "起こす役", "起", "boot", "boot 2")}
    nar(BASE / "bin-boot/initial_install.nar", "最初のたば", boot, "bootghost,ipt-boot")
    nar(BASE / "bin-control/initial_install.nar", "最初のたば", boot)

# ---------------------------------------------------------------- areka の窓だけを撮る

g32 = C.WinDLL("gdi32")
for lib, f, res, args in (
    (u32, "GetWindowDC", W.HDC, [W.HWND]), (u32, "ReleaseDC", C.c_int, [W.HWND, W.HDC]),
    (u32, "PrintWindow", W.BOOL, [W.HWND, W.HDC, W.UINT]), (u32, "PostMessageW", W.BOOL, [W.HWND, W.UINT, W.WPARAM, W.LPARAM]),
    (g32, "CreateCompatibleDC", W.HDC, [W.HDC]), (g32, "CreateCompatibleBitmap", W.HBITMAP, [W.HDC, C.c_int, C.c_int]),
    (g32, "SelectObject", W.HGDIOBJ, [W.HDC, W.HGDIOBJ]), (g32, "DeleteObject", W.BOOL, [W.HGDIOBJ]), (g32, "DeleteDC", W.BOOL, [W.HDC]),
    (g32, "GetDIBits", C.c_int, [W.HDC, W.HBITMAP, W.UINT, W.UINT, C.c_void_p, C.c_void_p, W.UINT]),
):
    getattr(lib, f).restype, getattr(lib, f).argtypes = res, args

def capture(h, rect):
    """窓 h だけの絵（PW_RENDERFULLCONTENT。後ろや手前のほかの窓は写らない）。"""
    w, ht = rect[2] - rect[0], rect[3] - rect[1]
    dc = u32.GetWindowDC(h)
    mem, bmp = g32.CreateCompatibleDC(dc), g32.CreateCompatibleBitmap(dc, w, ht)
    old = g32.SelectObject(mem, bmp)
    try:
        ok = u32.PrintWindow(h, mem, 2)
        g32.SelectObject(mem, old)
        head, buf = struct.pack("<IiiHHIIiiII", 40, w, -ht, 1, 32, 0, 0, 0, 0, 0, 0), C.create_string_buffer(w * ht * 4)
        rows = g32.GetDIBits(mem, bmp, 0, ht, buf, C.create_string_buffer(head, 40), 0)
        if not ok or rows != ht:
            raise OSError(f"PrintWindow={ok} rows={rows}/{ht}")
        return Image.frombuffer("RGB", (w, ht), buf, "raw", "BGRX", 0, 1).copy()
    finally:
        g32.DeleteObject(bmp)
        g32.DeleteDC(mem)
        u32.ReleaseDC(h, dc)

# ---------------------------------------------------------------- areka

def until(what, f, secs):
    """f が真の値を返すまで待つ（返さなければ例外）。"""
    end = time.time() + secs
    while not (got := f()):
        if time.time() > end:
            raise RuntimeError(f"{secs} 秒待っても {what} にならない")
        time.sleep(0.1)
    return got

def on_screen(w):
    """窓 w の範囲を画面から写す。範囲の点が 1 つでも w でなければ None（ほかの窓を写さない）。"""
    l, t, r, b = w["rect"]
    for i in range(12):
        for j in range(12):
            if u32.WindowFromPoint(W.POINT(l + 4 + (r - l - 9) * i // 11, t + 4 + (b - t - 9) * j // 11)) != w["h"]:
                return None
    return ImageGrab.grab((l + 4, t + 4, r - 4, b - 4), all_screens=True)

def has_picture(im):
    return any(lo != hi for lo, hi in im.getextrema())

def refs_of(line):
    """記録の `references=[…]`（Rust の Debug の綴り）を文字列の並びに戻す。"""
    text = re.search(r"references=(\[.*?\]) status=", line)[1]
    return json.loads(re.sub(r"\\u\{([0-9a-f]+)\}", lambda m: f"\\u{int(m[1], 16):04x}", text).replace("\\'", "'"))

def child_env(root):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("AREKA_", "WINTF_"))}
    prof, tmp, local = (BASE / f"{x}-{root}" for x in ("profile", "tmp", "local"))
    for d in (prof, tmp, local):
        d.mkdir(exist_ok=True)
    # AREKA_NO_ALERT は渡さない（警告の画面を本当に出す）。
    return env | {"AREKA_ROOT": str(BASE / root), "AREKA_PROFILE_DIR": str(prof), "AREKA_MCP_PORT": str(M.MCP_PORT),
                  "AREKA_REACTOR_RUNTIME": "absent", "AREKA_APP_SMOKE_EXIT_MS": "480000", "NO_COLOR": "1", "PASTA_DEBUG": "0",
                  "RUST_LOG": RUST_LOG, "LOCALAPPDATA": str(local), "TEMP": str(tmp), "TMP": str(tmp)}

class Areka(M.Areka):
    def __init__(self, tag, root, bindir):
        self.tag, self.root = tag, BASE / root
        M.wait_port()
        env = child_env(root)
        self.log = OUT / f"{tag}.log"
        self.f = open(self.log, "wb")
        self.p = subprocess.Popen([str(BASE / bindir / "areka.exe")], env=env, cwd=BASE / bindir, stdin=subprocess.DEVNULL,
                                  stdout=self.f, stderr=subprocess.STDOUT)
        note(f"{tag} pid={self.p.pid}")
        self.dialogs, self.seen = [], []
        threading.Thread(target=self.watch, daemon=True).start()

    def watch(self):
        """窓の出入りを時刻つきで残し、出た画面を撮ってから OK で閉じる。"""
        last, handled = None, {}
        while self.p.poll() is None:
            ws = M.windows(self.p.pid)
            now = sorted((w["title"], w["cls"], w["rect"]) for w in ws)
            if now != last:
                self.seen.append((time.time(), now))
                last = now
            for w in ws:
                if w["cls"] == "#32770" and w["h"] not in handled:
                    handled[w["h"]] = time.time()
                    self.dialogs.append(w["title"])
                    threading.Thread(target=self.answer, args=(w, len(self.dialogs)), daemon=True).start()
            time.sleep(0.03)

    def answer(self, w, n):
        """出た画面の絵が描けるまで待って撮り、OK で閉じる（効かなければ閉じる知らせを送る）。"""
        name = f"{self.tag}-dialog{n}.png"
        def shot():
            try:
                im = capture(w["h"], w["rect"])
            except OSError:
                return None
            return im if has_picture(im) else None
        try:
            time.sleep(0.5)  # 開く動きの途中の絵を避ける
            until("画面の絵", shot, 10).save(OUT / name)
            note(f"{self.tag} dialog title={w['title']!r} image={name}")
        except Exception as e:
            note(f"{self.tag} dialog title={w['title']!r} not captured: {e}")
        still = lambda: any(x["h"] == w["h"] for x in M.windows(self.p.pid))
        for msg, wp in ((0x466, 1), (0x466, 1), (0x10, 0)):  # TDM_CLICK_BUTTON IDOK を 2 回まで、次に WM_CLOSE
            u32.PostMessageW(w["h"], msg, wp, 0)
            try:
                until("画面が閉じた", lambda: not still(), 5)
                return
            except RuntimeError:
                note(f"{self.tag} dialog still open after msg={msg:#x}")

    def surface(self, name, ghost):
        """MCP の dump_surface の絵（まだ出ていなければ None）。"""
        try:
            for c in self.call("dump_surface", scope=0, ghost_name=ghost):
                if c.get("type") == "image":
                    raw = base64.b64decode(c["data"])
                    (OUT / f"{self.tag}-{name}.png").write_bytes(raw)
                    return Image.open(io.BytesIO(raw)).convert("RGBA")
        except (OSError, KeyError, ValueError):
            pass
        return None

    def look(self, name, ghost, title, color):
        """本体の面が color の色になるまで待ち、面の絵と、実際の画面の両方で判定する。"""
        want = M.COLORS[color]
        near = lambda p: max(abs(a - b) for a, b in zip(p, want)) <= 3
        last = []
        def right():
            im = self.surface(name, ghost)
            last[:] = [im and max(im.getcolors(1 << 24))[1]]
            return im and near(last[0])
        try:
            until("面の色", right, 40)
            judge(f"{self.tag} {name}: 面の絵が {color}", True, f"{last}")
        except RuntimeError as e:
            judge(f"{self.tag} {name}: 面の絵が {color}", False, f"{e} {last}")
        def seen():
            for w in self.char(title):
                l, t, r, b = w["rect"]
                M.aim((l + r) // 2, (t + b) // 2)
                if im := on_screen(w):
                    return im
        try:
            im = until("キャラクターの窓が前に見える", seen, 15)
            im.save(OUT / f"{self.tag}-{name}-screen.png")
            n, top = max(im.getcolors(1 << 24))
            judge(f"{self.tag} {name}: 画面の色が {color}", near(top) and n > im.width * im.height * 0.9, f"top={top} share={n / (im.width * im.height):.2f}")
        except RuntimeError as e:
            judge(f"{self.tag} {name}: 画面の色が {color}", False, str(e))

    def point(self, title):
        """落とす点。窓が前に出るまで待つ。"""
        def found():
            try:
                return super(Areka, self).point(title)
            except RuntimeError as e:
                last[:] = [str(e)]
        last = []
        try:
            return until("押せる点", found, 40)
        except RuntimeError as e:
            raise RuntimeError(f"{e} {last}") from None

    def gone(self, title, since):
        """since より後に、題 title の窓が見えなかった時間（ミリ秒）の並び。"""
        out, start = [], None
        for t, now in self.seen:
            there = any(n[0] == title and n[1] != "#32770" for n in now)
            if t > since and not there and start is None:
                start = t
            elif there and start is not None:
                out.append(round((t - start) * 1000))
                start = None
        return out + (["not back"] if start else [])

    def opened(self, name):
        self.wait("MCP: 待受を始めた")
        self.wait(M.OPENED, f'ghost="{name}"', secs=60)
        self.idle(name)

    def events(self, since=0):
        """since 行目より後の、インストールのイベント（名前と Reference）。"""
        out = []
        for l in self.log.read_text("utf-8", "replace").splitlines()[since:]:
            if 'event="shiori_request"' in l and (m := re.search(r" id=(OnInstall\w+|OnGhostTerms\w+) ", l)):
                out.append((m[1], refs_of(l)))
        return out

    def close(self):
        """利用者と同じ閉じる知らせで閉じ、残るときだけ、自分が起こしたこの番号を止める。"""
        for _ in range(3):
            if self.p.poll() is not None:
                break
            subprocess.run(["taskkill", "/PID", str(self.p.pid)], capture_output=True)
            try:
                self.p.wait(15)
            except subprocess.TimeoutExpired:
                pass
        killed = self.p.poll() is None
        if killed:
            self.p.kill()
            self.p.wait()
        self.f.close()
        judge(f"{self.tag} の終わり", self.p.returncode == 0 and not killed, f"exit={self.p.returncode} killed={killed}")
        for l in self.lines(" ERROR ") + self.lines("panicked"):
            note(f"{self.tag} ERROR {l}")

def installed(root, folder, mark):
    d = BASE / root / "ghost" / folder
    f = d / "mark.txt"
    got = f.read_text("utf-8") if f.is_file() else None
    judge(f"{root}: ghost/{folder} に入った", got == mark and (d / "ghost/master/descript.txt").is_file(), f"mark={got!r}")

def complete(archive, package, root, items):
    """要件 4.2・4.4 の並び（items は入った順の (名前, 置き場のフォルダ)）。"""
    places = [str(archive)] + [str(BASE / root / "ghost" / folder) for _, folder in items]
    names = [package] + [name for name, _ in items]
    return [("OnInstallBegin", []),
            ("OnInstallCompleteEx", ["\1".join(["package"] + ["ghost"] * len(items)), "\1".join(names), "\1".join(places)]),
            ("OnInstallComplete", ["package", package, items[0][0]])]

def drop(a, name, package, items, dialogs):
    archive = BASE / f"nar/{name}.nar"
    since, shown, t = len(a.lines("")), len(a.dialogs), time.time()
    a.drop(archive, SAKURA)
    want = complete(archive, package, "root", items)
    try:
        until("完了のイベント", lambda: any(e == "OnInstallComplete" for e, _ in a.events(since)), 30)
    except RuntimeError as e:
        note(f"{name}: {e}")
    got = a.events(since)
    judge(f"{name}: イベントと Reference", got == want, f"got={got}")
    judge(f"{name}: 警告の画面 {dialogs} 枚", len(a.dialogs) - shown == dialogs, f"{a.dialogs[shown:]}")
    judge(f"{name}: 書庫は残る", archive.exists())
    note(f"{name}: 起動中のゴーストの窓が見えなかった時間 ms={a.gone(SAKURA, t)}")
    return since, t

# ---------------------------------------------------------------- 場面

def scene_pair(a):
    drop(a, "pair", "二体のたば", [("一人目", "ipt-one"), ("二人目", "ipt-two")], 0)
    installed("root", "ipt-one", "pair 1")
    installed("root", "ipt-two", "pair 2")
    a.look("pair", RUNNING, SAKURA, "old")
    judge("pair: 起きたゴーストは 1 体のまま", len(a.lines(M.OPENED)) == 1)

def scene_running(a):
    opened = len(a.lines(M.OPENED))
    _, t = drop(a, "running", "起動中を含むたば", [(RUNNING, "ipt-running"), ("いっしょの一体", "ipt-other")], 0)
    installed("root", "ipt-running", "from the package")
    installed("root", "ipt-other", "running 2")
    judge("running: 元からあったファイルが残る", (BASE / "root/ghost/ipt-running/ghost/master/keep.txt").is_file())
    a.look("running", RUNNING, SAKURA, "new")
    log = a.log.read_text("utf-8", "replace").splitlines()
    back = [i for i, l in enumerate(log) if M.OPENED in l]
    done = [i for i, l in enumerate(log) if 'event="shiori_request"' in l and " id=OnInstallCompleteEx " in l]
    judge("running: 1 回だけ起き直し、その後に完了が届く", len(back) == opened + 1 and done[-1] > back[-1], f"opened_lines={back} complete_lines={done}")
    judge("running: 窓が消えて戻る", "not back" not in (g := a.gone(SAKURA, t)) and len(g) > 0, f"ms={g}")

def scene_partial(a):
    drop(a, "partial", "一部だけのたば", [("入る一体", "ipt-partial")], 1)
    installed("root", "ipt-partial", "partial 1")
    judge("partial: 入らない物が置き場に無い", not list((BASE / "root").rglob("ipt-shell")) + list((BASE / "root").rglob("ipt-plugin")) + list((BASE / "root").rglob("4_plain")))
    line = (a.lines('event="install_warning_dialog"') or [""])[-1]
    for part in ("インストールの警告 - 一部だけのたば", "partial.nar", "入る一体", "宛先の違うシェル", "いないひと", "3_plugin", "4_plain", "suppressed=false"):
        judge(f"partial: 警告に {part}", part in line)
    note(f"partial: {line}")

def scene_boot(a, name, title, folder, color, route):
    a.opened(name)
    line = (a.lines('event="ghost_resolved"') or [""])[-1]
    judge(f"{a.tag}: 起動のゴースト {folder}（{route}）", f"route={route}" in line and folder in line and len(a.lines(M.OPENED)) == 1, line)
    a.look("boot", name, title, color)

def scene_first(a, root, bindir):
    installed(root, "emo2", "boot 1")
    installed(root, "ipt-boot", "boot 2")
    judge(f"{a.tag}: initial_install.nar が消えた", not (BASE / bindir / "initial_install.nar").exists())
    judge(f"{a.tag}: ゴーストへインストールのイベントを送らない", a.events() == [], f"{a.events()}")
    judge(f"{a.tag}: 画面は出ない", a.dialogs == [], f"{a.dialogs}")
    for l in a.lines('event="startup_'):
        note(f"{a.tag} {l}")

def session(tag, root, bindir, *steps):
    a = Areka(tag, root, bindir)
    try:
        for f in steps:
            try:
                f(a)
            except Exception:
                note(f"STOPPED {tag} " + traceback.format_exc())
    finally:
        a.close()

def ready():
    """最初の areka を起こす直前までの準備（check と run の両方が通る）。"""
    print(sys.executable, "PIL", PIL.__version__, PIL.__file__, flush=True)
    u32.SetProcessDpiAwarenessContext(C.c_void_p(-4))
    M.preflight()
    M.desk_ready()
    if w := M.elevated_windows():
        raise SystemExit(f"管理者の窓が開いている（前面に来ると入力が捨てられる）: {w}")
    prepare()
    M.wait_port()

def left_over():
    r = subprocess.run(["pwsh", "-NoProfile", "-Command", "Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -like \"$env:IPT\\*\" } | ForEach-Object { \"$($_.ProcessId) $($_.Name)\" }; 'listed'"],
                       env=dict(os.environ, IPT=str(BASE)), capture_output=True, text=True)
    judge("起こしたプロセスが残らない", r.stdout.split() == ["listed"], r.stdout + r.stderr)

def run():
    ready()
    try:
        session("drops", "root", "bin", lambda a: a.opened(RUNNING), lambda a: a.look("first", RUNNING, SAKURA, "old"), scene_pair, scene_running, scene_partial)
        session("boot", "root-boot", "bin-boot", lambda a: scene_boot(a, "起こす役", "起", "ipt-boot", "boot", "Pointed"),
                lambda a: scene_first(a, "root-boot", "bin-boot"),
                lambda a: judge("boot: bootghost で選んだ記録", bool(a.lines('event="startup_bootghost_chosen"', "ipt-boot"))))
        session("again", "root-boot", "bin-boot", lambda a: scene_boot(a, "起こす役", "起", "ipt-boot", "boot", "Memory"),
                lambda a: judge("again: 入れ直さない", not a.lines('event="startup_install_started"')))
        session("control", "root-control", "bin-control", lambda a: scene_boot(a, "既定の役", "既", "emo2", "default", "Default"),
                lambda a: scene_first(a, "root-control", "bin-control"))
        left_over()
    finally:
        bad = sum(" JUDGE FAIL " in n or " STOPPED " in n for n in M.NOTES)
        note(f"PASS={sum(' JUDGE PASS ' in n for n in M.NOTES)} FAIL_OR_STOPPED={bad}")
        (OUT / "steps.txt").write_text("\n".join(M.NOTES) + "\n", "utf-8")
    return int(bool(bad))

class Fake(Areka):
    """areka を起こさず、期待どおりの置き場と記録を自分で作って、場面の判定のコードを通す。"""
    def __init__(self, tag, root, bindir):
        self.tag, self.root, self.log, self.dialogs, self.seen = tag, root, OUT / f"fake-{tag}.log", [], []
        self.log.write_text("", "utf-8")
    def look(self, *_): pass
    def idle(self, *_): pass
    def wait(self, *needles, **_):
        assert self.lines(*needles), needles
    def say(self, *rows):
        with self.log.open("a", encoding="utf-8") as f:
            f.writelines(r + "\n" for r in rows)
    def unpack(self, archive, *folders):
        z = zipfile.ZipFile(archive)
        for f in folders:
            d = re.search("directory,(.+?)\r", z.read(f"{f}/install.txt").decode())[1]
            put(BASE / self.root / "ghost" / d, {n[len(f) + 1:]: z.read(n) for n in z.namelist() if n.startswith(f + "/")})
    def drop(self, archive, title):
        items = {"pair": [("一人目", "ipt-one"), ("二人目", "ipt-two")], "running": [(RUNNING, "ipt-running"), ("いっしょの一体", "ipt-other")],
                 "partial": [("入る一体", "ipt-partial")]}[archive.stem]
        self.unpack(archive, *{"pair": ["1_one", "2_two"], "running": ["1_running", "2_other"], "partial": ["1_ok"]}[archive.stem])
        there, t = [(SAKURA, "x", (0, 0, 9, 9))], time.time()
        if archive.stem == "running":
            self.seen += [(t + 0.01, []), (t + 0.51, there)]
            self.say(M.OPENED)
        if archive.stem == "partial":
            self.dialogs.append("x")
            self.say('event="install_warning_dialog" インストールの警告 - 一部だけのたば partial.nar 入る一体 宛先の違うシェル いないひと 3_plugin 4_plain suppressed=false')
        package = re.search("name,(.+?)\r", zipfile.ZipFile(archive).read("install.txt").decode())[1]
        for name, refs in complete(archive, package, "root", items):
            self.say(f'event="shiori_request" method=GET id={name} references={json.dumps(refs, ensure_ascii=False).replace(chr(92) + "u0001", chr(92) + "u{1}")} status=""')

def check_scenes():
    first = len(M.NOTES)
    a = Fake("drops", "root", "bin")
    a.say("MCP: 待受を始めた", f'{M.OPENED} ghost="{RUNNING}"')
    a.opened(RUNNING)
    for f in (scene_pair, scene_running, scene_partial):
        f(a)
    b = Fake("boot", "root-boot", "bin-boot")
    nar_file = BASE / "bin-boot/initial_install.nar"
    b.unpack(nar_file, "1_default", "2_boot")
    nar_file.unlink()
    b.say("MCP: 待受を始めた", f'{M.OPENED} ghost="起こす役"', 'event="ghost_resolved" route=Pointed ipt-boot', 'event="startup_bootghost_chosen" ipt-boot')
    scene_boot(b, "起こす役", "起", "ipt-boot", "boot", "Pointed")
    scene_first(b, "root-boot", "bin-boot")
    left_over()
    judged = [n for n in M.NOTES[first:] if " JUDGE " in n]
    assert judged and not any(" JUDGE FAIL " in n for n in judged)
    print("fake scenes ok:", len(judged), "judged")

def check_look():
    """look・point の待ちと色の判定を、にせの答えで通す（窓も入力も使わない）。"""
    global on_screen
    a = Fake("look", "root", "bin")
    raw = png(M.COLORS["new"], 24, 32)
    asked = []
    def call(tool, **_):
        asked.append(tool)
        return [{"type": "image", "data": base64.b64encode(raw).decode()}] if len(asked) > 2 else [{"type": "text", "text": "none"}]
    a.call, a.char = call, lambda _: [{"h": 1, "rect": (0, 0, 24, 32)}]
    real, aim, point = on_screen, M.aim, M.Areka.point
    first, tries = len(M.NOTES), []
    def late(self, title):
        tries.append(1)
        if len(tries) < 3:
            raise RuntimeError("not yet")
        return 1, 2, 3
    try:
        on_screen, M.aim, M.Areka.point = lambda _: Image.open(io.BytesIO(raw)).convert("RGB"), lambda *_: None, late
        Areka.look(a, "x", "g", "t", "new")
        assert a.point("t") == (1, 2, 3)
    finally:
        on_screen, M.aim, M.Areka.point = real, aim, point
    assert sum(" JUDGE PASS " in n for n in M.NOTES[first:]) == 2 and len(asked) == 3, M.NOTES[first:]
    assert ImageGrab.grab((0, 0, 2, 2), all_screens=True).size == (2, 2) and not has_picture(Image.new("RGB", (4, 4)))
    print("look ok")

def check():
    ready()
    for f in sorted(BASE.rglob("*.nar")):
        z = zipfile.ZipFile(f)
        assert z.testzip() is None
        print(f.relative_to(BASE), f.stat().st_size, z.read("install.txt").decode().split())
    line = r'x event="shiori_request" method=GET id=OnInstallCompleteEx references=["package\u{1}ghost", "it\'s", "C:\\a\u{1}C:\\b"] status="" sender="x"'
    assert refs_of(line) == ["package\1ghost", "it's", "C:\\a\1C:\\b"], refs_of(line)
    # 撮る道だけを通す（デスクトップの窓を相手にし、絵は残さない）。
    r = W.RECT()
    u32.GetShellWindow.restype = W.HWND
    u32.GetWindowRect(h := u32.GetShellWindow(), C.byref(r))
    size = capture(h, (r.left, r.top, r.right, r.bottom)).size
    print("capture ok", size)
    # 窓を出さない --offline-dump で、自作のゴーストの絵が読めることと、写した exe が動くことを見る。
    env = child_env("root") | {"AREKA_NO_ALERT": "1", "AREKA_MCP_PORT": "0"}
    (BASE / "dump").mkdir()
    d = subprocess.run([str(BASE / "bin/areka.exe"), "--offline-dump", str(BASE / "root/ghost/ipt-running"), "--dump-surface-list", "0,10",
                        "--dump-output-dir", str(BASE / "dump/png")], env=env, cwd=BASE / "dump", capture_output=True, timeout=120)
    pngs = sorted((BASE / "dump/png").glob("*.png"))
    assert d.returncode == 0 and len(pngs) == 2, (d.stdout + d.stderr).decode("utf-8", "replace")[-1500:]
    for p in pngs:
        assert {c for _, c in Image.open(p).convert("RGBA").getcolors(1 << 24) if c[3]} == {M.COLORS["old"] + (255,)}, p
    print("offline dump ok", [Image.open(p).size for p in pngs])
    print("drag source:", M.drag_source("x", dry=True).communicate()[0].strip())
    ghosts = {f"{f.parent.name}/{f.stem}/{c}": (f, c) for f in BASE.rglob("*.nar") for c in {n.split("/")[0] for n in zipfile.ZipFile(f).namelist() if n.endswith("ghost/master/pasta.dll")}}
    answers = {}
    for n, (f, c) in {"running now": (None, None), **ghosts}.items():
        g = BASE / "dump/ghosts" / re.sub(r"\W", "_", f"{f and f.parent.name}_{n}")
        if f:
            z = zipfile.ZipFile(f)
            put(g, {k[len(c) + 1:]: z.read(k) for k in z.namelist() if k.startswith(c + "/")})
        else:
            shutil.copytree(BASE / "root/ghost/ipt-running", g)
        r = subprocess.run([str(Path(os.environ["SystemRoot"]) / "SysWOW64/WindowsPowerShell/v1.0/powershell.exe"), "-NoProfile", "-ExecutionPolicy", "Bypass",
                            "-File", str(Path(__file__).with_name("shiori-answer.ps1")), str(g / "ghost/master")], capture_output=True, timeout=60, creationflags=0x08000000)
        out = r.stdout.decode("cp932", "replace").splitlines()
        assert r.returncode == 0 and out[0] == "load: True", (out, r.stderr[-800:])
        got = dict(l.split(" -> ", 1) for l in out if " -> " in l)
        for e, a in got.items():
            boot = e in ("OnBoot", "OnFirstBoot", "OnGhostChanged")
            assert ("200 OK" in a and "\\s[0]" in a and "\\s[10]" in a) if boot else "204" in a, (n, e, a)
        im = Image.open(g / "shell/master/surface0.png")
        assert im.mode == "RGBA" and im.getchannel("A").getextrema() == (255, 255), n
        answers[got["OnBoot"]] = answers.get(got["OnBoot"], 0) + 1
    print("ghost answers ok (OnBoot -> ghosts):", answers, "/ install events -> 204")
    check_scenes()
    check_look()
    print("check ok")

if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit({"check": check, "run": run}[sys.argv[1]]())
