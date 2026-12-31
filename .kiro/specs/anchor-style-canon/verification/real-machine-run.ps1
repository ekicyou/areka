<#
.SYNOPSIS
  アンカーの 3 つの状態を実機で見る。同じ飛び先を 2 度出す台本を、バルーンを替えて 1 つずつ流す。

.DESCRIPTION
  前もって areka.exe（debug）と i686 の areka-shiori-host を建て、検体を展開しておく（research.md 17 節）。

  そのまま呼ぶと、バルーンごとに areka を起こし、見る → 乗せる → 押す → 離す → もう 1 度出す、を自動で行い、
  状態ごとにバルーンの窓を撮る。マウスを動かすので、排他テストの机を取り、tools/real-run.ps1 で包む。
  -Manual を付けると、台本を流して待つだけで、マウスには触れない。Enter でもう 1 度出し、q で終える。
  -DryRun を付けると、置き場を作り、撮った絵の比べ方を作り物の絵で確かめて終える。areka も窓も起こさない。

  根・記憶・一時フォルダ・撮った物は target\acs62\<名前> に置く。止めるのは自分で起こした areka だけ。
  端末へは ASCII だけを出す。終了コードは、全部のバルーンで期待どおりのときだけ 0。
#>
#Requires -Version 7
param(
    [string]$Only,   # コンマ区切りの名前
    [int]$Port = 47462,
    [switch]$Manual,
    [switch]$DryRun
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$wt = (Resolve-Path (git -C $PSScriptRoot rev-parse --show-toplevel)).Path
. (Join-Path $wt 'tools\tool-common.ps1')
$base = Join-Path $wt 'target\acs62'
$samples = Join-Path $wt 'target\nar-samples\manual'
$mouse = Join-Path $wt 'tools\mouse-input.ps1'
$utf8 = [Text.UTF8Encoding]::new($false)

# visited: 訪問済みの見た目が非選択中と違うか（anchor.* を書かないバルーンでは同じ）。
$cases = @(
    @{ name = 'emo2'; sample = 'emo2'; dir = 'emo2-kakukaku'; visited = $true }
    @{ name = 'StayseeBalloon'; sample = 'StayseeBalloon'; dir = 'StayseeBalloon'; visited = $true }
    @{ name = 'claudia'; sample = 'claudia'; dir = 'claudia'; visited = $true }
    @{ name = 'claudia_vertical'; sample = 'claudia'; dir = 'claudia_vertical'; visited = $true }
    @{ name = 'claudia-tategaki'; sample = 'claudia'; dir = 'claudia'; visited = $true; tategaki = $true }
    @{ name = 'areka-balloon'; sample = 'areka-balloon'; dir = 'areka-balloon'; visited = $false }
)
if ($Only) {
    $names = $Only -split ','
    $unknown = @($names | Where-Object { $_ -notin $cases.name })
    if ($unknown) { Write-Host "unknown name: $unknown"; exit 2 }
    $cases = @($cases | Where-Object { $_.name -in $names })
}

$SAME1, $OTHER, $SAME2 = 'おなじ行き先', 'べつの行き先', 'おなじ行き先'
function Get-Talk([string]$First = $SAME1, [string]$Middle = $OTHER, [string]$Last = $SAME2) {
    '\0\s[0]\_qふつうの文字\n\_a[page1]' + $First + '\_a（１）\n\_a[page2]' + $Middle + '\_a\n\_a[page1]' + $Last + '\_a（２）\_q\e'
}
$BLANK = '　' * 6

$quietLua = @'
local REG = require("pasta.shiori.event.register")
REG.OnBoot = function(act) return [==[\0\s[0]\e]==] end
REG.OnFirstBoot = REG.OnBoot
REG.OnGhostChanged = REG.OnBoot
for _, id in ipairs({ "OnMinuteChange", "OnHourTimeSignal", "OnMouseMove", "OnSurfaceChange", "OnSurfaceRestore",
    "OnBalloonTimeout", "OnBalloonClose", "OnBalloonChange" }) do
    REG[id] = function(act) return nil end
end
return REG
'@

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.ComponentModel.Primitives, System.Drawing.Primitives, System.Drawing.Common, System.Collections, System.Linq @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Linq; using System.Runtime.InteropServices; using System.Text; using System.Windows.Forms;
public class Acs62Plate : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x08000000 | 0x80; return p; } }
}
public static class Acs62 {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  // 題名が title の見えている窓（最小化の位置を除く）のうち、面積が一番小さいもの＝バルーン。
  public static IntPtr Balloon(uint pid, string title) {
    IntPtr best = IntPtr.Zero; long area = long.MaxValue;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      var t = new StringBuilder(256); GetWindowTextW(h, t, 256); RECT r; GetWindowRect(h, out r);
      long a = (long)(r.R - r.L) * (r.B - r.T);
      if (t.ToString() == title && r.L > -30000 && a > 0 && a < area) { best = h; area = a; } return true; }, IntPtr.Zero);
    return best;
  }
  public static int[] Pixels(Bitmap b) {
    var d = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
    try { var a = new int[b.Width * b.Height]; Marshal.Copy(d.Scan0, a, 0, a.Length); for (int i = 0; i < a.Length; i++) a[i] &= 0xFFFFFF; return a; } finally { b.UnlockBits(d); }
  }
  // 2 枚の違う画素の外接矩形（左・上・右・下。右と下は含まない）。違いが無ければ null。
  public static int[] DiffBox(int[] a, int[] b, int w) {
    int l = int.MaxValue, t = int.MaxValue, r = -1, m = -1;
    for (int i = 0; i < a.Length; i++) if (a[i] != b[i]) { int x = i % w, y = i / w; l = Math.Min(l, x); t = Math.Min(t, y); r = Math.Max(r, x); m = Math.Max(m, y); }
    return r < 0 ? null : new[] { l, t, r + 1, m + 1 };
  }
  public static int DiffCount(int[] a, int[] b, int w, int[] box) {
    int n = 0; for (int y = box[1]; y < box[3]; y++) for (int x = box[0]; x < box[2]; x++) if (a[y * w + x] != b[y * w + x]) n++; return n;
  }
  // 矩形の中で、字の無い絵と違う画素のうち、一番多い色（字の芯の色）。
  public static string InkColor(int[] a, int[] blank, int w, int[] box) {
    var n = new Dictionary<int, int>();
    for (int y = box[1]; y < box[3]; y++) for (int x = box[0]; x < box[2]; x++) { int i = y * w + x; if (a[i] != blank[i]) { int c; n.TryGetValue(a[i], out c); n[a[i]] = c + 1; } }
    if (n.Count == 0) return "none";
    int v = n.OrderByDescending(p => p.Value).First().Key; return (v >> 16) + "," + ((v >> 8) & 255) + "," + (v & 255);
  }
}
'@

