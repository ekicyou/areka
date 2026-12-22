"""フリーシェルの実機の確かめ（材料づくり・通しの走り・所要の計測）。

  python real-machine.py prepare   材料と根を target\\fs\\ に作る（窓は出ない）
  python real-machine.py check     材料と道具の自己点検（窓も入力も無く、areka も起こさない）
  python real-machine.py dump      areka が自作のシェルを読めるかの点検（areka を窓なしで起こす）
  python real-machine.py smoke        短い確かめだけ
  python real-machine.py functional   短い確かめ → 通ればそのまま通しの走り
  python real-machine.py timing       所要の計測（静かな機械で）

下の 3 つは窓を出し、SendInput でマウスとキーを送る（机が要る）。smoke・functional の前には prepare。
FAIL か途中の停止が 1 つでもあれば終了コードは 1。

areka は release の実行ファイル。根・記憶・LOCALAPPDATA・TEMP はすべて target\\fs\\ の下へ向ける。
"""
import base64, contextlib, ctypes as C, datetime, hashlib, http.server, io, json, os, re, shutil
import socket, subprocess, sys, threading, time, traceback, urllib.request, zipfile
from ctypes import wintypes as W
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageGrab

WT = Path(__file__).resolve().parents[4]
TARGET = WT / "target"
BASE = TARGET / "fs"
OUT = BASE / "out"
EXE = TARGET / "release" / "areka.exe"
HELPER = TARGET / "i686-pc-windows-msvc" / "release" / "areka-shiori-host.exe"
SAMPLES = TARGET / "nar-samples" / "manual"
MCP_PORT, HTTP_PORT = 9873, 9874
A_DIR = "konnoyayame"
A, B = "はろーYAYAわーるど", "ややめ二号"
A_WIN, B_WIN = "紺野ややめ", "ややめ弐"
GOWN, APRON = "青いガウン", "緑のエプロン"
BULK = 300
COLORS = {"gown1": (40, 90, 230), "gown2": (240, 130, 20), "apron1": (30, 170, 70), "apron2": (150, 50, 200)}
RUST_LOG = "info,kanade=info,areka::menu=debug,areka::install=debug,areka::update=debug,areka_session=debug,areka_runtime=info"

# ---------------------------------------------------------------- 材料

