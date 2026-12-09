#Requires -Version 7.0
<#
================================================================================
perf-loop.selftest3.ps1 — perf-loop 側の自分の検査（3 本目＝目標定義の任意の鍵の束）

呼び方・出力・終了・決まりは perf-loop.selftest.ps1 と同じ:
  pwsh -NoProfile -File tools/perf/perf-loop.selftest3.ps1（引数なし）
  赤の検査だけ 'NG <検査の名前>: <理由>'、最後に 'PERF-LOOP-SELFTEST3 RESULT ok=<n> ng=<m> code=<0|1>'。
  骨組みは perf-loop.selftest-base.ps1。本物の cargo・python・xperf を呼ばない（子として起こすのは pwsh だけ）。

鍵（[goal] out_root・[levels] verdict_runs／rank_rust_log_extra／ab_rust_log_extra／recheck_profile・
[target] final_criteria・[companions]）の有る見本と無い見本の両方を回し、無いときは今の振る舞いのままであることを確かめる。
================================================================================
#>

. (Join-Path $PSScriptRoot 'perf-loop.selftest-base.ps1')

#: 鍵を全部持つ目標定義の見本（値は goals/idle-cpu-load.toml と同じ形）
$SelfTestKeysToml = @(
    '[goal]', 'name = "selftest"', 'out_root = "target/perf-loop"',
    '[target]', 'builds_final = ["release"]', 'final_criteria = ["4a"]',
    '[levels]', 'short_profile = "short"', 'long_profile = "short"', 'verdict_runs = 2',
    'rank_rust_log_extra = "rank::x=debug"', 'ab_rust_log_extra = "ab::x=debug"', 'recheck_profile = "long"', 'iteration_build = "release"',
    '[companions]', 'names = ["ssp"]', 'ghost = "emo2"'
) -join "`n"

function New-SelfTestGoal {
    param([Parameter(Mandatory = $true)][string]$Text)
    return [pscustomobject]@{ Toml = (Read-TomlSections -Text $Text); JudgeScriptPath = $null; SpecDir = $null; ResultsDir = $null }
}

# judge-perf.py --mode verdict の総合判定の見本（語は `u{} で書く: 合格・不合格・判定不能・適用外）
$J_PASS = "`u{5408}`u{683C}"
$J_FAIL = "`u{4E0D}`u{5408}`u{683C}"
$J_NONE = "`u{5224}`u{5B9A}`u{4E0D}`u{80FD}"
$J_NA   = "`u{9069}`u{7528}`u{5916}"
function New-SelfTestVerdictLines {
    param([string]$C1 = $J_PASS, [string]$C2 = $J_PASS, [string]$C4a = $J_PASS)
    return @(
        '[6] x', "  `u{2474} y: $J_FAIL",
        '[7] summary', '=====',
        "  `u{2474} frame: $C1", "  `u{2475} catchup: $C2", "  `u{2476} alloc: $J_PASS",
        "  `u{2477}a idle: $C4a", "  `u{2477}b rise: $J_NA",
        '[8] ref', "  `u{2477}a idle: $J_FAIL"
    )
}

# 走行の本体の偽物（. $SelfTestRunFakes）: ビルド・確かめ・走行・静かさ・判定は呼ばれた順と引数だけを残す
$SelfTestRunFakes = {
    $script:SelfTestInfo = [System.Collections.Generic.List[string]]::new()
    $script:SelfTestProblems = [System.Collections.Generic.List[string]]::new()
    function Write-Info { param([string]$Message) $script:SelfTestInfo.Add($Message) }
    function Write-Problem { param([string]$Message) $script:SelfTestProblems.Add($Message) }
    function Sync-MeasureWorktreeBuild { param($Build, $BinDir) Add-SelfTestCall -Name 'build' }
    function Test-MeasureExeReady { param($BinDir, $Build) Add-SelfTestCall -Name 'check'; $true }
    function Invoke-MeasureRun { param($OutDir, $RunProfile, $Build, $BinDir, $RustLogExtra, $SampleEtl, $Label)
        Add-SelfTestCall -Name 'run' -Arguments @($OutDir, $RunProfile, $RustLogExtra, $Label)
        [pscustomobject]@{ SamplingStarted = $false; SamplingReason = '-' } }
    function Invoke-MeasureQuietAfter { param($RunDir) }
    function Assert-MeasureShioriHelper { param($RunDir, [switch]$Absolute, $Label) $true }
    function Invoke-MeasureJudge { param($RunDir, $Build)
        Add-SelfTestCall -Name 'judge' -Arguments @($RunDir)
        $w = $script:FakeJudge[0]
        if ($script:FakeJudge.Count -gt 1) { $script:FakeJudge = @($script:FakeJudge | Select-Object -Skip 1) }
        $w }
    function Copy-MeasureVerdictToResults { param($RunDir, $Build) Add-SelfTestCall -Name 'copy' -Arguments @($Build) }
    function Get-MeasurePython { [pscustomobject]@{ Exe = 'python'; Prefix = @() } }
    $script:FakeJudge = @('PASS')
    $script:DryRunMode = $false
    $script:ResumeMode = $false
    $script:RecheckMode = $false
    $script:BuildKind = 'release'
    $script:BuildExplicit = $false
    $script:BinDirArg = ''
    $script:DateStamp = $null
    $script:GoalConfig = $null
    $script:GoalFilePath = $null
    $script:GoalName = 'selftest'
    $script:OutRootPath = Join-Path $script:SelfTestRoot ('out-' + [Guid]::NewGuid().ToString('N'))
}