function New-Root($case) {
    $root = Join-Path $base $case.name
    if (Test-Path $root) { Remove-Item -Recurse -Force $root }
    $null = New-Item -ItemType Directory -Force $root, "$root\profile", "$root\tmp", "$root\out", "$root\balloon"
    Copy-Item -Recurse "$samples\emo2\*" $root
    Copy-Item (Join-Path $wt 'target\debug\areka.exe') "$root\areka.exe"
    Copy-Item (Join-Path $wt 'target\i686-pc-windows-msvc\debug\areka-shiori-host.exe') "$root\areka-shiori-host.x86.exe"
    $ghost = "$root\ghost\emo2"
    [IO.File]::WriteAllText("$ghost\ghost\master\scripts\pasta\shiori\event\boot.lua", $quietLua, $utf8)
    foreach ($f in 'dispatch.pasta', 'hour.pasta') { Remove-Item "$ghost\ghost\master\dic\$f" }

    $found = @(Get-ChildItem -Recurse -Directory -Filter $case.dir "$samples\$($case.sample)" | Where-Object { (Test-Path "$_\balloons0.png") })
    if ($found.Count -ne 1) { throw "$($found.Count) balloon folders named $($case.dir)" }
    $balloon = "$root\balloon\$($case.name)"
    Copy-Item -Recurse $found[0].FullName $balloon
    if ($case['tategaki']) {
        $lines = @(Get-Content -Encoding utf8 "$balloon\descript.txt" | Where-Object { $_ -notmatch '^wordwrappoint\.y,' })
        [IO.File]::WriteAllLines("$balloon\descript.txt", [string[]]($lines + 'writing_mode,vertical_rl' + 'wordwrappoint.y,-26'), $utf8)
    }
    @{ root = $root; ghost = $ghost; balloon = $balloon }
}

function Invoke-Tool([string]$name, [hashtable]$arguments) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = $name; arguments = $arguments } } | ConvertTo-Json -Depth 6 -Compress
    $r = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$Port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -Body $utf8.GetBytes($body) -TimeoutSec 20
    if ($r.PSObject.Properties['error']) { throw "$name refused: $($r.error.message)" }
    $r.result
}

function Send-Talk([string]$script) {
    if ((Invoke-Tool 'sakurascript' @{ script = $script }).PSObject.Properties['isError']?.Value) { throw 'sakurascript failed' }
}

