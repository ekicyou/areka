<#
.SYNOPSIS
  待機の負荷を場面ごとに測る。道具（overflow-probe）か、-Areka で本物の areka

.DESCRIPTION
  負荷テストの机を持っているときだけ、帯の中で走らせる。先に release の道具を組んでおく。

    cargo build --release -p areka-runtime --example overflow-probe
    pwsh -NoProfile -File tools/real-run.ps1 -- pwsh -NoProfile -File .kiro/specs/completed/element-keyframe-motion/verification/measure.ps1 still,breath

  道具の場面: README の台本の表に在るシェルの名前。後ろに -30 を付けると 30 回毎秒、-hover を付けるとカーソルを絵の真ん中に置く。
  1 場面は、静かと確かめる → 起こして 20 秒捨てる → 7 分測る。2 つの CPU の値のどちらかが合格の線
  （tools/perf/goals/idle-cpu-load.toml）以上なら、同じ場面を 30 回毎秒で測り直す。全部の後で、測った場面を --allocs で短く走らせ、parts も短く出す。

  本物の areka（areka と i686 の areka-shiori-host の release を先に組む）:

    pwsh -NoProfile -File tools/real-run.ps1 -- pwsh -NoProfile -File .kiro/specs/completed/element-keyframe-motion/verification/measure.ps1 -Areka

  場面: シェルの名前。後ろに -every を付けると値が変わるたびに描き、-cursor を付けるとカーソルを絵の真ん中に置く。
  省くと 7 つを順に測る。1 場面は、静かと確かめる → 起こして 20 秒捨てる → 2 分測る。cyc の 30 秒ごとの平均が
  1 ポイントより離れたら、同じ場面をもう 1 度だけ測る（名前の後ろに .2）。
  -Count は 8 秒ずつの短い走り（約 4 分）。台本の誤りを見つけ、1 秒あたりの描画の回数を数え、画面の写しを採る。
  描画ごとに記録を 1 行書くので、その CPU は負荷の値に使わない。frames_per_s は回ったフレームの数で、どちらの走りでも出る。

  出力は target\motion-load\<時刻>\ の下: summary.txt（1 場面 1 行）・<場面>.csv（1 秒ごと）・<場面>.log・*.png。
  CPU は 1 コアを 100% とする値で、同じ時に 2 通りで読む。
    cpu  Windows の CPU 時間。15.625 ms の刻みが来た瞬間に走っていた物へ 1 刻みを丸ごと付けるので、画面の更新に
         合わせた短い仕事では多くも少なくも出る。合格の線はこの読み方で決めてある。
    cyc  QueryProcessCycleTime。切り替えのたびに数えるので、短い仕事も落とさない。始めに全部の論理プロセッサで
         測った 1 秒あたりの数（cycle_rate の行）で割る。
  *_window は窓の前後の差、*_blocks は 30 秒ごとの平均。読み方の確かめは check-cycles.ps1。
  終了コード: 0 = 全部測れた。1 = 途中で止まった、または動きか条件が崩れた場面が在る。
