#Requires -Version 7
# Real-machine check of the thumbnails beside the WinUI3 menu. ASCII output only.
#   -DryRun   builds the root and checks the parts that need no window: no areka, no input, no window.
#   -On       where to run, comma separated (default A,B). A = the primary screen, B = the second screen,
#             T = the primary screen again: the menu of the notification-area icon and what choosing an item does.
#   -Only     names of the steps to run (comma separated, e.g. A.sub,B.long); default: all of -On.
# Without -DryRun it takes the mouse and the keyboard: start it through tools/real-run.ps1 with the exclusive-test desk held.
# It runs a copy of areka in target\realrun\menu-thumb\bin, so other builds cannot change it: delete bin to take a new build.
# Exit codes: 0 all ok, 1 a step was bad or failed, 7 the mouse cannot be moved (nothing more was tried).
# Everything it writes is under target\realrun\menu-thumb: runs\<stamp>\steps.log (every check), rects.tsv (picture rectangles),
# timeline.log, shots\ (*-gap-*.png = the gap between menu and picture, 4 times enlarged). It stops only the areka it started.
param([switch]$DryRun, [string]$On = 'A,B', [string]$Only = '')
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$W = (Resolve-Path (git -C $PSScriptRoot rev-parse --show-toplevel)).Path
$V = "$W\target\realrun\menu-thumb"
$Run = "$V\runs\$(Get-Date -Format 'MMdd-HHmmss')$(if ($DryRun) { '-dry' })"
$GHOSTS = 60          # light ghosts next to the samples: the list has to scroll at 100% too
$LIMIT_S = 330        # no new step after this many seconds
$null = New-Item -ItemType Directory -Force "$Run\shots", "$Run\temp"

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Runtime.InteropServices;
using System.Text; using System.Threading;
public class Win { public IntPtr H; public uint Tid; public string Class, Title; public long Ex; public int L, T, R, B; public bool Owned;
  public int Wd { get { return R - L; } } public int Ht { get { return B - T; } }
  public override string ToString() { return "hwnd=0x" + H.ToInt64().ToString("x") + " class=" + Class + " ex=0x" + Ex.ToString("x") + " rect=" + L + "," + T + "," + R + "," + B; } }
public static class D {
  [StructLayout(LayoutKind.Sequential)] public struct RC { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct U { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public U u; }
  [StructLayout(LayoutKind.Sequential)] struct GTI { public int cb; public uint flags; public IntPtr active, focus, capture, menu, move, caret; public RC rc; }
  delegate bool WP(IntPtr h, IntPtr l); delegate IntPtr PROC(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public PROC proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public PT p; }
  [DllImport("user32")] static extern bool EnumWindows(WP p, IntPtr l);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RC r);
  [DllImport("user32")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern bool GetGUIThreadInfo(uint tid, ref GTI g);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
  [DllImport("user32")] static extern bool GetCursorPos(out PT p);
  [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] i, int cb);
  [DllImport("user32", SetLastError = true)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32")] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32")] static extern bool DestroyWindow(IntPtr h);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandleW(string n);
  [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(uint c);
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, uint rop);

  public static void Aware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  public static int InputSize() { return Marshal.SizeOf(typeof(INPUT)); }
  public static string Now() { return DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ss.ffffff") + "Z"; }
  public static uint PidOf(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }
  static string ClassOf(IntPtr h) { var s = new StringBuilder(128); GetClassNameW(h, s, 128); return s.Length == 0 ? "-" : s.ToString(); }
  public static string Name(IntPtr h) { return h == IntPtr.Zero ? "none" : "0x" + h.ToInt64().ToString("x") + "/pid" + PidOf(h) + "/" + ClassOf(h); }
  // Visible top-level windows of a process, front to back.
  public static List<Win> Windows(uint pid) {
    Aware(); var o = new List<Win>();
    EnumWindows((h, l) => { uint p; var tid = GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      RC r; GetWindowRect(h, out r); var t = new StringBuilder(128); GetWindowTextW(h, t, 128);
      o.Add(new Win { H = h, Tid = tid, Class = ClassOf(h), Title = t.ToString(), Ex = GetWindowLongPtrW(h, -20).ToInt64() & 0xffffffff, L = r.L, T = r.T, R = r.R, B = r.B, Owned = GetWindow(h, 4) != IntPtr.Zero }); return true; }, IntPtr.Zero);
    return o;
  }
  static uint hostTid;
  // Menu windows: on the thread of the reactor host window (it may be hidden), not the host itself.
  public static List<Win> Menus(uint pid) {
    if (hostTid == 0) EnumWindows((h, l) => { uint p; var tid = GetWindowThreadProcessId(h, out p); if (p == pid && ClassOf(h) == "areka-reactor-host") hostTid = tid; return true; }, IntPtr.Zero);
    return Windows(pid).Where(w => w.Tid == hostTid && hostTid != 0 && w.Class != "areka-reactor-host" && w.Title != "windows-notifyicon" && w.Wd > 40 && w.Ht > 40).ToList();
  }
  public static bool HasHost(uint pid) { Menus(pid); return hostTid != 0; }
  // Thumbnail windows: topmost tool window that never activates and lets every click through, off the reactor thread.
  public static List<Win> Pictures(uint pid) {
    return Windows(pid).Where(w => w.Tid != hostTid && (w.Ex & 0x080800A8) == 0x080800A8).ToList();
  }
  public static string Front() {
    var f = GetForegroundWindow(); uint p; var tid = GetWindowThreadProcessId(f, out p); var g = new GTI(); g.cb = Marshal.SizeOf(typeof(GTI));
    if (f == IntPtr.Zero || !GetGUIThreadInfo(tid, ref g)) return "fg=" + Name(f) + " focus=unread";
    return "fg=" + Name(f) + " focus=" + Name(g.focus) + " capture=" + Name(g.capture);
  }
  public static uint FrontPid() { return PidOf(GetForegroundWindow()); }
  public static IntPtr Under(int x, int y) { Aware(); return GetAncestor(WindowFromPoint(new PT { X = x, Y = y }), 2); }
  public static int HitTest(IntPtr h, int x, int y) {
    IntPtr r; var l = new IntPtr((y << 16) | (x & 0xffff));
    return SendMessageTimeoutW(h, 0x84, IntPtr.Zero, l, 2, 1000, out r) == IntPtr.Zero ? -99 : (int)r.ToInt64();
  }
  // ---- input ----
  static void Mouse(uint flags, int data) { var i = new INPUT[1]; i[0].u.mi.dwFlags = flags; i[0].u.mi.mouseData = unchecked((uint)data);
    if (SendInput(1, i, InputSize()) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error()); }
  public static int[] Cursor() { Aware(); PT p; GetCursorPos(out p); return new[] { p.X, p.Y }; }
  public static void Move(int x, int y) {
    Aware(); int vx = GetSystemMetrics(76), vy = GetSystemMetrics(77), vw = GetSystemMetrics(78), vh = GetSystemMetrics(79); PT p = new PT();
    for (int k = 0; k < 3; k++) {
      var i = new INPUT[1]; i[0].u.mi.dwFlags = 0xC001;
      i[0].u.mi.dx = (int)(((x - vx) * 65536L + vw - 1) / vw); i[0].u.mi.dy = (int)(((y - vy) * 65536L + vh - 1) / vh);
      if (SendInput(1, i, InputSize()) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error());
      for (int w = 0; w < 20; w++) { GetCursorPos(out p); if (p.X == x && p.Y == y) return; Thread.Sleep(1); }
    }
    throw new Exception("cursor at " + p.X + "," + p.Y + " wanted " + x + "," + y);
  }
  // Presses at the cursor, only over a window of `pid`.
  public static void Press(uint pid, bool right) {
    var c = Cursor(); var h = Under(c[0], c[1]); if (PidOf(h) != pid) throw new Exception("GUARD press at " + c[0] + "," + c[1] + ": " + Name(h));
    Mouse(right ? 8u : 2u, 0); try { Thread.Sleep(60); } finally { Mouse(right ? 16u : 4u, 0); }
  }
  public static void Drag(uint pid, int x2, int steps) {
    var c = Cursor(); var h = Under(c[0], c[1]); if (PidOf(h) != pid) throw new Exception("GUARD drag: " + Name(h));
    Mouse(2, 0); try { Thread.Sleep(120); for (int i = 1; i <= steps; i++) { Move(c[0] + (x2 - c[0]) * i / steps, c[1]); Thread.Sleep(15); } Thread.Sleep(250); } finally { Mouse(4, 0); }
  }
  public static void Wheel(uint pid, int notches) { var c = Cursor(); var h = Under(c[0], c[1]); if (PidOf(h) != pid) throw new Exception("GUARD wheel: " + Name(h)); Mouse(0x800, 120 * notches); }
  public static void Key(uint pid, int vk) {
    if (FrontPid() != pid) throw new Exception("GUARD key: front is " + Front());
    bool ext = vk >= 0x21 && vk <= 0x28;
    for (int up = 0; up < 2; up++) { var i = new INPUT[1]; i[0].type = 1; i[0].u.ki.vk = (ushort)vk; i[0].u.ki.flags = (ext ? 1u : 0u) | (up == 1 ? 2u : 0u);
      if (SendInput(1, i, InputSize()) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error()); Thread.Sleep(15); }
  }
  // ---- a plain magenta window that counts the presses it gets ----
  static PROC keep; static IntPtr target; static int presses; static Exception targetError; static readonly ManualResetEvent up = new ManualResetEvent(false);
  static IntPtr TargetProc(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m == 0x0201) Interlocked.Increment(ref presses);
    if (m == 0x0021) return new IntPtr(3); // MA_NOACTIVATE: the press must not hide what closes the menu
    if (m == 0x0010) { DestroyWindow(h); return IntPtr.Zero; }
    return DefWindowProcW(h, m, w, l);
  }
  public static int Presses { get { return Volatile.Read(ref presses); } }
  public static IntPtr Target { get { return target; } }
  public static void ShowTarget(int x, int y, int w, int h) {
    HideTarget(); up.Reset(); targetError = null;
    var t = new Thread(() => { try { Aware(); var inst = GetModuleHandleW(null);
        if (keep == null) { keep = TargetProc; var c = new WC { proc = keep, inst = inst, brush = CreateSolidBrush(0xFF00FF), name = "areka-menu-check-target" }; if (RegisterClassW(ref c) == 0) throw new Exception("RegisterClass " + Marshal.GetLastWin32Error()); }
        target = CreateWindowExW(0x08000088, "areka-menu-check-target", "", 0x80000000, x, y, w, h, IntPtr.Zero, IntPtr.Zero, inst, IntPtr.Zero);
        if (target == IntPtr.Zero) throw new Exception("CreateWindow " + Marshal.GetLastWin32Error()); ShowWindow(target, 8);
      } catch (Exception e) { targetError = e; } finally { up.Set(); }
      var mine = target; MSG m; while (IsLive(mine) && GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m); });
    t.IsBackground = true; t.Start(); if (!up.WaitOne(3000)) throw new Exception("target window timeout"); if (targetError != null) throw targetError;
  }
  [DllImport("user32", EntryPoint = "IsWindow")] static extern bool IsLive(IntPtr h);
  public static void HideTarget() { if (target != IntPtr.Zero) { PostMessageW(target, 0x10, IntPtr.Zero, IntPtr.Zero); target = IntPtr.Zero; } }
  // ---- screen ----
  public static bool Copy(IntPtr dst, int x, int y, int w, int h) { Aware(); var s = GetDC(IntPtr.Zero); try { return BitBlt(dst, 0, 0, w, h, s, x, y, 0x40CC0020); } finally { ReleaseDC(IntPtr.Zero, s); } }
  // ---- screens, the notification area ----
  [StructLayout(LayoutKind.Sequential)] struct MI { public int cb; public RC m, w; public uint f; }
  [DllImport("user32")] static extern IntPtr MonitorFromPoint(PT p, uint f);
  [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr h, ref MI i);
  [DllImport("shcore")] static extern int GetDpiForMonitor(IntPtr h, int t, out uint x, out uint y);
  // The screen of a point: work area (4), scale in dpi, whole screen (4).
  public static int[] ScreenAt(int x, int y) {
    Aware(); var h = MonitorFromPoint(new PT { X = x, Y = y }, 2); var i = new MI(); i.cb = Marshal.SizeOf(typeof(MI)); uint dx, dy;
    if (!GetMonitorInfoW(h, ref i) || GetDpiForMonitor(h, 0, out dx, out dy) != 0) throw new Exception("no screen at " + x + "," + y);
    return new[] { i.w.L, i.w.T, i.w.R, i.w.B, (int)dx, i.m.L, i.m.T, i.m.R, i.m.B };
  }
  [StructLayout(LayoutKind.Sequential)] struct NII { public int cb; public IntPtr h; public uint id; public Guid g; }
  [DllImport("shell32")] static extern int Shell_NotifyIconGetRect(ref NII i, out RC r);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  public static int[] IconRect(uint pid, uint uid) {
    Aware(); var w = IntPtr.Zero; EnumWindows((h, l) => { if (PidOf(h) != pid) return true; var t = new StringBuilder(64); GetWindowTextW(h, t, 64); if (t.ToString() != "windows-notifyicon") return true; w = h; return false; }, IntPtr.Zero);
    var i = new NII { h = w, id = uid }; i.cb = Marshal.SizeOf(typeof(NII)); RC r;
    return w != IntPtr.Zero && Shell_NotifyIconGetRect(ref i, out r) == 0 && r.R > r.L && r.B > r.T ? new[] { r.L, r.T, r.R, r.B } : null;
  }
  public static int[] ShownRect(string cls) { Aware(); var h = FindWindowW(cls, null); RC r; return h != IntPtr.Zero && IsWindowVisible(h) && GetWindowRect(h, out r) ? new[] { r.L, r.T, r.R, r.B } : null; }
  public static uint TrayPid() { return PidOf(FindWindowW("Shell_TrayWnd", null)); }
  // ---- reading the screen over and over ----
  [StructLayout(LayoutKind.Sequential)] struct BIH { public int size, w, h; public short planes, bits; public int comp, img, xp, yp, used, imp; }
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
  [DllImport("gdi32")] static extern IntPtr CreateDIBSection(IntPtr dc, ref BIH b, uint u, out IntPtr bits, IntPtr s, uint o);
  [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
  [DllImport("gdi32")] static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32")] static extern bool DeleteDC(IntPtr dc);
  static void Loop(int x, int y, int w, int h, int ms, Action<int[]> each) {
    var b = new BIH { size = 40, w = w, h = -h, planes = 1, bits = 32 }; IntPtr bits; var dc = CreateCompatibleDC(IntPtr.Zero); var bmp = CreateDIBSection(dc, ref b, 0, out bits, IntPtr.Zero, 0); var old = SelectObject(dc, bmp);
    try { var px = new int[w * h]; var sw = System.Diagnostics.Stopwatch.StartNew();
      while (sw.ElapsedMilliseconds < ms) { if (!Copy(dc, x, y, w, h)) throw new Exception("BitBlt failed"); Marshal.Copy(bits, px, 0, px.Length); each(px); Thread.Sleep(4); }
    } finally { SelectObject(dc, old); DeleteObject(bmp); DeleteDC(dc); }
  }
  // How often a part of the screen changed by at least `least` pixels: { looks, changes }.
  public static int[] Motion(int x, int y, int w, int h, int ms, int least) {
    int looks = 0, changes = 0; int[] last = null;
    Loop(x, y, w, h, ms, px => { looks++; if (last != null) { int n = 0; for (int i = 0; i < px.Length; i++) { int a = px[i], b = last[i]; if (Math.Abs((a & 255) - (b & 255)) > 24 || Math.Abs((a >> 8 & 255) - (b >> 8 & 255)) > 24 || Math.Abs((a >> 16 & 255) - (b >> 16 & 255)) > 24) n++; }
        if (n >= least) { changes++; last = (int[])px.Clone(); } } else last = (int[])px.Clone(); });
    return new[] { looks, changes };
  }
  // The colour of one pixel each time it changes: "time R G B".
  public static List<string> Colours(int x, int y, int ms) {
    var o = new List<string>(); int last = -1;
    Loop(x, y, 1, 1, ms, px => { int c = px[0] & 0xffffff; if (c != last) { last = c; o.Add(Now() + " " + (c >> 16) + " " + (c >> 8 & 255) + " " + (c & 255)); } });
    return o;
  }
  // ---- an animated PNG: every frame is one colour, an opaque frame of 8 px around a half transparent fill ----
  static void Chunk(Stream s, string type, params byte[][] parts) {
    var d = Encoding.ASCII.GetBytes(type).Concat(parts.SelectMany(p => p)).ToArray(); uint c = 0xffffffff;
    foreach (var v in d) { c ^= v; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1; }
    s.Write(Be(d.Length - 4), 0, 4); s.Write(d, 0, d.Length); s.Write(Be((int)~c), 0, 4);
  }
  static byte[] Be(int v) { return new[] { (byte)(v >> 24), (byte)(v >> 16), (byte)(v >> 8), (byte)v }; }
  public static void WriteFilm(string path, int w, int h, int[] colours, short delayMs) {
    using (var f = File.Create(path)) {
      f.Write(new byte[] { 137, 80, 78, 71, 13, 10, 26, 10 }, 0, 8); Chunk(f, "IHDR", Be(w), Be(h), new byte[] { 8, 6, 0, 0, 0 }); Chunk(f, "acTL", Be(colours.Length), Be(0)); int seq = 0;
      for (int n = 0; n < colours.Length; n++) {
        Chunk(f, "fcTL", Be(seq++), Be(w), Be(h), Be(0), Be(0), new byte[] { (byte)(delayMs >> 8), (byte)delayMs, 3, 232, 0, 0 });
        var m = new MemoryStream(); using (var z = new System.IO.Compression.ZLibStream(m, System.IO.Compression.CompressionLevel.Optimal, true))
          for (int y = 0; y < h; y++) { z.WriteByte(0); for (int x = 0; x < w; x++) { bool edge = x < 8 || y < 8 || x >= w - 8 || y >= h - 8; z.WriteByte((byte)(colours[n] >> 16)); z.WriteByte((byte)(colours[n] >> 8)); z.WriteByte((byte)colours[n]); z.WriteByte((byte)(edge ? 255 : 128)); } }
        if (n == 0) Chunk(f, "IDAT", m.ToArray()); else Chunk(f, "fdAT", Be(seq++), m.ToArray());
      }
      Chunk(f, "IEND");
    }
  }
  // ---- watcher: every change of the front, the focus and the visible windows of areka ----
  static volatile bool stop; static Thread watcher; public static long Samples; public static double MaxGapMs;
  public static void Watch(uint pid, string path) {
    stop = false; watcher = new Thread(() => { using (var f = new StreamWriter(path, false)) { f.AutoFlush = true;
        var last = new Dictionary<IntPtr, string>(); string front = ""; var sw = System.Diagnostics.Stopwatch.StartNew(); double prev = 0;
        while (!stop) {
          var t = Now(); var now = sw.Elapsed.TotalMilliseconds; if (Samples++ > 0) MaxGapMs = Math.Max(MaxGapMs, now - prev); prev = now;
          var fr = Front(); if (fr != front) { front = fr; f.WriteLine(t + " WATCH front " + fr); }
          var cur = Windows(pid).ToDictionary(w => w.H, w => w.ToString());
          foreach (var h in last.Keys.Where(h => !cur.ContainsKey(h)).ToList()) { f.WriteLine(t + " WATCH gone " + last[h]); last.Remove(h); }
          foreach (var k in cur) { string p; if (!last.TryGetValue(k.Key, out p)) f.WriteLine(t + " WATCH new " + k.Value); else if (p != k.Value) f.WriteLine(t + " WATCH changed " + k.Value); last[k.Key] = k.Value; }
          Thread.Sleep(6);
        } } });
    watcher.IsBackground = true; watcher.Start();
  }
  public static void EndWatch() { stop = true; if (watcher != null) watcher.Join(2000); }
}
'@

