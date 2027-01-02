#requires -Version 7
<#
本物の areka（release）を、検体 emo2 の写しで起こす共通の部分。load-check.ps1・measure.ps1・compare.ps1 が点（.）で読み込む。
写しの shell\master を検体のシェルに、辞書を「起動で台本を 1 つ流すだけ」の物に替えるので、その後は何も話さない。
根・記憶の置き場・一時の置き場・記録は渡されたフォルダの下で、利用者の物には触れない。
#>
$arekaRepo = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..\..\..')).Path
$arekaExe = Join-Path $arekaRepo 'target\release\areka.exe'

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

# 起こす前に 1 度だけ。写しの元のフォルダを返す。
function Initialize-Areka {
    Copy-Item (Join-Path $arekaRepo 'target\i686-pc-windows-msvc\release\areka-shiori-host.exe') (Join-Path $arekaRepo 'target\release\areka-shiori-host.x86.exe') -Force
    ((& (Join-Path $arekaRepo 'target\debug\nar-sample-path.exe') emo2) -match '^folder=') -replace '^folder='
}

# $Dir の下に、検体のシェル $Shell と台本 $Script を持つゴーストを置く。
function New-ArekaGhost([string]$Emo2, [string]$Dir, [string]$Shell, [string]$Script) {
    $ghost = Join-Path $Dir 'root\ghost\emo2'
    New-Item -ItemType Directory -Force (Split-Path $ghost), (Join-Path $Dir 'profile'), (Join-Path $Dir 'temp') | Out-Null
    Copy-Item $Emo2 $ghost -Recurse
    Remove-Item (Join-Path $ghost 'shell\*') -Recurse -Force
    Copy-Item (Join-Path $PSScriptRoot "shells\$Shell") (Join-Path $ghost 'shell\master') -Recurse
    Remove-Item (Join-Path $ghost 'ghost\master\dic\*') -Recurse -Force
    Remove-Item (Join-Path $ghost 'ghost\master\profile') -Recurse -Force -ErrorAction SilentlyContinue
    $talk = "　むらさき：$Script"
    Set-Content (Join-Path $ghost 'ghost\master\dic\boot.pasta') -Encoding utf8NoBOM -Value @('＊OnFirstBoot', $talk, '', '＊OnBoot', $talk)
}

# $ExitMs ミリ秒後に自分で終わる areka を起こす。$Extra は足すか替える環境変数（$null は「渡さない」）。
function Start-Areka([string]$Dir, [int]$ExitMs, [hashtable]$Extra = @{}) {
    $ghost = Join-Path $Dir 'root\ghost\emo2'
    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
    $vars = @{
        AREKA_ROOT = Join-Path $Dir 'root'; AREKA_PROFILE_DIR = Join-Path $Dir 'profile'
        AREKA_MCP_PORT = "$port"; AREKA_NO_ALERT = '1'; AREKA_APP_SMOKE_EXIT_MS = "$ExitMs"
        AREKA_REACTOR_RUNTIME = 'absent'; AREKA_USER_ROOT = $null
        AREKA_TICK_GATE = $null; AREKA_KEYFRAME_DRAW_EVERY_CHANGE = $null
        RUST_LOG = 'info'; NO_COLOR = '1'; PASTA_DEBUG = '0'
        TEMP = Join-Path $Dir 'temp'; TMP = Join-Path $Dir 'temp'
    }
    foreach ($key in $Extra.Keys) { $vars[$key] = $Extra[$key] }
    $p = Start-Process $arekaExe -ArgumentList "`"$ghost`"", "`"$(Join-Path $ghost 'balloon\emo2-kakukaku')`"" -Environment $vars -RedirectStandardOutput (Join-Path $Dir 'stdout.log') -RedirectStandardError (Join-Path $Dir 'stderr.log') -PassThru -NoNewWindow
    $null = $p.Handle
    $p
}

# ゴースト窓が開くまで待つ。開いた時刻を返し、開かなければ何も返さない。
function Wait-ArekaWindow([Diagnostics.Process]$Process, [string]$Dir) {
    $log = Join-Path $Dir 'stdout.log'
    $limit = (Get-Date).AddSeconds(15)
    while (-not $Process.HasExited -and (Get-Date) -lt $limit) {
        if ((Test-Path $log) -and (Select-String -LiteralPath $log -Pattern '本物のゴースト窓を開きました' -Quiet)) { return (Get-Date) }
        Start-Sleep -Milliseconds 100
    }
}

# WARN・ERROR の行。シェルと動きの行だけは $motionWarning で絞る。
function Get-ArekaWarning([string]$Dir) {
    @(Select-String -LiteralPath (Join-Path $Dir 'stdout.log'), (Join-Path $Dir 'stderr.log') -Pattern ' (WARN|ERROR) |panicked' | ForEach-Object { $_.Line })
}
$motionWarning = 'shell_target|keyframe|の動き|surface'
