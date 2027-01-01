#requires -Version 7
<#
look・many-surfaces・shared-breath を本物の areka（release）に順に出し、警告が無いことと動くことを見る。約 1 分。
窓を出すので、排他テストの机を持ち、帯を付けて走らせる（README の手順）。
検体 emo2 の写しの shell\master を検体のシェルに、辞書を「台本を 1 つ流すだけ」の物に替える。
根・記憶の置き場・一時の置き場・記録・画面の写しは target\kf-load-check\ の下で、利用者の物には触れない。
#>
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..')).Path
$exe = Join-Path $repo 'target\release\areka.exe'
$hostSrc = Join-Path $repo 'target\i686-pc-windows-msvc\release\areka-shiori-host.exe'
Copy-Item $hostSrc (Join-Path $repo 'target\release\areka-shiori-host.x86.exe') -Force
$emo2 = ((& (Join-Path $repo 'target\debug\nar-sample-path.exe') emo2) -match '^folder=') -replace '^folder='
$out = Join-Path $repo 'target\kf-load-check'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class KfWin {
    public struct Rect { public int L, T, R, B; }
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    public static List<Rect> Of(int pid) {
        var list = new List<Rect>();
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            Rect r;
            if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && r.R - r.L > 50 && r.B - r.T > 50) list.Add(r);
            return true;
        }, IntPtr.Zero);
        return list;
    }
}
'@
[void][KfWin]::SetProcessDpiAwarenessContext([IntPtr]-4)

function Get-Shot($rect) {
    $bmp = [System.Drawing.Bitmap]::new($rect.R - $rect.L, $rect.B - $rect.T)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.L, $rect.T, 0, 0, $bmp.Size)
    $g.Dispose()
    $bmp
}

# 窓を 0.4 秒あけて 2 枚写し、違う画素（4 px おき）の数を返す。
function Measure-Move($process, $name) {
    $rects = [KfWin]::Of($process.Id)
    if ($rects.Count -eq 0) { return 0 }
    $changed = 0
    $i = 0
    foreach ($r in $rects) {
        $a = Get-Shot $r
        Start-Sleep -Milliseconds 400
        $b = Get-Shot $r
        $a.Save((Join-Path $out "$name-$i-a.png"))
        $b.Save((Join-Path $out "$name-$i-b.png"))
        for ($y = 0; $y -lt $a.Height; $y += 4) {
            for ($x = 0; $x -lt $a.Width; $x += 4) {
                if ($a.GetPixel($x, $y) -ne $b.GetPixel($x, $y)) { $changed++ }
            }
        }
        $a.Dispose(); $b.Dispose(); $i++
    }
    $changed
}

# shots は、ゴースト窓が出てから写しを撮るまでの秒。
$runs = @(
    @{ name = 'look'; script = '\s[0]\_w[5000]\s[1]\_w[4000]\s[2]\_w[20000]'; exit = 24000; shots = @(2.0, 9.5) }
    @{ name = 'many-surfaces'; script = '\s[0]\_w[3000]\s[500]\_w[3000]\s[999]\_w[20000]'; exit = 13000; shots = @(2.0) }
    @{ name = 'shared-breath'; script = '\s[0]\_w[3000]\s[500]\_w[3000]\s[999]\_w[20000]'; exit = 13000; shots = @(2.0) }
)
$failed = @()
foreach ($run in $runs) {
    $name = $run.name
    $dir = Join-Path $out $name
    $ghost = Join-Path $dir 'root\ghost\emo2'
    New-Item -ItemType Directory -Force (Split-Path $ghost), (Join-Path $dir 'profile'), (Join-Path $dir 'temp') | Out-Null
    Copy-Item $emo2 $ghost -Recurse
    Remove-Item (Join-Path $ghost 'shell\*') -Recurse -Force
    Copy-Item (Join-Path $PSScriptRoot "shells\$name") (Join-Path $ghost 'shell\master') -Recurse
    Remove-Item (Join-Path $ghost 'ghost\master\dic\*') -Recurse -Force
    Remove-Item (Join-Path $ghost 'ghost\master\profile') -Recurse -Force -ErrorAction SilentlyContinue
    $talk = "　むらさき：$($run.script)"
    Set-Content (Join-Path $ghost 'ghost\master\dic\boot.pasta') -Encoding utf8NoBOM -Value @('＊OnFirstBoot', $talk, '', '＊OnBoot', $talk)

    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
    $vars = @{
        AREKA_ROOT = Join-Path $dir 'root'; AREKA_PROFILE_DIR = Join-Path $dir 'profile'
        AREKA_MCP_PORT = "$port"; AREKA_NO_ALERT = '1'; AREKA_APP_SMOKE_EXIT_MS = "$($run.exit)"
        AREKA_REACTOR_RUNTIME = 'absent'; AREKA_USER_ROOT = $null
        RUST_LOG = 'info'; NO_COLOR = '1'; PASTA_DEBUG = '0'
        TEMP = Join-Path $dir 'temp'; TMP = Join-Path $dir 'temp'
    }
    $log = Join-Path $dir 'stdout.log'
    $err = Join-Path $dir 'stderr.log'
    $p = Start-Process $exe -ArgumentList "`"$ghost`"", "`"$(Join-Path $ghost 'balloon\emo2-kakukaku')`"" -Environment $vars -RedirectStandardOutput $log -RedirectStandardError $err -PassThru -NoNewWindow
    $null = $p.Handle

    $opened = $null
    $limit = (Get-Date).AddSeconds(15)
    while (-not $p.HasExited -and (Get-Date) -lt $limit) {
        if ((Test-Path $log) -and (Select-String -Path $log -Pattern '本物のゴースト窓を開きました' -Quiet)) { $opened = Get-Date; break }
        Start-Sleep -Milliseconds 100
    }
    $moves = @()
    if ($opened) {
        $n = 0
        foreach ($at in $run.shots) {
            $wait = ($opened.AddSeconds($at) - (Get-Date)).TotalMilliseconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            $moves += Measure-Move $p "$name\shot$n"
            $n++
        }
    }
    if (-not $p.WaitForExit($run.exit + 15000)) { $p.Kill(); $p.WaitForExit() }

    $bad = @(Select-String -Path $log, $err -Pattern ' (WARN|ERROR) |panicked' | ForEach-Object { $_.Line })
    Set-Content (Join-Path $dir 'warn.log') -Value $bad -Encoding utf8
    $motion = @($bad | Where-Object { $_ -match 'shell_target|keyframe|の動き|surface' })
    $why = @()
    if (-not $opened) { $why += 'no ghost window' }
    if ($p.ExitCode -ne 0) { $why += "exit $($p.ExitCode)" }
    if ($motion.Count) { $why += "$($motion.Count) shell/motion warnings" }
    if ($moves -contains 0) { $why += 'did not move' }
    Write-Output "$name : $(if ($why) { 'FAIL ' + ($why -join ', ') } else { 'ok' }) | changed pixels=$($moves -join ',') | WARN/ERROR lines=$($bad.Count)"
    $bad | Select-Object -First 15
    if ($why) { $failed += $name }
}
Write-Output "logs and screenshots: $out"
if ($failed) { Write-Output "FAILED: $($failed -join ', ')"; exit 1 }
exit 0