# ---- output ----
$Detail = "$Run\steps.log"
function Note([string]$Line) { Add-Content -LiteralPath $Detail "$([D]::Now()) STEP $Line" }
function Say([string]$Line) {
    $Line = [regex]::Replace($Line, '[^\x20-\x7e]', { param($m) '\u{0:x4}' -f [int]$m.Value[0] })
    Write-Host $Line; Note $Line
}
$script:Bad = 0
$script:Quiet = $false   # the dry run makes checks fail on purpose
function Expect([bool]$Ok, [string]$What) { if ($Ok) { Note "ok  $What" } else { $script:Bad++; if ($Quiet) { Note "BAD $What" } else { Say "  BAD $What" } } }

# ---- the test root: the samples of the repository and light ghosts that fill the lists ----
# What each row has to show. The sizes are written here by hand: they are what the samples hold, not what areka reads.
# Rows are numbered in the order of the menu, children included; the lists are in the byte order of the folder names.
$FILM = 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00; $FILM_MS = 500
$BIG = @{ 10 = 300, 2000; 11 = 2400, 1700 }   # too tall for the screen; too wide for both sides of the menu too
$GhostRows = @(
    @{ Folder = 'anim'; File = 'thumbnail.png'; W = 160; H = 120; Film = $true }
    @{ Folder = 'claudia'; File = 'thumbnail.png'; W = 560; H = 315 }
    @{ Folder = 'emo2'; File = 'thumbnail.jpg'; W = 450; H = 600 }
    @{ Folder = 'konnoyayame'; File = 'thumbnail.pnr'; W = 200; H = 163; Clear = $true }
) + @(1..$GHOSTS | ForEach-Object { @{ Folder = 'z{0:00}' -f $_; File = 'thumbnail.png'; W = $BIG[$_] ? $BIG[$_][0] : ($_ % 2) ? 140 : 240; H = $BIG[$_] ? $BIG[$_][1] : ($_ % 2) ? 220 : 160 } })
$ShellRows = @(
    @{ Folder = 'anim'; File = 'thumbnail.png'; W = 160; H = 120; Film = $true }
    @{ Folder = 'konno'; File = 'thumbnail.pnr'; W = 165; H = 175; Clear = $true }
    @{ Folder = 'master' }
)
$BalloonRows = @(
    @{ Folder = 'emo2-kakukaku' }   # inside the ghost, so it comes first
    @{ Folder = 'StayseeBalloon'; File = 'thumbnail.pnr'; W = 176; H = 43; Clear = $true }
    @{ Folder = 'anim'; File = 'thumbnail.png'; W = 160; H = 120; Film = $true }
    @{ Folder = 'claudia'; File = 'thumbnail.pnr'; W = 400; H = 206; Clear = $true }
    @{ Folder = 'claudia_vertical'; File = 'thumbnail.pnr'; W = 383; H = 215; Clear = $true }
)
$HEAD_GHOST = 0; $HEAD_CALL = $GhostRows.Count + 1
$HEAD_SHELL = $HEAD_CALL + $GhostRows.Count + 2; $HEAD_BALLOON = $HEAD_SHELL + $ShellRows.Count + 1
$ROW_EMO2 = 3; $ROW_KONNO = 4; $GREY = $HEAD_CALL + $ROW_EMO2   # a running ghost cannot be called
$Items = @{}
foreach ($l in @($HEAD_GHOST, $GhostRows, "$V\root\ghost"), @($HEAD_CALL, $GhostRows, "$V\root\ghost"), @($HEAD_SHELL, $ShellRows, "$V\root\ghost\emo2\shell"), @($HEAD_BALLOON, $BalloonRows, "$V\root\balloon")) {
    $n = $l[0]
    foreach ($r in $l[1]) { $n++; $Items[$n] = @{ Folder = $r.Folder; Path = $r['File'] ? "$($l[2])\$($r.Folder)\$($r.File)" : ''; W = $r['W']; H = $r['H']; Film = [bool]$r['Film']; Clear = [bool]$r['Clear'] } }
}
# An opaque frame of 8 px around a half transparent fill of the same colour. Two kinds, so that neighbours differ in size and colour.
function Save-Thumbnail([string]$Path, [int]$Wd, [int]$Ht, [int]$R, [int]$G, [int]$B) {
    $bmp = [Drawing.Bitmap]::new($Wd, $Ht, [Drawing.Imaging.PixelFormat]::Format32bppArgb); $draw = [Drawing.Graphics]::FromImage($bmp)
    $fill = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(128, $R, $G, $B))
    try {
        $draw.CompositingMode = 'SourceCopy'; $draw.Clear([Drawing.Color]::FromArgb($R, $G, $B)); $draw.FillRectangle($fill, 8, 8, $Wd - 16, $Ht - 16)
        $bmp.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $fill.Dispose(); $draw.Dispose(); $bmp.Dispose() }
}
# Unpacks a sample of vendors\sample_ghost into target and copies it once: neither the archive nor an installed ghost is written.
function Copy-Sample([string]$Name) {
    if (Test-Path "$V\sample\$Name") { return }
    $lines = cargo run -q --locked --manifest-path "$W\Cargo.toml" -p sample-ghost-kit --bin nar-sample-path -- $Name
    if ($LASTEXITCODE -ne 0) { throw "nar-sample-path $Name exit=$LASTEXITCODE" }
    $null = New-Item -ItemType Directory -Force "$V\sample"
    Copy-Item -LiteralPath (($lines | Where-Object { $_ -like 'folder=*' } | Select-Object -First 1) -replace '^folder=', '') -Destination "$V\sample\$Name" -Recurse
}
function Edit-Text([string]$Path, [string]$Pattern, [string]$With) {
    $t = [IO.File]::ReadAllText($Path); $new = [regex]::Replace($t, $Pattern, $With)
    if ($new -ceq $t) { throw "nothing to change in $Path by $Pattern" }
    [IO.File]::WriteAllText($Path, $new)
}
function New-Root {
    foreach ($s in 'emo2', 'konnoyayame', 'claudia', 'StayseeBalloon') { Copy-Sample $s }
    $s = "$V\sample"; $g = "$V\root\ghost"; $b = "$V\root\balloon"
    foreach ($d in "$V\root", "$V\profile") { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
    $null = New-Item -ItemType Directory -Force $g, $b, "$V\profile"
    foreach ($n in 'emo2', 'konnoyayame', 'claudia') { Copy-Item -LiteralPath "$s\$n" -Destination "$g\$n" -Recurse }
    foreach ($n in 'claudia', 'claudia_vertical') { Copy-Item -LiteralPath "$s\claudia\balloon\$n" -Destination "$b\$n" -Recurse }
    foreach ($n in 'emo2-kakukaku', 'anim') { Copy-Item -LiteralPath "$s\emo2\balloon\emo2-kakukaku" -Destination "$b\$n" -Recurse }
    Copy-Item -LiteralPath "$s\StayseeBalloon" -Destination "$b\StayseeBalloon" -Recurse
    # The eyes blink every second whatever the talk chooses: that shows whether the character is alive.
    $master = "$g\emo2\shell\master"
    Edit-Text "$master\surfaces.txt" 'bind\+random,4' 'bind+random,1'
    Edit-Text "$master\surfaces.txt" '(?m)^animation1403\.interval,bind\r?$' "animation1403.interval,bind+random,1`r`nanimation1403.pattern1,overlay,1412,0,0,0"
    Edit-Text "$master\surfaces.txt" '1403\.pattern2,overlay,1414,0,' '1403.pattern2,overlay,1414,150,'
    Edit-Text "$master\descript.txt" '(?m)^(sakura\.bindgroup)1400(\.name.*?)\r?$' "`${1}1400`${2}`r`n`${1}1400.default,1"
    # The same character under other names, with the moving thumbnail: safe to change to.
    Copy-Item -LiteralPath $master -Destination "$g\emo2\shell\anim" -Recurse
    Copy-Item -LiteralPath $master -Destination "$g\emo2\shell\konno" -Recurse
    Copy-Item -LiteralPath "$s\konnoyayame\shell\master\thumbnail.pnr" -Destination "$g\emo2\shell\konno\thumbnail.pnr"
    foreach ($n in 'anim', 'konno') { Edit-Text "$g\emo2\shell\$n\descript.txt" '(?m)^name,.*?\r?$' "name,Shell $n" }
    Copy-Item -LiteralPath "$s\emo2" -Destination "$g\anim" -Recurse; Remove-Item -LiteralPath "$g\anim\thumbnail.jpg"
    Edit-Text "$g\anim\ghost\master\descript.txt" '(?m)^name,.*?\r?$' 'name,Anim'
    Edit-Text "$b\anim\descript.txt" '(?m)^name,.*?\r?$' 'name,Balloon anim'
    foreach ($d in "$g\anim", "$g\emo2\shell\anim", "$b\anim") { [D]::WriteFilm("$d\thumbnail.png", 160, 120, $FILM, $FILM_MS) }
    foreach ($i in 1..$GHOSTS) {
        $z = "$g\z{0:00}" -f $i
        $null = New-Item -ItemType Directory -Force "$z\ghost\master", "$z\shell\master"
        [IO.File]::WriteAllText("$z\install.txt", "charset,UTF-8`r`ntype,ghost`r`nname,Row $i`r`ndirectory,z{0:00}`r`n" -f $i)
        [IO.File]::WriteAllText("$z\ghost\master\descript.txt", "charset,UTF-8`r`ntype,ghost`r`nname,$('Row {0:00}' -f $i)`r`nsakura.name,Row`r`nkero.name,Row`r`n")
        Copy-Item -LiteralPath "$s\emo2\shell\master\descript.txt" -Destination "$z\shell\master\descript.txt"
        $r = $GhostRows | Where-Object { $_.Folder -eq (Split-Path $z -Leaf) }
        if ($i % 2) { Save-Thumbnail "$z\thumbnail.png" $r.W $r.H 0 128 255 } else { Save-Thumbnail "$z\thumbnail.png" $r.W $r.H 255 128 0 }
    }
}
# Points inside an even patch of a picture, so that scaling does not change their colour: { X, Y, Clear, R, G, B }.
# Clear = nothing may be drawn there: no alpha, or (.pnr) the same four values as the top left pixel.
function Get-Points([string]$Path) {
    $bmp = [Drawing.Bitmap]::new($Path); $o = [Collections.Generic.List[object]]::new(); $key = $Path.EndsWith('.pnr') ? $bmp.GetPixel(0, 0).ToArgb() : $null
    try {
        # The top left pixel itself: StayseeBalloon is transparent only in its round corners.
        $c = $bmp.GetPixel(0, 0); if ($null -ne $key -or $c.A -eq 0) { $o.Add(@{ X = 0; Y = 0; Clear = $true; R = $c.R; G = $c.G; B = $c.B }) }
        for ($gy = 0; $gy -lt 22; $gy++) { for ($gx = 0; $gx -lt 22; $gx++) {
                $x = 3 + [int](($bmp.Width - 7) * $gx / 21); $y = 3 + [int](($bmp.Height - 7) * $gy / 21); $c = $bmp.GetPixel($x, $y); $even = $true
                :patch foreach ($dy in -2..2) { foreach ($dx in -2..2) { $d = $bmp.GetPixel($x + $dx, $y + $dy)
                        if ($d.A -ne $c.A -or [Math]::Abs($d.R - $c.R) -gt 5 -or [Math]::Abs($d.G - $c.G) -gt 5 -or [Math]::Abs($d.B - $c.B) -gt 5 -or ($null -ne $key -and ($d.ToArgb() -eq $key) -ne ($c.ToArgb() -eq $key))) { $even = $false; break patch } } }
                $clear = $c.A -eq 0 -or ($null -ne $key -and $c.ToArgb() -eq $key)
                if ($even -and ($clear -or $c.A -eq 255)) { $o.Add(@{ X = $x; Y = $y; Clear = $clear; R = $c.R; G = $c.G; B = $c.B }) }
            } }
    } finally { $bmp.Dispose() }
    , $o.ToArray()
}
$Points = @{}

# ---- the log of areka, read while it grows ----
$script:Pos = 0L
$script:Lines = [Collections.Generic.List[string]]::new()
$script:Told = $null; $script:Cur = $null
$script:Signals = [Collections.Generic.List[object]]::new()
$script:Shown = [Collections.Generic.List[object]]::new(); $script:Moved = [Collections.Generic.List[object]]::new(); $script:Hidden = 0
$Stdout = "$Run\areka.stdout.log"
function ConvertFrom-Rects([string]$Text) {
    $rects = [Collections.Generic.List[int[]]]::new()
    foreach ($m in [regex]::Matches($Text, 'left: (-?\d+), top: (-?\d+), right: (-?\d+), bottom: (-?\d+)')) { $rects.Add([int[]]($m.Groups[1..4].Value)) }
    , $rects.ToArray()
}
function Read-Line([string]$Line) {
    if ($Line.Contains('event="menu_pointed_signal"')) {
        if ($Line -match ' row=(\d+) item=(\S+) signal=(\w+) changed=(\w+)') {
            $s = @{ At = $Line.Substring(0, 27); Row = [int]$Matches[1]; Item = $Matches[2]; Signal = $Matches[3]; Changed = $Matches[4] -eq 'true'; Focus = [regex]::Match($Line, ' focus_state=(\w+)').Groups[1].Value }
            $script:Signals.Add($s)
            if ($s.Changed) { $script:Cur = if ($s.Signal -in 'PointerEntered', 'PointerMoved', 'GotFocus') { $s.Row } else { $null } }
        }
    }
    elseif ($Line.Contains('event="menu_thumbnail_pointed"')) {
        $row = [regex]::Match($Line, 'row=Some\((ScreenRect \{[^}]*\})\)'); $item = [regex]::Match($Line, ' item=(\d+)')
        $stages = [regex]::Match($Line, 'stages=Some\(\[(.*?)\]\)')
        $script:Told = if ($row.Success) { @{ At = $Line.Substring(0, 27); Item = [int]$item.Groups[1].Value; Row = (ConvertFrom-Rects $row.Value)[0]; Stages = ConvertFrom-Rects $stages.Value; Target = $Line.Contains(' target=true') } } else { $null }
    }
    elseif ($Line -match 'event="menu_thumbnail_shown" item=(\d+) entity=(\S+) path=(.*?) image=\((\d+), (\d+)\) frames=(\d+) rect=(RectI \{[^}]*\})(?: since_pointed=(\S+))?') {
        $script:Shown.Add(@{ At = $Line.Substring(0, 27); Item = [int]$Matches[1]; Entity = $Matches[2]; Path = $Matches[3]; W = [int]$Matches[4]; H = [int]$Matches[5]; Frames = [int]$Matches[6]; Rect = (ConvertFrom-Rects $Matches[7])[0]; Since = "$($Matches[8])"; Keys = [bool]($script:Signals.Count -and $script:Signals[-1].Signal -in 'GotFocus', 'ViewportChanged') })
    }
    elseif ($Line -match 'event="menu_thumbnail_moved" item=\d+ entity=(\S+) rect=(RectI \{[^}]*\})') { $script:Moved.Add(@{ At = $Line.Substring(0, 27); Entity = $Matches[1]; Rect = (ConvertFrom-Rects $Matches[2])[0] }) }
    elseif ($Line.Contains('event="menu_thumbnail_hidden"')) { $script:Hidden++ }
}
function Sync-Log {
    $f = [IO.FileStream]::new($Stdout, 'Open', 'Read', 'ReadWrite,Delete')
    try { $null = $f.Seek($script:Pos, 'Begin'); $b = [byte[]]::new([int]($f.Length - $script:Pos)); $n = $f.Read($b, 0, $b.Length); $script:Pos += $n } finally { $f.Dispose() }
    # Only whole lines: the last byte of a cut line may split a character.
    $end = [Array]::LastIndexOf($b, [byte]10, [Math]::Max($n - 1, 0)) + 1
    if ($n -eq 0 -or $end -eq 0) { $script:Pos -= $n; return }
    $script:Pos -= $n - $end
    foreach ($l in [Text.Encoding]::UTF8.GetString($b, 0, $end).Split("`n")) { if ($l) { $script:Lines.Add($l); Read-Line $l } }
}
function Wait-For([string]$What, [int]$Ms, [scriptblock]$Test) {
    $c = [Diagnostics.Stopwatch]::StartNew()
    while ($true) { $r = & $Test; if ($r) { return $r }; if ($c.ElapsedMilliseconds -gt $Ms) { throw "timeout: $What" }; Start-Sleep -Milliseconds 5 }
}
function Wait-Event([string]$Name, [int]$From, [int]$Ms) {
    Wait-For $Name $Ms { if ($P.HasExited) { throw "areka ended, exit=$($P.ExitCode)" }; Sync-Log; for ($i = $From; $i -lt $Lines.Count; $i++) { if ($Lines[$i].Contains("event=`"$Name`"")) { return $Lines[$i] } } }
}
# A change of balloon or shell is ignored while the ghost talks, and areka waits for the end of the talk before it closes. The greeting of a ghost that starts has its own event.
function Wait-Quiet {
    Start-Sleep -Milliseconds 800
    $null = Wait-For 'the ghost to stop talking' 40000 { Sync-Log; $on = $false; foreach ($l in $Lines) { if ($l.Contains('event="steady_talk"') -or $l.Contains('event="boot_talk"')) { $on = $true } elseif ($l.Contains('event="steady_talk_done"')) { $on = $false } }; if ($on) { Start-Sleep -Milliseconds 200 }; -not $on }
}
function Format-Signals([int]$From) { ($Signals | Select-Object -Skip $From | ForEach-Object { "$($_.At.Substring(17)) row$($_.Row) $($_.Signal) $($_.Changed) $($_.Focus)".TrimEnd() }) -join '; ' }
function Format-Told { if ($Told) { "item=$($Told.Item) target=$($Told.Target) row=$($Told.Row -join ',') stages=$(($Told.Stages | ForEach-Object { $_ -join ',' }) -join ' | ') at=$($Told.At)" } else { 'none' } }
function Get-Ms([string]$From, [string]$To) { ([datetime]$To - [datetime]$From).TotalMilliseconds }

# ---- looking ----
function Save-Shot([string]$Name, [int]$L, [int]$T, [int]$R, [int]$B) {
    $bmp = [Drawing.Bitmap]::new($R - $L, $B - $T); $g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
    try { $ok = [D]::Copy($dc, $L, $T, $R - $L, $B - $T) } finally { $g.ReleaseHdc($dc); $g.Dispose() }
    $bmp.Save("$Run\shots\$Name.png"); Note "shot $Name.png rect=$L,$T,$R,$B ok=$ok"
    $bmp
}
function Get-Bounds($Wins) {
    $s_ = $Wins | Measure-Object L, T -Minimum; $e = $Wins | Measure-Object R, B -Maximum
    [int]$s_[0].Minimum, [int]$s_[1].Minimum, [int]$e[0].Maximum, [int]$e[1].Maximum
}
# Menus and pictures with a margin, so the row highlight and the picture can be compared by eye.
function Save-MenuShot([string]$Name) {
    $all = @([D]::Menus($P.Id)) + @([D]::Pictures($P.Id)); if (-not $all) { Note "no shot $Name"; return }
    $b = Get-Bounds $all; (Save-Shot $Name ($b[0] - 20) $b[1] ($b[2] + 20) $b[3]).Dispose()
}
# The edge between the list and the picture, 4 times enlarged, for the eye.
function Save-Gap([string]$Name, $Pic, [string]$Side) {
    $x = $Side -eq 'right' ? $Pic.L : $Pic.R; $s = $Told.Row[3] - $Told.Row[1]; $bmp = Save-Shot "$Name-x1" ($x - 2 * $s) ($Pic.T - [int]($s / 2)) ($x + 2 * $s) ($Pic.T + 2 * $s)
    $big = [Drawing.Bitmap]::new($bmp.Width * 4, $bmp.Height * 4); $g = [Drawing.Graphics]::FromImage($big)
    try { $g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'; $g.DrawImage($bmp, 0, 0, $big.Width, $big.Height); $big.Save("$Run\shots\$Name-x4.png") } finally { $g.Dispose(); $big.Dispose(); $bmp.Dispose() }
}
function Note-State([string]$What) {
    Sync-Log
    Note "$What | cursor=$([D]::Cursor() -join ',') current_row=$(if ($null -eq $Cur) { 'none' } else { $Cur }) told=$(Format-Told)"
    Note "$What | $([D]::Front())"
    foreach ($w in [D]::Menus($P.Id)) { Note "$What | menu $w" }
    foreach ($w in [D]::Pictures($P.Id)) { Note "$What | picture $w" }
}
# Where a picture has to stand: the size is the picture times the scale of the screen, the top is the top of the row moved into the work area,
# the right side of its own stage comes first, then the left side of every stage. A picture taller than the work area, then one wider than both gaps,
# is made smaller in its own shape; the wider gap takes it. Side = none when there is no gap at all.
function Get-Spot([int[]]$Row, $Menus, [int[]]$Screen, [int]$Wd, [int]$Ht) {
    $w = [int][Math]::Floor(($Wd * $Screen[4] + 48) / 96); $h = [int][Math]::Floor(($Ht * $Screen[4] + 48) / 96)
    $x = ($Row[0] + $Row[2]) / 2; $y = ($Row[1] + $Row[3]) / 2; $o = @{ Side = 'none'; W = $w; H = $h }
    $own = $Menus | Where-Object { $x -ge $_.L -and $x -lt $_.R -and $y -ge $_.T -and $y -lt $_.B } | Select-Object -First 1
    if (-not $own) { return $o }
    $tall = $Screen[3] - $Screen[1]; if ($h -gt $tall) { $w = [int][Math]::Floor($w * $tall / $h + 0.5); $h = $tall }
    $top = [Math]::Max([Math]::Min($Row[1], $Screen[3] - $h), $Screen[1])
    $level = @($Menus | Where-Object { $_.T -lt $top + $h -and $top -lt $_.B }) + $own
    $left = ($level | Measure-Object L -Minimum).Minimum; $end = $Screen[2]; foreach ($s in $level) { if ($s.R -gt $own.R) { $end = [Math]::Min($end, $s.L) } }
    $gapR = [Math]::Max(0, $end - $own.R); $gapL = [Math]::Max(0, $left - $Screen[0]); $gap = [Math]::Max($gapR, $gapL); if (-not $gap) { return $o }
    if ($w -gt $gap) { $h = [int][Math]::Floor($h * $gap / $w + 0.5); $w = $gap }
    $o.W = $w; $o.H = $h; $o.T = [Math]::Max([Math]::Min($Row[1], $Screen[3] - $h), $Screen[1])
    if ($w -le $gapR) { $o.Side = 'right'; $o.L = $own.R } else { $o.Side = 'left'; $o.L = $left - $w }
    $o
}
$script:Side = ''
# After a row is pointed at: the menus are still there, areka keeps the front, and exactly the picture of that row stands beside its stage; a row without a picture has none.
function Test-Shown([string]$What, [int]$MenuCount) {
    $c = [Diagnostics.Stopwatch]::StartNew(); $script:Side = ''
    # The picture is read in the background.
    while ($true) {
        Sync-Log; $item = if ($null -ne $Cur) { $Items[$Cur] }; $want = $item -and $item.Path ? 1 : 0; $pics = @([D]::Pictures($P.Id))
        if ($c.ElapsedMilliseconds -gt 1500 -or ($pics.Count -eq $want -and $Told -and (-not $want -or ($Shown.Count -and $Shown[-1].Path.EndsWith($item.Path.Substring($V.Length), 'OrdinalIgnoreCase'))))) { break }
        Start-Sleep -Milliseconds 10
    }
    Note-State $What
    $menus = @([D]::Menus($P.Id))
    Expect ($menus.Count -eq $MenuCount) "$What menus open=$($menus.Count) wanted=$MenuCount"
    Expect ([D]::FrontPid() -eq $P.Id) "$What front still areka"
    if (-not $Told) { Expect $false "$What no row was told"; return }
    Expect ($pics.Count -eq $want) "$What row $Cur pictures=$($pics.Count) wanted=$want"
    if ($pics.Count -ne 1 -or -not $want) { return }
    $pic = $pics[0]; $s_ = $Shown[-1]
    Expect ($s_.Path.EndsWith($item.Path.Substring($V.Length), 'OrdinalIgnoreCase')) "$What row $Cur shows $($s_.Path) wanted $($item.Path)"
    Expect ($s_.W -eq $item.W -and $s_.H -eq $item.H -and $s_.Frames -eq ($item.Film ? $FILM.Count : 1)) "$What image $($s_.W)x$($s_.H) frames=$($s_.Frames) wanted $($item.W)x$($item.H)"
    $scr = [D]::ScreenAt([int](($Told.Row[0] + $Told.Row[2]) / 2), [int](($Told.Row[1] + $Told.Row[3]) / 2))
    $in = $pic.L -ge $scr[0] -and $pic.T -ge $scr[1] -and $pic.R -le $scr[2] -and $pic.B -le $scr[3]
    $over = @($menus | Where-Object { $pic.L -lt $_.R -and $_.L -lt $pic.R -and $pic.T -lt $_.B -and $_.T -lt $pic.B }).Count
    Expect $in "$What picture inside the work area $($scr[0..3] -join ','): $pic"
    Expect ($over -eq 0) "$What picture over $over menu windows: $pic"
    $spot = Get-Spot $Told.Row $menus $scr $item.W $item.H; $script:Side = $spot.Side
    if ($spot.Side -eq 'none') { Expect $false "$What a picture although there is no gap: $pic" }
    else { Expect ($pic.L -eq $spot.L -and $pic.T -eq $spot.T -and $pic.Wd -eq $spot.W -and $pic.Ht -eq $spot.H) "$What $($spot.Side) side, wanted $($spot.L),$($spot.T) $($spot.W)x$($spot.H): $pic" }
    # What Windows leaves out of the taskbar and Alt+Tab: a tool window that is not forced into them.
    Expect (($pic.Ex -band 0x80) -and -not ($pic.Ex -band 0x40000)) "$What not in the taskbar or Alt+Tab: $pic"
    if ($What -like 'list *') { Add-Content "$Run\rects.tsv" (@($S, $scr[4], $What.Substring(5), $item.Path.Substring($V.Length + 6), "$($item.W)x$($item.H)", ($Told.Row -join ','), (($menus | ForEach-Object { "$($_.L),$($_.T),$($_.R),$($_.B)" }) -join ' | '), "$($pic.L),$($pic.T),$($pic.R),$($pic.B)", $spot.Side, "over=$over", "inside=$in", "since=$($s_.Since)") -join "`t") }
}
function Test-None([string]$What, [int]$MenuCount) {
    Note-State $What
    $menus = @([D]::Menus($P.Id)).Count; $pics = @([D]::Pictures($P.Id)).Count
    Expect ($null -eq $Told) "$What nothing is told"
    Expect ($pics -eq 0) "$What pictures=$pics wanted=0"
    if ($MenuCount -ge 0) { Expect ($menus -eq $MenuCount) "$What menus open=$menus wanted=$MenuCount" }
}
function Test-Near($C, [int]$R, [int]$G, [int]$B, [int]$By = 20) { [Math]::Abs($C.R - $R) -le $By -and [Math]::Abs($C.G - $G) -le $By -and [Math]::Abs($C.B - $B) -le $By }
# The pixels on the screen against the file. The magenta window stands behind the picture, so a transparent point shows magenta.
function Test-Pixels([string]$What, $Item, $Shot) {
    $solid = @($Points[$Item.Path] | Where-Object { -not $_.Clear }); $clear = @($Points[$Item.Path] | Where-Object { $_.Clear }); $hit = 0; $through = 0
    $at = { param($p_) $Shot.GetPixel([int][Math]::Floor(($p_.X + 0.5) * $Shot.Width / $Item.W), [int][Math]::Floor(($p_.Y + 0.5) * $Shot.Height / $Item.H)) }
    foreach ($q in $solid) { if (Test-Near (& $at $q) $q.R $q.G $q.B) { $hit++ } }
    foreach ($q in $clear) { if (Test-Near (& $at $q) 255 0 255) { $through++ } }
    Expect ($solid.Count -ge 5 -and $hit -ge 0.9 * $solid.Count) "$What pixels like the file: $hit of $($solid.Count)"
    if ($Item.Clear) { Expect ($clear.Count -ge 1 -and $through -ge 0.9 * $clear.Count) "$What transparent points that show the window behind: $through of $($clear.Count)" }
}
# One frame of the moving picture: the frame has a colour of the film and the half fill mixes the same colour with the magenta behind it.
function Test-FilmPixels([string]$What, $Shot) {
    $c1 = $Shot.GetPixel([int]($Shot.Width / 2), 3); $c2 = $Shot.GetPixel([int]($Shot.Width / 2), [int]($Shot.Height / 2)); $ok = $false
    foreach ($c in $FILM) { $r = $c -shr 16; $g = $c -shr 8 -band 255; $b = $c -band 255; if ((Test-Near $c1 $r $g $b) -and (Test-Near $c2 (($r + 255) / 2) ($g / 2) (($b + 255) / 2))) { $ok = $true } }
    Expect $ok "$What frame $($c1.R),$($c1.G),$($c1.B) and half fill $($c2.R),$($c2.G),$($c2.B) are of one frame of the film"
}
# '' when the colours changed on time, else the reason. $Seen: "time R G B" at each change; the first is where the looking began.
function Get-FilmFault([string]$ShownAt, [string[]]$Seen) {
    if ($Seen.Count -lt 6) { return "only $($Seen.Count) colours seen" }
    foreach ($i in 0..($Seen.Count - 1)) {
        $p_ = $Seen[$i].Split(' '); $ms = Get-Ms $ShownAt $p_[0]; $n = 0..3 | Where-Object { Test-Near @{ R = [int]$p_[1]; G = [int]$p_[2]; B = [int]$p_[3] } ($FILM[$_] -shr 16) ($FILM[$_] -shr 8 -band 255) ($FILM[$_] -band 255) } | Select-Object -First 1
        if ($null -eq $n) { return "no frame has the colour $($Seen[$i])" }
        $step = $i -eq 0 ? [int][Math]::Floor($ms / $FILM_MS) : [int][Math]::Round($ms / $FILM_MS)
        if ($i -eq 0 -and $step % 4 -ne $n -and ($ms % $FILM_MS) -lt 120) { $step-- }   # looked just before the screen changed
        if ($step % 4 -ne $n) { return "frame $n at $([int]$ms) ms, wanted $($step % 4)" }
        if ($i -and $step -ne $last + 1) { return "a frame was left out before $([int]$ms) ms" }; $last = $step
        if ($i -and [Math]::Abs($ms - $step * $FILM_MS) -gt 120) { return "frame $n came at $([int]$ms) ms, wanted $($step * $FILM_MS)" }
    }
    ''
}
# The told row rectangle against real pointer hits. A row answers inside a margin of 2 of its 31 units; the pointer hits no row on the margin.
function Test-Edges([string]$What) {
    Sync-Log; if (-not $Told) { Expect $false "$What edges: no row was told"; return }
    $row = $Cur; $r = $Told.Row; $x = [int](($r[0] + $r[2]) / 2); $m = [int](($r[3] - $r[1]) * 2 / 31)
    foreach ($e in @(@('top inner', ($r[1] + $m + 2), $true), @('top margin', ($r[1] + 1), $false), @('top outer', ($r[1] - $m - 2), $false), @('bottom inner', ($r[3] - $m - 3), $true), @('bottom margin', ($r[3] - 1), $false), @('bottom outer', ($r[3] + $m + 2), $false))) {
        [D]::Move($x, $e[1]); Start-Sleep -Milliseconds 120; Sync-Log
        Expect (($Cur -eq $row) -eq $e[2]) "$What edge $($e[0]) y=$($e[1]) current=$Cur row=$row same_wanted=$($e[2])"
    }
    [D]::Move($x, [int](($r[1] + $r[3]) / 2)); Start-Sleep -Milliseconds 150
}
# Told stages against the windows as they are now.
function Test-Stages([string]$What) {
    Sync-Log; if (-not $Told) { Expect $false "$What stages: no row was told"; return }
    $told_ = @($Told.Stages | ForEach-Object { $_ -join ',' } | Sort-Object); $now = @([D]::Menus($P.Id) | ForEach-Object { "$($_.L),$($_.T),$($_.R),$($_.B)" } | Sort-Object)
    Expect (($told_ -join ' ') -eq ($now -join ' ')) "$What told stages [$($told_ -join ' ')] now [$($now -join ' ')]"
}

# ---- moving ----
# Windows drops made input while an elevated window (Task Manager) has the input. One small move and back tells it; '' = the mouse moves.
function Get-MouseBlock([scriptblock]$Mover = { param($x, $y) [D]::Move($x, $y) }) {
    $c = [D]::Cursor(); $b = [D]::ScreenAt($c[0], $c[1])
    $dx = if ($c[0] -lt ($b[5] + $b[7]) / 2) { 5 } else { -5 }
    try { & $Mover ($c[0] + $dx) $c[1]; & $Mover $c[0] $c[1]; return '' }
    catch {
        $names = foreach ($id in [D]::FrontPid(), [D]::PidOf([D]::Under($c[0], $c[1]))) { "$((Get-Process -Id $id -ErrorAction Ignore).ProcessName) pid=$id" }
        return "the mouse cannot be moved: $($_.Exception.GetBaseException().Message) | front window: $($names[0]) | under the cursor: $($names[1]) | $([D]::Front())"
    }
}
function Move-Rest([int]$X, [int]$Y, [int]$Ms = 450) { [D]::Move($X, $Y); Start-Sleep -Milliseconds $Ms; Sync-Log }
# Moves in small steps, as a hand does: across first, then up or down.
function Move-Glide([int]$X, [int]$Y, [int]$Ms = 450) {
    $c = [D]::Cursor(); $stops = @(, @($X, $c[1])) + @(, @($X, $Y))
    foreach ($to in $stops) {
        $c = [D]::Cursor(); $n = [Math]::Max(1, [int]([Math]::Max([Math]::Abs($to[0] - $c[0]), [Math]::Abs($to[1] - $c[1])) / 10))
        for ($i = 1; $i -le $n; $i++) { [D]::Move($c[0] + [int](($to[0] - $c[0]) * $i / $n), $c[1] + [int](($to[1] - $c[1]) * $i / $n)); Start-Sleep -Milliseconds 4 }
    }
    if ($Ms) { Start-Sleep -Milliseconds $Ms; Sync-Log }
}
# True when the content of a menu window moved between two pictures of it.
function Test-Moved($A, $B) {
    $n = 0; $x0 = [int]($A.Width * 0.15); $x1 = [int]($A.Width * 0.6)
    for ($y = 20; $y -lt $A.Height - 20; $y += 7) { for ($x = $x0; $x -lt $x1; $x += 7) { if ([Math]::Abs($A.GetPixel($x, $y).G - $B.GetPixel($x, $y).G) -gt 60) { $n++ } } }
    $n -gt 40
}
function Press-Key([int]$Vk, [int]$Ms = 300) { [D]::Key($P.Id, $Vk); Start-Sleep -Milliseconds $Ms; Sync-Log }
$DOWN = 0x28; $UP = 0x26; $RIGHT = 0x27; $ESC = 0x1B; $ENTER = 0x0D
function Close-Menu {
    for ($i = 0; $i -lt 4 -and @([D]::Menus($P.Id)).Count; $i++) { [D]::Key($P.Id, $ESC); Start-Sleep -Milliseconds 250 }
    if (@([D]::Menus($P.Id)).Count) { throw 'the menu did not close with Esc' }
}
# The main character is the largest one at the start. Later it is the same window: on the second screen it is smaller than the other character.
$script:CharH = [IntPtr]::Zero
function Get-Character {
    if ($CharH -ne [IntPtr]::Zero) { $c = [D]::Windows($P.Id) | Where-Object { $_.H -eq $CharH }; if (-not $c) { throw 'the character window is gone' }; return $c }
    $c = Wait-For 'the character window' 30000 { [D]::Windows($P.Id) | Where-Object { -not $_.Owned -and $_.Wd -gt 200 -and $_.Ht -gt 300 -and $_.Class -notlike 'areka-reactor*' } | Sort-Object { - $_.Wd * $_.Ht } | Select-Object -First 1 }
    $script:CharH = $c.H; $c
}
# Puts the cursor on an opaque point of the character, from the top down.
function Set-OnCharacter {
    $c = Get-Character
    foreach ($fy in 0.12, 0.18, 0.25, 0.35, 0.5, 0.65) { foreach ($fx in 0.5, 0.42, 0.58, 0.3, 0.7) {
            $x = [int]($c.L + $c.Wd * $fx); $y = [int]($c.T + $c.Ht * $fy)
            [D]::Move($x, $y); Start-Sleep -Milliseconds 80
            if ([D]::Under($x, $y) -eq $c.H) { return }
        } }
    throw "no point of the character can be pressed, window $c"
}
function Open-Menu {
    Close-Menu; Sync-Log; $from = $Lines.Count; Set-OnCharacter
    $before = [D]::Front(); [D]::Press($P.Id, $true)
    $opened = Wait-Event 'reactor_part_opened' $from 6000
    Start-Sleep -Milliseconds 450
    Note "opened | before: $before | after: $([D]::Front())"; Note "opened | $opened"
    $w = @([D]::Menus($P.Id)); if ($w.Count -ne 1) { throw "menu windows after open=$($w.Count)" }
    $w[0]
}
# Which row answers at which y, from the signals on the way down. Independent of the rectangles areka reads.
# A submenu heading tells only that the pointer left it, so its band runs from the end of the band above. A row without any signal gives no band.
function ConvertTo-Bands($Samples, [int]$Top, [int]$X) {
    $bands = [ordered]@{}; $from = $Top
    foreach ($m in $Samples) {
        foreach ($g in $m.Signals) {
            if ($g.Signal -notin 'PointerEntered', 'PointerExited') { continue }
            $key = "$($g.Row)"
            if ($g.Signal -eq 'PointerEntered') { if (-not $bands.Contains($key)) { $bands[$key] = @{ Row = $g.Row; Item = $g.Item; Y0 = $m.Y; Y1 = $m.Y; X = $X; Via = 'enter' } } }
            elseif ($bands.Contains($key)) { $bands[$key].Y1 = [Math]::Max($m.Y - 12, $bands[$key].Y0); $from = $m.Y }
            else { $bands[$key] = @{ Row = $g.Row; Item = $g.Item; Y0 = $from; Y1 = [Math]::Max($m.Y - 12, $from); X = $X; Via = 'exit' }; $from = $m.Y }
        }
    }
    , @($bands.Values)
}
function Read-Bands($Popup) {
    # The window is taller than the menu by the shadow, and at the edge of the screen that part lies outside. No row stands there; a heading that is missing is an error of the caller.
    $x = $Popup.L + [int]($Popup.Wd * 0.4); $end = [Math]::Min($Popup.B, [D]::ScreenAt($x, $Popup.T)[8] - 1); $samples = [Collections.Generic.List[object]]::new()
    Sync-Log; $n = $Signals.Count
    for ($y = $Popup.T + 12; $y -le $end; $y += 12) {
        [D]::Move($x, $y); Start-Sleep -Milliseconds 28; Sync-Log
        if ($Signals.Count -gt $n) { $samples.Add(@{ Y = $y; Signals = $Signals.GetRange($n, $Signals.Count - $n).ToArray() }); $n = $Signals.Count }
    }
    $bands = ConvertTo-Bands $samples ($Popup.T + 12) $x
    foreach ($b in $bands) { Note "band row=$($b.Row) item=$($b.Item) y=$($b.Y0)..$($b.Y1) via=$($b.Via)" }
    , $bands
}
$script:Bands = @{}
# Opens the menu and gives its rows; the rows are read again only when the menu stands somewhere else.
function Open-Known([scriptblock]$Open = { Open-Menu }) {
    $w = & $Open; $key = "$($w.L),$($w.T),$($w.R),$($w.B)"
    if (-not $script:Bands.ContainsKey($key)) {
        $b = Read-Bands $w; $script:Bands[$key] = $b; Say "  note: root rows that answered=$($b.Count): $(($b | ForEach-Object Row) -join ',')"
        foreach ($h in $HEAD_GHOST, $HEAD_CALL, $HEAD_SHELL, $HEAD_BALLOON) { if ($h -notin ($b | ForEach-Object Row)) { throw "heading row $h did not answer" } }
        $w = & $Open; if ("$($w.L),$($w.T),$($w.R),$($w.B)" -ne $key) { Note "the menu moved from $key" }
    }
    $rows = $script:Bands[$key]
    @{ W = $w; Rows = $rows; Items = @($rows | Where-Object { $_.Item -ne 'None' }) }
}
function Get-Mid($Band) { [int](($Band.Y0 + $Band.Y1) / 2) }
function Get-Head($M, [int]$Row) { $M.Rows | Where-Object { $_.Row -eq $Row } | Select-Object -First 1 }
# Hovers a heading and gives its submenu window as soon as it shows.
function Open-Sub($M, [int]$Row) {
    $h = Get-Head $M $Row
    [D]::Move($h.X, (Get-Mid $h))
    Wait-For "the submenu of row $Row" 3000 { [D]::Menus($P.Id) | Where-Object { $_.H -ne $M.W.H } | Select-Object -First 1 }
}
# Remembers where the told row stands, so that its neighbours can be reached by their number.
$script:Base = $null
function Set-Base { $r = $Told.Row; $script:Base = @{ Row = $Cur; X = [int](($r[0] + $r[2]) / 2); Y = ($r[1] + $r[3]) / 2; H = 31 * [D]::ScreenAt($r[0], $r[1])[4] / 96 } }
function Move-ToRow([int]$Row, [int]$Ms = 450, [switch]$Jump) {
    $y = [int]($Base.Y + ($Row - $Base.Row) * $Base.H)
    if ($Jump) { Move-Rest $Base.X $y $Ms } else { Move-Glide $Base.X $y $Ms }
}
function Set-OnRow([int]$Row, [int]$Ms = 450, [switch]$Jump) {
    Move-ToRow $Row $Ms -Jump:$Jump
    Expect ($Cur -eq $Row) "the pointer is on row $Row ($(if ($null -eq $Cur) { 'none' } else { $Cur }))"; if ($Told) { Set-Base }
}
# Opens a list by hovering its heading and glides onto one of its rows.
# The submenu window still moves right after it shows, and the menu closes it after the menu delay when the pointer jumps there and rests. So wait, then glide.
function Enter-List($M, [int]$Head, [int]$Row, [int]$Settle = 500) {
    $null = Open-Sub $M $Head; Start-Sleep -Milliseconds $Settle
    $w = [D]::Menus($P.Id) | Where-Object { $_.H -ne $M.W.H } | Select-Object -First 1; if (-not $w) { throw 'the submenu is gone' }
    $x = [int](($w.L + $w.R) / 2); Move-Glide $x ([D]::Cursor()[1]) 150
    # The pointer may have stopped on the margin between two rows.
    foreach ($i in 1..6) { if ($Told -and $Items[$Cur]) { break }; Move-Rest $x ([D]::Cursor()[1] + 7) 150 }
    if (-not $Told -or -not $Items[$Cur]) { throw "no row of the list of heading $Head was told" }
    Set-Base; Set-OnRow $Row
    $w
}
# After a key: the row that got the focus is the current one. A row of the lists shows its picture; a heading and the rows of the first level have none.
function Test-Key([string]$What, [int]$MenuCount = -1) {
    Sync-Log; $g = $Signals | Where-Object Signal -eq 'GotFocus' | Select-Object -Last 1
    if (-not $g) { Expect $false "$What no GotFocus so far"; return }
    Expect ($Cur -eq $g.Row) "$What current=$Cur, last GotFocus on row $($g.Row)"
    if ($MenuCount -lt 0) { $MenuCount = @([D]::Menus($P.Id)).Count; Expect ($MenuCount -gt 0) "$What the menu is open" }
    if ($g.Item -eq 'None') { Test-None $What $MenuCount } else { Test-Shown $What $MenuCount }
}
# Moves the selection inside the open level until the wanted row has it. The menu may open with the first row already selected.
function Select-ByKey([int]$Row) {
    foreach ($i in 1..25) { Press-Key $DOWN 120; if ($Cur -eq $Row) { return } }
    throw "the keys did not reach row $Row, current=$Cur"
}
# Opens the submenu of a heading by keys; the first child gets the selection.
function Open-SubByKey([int]$Row) {
    Select-ByKey $Row; [D]::Key($P.Id, $RIGHT)
    $null = Wait-For "the submenu of row $Row by key" 3000 { Sync-Log; @([D]::Menus($P.Id)).Count -ge 2 -and $null -ne $Cur -and $Cur -ne $Row }
}
function Set-Outside($M, [int]$Ms = 250) { Move-Rest ($M.W.L - 60) ($M.W.T + 6) $Ms }
# Leaves the lists: the picture has to go before the menu delay (400 ms) closes the submenu, because then it goes anyway.
function Test-Gone([string]$What, [int]$X, [int]$Y, [switch]$Glide) {
    Expect (@([D]::Pictures($P.Id)).Count -eq 1) "$What a picture is there before"
    $n = $Signals.Count; if ($Glide) { Move-Glide $X $Y 0 } else { [D]::Move($X, $Y) }
    $c = [Diagnostics.Stopwatch]::StartNew(); while (@([D]::Pictures($P.Id)).Count -and $c.ElapsedMilliseconds -lt 1500) { Start-Sleep -Milliseconds 3 }
    $ms = $c.ElapsedMilliseconds; $open = @([D]::Menus($P.Id)).Count
    Expect ($ms -lt 350 -and $open -eq 2) "$What the picture went after $ms ms with $open menus open (wanted under 350 ms, 2 menus)"
    Start-Sleep -Milliseconds 700; Note "$What under=$([D]::Name([D]::Under($X, $Y))) signals: $(Format-Signals $n)"; Test-None $What -1
}
# Opens the menu from the icon in the notification area. A new icon hides behind the chevron: then the icon reports the rectangle of the chevron.
function Open-FromIcon {
    Close-Menu; Sync-Log; $line = $Lines | Where-Object { $_.Contains('event="tray_icon_shown"') } | Select-Object -Last 1
    $uid = [uint32][regex]::Match("$line", ' uid=(\d+)').Groups[1].Value; $tray = [D]::TrayPid(); $pressed = $false
    foreach ($i in 1..4) {
        $r = [D]::IconRect($P.Id, $uid); if (-not $r) { throw "the icon $uid has no place" }
        $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2); $o = [D]::ShownRect('TopLevelWindowForOverflowXamlIsland'); Note "icon $uid at $($r -join ',') overflow=$($o -join ',')"
        $inside = $o -and $x -ge $o[0] -and $x -lt $o[2] -and $y -ge $o[1] -and $y -lt $o[3]
        [D]::Move($x, $y); Start-Sleep -Milliseconds 150
        # No overflow after a press on the rectangle: the icon itself stands on the taskbar.
        if ($inside -or $pressed) { break }
        [D]::Press($tray, $false); $pressed = -not $o; Start-Sleep -Milliseconds 900
        if ([D]::ShownRect('TopLevelWindowForOverflowXamlIsland')) { $pressed = $false }
    }
    Sync-Log; $from = $Lines.Count; [D]::Press($tray, $true); Note "icon menu | $(Wait-Event 'tray_icon_click' $from 4000)"; $null = Wait-Event 'reactor_part_opened' $from 6000
    Start-Sleep -Milliseconds 600; $w = @([D]::Menus($P.Id)); if ($w.Count -ne 1) { throw "menu windows from the icon=$($w.Count)" }
    $w[0]
}
# Chooses the row pointed at with $Act and waits for the change it causes. A ghost that begins to talk at that moment refuses, so once more.
function Test-Choice([string]$What, [scriptblock]$Point, [scriptblock]$Act, [string]$Done, [string]$With) {
    foreach ($try in 1..2) {
        Wait-Quiet; & $Point; Sync-Log; $from = $Lines.Count; & $Act
        $c = [Diagnostics.Stopwatch]::StartNew(); while ((@([D]::Menus($P.Id)).Count -or @([D]::Pictures($P.Id)).Count) -and $c.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 5 }
        Expect ($c.ElapsedMilliseconds -lt 1000) "$What menu and picture are gone after the choice ($($c.ElapsedMilliseconds) ms)"
        $line = Wait-For "$Done $With" 30000 { Sync-Log; for ($i = $From; $i -lt $Lines.Count; $i++) { if ($Lines[$i].Contains("event=`"$Done`"") -and $Lines[$i].Contains($With) -or $Lines[$i].Contains('event="skin_switch_not_steady"')) { return $Lines[$i] } } }
        if (-not $line.Contains('not_steady')) { break }; Say "  note: $What refused while the ghost talked, try $try"
    }
    Expect ($line.Contains($With)) "$What $line"; Start-Sleep -Milliseconds 1500; $script:CharH = [IntPtr]::Zero
}

# ---- the steps ----
$Steps = [ordered]@{
    # The four lists: each sample row beside its stage, the size, the file, and the pixels over a magenta window. The rectangles go to rects.tsv.
    lists = {
        foreach ($l in @('ghost', $HEAD_GHOST, 5), @('call', $HEAD_CALL, 5), @('shell', $HEAD_SHELL, 3), @('balloon', $HEAD_BALLOON, 5)) {
            $m = Open-Known; $null = Enter-List $m $l[1] ($l[1] + 1)
            foreach ($i in 1..$l[2]) {
                $row = $l[1] + $i; $item = $Items[$row]; $what = "list $($l[0]) $($item.Folder)"
                if ($row -eq $GREY) { Move-ToRow $row; Test-None "$what (running, grey)" 2; continue }
                Set-OnRow $row; Test-Shown $what 2; $pic = [D]::Pictures($P.Id) | Select-Object -First 1
                if (-not $item.Path) { continue }; if (-not $pic) { Expect $false "$what no picture"; continue }
                if ($l[0] -eq 'ghost' -and $item.Folder -in 'claudia', 'z01') { Save-Gap "$S-gap-$Side-$($item.Folder)" $pic $Side }
                [D]::ShowTarget($pic.L, $pic.T, $pic.Wd, $pic.Ht); Start-Sleep -Milliseconds 150
                Move-ToRow ($i -eq $l[2] ? $row - 1 : $row + 1) 150; Set-OnRow $row; Test-Shown "again $what" 2
                $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { Expect $false "$what no picture over the window"; continue }
                $shot = Save-Shot "$S-$($l[0])-$($item.Folder)" $pic.L $pic.T $pic.R $pic.B
                if ($item.Film) { Test-FilmPixels $what $shot } else { Test-Pixels $what $item $shot }
                $shot.Dispose(); [D]::HideTarget(); Save-MenuShot "$S-$($l[0])-$($item.Folder)-menu"
            }
        }
    }
    anim  = {
        $m = Open-Known; $null = Enter-List $m $HEAD_GHOST 2; Set-OnRow 1; Test-Shown 'film' 2
        $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'no picture' }
        $at = $Shown[-1].At; $seen = [D]::Colours([int](($pic.L + $pic.R) / 2), $pic.T + 3, 3300); Note "film shown at $at colours: $($seen -join ' | ')"
        $why = Get-FilmFault $at $seen; Expect (-not $why) "film frames in order and on time $why"
    }
    hover = {
        $m = Open-Known; $null = Enter-List $m $HEAD_GHOST $ROW_KONNO; Test-Shown 'row 4' 2; $n = $Shown.Count
        Set-OnRow 5 700 -Jump; Test-Shown 'row 5' 2
        foreach ($i in 1..12) { Move-ToRow 4 20 -Jump; Move-ToRow 5 20 -Jump }
        Start-Sleep -Milliseconds 400; Test-Shown 'row 4-row 5 x12 fast' 2; Note "pictures shown by the fast swaps=$($Shown.Count - $n)"
        $h = Get-Head $m $HEAD_GHOST; Move-Rest $h.X (Get-Mid $h) 120; Test-None 'heading' -1
    }
    # WinUI opens and closes a submenu on the menu delay and moves the focus each time, with no key. That must not change what the resting pointer points at.
    rest  = {
        $m = Open-Known; $b = $m.Items[-1]; $n = $Signals.Count
        $ghosts_ = Open-Sub $m $HEAD_GHOST; Start-Sleep -Milliseconds 500; Test-None 'pointer rests on the heading, submenu open' 2
        Note "signals of a submenu opened by hover: $(Format-Signals $n)"
        # From one list to another: the first closes on its timer while the pointer already goes for a row of the second.
        $h = Get-Head $m $HEAD_BALLOON; [D]::Move($h.X, (Get-Mid $h))
        $w = Wait-For 'the balloon list' 3000 { [D]::Menus($P.Id) | Where-Object { $_.H -ne $m.W.H -and $_.H -ne $ghosts_.H } | Select-Object -First 1 }
        Start-Sleep -Milliseconds 40; Move-Glide ([int](($w.L + $w.R) / 2)) ([D]::Cursor()[1]) 60
        foreach ($i in 1..6) { if ($Told) { break }; Move-Rest ([int](($w.L + $w.R) / 2)) ([D]::Cursor()[1] + 7) 60 }
        if (-not $Told) { throw 'no balloon row is told' }; Set-Base; Set-OnRow ($HEAD_BALLOON + 2) 60; $n = $Signals.Count
        Start-Sleep -Milliseconds 900; Test-Shown 'balloon row 0.9 s later, the ghost list closed' 2
        $late = @($Signals | Select-Object -Skip $n | Where-Object { $_.Changed -and $_.Signal -ne 'ViewportChanged' }); Expect ($late.Count -eq 0) "rest nothing changed the row under the resting pointer: $(Format-Signals $n)"
        # From a row with a picture to an item of the first level; the list closes on its timer.
        Move-Rest $b.X (Get-Mid $b) 150; Test-Shown 'item of the first level, the list still open' 2; Expect ($Cur -eq $b.Row) "rest the item under the pointer is current ($Cur, wanted $($b.Row))"; $n = $Signals.Count
        $null = Wait-For 'the submenu to close on its timer' 2000 { @([D]::Menus($P.Id)).Count -eq 1 }
        Start-Sleep -Milliseconds 700; Expect (@([D]::Pictures($P.Id)).Count -eq 0) 'rest no picture came back'
        $late = @($Signals | Select-Object -Skip $n | Where-Object { $_.Changed }); Note "signals of a submenu closed by its timer: $(Format-Signals $n)"
        Expect ($Cur -eq $b.Row -and $late.Count -eq 0) "rest the item stayed current ($Cur, wanted $($b.Row), changes=$($late.Count))"
    }
    # Leaves the lists over the picture, over the character, upwards and onto the shadow of the list, in small steps and in one jump.
    leave = {
        $m = Open-Known; $row = $HEAD_BALLOON + 4; $w = Enter-List $m $HEAD_BALLOON $row
        # Left is the last: the way back from there crosses the first level, and an item of it closes the list.
        foreach ($to in 'right glide', 'right', 'up', 'shadow', 'left') {
            if (@([D]::Menus($P.Id)).Count -lt 2) { $w = Enter-List $m $HEAD_BALLOON $row } else { Set-OnRow $row }
            Test-Shown "before $to" 2; $y = [D]::Cursor()[1]
            switch ($to) {
                'right glide' { Test-Gone 'leave right in small steps' ($w.R + 60) $y -Glide }
                'right' { Test-Gone 'leave right in a jump' ($w.R + 60) $y }
                'left' { Test-Gone 'leave left in a jump' ($m.W.L - 60) $y }
                'up' { Test-Gone 'leave upwards in a jump' $Base.X ([Math]::Min($m.W.T, $w.T) - 60) }
                'shadow' { Test-Gone 'leave onto the shadow of the list' ($w.R - 4) $y }
            }
        }
    }
    # The menu sometimes does not hear that the pointer left; then a timer of areka clears the row (PointerOutside). The same row must work again after that.
    again = {
        $m = Open-Known; $null = Enter-List $m $HEAD_GHOST $ROW_KONNO; $byTimer = 0
        foreach ($i in 1..6) {
            if (@([D]::Menus($P.Id)).Count -lt 2) { $null = Enter-List $m $HEAD_GHOST $ROW_KONNO }
            Test-Shown "again $i before" 2; $n = $Signals.Count; Set-Outside $m 0
            $null = Wait-For 'the picture to go' 1500 { @([D]::Pictures($P.Id)).Count -eq 0 }; Sync-Log
            $timer = @($Signals | Select-Object -Skip $n | Where-Object { $_.Signal -eq 'PointerOutside' }).Count; $byTimer += $timer
            Move-Rest ($Base.X + $i) ([int]$Base.Y) 450; Note "again $i by_timer=$timer signals: $(Format-Signals $n)"
            Expect ($Cur -eq $ROW_KONNO) "again $i the same row is current ($Cur)"; Test-Shown "again $i the same row" 2
            if ($byTimer) { break }
        }
        if (-not $byTimer) { Say '  note: again NOT MET: the timer never cleared the row in this run' }
    }
    keys  = {
        $m = Open-Known; Set-Outside $m; $n = $Signals.Count
        foreach ($k in $UP, $DOWN) { Press-Key $k 300; Test-Key "key $k on the first level" 1 }
        Open-SubByKey $HEAD_BALLOON; Start-Sleep -Milliseconds 300; Test-Key 'first balloon, without a picture' 2; Expect ($Cur -eq $HEAD_BALLOON + 1) "keys the first child is selected ($Cur)"
        foreach ($k in $DOWN, $DOWN, $DOWN, $UP, $UP, $UP, $UP) { Press-Key $k 350; Test-Key "key $k in the balloons" 2 }
        Note "key signals: $(Format-Signals $n)"
        Expect (@([D]::Pictures($P.Id)).Count -eq 1) 'keys a picture is there before Esc'; Press-Key $ESC 250; Test-None 'Esc closed the list' 1
    }
    mix   = {
        $m = Open-Known; $null = Enter-List $m $HEAD_GHOST $ROW_KONNO; Test-Shown 'mouse' 2
        foreach ($i in 1..3) { Press-Key $DOWN 400; if ($Cur -ne $ROW_KONNO) { break } }   # the selection may start on any row
        Test-Key 'mouse then key' 2; Expect ($Cur -ne $ROW_KONNO) "mix the key moved the current row to $Cur"
        $n = $Signals.Count; $c = [D]::Cursor(); [D]::Move($c[0] + 3, $c[1]); Start-Sleep -Milliseconds 400; Test-Shown 'mix small move on the row under the pointer' 2
        Note "signals of the small move: $(Format-Signals $n)"; $by = @($Signals | Select-Object -Skip $n | Where-Object { $_.Changed })
        Expect ($by.Count -eq 1 -and $by[0].Signal -eq 'PointerMoved') "mix the row changed once, by PointerMoved ($(($by | ForEach-Object Signal) -join ','))"
        Expect ($Cur -eq $ROW_KONNO) "mix the moved pointer makes its row current ($Cur, wanted $ROW_KONNO)"
        Set-OnRow 5 450 -Jump; Test-Shown 'mouse again' 2
        # A row chosen by a key, then the pointer comes from outside onto a heading.
        $m = Open-Known; Set-Outside $m; Open-SubByKey $HEAD_GHOST; Start-Sleep -Milliseconds 300; Test-Shown 'first child by the RIGHT key, pointer outside' 2
        $h = Get-Head $m $HEAD_GHOST; Move-Rest $h.X (Get-Mid $h) 250; Test-None 'pointer from outside onto a heading' -1
    }
    sub   = {
        $m = Open-Known; $w = Enter-List $m $HEAD_GHOST 5; $x = $Base.X; $n = $Signals.Count; Test-Shown 'child' 2; Test-Stages 'child'
        Set-OnRow 7; Test-Shown 'child two rows down' 2; Save-MenuShot "$S-child"; Test-Edges 'child'
        for ($y = $w.T + 60; $y -lt $w.B - 60; $y += 10) { [D]::Move($x, $y); Start-Sleep -Milliseconds 2 }
        Set-OnRow 7 500 -Jump; Test-Shown 'child fast sweep' 2
        $heads = @($Signals | Select-Object -Skip $n | Where-Object { $_.Row -eq $HEAD_GHOST })
        Expect ($heads.Count -eq 0) "child events do not reach the heading ($($heads.Count) $(($heads | ForEach-Object Signal) -join ','))"
    }
    click = {
        $m = Open-Known; Set-Outside $m; Open-SubByKey $HEAD_GHOST; foreach ($i in 1..4) { Press-Key $DOWN 150 }
        Start-Sleep -Milliseconds 400; Test-Shown 'child by key' 2; Expect ($Cur -eq 5) "click row 5 is selected ($Cur)"
        $p1 = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $p1) { throw 'no picture' }
        # The magenta window stands only where the picture comes, so it covers neither the menu nor the character. The next picture is made after it, in front of it.
        [D]::ShowTarget($p1.L + 4, $p1.T - 200, 300, 700); Start-Sleep -Milliseconds 250
        Press-Key $DOWN 600; Test-Shown 'next child, picture over the window' 2
        $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'no picture after the key' }
        $cx = $pic.L + 60; $cy = $pic.T + 100; Move-Rest $cx $cy 400; Test-Shown 'pointer on the picture' 2
        $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'the picture is gone when the pointer is on it' }
        $in = $cx -ge $pic.L -and $cx -lt $pic.R -and $cy -ge $pic.T -and $cy -lt $pic.B; Expect $in "the pointer is on the picture $pic"
        $under = [D]::Under($cx, $cy); Note "under=$([D]::Name($under)) target=$([D]::Name([D]::Target)) hittest=$([D]::HitTest($pic.H, $cx, $cy)) (-1 = transparent)"
        Expect ($under -eq [D]::Target) "what lies under the pointer is the window behind the picture"
        $bmp = Save-Shot "$S-click" $pic.L $pic.T $pic.R $pic.B; $c1 = $bmp.GetPixel(100, 3); $c2 = $bmp.GetPixel(60, 100); $bmp.Dispose()
        Expect (Test-Near $c1 255 128 0 12) "the opaque frame is drawn $($c1.R),$($c1.G),$($c1.B) (wanted 255,128,0)"
        Expect (Test-Near $c2 255 64 128 12) "the half fill shows the window behind $($c2.R),$($c2.G),$($c2.B) (wanted 255,64,128)"
        if ($under -eq [D]::Target) { $n = [D]::Presses; [D]::Press($PID, $false); Start-Sleep -Milliseconds 500; Expect ([D]::Presses -eq $n + 1) "the press reached the window behind ($($n) -> $([D]::Presses))"; Test-Shown 'after the press' 2 }
    }
    grey  = {
        $m = Open-Known; $w = Enter-List $m $HEAD_CALL ($GREY + 1); Test-Shown 'row next to the grey one' 2; $n = $Signals.Count
        Move-ToRow $GREY 600; Save-MenuShot "$S-grey"; Test-None 'on the grey row' 2
        $grey_ = @($Signals | Select-Object -Skip $n | Where-Object { $_.Row -eq $GREY }); Expect ($grey_.Count -eq 0) "grey the row sent no signal ($($grey_.Count))"
        $n = $Signals.Count; foreach ($k in $UP, $DOWN, $DOWN, $UP) { Press-Key $k 450; Test-Key "key $k next to the grey row" 2 }
        Note "signals by the keys: $(Format-Signals $n)"
    }
    long  = {
        $m = Open-Known; Set-Outside $m; Open-SubByKey $HEAD_GHOST
        Start-Sleep -Milliseconds 900; Test-Shown 'first child by key' 2; Test-Stages 'first child by key 0.9 s later'; if (-not $Told) { throw 'no row is told' }
        $w = [D]::Menus($P.Id) | Where-Object { $_.H -ne $m.W.H } | Select-Object -First 1
        $far = [int]($w.Ht / ($Told.Row[3] - $Told.Row[1])) + 5; Note "rows by key=$far"   # past the end of what is visible
        foreach ($i in 1..$far) { [D]::Key($P.Id, $DOWN); Start-Sleep -Milliseconds 40 }
        Start-Sleep -Milliseconds 900; Test-Shown "down x$far" 2; Expect ($Cur -eq $far + 1) "long row $($far + 1) is selected ($Cur)"; Save-MenuShot "$S-long1"
        foreach ($i in 1..3) { Press-Key $DOWN 500; Test-Shown "down once more past the end $i" 2 }; Save-MenuShot "$S-long2"
        # Does the told rectangle still hold the row once the scroll is over?
        Sync-Log; if (-not $Told) { throw 'no row is told after the scroll' }; $row = $Cur; $r = $Told.Row; $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2); $u = [D]::Under($x, $y)
        if ([D]::PidOf($u) -eq $P.Id) { [D]::Move($x, $y); Start-Sleep -Milliseconds 300; Sync-Log; Note-State 'pointer on the told rectangle'; Expect ($Cur -eq $row) "long the row under the told rectangle is the told row ($Cur, told $row)" }
        else { Expect $false "long the told rectangle $($r -join ',') lies outside the menu, under it: $([D]::Name($u))" }
        # The other end: scrolling back up.
        foreach ($i in 1..($far - 1)) { [D]::Key($P.Id, $UP); Start-Sleep -Milliseconds 40 }
        Start-Sleep -Milliseconds 900; Save-MenuShot "$S-long3"
        # The pointer rested on the list all the while: the rows that scrolled under it must not take the place of the row chosen by key.
        Test-Key 'up again, pointer resting on the list' 2
        if (-not $Told) { throw 'no row is told after scrolling up' }
        $row = $Cur; $x = [int](($Told.Row[0] + $Told.Row[2]) / 2); $y = [int](($Told.Row[1] + $Told.Row[3]) / 2)
        # Then the hand moves a little on the row that scrolled under the pointer. The pointer may stand on the margin between two rows, so three heights.
        $c = [D]::Cursor(); foreach ($d in 0, 4, 8) { [D]::Move($c[0] + 3, $c[1] + $d); Start-Sleep -Milliseconds 200; Sync-Log; if ($Cur -ne $row) { break } }
        Note-State 'small move after the keys'; $c = [D]::Cursor()
        Expect ($Cur -ne $row -and $Told -and $c[1] -ge $Told.Row[1] -and $c[1] -lt $Told.Row[3]) "long the moved pointer makes the row under it current ($row to $Cur)"
        [D]::Move($x, $y); Start-Sleep -Milliseconds 300; Sync-Log
        Expect ($Cur -eq $row) "long after scrolling up the row under the told rectangle is the told row ($Cur, told $row)"; Test-Shown 'pointer on the row chosen by key' 2
        # The wheel moves rows under a still pointer.
        if (-not $Told) { throw 'no row is told before the wheel' }; $old = $Told.Row -join ','
        $a = Save-Shot "$S-wheel0" $w.L $w.T $w.R $w.B; [D]::Wheel($P.Id, -3); Start-Sleep -Milliseconds 900; $b = Save-Shot "$S-wheel1" $w.L $w.T $w.R $w.B
        $moved_ = Test-Moved $a $b; $a.Dispose(); $b.Dispose(); Note-State 'after the wheel'; Save-MenuShot "$S-wheel"; Expect $moved_ 'long the wheel scrolled the list'
        $new = if ($Told) { $Told.Row -join ',' } else { 'none' }; Expect ($new -ne $old) "long after the wheel the row is told again ($old -> $new)"
        if ($Told) { $y = ($Told.Row[1] + $Told.Row[3]) / 2; if ($y -ge $w.T -and $y -lt $w.B) { Test-Shown 'after the wheel' 2 } else { Expect (@([D]::Pictures($P.Id)).Count -eq 0) 'long no picture for a row that scrolled out' } }
    }
    # Pictures that do not fit: one taller than the work area, one that is also wider than both sides of the menu.
    big   = {
        $m = Open-Known; $null = Enter-List $m $HEAD_GHOST 13
        foreach ($row in 14, 15) {
            $item = $Items[$row]; Set-OnRow $row 700; Test-Shown "list big $($item.W)x$($item.H)" 2
            $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'no picture' }
            Expect ($pic.Wd -lt [Math]::Floor($item.W * $Where[$S] / 96)) "big the picture was made smaller: $pic"
            # The far corner holds the frame of the picture, so the whole of it is drawn, not a part.
            $shot = Save-Shot "$S-big-$($item.Folder)" $pic.L $pic.T $pic.R $pic.B; $c = $shot.GetPixel($shot.Width - 2, $shot.Height - 2); $shot.Dispose()
            $ok = $row % 2 ? (Test-Near $c 0 128 255) : (Test-Near $c 255 128 0); Expect $ok "big the far corner is the frame of the picture $($c.R),$($c.G),$($c.B)"; Save-MenuShot "$S-big-$($item.Folder)-menu"
        }
    }
    # The menu of the icon stands away from the character, so the face can be watched while the moving picture is shown.
    tray  = {
        $m = Open-Known { Open-FromIcon }; $c = Get-Character
        $x = $c.L + [int]($c.Wd * 0.28); $y = $c.T + [int]($c.Ht * 0.22); $wd = [int]($c.Wd * 0.38); $ht = [int]($c.Ht * 0.18)
        (Save-Shot "$S-face" $x $y ($x + $wd) ($y + $ht)).Dispose()
        $still = [D]::Motion($x, $y, $wd, $ht, 5000, 300); Expect ($still[1] -ge 4) "the face moves without a picture ($($still[1]) changes in $($still[0]) looks; below 4 nothing can be compared)"
        $null = Enter-List $m $HEAD_GHOST 1; Test-Shown 'icon menu, film' 2
        $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'no picture' }
        Expect ($pic.R -le $x -or $pic.L -ge $x + $wd -or $pic.B -le $y -or $pic.T -ge $y + $ht) 'the picture does not cover the face'
        $n = $Shown.Count; $live = [D]::Motion($x, $y, $wd, $ht, 5000, 300); $film_ = [D]::Colours([int](($pic.L + $pic.R) / 2), $pic.T + 3, 1200)
        Expect ($film_.Count -ge 2 -and $Shown.Count -eq $n) "the film ran meanwhile ($($film_.Count) colours in 1.2 s)"
        Expect ($live[1] -ge $still[1] / 2) "the face moves on while the film is shown ($($live[1]) changes in $($live[0]) looks, without a picture $($still[1]))"
        $b = [D]::ScreenAt($c.L, $c.T); if ($b[8] -gt $b[3]) { (Save-Shot "$S-taskbar" $b[5] $b[3] $b[7] $b[8]).Dispose() }
        Save-MenuShot "$S-icon-film"; foreach ($r in 2, 3, 4) { Set-OnRow $r; Test-Shown "icon menu, row $r" 2 }
        Save-MenuShot "$S-icon-konnoyayame"
        $m = Open-Known { Open-FromIcon }; $null = Enter-List $m $HEAD_BALLOON ($HEAD_BALLOON + 2); Test-Shown 'icon menu, balloon' 2
    }
    choose = {
        Test-Choice 'choose a balloon by a click' { $m = Open-Known; $null = Enter-List $m $HEAD_BALLOON ($HEAD_BALLOON + 2); Test-Shown 'balloon to choose' 2 } { [D]::Press($P.Id, $false) } 'skin_switch_done' 'to=StayseeBalloon'
        Test-Choice 'choose a shell by Enter' { $m = Open-Known; Set-Outside $m; Open-SubByKey $HEAD_SHELL; Start-Sleep -Milliseconds 300; Test-Shown 'shell to choose' 2 } { [D]::Key($P.Id, $ENTER) } 'skin_switch_done' 'to=anim'
    }
    swap  = {
        Test-Choice 'choose a ghost by a click' { $m = Open-Known; $null = Enter-List $m $HEAD_GHOST 1; Test-Shown 'ghost to choose' 2 } { [D]::Press($P.Id, $false) } 'ghost_switch_requested' 'to=Anim'
        $null = Wait-Event 'ghost_switch_booted' 0 40000; $null = Wait-For 'the new ghost to be ready' 40000 { Sync-Log; $Lines | Where-Object { $_.Contains('event="ghost_switch_done"') } | Select-Object -First 1 }; Wait-Quiet
    }
}
$Places = [ordered]@{
    A = @{ Second = $false; X = 1300; Steps = 'lists', 'leave', 'anim', 'hover', 'again', 'rest', 'keys', 'mix', 'sub', 'click', 'grey', 'long' }
    B = @{ Second = $true; X = -1400; Steps = 'lists', 'leave', 'anim', 'click', 'long', 'big' }
    T = @{ Second = $false; X = 1300; Steps = 'tray', 'choose', 'swap' }
}

function Test-Parts {
    $d = '2026-12-27T04:00:00.000000Z DEBUG x: '
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=5 item=Some(ItemId(3)) signal=GotFocus changed=true')
    if ($Cur -ne 5 -or $Signals.Count -ne 1) { throw 'signal line' }
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=5 item=Some(ItemId(3)) signal=LostFocus changed=true')
    if ($null -ne $Cur) { throw 'signal line of a leave' }
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=7 item=None signal=GotFocus changed=false focus_state=Pointer')
    if ($null -ne $Cur -or $Signals[2].Focus -ne 'Pointer' -or $Signals[0].Focus -ne '') { throw 'signal line of an uncounted focus' }
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=8 item=Some(ItemId(6)) signal=PointerMoved changed=true')
    if ($Cur -ne 8 -or (Format-Signals 2) -ne '00.000000Z row7 GotFocus False Pointer; 00.000000Z row8 PointerMoved True') { throw "signal line of a small move: $(Format-Signals 2)" }
    Read-Line ($d + '[x] m event="menu_thumbnail_pointed" menu=1 item=3 row=Some(ScreenRect { left: -10, top: 2, right: 30, bottom: 4 }) stages=Some([ScreenRect { left: 1, top: 2, right: 3, bottom: 4 }, ScreenRect { left: 5, top: 6, right: 7, bottom: 8 }]) target=true step=Load')
    if ((Format-Told) -notlike 'item=3 target=True row=-10,2,30,4 stages=1,2,3,4 | 5,6,7,8 at=*') { throw "pointed line: $(Format-Told)" }
    Read-Line ($d + '[x] m event="menu_thumbnail_pointed" row=None stages=None target=false step=Clear'); if ($Told) { throw 'pointed line of none' }
    Read-Line ($d + '[x] m event="menu_thumbnail_shown" item=3 entity=109v0 path=C:\a b\thumbnail.pnr image=(200, 163) frames=1 rect=RectI { left: 7, top: -2, right: 407, bottom: 324 } since_pointed=23.4ms')
    $q = $Shown[-1]; if ("$($q.Item) $($q.Path) $($q.W)x$($q.H) $($q.Frames) $($q.Rect -join ',') $($q.Since)" -ne '3 C:\a b\thumbnail.pnr 200x163 1 7,-2,407,324 23.4ms') { throw 'shown line' }
    Read-Line ($d.Replace('00.000', '00.021') + '[x] m event="menu_thumbnail_moved" item=3 entity=109v0 rect=RectI { left: 7, top: 60, right: 407, bottom: 386 }')
    if ((Get-Jumps) -ne 'n=1 by_key=0 ms=21..21 px=62..62') { throw "moved line: $(Get-Jumps)" }
    # the events of a real opening: a heading tells only PointerExited
    $ev = { param($y, $row, $item, $sig) @{ Y = $y; Signals = @(@{ Row = $row; Item = $item; Signal = $sig }) } }
    $got = ConvertTo-Bands @((& $ev 885 0 None PointerExited), (& $ev 957 42 None PointerExited), (& $ev 969 84 'Some(1)' PointerEntered), (& $ev 981 84 'Some(1)' PointerMoved), (& $ev 1017 84 'Some(1)' PointerExited)) 825 7
    if ((($got | ForEach-Object { "$($_.Row):$($_.Y0)-$($_.Y1)" }) -join ' ') -ne '0:825-873 42:885-945 84:969-1005') { throw "bands: $(($got | ForEach-Object { "$($_.Row):$($_.Y0)-$($_.Y1)" }) -join ' ')" }
    # the log reader keeps a cut line for the next read
    [IO.File]::WriteAllText($Stdout, "one`ntw"); Sync-Log; [IO.File]::AppendAllText($Stdout, "o`n"); Sync-Log
    if (($Lines -join ',') -ne 'one,two') { throw "log reader: $($Lines -join ',')" }
    $a = [Win]@{ L = 5; T = 9; R = 20; B = 30 }; $b = [Win]@{ L = -7; T = 11; R = 15; B = 44 }
    if (((Get-Bounds @($a, $b)) -join ',') -ne '-7,9,20,44' -or ((Get-Bounds @($a)) -join ',') -ne '5,9,20,30') { throw 'bounds' }
    # where a picture belongs: right, left because the right is too narrow, left because another stage is there, nowhere, moved up at the bottom
    $m1 = [Win]@{ L = 1280; T = 813; R = 1721; B = 1743 }; $m2 = [Win]@{ L = 1671; T = -4; R = 1903; B = 1740 }; $m3 = [Win]@{ L = 1000; T = 800; R = 1300; B = 1740 }; $scr = 0, 0, 2880, 1704, 192
    foreach ($t in @(@((1693, 100, 1881, 162), @($m1, $m2), 200, 163), 'right 1903,100 400x326'), @(@((1693, 100, 1881, 162), @($m1, $m2), 560, 315), 'left 551,100 1120x630'), @(@((1022, 900, 1278, 962), @($m1, $m3), 160, 120), 'left 680,900 320x240'), @(@((1693, 1650, 1881, 1712), @($m1, $m2), 200, 163), 'right 1903,1378 400x326'), @(@((1693, 100, 1881, 162), @($m1, $m2), 900, 100), 'left 0,100 1671x186'), @(@((1693, 100, 1881, 162), @($m1, $m2), 150, 1000), 'right 1903,0 256x1704'), @(@((1693, 100, 1881, 162), @([Win]@{ L = 0; T = 0; R = 2880; B = 1700 }), 200, 163), 'none , 400x326')) {
        $o = Get-Spot $t[0][0] $t[0][1] $scr $t[0][2] $t[0][3]; $o_ = "$($o.Side) $($o['L']),$($o.Side -eq 'none' ? '' : $o['T']) $($o.W)x$($o.H)"; if ($o_ -ne $t[1]) { throw "spot: $o_ wanted $($t[1])" }
    }
    # the film: on time, a wrong order, a late frame, standing still
    $zero = [datetime]'2026-12-27T04:00:00Z'; $see = { param($List) foreach ($e in $List) { "$($zero.ToUniversalTime().AddMilliseconds($e[0]).ToString('yyyy-MM-ddTHH:mm:ss.ffffff'))Z $(@('255 0 0', '0 255 0', '0 0 255', '255 255 0')[$e[1]])" } }
    $good = @(@(700, 1), @(1020, 2), @(1530, 3), @(2010, 0), @(2520, 1), @(3040, 2)); $z = '2026-12-27T04:00:00.000000Z'
    if (Get-FilmFault $z (& $see $good)) { throw "film: $(Get-FilmFault $z (& $see $good))" }
    if (Get-FilmFault $z (& $see (@(, @(1005, 1)) + $good[1..5]))) { throw 'film: a look just before the change' }
    foreach ($bad in ($good[0..2] + $good[4, 3, 5]), ($good[0..2] + @(, @(2200, 0)) + $good[4..5]), $good[0..0], @($good | ForEach-Object { , @($_[0], (($_[1] + 1) % 4)) })) { if (-not (Get-FilmFault $z (& $see $bad))) { throw "film: a fault was not seen: $($bad | ForEach-Object { $_ -join '/' })" } }
    # every row of the lists: the file is there and has the size written above; the folders of the root are in the order of the rows
    foreach ($i in $Items.Values) { if ($i.Path) { $t = [Drawing.Bitmap]::new($i.Path); $wh = "$($t.Width)x$($t.Height)"; $t.Dispose(); if ($wh -ne "$($i.W)x$($i.H)") { throw "$($i.Path) is $wh" } } }
    foreach ($l in @("$V\root\ghost", $GhostRows), @("$V\root\ghost\emo2\shell", $ShellRows), @("$V\root\balloon", @($BalloonRows | Select-Object -Skip 1))) {
        $have = [string[]]@(Get-ChildItem $l[0] -Directory | ForEach-Object Name | Where-Object { $l[0] -notlike '*balloon' -or $_ -ne 'emo2-kakukaku' }); [Array]::Sort($have, [StringComparer]::Ordinal)
        if (($have -join ',') -cne (($l[1] | ForEach-Object { $_.Folder }) -join ',')) { throw "order of $($l[0]): $($have -join ',')" }
    }
    # the pixel check against each sample drawn over magenta: right, another picture, the colour not taken out, nothing drawn
    foreach ($i in $Points.Keys) {
        $item = $Items.Values | Where-Object { $_.Path -eq $i } | Select-Object -First 1; $src = [Drawing.Bitmap]::new($i); $key = $src.GetPixel(0, 0)
        $draw = { param([bool]$Cut) $o = [Drawing.Bitmap]::new([int]($item.W * 1.5), [int]($item.H * 1.5)); $g = [Drawing.Graphics]::FromImage($o); $g.Clear([Drawing.Color]::Magenta); $c = [Drawing.Bitmap]::new($src); if ($Cut) { $c.MakeTransparent($key) }; $g.InterpolationMode = 'Bilinear'; $g.PixelOffsetMode = 'Half'; $g.DrawImage($c, 0, 0, $o.Width, $o.Height); $c.Dispose(); $g.Dispose(); $o }
        $count = { param($Shot) $script:Bad = 0; $script:Quiet = $true; Test-Pixels 'dry' $item $Shot; $Shot.Dispose(); $script:Quiet = $false; $script:Bad }
        $n0 = & $count (& $draw ($item.Clear)); $blank = [Drawing.Bitmap]::new(300, 300); $g = [Drawing.Graphics]::FromImage($blank); $g.Clear([Drawing.Color]::Magenta); $g.Dispose(); $n1 = & $count $blank
        if ($n0 -ne 0 -or $n1 -ne 1) { throw "pixels of ${i}: right=$n0 blank=$n1 points=$($Points[$i].Count)" }
        if ($item.Clear -and $key.A -eq 255 -and (& $count (& $draw $false)) -ne 1) { throw "pixels of ${i}: a colour that was not taken out was not seen" }
        $src.Dispose(); Note "points of ${i}: $($Points[$i].Count), clear $(@($Points[$i] | Where-Object { $_.Clear }).Count)"
    }
    $script:Bad = 0
    $i = [Drawing.Bitmap]::new(100, 900); $j = [Drawing.Bitmap]::new(100, 900); $g = [Drawing.Graphics]::FromImage($j)
    if (Test-Moved $i $j) { throw 'moved: same' }; $g.Clear([Drawing.Color]::White); if (-not (Test-Moved $i $j)) { throw 'moved: other' }; $g.Dispose(); $i.Dispose(); $j.Dispose()
    if (Get-MouseBlock {}) { throw 'mouse check: a mouse that moves' }
    $m = Get-MouseBlock { throw 'stuck' }; Note "mouse check when stuck: $m"
    if ($m -notmatch 'cannot be moved: stuck \| front window: .*pid=\d+ \| under the cursor: .*pid=\d+') { throw "mouse check: $m" }
    if ([D]::InputSize() -ne 40) { throw "INPUT size $([D]::InputSize())" }
    [D]::Watch($PID, "$Run\watch.log"); Start-Sleep -Milliseconds 200; [D]::EndWatch()
    if ((Get-Content "$Run\watch.log" | Select-Object -First 1) -notmatch 'WATCH front fg=') { throw 'watcher' }
    if ([D]::FrontPid() -eq 0) { Say '  note: the screen saver or the lock screen is on, so reading the screen was not checked' }
    else { $look = [D]::Motion(0, 0, 60, 60, 300, 1); $col = [D]::Colours(0, 0, 100); if ($look[0] -lt 3 -or $col.Count -lt 1) { throw "screen reading: $($look -join ',') $($col.Count)" }; Note "looks in 300 ms=$($look[0])" }
    Note "windows=$([D]::Windows($PID).Count) front=$([D]::Front()) samples=$([D]::Samples) gap=$([D]::MaxGapMs) tray pid=$([D]::TrayPid())"
    foreach ($n in $Places.Values.Steps) { if (-not $Steps.Contains($n)) { throw "no step $n" } }
}
# How far a picture that had just been shown moved at once: shown beside the place of its row before the list scrolled.
function Get-Jumps {
    $j = foreach ($m in $Moved) {
        $q = $Shown | Where-Object { $_.Entity -eq $m.Entity -and $_.At -le $m.At } | Select-Object -Last 1; if (-not $q) { continue }
        $ms = Get-Ms $q.At $m.At; if ($ms -le 200) { @{ Ms = [int]$ms; Px = $m.Rect[1] - $q.Rect[1]; Keys = $q.Keys } }
    }
    $j = @($j); if (-not $j) { return 'n=0' }
    $t = $j | ForEach-Object { $_.Ms } | Measure-Object -Minimum -Maximum; $x = $j | ForEach-Object { $_.Px } | Measure-Object -Minimum -Maximum
    "n=$($j.Count) by_key=$(@($j | Where-Object { $_.Keys }).Count) ms=$($t.Minimum)..$($t.Maximum) px=$($x.Minimum)..$($x.Maximum)"
}

# ---- the run ----
New-Root
foreach ($i in @($Items.Values | Where-Object { $_.Path -and -not $_.Film -and $_.Folder -notmatch '^z(0[2-9]|[1-9])' })) { if (-not $Points.ContainsKey($i.Path)) { $Points[$i.Path] = Get-Points $i.Path } }
$null = New-Item -ItemType Directory -Force "$V\bin"
foreach ($f in 'areka.exe', 'areka-shiori-host.x86.exe', 'areka-shiori-host.x64.exe') { if (-not (Test-Path "$V\bin\$f")) { Copy-Item "$W\target\debug\$f" "$V\bin\$f" } }
Note "areka.exe sha256=$((Get-FileHash "$V\bin\areka.exe").Hash) built=$((Get-Item "$V\bin\areka.exe").LastWriteTimeUtc.ToString('s'))"
[D]::Aware()
$second = @([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary })
$asked = $On.Split(','); foreach ($a in $asked) { if (-not $Places.Contains($a)) { Say "FAIL not started: no place $a"; exit 1 } }
$Where = @{}   # the scale of each place
foreach ($a in $asked) {
    $q = [D]::ScreenAt($Places[$a].X, 900); $Where[$a] = $q[4]
    if (($q[5] -eq 0 -and $q[6] -eq 0) -eq $Places[$a].Second) { Say "FAIL not started: x=$($Places[$a].X) is not on the screen of $a"; exit 1 }
}
$plan = "places=$(($asked | ForEach-Object { "$_@$($Where[$_] * 100 / 96)%" }) -join ',') second_screens=$($second.Count)"
if ($DryRun) {
    Test-Parts
    $n = @(Get-ChildItem "$V\root\ghost" -Directory).Count
    Say "dry run ok, ghosts=$n, $plan, root=$V\root"
    exit 0
}
if ([D]::FrontPid() -eq 0) { Say 'FAIL not started: no front window (screen saver or locked screen), input would be refused'; exit 1 }
$block = Get-MouseBlock; if ($block) { Say "FAIL not started: $block"; exit 7 }
$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0); $listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
Get-ChildItem env:AREKA_* | Remove-Item
$vars = @{
    AREKA_ROOT = "$V\root"; AREKA_PROFILE_DIR = "$V\profile"; TEMP = "$Run\temp"; TMP = "$Run\temp"; AREKA_MCP_PORT = "$port"
    AREKA_NO_ALERT = '1'; NO_COLOR = '1'; PASTA_DEBUG = '0'; AREKA_APP_SMOKE_EXIT_MS = '420000'
    RUST_LOG = 'info,areka::menu=debug,areka_reactor=debug'
}
$Clock = [Diagnostics.Stopwatch]::StartNew()
$P = Start-Process "$V\bin\areka.exe" -PassThru -NoNewWindow -WorkingDirectory $Run -Environment $vars `
    -ArgumentList "`"$V\root\ghost\emo2`"", "`"$V\root\balloon\emo2-kakukaku`"" -RedirectStandardOutput $Stdout -RedirectStandardError "$Run\areka.stderr.log"
$null = $P.Handle
$exit = 0
try {
    Say "areka pid=$($P.Id) $plan run=$Run"
    $null = Wait-Event 'reactor_ready' 0 30000
    try { $null = Wait-Event 'steady_talk_done' 0 25000 } catch { Say '  note: no steady_talk_done in 25 s' }
    $null = Get-Character
    if (-not [D]::HasHost($P.Id)) { throw 'the reactor host window was not found' }
    [D]::Watch($P.Id, "$Run\watch.log")
    :screens foreach ($S in $asked) {
        $names = @($Places[$S].Steps | Where-Object { -not $Only -or "$S.$_" -in $Only.Split(',') })
        if (-not $names) { continue }
        try { Set-OnCharacter; [D]::Drag($P.Id, $Places[$S].X, 40); Start-Sleep -Milliseconds 500; $c = Get-Character; Say "$S character at $c"; if ([Math]::Abs(($c.L + $c.R) / 2 - $Places[$S].X) -gt 400) { throw "not near x=$($Places[$S].X)" } }
        catch { Say "$S FAIL move the character: $($_.Exception.Message)"; $exit = 1 }
        foreach ($name in $names) {
            if ($Clock.Elapsed.TotalSeconds -gt $LIMIT_S) { Say "$S.$name SKIP time"; $exit = 1; continue }
            if ($P.HasExited) { Say "$S.$name SKIP areka ended"; $exit = 1; continue }
            $block = Get-MouseBlock; if ($block) { Say "$S.$name FAIL stopped: $block"; $exit = 7; break screens }
            $script:Bad = 0; $script:Base = $null; Note "==== $S.$name"
            $end = ''
            try { & $Steps[$name] | Out-Null }
            catch { $end = "FAIL line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"; try { Note-State 'at the failure'; Save-MenuShot "$S-$name-fail" } catch { Note "$_" } }
            [D]::HideTarget()
            try { Close-Menu; Start-Sleep -Milliseconds 150; Expect (@([D]::Pictures($P.Id)).Count -eq 0) "$name no picture is left after the menu closed" } catch { Expect $false "$name close: $_" }
            if (-not $end) { $end = if ($Bad) { "BAD $Bad" } else { 'ok' } }
            if ($end -ne 'ok') { $exit = 1 }
            Say ("{0}.{1} {2} t={3:0}s" -f $S, $name, $end, $Clock.Elapsed.TotalSeconds)
        }
    }
    Sync-Log; $script:Bad = 0
    # Every picture that was shown was taken away, and no sample made areka complain.
    Expect ($Shown.Count -gt 0 -and $Shown.Count -eq $Hidden) "pictures shown=$($Shown.Count) taken away=$Hidden"
    $told_ = @($Lines | Where-Object { $_ -match '^\S+\s+(WARN|ERROR) .*event="menu_(thumbnail|pointed)' }); Expect ($told_.Count -eq 0) "warnings of the thumbnails=$($told_.Count) $($told_ | Select-Object -First 1)"
    if ($Bad) { $exit = 1 }
    Say "all pictures shown=$($Shown.Count) moved right after they were shown (list scrolled): $(Get-Jumps)"
}
catch { Say "FAIL line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"; $exit = 1 }
finally {
    [D]::HideTarget()
    $how = 'closed'
    if ($P.HasExited) { $how = 'already_ended' }
    else { $null = taskkill /PID $P.Id 2>&1; if (-not $P.WaitForExit(15000)) { $P.Kill($true); $P.WaitForExit(); $how = 'killed'; $exit = 1 } }
    [D]::EndWatch()
    $warn = @(Get-Content $Stdout | Where-Object { $_ -match '^\S+\s+(WARN|ERROR) ' })
    Set-Content "$Run\warnings.log" $warn
    # One timeline: areka's menu lines, the watcher and the steps, in the order of time.
    $all = @(Get-Content $Stdout | Where-Object { $_ -match 'event="(menu_|reactor_part|mouse_held)' }) + @(Get-Content "$Run\watch.log" -ErrorAction Ignore) + @(Get-Content $Detail)
    $all | Sort-Object { $_.Substring(0, [Math]::Min(27, $_.Length)) } -Stable | Set-Content "$Run\timeline.log"
    Say ("areka end={0} exit={1} warn_error_lines={2} thumb_shown={3} watch_gap_ms={4:0} t={5:0}s" -f $how, $P.ExitCode, $warn.Count, @($all | Where-Object { $_ -match 'event="menu_thumbnail_shown"' }).Count, [D]::MaxGapMs, $Clock.Elapsed.TotalSeconds)
}
exit $exit