# Returns the exit code; prints nothing when it is 0.
function Invoke-Mouse([string[]]$words) {
    $line = & pwsh -NoProfile -File $mouse @words
    if ($LASTEXITCODE -ne 0) { Write-Host "  mouse: $line" }
    $LASTEXITCODE
}

function Read-Screen($r) {
    $bmp = [Drawing.Bitmap]::new($r.R - $r.L, $r.B - $r.T)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size); $g.Dispose()
    $bmp
}

# 0.3 秒おきに撮り、続けて 3 枚が同じになったら返す。
function Read-Settled($r, [string]$out) {
    $clock = [Diagnostics.Stopwatch]::StartNew(); $last = $null; $same = 0
    while ($true) {
        [Windows.Forms.Application]::DoEvents()
        $bmp = Read-Screen $r; $now = [Acs62]::Pixels($bmp)
        $same = if ($null -ne $last -and $null -eq [Acs62]::DiffBox($last, $now, $bmp.Width)) { $same + 1 } else { 0 }
        $last = $now
        $late = $clock.Elapsed.TotalSeconds -gt 8
        if ($same -ge 2 -or $late) {
            if ($late) { Write-Host '  note: the picture kept changing for 8 s' }
            if ($out) { $bmp.Save($out, [Drawing.Imaging.ImageFormat]::Png) }
            $bmp.Dispose()
            return , $now
        }
        $bmp.Dispose()
        Start-Sleep -Milliseconds 300
    }
}

# $s: look・hover・press・away・again と blank1・blank2・blank3 の画素。3 つのアンカーの矩形を返す。
function Get-Boxes([hashtable]$s, [int]$w) {
    foreach ($k in 'blank1', 'blank2', 'blank3') {
        $box = [Acs62]::DiffBox($s.look, $s[$k], $w)
        if ($null -eq $box) { throw "no difference from $k" }
        # 縦書きの線は、空白にしても残るので字の矩形に入らない。拡大率 200% で字の 3 画素左に付く。
        $box[0] = [math]::Max(0, $box[0] - 3)
        , $box
    }
}

# Returns the reasons why the pictures are not as wanted.
function Test-States([hashtable]$s, [int]$w, $boxes, [bool]$visited) {
    $n = { param($a, $b, $i) [Acs62]::DiffCount($s[$a], $s[$b], $w, $boxes[$i]) }
    foreach ($row in @(
            , @('hover changes the pointed anchor', 'look', 'hover', 0, $true)
            , @('hover keeps the other destination', 'look', 'hover', 1, $false)
            , @('hover keeps the second same destination', 'look', 'hover', 2, $false)
            , @('press changes the second same destination', 'look', 'press', 2, $visited)
            , @('press keeps the pointed anchor selected', 'hover', 'press', 0, $false)
            , @('after leaving, the pressed anchor is visited', 'look', 'away', 0, $visited)
            , @('after leaving, the pressed anchor is not selected', 'hover', 'away', 0, $true)
            , @('after leaving, the other destination is unchanged', 'look', 'away', 1, $false)
            , @('shown again, the first is still visited', 'away', 'again', 0, $false)
            , @('shown again, the second is still visited', 'away', 'again', 2, $false)
            , @('shown again, the other destination is unchanged', 'look', 'again', 1, $false)
        )) {
        $what, $a, $b, $i, $want = $row
        $count = & $n $a $b $i
        Write-Host ("  {0,-52} {1,6} px" -f $what, $count)
        if (($count -gt 0) -ne $want) { "$what ($count px)" }
    }
}