function Get-SelfTestCalls { param([string]$Name) return @($script:SelfTestCalls | Where-Object { $_.Name -eq $Name }) }

$SelfTestChecks = @(
    [pscustomobject]@{ Name = 'keys-absent'; Body = {
        # 鍵が無い（目標定義なし・draw-load-parity）: 1 本・相手なし・判定式の選びなし・出力先の根は %LOCALAPPDATA%
        foreach ($goal in @($null, (Get-GoalConfig -GoalFilePath (Join-Path $PSScriptRoot 'goals\draw-load-parity.toml') -RepoRoot $repoRoot))) {
            $script:GoalConfig = $goal
            $label = if ($goal) { 'draw-load-parity' } else { 'no goal' }
            $dirs = @(Get-MeasureVerdictRunDirs -Dir 'C:\x\release')
            Assert-SelfTest (($dirs -join '|') -eq 'C:\x\release') "${label}: run dirs '$($dirs -join '|')' (want C:\x\release)"
            Assert-SelfTest (@(Get-MeasureCompanionArgs).Count -eq 0) "${label}: companion args '$(@(Get-MeasureCompanionArgs) -join ' ')' (want none)"
            Assert-SelfTest (@(Get-MeasureFinalCriteria).Count -eq 0) "${label}: final criteria '$(@(Get-MeasureFinalCriteria) -join ',')' (want none)"
            $root = Resolve-OutRoot -GoalOutRoot (Get-MeasureToml -Section 'goal' -Key 'out_root')
            Assert-SelfTest ($root -like '*\areka-diag\perf-loop') "${label}: out root '$(ConvertTo-SelfTestAscii $root)' (want %LOCALAPPDATA%\areka-diag\perf-loop)"
        }
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'keys-present'; Body = {
        # 鍵が有る（goals/idle-cpu-load.toml そのもの）: 本数・相手・判定式・出力先の根。-OutRoot は鍵より強い
        function Write-Problem { param([string]$Message) }
        $script:GoalConfig = Get-GoalConfig -GoalFilePath (Join-Path $PSScriptRoot 'goals\idle-cpu-load.toml') -RepoRoot $repoRoot
        $dirs = @(Get-MeasureVerdictRunDirs -Dir 'C:\x\release')
        Assert-SelfTest (($dirs -join '|') -eq 'C:\x\release-1|C:\x\release-2') "run dirs '$($dirs -join '|')'"
        $c = @(Get-MeasureCompanionArgs) -join ' '
        Assert-SelfTest ($c -ceq '-Companions ssp -CompanionGhost emo2') "companion args '$c'"
        Assert-SelfTest ((@(Get-MeasureFinalCriteria) -join ',') -eq '4a') "final criteria '$(@(Get-MeasureFinalCriteria) -join ',')'"
        $root = Resolve-OutRoot -GoalOutRoot (Get-MeasureToml -Section 'goal' -Key 'out_root')
        Assert-SelfTest ($root -eq (Join-Path $repoRoot 'target\perf-loop')) "out root '$(ConvertTo-SelfTestAscii $root)' (want <repo>\target\perf-loop)"
        Assert-SelfTest ((Resolve-OutRoot -OutRoot 'C:\o\' -GoalOutRoot 'target/perf-loop') -eq 'C:\o') '-OutRoot must win over [goal] out_root'
        foreach ($bad in @("[levels]`nverdict_runs = 0", "[target]`nfinal_criteria = [`"5`"]", "[companions]`nnames = []")) {
            $script:GoalConfig = New-SelfTestGoal $bad
            $code = Get-SelfTestExitCode { $null = Get-MeasureVerdictRunDirs -Dir 'C:\x'; $null = Get-MeasureFinalCriteria; $null = Get-MeasureCompanionArgs }
            Assert-SelfTest ($code -eq 3) "'$($bad -replace "`n", ' ')': exit $code (want 3)"
        }
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'criteria-verdict'; Body = {
        # 総合判定（[7]）の行だけを読み、選んだ判定式が全部合格なら PASS・1 つでも不合格なら FAIL・ほかは付かない
        $cases = @(
            @{ Lines = (New-SelfTestVerdictLines -C1 $J_NONE); Criteria = @('4a'); Want = 'PASS' }
            @{ Lines = (New-SelfTestVerdictLines -C1 $J_NONE); Criteria = @('1', '4a'); Want = $null }
            @{ Lines = (New-SelfTestVerdictLines -C2 $J_FAIL -C1 $J_NONE); Criteria = @('2', '4a'); Want = 'FAIL' }
            @{ Lines = (New-SelfTestVerdictLines -C4a $J_FAIL); Criteria = @('4a'); Want = 'FAIL' }
            @{ Lines = (New-SelfTestVerdictLines); Criteria = @('4b'); Want = $null }
            @{ Lines = (New-SelfTestVerdictLines); Criteria = @('1', '2', '3', '4a'); Want = 'PASS' }
            @{ Lines = @('[6] x', "  `u{2477}a idle: $J_PASS"); Criteria = @('4a'); Want = $null }
        )
        foreach ($case in $cases) {
            $got = Get-MeasureCriteriaVerdict -Lines $case.Lines -Criteria $case.Criteria
            Assert-SelfTest ($got -eq $case.Want) "criteria $($case.Criteria -join ','): '$got' (want '$($case.Want)')"
        }
    } }

    [pscustomobject]@{ Name = 'judge-criteria'; Body = {
        # final_criteria が有れば総合の終了コード 0/1/2 のどれでも選んだ判定式で決める。無ければ今のまま（2 は 4）
        function Write-Info { param([string]$Message) }
        function Write-Problem { param([string]$Message) }
        function Get-MeasurePython { [pscustomobject]@{ Exe = 'python'; Prefix = @() } }
        function Invoke-PythonChild { param($Python, $Arguments, [switch]$Quiet) New-ChildResult -Code $script:FakeCode -Out $script:FakeLines -LastLine 'x' }
        $run = Join-Path $script:SelfTestRoot 'jc-run'
        $null = New-Item -ItemType Directory -Path $run -Force
        [System.IO.File]::WriteAllText((Join-Path $run 'run-meta.txt'), "[run]`nshiori_helper_present = true`n")
        [System.IO.File]::WriteAllText((Join-Path $run 'run.log'), "x`n")
        $script:DryRunMode = $false
        $cases = @(
            @{ Goal = $SelfTestKeysToml; Code = 2; Lines = (New-SelfTestVerdictLines -C1 $J_NONE); Want = 'PASS' }
            @{ Goal = $SelfTestKeysToml; Code = 1; Lines = (New-SelfTestVerdictLines -C1 $J_FAIL); Want = 'PASS' }
            @{ Goal = $SelfTestKeysToml; Code = 1; Lines = (New-SelfTestVerdictLines -C4a $J_FAIL); Want = 'FAIL' }
            @{ Goal = $SelfTestKeysToml; Code = 2; Lines = (New-SelfTestVerdictLines -C4a $J_NONE); Want = 'exit4' }
            @{ Goal = $SelfTestKeysToml; Code = 3; Lines = (New-SelfTestVerdictLines); Want = 'exit4' }
            @{ Goal = $null; Code = 2; Lines = (New-SelfTestVerdictLines -C1 $J_NONE); Want = 'exit4' }
            @{ Goal = $null; Code = 1; Lines = (New-SelfTestVerdictLines -C1 $J_FAIL); Want = 'FAIL' }
        )
        foreach ($case in $cases) {
            $script:GoalConfig = if ($case.Goal) { New-SelfTestGoal $case.Goal } else { $null }
            $script:FakeCode = $case.Code
            $script:FakeLines = $case.Lines
            $got = try { Invoke-MeasureJudge -RunDir $run -Build 'release' } catch { if ($_.Exception.Data['ExitCode'] -eq 4) { 'exit4' } else { throw } }
            Assert-SelfTest ($got -eq $case.Want) "goal $([bool]$case.Goal) judge exit $($case.Code): '$got' (want '$($case.Want)')"
        }
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'runner-companions'; Body = {
        # [companions] は走行の引数へ。ランナーの 6（相手のプロセス）は採り直さずにそのまま 6
        function Write-Info { param([string]$Message) }
        function Write-Problem { param([string]$Message) }
        function Get-MeasureGhostRoot { 'G' }
        function Get-MeasureBalloonRoot { 'B' }
        function Sync-MeasureShioriHelper { param($BinDir, $Build) }
        function Invoke-PwshChild { param([string]$ScriptPath, [string[]]$Arguments, [switch]$Quiet)
            Add-SelfTestCall -Name 'runner' -Arguments $Arguments
            New-ChildResult -Code $script:FakeRunner -Out @('[invoke-perf-run] x') -LastLine 'companion_absent' }
        $script:DryRunMode = $false
        $script:GoalFilePath = $null
        $script:GoalName = 'selftest'
        foreach ($case in @(@{ Goal = $SelfTestKeysToml; Want = '-Companions ssp -CompanionGhost emo2' }, @{ Goal = $null; Want = '' })) {
            $script:SelfTestCalls.Clear()
            $script:GoalConfig = if ($case.Goal) { New-SelfTestGoal $case.Goal } else { $null }
            $script:FakeRunner = 0
            $null = Invoke-MeasureRun -OutDir (Join-Path $script:SelfTestRoot 'rc-run') -RunProfile 'short' -Build 'release'
            $a = @(@(Get-SelfTestCalls 'runner')[0].Arguments)
            $i = [array]::IndexOf($a, '-Companions')
            $got = if ($i -ge 0) { ($a[$i..($a.Count - 1)]) -join ' ' } else { '' }
            Assert-SelfTest ($got -ceq $case.Want) "goal $([bool]$case.Goal): runner companion args '$got' (want '$($case.Want)')"
        }
        $script:SelfTestCalls.Clear()
        $script:GoalConfig = New-SelfTestGoal $SelfTestKeysToml
        $script:FakeRunner = 6
        $code = Get-SelfTestExitCode { Invoke-MeasureRun -OutDir (Join-Path $script:SelfTestRoot 'rc-run6') -RunProfile 'short' -Build 'release' }
        $n = @(Get-SelfTestCalls 'runner').Count
        Assert-SelfTest ($code -eq 6 -and $n -eq 1) "runner exit 6: exit $code after $n runner calls (want 6 after 1)"
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'rank-rust-log'; Body = {
        # 順位付けの走行の RUST_LOG の足し: 鍵が有ればその値、無ければ道具の定数
        . $SelfTestRunFakes
        function Get-SamplingProbe { [pscustomobject]@{ Available = $false; Reason = 'probe_word' } }
        function Write-MeasureSamplingNote { param($RunDir, [bool]$Available, $Reason) }
        function Invoke-MeasureRank { param($RunDir) }
        foreach ($case in @(@{ Goal = $SelfTestKeysToml; Want = 'rank::x=debug' }, @{ Goal = $null; Want = $MEASURE_RANK_RUSTLOG_EXTRA })) {
            $script:SelfTestCalls.Clear()
            $script:GoalConfig = if ($case.Goal) { New-SelfTestGoal $case.Goal } else { $null }
            $script:RunDirArg = Join-Path $script:SelfTestRoot ('rrl-' + [Guid]::NewGuid().ToString('N'))
            $code = Get-SelfTestExitCode { Invoke-SubRankRun }
            $got = @(Get-SelfTestCalls 'run')[0].Arguments[2]
            Assert-SelfTest ($code -eq 0 -and $got -ceq $case.Want) "goal $([bool]$case.Goal): exit $code, -RustLogExtra '$got' (want 0 and '$($case.Want)')"
        }
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'measure-ab-keys'; Body = {
        # 交互の走行: 鍵が無ければ iter-<n>\A1… を short で印なし。-Recheck は recheck_profile で ab-recheck\ へ、揃った bin-B は作り直さない
        . $SelfTestRunFakes
        function Test-MeasureBinDirComplete { param($Dir) $true }
        function Invoke-MeasureBuildSide { param($Side, $BinDir) Add-SelfTestCall -Name 'build-side' -Arguments @($Side); $BinDir }
        function Assert-MeasureAbDistinct { param($BinA, $BinB) }
        function Invoke-MeasureCompareCore { param($IterDir) Add-SelfTestCall -Name 'compare' -Arguments @($IterDir) }
        $script:IterArg = 1
        $iter = Get-LoopDir -Kind 'iter' -Iter 1
        $cases = @(
            @{ Goal = $null; Recheck = $false; Root = $iter; Profile = 'short'; Extra = ''; Builds = 1 }
            @{ Goal = $SelfTestKeysToml; Recheck = $false; Root = $iter; Profile = 'short'; Extra = 'ab::x=debug'; Builds = 1 }
            @{ Goal = $SelfTestKeysToml; Recheck = $true; Root = (Join-Path $iter 'ab-recheck'); Profile = 'long'; Extra = 'ab::x=debug'; Builds = 0 }
        )
        foreach ($case in $cases) {
            $script:SelfTestCalls.Clear()
            $script:GoalConfig = if ($case.Goal) { New-SelfTestGoal $case.Goal } else { $null }
            $script:RecheckMode = $case.Recheck
            $code = Get-SelfTestExitCode { Invoke-SubMeasureAb }
            $label = "goal $([bool]$case.Goal) recheck $($case.Recheck)"
            $runs = @(Get-SelfTestCalls 'run')
            $dirs = @($runs | ForEach-Object { $_.Arguments[0] }) -join '|'
            $want = @('A1', 'B1', 'A2', 'B2' | ForEach-Object { Join-Path $case.Root $_ }) -join '|'
            Assert-SelfTest ($code -eq 0 -and $dirs -eq $want) "${label}: exit $code, run dirs '$(ConvertTo-SelfTestAscii $dirs)'"
            $profiles = @($runs | ForEach-Object { $_.Arguments[1] } | Select-Object -Unique) -join ','
            $extras = @($runs | ForEach-Object { "$($_.Arguments[2])" } | Select-Object -Unique) -join ','
            Assert-SelfTest ($profiles -eq $case.Profile -and $extras -ceq $case.Extra) "${label}: level '$profiles' extra '$extras' (want '$($case.Profile)' '$($case.Extra)')"
            Assert-SelfTest (@(Get-SelfTestCalls 'build-side').Count -eq $case.Builds) "${label}: B side built $(@(Get-SelfTestCalls 'build-side').Count) times (want $($case.Builds))"
            $cmp = @(Get-SelfTestCalls 'compare')[0].Arguments[0]
            $exitDir = @(Get-SelfTestCalls 'Exit-WithResult')[0].Arguments[2]
            Assert-SelfTest ($cmp -eq $case.Root -and $exitDir -eq $case.Root) "${label}: compare '$(ConvertTo-SelfTestAscii $cmp)' result dir '$(ConvertTo-SelfTestAscii $exitDir)'"
        }
        # recheck_profile の無い目標定義の -Recheck は走る前に 3
        $script:SelfTestCalls.Clear()
        $script:GoalConfig = New-SelfTestGoal "[levels]`nshort_profile = `"short`"`n"
        $script:RecheckMode = $true
        $code = Get-SelfTestExitCode { Invoke-SubMeasureAb }
        Assert-SelfTest ($code -eq 3 -and @(Get-SelfTestCalls 'run').Count -eq 0) "-Recheck without recheck_profile: exit $code (want 3 and no run)"
        $script:RecheckMode = $false
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'baseline-runs'; Body = {
        # measure-baseline: 鍵が無ければ <build> を 1 本、verdict_runs = 2 なら <build>-1・-2 を 1 度のビルドで採り、どちらも判定する
        . $SelfTestRunFakes
        $base = Join-Path $script:SelfTestRoot 'br-baseline'
        $script:RunDirArg = Join-Path $base 'release'
        foreach ($case in @(@{ Goal = $null; Runs = @('release'); Dir = (Join-Path $base 'release') },
                            @{ Goal = $SelfTestKeysToml; Runs = @('release-1', 'release-2'); Dir = $base })) {
            $script:SelfTestCalls.Clear()
            $script:GoalConfig = if ($case.Goal) { New-SelfTestGoal $case.Goal } else { $null }
            $code = Get-SelfTestExitCode { Invoke-SubMeasureBaseline }
            $label = "goal $([bool]$case.Goal)"
            $runs = @(Get-SelfTestCalls 'run' | ForEach-Object { Split-Path -Leaf $_.Arguments[0] }) -join ','
            $judged = @(Get-SelfTestCalls 'judge' | ForEach-Object { Split-Path -Leaf $_.Arguments[0] }) -join ','
            Assert-SelfTest ($code -eq 0 -and $runs -eq ($case.Runs -join ',') -and $judged -eq $runs) "${label}: exit $code runs '$runs' judged '$judged'"
            Assert-SelfTest (@(Get-SelfTestCalls 'build').Count -eq 1) "${label}: built $(@(Get-SelfTestCalls 'build').Count) times (want 1)"
            $exitDir = @(Get-SelfTestCalls 'Exit-WithResult')[0].Arguments[2]
            Assert-SelfTest ($exitDir -eq $case.Dir) "${label}: result dir '$(ConvertTo-SelfTestAscii $exitDir)'"
        }
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'one-run'; Body = {
        # -OneRun: verdict_runs = 2 の measure-baseline は 1 本だけ採り、判定の前に 0 で返す。-OneRun が無ければ 2 本とも
        . $SelfTestRunFakes
        $base = Join-Path $script:SelfTestRoot 'or-baseline'
        $script:RunDirArg = Join-Path $base 'release'
        $script:GoalConfig = New-SelfTestGoal $SelfTestKeysToml
        foreach ($case in @(@{ One = $true; Runs = 'release-1'; Judged = 0 }, @{ One = $false; Runs = 'release-1,release-2'; Judged = 2 })) {
            $script:SelfTestCalls.Clear()
            $script:OneRunMode = $case.One
            $code = Get-SelfTestExitCode { Invoke-SubMeasureBaseline }
            $runs = @(Get-SelfTestCalls 'run' | ForEach-Object { Split-Path -Leaf $_.Arguments[0] }) -join ','
            $judged = @(Get-SelfTestCalls 'judge').Count
            Assert-SelfTest ($code -eq 0 -and $runs -eq $case.Runs -and $judged -eq $case.Judged) "one-run $($case.One): exit $code runs '$runs' judged $judged"
        }
        Assert-SelfTest ([bool]($script:SelfTestInfo -match '^\[perf-loop\] one-run: captured 1 run, 1 left')) 'one-run: no one-run line'
        $script:OneRunMode = $false
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'final-criteria'; Body = {
        # final: final_criteria が有れば release を 2 本採り、選んだ判定式が全部通り ⑴〜⑶ が最も新しい済んだ BASELINE より悪くないときだけ合格
        . $SelfTestRunFakes
        function Invoke-PythonChild { param($Python, $Arguments, [switch]$Quiet)
            Add-SelfTestCall -Name 'py' -Arguments $Arguments
            $out = $Arguments[[array]::IndexOf($Arguments, '--out-dir') + 1]
            $null = New-Item -ItemType Directory -Path $out -Force
            [System.IO.File]::WriteAllText((Join-Path $out 'compare.json'), (@{ worse_secondaries = @($script:FakeWorse) } | ConvertTo-Json))
            New-ChildResult -Code 0 -LastLine 'PERF-COMPARE RESULT' }
        $goalDir = Get-LoopDir -Kind 'goal'
        foreach ($b in @('baseline-20260101\release-1', 'baseline-20260101\release-2', 'baseline-20260102\release-1', 'baseline-20251231\release-1', 'baseline-20251231\release-2')) {
            $d = Join-Path $goalDir $b
            $null = New-Item -ItemType Directory -Path $d -Force
            [System.IO.File]::WriteAllText((Join-Path $d 'verdict.txt'), 'v')
        }
        $cases = @(
            @{ Name = 'pass'; Judge = @('PASS', 'PASS'); Worse = @(); Want = 'final overall=PASS criteria=4a worse=-' }
            @{ Name = 'worse'; Judge = @('PASS', 'PASS'); Worse = @('frame_interval_p95_ms'); Want = 'final overall=FAIL criteria=4a worse=frame_interval_p95_ms' }
            @{ Name = 'one-fail'; Judge = @('PASS', 'FAIL'); Worse = @(); Want = 'final overall=FAIL criteria=4a worse=-' }
        )
        foreach ($case in $cases) {
            $script:SelfTestCalls.Clear()
            $script:SelfTestInfo.Clear()
            $script:GoalConfig = New-SelfTestGoal $SelfTestKeysToml
            $script:FakeJudge = $case.Judge
            $script:FakeWorse = $case.Worse
            $script:RunDirArg = Join-Path $script:SelfTestRoot "fc-$($case.Name)"
            $code = Get-SelfTestExitCode { Invoke-SubFinal }
            $runs = @(Get-SelfTestCalls 'run' | ForEach-Object { Split-Path -Leaf $_.Arguments[0] }) -join ','
            Assert-SelfTest ($code -eq 0 -and $runs -eq 'release-1,release-2') "$($case.Name): exit $code runs '$runs'"
            $copies = @(Get-SelfTestCalls 'copy' | ForEach-Object { $_.Arguments[0] }) -join ','
            Assert-SelfTest ($copies -eq 'release-1,release-2') "$($case.Name): results copied as '$copies' (want release-1,release-2)"
            $a = @(@(Get-SelfTestCalls 'py')[0].Arguments)
            $ia = [array]::IndexOf($a, '--a'); $ib = [array]::IndexOf($a, '--b')
            $pairs = "$(Split-Path -Leaf (Split-Path -Parent $a[$ia + 1]))\$(Split-Path -Leaf $a[$ia + 1]) $(Split-Path -Leaf $a[$ia + 2]) / $(Split-Path -Leaf $a[$ib + 1]) $(Split-Path -Leaf $a[$ib + 2])"
            Assert-SelfTest ($pairs -eq 'baseline-20260101\release-1 release-2 / release-1 release-2') "$($case.Name): compared '$(ConvertTo-SelfTestAscii $pairs)'"
            $line = @($script:SelfTestInfo | Where-Object { $_ -like '`[perf-loop`] final overall=*' })
            Assert-SelfTest ($line.Count -eq 1 -and $line[0] -like "[[]perf-loop] $($case.Want) dir=*") "$($case.Name): overall line '$(ConvertTo-SelfTestAscii ($line -join ' | '))'"
        }
        # 済んだ BASELINE が無い・verdict_runs が 2 でない: 3（後者は走る前）
        $script:SelfTestCalls.Clear()
        $script:FakeJudge = @('PASS')
        $script:OutRootPath = Join-Path $script:SelfTestRoot 'fc-nobase'
        $script:RunDirArg = Join-Path $script:SelfTestRoot 'fc-nobase-final'
        $code = Get-SelfTestExitCode { Invoke-SubFinal }
        Assert-SelfTest ($code -eq 3) "no BASELINE: exit $code (want 3)"
        $script:SelfTestCalls.Clear()
        $script:GoalConfig = New-SelfTestGoal ($SelfTestKeysToml -replace 'verdict_runs = 2', 'verdict_runs = 3')
        $script:RunDirArg = Join-Path $script:SelfTestRoot 'fc-three'
        $code = Get-SelfTestExitCode { Invoke-SubFinal }
        Assert-SelfTest ($code -eq 3 -and @(Get-SelfTestCalls 'run').Count -eq 0) "verdict_runs 3 with final_criteria: exit $code (want 3 and no run)"
        # 鍵が無ければ <build> を 1 本・総合の行も BASELINE との比べも無い
        $script:SelfTestCalls.Clear()
        $script:SelfTestInfo.Clear()
        $script:GoalConfig = New-SelfTestGoal "[target]`nbuilds_final = [`"release`"]`n"
        $script:RunDirArg = Join-Path $script:SelfTestRoot 'fc-nokeys'
        $code = Get-SelfTestExitCode { Invoke-SubFinal }
        $runs = @(Get-SelfTestCalls 'run' | ForEach-Object { Split-Path -Leaf $_.Arguments[0] }) -join ','
        $overall = @($script:SelfTestInfo | Where-Object { $_ -like '*overall=*' }).Count
        Assert-SelfTest ($code -eq 0 -and $runs -eq 'release' -and $overall -eq 0 -and @(Get-SelfTestCalls 'py').Count -eq 0) "no keys: exit $code runs '$runs' overall lines $overall"
        $script:GoalConfig = $null
    } }

    [pscustomobject]@{ Name = 'breakdown-calls'; Body = {
        # rank の後に idle-breakdown.py run、compare の後に 4 本の run と compare。失敗は警告 1 行で続ける
        $script:SelfTestProblems = [System.Collections.Generic.List[string]]::new()
        function Write-Info { param([string]$Message) }
        function Write-Problem { param([string]$Message) $script:SelfTestProblems.Add($Message) }
        function Get-MeasurePython { [pscustomobject]@{ Exe = 'python'; Prefix = @() } }
        function Invoke-PythonChild { param($Python, $Arguments, [switch]$Quiet)
            $leaf = Split-Path -Leaf $Arguments[0]
            if ($leaf -ne 'idle-breakdown.py') { return (New-ChildResult -Code 0 -LastLine 'ok') }
            Add-SelfTestCall -Name 'breakdown' -Arguments @($Arguments | Select-Object -Skip 1)
            $c = $script:FakeBreakdown[0]
            if ($script:FakeBreakdown.Count -gt 1) { $script:FakeBreakdown = @($script:FakeBreakdown | Select-Object -Skip 1) }
            New-ChildResult -Code $c -LastLine "IDLE-BREAKDOWN x code=$c out=-" }
        $script:DryRunMode = $false
        $script:GoalConfig = $null
        $iter = Join-Path $script:SelfTestRoot 'bd-iter'
        foreach ($n in 'rank', 'A1', 'A2', 'B1', 'B2') { $d = Join-Path $iter $n; $null = New-Item -ItemType Directory -Path $d -Force; [System.IO.File]::WriteAllText((Join-Path $d 'run.log'), 'x') }
        $rank = Join-Path $iter 'rank'
        foreach ($case in @(@{ Codes = @(0); Warn = 0 }, @{ Codes = @(4); Warn = 1 })) {
            $script:SelfTestCalls.Clear(); $script:SelfTestProblems.Clear()
            $script:FakeBreakdown = $case.Codes
            $got = Invoke-MeasureRank -RunDir $rank
            $calls = @(Get-SelfTestCalls 'breakdown' | ForEach-Object { $_.Arguments -join ' ' })
            Assert-SelfTest ($got -eq (Join-Path $rank 'rank.txt') -and ($calls -join '|') -eq "run $rank") "rank with breakdown $($case.Codes): returned '$(ConvertTo-SelfTestAscii $got)' calls '$(ConvertTo-SelfTestAscii ($calls -join '|'))'"
            Assert-SelfTest ($script:SelfTestProblems.Count -eq $case.Warn) "rank with breakdown $($case.Codes): $($script:SelfTestProblems.Count) warnings (want $($case.Warn))"
        }
        $dirs = @('A1', 'A2', 'B1', 'B2' | ForEach-Object { Join-Path $iter $_ })
        $all = @($dirs | ForEach-Object { "run $_" }) + @("compare --a $($dirs[0]) $($dirs[1]) --b $($dirs[2]) $($dirs[3]) --out $iter")
        foreach ($case in @(@{ Codes = @(0); Want = $all; Warn = 0 }, @{ Codes = @(4); Want = @($all[0]); Warn = 1 }, @{ Codes = @(0, 0, 0, 0, 4); Want = $all; Warn = 1 })) {
            $script:SelfTestCalls.Clear(); $script:SelfTestProblems.Clear()
            $script:FakeBreakdown = $case.Codes
            $code = Get-SelfTestExitCode { Invoke-MeasureCompareCore -IterDir $iter }
            $calls = @(Get-SelfTestCalls 'breakdown' | ForEach-Object { $_.Arguments -join ' ' }) -join '|'
            Assert-SelfTest ($null -eq $code -and $calls -eq ($case.Want -join '|')) "compare with breakdown $($case.Codes -join ','): exit $code calls '$(ConvertTo-SelfTestAscii $calls)'"
            Assert-SelfTest ($script:SelfTestProblems.Count -eq $case.Warn) "compare with breakdown $($case.Codes -join ','): $($script:SelfTestProblems.Count) warnings (want $($case.Warn))"
        }
    } }

    [pscustomobject]@{ Name = 'entry-keys'; Body = {
        # 入口: -Recheck は measure-ab／compare だけ。[goal] out_root は -OutRoot が無いときの出力先の根
        $entry = Join-Path $PSScriptRoot 'perf-loop.ps1'
        $bin = Join-Path $script:SelfTestRoot 'empty-bin'
        $null = New-Item -ItemType Directory -Path $bin -Force
        $out = Join-Path $script:SelfTestRoot 'out-entry'
        $r = Invoke-PwshChild -ScriptPath $entry -Arguments @('rank-run', '-Iter', '1', '-Recheck', '-DryRun', '-BinDir', $bin, '-OutRoot', $out) -Quiet
        Assert-SelfTest ($r.Code -eq 3 -and [bool](@($r.Err) -match '-Recheck')) "rank-run -Recheck: code $($r.Code): $(ConvertTo-SelfTestAscii $r.LastLine)"
        $goal = Join-Path $script:SelfTestRoot 'outroot.toml'
        $rel = [System.IO.Path]::GetRelativePath($repoRoot, (Join-Path $script:SelfTestRoot 'goal-root')) -replace '\\', '/'
        [System.IO.File]::WriteAllText($goal, "[goal]`nname = `"selftest-out`"`nout_root = `"$rel`"`n")
        $r = Invoke-PwshChild -ScriptPath $entry -Arguments @('rank-run', '-Iter', '1', '-DryRun', '-BinDir', $bin, '-GoalFile', $goal) -Quiet
        $want = "PERF-LOOP RESULT rank-run code=0 dir=$(Join-Path $script:SelfTestRoot 'goal-root\selftest-out\iter-1\rank')"
        $last = ($r.Out | Select-Object -Last 1)
        Assert-SelfTest ($r.Code -eq 0 -and $last -eq $want) "out_root: code $($r.Code), last line '$(ConvertTo-SelfTestAscii $last)'"
        $r = Invoke-PwshChild -ScriptPath $entry -Arguments @('rank-run', '-Iter', '1', '-DryRun', '-BinDir', $bin, '-GoalFile', $goal, '-OutRoot', $out) -Quiet
        $last = ($r.Out | Select-Object -Last 1)
        Assert-SelfTest ($r.Code -eq 0 -and $last -eq "PERF-LOOP RESULT rank-run code=0 dir=$(Join-Path $out 'selftest-out\iter-1\rank')") "-OutRoot with out_root: '$(ConvertTo-SelfTestAscii $last)'"
    } }
)

# =============================================================================
# 回す
# =============================================================================

Invoke-SelfTestChecks -Checks $SelfTestChecks -Label 'PERF-LOOP-SELFTEST3'