#>
#Requires -Version 7
param([string]$Scenes, [switch]$Areka, [switch]$Count)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$WINDOW_SEC = 420
$WARMUP_SEC = 20
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../../../..')).Path
$exe = Join-Path $root 'target/release/examples/overflow-probe.exe'
if ($Areka) {
    . (Join-Path $PSScriptRoot 'areka-run.ps1')
    $exe = $arekaExe
    $WINDOW_SEC = $Count ? 8 : 120
    if ($Count) { $WARMUP_SEC = 8 }
}

Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class MotionLoadCursor {
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    public static int[] Read() {
        var old = SetThreadDpiAwarenessContext((IntPtr)(-4));
        POINT p; bool ok = GetCursorPos(out p);
        SetThreadDpiAwarenessContext(old);
        if (!ok) throw new InvalidOperationException("GetCursorPos failed (is the screen locked?)");
        return new[] { p.X, p.Y };
    }
}
public static class MotionLoadCycles {
    [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
    [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr thread, out ulong cycles);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentThread();
    [DllImport("kernel32.dll")] static extern UIntPtr SetThreadAffinityMask(IntPtr thread, UIntPtr mask);
    static uint sink;
    public static ulong Read(IntPtr process) {
        ulong c;
        if (!QueryProcessCycleTime(process, out c)) throw new InvalidOperationException("QueryProcessCycleTime failed");
        return c;
    }
    // 論理プロセッサ 1 つに留めて回り続け、1 秒あたりのサイクルの数と、こなした計算の数を返す。
    public static double[] Spin(int cpu, double ms) {
        var old = SetThreadAffinityMask(GetCurrentThread(), (UIntPtr)(1UL << cpu));
        if (old == UIntPtr.Zero) throw new InvalidOperationException("SetThreadAffinityMask failed: " + cpu);
        var me = System.Threading.Thread.CurrentThread;
        var priority = me.Priority;
        me.Priority = System.Threading.ThreadPriority.Highest;
        try {
            System.Threading.Thread.Sleep(1);
            ulong c0, c1; long work = 0; uint x = 1;
            long t0 = Stopwatch.GetTimestamp(), end = t0 + (long)(ms * Stopwatch.Frequency / 1000), t1;
            QueryThreadCycleTime(GetCurrentThread(), out c0);
            do {
                for (int i = 0; i < 1000; i++) x = x * 1664525 + 1013904223;
                work += 1000;
            } while ((t1 = Stopwatch.GetTimestamp()) < end);
            QueryThreadCycleTime(GetCurrentThread(), out c1);
            sink = x;
            double sec = (double)(t1 - t0) / Stopwatch.Frequency;
            return new[] { (c1 - c0) / sec, work / sec };
        } finally { me.Priority = priority; SetThreadAffinityMask(GetCurrentThread(), old); }
    }
}
'@

# 走り続けるスレッドの、1 秒あたりのサイクルの数。割り込まれた回は少なく出るので、5 ms ずつ、
# ほかの論理プロセッサの最大の 99.5% に届くまで（多くて 60 回）試して最大を採る。
# 論理プロセッサの種類で違えば 1 つの数で割れないので止める（5% までは割り込みの分とみなす）。
function Measure-CycleRate {
    $best = 0.0
    $all = foreach ($cpu in 0..([Environment]::ProcessorCount - 1)) {
        $hz = $work = 0.0
        foreach ($try in 1..60) {
            $r = [MotionLoadCycles]::Spin($cpu, 5)
            $hz = [math]::Max($hz, $r[0]); $work = [math]::Max($work, $r[1])
            if ($try -ge 10 -and $hz -ge $best * 0.995) { break }
        }
        $best = [math]::Max($best, $hz)
        [pscustomobject]@{ Rate = $hz; Work = $work }
    }
    $rate = $all | Measure-Object Rate -Minimum -Maximum
    $work = $all | Measure-Object Work -Minimum -Maximum
    $text = 'cycle_rate_mhz={0:f1} min={1:f1} logical={2} work_per_us={3:f0}..{4:f0}' -f
        ($rate.Maximum / 1e6), ($rate.Minimum / 1e6), $rate.Count, ($work.Minimum / 1e6), ($work.Maximum / 1e6)
    if ($rate.Minimum -lt $rate.Maximum * 0.95) { throw "the cycle rate differs between processors: $text" }
    [pscustomobject]@{ Hz = $rate.Maximum; Text = $text }
}

# 場面の名前から、シェルと台本（待ちを $WaitMs に替えた物）を引く。
function Get-Scene([string]$Name, [int]$WaitMs) {
    if ($Name -cnotmatch '^([a-z]+)(-30)?(-hover)?$') { throw "bad scene name: $Name" }
    $shell = $Matches[1]; $slow = $Matches.ContainsKey(2); $hover = $Matches.ContainsKey(3)
    $row = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'README.md') |
        Select-String -CaseSensitive "^\| ``$shell`` \| ``([^``]*wait:)420000`` \|$" | Select-Object -First 1
    if (-not $row) { throw "no script for the shell '$shell' in README.md" }
    $text = $row.Matches[0].Groups[1].Value + $WaitMs
    if ($slow) { $text = "fps:30;$text" }
    [pscustomobject]@{ Name = $Name; Shell = Join-Path $PSScriptRoot "shells/$shell"; Script = $text
        Loops = $text.Contains('loop:'); Slow = $slow; Hover = $hover }
}

