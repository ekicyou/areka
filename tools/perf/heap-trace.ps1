#Requires -Version 7.0
<#
================================================================================
heap-trace.ps1 — 待機の areka のヒープの記録（xperf）を 1 コマンドで取る調べの走り
  xperf のヒープの記録を、起動・窓・止め・まとめまで 1 本で通す

何をするか（昇格した PowerShell で 1 回打つ）:
  1. invoke-perf-run.ps1 で 36 分の調べの走り（-Profile probe -Build release・静寂の引数も -Companions も無し）を裏で始める
  2. 起こした areka の pid を実行体の所在で見つける（ほかの areka は数えない）
  3. 定常の始まり（areka の起動 + 60 秒＝judge-perf.py の WARMUP_EXCLUDE_SEC）から -DelayMinutes（既定 10）分たったら
     xperf のヒープの記録（その pid だけ・HeapAlloc と HeapRealloc の呼出スタック）を始める
  4. -TraceMinutes（既定 20）分たったら、次の steady_talk_done を見た時点ですぐ止めて heap.etl にまとめる
     （仲介役の止めは 8〜30 秒ほど遅れて効くので、待ちを足すと次のトークの最中に落ちる）
     （印が 120 秒来なければそのまま止める）。まとめた時点で HEAP-TRACE TRACE-DONE の行を出し、heap-trace.txt にも足す（走りはそのまま続く）
  5. 走りの終わり（areka の起動から 36 分、-Profile rig なら 13 分の自動終了）を待ち、pid と記録の始めと終わりの時刻を heap-trace.txt に書く
     全部で約 37 分（rig は約 14 分。窓の長さで変わる。止めは自動終了より前でなければ始めない）
  判定に使う走りではない（記録は確保の振る舞いを変えうる）。記号を解くのは後で別に行う（README §20）。

置き場: 出力はすべて作業場の target\ の下。既定は target\perf\heap-trace\heap-1\
  （走りの出力・kernel.etl・heap.raw.etl・まとめた heap.etl・heap-trace.txt）。
  走りの端末の出力は隣の heap-1.runner.txt。

昇格していなければ始めない（5）。途中の失敗や Ctrl+C でも xperf の記録は必ず止める。

終了コード:
  0 … 記録が取れ、走りも 0 で終わった
  1 … 実行の失敗（走りが起きない・早く終わった・xperf が非ゼロ・自己試験が赤）
  3 … 引数・前提の不正（根や実行体が無い・target\ の外・出力先が既に在る）
  5 … 能力不足（昇格していない・xperf.exe が無い）
標準出力の最後に 1 行: HEAP-TRACE RESULT code=<n> <key=value …>（走りを始めた後は heap-trace.txt の末尾にも足す）

使い方:
  pwsh -NoProfile -File <worktree>\tools\perf\heap-trace.ps1
  pwsh -NoProfile -File <worktree>\tools\perf\heap-trace.ps1 -Broker   （昇格なし。heap-trace-broker-install.ps1 で登録した仲介役が xperf を起こす）
  pwsh -NoProfile -File <worktree>\tools\perf\heap-trace.ps1 -Broker -TraceMinutes 6 -OutDir <worktree>\target\perf\heap-trace\<run>
  pwsh -NoProfile -File <worktree>\tools\perf\heap-trace.ps1 -Broker -Profile rig -BinDir <dir> -DelayMinutes 2 -TraceMinutes 6 -NoStack -OutDir <dir>
    （-Profile rig は 13 分の走り・-BinDir は areka.exe・areka.pdb・SHIORI ヘルパの組のフォルダ・-NoStack は呼出スタックを取らない）
  pwsh -NoProfile -File <worktree>\tools\perf\heap-trace.ps1 -SelfTest  （昇格も areka も要らない）
================================================================================
#>
[CmdletBinding()]
param(
    [string]$GhostRoot,
    [string]$BalloonRoot,
    [string]$OutDir,
    [switch]$Broker,
    [ValidateSet('probe', 'rig')]
    [string]$Profile = 'probe',
    [string]$BinDir,
    [switch]$NoStack,
    [int]$DelayMinutes = 10,
    [int]$TraceMinutes = 20,
    [switch]$SelfTest
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'perf-tool-base.ps1')