function Test-Comparison {
    $w = 30
    $paint = { param($first, $middle, $last) $a = [int[]]::new($w * 30)
        foreach ($p in @(3, $first), @(12, $middle), @(21, $last)) { foreach ($y in 0..4) { foreach ($x in 5..14) { $a[($p[0] + $y) * $w + $x] = $p[1] } } }
        , $a }
    $s = @{ look = (& $paint 1 1 1); hover = (& $paint 2 1 1); press = (& $paint 2 1 3); away = (& $paint 3 1 3); again = (& $paint 3 1 3)
        blank1 = (& $paint 0 1 1); blank2 = (& $paint 1 0 1); blank3 = (& $paint 1 1 0) }
    $boxes = @(Get-Boxes $s $w)
    if (($boxes | ForEach-Object { $_ -join ',' }) -join ' ' -ne '2,3,15,8 2,12,15,17 2,21,15,26') { throw 'boxes are wrong' }
    if (@(Test-States $s $w $boxes $true 6>$null).Count -ne 0) { throw 'good pictures were refused' }
    if (@(Test-States $s $w $boxes $false 6>$null).Count -ne 2) { throw 'a visited look was not noticed' }
    # 縦書きの形。選択中で替わるのは、字の矩形のすぐ左に付く線だけ。
    $s.hover = $s.look.Clone(); foreach ($y in 3..7) { $s.hover[$y * $w + 2] = 2 }
    $s.press = $s.hover.Clone(); foreach ($i in 0..($s.away.Length - 1)) { if ($i -ge 20 * $w) { $s.press[$i] = $s.away[$i] } }
    if (@(Test-States $s $w $boxes $true 6>$null).Count -ne 0) { throw 'a line beside the letters was not noticed' }
    $s.press = $s.hover
    if (@(Test-States $s $w $boxes $true 6>$null).Count -ne 1) { throw 'a late second anchor was not noticed' }
    if ([Acs62]::InkColor($s.look, $s.blank1, $w, $boxes[0]) -ne '0,0,1') { throw 'the ink color is wrong' }
}

function Invoke-Watch($p, $r, $case, [string]$out) {
    $w = $r.R - $r.L
    $s = @{}
    # 指す先が決まる前に動かすので、置けた所が窓の外ならどこでもよい。
    $rest = $null
    foreach ($at in @(($r.L - 60), ($r.T + 40)), @(($r.L + 40), ($r.T - 60)), @(($r.R + 60), ($r.T + 40)), @(($r.L + 40), ($r.B + 60))) {
        if ((Invoke-Mouse @('-Action', 'move', '-X', "$($at[0])", '-Y', "$($at[1])")) -eq 0) { $rest = $at; break }
    }
    if ($null -eq $rest) { throw 'no place to rest the pointer' }

    foreach ($k in @('blank1', $BLANK, $OTHER, $SAME2), @('blank2', $SAME1, $BLANK, $SAME2), @('blank3', $SAME1, $OTHER, $BLANK)) {
        Send-Talk (Get-Talk $k[1] $k[2] $k[3]); Start-Sleep -Milliseconds 700
        $s[$k[0]] = Read-Settled $r "$out\$($k[0]).png"
    }
    Send-Talk (Get-Talk); Start-Sleep -Milliseconds 700
    $s.look = Read-Settled $r "$out\1-look.png"
    $boxes = @(Get-Boxes $s $w)
    Write-Host "  anchors at $(($boxes | ForEach-Object { $_ -join ',' }) -join ' / ')"
    $x = $r.L + [int](($boxes[0][0] + $boxes[0][2]) / 2); $y = $r.T + [int](($boxes[0][1] + $boxes[0][3]) / 2)

    if (Invoke-Mouse @('-Action', 'move', '-X', "$x", '-Y', "$y")) { throw 'could not point' }
    Start-Sleep -Milliseconds 300
    $s.hover = Read-Settled $r "$out\2-hover.png"
    if (Invoke-Mouse @('-Action', 'click', '-X', "$x", '-Y', "$y", '-TargetPid', "$($p.Id)")) { throw 'could not press' }
    $s.press = Read-Settled $r "$out\3-press.png"
    if (Invoke-Mouse @('-Action', 'move', '-X', "$($rest[0])", '-Y', "$($rest[1])")) { throw 'could not leave' }
    Start-Sleep -Milliseconds 300
    $s.away = Read-Settled $r "$out\4-away.png"
    Send-Talk '\0\s[0]\c\e'; Start-Sleep -Milliseconds 300
    Send-Talk (Get-Talk); Start-Sleep -Milliseconds 700
    $s.again = Read-Settled $r "$out\5-again.png"

    $answers = (Invoke-Tool 'wait_user_response' @{ kinds = @('anchor'); wait_ms = 0 }).content[0].text
    Write-Host "  answers: $(Show-Ascii (($answers -split "`n") -join ' | ') 0)"
    Write-Host ("  ink colors: not selected {0} / hovered {1} / visited {2}" -f `
            [Acs62]::InkColor($s.look, $s.blank1, $w, $boxes[0]), [Acs62]::InkColor($s.hover, $s.blank1, $w, $boxes[0]), [Acs62]::InkColor($s.away, $s.blank1, $w, $boxes[0]))
    $bad = @(Test-States $s $w $boxes $case.visited)
    if ($answers -notmatch 'page1') { $bad += 'the press was not recorded as an anchor answer' }
    if ($bad) { throw ($bad -join '; ') }
}

