"""One test window: normal | max | full (WS_POPUP over the given rectangle). Closes on WM_CLOSE, Esc or the timeout."""
import argparse
import ctypes as C
from ctypes import wintypes as W

import w32
from w32 import u, k, LRESULT

PROC = C.WINFUNCTYPE(LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)


class WNDCLASS(C.Structure):
    _fields_ = [("style", W.UINT), ("proc", PROC), ("a", C.c_int), ("b", C.c_int), ("inst", W.HINSTANCE), ("icon", W.HANDLE),
                ("cursor", W.HANDLE), ("brush", W.HANDLE), ("menu", W.LPCWSTR), ("name", W.LPCWSTR)]


w32._sig(u, "RegisterClassW", W.ATOM, C.POINTER(WNDCLASS))
w32._sig(u, "CreateWindowExW", W.HWND, W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD, C.c_int, C.c_int, C.c_int, C.c_int,
         W.HWND, W.HMENU, W.HINSTANCE, C.c_void_p)
w32._sig(u, "DefWindowProcW", LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
w32._sig(u, "DispatchMessageW", LRESULT, C.POINTER(W.MSG))
w32._sig(u, "SetTimer", C.c_size_t, W.HWND, C.c_size_t, W.UINT, C.c_void_p)
w32._sig(u, "SetFocus", W.HWND, W.HWND)
w32._sig(u, "DestroyWindow", W.BOOL, W.HWND)
w32._sig(u, "GetMessageW", C.c_int, C.POINTER(W.MSG), W.HWND, W.UINT, W.UINT)
w32._sig(u, "LoadCursorW", W.HANDLE, W.HINSTANCE, C.c_void_p)
w32._sig(k, "GetModuleHandleW", W.HMODULE, W.LPCWSTR)
gdi = C.WinDLL("gdi32")
w32._sig(gdi, "CreateSolidBrush", W.HANDLE, W.DWORD)
edit = [None]


def proc(h, m, wp, lp):
    if m == 0x0007 and edit[0]:  # WM_SETFOCUS
        u.SetFocus(edit[0])
        return 0
    if m in (0x0010, 0x0113) or m == 0x0100 and wp == 0x1B:  # WM_CLOSE, WM_TIMER, Esc
        u.DestroyWindow(h)
        return 0
    if m == 0x0002:
        u.PostQuitMessage(0)
        return 0
    return u.DefWindowProcW(h, m, wp, lp)


def register(color):
    c = WNDCLASS(proc=PROC(proc), inst=k.GetModuleHandleW(None), brush=gdi.CreateSolidBrush(color),
                 cursor=u.LoadCursorW(None, C.c_void_p(32512)), name="raise_check_window")
    if not u.RegisterClassW(C.byref(c)):
        raise C.WinError(C.get_last_error())
    return c


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--kind", choices=("normal", "max", "full"), required=True)
    a.add_argument("--rect", required=True, help="left,top,right,bottom")
    a.add_argument("--title", default="raise check")
    a.add_argument("--color", type=lambda s: int(s, 16), default=0x806040)
    a.add_argument("--seconds", type=int, default=60)
    a.add_argument("--dry-run", action="store_true")
    a = a.parse_args()
    w32.dpi_aware()
    l, t, r, b = map(int, a.rect.split(","))
    c = register(a.color)
    if a.dry_run:
        print("dry-run ok", a.kind, l, t, r, b)
        return
    style = 0x80000000 if a.kind == "full" else 0x00CF0000
    h = u.CreateWindowExW(0, c.name, a.title, style, l, t, r - l, b - t, None, None, c.inst, None)
    if not h:
        raise C.WinError(C.get_last_error())
    u.SetTimer(h, 1, min(a.seconds, 120) * 1000, None)
    if a.kind == "normal":
        edit[0] = u.CreateWindowExW(0, "EDIT", "", 0x50800000, 20, 20, 300, 40, h, None, c.inst, None)
    u.ShowWindow(h, 3 if a.kind == "max" else 5)
    u.SetForegroundWindow(h)
    print(h, flush=True)
    m = W.MSG()
    while u.GetMessageW(C.byref(m), None, 0, 0) > 0:
        u.TranslateMessage(C.byref(m))
        u.DispatchMessageW(C.byref(m))


if __name__ == "__main__":
    main()
