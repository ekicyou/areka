"""Win32 helpers for the raise-on-talk desk check. Importing shows nothing and sends nothing."""
import ctypes as C
import json
import subprocess
import time
import urllib.request
from ctypes import wintypes as W

u = C.WinDLL("user32", use_last_error=True)
k = C.WinDLL("kernel32", use_last_error=True)
nt = C.WinDLL("ntdll")
sh = C.WinDLL("shell32")
dwm = C.WinDLL("dwmapi")
shcore = C.WinDLL("shcore")
LRESULT = C.c_ssize_t
ENUM = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
MONENUM = C.WINFUNCTYPE(W.BOOL, W.HMONITOR, W.HDC, C.POINTER(W.RECT), W.LPARAM)


class MONITORINFO(C.Structure):
    _fields_ = [("cbSize", W.DWORD), ("mon", W.RECT), ("work", W.RECT), ("flags", W.DWORD)]


class GUITHREADINFO(C.Structure):
    _fields_ = [("cbSize", W.DWORD), ("flags", W.DWORD), ("active", W.HWND), ("focus", W.HWND),
                ("capture", W.HWND), ("menuowner", W.HWND), ("movesize", W.HWND), ("caret", W.HWND), ("rc", W.RECT)]


class MOUSEINPUT(C.Structure):
    _fields_ = [("dx", W.LONG), ("dy", W.LONG), ("data", W.DWORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]


class KEYBDINPUT(C.Structure):
    _fields_ = [("vk", W.WORD), ("scan", W.WORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]


class _IU(C.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT)]


class INPUT(C.Structure):
    _fields_ = [("type", W.DWORD), ("u", _IU)]


class APPBARDATA(C.Structure):
    _fields_ = [("cbSize", W.DWORD), ("hWnd", W.HWND), ("msg", W.UINT), ("edge", W.UINT), ("rc", W.RECT), ("lParam", W.LPARAM)]


class JOBBASIC(C.Structure):
    _fields_ = [("a", C.c_int64), ("b", C.c_int64), ("LimitFlags", W.DWORD), ("c", C.c_size_t), ("d", C.c_size_t),
                ("e", W.DWORD), ("f", C.c_size_t), ("g", W.DWORD), ("h", W.DWORD)]


class JOBEXT(C.Structure):
    _fields_ = [("basic", JOBBASIC), ("io", C.c_uint64 * 6), ("m", C.c_size_t * 4)]


class JOBPIDS(C.Structure):
    _fields_ = [("assigned", W.DWORD), ("count", W.DWORD), ("pids", C.c_size_t * 256)]


def _sig(dll, name, res, *args):
    f = getattr(dll, name)
    f.restype, f.argtypes = res, args


_sig(u, "SetProcessDpiAwarenessContext", W.BOOL, C.c_void_p)
_sig(u, "EnumWindows", W.BOOL, ENUM, W.LPARAM)
_sig(u, "EnumDisplayMonitors", W.BOOL, W.HDC, C.c_void_p, MONENUM, W.LPARAM)
_sig(u, "GetMonitorInfoW", W.BOOL, W.HMONITOR, C.POINTER(MONITORINFO))
_sig(u, "GetWindowThreadProcessId", W.DWORD, W.HWND, C.POINTER(W.DWORD))
_sig(u, "GetWindowTextW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
_sig(u, "GetClassNameW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
_sig(u, "IsWindowVisible", W.BOOL, W.HWND)
_sig(u, "IsWindow", W.BOOL, W.HWND)
_sig(u, "IsZoomed", W.BOOL, W.HWND)
_sig(shcore, "GetDpiForMonitor", C.c_long, W.HMONITOR, C.c_int, C.POINTER(W.UINT), C.POINTER(W.UINT))
_sig(u, "GetWindow", W.HWND, W.HWND, W.UINT)
_sig(u, "GetAncestor", W.HWND, W.HWND, W.UINT)
_sig(u, "GetWindowRect", W.BOOL, W.HWND, C.POINTER(W.RECT))
_sig(u, "GetWindowLongPtrW", C.c_ssize_t, W.HWND, C.c_int)
_sig(u, "GetForegroundWindow", W.HWND)
_sig(u, "SetForegroundWindow", W.BOOL, W.HWND)
_sig(u, "SetWindowPos", W.BOOL, W.HWND, W.HWND, C.c_int, C.c_int, C.c_int, C.c_int, W.UINT)
_sig(u, "ShowWindowAsync", W.BOOL, W.HWND, C.c_int)
_sig(u, "PostMessageW", W.BOOL, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
_sig(u, "WindowFromPoint", W.HWND, W.POINT)
_sig(u, "GetCursorPos", W.BOOL, C.POINTER(W.POINT))
_sig(u, "GetSystemMetrics", C.c_int, C.c_int)
_sig(u, "GetGUIThreadInfo", W.BOOL, W.DWORD, C.POINTER(GUITHREADINFO))
_sig(u, "SendInput", W.UINT, W.UINT, C.POINTER(INPUT), C.c_int)
_sig(u, "FindWindowW", W.HWND, W.LPCWSTR, W.LPCWSTR)
_sig(u, "SystemParametersInfoW", W.BOOL, W.UINT, W.UINT, C.c_void_p, W.UINT)
_sig(sh, "SHAppBarMessage", C.c_size_t, W.DWORD, C.POINTER(APPBARDATA))
_sig(dwm, "DwmGetWindowAttribute", C.c_long, W.HWND, W.DWORD, C.c_void_p, W.DWORD)
_sig(k, "CreateJobObjectW", W.HANDLE, C.c_void_p, W.LPCWSTR)
_sig(k, "SetInformationJobObject", W.BOOL, W.HANDLE, C.c_int, C.c_void_p, W.DWORD)
_sig(k, "QueryInformationJobObject", W.BOOL, W.HANDLE, C.c_int, C.c_void_p, W.DWORD, C.c_void_p)
_sig(k, "AssignProcessToJobObject", W.BOOL, W.HANDLE, W.HANDLE)
_sig(k, "TerminateJobObject", W.BOOL, W.HANDLE, W.UINT)
_sig(nt, "NtResumeProcess", C.c_long, W.HANDLE)

NAMES = ("むらさき", "エモ")
TOPMOST, CAPTION = 0x8, 0x00C00000


def dpi_aware():
    u.SetProcessDpiAwarenessContext(C.c_void_p(-4))


def rc(r):
    return [r.left, r.top, r.right, r.bottom]


def monitors():
    out = []

    def each(h, _dc, _r, _l):
        i = MONITORINFO(cbSize=C.sizeof(MONITORINFO))
        if u.GetMonitorInfoW(h, C.byref(i)):
            x, y = W.UINT(), W.UINT()
            shcore.GetDpiForMonitor(h, 0, C.byref(x), C.byref(y))
            out.append({"bounds": rc(i.mon), "work": rc(i.work), "primary": bool(i.flags & 1), "dpi": x.value})
        return True
    u.EnumDisplayMonitors(None, None, MONENUM(each), 0)
    return sorted(out, key=lambda m: not m["primary"])


def pid_of(h):
    p = W.DWORD()
    t = u.GetWindowThreadProcessId(h, C.byref(p))
    return p.value, t


def text(fn, h):
    b = C.create_unicode_buffer(256)
    fn(h, b, 256)
    return b.value


def frame(h):
    r = W.RECT()
    if dwm.DwmGetWindowAttribute(h, 9, C.byref(r), C.sizeof(r)) == 0:
        return rc(r)
    return None


def cloaked(h):
    v = W.DWORD()
    return dwm.DwmGetWindowAttribute(h, 14, C.byref(v), 4) == 0 and v.value != 0


def win(h, titled=False):
    """Facts of one window. The title is read only for windows this check started."""
    r = W.RECT()
    u.GetWindowRect(h, C.byref(r))
    style, ex = u.GetWindowLongPtrW(h, -16), u.GetWindowLongPtrW(h, -20)
    pid, tid = pid_of(h)
    d = {"hwnd": h, "pid": pid, "tid": tid, "class": text(u.GetClassNameW, h), "visible": bool(u.IsWindowVisible(h)),
         "rect": rc(r), "caption": style & CAPTION == CAPTION, "topmost": bool(ex & TOPMOST), "owner": u.GetWindow(h, 4)}
    if titled:
        d["title"] = text(u.GetWindowTextW, h)
        d["frame"] = frame(h)
        d["style"] = hex(style & 0xFFFFFFFF)
    return d


def zorder():
    """Top-level windows, front to back."""
    out = []
    u.EnumWindows(ENUM(lambda h, _l: out.append(h) or True), 0)
    return out


def windows_of(pids):
    return [win(h, True) | {"z": z} for z, h in enumerate(zorder()) if pid_of(h)[0] in pids]


def fg():
    return u.GetForegroundWindow()


def focus():
    h = fg()
    g = GUITHREADINFO(cbSize=C.sizeof(GUITHREADINFO))
    if h and u.GetGUIThreadInfo(pid_of(h)[1], C.byref(g)):
        return g.focus
    return None


def root(h):
    return u.GetAncestor(h, 2) if h else None


def at(x, y):
    return root(u.WindowFromPoint(W.POINT(x, y)))


def cursor():
    p = W.POINT()
    u.GetCursorPos(C.byref(p))
    return p.x, p.y


def _send(i):
    if u.SendInput(1, C.byref(i), C.sizeof(INPUT)) != 1:
        raise OSError("SendInput refused")


def mouse(flags, x, y):
    vx, vy, vw, vh = (u.GetSystemMetrics(n) for n in (76, 77, 78, 79))
    i = INPUT(type=0)
    i.u.mi = MOUSEINPUT((x - vx) * 65535 // (vw - 1), (y - vy) * 65535 // (vh - 1), 0, flags | 0x1 | 0x8000 | 0x4000, 0, 0)
    _send(i)


def click(x, y, right=False):
    down, up = (0x8, 0x10) if right else (0x2, 0x4)
    mouse(0, x, y)
    try:
        mouse(down, x, y)
        time.sleep(0.05)
    finally:
        mouse(up, x, y)


def key(vk):
    for up in (0, 2):
        i = INPUT(type=1)
        i.u.ki = KEYBDINPUT(vk, 0, up, 0, 0)
        _send(i)
        time.sleep(0.05)


def grid(r):
    pts = [(r[0] + (r[2] - r[0]) * i // 10, r[1] + (r[3] - r[1]) * j // 10) for i in range(1, 10) for j in range(1, 10)]
    cx, cy = (r[0] + r[2]) // 2, (r[1] + r[3]) // 2
    return sorted(pts, key=lambda p: (p[0] - cx) ** 2 + (p[1] - cy) ** 2)


def until(fn, secs, step=0.1):
    end = time.monotonic() + secs
    while True:
        v = fn()
        if v or time.monotonic() > end:
            return v
        time.sleep(step)


def click_on(h):
    """Click only where the click hits h."""
    for x, y in grid(win(h)["rect"]):
        if at(x, y) == h:
            click(x, y)
            return True
    return False


def to_front(h):
    """Make h the foreground window and the front one: being the foreground alone does not put it over a raised ghost."""
    u.SetForegroundWindow(h)
    got = until(lambda: fg() == h, 0.6)
    u.SetWindowPos(h, None, 0, 0, 0, 0, 0x13)
    time.sleep(0.2)
    if got:
        return "set"
    return "click" if click_on(h) and until(lambda: fg() == h, 1.5) else None


def taskbar(state=None):
    d = APPBARDATA(cbSize=C.sizeof(APPBARDATA), hWnd=u.FindWindowW("Shell_TrayWnd", None))
    if state is not None:
        d.lParam = state
        sh.SHAppBarMessage(10, C.byref(d))
        time.sleep(1.0)
    return sh.SHAppBarMessage(4, C.byref(d))


class Job:
    """Children die when the driver dies, however it dies."""

    def __init__(self):
        self.h = k.CreateJobObjectW(None, None)
        e = JOBEXT()
        e.basic.LimitFlags = 0x2000
        if not self.h or not k.SetInformationJobObject(self.h, 9, C.byref(e), C.sizeof(e)):
            raise C.WinError(C.get_last_error())

    def start(self, args, **kw):
        p = subprocess.Popen(args, creationflags=0x4 | 0x08000000, stdin=subprocess.DEVNULL, **kw)
        if not k.AssignProcessToJobObject(self.h, int(p._handle)):
            p.kill()
            raise C.WinError(C.get_last_error())
        nt.NtResumeProcess(int(p._handle))
        return p

    def pids(self):
        b = JOBPIDS()
        k.QueryInformationJobObject(self.h, 3, C.byref(b), C.sizeof(b), None)
        return set(b.pids[:b.count])

    def kill(self):
        k.TerminateJobObject(self.h, 1)


def mcp(port, tool, args, timeout=12):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}})
    q = urllib.request.Request(f"http://127.0.0.1:{port}/api/mcp/v1", body.encode(),
                               {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"})
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=timeout) as r:
        v = json.load(r)
    if "error" in v:
        raise RuntimeError(str(v["error"]))
    return "\n".join(c.get("text", "") for c in v["result"]["content"])
