<#
.SYNOPSIS
  element-transform-draw の実機の確かめ: 検体の根づくりと、起動・撮り・終了。

.DESCRIPTION
  -Prepare : 机は要らない。areka（debug）と 32bit の SHIORI の仲介を組み、検体 emo2 の写しを
             ワークツリーの target\etd84\root に置く。写しのシェルを real_machine.py の書く検体に替え、
             ゴーストは黙らせる。続けて窓を出さない --offline-dump で全部の面を書き出し、手計算の見本と照らす。
  -Run     : 排他テストの机を持っている間だけ打つ。areka を起こし、面ごとに dump_surface の絵（dumps\）・
             画面の撮り（screen\）・今の見た目の書き出し（current\）を残し、150% の撮り（zoom\）を足して \- で終える。
             起動から 3 分で areka は自分で終わる。残ったときは、この道具が起こした pid だけを止める。
  -Check   : 机は要らない。撮った物を見本と照らし、記録の WARN・ERROR を数える。

  置き場はすべて target\etd84 の下。MCP の番号は -Port（既定 47384）。
#>
#Requires -Version 7
param([switch]$Prepare, [switch]$Run, [switch]$Check, [int]$Port = 47384, [int]$ExitMs = 180000)
$ErrorActionPreference = 'Stop'
$wt = (Resolve-Path (git -C $PSScriptRoot rev-parse --show-toplevel)).Path
$base = Join-Path $wt 'target\etd84'
$root = Join-Path $base 'root'
$out = Join-Path $base 'run'
$py = Join-Path $PSScriptRoot 'real_machine.py'
$exe = Join-Path $root 'areka.exe'
$ghost = Join-Path $root 'ghost\emo2'
# numpy と PIL は Claude Desktop の仮想化された Roaming に入っていて、ストア版の pwsh からは素の道筋で見えない。
$site = Get-Item "$env:LOCALAPPDATA\Packages\Claude_*\LocalCache\Roaming\Python\Python313\site-packages" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($site) { $env:PYTHONPATH = $site.FullName }
$utf8 = [Text.UTF8Encoding]::new($false)

# 根・記憶・一時の置き場をこの根に閉じ、土台（通知領域のアイコン）を起こさない。
function Set-ArekaEnv([string]$tmp) {
    Get-ChildItem env: | Where-Object { $_.Name -like 'AREKA_*' -or $_.Name -like 'WINTF_*' } | ForEach-Object { Remove-Item "env:$($_.Name)" }
    New-Item -ItemType Directory -Force $tmp | Out-Null
    $env:AREKA_ROOT = $root
    $env:AREKA_PROFILE_DIR = Join-Path $root 'profile'
    $env:AREKA_MCP_PORT = "$Port"
    $env:AREKA_NO_ALERT = '1'
    $env:AREKA_REACTOR_RUNTIME = 'absent'
    $env:AREKA_APP_SMOKE_EXIT_MS = "$ExitMs"
    $env:PASTA_DEBUG = '0'
    $env:NO_COLOR = '1'
    $env:RUST_LOG = 'info,areka_emo_present=debug,areka_emo_compose=debug,areka::mcp=debug'
    $env:TMP = $tmp; $env:TEMP = $tmp
}