function Start-Probe($Scene, [string]$Log, [switch]$Allocs) {
    $words = @('--shell', "`"$($Scene.Shell)`"", '--binds', '10', '--script', "`"$($Scene.Script)`"")
    if ($Allocs) { $words += '--allocs' }
    $p = Start-Process $exe $words -NoNewWindow -PassThru -RedirectStandardOutput $Log -WorkingDirectory $root
    $null = $p.Handle
    $p
}

# 窓の行が記録に出るまで待つ。起動の速さは機械の忙しさで変わるので、決めた秒数では待たない。
function Wait-Window([Diagnostics.Process]$Process, [string]$Log, [int]$Seconds = 30) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $ended = $Process.HasExited
        if (Select-String -LiteralPath $Log 'overflow-probe: window os=' -Quiet) { return }
        if ($ended) { throw "the probe ended before its window (exit code $($Process.ExitCode)): $Log" }
        if ($clock.Elapsed.TotalSeconds -ge $Seconds) { throw "no window in $Seconds s: $Log" }
        Start-Sleep -Milliseconds 100
    }
}

# 記録の最後の窓の行の矩形（画面の物理 px）と DPI。
function Read-Window([string]$Log) {
    $m = Select-String -LiteralPath $Log 'overflow-probe: window os=\[(-?\d+), (-?\d+), (-?\d+), (-?\d+)\].* dpi=(\d+)' | Select-Object -Last 1
    if (-not $m) { throw "no window line in $Log" }
    [int[]]($m.Matches[0].Groups[1..5].Value)
}

function Invoke-Mouse([string[]]$Words) {
    foreach ($try in 1..5) {
        $out = & pwsh -NoProfile -File (Join-Path $root 'tools/mouse-input.ps1') @Words
        if ($LASTEXITCODE -eq 0) { return }
        Start-Sleep -Seconds 2
    }
    throw "mouse-input: $out"
}

function Set-CursorFor($Scene, [int[]]$Rect) {
    $x, $y = $Scene.Hover ? @([int](($Rect[0] + $Rect[2]) / 2), [int](($Rect[1] + $Rect[3]) / 2)) : @(8, 8)
    Invoke-Mouse @('-Action', 'move', "-X:$x", "-Y:$y")
}

function Assert-Quiet([string]$Stage, [string]$OutDir) {
    foreach ($try in 1..4) {
        & pwsh -NoProfile -File (Join-Path $root 'tools/perf/check-quiet.ps1') -Stage $Stage -OutDir $OutDir -Goal idle-cpu-load | Out-Host
        if ($LASTEXITCODE -eq 0) { return }
        if ($try -lt 4) { Start-Sleep -Seconds 60 }
    }
    throw "the machine is not quiet before $Stage"
}

function Get-Stat([double[]]$Values) {
    $s = @($Values | Sort-Object)
    'p50={0:f2} p95={1:f2} max={2:f2}' -f $s[[int](($s.Count - 1) * 0.5)], $s[[int](($s.Count - 1) * 0.95)], $s[-1]
}

function Read-Cpu([Diagnostics.Process]$Process, [Diagnostics.Stopwatch]$Clock) {
    $Process.Refresh()
    [pscustomobject]@{ Wall = $Clock.Elapsed.TotalSeconds; Cpu = $Process.TotalProcessorTime.TotalSeconds
        Cycles = [MotionLoadCycles]::Read($Process.Handle) }
}

function Get-CpuPercent($From, $To, [double]$Hz) {
    $wall = $To.Wall - $From.Wall
    [pscustomobject]@{ Cpu = 100 * ($To.Cpu - $From.Cpu) / $wall; Cyc = 100 * ($To.Cycles - $From.Cycles) / $Hz / $wall }
}

