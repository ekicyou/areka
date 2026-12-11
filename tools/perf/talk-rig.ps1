#Requires -Version 7.0
<#
================================================================================
talk-rig.ps1 — 待機のトークの伸びを 15 分で測る仕掛けを 1 コマンドで回す起こし役

何をするか:
  1. 実行体の組（areka.exe・areka.pdb・areka-shiori-host.x86.exe）を bin-on\・bin-off\ へ、
     検体（-SourceGhost の根）を ghost-on\・ghost-off\ へ写す
  2. 写しの ghost\emo2\ghost\master\pasta.toml の [ghost] の talk_interval_min／max を、
     トークありは 10／10、トークなしは 86400／86400 に書き換えて読み返し、写しの
     ghost\master\profile\pasta\save\ を消す（保存した間隔が pasta.toml より勝つため）。元の検体は変えない
  3. トークあり（heap-trace.ps1 -Broker -Profile rig -NoStack・記録は起動から 3〜9 分）と
     トークなし（invoke-perf-run.ps1 -Profile rig）の 13 分の走りを同時に起こし、両方の終わりを待つ
  4. heap-map.py <on>\heap.etl --no-stack と talk_rig.py で読み、TALK-RIG RESULT の行を最後に出す

置き場: <worktree>\target\perf\talk-rig\<Name>\ の下（on\・off\・bin-on\・bin-off\・ghost-on\・
  ghost-off\・talk-rig-detail.txt・heap-trace.out.txt・off.runner.txt）。在れば断る。
走りはメモリだけの観測で、静寂の確かめ・机を使わない。xperf の記録の止めは heap-trace.ps1 が必ず行う。

選び:
  -WithStack      経路つきの記録（-DelayMinutes 4 -TraceMinutes 2・トークの間隔 6 秒・-NoStack なし）。トークありの走りだけを起こし、
                  heap-map.py --run-dir で読む（talk_rig.py は起こさない）。HEAP-MAP RESULT の行をそのまま出し、
                  最後の行は TALK-RIG RESULT code=<n> name=<名> mode=stack heap_map_code=<n> heap_map=<dir>。
                  -TalkOnly・-OffRun・-HourPerTalkKb とは組めない（with_stack_single_run・終了コード 3）
  -TalkOnly       2 本を同時に起こせないときの退き道。トークありだけを先に回し、-OffRun が無ければその後に
                  トークなしを回す（約 27 分）。-OffRun <前の走りの off\> があればそれを読みに使う
  -HourPerTalkKb  1 時間の走りの per_talk_kb（talk_rig.py の比べ）

終了コード: 0 成功／1 道具の失敗（走りが早く終わった・xperf の失敗・読みの失敗）／3 引数・前提の不正
  （出力先が在る・target\ の外・組や検体が欠ける・間隔の読み返しが違う・選びの組み合わせ）／4 数えるのに要る出来事の欠け
標準出力の最後に 1 行: TALK-RIG RESULT code=<n> …（経路なしは talk_rig.py の行をそのまま）

使い方:
  pwsh -NoProfile -File <worktree>\tools\perf\talk-rig.ps1 -BinDir <dir> -Name exe-base [-HourPerTalkKb 6.8]
  pwsh -NoProfile -File <worktree>\tools\perf\talk-rig.ps1 -BinDir <dir> -Name stack-1 -WithStack
  pwsh -NoProfile -File <worktree>\tools\perf\talk-rig.ps1 -SelfTest   （areka も xperf も起こさない）
================================================================================
#>
[CmdletBinding()]
param(
    [string]$BinDir,
    [string]$Name,
    [string]$SourceGhost,
    [switch]$WithStack,
    [switch]$TalkOnly,
    [string]$OffRun,
    [double]$HourPerTalkKb = 0,
    [switch]$SelfTest
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'perf-tool-base.ps1')

$EXIT_OK = 0; $EXIT_FAILED = 1; $EXIT_BAD_ARGS = 3; $EXIT_MISSING = 4

$TALK_ON_SEC   = 10
$TALK_STACK_SEC = 6
$TALK_OFF_SEC  = 86400
$GHOST_DIR     = 'ghost\emo2'
$BALLOON_DIR   = 'balloon\emo2-kakukaku'
$PASTA_TOML    = 'ghost\master\pasta.toml'
$PASTA_SAVE    = 'ghost\master\profile\pasta\save'
$BIN_SET       = @('areka.exe', 'areka.pdb', 'areka-shiori-host.x86.exe')
$NAME_PATTERN  = '^[A-Za-z0-9][A-Za-z0-9._-]*$'

