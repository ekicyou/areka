<#
.SYNOPSIS
  draw-methods-blend タスク 6 を実機で確かめる根づくりと、起動・撮り・クリック・照らし。

.DESCRIPTION
  -Prepare : areka（debug）と 32bit の補助プロセスを組み、検体 emo2 を nar-sample-path で展開して
             ワークツリーの target\dmb6\root に写す。写しの辞書から dispatch.pasta・hour.pasta を外し、
             boot.lua を黙る台本に替える。シェルの写しへ real_machine.py が試験の絵と面を書き足す
             （descript.txt に seriko.dpi,192 と着せ替えの既定を足す）。製品のコードとリポジトリの検体には触れない。
  -Run     : 机を持っている間だけ打つ。areka を絶対パスで起こし（有界の自動終了）、MCP の dump_surface で
             試験の面を全部撮り（dumps\）、代表の面を画面に出してマゼンタの窓の上で撮り（screen\）その時の
             今の絵を撮り（current\）、クリックの面で 4 点を SendInput で押して下の窓に届いたかを控える
             （clicks.txt）。最後に \- で閉じ、real_machine.py check で照らす。置き場は target\dmb6\run。
  -Clicks  : 机を持っている間だけ打つ。-Run の置き場を消さずに、クリックの面だけを出して撮り、4 点を押す
             （記録は run-clicks.log・steps-clicks.txt・clicks.txt）。
  -Probe   : 机を持っている間だけ打つ。-Clicks と同じ起こし方で置き場は target\dmb6\run-probe。OS の当たりの地図
             （WindowFromPoint の osmap-*.txt）を撮り、dissolve の孤立した 1 画素・3×3 が載った所・ベースを押す（probe.txt）。
  -Check   : 机は要らない。target\dmb6\run を real_machine.py check で照らし直す。

.EXAMPLE
  pwsh -NoProfile -File C:\home\maz\git\areka\.claude\worktrees\kiro-start-draw-methods-blend-0d840e\.kiro\specs\completed\draw-methods-blend\real-machine-run.ps1 -Prepare
#>
param(
    [switch]$Prepare,
    [switch]$Run,
    [switch]$Check,
    [switch]$Clicks,
    [switch]$DryRun,
    [switch]$Probe,
    [int]$ExitMs = 600000,
    [int]$Port = 47393,
    [string]$RustLog = 'info,areka_emo_present=debug,areka_emo_compose=debug,areka_seriko=debug,wintf::ecs::clickthrough=trace,wintf::ecs::layout::hit_test=trace,wintf::ecs::pointer::nchittest_cache=trace'
)
$ErrorActionPreference = 'Stop'
$wt = (Resolve-Path (git -C $PSScriptRoot rev-parse --show-toplevel)).Path
$base = Join-Path $wt 'target\dmb6'
$root = Join-Path $base 'root'
if ($Probe) { $Clicks = [switch]$true }
$out = Join-Path $base $(if ($Probe) { 'run-probe' } else { 'run' })
$py = Join-Path $PSScriptRoot 'real_machine.py'
$mouse = Join-Path $wt 'tools\mouse-input.ps1'
$utf8 = [Text.UTF8Encoding]::new($false)

function Machine([string]$exe) {
    $b = [IO.File]::ReadAllBytes($exe)
    $pe = [BitConverter]::ToInt32($b, 0x3C)
    '{0:X4}' -f [BitConverter]::ToUInt16($b, $pe + 4)
}

# 写しの scripts\pasta\shiori\event\boot.lua をこれに差し替える（ゴースト自身は何も話さない）。
$lua = @'
--- draw-methods-blend の実機の確かめ用（target\dmb6 の写しだけに置く）。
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