# 30 行（約 30 秒）ごとの平均。
function Get-Blocks($Rows, [string]$Column) {
    (0..[math]::Floor(($Rows.Count - 1) / 30) | ForEach-Object {
        '{0:f2}' -f ($Rows | Select-Object -Skip ($_ * 30) -First 30 | Measure-Object $Column -Average).Average
    }) -join '/'
}

# $Process を $Seconds 秒、1 秒ごとに採る。CPU は 1 コアを 100% とする値、GPU は種類ごとの合計（%）。
function Measure-Load([Diagnostics.Process]$Process, [int[]]$Rect, [int]$Seconds, [string]$Csv, [double]$Hz) {
    $me = $Process.Id
    $dwm = (Get-Process dwm | Select-Object -First 1).Id
    $paths = '\Processor(_Total)\% Processor Time', '\Process(dwm)\% Processor Time',
        "\GPU Engine(pid_${me}_*)\Utilization Percentage", "\GPU Engine(pid_${dwm}_*)\Utilization Percentage",
        "\GPU Process Memory(pid_${me}_*)\Dedicated Usage", "\GPU Process Memory(pid_${me}_*)\Shared Usage"
    $rows = [Collections.Generic.List[object]]::new()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $first = $last = $null
    # 割合のカウンタは 1 本目に前との差が無いので、1 本目は CPU 時間の始まりにだけ使う。
    Get-Counter -Counter $paths -SampleInterval 1 -MaxSamples ($Seconds + 1) -ErrorAction SilentlyContinue | ForEach-Object {
        $now = Read-Cpu $Process $clock
        if ($null -eq $first) { $first = $last = $now; return }
        $pct = Get-CpuPercent $last $now $Hz
        $row = [ordered]@{ t = [math]::Round($now.Wall - $first.Wall, 2)
            cpu = [math]::Round($pct.Cpu, 3); cyc = [math]::Round($pct.Cyc, 3)
            machine_cpu = 0.0; dwm_cpu = 0.0; ded_mib = 0.0; shr_mib = 0.0; cursor_in = 0; gpu = @{}; dwm_gpu = @{} }
        foreach ($s in $_.CounterSamples) {
            $v = $s.CookedValue
            switch -Regex ($s.Path) {
                '\\processor\(' { $row.machine_cpu = [math]::Round($v, 2); break }
                '\\process\(' { $row.dwm_cpu = [math]::Round($v, 2); break }
                'dedicated usage$' { $row.ded_mib += [math]::Round($v / 1MB, 1); break }
                'shared usage$' { $row.shr_mib += [math]::Round($v / 1MB, 1); break }
                'pid_(\d+)_.*engtype_([^)]*)\)' {
                    $into = [int]$Matches[1] -eq $me ? $row.gpu : $row.dwm_gpu
                    $into[$Matches[2]] = [double]$into[$Matches[2]] + $v
                }
            }
        }
        $c = [MotionLoadCursor]::Read()
        $row.cursor_in = [int]($c[0] -ge $Rect[0] -and $c[0] -lt $Rect[2] -and $c[1] -ge $Rect[1] -and $c[1] -lt $Rect[3])
        $rows.Add([pscustomobject]$row)
        $last = $now
    }
    if ($rows.Count -lt $Seconds * 0.95) { throw "only $($rows.Count) of $Seconds samples" }
    if ($Process.HasExited) { throw 'the probe ended inside the window' }
    # 使っていない種類も、平均を 0 と読めるように全部の行で割る。
    $gpuMean = { param([string]$Column)
        $types = $rows | ForEach-Object { $_.$Column.Keys } | Sort-Object -Unique
        $parts = foreach ($t in $types) {
            $mean = ($rows | ForEach-Object { [double]$_.$Column[$t] } | Measure-Object -Average).Average
            if ($mean -ge 0.005) { '{0}={1:f2}' -f ($t ? $t : 'other'), $mean }
        }
        $parts ? ($parts -join ',') : 'none'
    }
    $mean = { param([string]$Column) ($rows | Measure-Object $Column -Average).Average }
    $rows | Select-Object t, cpu, cyc, machine_cpu, dwm_cpu, ded_mib, shr_mib, cursor_in,
        @{ n = 'gpu'; e = { ($_.gpu.GetEnumerator() | ForEach-Object { '{0}={1:f2}' -f $_.Key, $_.Value }) -join ' ' } },
        @{ n = 'dwm_gpu'; e = { ($_.dwm_gpu.GetEnumerator() | ForEach-Object { '{0}={1:f2}' -f $_.Key, $_.Value }) -join ' ' } } |
        Export-Csv -LiteralPath $Csv
    $window = Get-CpuPercent $first $last $Hz
    [pscustomobject]@{
        Blocks   = Get-Blocks $rows 'cyc'
        Cpu      = $window.Cpu
        Cyc      = $window.Cyc
        CursorIn = @($rows | Where-Object cursor_in).Count
        Samples  = $rows.Count
        Text     = 'sec={0:f0} n={1} cpu_window={2:f3} cyc_window={3:f3} cpu_1s[{4}] cyc_1s[{12}] cpu_blocks[{13}] cyc_blocks[{14}] gpu[{5}] ded_mib={6:f1} shr_mib={7:f1} dwm_cpu={8:f2} dwm_gpu[{9}] machine_cpu={10:f2} cursor_in={11}' -f
            ($last.Wall - $first.Wall), $rows.Count, $window.Cpu,
            $window.Cyc, (Get-Stat $rows.cpu), (& $gpuMean 'gpu'), (& $mean 'ded_mib'), (& $mean 'shr_mib'),
            (& $mean 'dwm_cpu'), (& $gpuMean 'dwm_gpu'), (& $mean 'machine_cpu'), @($rows | Where-Object cursor_in).Count,
            (Get-Stat $rows.cyc), (Get-Blocks $rows 'cpu'), (Get-Blocks $rows 'cyc')
    }
}

