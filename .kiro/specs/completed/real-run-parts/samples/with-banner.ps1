# Counts down on the banner, waits until nobody touches the mouse or keyboard, runs one step, and takes the banner away.
param([Parameter(Mandatory)][string]$Step, [string]$Window = 'both', [int]$Lead = 20, [switch]$BuildOnly)
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Diagnostics; using System.Threading;
// GetLastInputInfo answers a time in the future on this machine, so the cursor and the keys are read directly.
public static class Idle {
  [StructLayout(LayoutKind.Sequential)] struct PT { public int X, Y; }
  [DllImport("user32")] static extern bool GetCursorPos(out PT p); [DllImport("user32")] static extern short GetAsyncKeyState(int k);
  // The half-width key (0xF4) is reported as always down, so changes count, not the state. A held mouse button does count.
  static string Keys() { var c = new char[255]; for (int k = 1; k < 255; k++) c[k] = (GetAsyncKeyState(k) & 0x8000) != 0 ? '1' : '0'; return new string(c, 1, 254); }
  public static bool Wait(double quiet, double limit) {
    PT a, b; GetCursorPos(out a); string ka = Keys(), kb; var still = Stopwatch.StartNew(); var all = Stopwatch.StartNew();
    while (still.Elapsed.TotalSeconds < quiet) {
      if (all.Elapsed.TotalSeconds > limit) return false;
      Thread.Sleep(100); GetCursorPos(out b); kb = Keys();
      if (a.X != b.X || a.Y != b.Y || ka != kb || kb.Substring(0, 6).IndexOf('1') >= 0) { a = b; ka = kb; still.Restart(); }
    }
    return true;
  }
}
'@
if ($BuildOnly) { "idle: $([Idle]::Wait(3, 10))"; return }
$banner = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-File', "$PSScriptRoot\desk-banner.ps1", '-ParentId', $PID, '-Seconds', 400, '-Lead', $Lead
try {
    Start-Sleep -Seconds ($Lead + 2)
    if ($banner.HasExited) { 'FAIL the banner did not start; the step was not run'; exit 9 }
    if (-not [Idle]::Wait(3, 90)) { 'FAIL the mouse or keyboard stayed in use; the step was not run'; exit 9 }
    & "$PSScriptRoot\run.ps1" -Step $Step -Window $Window
    $code = $LASTEXITCODE
} finally { if (-not $banner.HasExited) { $banner.Kill() } }
exit $code