if ($Prepare) {
    Push-Location $wt
    try {
        cargo build -p areka --bin areka -j 4; if ($LASTEXITCODE) { throw "areka のビルドが失敗 ($LASTEXITCODE)" }
        cargo build -p shiori-host32-helper --target i686-pc-windows-msvc -j 4; if ($LASTEXITCODE) { throw "helper のビルドが失敗 ($LASTEXITCODE)" }
        $printed = cargo run -q -p sample-ghost-kit --bin nar-sample-path -- emo2
        if ($LASTEXITCODE) { throw "nar-sample-path が失敗 ($LASTEXITCODE)" }
    } finally { Pop-Location }
    $manual = ($printed | Where-Object { $_ -like 'root=*' }) -replace '^root=', ''
    $helper = Join-Path $wt 'target\i686-pc-windows-msvc\debug\shiori-host32-helper.exe'
    if ((Machine $helper) -ne '014C') { throw "helper が 32bit でない: $helper" }
    New-Item -ItemType Directory -Force $root | Out-Null
    Get-ChildItem -Force $root | Remove-Item -Recurse -Force
    Copy-Item -Recurse (Join-Path $manual 'ghost') $root
    Copy-Item (Join-Path $wt 'target\debug\areka.exe') $root
    Copy-Item $helper $root
    $master = Join-Path $root 'ghost\emo2\ghost\master'
    foreach ($f in 'dispatch.pasta', 'hour.pasta') { Remove-Item (Join-Path $master "dic\$f") }
    [IO.File]::WriteAllText((Join-Path $master 'scripts\pasta\shiori\event\boot.lua'), ($lua -replace "(?<!`r)`n", "`r`n"), $utf8)
    python -I $py shell (Join-Path $root 'ghost\emo2\shell\master'); if ($LASTEXITCODE) { throw "試験のシェルを書けなかった" }
    "prepared $root (areka=$(Machine (Join-Path $root 'areka.exe')) helper=$(Machine (Join-Path $root 'shiori-host32-helper.exe')))"
    return
}