$XPERF_DEFAULT_PATH   = 'C:\Program Files (x86)\Windows Kits\10\Windows Performance Toolkit\xperf.exe'
$SESSION_NAME         = 'AreKaHeap'
$KERNEL_FLAGS         = 'PROC_THREAD+LOADER'
$HEAP_STACKWALK       = 'HeapAlloc+HeapRealloc'
$BUFFER_SIZE_KB       = 1024
$MIN_BUFFERS          = 128
$MAX_BUFFERS          = 1024
# judge-perf.py の WARMUP_EXCLUDE_SEC と同じ（定常の始まり）
$WARMUP_SEC           = 60
$TALK_DONE_WAIT_SEC   = 120
$PID_WAIT_SEC         = 120
$TALK_DONE_PATTERN    = 'event="steady_talk_done"'
# invoke-perf-run.ps1 の SMOKE_EXIT_MS_PROBE・SMOKE_EXIT_MS_RIG（秒）。最も遅い止めより後に areka が終わるよう自己試験で確かめる
$PROBE_RUN_SEC        = 2160
$RUN_SEC              = @{ probe = $PROBE_RUN_SEC; rig = 780 }
$STOP_FLUSH_SEC       = 60
$RUN_END_WAIT_SEC     = $RUN_SEC[$Profile] + 600

$BROKER_TASK          = 'areka-heap-trace'
$BROKER_IO            = Join-Path $env:LOCALAPPDATA 'areka-heap-trace'
# 停止は ETL の併合を含むので長く待つ（20 分の窓で 32 分かかった）。開始もビルドの並ぶ機械では 6 分かかったことがある
$BROKER_WAIT_SEC      = @{ start = 600; stop = 3600 }

$EXIT_OK = 0; $EXIT_FAILED = 1; $EXIT_BAD_ARGS = 3; $EXIT_UNAVAILABLE = 5

$ROOT   = $PERF_TOOL_REPO_ROOT
$TARGET = Join-Path $ROOT 'target'

function Get-HeapStartArguments {
    param([int]$ArekaPid, [string]$KernelEtl, [string]$HeapEtl, [switch]$NoStack)
    $stack = if ($NoStack) { @() } else { @('-stackwalk', $HEAP_STACKWALK) }
    return @(
        '-on', $KERNEL_FLAGS,
        '-BufferSize', "$BUFFER_SIZE_KB", '-MinBuffers', "$MIN_BUFFERS", '-MaxBuffers', "$MAX_BUFFERS",
        '-f', $KernelEtl,
        '-start', $SESSION_NAME, '-heap', '-Pids', "$ArekaPid"
    ) + $stack + @(
        '-BufferSize', "$BUFFER_SIZE_KB", '-MinBuffers', "$MIN_BUFFERS", '-MaxBuffers', "$MAX_BUFFERS",
        '-f', $HeapEtl
    )
}

function Get-HeapStopArguments {
    param([string]$MergedEtl)
    return @('-stop', $SESSION_NAME, '-heap', '-stop', '-d', $MergedEtl)
}

function Get-TraceStartTime {
    param([datetime]$ArekaStart, [int]$DelayMin)
    return $ArekaStart.AddSeconds($WARMUP_SEC + $DelayMin * 60)
}

# areka の起動から止めのコマンドまでの最も遅い秒（印を待ち切った場合）
function Get-LatestStopSec {
    param([int]$DelayMin, [int]$TraceMin)
    return $WARMUP_SEC + $DelayMin * 60 + $TraceMin * 60 + $TALK_DONE_WAIT_SEC
}

