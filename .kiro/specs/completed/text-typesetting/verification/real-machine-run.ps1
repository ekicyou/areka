<#
.SYNOPSIS
  縦書きのバルーンの禁則とぶら下げを実機で見る。areka を 1 つずつ起こし、同じ台詞を出して、書き出しと画面を撮る。

.DESCRIPTION
  前もって areka-new.exe（見る版）と areka-base.exe（変更前の版）を target\tt63\bin に置き、
  areka-shiori-host の i686 版を建てておく（手順は real-machine.md）。
  マウスとキーボードには触れない。台詞は areka の MCP の sakurascript で送り、書き出しは dump_balloon で得る。
  画面は、バルーンの窓のすぐ後ろに単色の窓を敷き、バルーンの窓の矩形だけを写す。
  根・記憶・一時フォルダ・撮った物は target\tt63\<走りの名前> に置く。止めるのは自分で起こした areka だけ。
  端末へは ASCII だけを出す。終了コードは、全部の走りで撮れて areka が 0 で終わったときだけ 0。
#>
#Requires -Version 7
param(
    [string]$Only,   # コンマ区切りの走りの名前
    [int]$Port = 47391
)
$ErrorActionPreference = 'Stop'
$wt = (Resolve-Path (git -C $PSScriptRoot rev-parse --show-toplevel)).Path
$base = Join-Path $wt 'target\tt63'
$utf8 = [Text.UTF8Encoding]::new($false)
$talk = (Get-Content -Raw -Encoding utf8 (Join-Path $PSScriptRoot 'talk.txt')).Trim()

# 版・定義。plain は keys から 2 つのキーの行だけを抜いた定義、bundled は検体の同梱のまま（横書き）。
$runs = @(
    @{ name = 'new-keys'; exe = 'new'; balloon = 'keys' }
    @{ name = 'new-plain'; exe = 'new'; balloon = 'plain' }
    @{ name = 'base-plain'; exe = 'base'; balloon = 'plain' }
    @{ name = 'base-keys'; exe = 'base'; balloon = 'keys' }
    @{ name = 'new-bundled'; exe = 'new'; balloon = 'bundled' }
    @{ name = 'base-bundled'; exe = 'base'; balloon = 'bundled' }
)
if ($Only) { $runs = @($runs | Where-Object { $_.name -in ($Only -split ',') }) }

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
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.ComponentModel.Primitives, System.Drawing.Primitives @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Windows.Forms;
public class Tt63Plate : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x08000000 | 0x80; return p; } }
}
public static class Tt63 {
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
}
'@
$null = [Tt63]::SetThreadDpiAwarenessContext([IntPtr](-4))

function Invoke-Tool([string]$name, [hashtable]$arguments) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = 'tools/call'; params = @{ name = $name; arguments = $arguments } } | ConvertTo-Json -Depth 6 -Compress
    $r = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$Port/api/mcp/v1" -ContentType 'application/json; charset=utf-8' `
        -Headers @{ Accept = 'application/json, text/event-stream' } -Body $utf8.GetBytes($body) -TimeoutSec 20
    if ($r.PSObject.Properties['error']) { throw "$name refused: $($r.error.message)" }
    $r.result
}