# 描き直しの行。捨てる区間の後の、1 秒あたりの回数。
function Read-Loop([string[]]$Lines, [int]$Skip) {
    $rates = @($Lines | Select-String 'overflow-probe: loop draws=(\d+) since=([\d.]+)s' | Select-Object -Skip $Skip |
            ForEach-Object { [double]$_.Matches[0].Groups[1].Value / [double]$_.Matches[0].Groups[2].Value })
    [pscustomobject]@{ Lines = $rates.Count
        Mean = $rates.Count ? ($rates | Measure-Object -Average).Average : 0.0
        Min  = $rates.Count ? ($rates | Measure-Object -Minimum).Minimum : 0.0 }
}

# 確保の行の中央値。起動と、窓が出てからの 6 行（最初の表示と、tick の門が必ず回す 600 フレーム）は捨てる。
function Read-Allocs([string[]]$Lines) {
    $from = @($Lines | Select-String 'overflow-probe: window os=')[0].LineNumber
    $rows = @($Lines | Select-Object -Skip $from | Select-String 'overflow-probe: allocs frames=(\d+) draws=(\d+) allocs=(\d+) reallocs=(\d+) bytes=(\d+)' |
            Select-Object -Skip 6 | ForEach-Object {
                $f, $d, $a, $r, $b = [double[]]($_.Matches[0].Groups[1..5].Value)
                [pscustomobject]@{ frames = $f; draws = $d; calls = $a + $r; bytes = $b
                    per_frame = ($a + $r) / [math]::Max($f, 1); per_draw = ($a + $r) / [math]::Max($d, 1) }
            })
    if (-not $rows) { throw 'no allocs lines' }
    ($rows[0].psobject.Properties.Name | ForEach-Object {
        $sorted = @($rows.$_ | Sort-Object)
        '{0}={1:0.##}' -f $_, $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)]
    }) -join ' '
}