if ($Check) { python -I $py check $out; exit $LASTEXITCODE }
if (-not $Run -and -not $Clicks) { return }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Collections, System.Threading, System.Threading.Thread, System.Runtime.InteropServices, System.Linq, System.Console -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
using System.Threading; using System.Windows.Forms; using System.Drawing;
// 押されても前面に来ない（WS_EX_NOACTIVATE と MA_NOACTIVATE）。前面に来ると本体の窓より上の z 順へ上がり、後の押下を横取りする。
public class DmbBehindForm : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var cp = base.CreateParams; cp.ExStyle |= 0x08000000; return cp; } }
  protected override void WndProc(ref Message m) { if (m.Msg == 0x21) { m.Result = new IntPtr(3); return; } base.WndProc(ref m); }
}
public static class DmbDesk {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll", SetLastError=true)] static extern IntPtr OpenInputDesktop(uint f, bool inh, uint acc);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool GetUserObjectInformationW(IntPtr h, int idx, StringBuilder b, int len, out int need);
  [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  static void PerMonitor() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  public static string InputDesktop() {
    var h = OpenInputDesktop(0, false, 0x0100); if (h == IntPtr.Zero) return "<none>";
    var sb = new StringBuilder(256); int n; GetUserObjectInformationW(h, 2, sb, 512, out n); CloseDesktop(h); return sb.ToString();
  }
  // 見えている窓: hwnd\t題名\tclient の左,上,幅,高さ（物理画素）\tex-style
  public static List<string> Windows(uint pid) {
    PerMonitor();
    var o = new List<string>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      var t = new StringBuilder(256); GetWindowTextW(h, t, 256); RECT r; GetClientRect(h, out r);
      var pt = new POINT(); ClientToScreen(h, ref pt);
      o.Add(String.Format("{0}\t{1}\t{2},{3},{4},{5}\t0x{6:X}", h.ToInt64(), t, pt.X, pt.Y, r.R - r.L, r.B - r.T, GetWindowLongPtrW(h, -20).ToInt64()));
      return true; }, IntPtr.Zero);
    return o;
  }
  public static int[] Cursor() { PerMonitor(); POINT p; GetCursorPos(out p); return new[] { p.X, p.Y }; }
  public static long ExStyle(long h) { return GetWindowLongPtrW(new IntPtr(h), -20).ToInt64(); }
  static DmbBehindForm form; static readonly List<string> downs = new List<string>();
  public static void StartBehind() {
    var ready = new ManualResetEvent(false);
    var t = new Thread(() => {
      PerMonitor();
      form = new DmbBehindForm { FormBorderStyle = FormBorderStyle.None, BackColor = Color.FromArgb(255, 0, 255),
        ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Text = "dmb-behind", Location = new Point(0, 0), Size = new Size(8, 8) };
      form.MouseDown += (s, e) => { POINT p; GetCursorPos(out p);
        lock (downs) downs.Add(String.Format("mousedown client={0},{1} screen={2},{3} at={4:o}", e.X, e.Y, p.X, p.Y, DateTime.Now)); };
      form.Shown += (s, e) => ready.Set();
      Application.Run(form);
    });
    t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); ready.WaitOne();
  }
  // 窓 h のすぐ下の z 順へ、h の client の矩形と同じ所に置く。置けたかは h の次の窓で確かめる。
  public static bool PlaceBehind(long h, int x, int y, int w, int hh) {
    form.Invoke((Action)(() => { PerMonitor(); SetWindowPos(form.Handle, new IntPtr(h), x, y, w, hh, 0x0010); }));
    IntPtr fh = IntPtr.Zero; form.Invoke((Action)(() => { fh = form.Handle; }));
    return GetWindow(new IntPtr(h), 2) == fh;
  }
  public static int DownCount() { lock (downs) return downs.Count; }
  public static string[] Downs() { lock (downs) return downs.ToArray(); }
  public static void StopBehind() { form.Invoke((Action)(() => form.Close())); }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  public static long BehindHandle() { IntPtr fh = IntPtr.Zero; form.Invoke((Action)(() => { fh = form.Handle; })); return fh.ToInt64(); }
  public static long Top(int x, int y) { PerMonitor(); return GetAncestor(WindowFromPoint(new POINT { X = x, Y = y }), 2).ToInt64(); }
  // OS の当たりの地図: 窓 a の client（x0,y0 から w×hh）の各画素で WindowFromPoint の最上位が a なら '#'、b なら '.'、ほかは '?'。
  public static string[] Grid(long a, long b, int x0, int y0, int w, int hh) {
    var o = new string[hh];
    for (int y = 0; y < hh; y++) { var sb = new StringBuilder(w);
      for (int x = 0; x < w; x++) { long t = Top(x0 + x, y0 + y); sb.Append(t == a ? '#' : t == b ? '.' : '?'); }
      o[y] = sb.ToString(); }
    return o;
  }
}
'@

$ids = python -I $py ids | ConvertFrom-Json
if (-not (Test-Path (Join-Path $root 'areka.exe'))) { throw "根がない。先に -Prepare" }
$holder = Get-NetTCPConnection -LocalPort 9276 -State Listen -ErrorAction SilentlyContinue
if ($holder) { throw ("127.0.0.1:9276 を待ち受ける者がいる（pid={0}）。SSP のぱすたなら触らずに報告する" -f (($holder | ForEach-Object OwningProcess) -join ',')) }
if (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue) { throw "port $Port is in use (pass -Port)" }
$desk0 = [DmbDesk]::InputDesktop()
if ($desk0 -ne 'Default') { throw "入力デスクトップが Default でない（$desk0）。画面の錠を解いてから回し直す" }

$tag = if ($Clicks) { '-clicks' } else { '' }
if (-not $Clicks -and (Test-Path $out)) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out, "$out\dumps", "$out\screen", "$out\current", "$out\tmp" | Out-Null
foreach ($p in 'profile', 'ghost\emo2\ghost\master\profile') { $d = Join-Path $root $p; if (Test-Path $d) { Remove-Item -Recurse -Force $d } }