if ($Prepare) {
    Push-Location $wt
    try {
        cargo build -q -p areka --bin areka -j 4; if ($LASTEXITCODE) { throw "areka build failed ($LASTEXITCODE)" }
        cargo build -q -p areka-shiori-host --target i686-pc-windows-msvc -j 4; if ($LASTEXITCODE) { throw "shiori host build failed ($LASTEXITCODE)" }
        $printed = cargo run -q -p sample-ghost-kit --bin nar-sample-path -- emo2; if ($LASTEXITCODE) { throw "nar-sample-path failed ($LASTEXITCODE)" }
    } finally { Pop-Location }
    $manual = ($printed | Where-Object { $_ -like 'root=*' }) -replace '^root=', ''
    if (Test-Path $base) { Remove-Item -Recurse -Force $base }
    New-Item -ItemType Directory -Force $root | Out-Null
    Copy-Item -Recurse (Join-Path $manual 'ghost') $root
    Copy-Item (Join-Path $wt 'target\debug\areka.exe') $exe
    Copy-Item (Join-Path $wt 'target\i686-pc-windows-msvc\debug\areka-shiori-host.exe') (Join-Path $root 'areka-shiori-host.x86.exe')
    $master = Join-Path $ghost 'ghost\master'
    foreach ($f in 'dispatch.pasta', 'hour.pasta') { Remove-Item (Join-Path $master "dic\$f") }
    $lua = @'
local REG = require("pasta.shiori.event.register")
local function quiet(act) return nil end
REG.OnBoot = function(act) return [==[\0\s[0]\1\s[-1]\e]==] end
REG.OnFirstBoot = REG.OnBoot
REG.OnGhostChanged = REG.OnBoot
for _, id in ipairs({ "OnBalloonTimeout", "OnBalloonClose", "OnMinuteChange", "OnHourTimeSignal", "OnSecondChange",
    "OnMouseMove", "OnMouseClick", "OnMouseDoubleClick", "OnMouseWheel", "OnMouseEnter", "OnMouseLeave",
    "OnMouseHover", "OnMouseDown", "OnMouseUp", "OnMouseEnterAll", "OnMouseLeaveAll",
    "OnShellChanging", "OnShellChanged", "OnSurfaceChange", "OnSurfaceRestore", "OnUpdateComplete" }) do
    REG[id] = quiet
end
return REG
'@
    [IO.File]::WriteAllText((Join-Path $master 'scripts\pasta\shiori\event\boot.lua'), $lua, $utf8)
    $shell = Join-Path $ghost 'shell\master'
    Remove-Item -Recurse -Force $shell; New-Item -ItemType Directory $shell | Out-Null
    python -P $py shell $shell; if ($LASTEXITCODE) { throw 'could not write the specimen shell' }

    $off = Join-Path $base 'offline'
    New-Item -ItemType Directory -Force $off | Out-Null
    Set-ArekaEnv (Join-Path $off 'tmp')
    $ids = python -P $py ids | ConvertFrom-Json
    $p = Start-Process $exe -Wait -PassThru -WindowStyle Hidden -WorkingDirectory $root -RedirectStandardOutput "$off\offline.log" -RedirectStandardError "$off\offline.err.log" `
        -ArgumentList '--offline-dump', "`"$ghost`"", '--dump-scope', '0', '--dump-surface-list', "`"$($ids.dumps -join ',')`"", '--dump-output-dir', "`"$off`"", '--dump-error-log', "`"$off\errors.csv`""
    "offline dump exit=$($p.ExitCode) png=$((Get-ChildItem $off -Filter *.png).Count)"
    Get-ChildItem $off -Filter 'surface*.png' | Rename-Item -NewName { $_.Name -replace '^surface' }
    python -P $py check $off
    return
}

if ($Check) {
    python -P $py check "$out\dumps" "$out\screen"
    python -P $py log "$out\run.log"
    return
}
if (-not $Run) { return }
if (-not (Test-Path $exe)) { throw 'no root; run -Prepare first' }
if (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue) { throw "port $Port is in use (pass -Port)" }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Collections, System.Threading, System.Threading.Thread, System.Runtime.InteropServices -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
using System.Threading; using System.Windows.Forms; using System.Drawing;
// 窓の後ろに置く単色の窓。前面に来ない（WS_EX_NOACTIVATE）。
public class EtdBack : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var cp = base.CreateParams; cp.ExStyle |= 0x08000000; return cp; } }
}
public static class EtdDesk {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  static void PerMonitor() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  // 見えている窓ごとに hwnd・client の左・上・幅・高さ（物理画素）・dpi。
  public static List<long[]> Windows(uint pid) {
    PerMonitor(); var o = new List<long[]>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      RECT r; GetClientRect(h, out r); var pt = new POINT(); ClientToScreen(h, ref pt);
      o.Add(new long[] { h.ToInt64(), pt.X, pt.Y, r.R - r.L, r.B - r.T, GetDpiForWindow(h) }); return true; }, IntPtr.Zero);
    return o;
  }
  static EtdBack form;
  public static void StartBack() {
    var ready = new ManualResetEvent(false);
    var t = new Thread(() => { PerMonitor();
      form = new EtdBack { FormBorderStyle = FormBorderStyle.None, BackColor = Color.FromArgb(255, 0, 255), TopMost = true,
        ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Text = "etd-back", Location = new Point(0, 0), Size = new Size(8, 8) };
      form.Shown += (s, e) => ready.Set(); Application.Run(form); });
    t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); ready.WaitOne();
  }
  // 窓 h のすぐ下の順へ同じ矩形で置く。すぐ下に置けたかを返す。
  public static bool PlaceBack(long h, int x, int y, int w, int hh) {
    return (bool)form.Invoke((Func<bool>)(() => { PerMonitor(); SetWindowPos(form.Handle, new IntPtr(h), x, y, w, hh, 0x0010);
      return GetWindow(new IntPtr(h), 2) == form.Handle; }));
  }
  public static void StopBack() { form.Invoke((Action)(() => form.Close())); }
}
'@

