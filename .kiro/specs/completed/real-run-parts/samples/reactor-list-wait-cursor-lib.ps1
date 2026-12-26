# Shared helpers: window reading, guarded real input, monitor scale. ASCII output only.
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$Root = 'C:\home\maz\git\areka\.claude\worktrees\kiro-impl-msix-package-build-1ed6b4'
$T14 = "$Root\target\cursor-check"
$ScaleFile = "$T14\scale-original.json"
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices;
using System.Text; using System.Threading;
public class Win { public IntPtr H; public string Kind; public bool Visible; public int Dpi; public int[] Rect; public int Cw, Ch; public bool Iconic, Zoomed; }
public static class D {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct MMI { public PT reserved, maxSize, maxPos, minTrack, maxTrack; }
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct U { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public U u; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct MI { public int cb; public R m, w; public uint f; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dev; }
  delegate bool WP(IntPtr h, IntPtr l); delegate bool MP(IntPtr h, IntPtr dc, IntPtr r, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(WP p, IntPtr l);
  [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr a, IntPtr b, MP p, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr h, ref MI m);
  [DllImport("shcore")] static extern int GetDpiForMonitor(IntPtr h, int t, out uint x, out uint y);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32")] static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32")] static extern int GetSystemMetricsForDpi(int i, uint d);
  [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] static extern bool GetCursorPos(out PT p);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] i, int cb);
  [DllImport("user32", SetLastError = true)] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32", SetLastError = true)] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", SetLastError = true)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32", SetLastError = true, EntryPoint = "SendMessageTimeoutW")] static extern IntPtr AskMinMax(IntPtr h, uint m, IntPtr w, ref MMI l, uint f, uint t, out IntPtr r);
  public static void Aware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  static uint PidOf(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }
  static string KindOf(IntPtr h) {
    var s = new StringBuilder(256); GetWindowTextW(h, s, 256); var t = s.ToString();
    return t == "\u8a2d\u5b9a" ? "settings" : t.EndsWith("\u306e\u8aac\u660e\u66f8") ? "readme" : t.EndsWith("\u30d0\u30fc\u30b8\u30e7\u30f3\u60c5\u5831") ? "info" : null;
  }
  public static Win Read(IntPtr h) {
    Aware(); R w, c; if (!GetWindowRect(h, out w) || !GetClientRect(h, out c)) return null;
    return new Win { H = h, Kind = KindOf(h), Visible = IsWindowVisible(h), Dpi = (int)GetDpiForWindow(h), Rect = new[] { w.L, w.T, w.Rt, w.B }, Cw = c.Rt, Ch = c.B, Iconic = IsIconic(h), Zoomed = IsZoomed(h) };
  }
  public static List<Win> Windows(uint pid) {
    Aware(); var o = new List<Win>();
    EnumWindows((h, l) => { if (PidOf(h) == pid && KindOf(h) != null) { var w = Read(h); if (w != null && w.Kind != null) o.Add(w); } return true; }, IntPtr.Zero);
    return o;
  }
  public static int Border(int dpi) { return GetSystemMetricsForDpi(32, (uint)dpi) + GetSystemMetricsForDpi(92, (uint)dpi); }
  // The smallest window size the window itself answers. WM_GETMINMAXINFO is marshaled by the system.
  public static int[] MinTrack(IntPtr h) {
    Aware(); var m = new MMI(); IntPtr r;
    if (AskMinMax(h, 0x24, IntPtr.Zero, ref m, 2, 2000, out r) == IntPtr.Zero) return null;
    return new[] { m.minTrack.X, m.minTrack.Y };
  }
  public static int HitTest(IntPtr h, int x, int y) {
    IntPtr r; var l = new IntPtr((y << 16) | (x & 0xffff));
    return SendMessageTimeoutW(h, 0x84, IntPtr.Zero, l, 2, 2000, out r) == IntPtr.Zero ? -99 : (int)r;
  }
  public static string Under(uint pid, IntPtr want, int x, int y) {
    Aware(); var h = WindowFromPoint(new PT { X = x, Y = y }); var root = GetAncestor(h, 2); var owner = GetAncestor(h, 3);
    if (PidOf(h) == pid && (root == want || owner == want)) return "ok";
    var s = new StringBuilder(128); GetClassNameW(root, s, 128);
    if (PidOf(h) == pid && s.ToString() == "Microsoft.UI.Content.PopupWindowSiteBridge") return "ok";
    return "other hwnd=" + root + " pid=" + PidOf(h) + " class=" + s;
  }
  public static bool IsForeground(uint pid, IntPtr want) { return PidOf(want) == pid && GetForegroundWindow() == want; }
  static void Mouse(uint flags) {
    var i = new INPUT[1]; i[0].type = 0; i[0].u.mi.dwFlags = flags;
    if (SendInput(1, i, Marshal.SizeOf(typeof(INPUT))) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error());
  }
  [DllImport("user32", EntryPoint = "GetSystemMetrics")] static extern int Metric(int i);
  static void MoveTo(int x, int y) {
    // SetCursorPos never reaches WinUI as pointer input (no hover, no PointerEntered), so the move is injected like a real mouse.
    PT p = new PT(); int vx = Metric(76), vy = Metric(77), vw = Metric(78), vh = Metric(79);
    for (int k = 0; k < 3; k++) {
      var i = new INPUT[1]; i[0].type = 0; i[0].u.mi.dwFlags = 0xC001;
      i[0].u.mi.dx = (int)(((x - vx) * 65536L + 32768) / vw); i[0].u.mi.dy = (int)(((y - vy) * 65536L + 32768) / vh);
      if (SendInput(1, i, Marshal.SizeOf(typeof(INPUT))) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error());
      for (int w = 0; w < 20; w++) { GetCursorPos(out p); if (Math.Abs(p.X - x) <= 2 && Math.Abs(p.Y - y) <= 2) return; Thread.Sleep(1); }
    }
    throw new Exception("cursor is at " + p.X + "," + p.Y + " not " + x + "," + y);
  }
  public static void Click(uint pid, IntPtr want, int x, int y) {
    Aware(); MoveTo(x, y); Thread.Sleep(120);
    var u = Under(pid, want, x, y); if (u != "ok") throw new Exception("GUARD click " + x + "," + y + ": " + u);
    Mouse(0x0002); try { Thread.Sleep(60); } finally { Mouse(0x0004); }
    Thread.Sleep(250);
  }
  // Click without the move: the caller has put the cursor there.
  public static void Press(uint pid, IntPtr want, int x, int y) {
    Aware(); var u = Under(pid, want, x, y); if (u != "ok") throw new Exception("GUARD press " + x + "," + y + ": " + u);
    Mouse(0x0002); try { Thread.Sleep(60); } finally { Mouse(0x0004); }
  }
  public static bool At(int x, int y) { Aware(); PT p; GetCursorPos(out p); return Math.Abs(p.X - x) <= 2 && Math.Abs(p.Y - y) <= 2; }
  public static void Step(int x, int y) { Aware(); MoveTo(x, y); }
  public static void KeyPress(uint pid, IntPtr want, ushort vk, bool ext) {
    if (!IsForeground(pid, want)) throw new Exception("GUARD key " + vk + ": the window is not in front");
    Key(vk, false, ext); Thread.Sleep(40); Key(vk, true, ext);
  }
  public static void Drag(uint pid, IntPtr want, int x, int y, int x2, int y2, int steps) { DragPath(pid, want, new[] { x, y, x2, y2 }, steps); }
  // The points are x,y pairs. The monitors do not share a top edge, so a straight line can leave both.
  public static void DragPath(uint pid, IntPtr want, int[] p, int steps) { int x = p[0], y = p[1];
    Aware(); MoveTo(x, y); Thread.Sleep(150);
    var u = Under(pid, want, x, y); if (u != "ok") throw new Exception("GUARD drag " + x + "," + y + ": " + u);
    Mouse(0x0002);
    try {
      Thread.Sleep(150);
      if (!IsForeground(pid, want)) throw new Exception("GUARD drag: the window is not in front after the press");
      for (int k = 2; k < p.Length; k += 2) for (int i = 1; i <= steps; i++) { MoveTo(p[k-2] + (int)((long)(p[k] - p[k-2]) * i / steps), p[k-1] + (int)((long)(p[k+1] - p[k-1]) * i / steps)); Thread.Sleep(15); }
      Thread.Sleep(200);
    } finally { Mouse(0x0004); }
  }
  static void Key(ushort vk, bool up, bool ext) {
    var i = new INPUT[1]; i[0].type = 1; i[0].u.ki.vk = vk; i[0].u.ki.flags = (up ? 2u : 0u) | (ext ? 1u : 0u);
    if (SendInput(1, i, Marshal.SizeOf(typeof(INPUT))) != 1) throw new Exception("SendInput refused " + Marshal.GetLastWin32Error());
  }
  public static void Esc(uint pid, IntPtr want) {
    if (!IsForeground(pid, want)) throw new Exception("GUARD Esc: the window is not in front");
    Key(0x1B, false, false); Thread.Sleep(40); Key(0x1B, true, false);
  }
  public static void WinShiftArrow(uint pid, IntPtr want, bool right) {
    ushort a = (ushort)(right ? 0x27 : 0x25);
    if (!IsForeground(pid, want)) throw new Exception("GUARD Win+Shift+arrow: the window is not in front");
    try { Key(0x5B, false, true); Key(0x10, false, false); Thread.Sleep(40);
      if (!IsForeground(pid, want)) throw new Exception("GUARD Win+Shift+arrow: the window lost the front");
      Key(a, false, true); Thread.Sleep(40); }
    finally { Key(a, true, true); Key(0x10, true, false); Key(0x5B, true, true); }
  }
  public static void Move(uint pid, IntPtr h, int x, int y) { Own(pid, h); if (!SetWindowPos(h, IntPtr.Zero, x, y, 0, 0, 0x0015)) throw new Exception("SetWindowPos " + Marshal.GetLastWin32Error()); }
  public static void Size(uint pid, IntPtr h, int cx, int cy) { Own(pid, h); if (!SetWindowPos(h, IntPtr.Zero, 0, 0, cx, cy, 0x0016)) throw new Exception("SetWindowPos " + Marshal.GetLastWin32Error()); }
  public static void Raise(uint pid, IntPtr h) { Own(pid, h); if (!SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0013)) throw new Exception("SetWindowPos " + Marshal.GetLastWin32Error()); }
  public static void SysCommand(uint pid, IntPtr h, int c) { Own(pid, h); if (!PostMessageW(h, 0x112, new IntPtr(c), IntPtr.Zero)) throw new Exception("PostMessage " + Marshal.GetLastWin32Error()); }
  public static void Close(uint pid, IntPtr h) { Own(pid, h); if (!PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero)) throw new Exception("PostMessage " + Marshal.GetLastWin32Error()); }
  static void Own(uint pid, IntPtr h) { Aware(); if (PidOf(h) != pid) throw new Exception("GUARD: the window is not of pid " + pid); }
  public class Mon { public string Dev; public bool Primary; public int Dpi; public int[] Work; }
  public static List<Mon> Monitors() {
    Aware(); var o = new List<Mon>();
    EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (h, d, r, l) => { var m = new MI(); m.cb = Marshal.SizeOf(m); GetMonitorInfoW(h, ref m); uint x, y; GetDpiForMonitor(h, 0, out x, out y);
      o.Add(new Mon { Dev = m.dev, Primary = (m.f & 1) != 0, Dpi = (int)x, Work = new[] { m.w.L, m.w.T, m.w.Rt, m.w.B } }); return true; }, IntPtr.Zero);
    return o;
  }
  // Every change of the windows of `pid`, from their creation on.
  static volatile bool stop; static Thread watcher; static readonly List<string> seen = new List<string>();
  public static void StartWatch(uint pid) {
    stop = false; seen.Clear(); var last = new Dictionary<IntPtr, string>(); var sw = Stopwatch.StartNew();
    watcher = new Thread(() => { while (!stop) { foreach (var w in Windows(pid)) {
        var s = w.Kind + " hwnd=" + w.H + " visible=" + w.Visible + " dpi=" + w.Dpi + " rect=" + string.Join(",", w.Rect) + " client=" + w.Cw + "x" + w.Ch + (w.Iconic ? " min" : "") + (w.Zoomed ? " max" : "");
        string p; if (!last.TryGetValue(w.H, out p) || p != s) { last[w.H] = s; lock (seen) seen.Add("+" + sw.ElapsedMilliseconds + "ms " + s); } } Thread.Sleep(5); } });
    watcher.IsBackground = true; watcher.Start();
  }
  public static string[] StopWatch() { stop = true; if (watcher != null) watcher.Join(2000); lock (seen) return seen.ToArray(); }
}
public static class Scale {
  [StructLayout(LayoutKind.Sequential)] public struct LUID { public uint Lo; public int Hi; }
  [StructLayout(LayoutKind.Sequential)] struct HDR { public int type; public uint size; public LUID adapter; public uint id; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct NAME { public HDR h; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dev; }
  [StructLayout(LayoutKind.Sequential)] struct GET { public HDR h; public int min, cur, max; }
  [StructLayout(LayoutKind.Sequential)] struct SET { public HDR h; public int rel; }
  [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint p, [Out] byte[] paths, ref uint m, [Out] byte[] modes, IntPtr t);
  [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(ref NAME n);
  [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(ref GET g);
  [DllImport("user32")] static extern int DisplayConfigSetDeviceInfo(ref SET s);
  static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  static HDR Find(string dev) {
    uint p, m; int e = GetDisplayConfigBufferSizes(2, out p, out m); if (e != 0) throw new Exception("GetDisplayConfigBufferSizes " + e);
    var pb = new byte[p * 72]; var mb = new byte[m * 64]; e = QueryDisplayConfig(2, ref p, pb, ref m, mb, IntPtr.Zero); if (e != 0) throw new Exception("QueryDisplayConfig " + e);
    for (int i = 0; i < p; i++) {
      var h = new HDR { adapter = new LUID { Lo = BitConverter.ToUInt32(pb, i * 72), Hi = BitConverter.ToInt32(pb, i * 72 + 4) }, id = BitConverter.ToUInt32(pb, i * 72 + 8) };
      var n = new NAME { h = h }; n.h.type = 1; n.h.size = (uint)Marshal.SizeOf(typeof(NAME));
      if (DisplayConfigGetDeviceInfo(ref n) == 0 && n.dev == dev) return h;
    }
    throw new Exception("no active path for " + dev);
  }
  static GET Load(string dev) { var g = new GET { h = Find(dev) }; g.h.type = -3; g.h.size = (uint)Marshal.SizeOf(typeof(GET)); int e = DisplayConfigGetDeviceInfo(ref g); if (e != 0) throw new Exception("get scale " + e); return g; }
  public static int Read(string dev) { var g = Load(dev); return Steps[g.cur - g.min]; }
  public static string Range(string dev) { var g = Load(dev); return "min=" + g.min + " cur=" + g.cur + " max=" + g.max; }
  public static void Write(string dev, int percent) {
    var g = Load(dev); int rel = Array.IndexOf(Steps, percent) + g.min; if (rel < g.min || rel > g.max) throw new Exception("scale out of range " + percent);
    var s = new SET { h = g.h, rel = rel }; s.h.type = -4; s.h.size = (uint)Marshal.SizeOf(typeof(SET)); int e = DisplayConfigSetDeviceInfo(ref s); if (e != 0) throw new Exception("set scale " + e);
  }
}
'@
function Get-A { @([D]::Monitors() | Where-Object Primary)[0] }
function Get-B {
    $all = @([D]::Monitors()); $b = @($all | Where-Object { -not $_.Primary })
    if ($all.Count -ne 2 -or $b.Count -ne 1) { throw "needs exactly 2 monitors, found $($all.Count)" }
    $b[0]
}
# Changes only the second monitor, only after its original value is on disk.
function Set-BScale([int]$Percent) {
    $b = Get-B
    if (-not (Test-Path $ScaleFile)) { @{ dev = $b.Dev; percent = [Scale]::Read($b.Dev); at = "$(Get-Date -Format o)" } | ConvertTo-Json | Set-Content $ScaleFile }
    $saved = Get-Content $ScaleFile -Raw | ConvertFrom-Json
    if ($saved.dev -ne $b.Dev) { throw "the second monitor is $($b.Dev), the saved one is $($saved.dev)" }
    if ([Scale]::Read($b.Dev) -ne $Percent) { [Scale]::Write($b.Dev, $Percent) }
    $end = (Get-Date).AddSeconds(15)
    while ((Get-B).Dpi -ne $Percent * 96 / 100) { if ((Get-Date) -gt $end) { throw "scale $Percent did not take effect" }; Start-Sleep -Milliseconds 100 }
    Start-Sleep -Milliseconds 1500
}
function Restore-BScale {
    if (-not (Test-Path $ScaleFile)) { return 'scale: never changed' }
    $want = (Get-Content $ScaleFile -Raw | ConvertFrom-Json).percent
    Set-BScale $want
    "scale: original=$want now=$([Scale]::Read((Get-B).Dev)) dpi=$((Get-B).Dpi) primary_dpi=$((Get-A).Dpi)"
}