Get-ChildItem env: | Where-Object { $_.Name -like 'AREKA_*' -or $_.Name -like 'WINTF_*' } | ForEach-Object { Remove-Item "env:$($_.Name)" }
Remove-Item Env:PASTA_DEBUG -ErrorAction SilentlyContinue
$env:NO_COLOR = '1'
$env:RUST_LOG = $RustLog
$env:AREKA_APP_SMOKE_EXIT_MS = "$ExitMs"
$env:AREKA_NO_ALERT = '1'
$env:AREKA_MCP_PORT = "$Port"
$env:AREKA_ROOT = $root
$env:AREKA_PROFILE_DIR = Join-Path $root 'profile'
$env:TMP = "$out\tmp"; $env:TEMP = $env:TMP
$log = Join-Path $out "run$tag.log"
$note = Join-Path $out "steps$tag.txt"
$clickFile = Join-Path $out 'clicks.txt'
if ($DryRun) { "dry: clicks=$Clicks out=$out log=$log note=$note clickFile=$clickFile dumps=$(@($ids.dumps).Count) click=$($ids.click) desktop=$desk0 port=$Port"; return }
if (Test-Path $clickFile) { Remove-Item $clickFile }
Set-Content $note "desktop=$desk0 exit_ms=$ExitMs port=$Port rust_log=$RustLog"
$p = Start-Process (Join-Path $root 'areka.exe') -ArgumentList "`"$(Join-Path $root 'ghost\emo2')`"" -WorkingDirectory $root `
    -RedirectStandardOutput $log -RedirectStandardError (Join-Path $out "run$tag.err.log") -WindowStyle Hidden -PassThru
$null = $p.Handle
"areka pid=$($p.Id) start=$(Get-Date -Format o)" | Tee-Object -Append $note

function Note([string]$s) { Add-Content -LiteralPath $note -Encoding utf8 "$(Get-Date -Format o) $s" }
function WaitFor([string]$pattern, [int]$sec = 90) {
    $until = (Get-Date).AddSeconds($sec)
    while ((Get-Date) -lt $until -and -not $p.HasExited) {
        if (Select-String -LiteralPath $log -Pattern $pattern -Quiet -ErrorAction SilentlyContinue) { Note "hit [$pattern]"; return }
        Start-Sleep -Milliseconds 200
    }
    throw "待ちの行が来なかった: $pattern"
}
function Mcp([string]$name, [hashtable]$arguments) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = $name; arguments = $arguments } } | ConvertTo-Json -Depth 6 -Compress
    Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$Port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 30
}
function Say([string]$script, [int]$sec = 90) {
    $until = (Get-Date).AddSeconds($sec)
    while ((Get-Date) -lt $until) {
        $r = Mcp 'sakurascript' @{ script = $script }
        if (-not $r.result.isError) { Note "say ok $script"; return }
        Start-Sleep -Milliseconds 1000
    }
    throw "台本が通らなかった: $script ($(($r.result.content | Where-Object type -eq 'text').text))"
}
function Dump([hashtable]$arguments, [string]$png) {
    $r = Mcp 'dump_surface' $arguments
    $img = $r.result.content | Where-Object { $_.type -eq 'image' } | Select-Object -First 1
    if (-not $img) { Note "dump $png isError=$([bool]$r.result.isError) text=$(($r.result.content | Where-Object type -eq 'text').text)"; return $false }
    [IO.File]::WriteAllBytes($png, [Convert]::FromBase64String($img.data)); $true
}
function Size([string]$png) { $b = [Drawing.Bitmap]::new($png); try { , @($b.Width, $b.Height) } finally { $b.Dispose() } }
function Mouse([string]$action, [int]$x, [int]$y) {
    if ([DmbDesk]::InputDesktop() -ne 'Default') { throw "入力デスクトップが Default でなくなった" }
    $line = pwsh -NoProfile -File $mouse -Action $action -X $x -Y $y; Note "$action $x,$y -> $line"
    if ($LASTEXITCODE) { throw "mouse-input: $line" }
}
# client の大きさが w×h の見えている areka の窓（hwnd, 左, 上）。
function Window([int]$w, [int]$h) {
    $hit = [DmbDesk]::Windows([uint32]$p.Id) | ForEach-Object { $f = $_ -split "`t"; $r = [int[]]($f[2] -split ',')
        if ($r[2] -eq $w -and $r[3] -eq $h -and $r[0] -gt -30000) { , @([long]$f[0], $r[0], $r[1]) } } | Select-Object -First 1
    if (-not $hit) { Note "windows: $(([DmbDesk]::Windows([uint32]$p.Id)) -join ' | ')"; throw "client が ${w}x${h} の窓が見えない" }
    , $hit
}
$park = [DmbDesk]::Cursor()