$ids = python -P $py ids | ConvertFrom-Json
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force "$out\dumps", "$out\screen", "$out\current", "$out\zoom" | Out-Null
foreach ($d in (Join-Path $root 'profile'), (Join-Path $ghost 'ghost\master\profile')) { if (Test-Path $d) { Remove-Item -Recurse -Force $d } }
Set-ArekaEnv "$out\tmp"
$log = "$out\run.log"; $note = "$out\steps.txt"
function Note([string]$s) { Add-Content -LiteralPath $note -Encoding utf8 "$(Get-Date -Format o) $s" }
Note "commit=$(git -C $wt rev-parse HEAD) port=$Port exit_ms=$ExitMs others=$((Get-Process areka, ssp -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name):$($_.Id)" }) -join ' ')"

$p = Start-Process $exe -ArgumentList "`"$ghost`"" -WorkingDirectory $root -RedirectStandardOutput $log -RedirectStandardError "$out\run.err.log" -WindowStyle Hidden -PassThru
$null = $p.Handle
Note "areka pid=$($p.Id)"
function Mcp([string]$name, [hashtable]$arguments) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = $name; arguments = $arguments } } | ConvertTo-Json -Depth 6 -Compress
    Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$Port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 20
}
function Say([string]$script, [int]$sec = 40) {
    $until = (Get-Date).AddSeconds($sec); $why = ''
    while ((Get-Date) -lt $until -and -not $p.HasExited) {
        try { $r = Mcp 'sakurascript' @{ script = $script }; if (-not $r.result.isError) { return }; $why = $r.result.content[0].text } catch { $why = $_.Exception.Message }
        Start-Sleep -Milliseconds 500
    }
    throw "script was not accepted: $script ($why)"
}
function Dump([hashtable]$arguments, [string]$png) {
    $r = Mcp 'dump_surface' $arguments
    $img = $r.result.content | Where-Object type -eq 'image' | Select-Object -First 1
    if (-not $img) { throw "dump failed $png $($r.result.content[0].text)" }
    [IO.File]::WriteAllBytes($png, [Convert]::FromBase64String($img.data))
}
function Shoot([int]$w, [int]$h, [string]$png) {
    $all = [EtdDesk]::Windows([uint32]$p.Id)
    $win = $all | Where-Object { $_[3] -eq $w -and $_[4] -eq $h } | Select-Object -First 1
    if (-not $win) { throw "no window ${w}x${h}: $(($all | ForEach-Object { $_ -join ',' }) -join ' | ')" }
    $x, $y = $win[1], $win[2]
    $below = [EtdDesk]::PlaceBack($win[0], $x, $y, $w, $h)
    Start-Sleep -Milliseconds 400
    $line = pwsh -NoProfile -File (Join-Path $wt 'tools\mouse-input.ps1') -Action shot -X $x -Y $y -X2 ($x + $w) -Y2 ($y + $h) -Out $png
    if ($LASTEXITCODE) { throw "shot failed: $line" }
    Note "shot $png window=$($win -join ',') back_is_next=$below"
}

$ok = $true
try {
    Say '\![set,windowstate,stayontop]\0\s[0]\1\s[-1]\e' 60
    foreach ($sid in $ids.dumps) { Dump @{ scope = 0; surface = [int]$sid } "$out\dumps\$sid.png" }
    [EtdDesk]::StartBack()
    foreach ($sid in $ids.screen) {
        Say "\0\s[$sid]\e"; Start-Sleep -Milliseconds 700
        Shoot $ids.w $ids.h "$out\screen\$sid.png"
        Dump @{ scope = 0 } "$out\current\$sid.png"
    }
    foreach ($sid in $ids.zoom) {
        Say "\0\s[$sid]\![set,scaling,150]\e"; Start-Sleep -Milliseconds 1200
        Shoot ($ids.w * 3 / 2) ($ids.h * 3 / 2) "$out\zoom\$sid.png"
    }
} catch { $ok = $false; Note "STOP $($_.Exception.Message)"; "STOP: $($_.Exception.Message)" }
finally {
    try { [EtdDesk]::StopBack() } catch { }
    try { Say '\-' 10 } catch { Note "close: $($_.Exception.Message)" }
    if (-not $p.WaitForExit(30000)) { $ok = $false; Note "areka did not exit; stopping pid $($p.Id)"; Stop-Process -Id $p.Id -Force; $null = $p.WaitForExit(5000) }
    Note "done ok=$ok exit=$($p.ExitCode)"
    $left = Get-CimInstance Win32_Process -Filter "Name LIKE 'areka%'" | Where-Object { $_.ExecutablePath -like "$root\*" }
    "areka pid=$($p.Id) exit=$($p.ExitCode) ok=$ok left=$(@($left).Count) screen=$((Get-ChildItem "$out\screen").Count)/$(@($ids.screen).Count) zoom=$((Get-ChildItem "$out\zoom").Count)/$(@($ids.zoom).Count)"
}
if (-not $ok) { exit 1 }
