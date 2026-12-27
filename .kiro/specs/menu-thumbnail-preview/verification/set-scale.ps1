#Requires -Version 7.0
# Shows the scale of every monitor, or changes the scale of the SECOND monitor only. It never writes to the primary one.
#   set-scale.ps1              shows, changes nothing
#   set-scale.ps1 -Percent 100 saves the present scale of the second monitor to a file, then sets it
#   set-scale.ps1 -Restore     sets the saved scale again and removes the file
# Exit code 0 = the wanted state was read back.
param([int]$Percent = 0, [switch]$Restore)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$Saved = [IO.Path]::GetFullPath("$(git -C $PSScriptRoot rev-parse --show-toplevel)\target\realrun\menu-thumb\second-screen-scale.json")

Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public class Mon { public string Dev; public bool Primary; public int Percent; public uint Dpi; public string Rect; }
public static class Scale {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct INFO { public int size; public RECT all, work; public uint flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dev; }
  [StructLayout(LayoutKind.Sequential)] struct LUID { public uint Lo; public int Hi; }
  [StructLayout(LayoutKind.Sequential)] struct HDR { public int type; public uint size; public LUID adapter; public uint id; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct NAME { public HDR h; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dev; }
  [StructLayout(LayoutKind.Sequential)] struct GET { public HDR h; public int min, cur, max; }
  [StructLayout(LayoutKind.Sequential)] struct SET { public HDR h; public int rel; }
  delegate bool EnumProc(IntPtr m, IntPtr dc, ref RECT r, IntPtr p);
  [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, EnumProc f, IntPtr p);
  [DllImport("user32", CharSet = CharSet.Unicode, EntryPoint = "GetMonitorInfoW")] static extern bool GetMonitorInfo(IntPtr m, ref INFO i);
  [DllImport("shcore")] static extern int GetDpiForMonitor(IntPtr m, int type, out uint x, out uint y);
  [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint p, [Out] byte[] paths, ref uint m, [Out] byte[] modes, IntPtr t);
  [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(ref NAME n);
  [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(ref GET g);
  [DllImport("user32")] static extern int DisplayConfigSetDeviceInfo(ref SET s);
  // Windows has no documented call that sets the scale of one monitor. The Settings app uses two undocumented requests of
  // DisplayConfigGet/SetDeviceInfo: -3 reads and -4 writes the scale, counted in steps of this list from the recommended one (= 0).
  static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  static HDR Find(string dev) {
    uint p, m; int e = GetDisplayConfigBufferSizes(2, out p, out m); if (e != 0) throw new Exception("GetDisplayConfigBufferSizes " + e);
    // 72 and 64 are the sizes of DISPLAYCONFIG_PATH_INFO and DISPLAYCONFIG_MODE_INFO.
    var pb = new byte[p * 72]; var mb = new byte[m * 64]; e = QueryDisplayConfig(2, ref p, pb, ref m, mb, IntPtr.Zero); if (e != 0) throw new Exception("QueryDisplayConfig " + e);
    for (int i = 0; i < p; i++) {
      var h = new HDR { adapter = new LUID { Lo = BitConverter.ToUInt32(pb, i * 72), Hi = BitConverter.ToInt32(pb, i * 72 + 4) }, id = BitConverter.ToUInt32(pb, i * 72 + 8) };
      var n = new NAME { h = h }; n.h.type = 1; n.h.size = (uint)Marshal.SizeOf(typeof(NAME));
      if (DisplayConfigGetDeviceInfo(ref n) == 0 && n.dev == dev) return h;
    }
    throw new Exception("no active path for " + dev);
  }
  static GET Load(string dev) { var g = new GET { h = Find(dev) }; g.h.type = -3; g.h.size = (uint)Marshal.SizeOf(typeof(GET)); int e = DisplayConfigGetDeviceInfo(ref g); if (e != 0) throw new Exception("read scale " + e); return g; }
  public static List<Mon> All() {
    SetThreadDpiAwarenessContext((IntPtr)(-4)); var o = new List<Mon>();
    EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr m, IntPtr dc, ref RECT r, IntPtr p) => {
      var i = new INFO { size = Marshal.SizeOf(typeof(INFO)) }; uint x, y; if (GetMonitorInfo(m, ref i) && GetDpiForMonitor(m, 0, out x, out y) == 0) o.Add(new Mon { Dev = i.dev, Primary = (i.flags & 1) != 0, Dpi = x, Rect = i.all.L + "," + i.all.T + "," + i.all.R + "," + i.all.B });
      return true; }, IntPtr.Zero);
    foreach (var m in o) { var g = Load(m.Dev); m.Percent = Steps[g.cur - g.min]; }
    return o;
  }
  public static void Write(string dev, int percent) {
    foreach (var m in All()) if (m.Dev == dev && m.Primary) throw new Exception("refused: " + dev + " is the primary monitor");
    var g = Load(dev); int at = Array.IndexOf(Steps, percent), rel = at + g.min; if (at < 0 || rel > g.max) throw new Exception("this monitor has no scale " + percent);
    var s = new SET { h = g.h, rel = rel }; s.h.type = -4; s.h.size = (uint)Marshal.SizeOf(typeof(SET)); int e = DisplayConfigSetDeviceInfo(ref s); if (e != 0) throw new Exception("write scale " + e);
  }
}
'@

function Show-All([string]$When) { foreach ($m in [Scale]::All()) { Write-Host "$When $($m.Dev) primary=$($m.Primary) scale=$($m.Percent)% dpi=$($m.Dpi) rect=$($m.Rect)" } }
function Get-Second {
    $all = [Scale]::All(); $b = @($all | Where-Object { -not $_.Primary })
    if ($all.Count -ne 2 -or $b.Count -ne 1) { throw "needs exactly 2 monitors, found $($all.Count)" }
    $b[0]
}
function Get-First { [Scale]::All() | Where-Object Primary }

try {
    Show-All 'now'
    if ($Percent -and $Restore) { throw 'give -Percent or -Restore, not both' }
    if (-not $Percent -and -not $Restore) { Write-Host "saved=$(Test-Path $Saved)"; exit 0 }
    $b = Get-Second; $first = Get-First
    $old = (Test-Path $Saved) ? (Get-Content $Saved -Raw | ConvertFrom-Json) : $null
    if ($old -and $old.dev -ne $b.Dev) { throw "the second monitor is $($b.Dev), the saved one is $($old.dev): $Saved" }
    if ($Restore) {
        if (-not $old) { throw "nothing to restore: no $Saved" }
        $want = [int]$old.percent
    }
    else {
        $want = $Percent
        # A second change must not take the place of the first saved value.
        if (-not $old) { $null = New-Item -ItemType Directory -Force (Split-Path $Saved); @{ dev = $b.Dev; percent = $b.Percent } | ConvertTo-Json | Set-Content $Saved }
    }
    if ($b.Percent -ne $want) { [Scale]::Write($b.Dev, $want) }
    $c = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $b = Get-Second; if ($b.Percent -eq $want -and $b.Dpi -eq $want * 96 / 100) { break }
        if ($c.ElapsedMilliseconds -gt 15000) { throw "scale $want% was not read back" }; Start-Sleep -Milliseconds 200
    }
    Start-Sleep -Milliseconds 1500; Show-All 'after'; $a = Get-First
    if ($a.Dev -ne $first.Dev -or $a.Percent -ne $first.Percent -or $a.Dpi -ne $first.Dpi) { throw "the primary monitor changed: $($first.Percent)% to $($a.Percent)%" }
    if ($Restore) { Remove-Item -LiteralPath $Saved }
    Write-Host "ok second=$want% primary=$($a.Percent)% saved=$(Test-Path $Saved)"
    exit 0
}
catch { Write-Host "FAIL $($_.Exception.Message)"; exit 1 }