$ROOT   = $PERF_TOOL_REPO_ROOT
$TARGET = Join-Path $ROOT 'target'

function Test-UnderTarget {
    param([string]$Path)
    $full = [System.IO.Path]::GetFullPath($Path).TrimEnd('\')
    return $full.StartsWith($TARGET.TrimEnd('\') + '\', [System.StringComparison]::OrdinalIgnoreCase)
}

# 出力先の不正の語（空なら良い）
function Get-OutDirReason {
    param([string]$Out)
    if (-not (Test-UnderTarget $Out)) { return "outside_target:$Out" }
    if (Test-Path -LiteralPath $Out) { return "out_dir_exists:$Out" }
    return ''
}

# 組・検体の欠けの語（空なら良い）
function Get-InputReason {
    param([string]$Bin, [string]$Source)
    foreach ($f in $BIN_SET) {
        $p = Join-Path $Bin $f
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { return "missing:$p" }
    }
    $toml = Join-Path $Source (Join-Path $GHOST_DIR $PASTA_TOML)
    if (-not (Test-Path -LiteralPath $toml -PathType Leaf)) { return "missing:$toml" }
    $balloon = Join-Path $Source (Join-Path $GHOST_DIR $BALLOON_DIR)
    if (-not (Test-Path -LiteralPath $balloon -PathType Container)) { return "missing:$balloon" }
    return ''
}

# [ghost] の talk_interval_min／max を Seconds にする。無ければ節の頭に足し、節が無ければ末尾に足す
function Set-TalkInterval {
    param([string]$TomlPath, [int]$Seconds)
    $text = [System.IO.File]::ReadAllText($TomlPath)
    $nl = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    $lines = [System.Collections.Generic.List[string]]::new([string[]]($text -split "`r?`n"))
    $wanted = @("talk_interval_min = $Seconds", "talk_interval_max = $Seconds")
    $head = -1; $inGhost = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $t = $lines[$i].Trim()
        if ($t -match '^\[') { $inGhost = $t -match '^\[\s*ghost\s*\]\s*(#.*)?$'; if ($inGhost) { $head = $i }; continue }
        if ($inGhost -and $t -match '^talk_interval_(min|max)\s*=') { $lines.RemoveAt($i); $i-- }
    }
    if ($head -ge 0) { $lines.InsertRange($head + 1, [string[]]$wanted) }
    else {
        if ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -eq '') { $lines.RemoveAt($lines.Count - 1) }
        $lines.AddRange([string[]](@('', '[ghost]') + $wanted + @('')))
    }
    [System.IO.File]::WriteAllText($TomlPath, ($lines -join $nl), [System.Text.UTF8Encoding]::new($false))
}

function Test-TalkInterval {
    param([string]$TomlPath, [int]$Seconds)
    $toml = Read-TomlSections -Text ([System.IO.File]::ReadAllText($TomlPath))
    return ((Get-TomlInt $toml 'ghost' 'talk_interval_min') -eq $Seconds) -and
        ((Get-TomlInt $toml 'ghost' 'talk_interval_max') -eq $Seconds)
}

# 検体の写しを作り、間隔を書き換え、保存を消す。読み返しが違えば $false
function New-GhostCopy {
    param([string]$Source, [string]$Dest, [int]$Seconds)
    Copy-Item -LiteralPath $Source -Destination $Dest -Recurse
    $folder = Join-Path $Dest $GHOST_DIR
    $toml = Join-Path $folder $PASTA_TOML
    Set-TalkInterval $toml $Seconds
    $save = Join-Path $folder $PASTA_SAVE
    if (Test-Path -LiteralPath $save) { Remove-Item -LiteralPath $save -Recurse -Force }
    return (Test-TalkInterval $toml $Seconds) -and -not (Test-Path -LiteralPath $save)
}

function New-BinCopy {
    param([string]$Bin, [string]$Dest)
    $null = New-Item -ItemType Directory -Path $Dest
    foreach ($f in $BIN_SET) { Copy-Item -LiteralPath (Join-Path $Bin $f) -Destination $Dest }
}

function Get-OnTalkSeconds {
    param([switch]$Stack)
    if ($Stack) { return $TALK_STACK_SEC }
    return $TALK_ON_SEC
}

function Get-TraceArguments {
    param([string]$Script, [string]$Bin, [string]$Ghost, [string]$Out, [switch]$Stack)
    $window = if ($Stack) { @('-DelayMinutes', '4', '-TraceMinutes', '2') } else { @('-DelayMinutes', '2', '-TraceMinutes', '6', '-NoStack') }
    return @('-NoProfile', '-File', $Script, '-Broker', '-Profile', 'rig', '-BinDir', $Bin,
        '-GhostRoot', (Join-Path $Ghost $GHOST_DIR), '-BalloonRoot', (Join-Path $Ghost (Join-Path $GHOST_DIR $BALLOON_DIR))) +
        $window + @('-OutDir', $Out)
}

function Get-HeapMapArguments {
    param([string]$Script, [string]$OnDir, [string]$BinOn, [switch]$Stack)
    $common = @($Script, (Join-Path $OnDir 'heap.etl'), '--out', (Join-Path $OnDir 'heap-map'), '--symbol-path', $BinOn)
    if ($Stack) { return $common + @('--run-dir', $OnDir) }
    return $common + @('--no-stack')
}

function Get-RigOutDir {
    param([string]$RunName)
    return [System.IO.Path]::GetFullPath((Join-Path $TARGET "perf\talk-rig\$RunName")).TrimEnd('\')
}

# 経路つきはトークありの走り 1 本だけなので、経路なしの比べの選びと組めない
function Get-ModeReason {
    param([bool]$Stack, [bool]$Talk, [string]$Off, [double]$HourKb)
    if ($Stack -and ($Talk -or $Off -or $HourKb -gt 0)) { return 'with_stack_single_run' }
    return ''
}

function Get-OffRunArguments {
    param([string]$Script, [string]$Bin, [string]$Ghost, [string]$Out)
    return @('-NoProfile', '-File', $Script, '-Profile', 'rig', '-Build', 'release', '-BinDir', $Bin,
        '-GhostRoot', (Join-Path $Ghost $GHOST_DIR), '-BalloonRoot', (Join-Path $Ghost (Join-Path $GHOST_DIR $BALLOON_DIR)),
        '-OutDir', $Out)
}

function Format-RigResult {
    param([int]$Code, [string]$Extra)
    return ("TALK-RIG RESULT code=$Code name=$Name $Extra").TrimEnd()
}

function Invoke-SelfTest {
    function Check([string]$CheckName, [bool]$Cond) {
        if ($Cond) { $script:stOk++ } else { $script:stNg++; Write-Problem "selftest ng: $CheckName" }
    }
    $script:stOk = 0; $script:stNg = 0
    $tmp = Join-Path $TARGET ('perf-loop-tmp\talk-rig-selftest-' + [guid]::NewGuid().ToString('N'))
    try {
        $src = Join-Path $tmp 'src'
        $folder = Join-Path $src $GHOST_DIR
        $master = Join-Path $folder 'ghost\master'
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $folder $PASTA_SAVE), (Join-Path $folder $BALLOON_DIR)
        [System.IO.File]::WriteAllText((Join-Path $folder (Join-Path $PASTA_SAVE 'save.dat')), 'x')
        $orig = "[package]`r`nname = `"emo2`"`r`n`r`n[ghost]`r`ntalk_interval_min = 180`r`nhour_margin = 30`r`ntalk_interval_max = 300`r`n`r`n[other]`r`ntalk_interval_min = 5`r`n"
        $tomlPath = Join-Path $master 'pasta.toml'
        [System.IO.File]::WriteAllText($tomlPath, $orig)

        $on = Join-Path $tmp 'ghost-on'
        Check 'copy_on_ok' (New-GhostCopy $src $on $TALK_ON_SEC)
        $onToml = Join-Path $on (Join-Path $GHOST_DIR $PASTA_TOML)
        $onText = [System.IO.File]::ReadAllText($onToml)
        Check 'on_interval_10' (Test-TalkInterval $onToml 10)
        Check 'on_keys_replaced' (([regex]::Matches($onText, '(?m)^talk_interval_m(in|ax) = 10\r?$')).Count -eq 2 -and -not $onText.Contains('= 180') -and -not $onText.Contains('= 300'))
        Check 'on_other_section_kept' ($onText.Contains("[other]`r`ntalk_interval_min = 5"))
        Check 'on_other_keys_kept' ($onText.Contains('hour_margin = 30') -and $onText.Contains('name = "emo2"'))
        Check 'on_talk_sec_plain_10' ((Get-OnTalkSeconds) -eq 10)
        Check 'on_talk_sec_stack_6' ((Get-OnTalkSeconds -Stack) -eq 6)
        Check 'on_save_removed' (-not (Test-Path -LiteralPath (Join-Path $on (Join-Path $GHOST_DIR $PASTA_SAVE))))
        $off = Join-Path $tmp 'ghost-off'
        Check 'copy_off_ok' (New-GhostCopy $src $off $TALK_OFF_SEC)
        Check 'off_interval_86400' (Test-TalkInterval (Join-Path $off (Join-Path $GHOST_DIR $PASTA_TOML)) 86400)
        Check 'source_unchanged' ([System.IO.File]::ReadAllText($tomlPath) -ceq $orig)
        Check 'source_save_kept' (Test-Path -LiteralPath (Join-Path $folder (Join-Path $PASTA_SAVE 'save.dat')))

        $bare = Join-Path $tmp 'bare.toml'
        [System.IO.File]::WriteAllText($bare, "[package]`nname = `"x`"`n")
        Set-TalkInterval $bare 10
        Check 'no_ghost_section_added' (Test-TalkInterval $bare 10)
        $noKeys = Join-Path $tmp 'nokeys.toml'
        [System.IO.File]::WriteAllText($noKeys, "[ghost] # g`nspot_newlines = 1`n")
        Set-TalkInterval $noKeys 86400
        Check 'ghost_without_keys_added' ((Test-TalkInterval $noKeys 86400) -and [System.IO.File]::ReadAllText($noKeys).Contains('spot_newlines = 1'))
        Check 'readback_mismatch_detected' (-not (Test-TalkInterval $tomlPath 10))

        Check 'out_ok' ((Get-OutDirReason (Join-Path $tmp 'new')) -ceq '')
        Check 'out_exists' ((Get-OutDirReason $on) -ceq "out_dir_exists:$on")
        Check 'out_outside_target' ((Get-OutDirReason 'C:\tmp\rig') -ceq 'outside_target:C:\tmp\rig')
        Check 'out_prefix_sibling' ((Get-OutDirReason ($TARGET + 'x\rig')).StartsWith('outside_target:'))

        $bin = Join-Path $tmp 'bin'
        $null = New-Item -ItemType Directory -Path $bin
        foreach ($f in $BIN_SET) { [System.IO.File]::WriteAllText((Join-Path $bin $f), 'b') }
        Check 'input_ok' ((Get-InputReason $bin $src) -ceq '')
        Remove-Item -LiteralPath (Join-Path $bin 'areka.pdb')
        Check 'input_missing_pdb' ((Get-InputReason $bin $src) -ceq ('missing:' + (Join-Path $bin 'areka.pdb')))
        Check 'input_missing_ghost' ((Get-InputReason $bin (Join-Path $tmp 'none')).StartsWith('missing:'))
        Check 'name_ok' ('exe-base' -match $NAME_PATTERN)
        Check 'name_no_parent' (-not ('..\x' -match $NAME_PATTERN))

        $trace = (Get-TraceArguments 'h.ps1' 'B' 'G' 'O') -join ' '
        Check 'trace_args_no_stack' ($trace -ceq '-NoProfile -File h.ps1 -Broker -Profile rig -BinDir B -GhostRoot G\ghost\emo2 -BalloonRoot G\ghost\emo2\balloon\emo2-kakukaku -DelayMinutes 2 -TraceMinutes 6 -NoStack -OutDir O')
        $traceStack = (Get-TraceArguments 'h.ps1' 'B' 'G' 'O' -Stack) -join ' '
        Check 'trace_args_with_stack' ($traceStack -ceq '-NoProfile -File h.ps1 -Broker -Profile rig -BinDir B -GhostRoot G\ghost\emo2 -BalloonRoot G\ghost\emo2\balloon\emo2-kakukaku -DelayMinutes 4 -TraceMinutes 2 -OutDir O')
        Check 'out_dir_talk_rig' ((Get-RigOutDir 'stack-1') -ceq (Join-Path $TARGET 'perf\talk-rig\stack-1'))
        Check 'mode_stack_alone_ok' ((Get-ModeReason -Stack $true -Talk $false -Off '' -HourKb 0) -ceq '')
        Check 'mode_plain_ok' ((Get-ModeReason -Stack $false -Talk $true -Off 'x' -HourKb 6.8) -ceq '')
        Check 'mode_stack_talk_only' ((Get-ModeReason -Stack $true -Talk $true -Off '' -HourKb 0) -ceq 'with_stack_single_run')
        Check 'mode_stack_off_run' ((Get-ModeReason -Stack $true -Talk $false -Off 'x' -HourKb 0) -ceq 'with_stack_single_run')
        Check 'mode_stack_hour_kb' ((Get-ModeReason -Stack $true -Talk $false -Off '' -HourKb 6.8) -ceq 'with_stack_single_run')
        $mapStack = (Get-HeapMapArguments 'm.py' 'ON' 'BIN' -Stack) -join ' '
        Check 'map_args_with_stack' ($mapStack -ceq 'm.py ON\heap.etl --out ON\heap-map --symbol-path BIN --run-dir ON')
        $mapPlain = (Get-HeapMapArguments 'm.py' 'ON' 'BIN') -join ' '
        Check 'map_args_no_stack' ($mapPlain -ceq 'm.py ON\heap.etl --out ON\heap-map --symbol-path BIN --no-stack')
        $offArgs = (Get-OffRunArguments 'r.ps1' 'B' 'G' 'O') -join ' '
        Check 'off_run_args' ($offArgs -ceq '-NoProfile -File r.ps1 -Profile rig -Build release -BinDir B -GhostRoot G\ghost\emo2 -BalloonRoot G\ghost\emo2\balloon\emo2-kakukaku -OutDir O')
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    }
    Write-Info "TALK-RIG SELFTEST ok=$($script:stOk) ng=$($script:stNg)"
    if ($script:stNg -eq 0) { return $EXIT_OK } else { return $EXIT_FAILED }
}