function Get-ArekaScene([string]$Name) {
    if ($Name -cnotmatch '^([a-z]+)(-every)?(-cursor)?$') { throw "bad scene name: $Name" }
    $scene = [pscustomobject]@{ Name = $Name; Shell = $Matches[1]; Every = $Matches.ContainsKey(2); Hover = $Matches.ContainsKey(3) }
    if (-not (Test-Path (Join-Path $PSScriptRoot "shells/$($scene.Shell)/surfaces.txt"))) { throw "no shell: $($scene.Shell)" }
    $scene
}

# 測った間の記録から、1 秒あたりの回ったフレームと描き直し、話した台本の数を読む。
function Read-ArekaLines([string[]]$Lines) {
    $ticks = @($Lines | Select-String '\[tick\] kind=window .*\bt_ms=(\d+) ticks=(\d+) ')
    if ($ticks.Count -lt 2) { throw "only $($ticks.Count) tick lines in the window" }
    $sec = 0.0; $frames = 0
    $ticks | Select-Object -Skip 1 | ForEach-Object { $sec += [double]$_.Matches[0].Groups[1].Value / 1000; $frames += [int]$_.Matches[0].Groups[2].Value }
    $draws = @($Lines[$ticks[0].LineNumber..($ticks[-1].LineNumber - 1)] | Select-String '\[render_surface\] damage .*\bmode="(?!skip)').Count
    [pscustomobject]@{ Frames = $frames / $sec; Draws = $draws / $sec; Scripts = @($Lines | Select-String 'areka::log::script: ').Count }
}

# 本物の areka の 1 場面を測り、1 行を返す。起こしたプロセスは $script:probe に置く（途中で止まったら呼び手が終わらせる）。
function Measure-Areka($Scene, [string]$Tag, [string]$Emo2, [string]$Out, [double]$Hz) {
    $dir = Join-Path $Out $Tag
    $log = Join-Path $dir 'stdout.log'
    New-ArekaGhost $Emo2 $dir $Scene.Shell '\s[0]'
    if ($Count) { & pwsh -NoProfile -File (Join-Path $root 'tools/perf/check-quiet.ps1') -Stage $Tag -OutDir $Out -Goal idle-cpu-load -SampleSec 1 | Out-Host }
    else { Assert-Quiet $Tag $Out }
    $extra = @{ AREKA_REACTOR_RUNTIME = $null; RUST_LOG = 'info,wintf::tick=debug' + ($Count ? ',wintf::damage=debug' : '') }
    if ($Scene.Every) { $extra.AREKA_KEYFRAME_DRAW_EVERY_CHANGE = '1' }
    $script:probe = Start-Areka $dir (($WARMUP_SEC + $WINDOW_SEC + ($Count ? 10 : 15)) * 1000) $extra
    if (-not (Wait-ArekaWindow $probe $dir)) { throw "no ghost window: $log" }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 3
    # キャラクターの窓はバルーンより高い。相方の窓が同じ高さなら、右に立つ方が本体。
    $r = [KfWin]::Of($probe.Id) | Sort-Object { $_.B - $_.T }, R | Select-Object -Last 1
    if (-not $r) { throw "no visible window: $Tag" }
    $rect = [int[]]($r.L, $r.T, $r.R, $r.B)
    Set-CursorFor $Scene $rect
    $helper = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($probe.Id)" | Where-Object Name -like 'areka-shiori-host*' | Select-Object -First 1
    if (-not $helper) { throw "no SHIORI host: $Tag" }
    $helper = Get-Process -Id $helper.ProcessId
    $null = $helper.Handle
    Start-Sleep -Milliseconds ([math]::Max(0, $WARMUP_SEC * 1000 - $clock.ElapsedMilliseconds))
    $from = @(Get-Content -LiteralPath $log).Count
    $helperFrom = Read-Cpu $helper $clock
    $load = Measure-Load $probe $rect $WINDOW_SEC (Join-Path $Out "$Tag.csv") $Hz
    $helperLoad = Get-CpuPercent $helperFrom (Read-Cpu $helper $clock) $Hz
    $lines = @(Get-Content -LiteralPath $log)
    if ($Count) { Invoke-Mouse @('-Action', 'shot', "-X:$($rect[0])", "-Y:$($rect[1])", "-X2:$($rect[2])", "-Y2:$($rect[3])", '-Out', (Join-Path $Out "$Tag.png")) }
    if (-not $probe.WaitForExit(40000)) { throw "$Tag did not end" }
    $seen = Read-ArekaLines @($lines | Select-Object -Skip $from)
    $blocks = [double[]](@($load.Blocks -split '/') | Select-Object -First ([math]::Max(1, [math]::Floor($WINDOW_SEC / 30)))) | Measure-Object -Minimum -Maximum
    $why = @(
        if ($probe.ExitCode -ne 0) { "exit $($probe.ExitCode)" }
        if ($seen.Scripts) { "$($seen.Scripts) talks in the window" }
        if (($seen.Frames -gt 10) -ne ($Scene.Shell -ne 'still')) { 'the motion is not as the scene says' }
        if ($load.CursorIn -ne ($Scene.Hover ? $load.Samples : 0)) { 'the cursor is not where the scene says' }
        if (-not ($lines | Select-String 'AREKA_TICK_GATE=unset -> gate=true' -Quiet)) { 'the tick gate is off' }
        if ($Scene.Every -ne [bool]($lines | Select-String 'AREKA_KEYFRAME_DRAW_EVERY_CHANGE' -Quiet)) { 'the skip switch is not as the scene says' }
        $n = @(Get-ArekaWarning $dir | Where-Object { $_ -match $motionWarning }).Count
        if ($n) { "$n shell/motion warnings" }
    )
    [pscustomobject]@{ Good = -not $why; Spread = $blocks.Maximum - $blocks.Minimum
        Text = '{0} {1}: {2} host_cyc={3:f3} host_cpu={4:f3} frames_per_s={5:f1} draws_per_s={6} rect={7}' -f
            ($why ? "FAIL ($($why -join ', '))" : 'ok'), $Tag, $load.Text, $helperLoad.Cyc, $helperLoad.Cpu, $seen.Frames,
            ($Count ? '{0:f1}' -f $seen.Draws : '-'), ($rect -join '/') }
}