def shell_files(key, label, directory, name, id_, head, home=True):
    """シェル 1 つ分のファイル（名前 → バイト列）。"""
    files = {
        "install.txt": f"charset,UTF-8\r\n{head}\r\nname,{name}\r\ndirectory,{directory}\r\n",
        "descript.txt": f"charset,UTF-8\r\ntype,shell\r\nname,{name}\r\nid,{id_}\r\nseriko.use_self_alpha,1\r\n"
        + (f"homeurl,http://127.0.0.1:{HTTP_PORT}/{directory}/\r\n" if home else ""),
        "surfaces.txt": "charset,UTF-8\r\ndescript\r\n{\r\nversion,1\r\n}\r\n",
    }
    files = {k: v.encode("utf-8") for k, v in files.items()}
    for ids, size in ((range(8), (260, 390)), ((10, 11), (200, 200))):
        for i in ids:
            im = Image.new("RGBA", size, (0, 0, 0, 0))
            d = ImageDraw.Draw(im)
            d.rounded_rectangle((4, 4, size[0] - 5, size[1] - 5), 40, fill=COLORS[key] + (255,))
            d.text((size[0] // 2, size[1] // 2), f"{label}\n{i}", fill="white", anchor="mm", align="center",
                   font=ImageFont.load_default(size=36))
            buf = io.BytesIO()
            im.save(buf, "PNG")
            files[f"surface{i}.png"] = buf.getvalue()
    return files

def write_files(folder, files):
    folder.mkdir(parents=True)
    for n, b in files.items():
        (folder / n).write_bytes(b)

def write_nar(path, files):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for n, b in files.items():
            z.writestr(n, b)

def prepare():
    if BASE.exists():
        shutil.rmtree(BASE)
    (BASE / "nar").mkdir(parents=True)
    free, plain = "type,freeshell", "type,shell"
    gown = lambda k, l: shell_files(k, l, "fs-gown", GOWN, "fs-gown-id", free)
    apron = lambda k, l: shell_files(k, l, "fs-apron", APRON, "fs-apron-id", plain)
    write_nar(BASE / "nar/fs-gown.nar", gown("gown1", "GOWN v1"))
    write_nar(BASE / "nar/fs-apron.nar", apron("apron1", "APRON v1"))
    write_nar(BASE / "nar/fs-hidden.nar", shell_files("apron1", "HIDDEN", "fs-hidden", "隠れるシェル", "fs-hidden-id", free))
    write_nar(BASE / "nar/fs-renamed.nar", shell_files("gown2", "RENAMED", "fs-gown", "名前の変わったガウン", "fs-apron-id", free))
    # 片方は updates2.dau、もう片方は updates.txt（updates2.dau は 404）。
    for d, files, manifest, prefix in (("fs-gown", gown("gown2", "GOWN v2"), "updates2.dau", ""),
                                       ("fs-apron", apron("apron2", "APRON v2"), "updates.txt", "file,")):
        write_files(BASE / "www" / d, files)
        lines = [f"{prefix}{n}\x01{hashlib.md5(b).hexdigest()}\x01size={len(b)}\x01\r\n" for n, b in files.items()]
        (BASE / "www" / d / manifest).write_bytes(("charset,UTF-8\r\n" * bool(prefix) + "".join(lines)).encode())

    for root in ("root", "root0", "root300"):
        r = BASE / root
        for i, folder in enumerate(["konnoyayame", "konnoyayame2"] if root == "root" else ["konnoyayame"]):
            g = r / "ghost" / folder
            shutil.copytree(SAMPLES / "konnoyayame/ghost/konnoyayame", g)
            # 本物の配布元へ更新を取りに行かせない。
            for f in g.rglob("yaya_homeurl.dic"):
                f.write_bytes(b"// removed for the test\r\n")
            if i:
                p = g / "ghost/master/descript.txt"
                p.write_text(p.read_text("utf-8").replace(A, B).replace(A_WIN, B_WIN), "utf-8")
        shutil.copytree(SAMPLES / "areka-balloon/balloon/areka-balloon", r / "balloon/areka-balloon")
    # ゴーストの中の同じ名前のシェル（最上位の fs-hidden を隠す相手）。
    write_files(BASE / "root/ghost/konnoyayame/shell/fs-hidden",
                shell_files("apron1", "INNER", "fs-hidden", "中のシェル", "x", plain, home=False))
    bulk = shell_files("gown1", "BULK", "d", "n", "i", free, home=False)
    for i in range(BULK):
        n = f"fs-bulk-{i:03}"
        bulk["descript.txt"] = f"charset,UTF-8\r\ntype,shell\r\nname,シェル{i:03}\r\nid,{n}\r\nseriko.use_self_alpha,1\r\n".encode()
        bulk["install.txt"] = f"charset,UTF-8\r\n{free}\r\nname,シェル{i:03}\r\ndirectory,{n}\r\n".encode()
        write_files(BASE / "root300/shell" / n, bulk)
    for d in ("bin", "out"):
        (BASE / d).mkdir()
    shutil.copy2(EXE, BASE / "bin/areka.exe")
    shutil.copy2(HELPER, BASE / "bin/areka-shiori-host.x86.exe")
    print("prepared", BASE)

# ---------------------------------------------------------------- 画面と入力

u32 = C.WinDLL("user32", use_last_error=True)
u32.SetProcessDpiAwarenessContext.argtypes = [C.c_void_p]
for f, res, args in (
    ("WindowFromPoint", W.HWND, [W.POINT]), ("SendMessageW", C.c_ssize_t, [W.HWND, W.UINT, W.WPARAM, W.LPARAM]),
    ("GetWindow", W.HWND, [W.HWND, W.UINT]), ("GetForegroundWindow", W.HWND, []),
    ("GetSubMenu", W.HMENU, [W.HMENU, C.c_int]), ("GetMenuItemCount", C.c_int, [W.HMENU]),
    ("GetMenuState", W.UINT, [W.HMENU, W.UINT, W.UINT]),
    ("GetMenuStringW", C.c_int, [W.HMENU, W.UINT, W.LPWSTR, C.c_int, W.UINT]),
    ("GetMenuItemRect", W.BOOL, [W.HWND, W.HMENU, W.UINT, C.POINTER(W.RECT)]),
    ("GetWindowRect", W.BOOL, [W.HWND, C.POINTER(W.RECT)]), ("IsWindowVisible", W.BOOL, [W.HWND]),
    ("GetWindowTextW", C.c_int, [W.HWND, W.LPWSTR, C.c_int]), ("GetClassNameW", C.c_int, [W.HWND, W.LPWSTR, C.c_int]),
    ("GetWindowThreadProcessId", W.DWORD, [W.HWND, C.POINTER(W.DWORD)]), ("GetCursorPos", W.BOOL, [C.POINTER(W.POINT)]),
):
    fn = getattr(u32, f)
    fn.restype, fn.argtypes = res, args
ENUM = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
u32.EnumWindows.argtypes = [ENUM, W.LPARAM]

class MI(C.Structure):
    _fields_ = [("dx", W.LONG), ("dy", W.LONG), ("data", W.DWORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]
class KI(C.Structure):
    _fields_ = [("vk", W.WORD), ("scan", W.WORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]
class IU(C.Union):
    _fields_ = [("mi", MI), ("ki", KI)]
class INPUT(C.Structure):
    _fields_ = [("type", W.DWORD), ("u", IU)]
u32.SendInput.argtypes = [W.UINT, C.POINTER(INPUT), C.c_int]

def send(inp):
    if u32.SendInput(1, C.byref(inp), C.sizeof(INPUT)) != 1:
        raise RuntimeError(f"SendInput refused lasterr={C.get_last_error()}")

def mouse(x, y, flags=0):
    vx, vy, vw, vh = (u32.GetSystemMetrics(i) for i in (76, 77, 78, 79))
    i = INPUT(0)
    i.u.mi = MI(round((x - vx) * 65535 / (vw - 1)), round((y - vy) * 65535 / (vh - 1)), 0, 0xC001 | flags, 0, 0)
    send(i)

LDOWN, LUP, RDOWN, RUP = 2, 4, 8, 16

def key(vk):
    for f in (0, 2):
        i = INPUT(1)
        i.u.ki = KI(vk, 0, f, 0, 0)
        send(i)

def windows(pid):
    out = []
    def each(h, _):
        p = W.DWORD()
        u32.GetWindowThreadProcessId(h, C.byref(p))
        if p.value == pid and u32.IsWindowVisible(h):
            t, c, r = C.create_unicode_buffer(256), C.create_unicode_buffer(64), W.RECT()
            u32.GetWindowTextW(h, t, 256)
            u32.GetClassNameW(h, c, 64)
            u32.GetWindowRect(h, C.byref(r))
            out.append(dict(h=h, title=t.value, cls=c.value, owned=bool(u32.GetWindow(h, 4)),
                            rect=(r.left, r.top, r.right, r.bottom)))
        return True
    u32.EnumWindows(ENUM(each), 0)
    return out

k32, adv = C.WinDLL("kernel32", use_last_error=True), C.WinDLL("advapi32", use_last_error=True)
k32.OpenProcess.restype, k32.OpenProcess.argtypes = W.HANDLE, [W.DWORD, W.BOOL, W.DWORD]
k32.CloseHandle.argtypes = [W.HANDLE]
adv.OpenProcessToken.argtypes = [W.HANDLE, W.DWORD, C.POINTER(W.HANDLE)]
adv.GetTokenInformation.argtypes = [W.HANDLE, C.c_int, C.c_void_p, W.DWORD, C.POINTER(W.DWORD)]
u32.IsIconic.argtypes = [W.HWND]

def elevated(pid):
    """管理者として動いているか（調べられない相手もそうとみなす）。"""
    h, tok, v, n = k32.OpenProcess(0x1000, False, pid), W.HANDLE(), W.DWORD(), W.DWORD()
    if not h:
        return True
    try:
        if not adv.OpenProcessToken(h, 8, C.byref(tok)):
            return True
        try:
            return not adv.GetTokenInformation(tok, 20, C.byref(v), 4, C.byref(n)) or bool(v.value)
        finally:
            k32.CloseHandle(tok)
    finally:
        k32.CloseHandle(h)

def describe(h):
    p, t, c = W.DWORD(), C.create_unicode_buffer(256), C.create_unicode_buffer(64)
    u32.GetWindowThreadProcessId(h, C.byref(p))
    u32.GetWindowTextW(h, t, 256)
    u32.GetClassNameW(h, c, 64)
    return dict(hwnd=h, pid=p.value, title=t.value, cls=c.value, elevated=bool(p.value) and elevated(p.value))

def elevated_windows():
    """最小化していない、管理者の窓。前面に来ると、こちらの SendInput は何の知らせも無く捨てられる。"""
    out = []
    def each(h, _):
        r = W.RECT()
        u32.GetWindowRect(h, C.byref(r))
        if u32.IsWindowVisible(h) and not u32.IsIconic(h) and r.right > r.left and r.bottom > r.top:
            d = describe(h)
            if d["elevated"] and d["title"]:
                out.append(d)
        return True
    u32.EnumWindows(ENUM(each), 0)
    return out

def aim(x, y):
    """ポインタを運び、入力が捨てられていないことを確かめる。"""
    fg = describe(u32.GetForegroundWindow())
    if fg["elevated"]:
        raise RuntimeError(f"前面が管理者の窓なので入力が届かない: {fg}")
    mouse(x, y)
    time.sleep(0.12)
    pt = W.POINT()
    u32.GetCursorPos(C.byref(pt))
    if max(abs(pt.x - x), abs(pt.y - y)) > 2:
        raise RuntimeError(f"ポインタが動かない: 頼んだ点 {x},{y} 今 {pt.x},{pt.y} 前面 {fg}")

def desk_ready():
    running = W.BOOL()
    u32.SystemParametersInfoW(0x72, 0, C.byref(running), 0)
    if running.value or not u32.GetForegroundWindow():
        raise RuntimeError("画面がロック中かスクリーンセーバー中")

DRAG = r"""
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form -Property @{ FormBorderStyle='None'; StartPosition='Manual'; TopMost=$true; ShowInTaskbar=$false; BackColor='Gold' }
$f.Location = New-Object Drawing.Point 200,300; $f.Size = New-Object Drawing.Size 160,100
$l = New-Object Windows.Forms.Label -Property @{ Text='drag source'; Dock='Fill' }; $f.Controls.Add($l)
$l.Add_MouseDown({ $d = New-Object Windows.Forms.DataObject; $d.SetData('FileDrop', [string[]]@($env:FS_DROP))
  $e = $f.DoDragDrop($d, 'Copy,Move'); [Console]::Out.WriteLine("effect=$e"); $f.Close() })
if ($env:FS_DRY) { 'dry ok'; exit }
[void]$f.ShowDialog()
"""

def drag_source(path, dry=False):
    enc = base64.b64encode(DRAG.encode("utf-16-le")).decode()
    env = dict(os.environ, FS_DROP=str(path), **({"FS_DRY": "1"} if dry else {}))
    return subprocess.Popen(["pwsh", "-NoProfile", "-STA", "-EncodedCommand", enc], env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, creationflags=0x08000000)

BANNER = """
import tkinter as t
r=t.Tk(); r.overrideredirect(1); r.attributes('-topmost',1)
w=r.winfo_screenwidth(); r.geometry(f'{w//2}x44+{w//4}+0')
t.Label(r,text='実機テスト中（areka）: マウスとキーボードに触らないでください',bg='#c00000',fg='white',font=('Meiryo',14)).pack(fill='both',expand=1)
r.mainloop()
"""

# ---------------------------------------------------------------- areka

NOTES = []

def note(s):
    line = f"{datetime.datetime.now(datetime.UTC):%H:%M:%S.%f} {s}"
    NOTES.append(line)
    print(line, flush=True)

def judge(name, ok, detail=""):
    note(f"JUDGE {'PASS' if ok else 'FAIL'} {name}: {detail}")

class Areka:
    def __init__(self, tag, root, exit_ms, ghost=None):
        self.tag, self.root = tag, root
        wait_port()
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("AREKA_", "WINTF_"))}
        prof, tmp, local = (BASE / f"{x}-{root.name}" for x in ("profile", "tmp", "local"))
        for d in (prof, tmp, local):
            d.mkdir(exist_ok=True)
        env |= {"AREKA_ROOT": str(root), "AREKA_PROFILE_DIR": str(prof), "AREKA_MCP_PORT": str(MCP_PORT),
                "AREKA_NO_ALERT": "1", "AREKA_REACTOR_RUNTIME": "absent", "AREKA_APP_SMOKE_EXIT_MS": str(exit_ms),
                "NO_COLOR": "1", "PASTA_DEBUG": "0", "RUST_LOG": RUST_LOG,
                "LOCALAPPDATA": str(local), "TEMP": str(tmp), "TMP": str(tmp)}
        self.log = OUT / f"{tag}.log"
        self.f = open(self.log, "wb")
        self.t0 = time.time()
        self.p = subprocess.Popen([str(BASE / "bin/areka.exe"), *(["--ghost", ghost] if ghost else [])], env=env, cwd=BASE / "bin", stdin=subprocess.DEVNULL,
                                  stdout=self.f, stderr=subprocess.STDOUT)
        note(f"{tag} pid={self.p.pid} ghost={ghost}")

    def boot(self, *ghosts):
        """待ち受けと、名指しのゴーストの窓がそろうまで待つ。別のゴーストが起きたらそこで止まる。"""
        self.wait("MCP: 待受を始めた")
        for g in ghosts:
            self.wait(OPENED, f'ghost="{g}"', secs=60)
        for g in ghosts:
            self.idle(g)

    def lines(self, *needles):
        return [l for l in self.log.read_text("utf-8", "replace").splitlines() if all(n in l for n in needles)]

    def wait(self, *needles, seen=0, secs=30, must=True):
        """needles をすべて含む行が seen 本を超えるまで待ち、新しい行を返す（出なければ例外。must=False なら None）。"""
        end = time.time() + secs
        while time.time() < end:
            ls = self.lines(*needles)
            if len(ls) > seen:
                return ls[seen]
            if self.p.poll() is not None:
                break
            time.sleep(0.05)
        if must:
            raise RuntimeError(f"{self.tag} not seen in {secs}s: {needles} exit={self.p.poll()}")
        return None

    def call(self, tool, **args):
        body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).encode()
        req = urllib.request.Request(f"http://127.0.0.1:{MCP_PORT}/api/mcp/v1", body,
                                     {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"})
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(req, timeout=40) as r:
            res = json.load(r)
        return res["result"]["content"] if "result" in res else [{"type": "text", "text": json.dumps(res)}]

    def text(self, tool, **args):
        try:
            return " ".join(c.get("text", "") for c in self.call(tool, **args))
        except OSError as e:
            return f"<{e}>"

    def idle(self, ghost, secs=45):
        """台詞が 2 回続けて止まっているまで待つ。"""
        end, quiet = time.time() + secs, 0
        while time.time() < end and quiet < 2:
            s = self.text("get_status", ghost_name=ghost)
            quiet = 0 if re.search(r"talking|busy|<|not |No ", s) else quiet + 1
            time.sleep(0.4)
        if quiet < 2:
            if "talking" not in s and "busy" not in s:
                raise RuntimeError(f"{ghost} の様子が取れない: {s!r}")
            note(f"idle timeout {ghost}: {s!r}")

    def script(self, ghost, script):
        for _ in range(30):
            r = self.text("sakurascript", script=script, ghost_name=ghost)
            if "cannot accept a script now" not in r:
                break
            time.sleep(1)
        note(f"{self.tag} script {ghost} {script} -> {r!r}")

    def look(self, name, ghost, want=None):
        """表示中の絵を PNG に残し、いちばん多い色が want の色かを判定する。"""
        for c in self.call("dump_surface", scope=0, ghost_name=ghost):
            if c.get("type") == "image":
                raw = base64.b64decode(c["data"])
                (OUT / f"{self.tag}-{name}.png").write_bytes(raw)
                im = Image.open(io.BytesIO(raw)).convert("RGBA")
                n, top = max((n, p) for n, p in im.getcolors(1 << 24) if p[3] == 255)
                sha = hashlib.sha256(im.tobytes()).hexdigest()[:16]
                near = {k for k, v in COLORS.items() if max(abs(a - b) for a, b in zip(v, top)) <= 3}
                ok = near == {want} if want else not near
                judge(f"{self.tag} {name} の姿 {want or 'ゴーストの元のシェル'}", ok, f"size={im.size} top={top[:3]} sha={sha}")
                return sha
        judge(f"{self.tag} {name} の姿", False, "dump_surface が絵を返さない")

    def shot(self, name):
        rects = [w["rect"] for w in windows(self.p.pid) if w["rect"][2] - w["rect"][0] > 20]
        if rects:
            box = (min(r[0] for r in rects), min(r[1] for r in rects), max(r[2] for r in rects), max(r[3] for r in rects))
            with contextlib.suppress(OSError):
                ImageGrab.grab(box, all_screens=True).save(OUT / f"{self.tag}-{name}-screen.png")

    def char(self, title):
        return [w for w in windows(self.p.pid) if w["title"] == title and not w["owned"] and w["cls"] != "#32768"]

    def point(self, title):
        """題 title のキャラクターの窓の上で、点の下が本当にその窓になる点。"""
        for w in self.char(title):
            l, t, r, b = w["rect"]
            pts = [(l + (r - l) * i // 10, t + (b - t) * j // 10) for i in range(1, 10) for j in range(1, 10)]
            pts.sort(key=lambda p: (p[0] - (l + r) / 2) ** 2 + (p[1] - (t + b) / 2) ** 2)
            for x, y in pts:
                aim(x, y)
                if u32.WindowFromPoint(W.POINT(x, y)) == w["h"]:
                    return x, y, w["h"]
            note(f"{self.tag} {title} の中央を覆う窓: {describe(u32.WindowFromPoint(W.POINT((l + r) // 2, (t + b) // 2)))}")
        raise RuntimeError(f"{title} の窓の上に押せる点が無い: {self.char(title)}")

    def popups(self):
        return [w["h"] for w in windows(self.p.pid) if w["cls"] == "#32768"]

    def open_menu(self, title):
        """右クリックでメニューを出し、(解放の時刻, 窓が見えた時刻) を返す。"""
        for n in range(3):
            desk_ready()
            x, y, _ = self.point(title)
            mouse(x, y, RDOWN)
            time.sleep(0.05)
            t = time.time()
            mouse(x, y, RUP)
            while time.time() < t + 5:
                if self.popups():
                    return t, time.time()
                time.sleep(0.001)
            note(f"{self.tag} right click {n + 1} at {x},{y}: no menu. under={describe(u32.WindowFromPoint(W.POINT(x, y)))}"
                 f" foreground={describe(u32.GetForegroundWindow())} mouse_event_sent={len(self.lines('event="mouse_event_sent"'))}")
        raise RuntimeError("メニューが出ない")

    def items(self, menu):
        out = []
        for i in range(max(0, u32.GetMenuItemCount(menu))):
            s = C.create_unicode_buffer(256)
            u32.GetMenuStringW(menu, i, s, 256, 0x400)
            st = u32.GetMenuState(menu, i, 0x400)
            out.append(dict(i=i, label=s.value, checked=bool(st & 8), gray=bool(st & 3), sub=u32.GetSubMenu(menu, i)))
        return out

    def hover(self, menu, i):
        r = W.RECT()
        popup = next((h for h in self.popups() if u32.SendMessageW(h, 0x1E1, 0, 0) == menu), None)
        if not u32.GetMenuItemRect(popup, menu, i, C.byref(r)):
            raise RuntimeError("メニューの項目の矩形が取れない")
        x, y = (r.left + r.right) // 2, (r.top + r.bottom) // 2
        aim(x - 3, y)
        aim(x, y)
        return x, y

    def click(self, menu, i):
        x, y = self.hover(menu, i)
        owner = W.DWORD()
        u32.GetWindowThreadProcessId(u32.WindowFromPoint(W.POINT(x, y)), C.byref(owner))
        if u32.WindowFromPoint(W.POINT(x, y)) not in self.popups():
            note(f"{self.tag} 押す点 {x},{y} の下が areka のメニューでない pid={owner.value}")
            return
        mouse(x, y, LDOWN)
        time.sleep(0.05)
        mouse(x, y, LUP)

    def menu(self, title, label, child=None):
        """選ぶ前にメニューが閉じたら（利用者の手が入ったときなど）、3 回まで出し直す。"""
        for n in range(3):
            seen = len(self.lines('event="menu_selected"'))
            kids = self.pick(title, label, child)
            if child == "" or self.wait('event="menu_selected"', seen=seen, secs=5, must=False):
                return kids
            note(f"{self.tag} menu {title} -> {label} {n + 1}: 選ばれずに閉じた foreground={describe(u32.GetForegroundWindow())}")
            self.close_menus()
        raise RuntimeError(f"メニューの「{label}」を選べない")

    def pick(self, title, label, child):
        """label の項目（child があればその子）を押す。child="" なら子を読んで Esc で閉じる。子の一覧を返す。"""
        self.open_menu(title)
        hmenu = self.root_menu()
        top = self.items(hmenu)
        item = next((m for m in top if m["label"].split("(")[0] == label or label in m["label"] and bool(m["sub"]) == (child is not None)), None)
        if item is None or item["gray"]:
            key(0x1B)
            raise RuntimeError(f"メニューに押せる「{label}」が無い: {[(m['label'], m['gray']) for m in top]}")
        if child is None:
            note(f"{self.tag} menu {title} -> {item['label']}")
            self.click(hmenu, item["i"])
            return []
        self.hover(hmenu, item["i"])
        end = time.time() + 5
        while len(self.popups()) < 2 and time.time() < end:
            time.sleep(0.02)
        kids = self.items(item["sub"])
        note(f"{self.tag} menu {title} -> {label}: {[('*' if k['checked'] else '') + k['label'] for k in kids]}")
        self.shot(f"menu-{len(NOTES)}")
        if child:
            self.click(item["sub"], next(k["i"] for k in kids if k["label"] == child))
        else:
            for _ in range(2):
                key(0x1B)
                time.sleep(0.2)
        return kids

    def root_menu(self, secs=10):
        """出た直後のメニューの窓は一覧から一度消えることがあるので、中身が続けて 5 回読めてから HMENU を返す。"""
        end, same, last, gaps = time.time() + secs, 0, None, 0
        while time.time() < end:
            now = next((m for h in self.popups() if (m := u32.SendMessageW(h, 0x1E1, 0, 0)) and u32.GetMenuItemCount(m) > 0), None)
            same = same + 1 if now and now == last else 0
            gaps += bool(last and not now)
            last = now
            if same >= 5:
                if gaps:
                    note(f"{self.tag} menu popup vanished and came back x{gaps}")
                return now
            time.sleep(0.02)
        raise RuntimeError(f"メニューの中身が読めない gaps={gaps} {self.lines('event=\"menu_')[-2:]}")

    def close_menus(self):
        for _ in range(4):
            if not self.popups():
                break
            key(0x1B)
            time.sleep(0.2)

    def drop(self, nar, title):
        """本物の OLE のドラッグで書庫をキャラクターの窓へ落とす。"""
        desk_ready()
        seen, dones = len(self.lines('event="file_drop_received"')), len(self.lines('event="install_order_done"'))
        x, y, h = self.point(title)
        src = drag_source(nar)
        try:
            end = time.time() + 20
            while not (w := windows(src.pid)) and time.time() < end:
                time.sleep(0.05)
            time.sleep(0.3)
            l, t, r, b = windows(src.pid)[0]["rect"]
            sx, sy = (l + r) // 2, (t + b) // 2
            mouse(sx, sy)
            time.sleep(0.2)
            mouse(sx, sy, LDOWN)
            try:
                for i in range(1, 26):
                    time.sleep(0.02)
                    mouse(sx + (x - sx) * i // 25, sy + (y - sy) * i // 25)
                for i in range(10):
                    time.sleep(0.04)
                    mouse(x + i % 2, y)
                under = u32.WindowFromPoint(W.POINT(x, y))
            finally:
                mouse(x, y, LUP)
            out, _ = src.communicate(timeout=10)
        finally:
            if src.poll() is None:
                src.kill()
        got = self.wait('event="file_drop_received"', seen=seen, secs=5, must=False)
        note(f"{self.tag} drop {nar.name} at {x},{y} under_is_ghost={under == h} source={out.strip()!r}")
        judge(f"{nar.name} の投げ込みが届く", bool(got), got or "")
        if not got:
            self.script(A, rf"\![execute,install,path,{nar}]")
        self.wait('event="install_order_done"', seen=dones, secs=60)
        self.idle(A)

    def quit(self, title):
        self.menu(title, "すべて終了")
        self.p.wait(60)

    def close(self):
        """まだ動いていれば利用者と同じ閉じ方で頼み、それでも残るときだけ止める。終了コードを返す。"""
        how = ""
        if self.p.poll() is None:
            self.close_menus()
            how = " (WM_CLOSE)"
            # taskkill の閉じる知らせで降りるのは 1 体だけなので、降りるたびに送り直す。
            for _ in range(3):
                n = len(self.lines('event="seat_unseated"'))
                subprocess.run(["taskkill", "/PID", str(self.p.pid)], capture_output=True)
                self.wait('event="seat_unseated"', seen=n, secs=25, must=False)
                with contextlib.suppress(subprocess.TimeoutExpired):
                    self.p.wait(3)
                    break
            else:
                how = " (killed)"
                self.p.kill()
                self.p.wait()
        self.f.close()
        judge(f"{self.tag} の普通の終わり", self.p.returncode == 0 and not how, f"exit={self.p.returncode}{how}")
        return self.p.returncode == 0 and "killed" not in how

# ---------------------------------------------------------------- 走り

def tree(folder):
    return {p.relative_to(folder).as_posix(): hashlib.md5(p.read_bytes()).hexdigest() for p in sorted(folder.rglob("*")) if p.is_file()}

def nar_tree(name):
    with zipfile.ZipFile(BASE / "nar" / name) as z:
        return {n: hashlib.md5(z.read(n)).hexdigest() for n in z.namelist()}

def www_tree(d):
    """更新の後の姿。更新は読んだ定義ファイル（updates2.dau か updates.txt）も入れる。"""
    return tree(BASE / "www" / d)

def check_trees(when, want):
    for d, expect in want.items():
        got = tree(BASE / "root/shell" / d)
        judge(f"{when}: shell/{d} は配った物だけ", got == expect, f"files={len(got)} extra={sorted(set(got) - set(expect))} missing={sorted(set(expect) - set(got))}")
    for g in ("konnoyayame", "konnoyayame2"):
        m = BASE / f"root/ghost/{g}/ghost/master/profile/areka/shell"
        note(f"{when}: memory {g}: {[p.relative_to(m).as_posix() for p in sorted(m.rglob('*'))] if m.exists() else None}")

def serve():
    class H(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a):
            super().__init__(*a, directory=str(BASE / "www"))
        def log_message(self, fmt, *a):
            with open(OUT / "http.log", "a", encoding="utf-8") as f:
                f.write(f"{datetime.datetime.now(datetime.UTC):%H:%M:%S.%f} {fmt % a}\n")
    s = http.server.ThreadingHTTPServer(("127.0.0.1", HTTP_PORT), H)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return s

OPENED = "本物のゴースト窓を開きました"

def step(a, f):
    """f を 1 段として行う。失敗は記録して次の段へ進む。"""
    try:
        f()
        return True
    except Exception:
        note(f"STOPPED {f.__name__} " + traceback.format_exc())
        with contextlib.suppress(Exception):
            a.shot(f"stopped-{f.__name__}")
            a.close_menus()
        return False

def steps(a, *fs):
    """段を順に行い、最後に必ず閉じる。きれいに終わったかを返す。"""
    try:
        for f in fs:
            if a.p.poll() is not None:
                note(f"STOPPED {f.__name__}: {a.tag} はもう終わっている")
                continue
            step(a, f)
    finally:
        clean = a.close()
    return clean

def bad():
    return any(re.search(r" (JUDGE FAIL|STOPPED) ", n) for n in NOTES)

def smoke():
    a = Areka("smoke", BASE / "root", 180000, ghost=A_DIR)
    def boot():
        a.boot(A)
        a.look("a0", A)
    def menu():
        kids = a.menu(A_WIN, "シェル", "")
        judge("入れる前のシェルの一覧", kids and GOWN not in [k["label"] for k in kids], str([k["label"] for k in kids]))
    def drop():
        a.drop(BASE / "nar/fs-gown.nar", A_WIN)
        check_trees("短い確かめ", {"fs-gown": nar_tree("fs-gown.nar")})
    # 起きた・読めた・落とせたの順に頼るので、1 つ失敗したら残りは行わない。
    try:
        ok = step(a, boot) and step(a, menu) and step(a, drop)
        ok and step(a, lambda: a.quit(A_WIN))
    finally:
        a.close()

def first_run():
    a = Areka("run1", BASE / "root", 420000, ghost=A_DIR)
    def boot():
        a.boot(A)
    def drop_apron():
        a.drop(BASE / "nar/fs-apron.nar", A_WIN)
    def drop_hidden():
        a.drop(BASE / "nar/fs-hidden.nar", A_WIN)
        check_trees("入れた後", {f"fs-{n}": nar_tree(f"fs-{n}.nar") for n in ("gown", "apron", "hidden")})
    def switch(name, k):
        n = len(a.lines('event="skin_switch_done"'))
        a.menu(A_WIN, "シェル", name)
        a.wait('event="skin_switch_done"', seen=n)
        a.idle(A)
        a.look(f"a-{k}", A, k)
    def switch_apron():
        switch(APRON, "apron1")
    def switch_gown():
        switch(GOWN, "gown1")
    def second_ghost():
        call_b(a)
        a.look("b0", B)
        n = len(a.lines('event="skin_switch_done"'))
        a.script(B, rf"\0\![change,shell,{GOWN}]\e")
        a.wait('event="skin_switch_done"', seen=n)
        a.idle(B)
        a.idle(A)
        a.look("b-gown1", B, "gown1")
        a.shot("end")
    def quit_():
        a.quit(A_WIN)
    clean = steps(a, boot, drop_apron, drop_hidden, switch_apron, switch_gown, second_ghost, quit_)
    check_trees("1 回目の終わり", {"fs-gown": nar_tree("fs-gown.nar"), "fs-apron": nar_tree("fs-apron.nar")})
    return clean

def call_b(a):
    a.script(A, rf"\0\![call,ghost,{B}]\e")
    a.wait(OPENED, f'ghost="{B}"')
    a.wait('event="ghost_call_booted"')
    a.idle(B)
    apart(a)

def apart(a):
    """2 体は同じ既定の位置に立ち、上のゴーストが下を覆うので、B を左へどける。"""
    a.script(B, r"\0\![move,--X=600,--base=global]\e")
    a.idle(B)
    ra, rb = (a.char(t)[0]["rect"] for t in (A_WIN, B_WIN))
    judge("2 体の窓が離れている", rb[2] <= ra[0] or ra[2] <= rb[0], f"A={ra} B={rb}")

def show(a):
    """更新の読み直しは OnBoot を送らず、A の SHIORI は OnUpdateResult に答えないので、姿は台本で出す。"""
    a.script(A, r"\0\s[0]\1\s[10]\e")
    a.idle(A)
    time.sleep(1)

def second_run(clean):
    # 前がきれいに終わっていなければ記憶からは 2 体が戻らないので、再起動の確かめは失敗として更新から見る。
    a = Areka("run2", BASE / "root", 420000, ghost=None if clean else A_DIR)
    web = serve()
    def restart():
        if clean:
            a.boot(A, B)
            apart(a)
        else:
            judge("再起動で同じシェルで起きる", False, "1 回目がきれいに終わらず確かめられない")
            a.boot(A)
            call_b(a)
        a.look("a-restart", A, "gown1")
        a.look("b-restart", B, "gown1")
        a.shot("restart")
    def marks():
        kids = a.menu(A_WIN, "シェル", "")
        judge("再起動の後の印", [k["label"] for k in kids if k["checked"]] == [GOWN], str([k["label"] for k in kids]))
    def update_running():
        hb, ha = ([w["h"] for w in a.char(t)] for t in (B_WIN, A_WIN))
        n, d = len(a.lines(OPENED)), len(a.lines('event="update_order_done"'))
        a.menu(A_WIN, "ネットワーク更新")
        a.wait('event="update_order_done"', seen=d, secs=60)
        opened = a.wait(OPENED, seen=n, secs=60)
        time.sleep(2)
        a.idle(A)
        show(a)
        a.look("a-updated", A, "gown2")
        a.look("b-not-reloaded", B, "gown1")
        a.shot("updated")
        judge("頼んだ席だけの読み直し", [w["h"] for w in a.char(B_WIN)] == hb and [w["h"] for w in a.char(A_WIN)] != ha
              and len(a.lines(OPENED)) == n + 1, opened)
        check_trees("更新の後", {"fs-gown": www_tree("fs-gown"), "fs-apron": nar_tree("fs-apron.nar")})
    def update_other():
        d = len(a.lines('event="update_order_done"'))
        a.script(A, rf"\0\![updateother,--shell={APRON}]\e")
        a.wait('event="update_order_done"', seen=d, secs=60)
        time.sleep(3)
        a.idle(A)
        show(a)
        check_trees("updateother の後", {"fs-gown": www_tree("fs-gown"), "fs-apron": www_tree("fs-apron")})
    def reload_b():
        n = len(a.lines('event="reload_done"'))
        a.script(B, r"\0\![reload,shell]\e")
        a.wait('event="reload_done"', seen=n)
        a.idle(B)
        a.look("b-reloaded", B, "gown2")
    def drop_renamed():
        a.drop(BASE / "nar/fs-renamed.nar", A_WIN)
        a.idle(B)
    def quit_():
        a.quit(A_WIN)
    try:
        steps(a, restart, marks, update_running, update_other, reload_b, drop_renamed, quit_)
    finally:
        web.shutdown()
        web.server_close()
    check_trees("2 回目の終わり", {"fs-gown": www_tree("fs-gown") | nar_tree("fs-renamed.nar"), "fs-apron": www_tree("fs-apron")})

def functional():
    second_run(first_run())

def stamp(line):
    return datetime.datetime.fromisoformat(line.split()[0].replace("Z", "+00:00")).timestamp()

def timing(rounds=4, menus=5):
    """0 個と BULK 個を交互に回す。最初の 1 組は慣らしで数えない。"""
    rows = []
    for r in range(rounds + 1):
        for root in ("root0", "root300") if r % 2 else ("root300", "root0"):
            a = Areka(f"time-{r}-{root}", BASE / root, 120000)
            def measure():
                a.boot(A)
                opened = a.wait(OPENED)
                row = dict(round=r, root=root, boot_ms=round((stamp(opened) - a.t0) * 1000, 1), log_ms=[], popup_ms=[])
                for i in range(menus):
                    n = len(a.lines('event="menu_shown"'))
                    t, seen = a.open_menu(A_WIN)
                    shown = a.wait('event="menu_shown"', seen=n)
                    hmenu = a.root_menu()
                    row["log_ms"].append(round((stamp(shown) - t) * 1000, 1))
                    row["popup_ms"].append(round((seen - t) * 1000, 1))
                    if i == 0:
                        row["shells"] = next(u32.GetMenuItemCount(m["sub"]) for m in a.items(hmenu) if m["label"].startswith("シェル") and m["sub"])
                    a.close_menus()
                    time.sleep(0.6)
                rows.append(row)
                note(f"TIMING {json.dumps(row, ensure_ascii=False)}")
                a.script(A, r"\-")
                a.p.wait(30)
            steps(a, measure)
            (OUT / "timing.json").write_text(json.dumps(rows, ensure_ascii=False, indent=1), "utf-8")
            if bad():
                return

def wait_port(secs=10):
    """前の areka の後始末が終わり、番号を束ねられるまで待つ。"""
    end = time.time() + secs
    while True:
        with socket.socket() as s:
            try:
                return s.bind(("127.0.0.1", MCP_PORT))
            except OSError:
                if time.time() > end:
                    raise
        time.sleep(0.05)

def preflight():
    for port in (MCP_PORT, HTTP_PORT):
        with socket.socket() as s:
            if s.connect_ex(("127.0.0.1", port)) == 0:
                raise SystemExit(f"127.0.0.1:{port} は使われている")
    names = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout.lower()
    note(f"other areka.exe running={'\"areka.exe\"' in names} ssp.exe running={'\"ssp.exe\"' in names}")
    # `--ghost` の起動は動いている areka に関わりうるので、他人の areka が在れば何もしない。
    if '"areka.exe"' in names:
        raise SystemExit("ほかの areka が動いているので始めない")

def run(what, *parts):
    u32.SetProcessDpiAwarenessContext(C.c_void_p(-4))
    preflight()
    if smoke in parts and (BASE / "root/shell").exists():
        raise SystemExit("根が使用済み。先に prepare")
    desk_ready()
    if w := elevated_windows():
        raise SystemExit(f"管理者の窓が開いている（前面に来ると入力が捨てられる）。閉じるか最小化してから: {w}")
    banner = subprocess.Popen([sys.executable, "-c", BANNER], creationflags=0x08000000)
    try:
        for f in parts:
            note(f"== {f.__name__}")
            try:
                f()
            except Exception:
                note("STOPPED " + traceback.format_exc())
            if bad() and f is smoke:
                note("短い確かめが通らないので、ここで終える")
                break
    finally:
        banner.kill()
        note(f"FAIL={sum(' JUDGE FAIL ' in n for n in NOTES)} PASS={sum(' JUDGE PASS ' in n for n in NOTES)} STOPPED={sum(' STOPPED ' in n for n in NOTES)}")
        (OUT / f"steps-{what}.txt").write_text("\n".join(NOTES) + "\n", "utf-8")
    return int(bad())

class FakeAreka(Areka):
    """areka を起こさずに、ログの待ちとメニューの読みだけを試す。"""
    def __init__(self, log):
        self.tag, self.log, self.n = "fake", log, 0
        self.p = type("P", (), {"poll": lambda _: None, "pid": 0})()
    def idle(self, ghost, secs=0):
        pass
    def popups(self):
        self.n += 1
        return [] if self.n in (2, 3) else [1]

def check_reads():
    log = BASE / "fake.log"
    log.write_text(f'MCP: 待受を始めた\n{OPENED} seat=1 ghost="{B}" scopes=[0, 1]\n', "utf-8")
    f = FakeAreka(log)
    f.boot(B)
    try:
        f.wait(OPENED, f'ghost="{A}"', secs=0.2)
        raise AssertionError("別のゴーストを取り違えた")
    except RuntimeError:
        pass
    global u32
    real = u32
    u32 = type("U", (), {"SendMessageW": lambda *_: 77, "GetMenuItemCount": lambda *_: 3})()
    try:
        assert f.root_menu() == 77 and f.n >= 9
    finally:
        u32 = real
    # 止めた直後の番号の束ね直し。
    code = f"import socket,time;s=socket.socket();s.bind(('127.0.0.1',{MCP_PORT}));s.listen();print(1,flush=True);time.sleep(60)"
    p = subprocess.Popen([sys.executable, "-c", code], stdout=subprocess.PIPE)
    p.stdout.readline()
    p.kill()
    wait_port()
    p.wait()

def check():
    u32.SetProcessDpiAwarenessContext(C.c_void_p(-4))
    assert C.sizeof(INPUT) == 40 and IU.mi.offset == 0 and INPUT.u.offset == 8
    preflight()
    check_reads()
    assert not elevated(os.getpid())
    print("elevated windows:", elevated_windows())
    print("foreground:", describe(u32.GetForegroundWindow()))
    for f in (BASE / "root").rglob("*"):
        if f.suffix in (".txt", ".dic") and f.is_file():
            t = f.read_bytes()
            assert b"homeurl," not in t and b"On_homeurl" not in t, f
    assert "type,freeshell" in zipfile.ZipFile(BASE / "nar/fs-gown.nar").read("install.txt").decode()
    apron = zipfile.ZipFile(BASE / "nar/fs-apron.nar").read("install.txt").decode()
    assert "type,shell" in apron and "accept" not in apron
    s = serve()
    get = lambda p: urllib.request.build_opener(urllib.request.ProxyHandler({})).open(f"http://127.0.0.1:{HTTP_PORT}/{p}").read()
    for d, m in (("fs-gown", "updates2.dau"), ("fs-apron", "updates.txt")):
        rows = [l.removeprefix("file,").split("\x01") for l in get(f"{d}/{m}").decode().split("\r\n") if "\x01" in l]
        assert len(rows) == 13 and all(hashlib.md5(get(f"{d}/{r[0]}")).hexdigest() == r[1] for r in rows), rows
    s.shutdown()
    s.server_close()
    print("drag source:", drag_source("x", dry=True).communicate()[0].strip())
    print("check ok")

def dump():
    # 窓を出さない --offline-dump で、自作のシェルが areka に読めることと実行ファイルが動くことを見る。
    g = BASE / "dump/ghost/konnoyayame"
    if not g.exists():
        shutil.copytree(BASE / "root/ghost/konnoyayame", g)
        shutil.rmtree(g / "shell/master")
        write_files(g / "shell/master", {n: zipfile.ZipFile(BASE / "nar/fs-gown.nar").read(n) for n in nar_tree("fs-gown.nar")})
    env = dict(os.environ, AREKA_ROOT=str(BASE / "dump"), AREKA_PROFILE_DIR=str(BASE / "dump/profile"), LOCALAPPDATA=str(BASE / "dump"),
               AREKA_NO_ALERT="1", AREKA_MCP_PORT="0", RUST_LOG="info", NO_COLOR="1")
    r = subprocess.run([str(BASE / "bin/areka.exe"), "--offline-dump", str(g), "--dump-surface-list", "0,10", "--dump-output-dir", str(BASE / "dump/png")], env=env, cwd=BASE / "dump", capture_output=True, timeout=120)
    pngs = list((BASE / "dump/png").glob("*.png"))
    assert r.returncode == 0 and len(pngs) == 2, (r.stdout + r.stderr).decode("utf-8", "replace")[-1500:]
    for p in pngs:
        im = Image.open(p).convert("RGBA")
        assert max((n, c) for n, c in im.getcolors(1 << 24) if c[3])[1] == COLORS["gown1"] + (255,), p
    print("dump ok")

if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "prepare":
        prepare()
    elif what == "check":
        check()
    elif what == "dump":
        dump()
    elif what in ("smoke", "functional", "timing"):
        sys.exit(run(what, *{"smoke": [smoke], "functional": [smoke, functional], "timing": [timing]}[what]))
    else:
        sys.exit(__doc__)
