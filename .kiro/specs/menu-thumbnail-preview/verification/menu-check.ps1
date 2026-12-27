#Requires -Version 7
# Real-machine check of the WinUI3 menu and the thumbnail window. ASCII output only.
#   -DryRun   builds the root and checks the parts that need no window: no areka, no input, no window.
#   -Only     names of the steps to run (comma separated, e.g. A.sub,B.long); default: all.
# Without -DryRun it takes the mouse and the keyboard: start it through tools/real-run.ps1 with the exclusive-test desk held.
# Everything it writes is under target\realrun\menu-thumb. It stops only the areka it started.
param([switch]$DryRun, [string]$Only = '')
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$W = (Resolve-Path "$PSScriptRoot\..\..\..\..").Path
$V = "$W\target\realrun\menu-thumb"
$Run = "$V\runs\$(Get-Date -Format 'MMdd-HHmmss')$(if ($DryRun) { '-dry' })"
$GHOSTS = 40          # light ghosts next to emo2
$LIMIT_S = 165        # no new step after this many seconds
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
  // Thumbnail windows: tool window that never activates, of one of the two fixed sizes, off the reactor thread.
  public static List<Win> Pictures(uint pid) {
    return Windows(pid).Where(w => w.Tid != hostTid && (w.Ex & 0x08000080) == 0x08000080 && ((w.Wd == 240 && w.Ht == 160) || (w.Wd == 140 && w.Ht == 220))).ToList();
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
  // ---- a plain green window that counts the presses it gets ----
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
        if (keep == null) { keep = TargetProc; var c = new WC { proc = keep, inst = inst, brush = CreateSolidBrush(0x00FF00), name = "areka-menu-check-target" }; if (RegisterClassW(ref c) == 0) throw new Exception("RegisterClass " + Marshal.GetLastWin32Error()); }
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
function Expect([bool]$Ok, [string]$What) { if ($Ok) { Note "ok  $What" } else { $script:Bad++; Say "  BAD $What" } }

# ---- the test root: emo2 (from the committed sample) and light ghosts that only fill the lists ----
function New-Root {
    $lines = cargo run -q --locked --manifest-path "$W\Cargo.toml" -p sample-ghost-kit --bin nar-sample-path -- emo2
    if ($LASTEXITCODE -ne 0) { throw "nar-sample-path emo2 exit=$LASTEXITCODE" }
    $emo2 = ($lines | Where-Object { $_ -like 'folder=*' } | Select-Object -First 1) -replace '^folder=', ''
    foreach ($d in "$V\root", "$V\profile") { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
    $null = New-Item -ItemType Directory -Force "$V\root\ghost", "$V\root\balloon", "$V\profile"
    Copy-Item -LiteralPath $emo2 -Destination "$V\root\ghost\emo2" -Recurse
    Copy-Item -LiteralPath "$emo2\balloon\emo2-kakukaku" -Destination "$V\root\balloon\emo2-kakukaku" -Recurse
    $shell = "$V\root\ghost\emo2\shell\master\descript.txt"
    foreach ($i in 1..$GHOSTS) {
        $g = "$V\root\ghost\g{0:00}" -f $i
        $null = New-Item -ItemType Directory -Force "$g\ghost\master", "$g\shell\master"
        [IO.File]::WriteAllText("$g\install.txt", "charset,UTF-8`r`ntype,ghost`r`nname,Row $i`r`ndirectory,g{0:00}`r`n" -f $i)
        [IO.File]::WriteAllText("$g\ghost\master\descript.txt", "charset,UTF-8`r`ntype,ghost`r`nname,$('Row {0:00}' -f $i)`r`nsakura.name,Row`r`nkero.name,Row`r`n")
        Copy-Item -LiteralPath $shell -Destination "$g\shell\master\descript.txt"
    }
}

# ---- the log of areka, read while it grows ----
$script:Pos = 0L; $script:Rest = ''
$script:Lines = [Collections.Generic.List[string]]::new()
$script:Told = $null; $script:Cur = $null
$Stdout = "$Run\areka.stdout.log"
function ConvertFrom-Rects([string]$Text) {
    $rects = [Collections.Generic.List[int[]]]::new()
    foreach ($m in [regex]::Matches($Text, 'left: (-?\d+), top: (-?\d+), right: (-?\d+), bottom: (-?\d+)')) { $rects.Add([int[]]($m.Groups[1..4].Value)) }
    , $rects.ToArray()
}
function Read-Line([string]$Line) {
    if ($Line.Contains('event="menu_pointed_signal"')) {
        if ($Line -match ' row=(\d+) item=(\S+) signal=(\w+) changed=(\w+)') {
            $s = @{ At = $Line.Substring(0, 27); Row = [int]$Matches[1]; Item = $Matches[2]; Signal = $Matches[3]; Changed = $Matches[4] -eq 'true' }
            $script:Signals.Add($s)
            if ($s.Changed) { $script:Cur = if ($s.Signal -in 'PointerEntered', 'GotFocus') { $s.Row } else { $null } }
        }
    }
    elseif ($Line.Contains('event="menu_thumbnail_pointed"')) {
        $row = [regex]::Match($Line, 'row=Some\((ScreenRect \{[^}]*\})\)'); $item = [regex]::Match($Line, ' item=(\d+)')
        $stages = [regex]::Match($Line, 'stages=Some\(\[(.*?)\]\)')
        $script:Told = if ($row.Success) { @{ At = $Line.Substring(0, 27); Item = [int]$item.Groups[1].Value; Row = (ConvertFrom-Rects $row.Value)[0]; Stages = ConvertFrom-Rects $stages.Value } } else { $null }
        $script:ToldCount++
    }
}
$script:Signals = [Collections.Generic.List[object]]::new(); $script:ToldCount = 0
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
function Format-Told { if ($Told) { "item=$($Told.Item) row=$($Told.Row -join ',') stages=$(($Told.Stages | ForEach-Object { $_ -join ',' }) -join ' | ') at=$($Told.At)" } else { 'none' } }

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
function Note-State([string]$What) {
    Sync-Log
    Note "$What | cursor=$([D]::Cursor() -join ',') current_row=$(if ($null -eq $Cur) { 'none' } else { $Cur }) told=$(Format-Told)"
    Note "$What | $([D]::Front())"
    foreach ($w in [D]::Menus($P.Id)) { Note "$What | menu $w" }
    foreach ($w in [D]::Pictures($P.Id)) { Note "$What | picture $w" }
}
# After a row is pointed at: the menus are still there, exactly one picture stands at the right edge of the row's stage, areka keeps the front.
function Test-Shown([string]$What, [int]$MenuCount) {
    Note-State $What
    $menus = [D]::Menus($P.Id); $pics = @([D]::Pictures($P.Id))
    Expect ($menus.Count -eq $MenuCount) "$What menus open=$($menus.Count) wanted=$MenuCount"
    Expect ([D]::FrontPid() -eq $P.Id) "$What front still areka"
    if (-not $Told) { Expect $false "$What no row was told"; return }
    Expect ($pics.Count -eq 1) "$What pictures=$($pics.Count) wanted=1"
    $x = ($Told.Row[0] + $Told.Row[2]) / 2; $y = ($Told.Row[1] + $Told.Row[3]) / 2
    $stage = @($menus | Where-Object { $x -ge $_.L -and $x -lt $_.R -and $y -ge $_.T -and $y -lt $_.B })
    Expect ($stage.Count -ge 1) "$What the told row is inside an open menu window"
    if ($pics.Count -eq 1 -and $stage.Count) {
        Expect ($pics[0].L -eq $stage[0].R -and $pics[0].T -eq $Told.Row[1]) "$What picture at $($pics[0].L),$($pics[0].T) wanted $($stage[0].R),$($Told.Row[1])"
    }
}
function Test-None([string]$What, [int]$MenuCount) {
    Note-State $What
    $menus = [D]::Menus($P.Id).Count; $pics = [D]::Pictures($P.Id).Count
    Expect ($null -eq $Told) "$What nothing is told"
    Expect ($pics -eq 0) "$What pictures=$pics wanted=0"
    if ($MenuCount -ge 0) { Expect ($menus -eq $MenuCount) "$What menus open=$menus wanted=$MenuCount" }
}
# The told row rectangle against real pointer hits just inside and just outside its top and bottom.
function Test-Edges([string]$What) {
    Sync-Log; if (-not $Told) { Expect $false "$What edges: no row was told"; return }
    $row = $Cur; $r = $Told.Row; $x = [int](($r[0] + $r[2]) / 2)
    foreach ($e in @(@('top+2', ($r[1] + 2), $true), @('top-4', ($r[1] - 4), $false), @('bottom-3', ($r[3] - 3), $true), @('bottom+3', ($r[3] + 3), $false))) {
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
function Move-Rest([int]$X, [int]$Y, [int]$Ms = 450) { [D]::Move($X, $Y); Start-Sleep -Milliseconds $Ms; Sync-Log }
function Press-Key([int]$Vk, [int]$Ms = 300) { [D]::Key($P.Id, $Vk); Start-Sleep -Milliseconds $Ms; Sync-Log }
$DOWN = 0x28; $UP = 0x26; $RIGHT = 0x27; $ESC = 0x1B
function Close-Menu {
    for ($i = 0; $i -lt 4 -and [D]::Menus($P.Id).Count; $i++) { [D]::Key($P.Id, $ESC); Start-Sleep -Milliseconds 250 }
    if ([D]::Menus($P.Id).Count) { throw 'the menu did not close with Esc' }
}
function Get-Character {
    Wait-For 'the character window' 30000 { [D]::Windows($P.Id) | Where-Object { -not $_.Owned -and $_.Wd -gt 200 -and $_.Ht -gt 300 -and $_.Class -notlike 'areka-reactor*' } | Sort-Object { - $_.Wd * $_.Ht } | Select-Object -First 1 }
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
    $w = [D]::Menus($P.Id); if ($w.Count -ne 1) { throw "menu windows after open=$($w.Count)" }
    $w[0]
}
# Hits of the pointer on the way down: which row answers at which y. Independent of the rectangles areka reads.
function Read-Bands($Popup, [int]$MaxY = [int]::MaxValue) {
    $bands = [Collections.Generic.List[object]]::new(); $x = $Popup.L + [int]($Popup.Wd * 0.4); $end = [Math]::Min($Popup.B, $MaxY)
    [D]::Move($x, $Popup.T + 2); Start-Sleep -Milliseconds 80; Sync-Log
    for ($y = $Popup.T + 14; $y -lt $end; $y += 12) {
        [D]::Move($x, $y); Start-Sleep -Milliseconds 28; Sync-Log
        if ($null -eq $Cur) { continue }
        $last = if ($bands.Count) { $bands[$bands.Count - 1] }
        if ($last -and $last.Row -eq $Cur) { $last.Y1 = $y } else { $bands.Add(@{ Row = $Cur; Item = $Signals[$Signals.Count - 1].Item; Y0 = $y; Y1 = $y; X = $x }) }
    }
    foreach ($b in $bands) { Note "band row=$($b.Row) item=$($b.Item) y=$($b.Y0)..$($b.Y1)" }
    , $bands.ToArray()
}
$script:Bands = @{}
# Opens the menu and gives its rows; the rows are read again only when the menu stands somewhere else.
function Open-Known {
    $w = Open-Menu; $key = "$($w.L),$($w.T),$($w.R),$($w.B)"
    if (-not $script:Bands.ContainsKey($key)) {
        $b = Read-Bands $w; if ($b.Count -lt 8) { throw "rows found=$($b.Count)" }; $script:Bands[$key] = $b
        $w = Open-Menu; if ("$($w.L),$($w.T),$($w.R),$($w.B)" -ne $key) { Note "the menu moved from $key" }
    }
    @{ W = $w; Rows = $script:Bands[$key] }
}
function Get-Mid($Band) { [int](($Band.Y0 + $Band.Y1) / 2) }
# Hovers a heading and gives its submenu window as soon as it shows.
function Open-Sub($M, [int]$Row) {
    $h = $M.Rows | Where-Object { $_.Row -eq $Row } | Select-Object -First 1; if (-not $h) { throw "no heading row $Row" }
    [D]::Move($h.X, (Get-Mid $h))
    Wait-For "the submenu of row $Row" 3000 { [D]::Menus($P.Id) | Where-Object { $_.H -ne $M.W.H } | Select-Object -First 1 }
}
$HEAD_GHOST = 0; $HEAD_CALL = $GHOSTS + 2   # rows are numbered in order, children included
function Park-Outside($M) { Move-Rest ($M.W.L - 60) ($M.W.T + 6) 250 }

# ---- the steps ----
$Steps = [ordered]@{
    open  = { $m = Open-Known; Move-Rest $m.Rows[-1].X (Get-Mid $m.Rows[-1]); Test-Shown 'open' 1; Save-MenuShot "$S-open"; Test-Edges 'open'; Test-Stages 'open' }
    hover = {
        $m = Open-Known; $a = $m.Rows[-2]; $b = $m.Rows[-1]
        Move-Rest $a.X (Get-Mid $a) 700; Test-Shown 'item1' 1
        Move-Rest $b.X (Get-Mid $b) 700; Test-Shown 'item2' 1
        foreach ($i in 1..12) { [D]::Move($a.X, (Get-Mid $a)); Start-Sleep -Milliseconds 20; [D]::Move($b.X, (Get-Mid $b)); Start-Sleep -Milliseconds 20 }
        Start-Sleep -Milliseconds 400; Test-Shown 'item1-item2 x12 fast' 1
        $h = $m.Rows[0]; Move-Rest $h.X (Get-Mid $h) 120; Test-None 'heading' -1
    }
    leave = {
        $m = Open-Known; $a = $m.Rows[-1]; Move-Rest $a.X (Get-Mid $a) 500; Test-Shown 'before leave' 1
        $n = $Signals.Count; Park-Outside $m; Start-Sleep -Milliseconds 1300; Sync-Log
        Note "signals after leaving: $(($Signals | Select-Object -Skip $n | ForEach-Object { "$($_.At.Substring(17)) row$($_.Row) $($_.Signal) $($_.Changed)" }) -join '; ')"
        Test-None 'after leave' 1
    }
    keys  = {
        $m = Open-Known; Park-Outside $m; $n = $Signals.Count
        foreach ($k in $UP, $UP, $DOWN, $UP) { Press-Key $k 350; Test-Shown "key $k" 1 }
        Note "key signals: $(($Signals | Select-Object -Skip $n | ForEach-Object { "row$($_.Row) $($_.Signal) $($_.Changed)" }) -join '; ')"
    }
    mix   = {
        $m = Open-Known; $a = $m.Rows[-1]; Move-Rest $a.X (Get-Mid $a) 450; Test-Shown 'mouse' 1; $row = $Cur
        Press-Key $UP 400; Test-Shown 'mouse then key' 1; Expect ($Cur -ne $row) "mix the key moved the current row ($row -> $Cur)"
        [D]::Move($a.X + 3, (Get-Mid $a)); Start-Sleep -Milliseconds 400; Note-State 'mix small move on the row under the pointer'
        $b = $m.Rows[-2]; Move-Rest $b.X (Get-Mid $b) 450; Test-Shown 'mouse again' 1; Expect ($Cur -eq $b.Row) "mix the pointer row is current ($Cur)"
    }
    sub   = {
        $m = Open-Known; $w = Open-Sub $m $HEAD_GHOST; $x = [int](($w.L + $w.R) / 2)
        Move-Rest $x ($w.T + 160) 150; Note-State 'child right after opening'; $early = $Told
        Start-Sleep -Milliseconds 1200; Test-Shown 'child' 2; Test-Stages 'child 1.2 s later'
        Expect ($null -ne $early) 'child told right after opening'
        $n = $Signals.Count
        $w = [D]::Menus($P.Id) | Where-Object H -eq $w.H; if (-not $w) { throw 'the submenu is gone' }
        foreach ($i in 1..4) { Move-Rest $x ($w.T + 160 + 80 * $i) 500; Test-Shown "child slow $i" 2 }
        Save-MenuShot "$S-child"; Test-Edges 'child'
        for ($y = $w.T + 60; $y -lt $w.B - 60; $y += 10) { [D]::Move($x, $y); Start-Sleep -Milliseconds 2 }
        Start-Sleep -Milliseconds 500; Sync-Log; Test-Shown 'child fast sweep' 2
        $heads = @($Signals | Select-Object -Skip $n | Where-Object { $_.Row -eq $HEAD_GHOST })
        Note "signals of the heading while on its children: $($heads.Count) $(($heads | ForEach-Object Signal) -join ',')"
        Expect ($heads.Count -eq 0) "child events do not reach the heading ($($heads.Count))"
        $h = $m.Rows[0]; Move-Rest $h.X (Get-Mid $h) 500; Test-None 'back on the heading' 2
    }
    click = {
        $m = Open-Known; $w = Open-Sub $m $HEAD_GHOST; Move-Rest ([int](($w.L + $w.R) / 2)) ($w.T + 320) 700; Test-Shown 'child' 2
        $p1 = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $p1) { throw 'no picture' }
        # The green window stands only where the picture comes, so it covers neither the menu nor the character.
        [D]::ShowTarget($p1.L + 4, $p1.T - 200, 300, 700); Start-Sleep -Milliseconds 250
        $cx = $p1.L + 60; $cy = $p1.T + 125; Move-Rest $cx $cy 400; Note-State 'pointer beside the menu'
        Press-Key $DOWN 500; Test-Shown 'key with the pointer on the picture' 2
        $pic = [D]::Pictures($P.Id) | Select-Object -First 1; if (-not $pic) { throw 'no picture under the pointer' }
        $in = $cx -ge $pic.L -and $cx -lt $pic.R -and $cy -ge $pic.T -and $cy -lt $pic.B; Expect $in "the pointer is on the picture $pic"
        $under = [D]::Under($cx, $cy); Note "under=$([D]::Name($under)) target=$([D]::Name([D]::Target)) hittest=$([D]::HitTest($pic.H, $cx, $cy)) (-1 = transparent)"
        Expect ($under -eq [D]::Target) "what lies under the pointer is the window behind the picture"
        $bmp = Save-Shot "$S-click" $pic.L $pic.T $pic.R $pic.B
        $c1 = $bmp.GetPixel([int]($bmp.Width / 2), 3); $c2 = $bmp.GetPixel(20, $bmp.Height - 20); $bmp.Dispose()
        Note "pixels frame=$($c1.R),$($c1.G),$($c1.B) fill=$($c2.R),$($c2.G),$($c2.B) (wanted frame 255,128,0 or 0,128,255; fill over green 128,191,0 or 0,191,128)"
        $near = { param($c, $r, $g, $b) [Math]::Abs($c.R - $r) -lt 12 -and [Math]::Abs($c.G - $g) -lt 12 -and [Math]::Abs($c.B - $b) -lt 12 }
        Expect ((& $near $c1 255 128 0) -or (& $near $c1 0 128 255)) "the opaque frame is drawn $($c1.R),$($c1.G),$($c1.B)"
        Expect ((& $near $c2 128 191 0) -or (& $near $c2 0 191 128)) "the half fill shows the window behind $($c2.R),$($c2.G),$($c2.B)"
        if ($under -eq [D]::Target) { $n = [D]::Presses; [D]::Press($PID, $false); Start-Sleep -Milliseconds 500; Expect ([D]::Presses -eq $n + 1) "the press reached the window behind ($($n) -> $([D]::Presses))"; Note-State 'after the press' }
    }
    grey  = {
        $m = Open-Known; $w = Open-Sub $m $HEAD_CALL; $x = [int](($w.L + $w.R) / 2); Start-Sleep -Milliseconds 300
        $n = $Signals.Count; $b = Read-Bands $w ($w.T + 330)
        $first = $HEAD_CALL + 1; Note "first rows of the call list: $(($b | ForEach-Object { "$($_.Row)@$($_.Y0)..$($_.Y1)" }) -join ' '); the grey row is $first"
        $grey = @($Signals | Select-Object -Skip $n | Where-Object { $_.Row -eq $first })
        Note "signals of the grey row by the pointer: $($grey.Count) $(($grey | ForEach-Object Signal) -join ',')"
        $e = $b | Where-Object { $_.Row -eq $first + 1 } | Select-Object -First 1; if (-not $e) { throw 'the second row was not found' }
        Move-Rest $x (Get-Mid $e) 500; Test-Shown 'row next to the grey one' 2; Sync-Log; $h = $Told.Row[3] - $Told.Row[1]
        Move-Rest $x ((Get-Mid $e) - $h - 4) 600; Save-MenuShot "$S-grey"; Test-None 'on the grey row' 2
        $n = $Signals.Count; Move-Rest $x (Get-Mid $e) 300; foreach ($k in $UP, $DOWN, $DOWN, $UP) { Press-Key $k 250; Note-State "key $k next to the grey row" }
        Note "signals by the keys: $(($Signals | Select-Object -Skip $n | ForEach-Object { "row$($_.Row) $($_.Signal) $($_.Changed)" }) -join '; ')"
    }
    long  = {
        $m = Open-Known; Park-Outside $m; Press-Key $DOWN 250; Expect ($Cur -eq $HEAD_GHOST) "long the first key is on the heading ($Cur)"
        [D]::Key($P.Id, $RIGHT); Wait-For 'the first child by key' 3000 { Sync-Log; $Told } | Out-Null
        Note-State 'first child by key, at once'; Start-Sleep -Milliseconds 900; Test-Shown 'first child by key' 2; Test-Stages 'first child by key 0.9 s later'
        foreach ($i in 1..33) { [D]::Key($P.Id, $DOWN); Start-Sleep -Milliseconds 40 }
        Sync-Log; Note-State 'down x33, at once'; Start-Sleep -Milliseconds 900; Test-Shown 'down x33' 2; Save-MenuShot "$S-long1"
        Press-Key $DOWN 900; Test-Shown 'down once more past the end' 2; Save-MenuShot "$S-long2"
        # Does the told rectangle still hold the row once the scroll is over?
        Sync-Log; $row = $Cur; $r = $Told.Row; $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2); $u = [D]::Under($x, $y)
        if ([D]::PidOf($u) -eq $P.Id) { [D]::Move($x, $y); Start-Sleep -Milliseconds 300; Sync-Log; Note-State 'pointer on the told rectangle'; Expect ($Cur -eq $row) "long the row under the told rectangle is the told row ($Cur, told $row)" }
        else { Expect $false "long the told rectangle $($r -join ',') lies outside the menu, under it: $([D]::Name($u))" }
        # The other end: scrolling back up.
        foreach ($i in 1..30) { [D]::Key($P.Id, $UP); Start-Sleep -Milliseconds 40 }
        Start-Sleep -Milliseconds 900; Test-Shown 'up x30' 2; Save-MenuShot "$S-long3"
        [D]::Move([int](($Told.Row[0] + $Told.Row[2]) / 2), [int](($Told.Row[1] + $Told.Row[3]) / 2)); $row = $Cur; Start-Sleep -Milliseconds 300; Sync-Log
        Expect ($Cur -eq $row) "long after scrolling up the row under the told rectangle is the told row ($Cur, told $row)"
        # The wheel moves rows under a still pointer.
        [D]::Wheel($P.Id, -3); Start-Sleep -Milliseconds 900; Note-State 'after the wheel'; Save-MenuShot "$S-wheel"
    }
}
$Screens = [ordered]@{
    A = @{ X = 1300; Steps = 'open', 'hover', 'leave', 'keys', 'mix', 'sub', 'click', 'grey', 'long' }
    B = @{ X = -1400; Steps = 'open', 'sub', 'click', 'long' }
}

function Test-Parts {
    $d = '2026-12-27T04:00:00.000000Z DEBUG x: '
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=5 item=Some(ItemId(3)) signal=GotFocus changed=true')
    if ($Cur -ne 5 -or $Signals.Count -ne 1) { throw 'signal line' }
    Read-Line ($d + '[x] m event="menu_pointed_signal" ticket=1 row=5 item=Some(ItemId(3)) signal=LostFocus changed=true')
    if ($null -ne $Cur) { throw 'signal line of a leave' }
    Read-Line ($d + '[x] m event="menu_thumbnail_pointed" menu=1 item=3 row=Some(ScreenRect { left: -10, top: 2, right: 30, bottom: 4 }) stages=Some([ScreenRect { left: 1, top: 2, right: 3, bottom: 4 }, ScreenRect { left: 5, top: 6, right: 7, bottom: 8 }])')
    if ((Format-Told) -notlike 'item=3 row=-10,2,30,4 stages=1,2,3,4 | 5,6,7,8 at=*') { throw "pointed line: $(Format-Told)" }
    Read-Line ($d + '[x] m event="menu_thumbnail_pointed" row=None stages=None'); if ($Told) { throw 'pointed line of none' }
    # the log reader keeps a cut line for the next read
    [IO.File]::WriteAllText($Stdout, "one`ntw"); Sync-Log; [IO.File]::AppendAllText($Stdout, "o`n"); Sync-Log
    if (($Lines -join ',') -ne 'one,two') { throw "log reader: $($Lines -join ',')" }
    $a = [Win]@{ L = 5; T = 9; R = 20; B = 30 }; $b = [Win]@{ L = -7; T = 11; R = 15; B = 44 }
    if (((Get-Bounds @($a, $b)) -join ',') -ne '-7,9,20,44' -or ((Get-Bounds @($a)) -join ',') -ne '5,9,20,30') { throw 'bounds' }
    if ([D]::InputSize() -ne 40) { throw "INPUT size $([D]::InputSize())" }
    [D]::Watch($PID, "$Run\watch.log"); Start-Sleep -Milliseconds 200; [D]::EndWatch()
    if ((Get-Content "$Run\watch.log" | Select-Object -First 1) -notmatch 'WATCH front fg=') { throw 'watcher' }
    Note "windows=$([D]::Windows($PID).Count) front=$([D]::Front()) samples=$([D]::Samples) gap=$([D]::MaxGapMs)"
    foreach ($n in $Screens.Values.Steps) { if (-not $Steps.Contains($n)) { throw "no step $n" } }
}

# ---- the run ----
New-Root
foreach ($f in 'areka.exe', 'areka-shiori-host.x86.exe', 'areka-shiori-host.x64.exe') { if (-not (Test-Path "$W\target\debug\$f")) { throw "missing target\debug\$f" } }
if ($DryRun) {
    Test-Parts
    $n = @(Get-ChildItem "$V\root\ghost" -Directory).Count
    Say "dry run ok, ghosts=$n, root=$V\root"
    exit 0
}
if ([D]::FrontPid() -eq 0) { Say 'FAIL not started: no front window (screen saver or locked screen), input would be refused'; exit 1 }
$screens_ = [Windows.Forms.Screen]::AllScreens.Count
$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0); $listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
Get-ChildItem env:AREKA_* | Remove-Item
$vars = @{
    AREKA_ROOT = "$V\root"; AREKA_PROFILE_DIR = "$V\profile"; TEMP = "$Run\temp"; TMP = "$Run\temp"; AREKA_MCP_PORT = "$port"
    AREKA_NO_ALERT = '1'; NO_COLOR = '1'; PASTA_DEBUG = '0'; AREKA_APP_SMOKE_EXIT_MS = '240000'
    RUST_LOG = 'info,areka::menu=debug,areka_reactor=debug'
}
$Clock = [Diagnostics.Stopwatch]::StartNew()
$P = Start-Process "$W\target\debug\areka.exe" -PassThru -NoNewWindow -WorkingDirectory $Run -Environment $vars `
    -ArgumentList "`"$V\root\ghost\emo2`"", "`"$V\root\balloon\emo2-kakukaku`"" -RedirectStandardOutput $Stdout -RedirectStandardError "$Run\areka.stderr.log"
$null = $P.Handle
$exit = 0
try {
    Say "areka pid=$($P.Id) screens=$screens_ run=$Run"
    $null = Wait-Event 'reactor_ready' 0 30000
    try { $null = Wait-Event 'steady_talk_done' 0 25000 } catch { Say '  note: no steady_talk_done in 25 s' }
    $null = Get-Character
    if (-not [D]::HasHost($P.Id)) { throw 'the reactor host window was not found' }
    [D]::Watch($P.Id, "$Run\watch.log")
    foreach ($S in $Screens.Keys) {
        $names = @($Screens[$S].Steps | Where-Object { -not $Only -or "$S.$_" -in $Only.Split(',') })
        if (-not $names) { continue }
        try { Set-OnCharacter; [D]::Drag($P.Id, $Screens[$S].X, 40); Start-Sleep -Milliseconds 500; Say "$S character at $(Get-Character)" }
        catch { Say "$S FAIL move the character: $($_.Exception.Message)"; $exit = 1 }
        foreach ($name in $names) {
            if ($Clock.Elapsed.TotalSeconds -gt $LIMIT_S) { Say "$S.$name SKIP time"; $exit = 1; continue }
            if ($P.HasExited) { Say "$S.$name SKIP areka ended"; $exit = 1; continue }
            $script:Bad = 0; Note "==== $S.$name"
            try { & $Steps[$name] | Out-Null; $end = if ($Bad) { "BAD $Bad" } else { 'ok' } }
            catch { $end = "FAIL line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"; try { Note-State 'at the failure'; Save-MenuShot "$S-$name-fail" } catch { Note "$_" } }
            [D]::HideTarget()
            try { Close-Menu } catch { Note "close: $_" }
            if ($end -ne 'ok') { $exit = 1 }
            Say ("{0}.{1} {2} t={3:0}s" -f $S, $name, $end, $Clock.Elapsed.TotalSeconds)
        }
    }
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