function Get-Conditions {
    $os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    $power = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes'
    $battery = Get-CimInstance Win32_Battery | Select-Object -First 1
    if ($battery -and $battery.BatteryStatus -eq 1) { throw 'the machine runs on battery' }
    "commit=$(git -C $root rev-parse --short HEAD) exe=$((Get-Item $exe).LastWriteTime.ToString('s'))"
    "os=$($os.CurrentBuild).$($os.UBR) cpu=$((Get-CimInstance Win32_Processor).Name) logical=$([Environment]::ProcessorCount)"
    Get-CimInstance Win32_VideoController | ForEach-Object {
        "gpu=$($_.Name) driver=$($_.DriverVersion) mode=$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)@$($_.CurrentRefreshRate)"
    }
    "power_scheme=$($power.ActivePowerScheme) ac_overlay=$($power.ActiveOverlayAcPowerScheme) battery=$($battery ? "$($battery.EstimatedChargeRemaining)% status $($battery.BatteryStatus)" : 'none')"
}

if ($MyInvocation.InvocationName -eq '.') { return }

if ($Areka -and -not $Scenes) { $Scenes = 'still,breath,breath-every,parts,dither,wide,breath-cursor' }
$names = @($Scenes -split ',' | Where-Object { $_ })
if (-not $names) { throw 'name the scenes, e.g. still,breath' }
$null = $names | ForEach-Object { if ($Areka) { Get-ArekaScene $_ } else { Get-Scene $_ 0 } }
$limit = [double](Select-String -LiteralPath (Join-Path $root 'tools/perf/goals/idle-cpu-load.toml') '^idle_cpu_release_max_pct = ([\d.]+)').Matches[0].Groups[1].Value
$out = Join-Path $root "target/motion-load/$(Get-Date -Format 'yyyyMMdd-HHmmss')"
$null = New-Item -ItemType Directory $out
$summary = Join-Path $out 'summary.txt'
$say = { param([string]$Line) Add-Content -LiteralPath $summary $Line; [Console]::Out.WriteLine($Line) }
Remove-Item Env:RUST_LOG -ErrorAction Ignore
$probe = $null
$failed = $false
try {
    Get-Conditions | ForEach-Object { & $say $_ }
    $rate = Measure-CycleRate
    & $say $rate.Text
    if ($Areka) {
        $emo2 = Initialize-Areka
        foreach ($name in $names) {
            $scene = Get-ArekaScene $name
            $result = Measure-Areka $scene $name $emo2 $out $rate.Hz
            & $say $result.Text
            if ($result.Good -and $result.Spread -gt 1 -and -not $Count) {
                $result = Measure-Areka $scene "$name.2" $emo2 $out $rate.Hz
                & $say $result.Text
            }
            if (-not $result.Good) { $failed = $true }
        }
        exit [int]$failed
    }
    $todo = [Collections.Generic.Queue[string]]::new([string[]]$names)
    $done = @()
    while ($todo.Count) {
        $scene = Get-Scene $todo.Dequeue() (($WARMUP_SEC + $WINDOW_SEC + 60) * 1000)
        $log = Join-Path $out "$($scene.Name).log"
        Assert-Quiet $scene.Name $out
        $probe = Start-Probe $scene $log
        Wait-Window $probe $log
        Start-Sleep -Seconds 5
        $window = Read-Window $log
        Set-CursorFor $scene $window
        Start-Sleep -Seconds ($WARMUP_SEC - 5)
        $load = Measure-Load $probe $window $WINDOW_SEC (Join-Path $out "$($scene.Name).csv") $rate.Hz
        $probe.Kill()
        $probe.WaitForExit()
        $loop = Read-Loop (Get-Content -LiteralPath $log) $WARMUP_SEC
        $good = ($scene.Loops ? $loop.Lines -ge $WINDOW_SEC * 0.95 : $loop.Lines -eq 0) -and
            $load.CursorIn -eq ($scene.Hover ? $load.Samples : 0)
        if (-not $good) { $failed = $true }
        & $say ('{0} {1}: {2} draws_per_s={3:f1} draws_min={4:f1} loop_lines={5} dpi={6} rect={7}' -f
            ($good ? 'ok' : 'FAIL'), $scene.Name, $load.Text, $loop.Mean, $loop.Min, $loop.Lines, $window[4], ($window[0..3] -join '/'))
        $done += $scene.Name
        if ([math]::Max($load.Cpu, $load.Cyc) -ge $limit -and $scene.Loops -and -not $scene.Slow) {
            $todo.Enqueue(($scene.Name -replace '^([a-z]+)', '$1-30'))
        }
    }
    foreach ($name in $done + 'parts-show') {
        $show = $name -eq 'parts-show'
        $scene = Get-Scene ($show ? 'parts' : $name) ($show ? 8000 : 20000)
        $log = Join-Path $out "$name-short.log"
        $probe = Start-Probe $scene $log -Allocs:(-not $show)
        Wait-Window $probe $log
        Start-Sleep -Seconds 1
        $window = Read-Window $log
        Set-CursorFor $scene $window
        Invoke-Mouse @('-Action', 'shot', "-X:$($window[0])", "-Y:$($window[1])", "-X2:$($window[2])", "-Y2:$($window[3])", '-Out', (Join-Path $out "$name.png"))
        if ($probe.HasExited) { throw "$name ended before its screenshot" }
        if (-not $probe.WaitForExit(30000)) { throw "$name did not end" }
        $text = $show ? '' : (Read-Allocs (Get-Content -LiteralPath $log))
        & $say "short ${name}: exit=$($probe.ExitCode) $text"
        if ($probe.ExitCode -ne 0) { $failed = $true }
    }
}
catch {
    & $say "stopped: $($_.Exception.Message)"
    $failed = $true
}
finally {
    if ($probe -and -not $probe.HasExited) { $probe.Kill() }
    [Console]::Out.WriteLine("out: $out")
}
exit [int]$failed
