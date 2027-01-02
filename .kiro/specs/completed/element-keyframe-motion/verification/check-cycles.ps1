<#
.SYNOPSIS
  measure.ps1 の 2 つの CPU の読み方を、仕事の量の分かっているプロセスで比べる（窓は出さない・机は要らない・約 2 分）

.DESCRIPTION
  画面の更新（DwmFlush）のたびに決まった長さだけ回る、軽いプロセスを 4 つ同時に走らせ、外から 10 秒ごとに読む。

    pwsh -NoProfile -File .kiro/specs/completed/element-keyframe-motion/verification/check-cycles.ps1

  busy は、そのプロセスが QueryPerformanceCounter で数えた、自分の回っていた時間の割合（正解）。
  cpu と cyc からは、何もしない組（idle）の同じ 10 秒の cyc を引いてある。DwmFlush と pwsh の分である（idle の行は引く前の値）。
  終了コード: 0 = cyc が、どの 10 秒でも busy から 0.5 ポイント以内だった。1 = 外れた。
#>
#Requires -Version 7
param([int]$Seconds = 90, [double]$BurstMs = -1, [int]$Every = 1)

. (Join-Path $PSScriptRoot 'measure.ps1')

Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class MotionLoadBurst {
    [DllImport("dwmapi.dll")] static extern int DwmFlush();
    public static void Run(double ms, int every) {
        long len = (long)(ms * Stopwatch.Frequency / 1000), busy = 0, t = Stopwatch.GetTimestamp(), next = t;
        for (long n = 0; ; n++) {
            if (DwmFlush() != 0) throw new InvalidOperationException("DwmFlush failed");
            t = Stopwatch.GetTimestamp();
            if (len > 0 && n % every == 0) {
                long now;
                while ((now = Stopwatch.GetTimestamp()) - t < len) { }
                busy += now - t;
            }
            if (t >= next) {
                Console.Out.WriteLine("{0} {1} {2}", (double)t / Stopwatch.Frequency, (double)busy / Stopwatch.Frequency, n);
                next += Stopwatch.Frequency;
            }
        }
    }
}
'@

if ($BurstMs -ge 0) { [MotionLoadBurst]::Run($BurstMs, $Every) }

$rate = Measure-CycleRate
$rate.Text
$dir = Join-Path $root "target/motion-load/check-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
$null = New-Item -ItemType Directory $dir
$cases = @(
    @{ Name = 'idle'; Ms = 0; Every = 1 }, @{ Name = '0.4ms/1'; Ms = 0.4; Every = 1 }
    @{ Name = '1.0ms/1'; Ms = 1; Every = 1 }, @{ Name = '1.0ms/4'; Ms = 1; Every = 4 }
)
$bad = $false
try {
    foreach ($c in $cases) {
        $c.Log = Join-Path $dir "$($c.Name -replace '/', '-').txt"
        $c.Process = Start-Process pwsh @('-NoProfile', '-File', "`"$PSCommandPath`"", '-BurstMs', $c.Ms, '-Every', $c.Every) -NoNewWindow -PassThru -RedirectStandardOutput $c.Log
        $null = $c.Process.Handle
        $c.Reads = @()
    }
    # pwsh の起動の後始末は 30 秒ほど続き、idle を引いても残る。
    Start-Sleep -Seconds 45
    # Stopwatch の刻みは全部のプロセスで同じ QueryPerformanceCounter なので、時刻をそのまま突き合わせる。
    foreach ($i in 0..[int]($Seconds / 10)) {
        if ($i) { Start-Sleep -Seconds 10 }
        foreach ($c in $cases) {
            $c.Process.Refresh()
            $c.Reads += [pscustomobject]@{ Wall = [Diagnostics.Stopwatch]::GetTimestamp() / [Diagnostics.Stopwatch]::Frequency
                Cpu = $c.Process.TotalProcessorTime.TotalSeconds; Cycles = [MotionLoadCycles]::Read($c.Process.Handle) }
        }
    }
    Start-Sleep -Seconds 2
}
finally { foreach ($c in $cases) { if ($c.Process -and -not $c.Process.HasExited) { $c.Process.Kill() } } }

$idle = $null
foreach ($c in $cases) {
    $lines = @(Get-Content -LiteralPath $c.Log | Where-Object { $_ -match '^\S+ \S+ \d+$' } | ForEach-Object { , [double[]]($_ -split ' ') })
    $at = { param([double]$Wall) $lines | Sort-Object { [math]::Abs($_[0] - $Wall) } | Select-Object -First 1 }
    $rows = @(foreach ($i in 1..($c.Reads.Count - 1)) {
            $pct = Get-CpuPercent $c.Reads[$i - 1] $c.Reads[$i] $rate.Hz
            $a = & $at $c.Reads[$i - 1].Wall; $b = & $at $c.Reads[$i].Wall
            $base = $idle ? $idle[$i - 1].Cyc : 0.0
            [pscustomobject]@{ Busy = 100 * ($b[1] - $a[1]) / ($b[0] - $a[0]); Hz = ($b[2] - $a[2]) / ($b[0] - $a[0])
                Cpu = $pct.Cpu - $base; Cyc = $pct.Cyc - $base }
        })
    $worst = { param([string]$Column) ($rows | ForEach-Object { [math]::Abs($_.$Column - $_.Busy) } | Measure-Object -Maximum).Maximum }
    if (-not $idle) { $idle = $rows }
    elseif ((& $worst 'Cyc') -gt 0.5) { $bad = $true }
    '{0,-8} hz={1:f2} busy={2:f2} worst_off: cyc={3:f2} cpu={4:f2}' -f $c.Name, ($rows | Measure-Object Hz -Average).Average,
        ($rows | Measure-Object Busy -Average).Average, (& $worst 'Cyc'), (& $worst 'Cpu')
    foreach ($column in 'Cyc', 'Cpu') { "  $($column.ToLower()) " + (($rows | ForEach-Object { '{0:f2}' -f $_.$column }) -join '/') }
}
$bad ? 'FAIL: cyc is off the known work' : 'ok: cyc is within 0.5 of busy in every block'
exit [int]$bad