$ok = $true
try {
    WaitFor 'MCP: 待受を始めた'
    Say '\0\s[0]\1\s[-1]\e'
    $dumpIds = if ($Clicks) { @($ids.click) } else { $ids.dumps }
    $screenIds = if ($Clicks) { @($ids.click) } else { $ids.screen }
    foreach ($sid in $dumpIds) { $null = Dump @{ scope = 0; surface = [int]$sid } "$out\dumps\$sid.png" }
    if (-not $Clicks) { $null = Dump @{ scope = 0; surface = [int]$ids.dissolve } "$out\dumps\$($ids.dissolve)b.png" }
    Note "dumps done: $((Get-ChildItem "$out\dumps").Count) files"

    [DmbDesk]::StartBehind()
    foreach ($sid in $screenIds) {
        Say "\0\s[$sid]\1\s[-1]\e"
        Start-Sleep -Milliseconds 800
        $wh = Size "$out\dumps\$sid.png"
        $win = Window $wh[0] $wh[1]
        $below = [DmbDesk]::PlaceBehind($win[0], $win[1], $win[2], $wh[0], $wh[1])
        Start-Sleep -Milliseconds 400
        $line = pwsh -NoProfile -File $mouse -Action shot -X $win[1] -Y $win[2] -X2 ($win[1] + $wh[0]) -Y2 ($win[2] + $wh[1]) -Out "$out\screen\$sid.png"
        $null = Dump @{ scope = 0 } "$out\current\$sid.png"
        Note "screen $sid hwnd=$($win[0]) at=$($win[1]),$($win[2]) behind_next=$below shot=$line"
    }

    # クリックの面（最後に出した面）: 撮りから dissolve の載らなかった所と載った所を 1 点ずつ選ぶ。
    $sid = [int]$ids.click
    $wh = Size "$out\dumps\$sid.png"; $win = Window $wh[0] $wh[1]
    $shot = [Drawing.Bitmap]::new("$out\screen\$sid.png")
    $empty = $null; $placed = $null
    try {
        for ($y = 5; $y -lt 55 -and -not ($empty -and $placed); $y++) { for ($x = 82; $x -lt 118; $x++) {
            $c = $shot.GetPixel($x, $y); $isM = ($c.R -eq 255 -and $c.G -eq 0 -and $c.B -eq 255)
            if ($isM -and -not $empty) { $empty = @($x, $y) } elseif (-not $isM -and -not $placed) { $placed = @($x, $y) } } }
    } finally { $shot.Dispose() }
    if (-not $empty -or -not $placed) { throw "dissolve の所に載った点と載らなかった点の両方が見つからない" }
    $points = @(@('opaque-base', 20, 30, 'window'), @('source-atop-clipped', 60, 30, 'below'),
        @('dissolve-empty', $empty[0], $empty[1], 'below'), @('dissolve-placed', $placed[0], $placed[1], 'window'))
    $behind = [DmbDesk]::BehindHandle()
    $grid = {
        param([string]$name)
        $gx = [DmbDesk]::ExStyle($win[0])
        $rows = [DmbDesk]::Grid($win[0], $behind, $win[1], $win[2], $wh[0], $wh[1])
        Set-Content -LiteralPath "$out\osmap-$name.txt" -Encoding utf8 (@(("exstyle=0x{0:X} cursor={1}" -f $gx, ([DmbDesk]::Cursor() -join ','))) + $rows)
        Note ("grid {0} exstyle=0x{1:X} areka_px={2}" -f $name, $gx, (($rows -join '').ToCharArray() | Where-Object { $_ -eq '#' }).Count)
    }
    if ($Probe) {
        # 載った所の孤立した 1 画素 (84,5) と、3×3 が全部載った所の真ん中 (86,7)。模様は決まっているので、撮りで確かめてから使う。
        $shot = [Drawing.Bitmap]::new("$out\screen\$sid.png")
        try {
            $isM = { param($x, $y) $c = $shot.GetPixel($x, $y); $c.R -eq 255 -and $c.G -eq 0 -and $c.B -eq 255 }
            if ((& $isM 84 5) -or -not ((& $isM 83 5) -and (& $isM 85 5) -and (& $isM 84 4) -and (& $isM 84 6))) { throw "(84,5) が孤立した載った画素でない" }
            foreach ($dy in -1..1) { foreach ($dx in -1..1) { if (& $isM (86 + $dx) (7 + $dy)) { throw "(86,7) の 3×3 が全部は載っていない" } } }
        } finally { $shot.Dispose() }
        Mouse 'move' ($win[1] + 20) ($win[2] + 30); Start-Sleep -Milliseconds 600
        & $grid 'on-base'
        # 1 点目は不透明のベースから直に移る（透過の切り替えが起きない）。ほかは置き場から来る。
        $points = @(@('iso-from-base', 84, 5, 'window'), @('iso-from-park', 84, 5, 'window'),
            @('full3x3-from-park', 86, 7, 'window'), @('opaque-base-from-park', 20, 30, 'window'))
    }
    foreach ($pt in $points) {
        $sx = $win[1] + $pt[1]; $sy = $win[2] + $pt[2]
        Mouse 'move' $sx $sy; Start-Sleep -Milliseconds 600
        $ex = [DmbDesk]::ExStyle($win[0]); $n0 = [DmbDesk]::DownCount()
        $top = [DmbDesk]::Top($sx, $sy); $topName = if ($top -eq $win[0]) { 'window' } elseif ($top -eq $behind) { 'below' } else { "other:$top" }
        if ($Probe -and $pt[0] -eq 'iso-from-park') { & $grid 'on-iso' }
        Note "before-click $($pt[0]) from_point=$topName"
        # OS の宛先が期待と違う点は押さない（押下がどの窓にも数えられず、答えを取り違える）。
        if ($topName -eq $pt[3]) { Mouse 'click' $sx $sy; Start-Sleep -Milliseconds 600 }
        $n1 = [DmbDesk]::DownCount()
        $got = if ($topName -ne $pt[3]) { 'not-clicked' } elseif ($n1 -gt $n0) { 'below' } else { 'window' }
        $l = "point={0} local={1},{2} screen={3},{4} exstyle=0x{5:X} transparent={6} from_point={11} behind_downs=+{7} got={8} want={9} {10}" -f `
            $pt[0], $pt[1], $pt[2], $sx, $sy, $ex, [bool]($ex -band 0x20), ($n1 - $n0), $got, $pt[3], $(if ($got -eq $pt[3]) { 'OK' } else { 'NG' }), $topName
        Add-Content -LiteralPath $clickFile -Encoding utf8 $l; Note $l
        Mouse 'move' $park[0] $park[1]; Start-Sleep -Milliseconds 300
    }
    if ($Probe) { Start-Sleep -Milliseconds 300; & $grid 'parked' }
    [DmbDesk]::Downs() | ForEach-Object { Add-Content -LiteralPath $clickFile -Encoding utf8 $_ }
    Say '\-'
} catch {
    $ok = $false; Note "STOP $($_.Exception.Message)"; "STOP: $($_.Exception.Message)"
    try { Mouse 'move' $park[0] $park[1] } catch { }
    try { Say '\-' 10 } catch { }
}
try { [DmbDesk]::StopBehind() } catch { }
if (-not $p.WaitForExit(60000)) { Note "areka did not exit; stopping pid $($p.Id) (started by this script)"; Stop-Process -Id $p.Id -Force }
Note "driver done ok=$ok exit=$($p.ExitCode)"
"areka exit=$($p.ExitCode) ok=$ok"
if ($Probe) { Get-Content $clickFile; return }
python -I $py check $out