# 窓の引数の不正の語（空なら良い）。正の整数で、止めが走りの自動終了より前
function Get-WindowArgsReason {
    param([int]$DelayMin, [int]$TraceMin, [string]$RunProfile = 'probe')
    if ($DelayMin -lt 1) { return "bad_delay_minutes:$DelayMin" }
    if ($TraceMin -lt 1) { return "bad_trace_minutes:$TraceMin" }
    if ((Get-LatestStopSec $DelayMin $TraceMin) + $STOP_FLUSH_SEC -gt $RUN_SEC[$RunProfile]) { return "window_past_$($RunProfile)_end" }
    return ''
}

function Get-ArekaExePath {
    param([string]$Bin)
    if (-not $Bin) { return Join-Path $TARGET 'release\areka.exe' }
    return Join-Path ([System.IO.Path]::GetFullPath($Bin).TrimEnd('\')) 'areka.exe'
}

function Get-RunnerArguments {
    param([string]$Runner, [string]$RunProfile, [string]$Bin, [string]$Ghost, [string]$Balloon, [string]$Out)
    $a = @('-NoProfile', '-File', $Runner, '-Profile', $RunProfile, '-Build', 'release',
        '-GhostRoot', $Ghost, '-BalloonRoot', $Balloon, '-OutDir', $Out)
    if ($Bin) { $a += @('-BinDir', $Bin) }
    return $a
}

function Format-TraceDoneLine {
    param([string]$StopUtc, [string]$Etl)
    return "HEAP-TRACE TRACE-DONE trace_stop=$StopUtc etl=$Etl"
}

function Test-UnderTarget {
    param([string]$Path)
    $full = [System.IO.Path]::GetFullPath($Path).TrimEnd('\')
    return $full.StartsWith($TARGET.TrimEnd('\') + '\', [System.StringComparison]::OrdinalIgnoreCase)
}

function Test-Elevated {
    $principal = [System.Security.Principal.WindowsPrincipal]::new([System.Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([System.Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-XperfPath {
    $cmd = Get-Command 'xperf' -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    if (Test-Path -LiteralPath $XPERF_DEFAULT_PATH -PathType Leaf) { return $XPERF_DEFAULT_PATH }
    return $null
}

# 始められない理由の語（空なら始められる）。昇格を最初に見る。
function Get-RefusalReason {
    param([bool]$Elevated, [string]$Xperf, [string[]]$MustExist, [string[]]$MustBeUnderTarget, [string]$Out)
    if (-not $Elevated) { return 'not_elevated' }
    if (-not $Xperf) { return 'xperf_missing' }
    foreach ($p in $MustExist) { if (-not (Test-Path -LiteralPath $p)) { return "missing:$p" } }
    foreach ($p in $MustBeUnderTarget) { if (-not (Test-UnderTarget $p)) { return "outside_target:$p" } }
    if (Test-Path -LiteralPath $Out) { return "out_dir_exists:$Out" }
    return ''
}

# run.log の Offset から先に steady_talk_done の行が足されたか。読んだ先まで Offset を進める。
function Test-NewTalkDone {
    param([string]$LogPath, [ref]$Offset)
    if (-not (Test-Path -LiteralPath $LogPath)) { return $false }
    $fs = [System.IO.File]::Open($LogPath, 'Open', 'Read', 'ReadWrite,Delete')
    try {
        if ($fs.Length -le $Offset.Value) { return $false }
        $null = $fs.Seek($Offset.Value, 'Begin')
        $text = [System.IO.StreamReader]::new($fs, [System.Text.UTF8Encoding]::new($false)).ReadToEnd()
        $Offset.Value = $fs.Length
        return $text.Contains($TALK_DONE_PATTERN)
    } finally { $fs.Dispose() }
}

# 結果の行は端末と、File があればその末尾にも書く（ファイルを見て待つ側が終わりを知る）
function Format-ResultLine {
    param([int]$Code, [string]$Extra = '')
    return ("HEAP-TRACE RESULT code=$Code $Extra").TrimEnd()
}

function Add-ResultLine {
    param([string]$File, [string]$Line)
    [System.IO.File]::AppendAllText($File, $Line + [Environment]::NewLine)
}

function Write-Result {
    param([int]$Code, [string]$Extra = '', [string]$File = '')
    $line = Format-ResultLine $Code $Extra
    Write-Info $line
    if ($File) { Add-ResultLine $File $line }
}

function Get-DefaultOutDir { Join-Path $TARGET 'perf\heap-trace\heap-1' }

function Invoke-SelfTest {
    function Check([string]$Name, [bool]$Cond) {
        if ($Cond) { $script:stOk++ } else { $script:stNg++; Write-Problem "selftest ng: $Name" }
    }
    $script:stOk = 0; $script:stNg = 0

    $start = (Get-HeapStartArguments -ArekaPid 4242 -KernelEtl 'K.etl' -HeapEtl 'H.etl') -join ' '
    Check 'start_args' ($start -ceq '-on PROC_THREAD+LOADER -BufferSize 1024 -MinBuffers 128 -MaxBuffers 1024 -f K.etl -start AreKaHeap -heap -Pids 4242 -stackwalk HeapAlloc+HeapRealloc -BufferSize 1024 -MinBuffers 128 -MaxBuffers 1024 -f H.etl')
    $stop = (Get-HeapStopArguments -MergedEtl 'M.etl') -join ' '
    Check 'stop_args' ($stop -ceq '-stop AreKaHeap -heap -stop -d M.etl')
    $t0 = [datetime]::new(2026, 12, 6, 9, 17, 58, [System.DateTimeKind]::Utc)
    Check 'trace_start_is_launch_plus_11min' ((Get-TraceStartTime $t0 10) -eq $t0.AddMinutes(11))
    Check 'run_outlives_latest_stop' ((Get-LatestStopSec 10 20) + $STOP_FLUSH_SEC -le $PROBE_RUN_SEC)
    Check 'window_args_default_ok' ((Get-WindowArgsReason 10 20) -ceq '')
    Check 'window_args_zero_delay' ((Get-WindowArgsReason 0 20) -ceq 'bad_delay_minutes:0')
    Check 'window_args_negative_trace' ((Get-WindowArgsReason 10 -5) -ceq 'bad_trace_minutes:-5')
    Check 'window_args_zero_trace' ((Get-WindowArgsReason 10 0) -ceq 'bad_trace_minutes:0')
    Check 'window_args_stop_after_probe_end' ((Get-WindowArgsReason 10 40) -ceq 'window_past_probe_end')
    Check 'window_args_short_ok' ((Get-WindowArgsReason 1 1) -ceq '')
    Check 'trace_start_follows_delay' ((Get-TraceStartTime $t0 3) -eq $t0.AddMinutes(4))
    Check 'trace_done_line' ((Format-TraceDoneLine 'T' 'M.etl') -ceq 'HEAP-TRACE TRACE-DONE trace_stop=T etl=M.etl')
    $runnerText = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'invoke-perf-run.ps1'))
    Check 'probe_run_sec_matches_runner' ($runnerText -match ('(?m)^\$SMOKE_EXIT_MS_PROBE\s*=\s*' + ($PROBE_RUN_SEC * 1000) + '\s*$'))
    Check 'rig_run_sec_matches_runner' ($runnerText -match ('(?m)^\$SMOKE_EXIT_MS_RIG\s*=\s*' + ($RUN_SEC.rig * 1000) + '\s*$'))
    Check 'window_args_rig_ok' ((Get-WindowArgsReason 2 6 'rig') -ceq '')
    Check 'window_args_rig_too_long' ((Get-WindowArgsReason 10 20 'rig') -ceq 'window_past_rig_end')
    Check 'window_args_probe_explicit' ((Get-WindowArgsReason 10 20 'probe') -ceq '')
    Check 'stop_right_after_talk_done' ((Get-LatestStopSec 1 8) -eq 60 + 60 + 480 + 120)
    Check 'window_args_rig_one_eight_ok' ((Get-WindowArgsReason 1 8 'rig') -ceq '')
    Check 'window_args_rig_warm4_window5_ok' ((Get-WindowArgsReason 4 5 'rig') -ceq '')
    Check 'window_args_rig_warm4_window2_ok' ((Get-WindowArgsReason 4 2 'rig') -ceq '')
    Check 'default_out_dir' ((Get-DefaultOutDir) -ceq (Join-Path $TARGET 'perf\heap-trace\heap-1'))
    $noStack = (Get-HeapStartArguments -ArekaPid 4242 -KernelEtl 'K.etl' -HeapEtl 'H.etl' -NoStack) -join ' '
    Check 'start_args_no_stack' ($noStack -ceq '-on PROC_THREAD+LOADER -BufferSize 1024 -MinBuffers 128 -MaxBuffers 1024 -f K.etl -start AreKaHeap -heap -Pids 4242 -BufferSize 1024 -MinBuffers 128 -MaxBuffers 1024 -f H.etl')
    Check 'broker_request_start_no_stack' ((Format-BrokerRequest 'i1' 'start' 42 'C:\o' -NoStack) -ceq '{"id":"i1","action":"start","out_dir":"C:\\o","pid":42,"stack":false}')
    Check 'broker_request_stop_no_stack' ((Format-BrokerRequest 'i1' 'stop' 0 'C:\o' -NoStack) -ceq '{"id":"i1","action":"stop","out_dir":"C:\\o"}')
    $bin = Join-Path $TARGET 'perf\x\bin'
    Check 'exe_in_bin_dir' ((Get-ArekaExePath $bin) -ceq (Join-Path $bin 'areka.exe'))
    Check 'exe_default_release' ((Get-ArekaExePath '') -ceq (Join-Path $TARGET 'release\areka.exe'))
    Check 'runner_args_default_no_bin_dir' (((Get-RunnerArguments 'r.ps1' 'probe' '' 'G' 'B' 'O') -join ' ') -ceq '-NoProfile -File r.ps1 -Profile probe -Build release -GhostRoot G -BalloonRoot B -OutDir O')
    Check 'runner_args_rig_bin_dir' (((Get-RunnerArguments 'r.ps1' 'rig' 'D' 'G' 'B' 'O') -join ' ') -ceq '-NoProfile -File r.ps1 -Profile rig -Build release -GhostRoot G -BalloonRoot B -OutDir O -BinDir D')

    $inside = Join-Path $TARGET 'perf\x'
    Check 'under_target_yes' (Test-UnderTarget $inside)
    Check 'under_target_no_prefix_sibling' (-not (Test-UnderTarget ($TARGET + 'x\perf')))
    Check 'under_target_no_root' (-not (Test-UnderTarget 'C:\tmp\heap'))

    $missing = Join-Path $TARGET 'perf-loop-tmp\heap-trace-selftest-missing'
    Check 'refuse_not_elevated_first' ((Get-RefusalReason -Elevated $false -Xperf $null -MustExist @($missing) -MustBeUnderTarget @() -Out $missing) -ceq 'not_elevated')
    Check 'refuse_no_xperf' ((Get-RefusalReason -Elevated $true -Xperf $null -MustExist @() -MustBeUnderTarget @() -Out $missing) -ceq 'xperf_missing')
    Check 'refuse_missing' ((Get-RefusalReason -Elevated $true -Xperf 'x' -MustExist @($missing) -MustBeUnderTarget @() -Out $missing) -ceq "missing:$missing")
    Check 'refuse_outside' ((Get-RefusalReason -Elevated $true -Xperf 'x' -MustExist @() -MustBeUnderTarget @('C:\tmp\heap') -Out $missing) -ceq 'outside_target:C:\tmp\heap')
    Check 'refuse_out_exists' ((Get-RefusalReason -Elevated $true -Xperf 'x' -MustExist @() -MustBeUnderTarget @() -Out $TARGET) -ceq "out_dir_exists:$TARGET")
    Check 'accept' ((Get-RefusalReason -Elevated $true -Xperf 'x' -MustExist @($TARGET) -MustBeUnderTarget @($inside) -Out $missing) -ceq '')

    $tmp = Join-Path $TARGET 'perf-loop-tmp'
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    $log = Join-Path $tmp 'heap-trace-selftest.log'
    [System.IO.File]::WriteAllText($log, "a event=`"steady_talk_done`"`n")
    $off = [long][System.IO.File]::ReadAllBytes($log).Length
    Check 'talk_done_old_line_ignored' (-not (Test-NewTalkDone $log ([ref]$off)))
    [System.IO.File]::AppendAllText($log, "b event=`"steady_talk_done_close`"`n")
    Check 'talk_done_close_not_matched' (-not (Test-NewTalkDone $log ([ref]$off)))
    [System.IO.File]::AppendAllText($log, "c event=`"steady_talk_done`"`n")
    Check 'talk_done_new_line_matched' (Test-NewTalkDone $log ([ref]$off))
    Remove-Item -LiteralPath $log -Force

    $resultFile = Join-Path $tmp 'heap-trace-selftest-result.txt'
    [System.IO.File]::WriteAllLines($resultFile, @('areka_pid = 1'))
    Add-ResultLine $resultFile (Format-ResultLine 1 'pid=1')
    $resultLines = [System.IO.File]::ReadAllLines($resultFile)
    Check 'result_line_appended_to_file' ($resultLines.Count -eq 2 -and $resultLines[0] -ceq 'areka_pid = 1' -and $resultLines[1] -ceq 'HEAP-TRACE RESULT code=1 pid=1')
    Remove-Item -LiteralPath $resultFile -Force

    Check 'broker_request_start' ((Format-BrokerRequest 'i1' 'start' 42 'C:\o') -ceq '{"id":"i1","action":"start","out_dir":"C:\\o","pid":42}')
    Check 'broker_request_stop' ((Format-BrokerRequest 'i1' 'stop' 0 'C:\o') -ceq '{"id":"i1","action":"stop","out_dir":"C:\\o"}')
    $bl = @('BROKER RESULT id=i10 action=start code=0 detail=x', 'BROKER RESULT id=i1 action=start code=3 detail=y')
    Check 'broker_result_exact_id' ((Get-BrokerResultCode $bl 'i1') -eq 3)
    Check 'broker_result_missing' ($null -eq (Get-BrokerResultCode $bl 'i2'))

    Write-Info "HEAP-TRACE SELFTEST ok=$($script:stOk) ng=$($script:stNg)"
    if ($script:stNg -eq 0) { return $EXIT_OK } else { return $EXIT_FAILED }
}

function Format-BrokerRequest {
    param([string]$Id, [string]$Action, [int]$ArekaPid, [string]$Dir, [switch]$NoStack)
    $r = [ordered]@{ id = $Id; action = $Action; out_dir = $Dir }
    if ($Action -ceq 'start') { $r.pid = $ArekaPid; if ($NoStack) { $r.stack = $false } }
    return ($r | ConvertTo-Json -Compress)
}

function Get-BrokerResultCode {
    param([string[]]$Lines, [string]$Id)
    foreach ($l in $Lines) {
        if ($l -match "^BROKER RESULT id=$([regex]::Escape($Id)) action=\S+ code=(-?[0-9]+) ") { return [int]$Matches[1] }
    }
    return $null
}

function Invoke-Broker {
    param([string]$Action, [int]$ArekaPid)
    $id = [guid]::NewGuid().ToString()
    $null = New-Item -ItemType Directory -Force -Path $BROKER_IO
    [System.IO.File]::WriteAllText((Join-Path $BROKER_IO 'request.json'), (Format-BrokerRequest $id $Action $ArekaPid $OutDir -NoStack:$NoStack))
    $o = & schtasks.exe /run /tn $BROKER_TASK 2>&1
    if ($LASTEXITCODE -ne 0) { throw "schtasks /run $BROKER_TASK failed (code=$LASTEXITCODE): $($o -join ' ')" }
    $resultFile = Join-Path $BROKER_IO 'result.txt'
    $deadline = (Get-Date).AddSeconds($BROKER_WAIT_SEC[$Action])
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Seconds 1
        if (-not (Test-Path -LiteralPath $resultFile)) { continue }
        $lines = [System.IO.File]::ReadAllLines($resultFile)
        $c = Get-BrokerResultCode $lines $id
        if ($null -ne $c) {
            if ($c -ne 0) { throw "broker $Action failed: $(($lines | Where-Object { $_ -like "*id=$id *" }) -join ' ')" }
            return
        }
    }
    throw "broker $Action gave no result within $($BROKER_WAIT_SEC[$Action]) s (id=$id)"
}

if ($SelfTest) {
    $code = Invoke-SelfTest
    Write-Result $code 'mode=selftest'
    exit $code
}

$sample = Join-Path $TARGET 'nar-samples\manual\emo2\ghost\emo2'
if (-not $GhostRoot)   { $GhostRoot = $sample }
if (-not $BalloonRoot) { $BalloonRoot = Join-Path $sample 'balloon\emo2-kakukaku' }
if (-not $OutDir)      { $OutDir = Get-DefaultOutDir }
$OutDir   = [System.IO.Path]::GetFullPath($OutDir).TrimEnd('\')
$exe      = Get-ArekaExePath $BinDir
$binFull  = Split-Path -Parent $exe
$helper   = Join-Path $binFull 'areka-shiori-host.x86.exe'
$runner   = Join-Path $PSScriptRoot 'invoke-perf-run.ps1'
$xperf    = Get-XperfPath

$reason = Get-WindowArgsReason $DelayMinutes $TraceMinutes $Profile
if (-not $reason) { $reason = Get-RefusalReason -Elevated ($Broker -or (Test-Elevated)) -Xperf $xperf `
    -MustExist @($GhostRoot, $BalloonRoot, $exe, $helper, (Join-Path $binFull 'areka.pdb')) `
    -MustBeUnderTarget @($GhostRoot, $BalloonRoot, $OutDir) -Out $OutDir }
if ($reason) {
    $code = if ($reason -in 'not_elevated', 'xperf_missing') { $EXIT_UNAVAILABLE } else { $EXIT_BAD_ARGS }
    if ($reason -eq 'not_elevated') { Write-Problem 'error: heap tracing needs an elevated PowerShell (Run as administrator). Nothing was started.' }
    else { Write-Problem "error: cannot start: $reason" }
    Write-Result $code "reason=$reason"
    exit $code
}

$kernelEtl = Join-Path $OutDir 'kernel.etl'
$heapRaw   = Join-Path $OutDir 'heap.raw.etl'
$merged    = Join-Path $OutDir 'heap.etl'
$runLog    = Join-Path $OutDir 'run.log'
$runnerOut = "$OutDir.runner.txt"
$traceOn = $false; $proc = $null; $code = $EXIT_FAILED; $extra = ''
$traceStartUtc = '-'; $traceStopUtc = '-'

function Stop-HeapTrace {
    if ($Broker) { Invoke-Broker 'stop' 0 } else {
        $out = & $xperf @(Get-HeapStopArguments -MergedEtl $merged) 2>&1
        if ($LASTEXITCODE -ne 0) { throw "xperf stop failed (code=$LASTEXITCODE): $($out -join ' ')" }
    }
    $script:traceOn = $false
    $script:traceStopUtc = Get-UtcStamp
}

function Assert-RunnerAlive {
    if ($proc.HasExited) { throw "the run ended early (invoke-perf-run code=$($proc.ExitCode)); see $runnerOut" }
}

try {
    $scriptStart = Get-Date
    $runnerArgs = Get-RunnerArguments $runner $Profile $(if ($BinDir) { $binFull } else { '' }) $GhostRoot $BalloonRoot $OutDir
    $proc = Start-Process -FilePath (Get-PwshPath) -ArgumentList $runnerArgs -NoNewWindow -PassThru `
        -RedirectStandardOutput $runnerOut -RedirectStandardError "$runnerOut.err"
    # Start-Process の ExitCode は握り（Handle）を先に取っておかないと空になる
    $null = $proc.Handle
    Write-Info "run started: out=$OutDir"

    $areka = $null
    $deadline = (Get-Date).AddSeconds($PID_WAIT_SEC)
    while (-not $areka) {
        Assert-RunnerAlive
        if ((Get-Date) -gt $deadline) { throw "areka did not start within $PID_WAIT_SEC s" }
        Start-Sleep -Seconds 1
        $areka = Get-Process -Name 'areka' -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq $exe -and $_.StartTime -ge $scriptStart } | Select-Object -First 1
    }
    $traceAt = Get-TraceStartTime $areka.StartTime $DelayMinutes
    Write-Info "areka pid=$($areka.Id) trace_start_at=$($traceAt.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))"
    while ((Get-Date) -lt $traceAt) { Assert-RunnerAlive; Start-Sleep -Seconds 5 }

    if ($Broker) { Invoke-Broker 'start' $areka.Id } else {
        $out = & $xperf @(Get-HeapStartArguments -ArekaPid $areka.Id -KernelEtl $kernelEtl -HeapEtl $heapRaw -NoStack:$NoStack) 2>&1
        if ($LASTEXITCODE -ne 0) { throw "xperf start failed (code=$LASTEXITCODE): $($out -join ' ')" }
    }
    $traceOn = $true
    $traceStartUtc = Get-UtcStamp
    Write-Info "heap trace on: $traceStartUtc (for $TraceMinutes min)"

    $stopAt = (Get-Date).AddMinutes($TraceMinutes)
    while ((Get-Date) -lt $stopAt) { Assert-RunnerAlive; Start-Sleep -Seconds 5 }
    $offset = [long]0
    if (Test-Path -LiteralPath $runLog) { $offset = (Get-Item -LiteralPath $runLog).Length }
    $deadline = (Get-Date).AddSeconds($TALK_DONE_WAIT_SEC)
    $seen = $false
    while (-not $seen -and (Get-Date) -lt $deadline) {
        Start-Sleep -Seconds 1
        $seen = Test-NewTalkDone $runLog ([ref]$offset)
    }
    $stopRequestUtc = Get-UtcStamp
    Stop-HeapTrace
    Write-Info "heap trace off: $traceStopUtc talk_done_seen=$seen -> $merged"
    $doneLine = Format-TraceDoneLine $traceStopUtc $merged
    Write-Info $doneLine
    Add-ResultLine (Join-Path $OutDir 'heap-trace.txt') $doneLine

    if (-not $proc.WaitForExit($RUN_END_WAIT_SEC * 1000)) { throw "the run did not end within $RUN_END_WAIT_SEC s" }
    $proc.WaitForExit()
    $lines = @(
        "areka_pid = $($areka.Id)",
        "areka_start_utc = $($areka.StartTime.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ'))",
        "trace_start_utc = $traceStartUtc",
        "stop_request_utc = $stopRequestUtc",
        "trace_stop_utc = $traceStopUtc",
        "talk_done_seen = $seen",
        "merged_etl = $merged",
        "runner_exit_code = $($proc.ExitCode)"
    )
    [System.IO.File]::AppendAllLines((Join-Path $OutDir 'heap-trace.txt'), [string[]]$lines)
    $code = if ($proc.ExitCode -eq 0) { $EXIT_OK } else { $EXIT_FAILED }
    $extra = "pid=$($areka.Id) trace_start=$traceStartUtc trace_stop=$traceStopUtc runner_code=$($proc.ExitCode) etl=$merged"
} catch {
    Write-Problem "error: $(Format-UnexpectedError -ErrorRecord $_)"
    $code = $EXIT_FAILED
} finally {
    if ($traceOn) {
        try { Stop-HeapTrace; Write-Problem "heap trace stopped after a failure -> $merged" }
        catch { Write-Problem "error: could not stop the heap trace; run as admin: `"$xperf`" -stop $SESSION_NAME -heap -stop" }
    }
    $resultFile = Join-Path $OutDir 'heap-trace.txt'
    Write-Result $code $extra $(if (Test-Path -LiteralPath $OutDir -PathType Container) { $resultFile } else { '' })
}
exit $code