function Start-Pwsh {
    param([string[]]$Arguments, [string]$OutFile)
    $p = Start-Process -FilePath (Get-PwshPath) -ArgumentList $Arguments -NoNewWindow -PassThru `
        -RedirectStandardOutput $OutFile -RedirectStandardError "$OutFile.err"
    # Start-Process の ExitCode は握り（Handle）を先に取っておかないと空になる
    $null = $p.Handle
    return $p
}

function Wait-Pwsh {
    param([System.Diagnostics.Process]$Process)
    if (-not $Process) { return $EXIT_OK }
    $Process.WaitForExit()
    return $Process.ExitCode
}

if ($SelfTest) {
    $code = Invoke-SelfTest
    Write-Info (Format-RigResult $code 'mode=selftest')
    exit $code
}

$started = Get-Date
if (-not $SourceGhost) { $SourceGhost = Join-Path $TARGET 'nar-samples\manual\emo2' }
$reason = ''
if (-not $BinDir) { $reason = 'bin_dir_not_given' }
elseif (-not $Name -or $Name -notmatch $NAME_PATTERN) { $reason = "bad_name:$Name" }
elseif (Get-ModeReason -Stack $WithStack.IsPresent -Talk $TalkOnly.IsPresent -Off $OffRun -HourKb $HourPerTalkKb) { $reason = 'with_stack_single_run' }
elseif ($OffRun -and -not $TalkOnly) { $reason = 'off_run_needs_talk_only' }
elseif ($HourPerTalkKb -lt 0) { $reason = "bad_hour_per_talk_kb:$HourPerTalkKb" }
if (-not $reason) {
    $out = Get-RigOutDir $Name
    $reason = Get-OutDirReason $out
}
if (-not $reason) { $reason = Get-InputReason $BinDir $SourceGhost }
if (-not $reason -and $OffRun -and -not (Test-Path -LiteralPath (Join-Path $OffRun 'procs.csv') -PathType Leaf)) { $reason = "missing:$OffRun\procs.csv" }
if ($reason) {
    Write-Problem "error: cannot start: $reason"
    Write-Info (Format-RigResult $EXIT_BAD_ARGS "reason=$reason")
    exit $EXIT_BAD_ARGS
}

$onDir  = Join-Path $out 'on'
$noOffRun = $WithStack -or $OffRun
$mode = if ($WithStack) { 'mode=stack ' } else { '' }
$offDir = if ($OffRun) { [System.IO.Path]::GetFullPath($OffRun).TrimEnd('\') } else { Join-Path $out 'off' }
$null = New-Item -ItemType Directory -Path $out
$copyOk = $true
New-BinCopy $BinDir (Join-Path $out 'bin-on')
$copyOk = (New-GhostCopy $SourceGhost (Join-Path $out 'ghost-on') (Get-OnTalkSeconds -Stack:$WithStack)) -and $copyOk
if (-not $noOffRun) {
    New-BinCopy $BinDir (Join-Path $out 'bin-off')
    $copyOk = (New-GhostCopy $SourceGhost (Join-Path $out 'ghost-off') $TALK_OFF_SEC) -and $copyOk
}
if (-not $copyOk) {
    Write-Problem "error: talk interval did not read back in the ghost copies under $out"
    Write-Info (Format-RigResult $EXIT_BAD_ARGS 'reason=interval_readback')
    exit $EXIT_BAD_ARGS
}

$traceArgs = Get-TraceArguments (Join-Path $PSScriptRoot 'heap-trace.ps1') (Join-Path $out 'bin-on') (Join-Path $out 'ghost-on') $onDir -Stack:$WithStack
$offArgs   = Get-OffRunArguments (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') (Join-Path $out 'bin-off') (Join-Path $out 'ghost-off') $offDir
$onProc = $null; $offProc = $null; $onCode = $EXIT_FAILED; $offCode = $EXIT_FAILED
try {
    $onProc = Start-Pwsh $traceArgs (Join-Path $out 'heap-trace.out.txt')
    Write-Info "[talk-rig] talk-on run started: $onDir"
    if ($TalkOnly) { $onCode = Wait-Pwsh $onProc }
    if (-not $noOffRun -and -not ($TalkOnly -and $onCode -ne 0)) {
        $offProc = Start-Pwsh $offArgs (Join-Path $out 'off.runner.txt')
        Write-Info "[talk-rig] talk-off run started: $offDir"
    }
} catch {
    Write-Problem "error: $(Format-UnexpectedError -ErrorRecord $_)"
} finally {
    # 片方の起こしの失敗でも、起きた方の終わりは待つ（heap-trace.ps1 が記録を止めるまで）
    $onCode = Wait-Pwsh $onProc
    $offCode = if ($noOffRun) { $EXIT_OK } else { Wait-Pwsh $offProc }
}
Write-Info "[talk-rig] runs ended: on_code=$onCode off_code=$offCode"
if (-not $onProc -or (-not $noOffRun -and -not $offProc) -or $onCode -ne 0 -or $offCode -ne 0) {
    Write-Info (Format-RigResult $EXIT_FAILED "${mode}reason=run_failed on_code=$onCode off_code=$offCode out=$out")
    exit $EXIT_FAILED
}

$python = Get-PythonCommand
if (-not $python) {
    Write-Info (Format-RigResult $EXIT_FAILED "${mode}reason=python_missing")
    exit $EXIT_FAILED
}
$mapDir = Join-Path $onDir 'heap-map'
$mapArgs = Get-HeapMapArguments (Join-Path $PSScriptRoot 'heap-map.py') $onDir (Join-Path $out 'bin-on') -Stack:$WithStack
$map = Invoke-PythonChild -Python $python -Arguments $mapArgs
if ($map.Code -notin 0, $EXIT_MISSING) {
    Write-Info (Format-RigResult $EXIT_FAILED "${mode}reason=heap_map_failed heap_map_code=$($map.Code)")
    exit $EXIT_FAILED
}
if ($WithStack) {
    Write-Info (Format-RigResult $map.Code "mode=stack heap_map_code=$($map.Code) heap_map=$mapDir")
    exit $map.Code
}

$rigArgs = @((Join-Path $PSScriptRoot 'talk_rig.py'), '--on', $onDir, '--off', $offDir, '--name', $Name,
    '--elapsed-sec', [string][int]((Get-Date) - $started).TotalSeconds, '--out', (Join-Path $out 'talk-rig-detail.txt'),
    '--heap-summary', (Join-Path $mapDir 'heap-map-summary.txt'))
if ($HourPerTalkKb -gt 0) { $rigArgs += @('--hour-per-talk-kb', [string]$HourPerTalkKb) }
$rig = Invoke-PythonChild -Python $python -Arguments $rigArgs -Quiet
foreach ($l in @($rig.Err) + @($rig.Out)) { if ($l) { Write-Info $l } }
exit $rig.Code