function Invoke-Run($run) {
    $root = Join-Path $base $run.name
    if (Test-Path $root) { Remove-Item -Recurse -Force $root }
    $null = New-Item -ItemType Directory -Force $root, "$root\profile", "$root\tmp", "$root\out"
    Copy-Item -Recurse (Join-Path $wt 'target\nar-samples\manual\emo2\*') $root
    Copy-Item (Join-Path $base "bin\areka-$($run.exe).exe") "$root\areka.exe"
    Copy-Item (Join-Path $wt 'target\i686-pc-windows-msvc\debug\areka-shiori-host.exe') "$root\areka-shiori-host.x86.exe"
    $ghost = "$root\ghost\emo2"; $balloon = "$ghost\balloon\emo2-kakukaku"
    [IO.File]::WriteAllText("$ghost\ghost\master\scripts\pasta\shiori\event\boot.lua", $quietLua, $utf8)
    foreach ($f in 'dispatch.pasta', 'hour.pasta') { Remove-Item "$ghost\ghost\master\dic\$f" }
    if ($run.balloon -ne 'bundled') {
        Copy-Item "$PSScriptRoot\balloon-vertical\*" $balloon -Force
        if ($run.balloon -eq 'plain') {
            $kept = @(Get-Content -Encoding utf8 "$balloon\descript.txt" | Where-Object { $_ -notmatch '^(line_break|hanging_punctuation),' })
            [IO.File]::WriteAllLines("$balloon\descript.txt", $kept, $utf8)
        }
    }

    if (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue) { throw "port $Port is in use" }
    $si = [Diagnostics.ProcessStartInfo]::new("$root\areka.exe")
    $si.WorkingDirectory = $root; $si.UseShellExecute = $false; $si.CreateNoWindow = $true
    $si.RedirectStandardOutput = $true; $si.RedirectStandardError = $true
    $si.StandardOutputEncoding = $utf8; $si.StandardErrorEncoding = $utf8
    $si.ArgumentList.Add($ghost); $si.ArgumentList.Add($balloon)
    foreach ($k in @($si.Environment.Keys | Where-Object { $_ -like 'AREKA_*' -or $_ -like 'WINTF_*' })) { $null = $si.Environment.Remove($k) }
    foreach ($e in @{
            AREKA_ROOT = $root; AREKA_PROFILE_DIR = "$root\profile"; TEMP = "$root\tmp"; TMP = "$root\tmp"
            AREKA_MCP_PORT = "$Port"; AREKA_NO_ALERT = '1'; AREKA_REACTOR_RUNTIME = 'absent'; PASTA_DEBUG = '0'
            AREKA_APP_SMOKE_EXIT_MS = '60000'; AREKA_BALLOON_TIMEOUT_MS = '50000'; NO_COLOR = '1'; RUST_LOG = 'info'
        }.GetEnumerator()) { $si.Environment[$e.Key] = $e.Value }
    $p = [Diagnostics.Process]::Start($si)
    $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
    $plate = $null
    try {
        # 起動の台本が済み、キャラクターの絵が撮れるようになるまで待つ。
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($true) {
            if ($p.HasExited) { throw "areka exited early: $($p.ExitCode)" }
            if ($clock.Elapsed.TotalSeconds -gt 30) { throw 'areka did not get ready in 30 s' }
            try { if (-not (Invoke-Tool 'dump_surface' @{ scope = 0 }).isError) { break } } catch { }
            Start-Sleep -Milliseconds 500
        }
        Start-Sleep 1
        $sent = Invoke-Tool 'sakurascript' @{ script = $talk }
        if ($sent.isError) { throw 'sakurascript failed' }
        # 字が出そろうまで＝書き出しが 3 回続けて同じになるまで待つ。
        Start-Sleep 3
        $last = ''; $same = 0; $clock.Restart()
        while ($same -lt 2) {
            if ($clock.Elapsed.TotalSeconds -gt 20) { throw 'the balloon did not settle in 20 s' }
            Start-Sleep 1
            $dump = (Invoke-Tool 'dump_balloon' @{ scope = 0 }).content | Where-Object { $_.type -eq 'image' } | Select-Object -First 1
            if ($dump -and $dump.data -eq $last) { $same++ } else { $same = 0 }
            $last = if ($dump) { $dump.data } else { '' }
            if (-not $last) { $same = 0 }
        }
        [IO.File]::WriteAllBytes("$root\out\dump.png", [Convert]::FromBase64String($last))

        $h = [Tt63]::Balloon([uint32]$p.Id, 'むらさき')
        if ($h -eq [IntPtr]::Zero) { throw 'balloon window not found' }
        $r = [Tt63+RECT]::new(); $null = [Tt63]::GetWindowRect($h, [ref]$r)
        $w = $r.R - $r.L; $ht = $r.B - $r.T
        $plate = [Tt63Plate]::new()
        $plate.FormBorderStyle = 'None'; $plate.ShowInTaskbar = $false; $plate.StartPosition = 'Manual'
        $plate.BackColor = [Drawing.Color]::FromArgb(96, 128, 160)
        $plate.Show()
        $null = [Tt63]::SetWindowPos($plate.Handle, $h, $r.L, $r.T, $w, $ht, 0x10)
        for ($i = 0; $i -lt 10; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
        $bmp = [Drawing.Bitmap]::new($w, $ht); $g = [Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size); $g.Dispose()
        $bmp.Save("$root\out\screen.png", [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
        $on = [Windows.Forms.SystemInformation]::VirtualScreen
        Write-Host "$($run.name): captured ${w}x$ht at $($r.L),$($r.T) screen $on"
    } finally {
        if ($plate) { $plate.Close(); $plate.Dispose() }
        if (-not $p.HasExited) { try { $null = Invoke-Tool 'sakurascript' @{ script = '\-' } } catch { } }
        $killed = -not $p.WaitForExit(20000)
        if ($killed) { $p.Kill($true); $p.WaitForExit() }
        [IO.File]::WriteAllText("$root\out\stdout.log", $out.Result, $utf8)
        [IO.File]::WriteAllText("$root\out\stderr.log", $err.Result, $utf8)
        Write-Host "$($run.name): exit=$($p.ExitCode) killed=$killed"
    }
    if ($killed -or $p.ExitCode -ne 0) { throw "areka did not end cleanly" }
}

$failed = 0
foreach ($run in $runs) {
    try { Invoke-Run $run } catch { $failed++; Write-Host "$($run.name): FAIL $($_.Exception.Message)" }
}
Write-Host "done failed=$failed"
exit [int]($failed -gt 0)