function Invoke-Case($case) {
    $at = New-Root $case
    $root = $at.root
    if (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue) { throw "port $Port is in use" }
    $si = [Diagnostics.ProcessStartInfo]::new("$root\areka.exe")
    $si.WorkingDirectory = $root; $si.UseShellExecute = $false; $si.CreateNoWindow = $true
    $si.RedirectStandardOutput = $true; $si.RedirectStandardError = $true
    $si.StandardOutputEncoding = $utf8; $si.StandardErrorEncoding = $utf8
    $si.ArgumentList.Add($at.ghost); $si.ArgumentList.Add($at.balloon)
    foreach ($k in @($si.Environment.Keys | Where-Object { $_ -like 'AREKA_*' -or $_ -like 'WINTF_*' })) { $null = $si.Environment.Remove($k) }
    foreach ($e in @{
            AREKA_ROOT = $root; AREKA_PROFILE_DIR = "$root\profile"; TEMP = "$root\tmp"; TMP = "$root\tmp"
            AREKA_MCP_PORT = "$Port"; AREKA_NO_ALERT = '1'; AREKA_REACTOR_RUNTIME = 'absent'; PASTA_DEBUG = '0'
            AREKA_APP_SMOKE_EXIT_MS = ($Manual ? '1800000' : '90000'); AREKA_BALLOON_TIMEOUT_MS = ($Manual ? '1700000' : '80000')
            NO_COLOR = '1'; RUST_LOG = 'info'
        }.GetEnumerator()) { $si.Environment[$e.Key] = $e.Value }
    $p = [Diagnostics.Process]::Start($si)
    $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
    $plate = $null; $killed = $false
    try {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($true) {
            if ($p.HasExited) { throw "areka exited early: $($p.ExitCode)" }
            if ($clock.Elapsed.TotalSeconds -gt 30) { throw 'areka did not get ready in 30 s' }
            try { if (-not (Invoke-Tool 'dump_surface' @{ scope = 0 }).PSObject.Properties['isError']?.Value) { break } } catch { }
            Start-Sleep -Milliseconds 500
        }
        Start-Sleep 1
        Send-Talk (Get-Talk)
        if ($Manual) {
            Write-Host "$($case.name): shown. Enter = show again, q + Enter = quit"
            while (-not $p.HasExited -and (Read-Host) -ne 'q') { Send-Talk '\0\s[0]\c\e'; Start-Sleep -Milliseconds 300; Send-Talk (Get-Talk) }
            return
        }
        Start-Sleep 2
        $h = [Acs62]::Balloon([uint32]$p.Id, 'むらさき')
        if ($h -eq [IntPtr]::Zero) { throw 'balloon window not found' }
        $r = [Acs62+RECT]::new(); $null = [Acs62]::GetWindowRect($h, [ref]$r)
        Write-Host "$($case.name): balloon $($r.L),$($r.T) $($r.R - $r.L)x$($r.B - $r.T)"
        $plate = [Acs62Plate]::new()
        $plate.FormBorderStyle = 'None'; $plate.ShowInTaskbar = $false; $plate.StartPosition = 'Manual'
        $plate.BackColor = [Drawing.Color]::FromArgb(96, 128, 160)
        $plate.Show()
        $null = [Acs62]::SetWindowPos($plate.Handle, $h, $r.L, $r.T, $r.R - $r.L, $r.B - $r.T, 0x10)
        Invoke-Watch $p $r $case "$root\out"
    }
    finally {
        if ($plate) { $plate.Close(); $plate.Dispose() }
        if (-not $p.HasExited) { try { Send-Talk '\-' } catch { } }
        $killed = -not $p.WaitForExit(20000)
        if ($killed) { $p.Kill($true); $p.WaitForExit() }
        [IO.File]::WriteAllText("$root\out\stdout.log", $out.Result, $utf8)
        [IO.File]::WriteAllText("$root\out\stderr.log", $err.Result, $utf8)
        Write-Host "$($case.name): exit=$($p.ExitCode) killed=$killed"
    }
    if ($killed -or $p.ExitCode -ne 0) { throw 'areka did not end cleanly' }
}

$null = [Acs62]::SetThreadDpiAwarenessContext([IntPtr](-4))
$failed = 0
if ($DryRun) { Test-Comparison; Write-Host 'comparison: ok' }
foreach ($case in $cases) {
    try {
        if ($DryRun) { $null = New-Root $case; Write-Host "$($case.name): staged" } else { Invoke-Case $case }
    }
    catch { $failed++; Write-Host "$($case.name): FAIL $(Show-Ascii $_.Exception.Message 0)" }
}
Write-Host "done failed=$failed"
exit [int]($failed -gt 0)
