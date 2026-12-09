#Requires -Version 7.0
<#
================================================================================
invoke-perf-run.selftest.ps1 — ランナーの自分の検査（T3）
  spec: audit-tools-perf-run（要件 4.1〜4.5・design「Testing Strategy」の T3）

呼び方: invoke-perf-run.ps1 -SelfTest が静かさの関門より前で読み込み、Invoke-PerfRunSelfTest を呼ぶ
        （ランナーの関数と較正値がそのまま見える）。単独では回さない。
出力:   赤の検査だけ 1 行ずつ 'NG <検査の名前>: <理由>'（ASCII）。結果の 1 行はランナーが出す。
戻り値: 赤の数。緑の数は $script:SelfTestOk に置く。

決まり（T2 と同じ）:
  - 作業のフォルダは <リポジトリ>\target\perf-loop-tmp\selftest-<GUID>\ の下だけ。終わったら消す。
  - 本物の areka・性能カウンタ・xperf を使わない。

検査を足すには: $PerfRunSelfTestChecks に Name と Body（失敗なら throw する scriptblock）の 1 組を足す。
================================================================================
#>

function Assert-SelfTest {
    param([bool]$Condition, [string]$Reason)
    if (-not $Condition) { throw $Reason }
}

# 理由を 1 行の ASCII にする（例外の文は地域語のことがある）
function ConvertTo-SelfTestAscii {
    param([string]$Text)
    return (($Text -replace '\s*\r?\n\s*', ' ') -replace '[^\x20-\x7E]', '?')
}

# 偽の CounterSample（Path と CookedValue。InstanceName は枝番によらず素の名前＝本物と同じ落とし穴）
function New-FakeCounterSample {
    param([string]$Instance, [string]$Counter, [double]$Value)
    return [pscustomobject]@{ Path = "\\host\process($Instance)\$Counter"; InstanceName = 'areka'; CookedValue = $Value }
}

# ファイルを握って眠る pwsh を起こす（-Grandchild なら子がさらに起こした孫が握る）。
# 握った者は自分の PID を ready に書く。その Process の Handle を開いて持ち帰る（終わった後に PID が使い回されても別物を止めない）。
# 戻り: [pscustomobject]@{ Process; Ready; Held（握った者・読めなければ $null） }
function Start-SelfTestHolder {
    param([Parameter(Mandatory)][string]$Dir, [Parameter(Mandatory)][string]$Tag, [switch]$Grandchild)
    $ready = Join-Path $script:SelfTestRoot "$Tag-ready.txt"
    $q = { param($t) $t -replace "'", "''" }
    $hold = Join-Path $script:SelfTestRoot "$Tag-hold.ps1"
    [System.IO.File]::WriteAllText($hold, (@(
        "`$f = [System.IO.File]::Open('$(& $q (Join-Path $Dir 'lock.txt'))', 'Create', 'ReadWrite', 'None')"
        # ready は書き終えてから名前を付ける（読み手が空のファイルを掴まない）
        "[System.IO.File]::WriteAllText('$(& $q $ready).tmp', [string]`$PID); [System.IO.File]::Move('$(& $q $ready).tmp', '$(& $q $ready)')"
        'Start-Sleep -Seconds 60'
    ) -join "`n"), [System.Text.UTF8Encoding]::new($false))
    $entry = $hold
    if ($Grandchild) {
        $entry = Join-Path $script:SelfTestRoot "$Tag-spawn.ps1"
        [System.IO.File]::WriteAllText($entry, (@(
            '$psi = [System.Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath)'
            "foreach (`$a in @('-NoProfile', '-NonInteractive', '-File', '$(& $q $hold)')) { `$psi.ArgumentList.Add(`$a) }"
            '$psi.UseShellExecute = $false'
            '$null = [System.Diagnostics.Process]::Start($psi)'
            'Start-Sleep -Seconds 60'
        ) -join "`n"), [System.Text.UTF8Encoding]::new($false))
    }
    $psi = [System.Diagnostics.ProcessStartInfo]::new((Get-PwshPath))
    foreach ($a in @('-NoProfile', '-NonInteractive', '-File', $entry)) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $process = [System.Diagnostics.Process]::Start($psi)
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while (-not (Test-Path -LiteralPath $ready) -and [DateTime]::UtcNow -lt $deadline -and -not $process.HasExited) {
        Start-Sleep -Milliseconds 100
    }
    $held = $null
    $heldPid = 0
    if ((Test-Path -LiteralPath $ready) -and [int]::TryParse((Get-Content -LiteralPath $ready -Raw), [ref]$heldPid)) {
        try { $held = [System.Diagnostics.Process]::GetProcessById($heldPid); $null = $held.Handle } catch { $held = $null }
    }
    return [pscustomobject]@{ Process = $process; Ready = $ready; Held = $held }
}

# 赤のときに握った者が残ってフォルダを握り続けないよう、子と、握った者（開いておいた Process）を止める
function Stop-SelfTestHolder {
    param([Parameter(Mandatory)][pscustomobject]$Holder)
    foreach ($p in @($Holder.Process, $Holder.Held)) {
        if (-not $p) { continue }
        if (-not $p.HasExited) { $p.Kill($true); $null = $p.WaitForExit(10000) }
        $p.Dispose()
    }
}

$PerfRunSelfTestChecks = @(
    [pscustomobject]@{ Name = 'counter-select'; Body = {
        # 同じ素の名前で枝番の違う 2 つ。対象（PID 200）は後ろに並ぶ areka#1
        $samples = @(
            (New-FakeCounterSample 'areka' 'id process' 100)
            (New-FakeCounterSample 'areka' '% processor time' 11.5)
            (New-FakeCounterSample 'areka#1' 'id process' 200)
            (New-FakeCounterSample 'areka#1' '% processor time' 22.5)
        )
        $v = Select-ProcessCpuValue -Samples $samples -TargetProcessId 200
        Assert-SelfTest ($v -eq 22.5) "pid 200: expected 22.5, got $v"
        $v = Select-ProcessCpuValue -Samples $samples -TargetProcessId 100
        Assert-SelfTest ($v -eq 11.5) "pid 100: expected 11.5, got $v"
        $v = Select-ProcessCpuValue -Samples $samples -TargetProcessId 300
        Assert-SelfTest ($null -eq $v) "pid 300: expected null, got $v"
        # ID は在るが CPU の値が無い枝番は選ばない
        $v = Select-ProcessCpuValue -Samples @($samples[0], $samples[1], $samples[2]) -TargetProcessId 200
        Assert-SelfTest ($null -eq $v) "pid 200 without cpu sample: expected null, got $v"
    } }

    [pscustomobject]@{ Name = 'counter-invalid-status'; Body = {
        # 0xC0000BB9 = PDH_CSTATUS_NO_INSTANCE: 標本を採る間に出入りした別の areka* の枝番
        $bad = [uint32]3221228473
        $other = New-FakeCounterSample 'areka#2' '% processor time' 99
        $other | Add-Member Status $bad
        $target = New-FakeCounterSample 'areka#1' '% processor time' 22.5
        $target | Add-Member Status ([uint32]0)
        $samples = @(
            (New-FakeCounterSample 'areka#1' 'id process' 200)
            $target
            (New-FakeCounterSample 'areka#2' 'id process' 300)
            $other
        )
        $valid = Select-ValidCounterSamples -Samples $samples
        Assert-SelfTest (@($valid).Count -eq 3) "invalid sample dropped: expected 3 samples, got $(@($valid).Count)"
        $v = Select-ProcessCpuValue -Samples $valid -TargetProcessId 200
        Assert-SelfTest ($v -eq 22.5) "target valid: expected 22.5, got $v"
        $parsed = Read-ProcsSamples -Samples $valid
        Assert-SelfTest (-not $parsed.Proc['\\host\process(areka#2)'].ContainsKey('% processor time')) 'procs: invalid sample of another instance must be skipped'
        $target.Status = $bad
        $v = Select-ProcessCpuValue -Samples (Select-ValidCounterSamples -Samples $samples) -TargetProcessId 200
        Assert-SelfTest ($null -eq $v) "target invalid: expected null, got $v"
    } }

    [pscustomobject]@{ Name = 'quiet-retry-settings'; Body = {
        $text = @(
            '[other]', 'retry_max = 99', 'retry_wait_sec = 98',
            '[quiet]', 'retry_max = 5', "retry_wait_sec = 7  # comment", 'cpu_threshold = 3',
            '[after]', 'retry_wait_sec = 97'
        ) -join "`n"
        $r = Read-QuietRetrySettingsFromToml $text
        Assert-SelfTest ($r.Count -eq 2) "both keys: expected 2 keys, got $($r.Count) ($(@($r.Keys) -join ','))"
        Assert-SelfTest ($r['retry_max'] -eq 5) "retry_max: expected 5, got $($r['retry_max'])"
        Assert-SelfTest ($r['retry_wait_sec'] -eq 7) "retry_wait_sec: expected 7, got $($r['retry_wait_sec'])"
        $r = Read-QuietRetrySettingsFromToml (@('[quiet]', 'retry_max = 0', '[x]', 'retry_wait_sec = 9') -join "`n")
        Assert-SelfTest ($r.Count -eq 1 -and $r['retry_max'] -eq 0) "only retry_max = 0: got $(@($r.Keys) -join ',') / $($r['retry_max'])"
        $r = Read-QuietRetrySettingsFromToml (@('[other]', 'retry_max = 4') -join "`n")
        Assert-SelfTest ($r.Count -eq 0) "no [quiet]: expected 0 keys, got $($r.Count)"
        # 鍵は在るのに整数で読めない値は既定へ落とさず投げる
        foreach ($bad in @('retry_wait_sec = 60s', 'retry_max = 3.0')) {
            $threw = $false
            try { $null = Read-QuietRetrySettingsFromToml "[quiet]`n$bad" } catch { $threw = $true }
            Assert-SelfTest $threw "'$bad' fell back to the default"
        }
    } }

    [pscustomobject]@{ Name = 'quiet-attempt-step'; Body = {
        # 静かさの確かめの答え: 0 は進む・3 は引数・ほかの想定外（1・-1 など）はすぐカウンタ（走行の後の確かめと同じ 4）・2 と 4 は retry_max + 1 回目で尽きる
        foreach ($case in @(@(0, 1, 3, 'go'), @(0, 4, 3, 'go'), @(4, 1, 3, 'wait'), @(4, 4, 3, 'counter'), @(4, 1, 0, 'counter'), @(1, 1, 3, 'counter'), @(3, 1, 3, 'bad'), @(-1, 1, 3, 'counter'),
                            @(2, 1, 3, 'wait'), @(2, 3, 3, 'wait'), @(2, 4, 3, 'unconfirmed'), @(2, 1, 0, 'unconfirmed'))) {
            $got = Get-QuietAttemptStep -Code $case[0] -Attempt $case[1] -RetryMax $case[2]
            Assert-SelfTest ($got -eq $case[3]) "code $($case[0]) attempt $($case[1]) retry_max $($case[2]): got $got (want $($case[3]))"
        }
    } }

    [pscustomobject]@{ Name = 'smoke-marker'; Body = {
        $filler = @(1..5000 | ForEach-Object { "2026-11-15T00:00:00Z INFO line $_" })
        $utf8 = [System.Text.UTF8Encoding]::new($false)
        $atEnd = Join-Path $script:SelfTestRoot 'marker-at-end.log'
        [System.IO.File]::WriteAllLines($atEnd, $filler + @('INFO ' + $LOG_MARKER_SMOKE_GATE + ' ms=420000'), $utf8)
        Assert-SelfTest (Test-SmokeMarker -Path $atEnd) 'marker on the last line not found'
        $inMiddle = Join-Path $script:SelfTestRoot 'marker-in-middle.log'
        [System.IO.File]::WriteAllLines($inMiddle, $filler + @('INFO ' + $LOG_MARKER_SMOKE_GATE) + $filler, $utf8)
        Assert-SelfTest (Test-SmokeMarker -Path $inMiddle) 'marker in the middle not found'
        $none = Join-Path $script:SelfTestRoot 'marker-none.log'
        [System.IO.File]::WriteAllLines($none, $filler, $utf8)
        Assert-SelfTest (-not (Test-SmokeMarker -Path $none)) 'marker found in a log without it'
        # 目印は字面のまま比べる（正規表現として読まない）
        Assert-SelfTest (-not (Test-SmokeMarker -Path $none -Marker 'line.5000$')) 'marker read as a regex'
    } }
    [pscustomobject]@{ Name = 'failed-dir-name'; Body = {
        $parent = Join-Path $script:SelfTestRoot 'names'
        $null = New-Item -ItemType Directory -Path $parent
        $n = Get-FailedDirName -Parent $parent -Leaf 'run'
        Assert-SelfTest ($n -eq 'run-FAILED') "nothing there: expected run-FAILED, got $n"
        $null = New-Item -ItemType Directory -Path (Join-Path $parent 'run-FAILED')
        $n = Get-FailedDirName -Parent $parent -Leaf 'run'
        Assert-SelfTest ($n -match '^run-FAILED-\d{9}$') "run-FAILED there: expected run-FAILED-<time>, got $n"
        Assert-SelfTest (-not (Test-Path -LiteralPath (Join-Path $parent $n))) "the second name $n already exists"
    } }

    [pscustomobject]@{ Name = 'move-after-kill'; Body = {
        # 子が握る場合と、子が起こした孫が握る場合。強制終了して待った後、Move-FailedOutDir が名前を替えられる
        foreach ($grand in @($false, $true)) {
            $tag = if ($grand) { 'grandchild' } else { 'child' }
            $dir = Join-Path $script:SelfTestRoot "out-$tag"
            $null = New-Item -ItemType Directory -Path $dir
            $holder = Start-SelfTestHolder -Dir $dir -Tag $tag -Grandchild:$grand
            try {
                Assert-SelfTest (Test-Path -LiteralPath $holder.Ready) "${tag}: the holder did not start holding the file"
                $script:ArekaNotStopped = $false
                Stop-ArekaProcess -Process $holder.Process
                Assert-SelfTest (-not $script:ArekaNotStopped) "${tag}: Stop-ArekaProcess reported a timeout"
                Assert-SelfTest $holder.Process.HasExited "${tag}: Stop-ArekaProcess returned before the process exited"
                try { $moved = Move-FailedOutDir -Path $dir }
                catch { throw "${tag}: folder still held after Stop-ArekaProcess: $($_.Exception.Message)" }
                Assert-SelfTest ($moved -eq "$dir-FAILED" -and (Test-Path -LiteralPath $moved) -and -not (Test-Path -LiteralPath $dir)) "${tag}: moved to '$moved'"
            } finally {
                Stop-SelfTestHolder -Holder $holder
            }
        }
    } }

    [pscustomobject]@{ Name = 'sampling-cancel-on-stop'; Body = {
        $realChild = ${function:Invoke-PwshChild}
        # 偽の段③の採取: 呼ばれた引数を残し、決まった結果を返す
        $calls = [System.Collections.Generic.List[string]]::new()
        $info = [System.Collections.Generic.List[string]]::new()
        $script:FakeSample = @{ Code = 0; Out = @('INVOKE-CPU-SAMPLE RESULT start code=0 version=x etl=e') }
        function Invoke-PwshChild { param([string]$ScriptPath, [string[]]$Arguments, [switch]$Quiet)
            $calls.Add("$(Split-Path -Leaf $ScriptPath) $($Arguments -join ' ')")
            return [pscustomobject]@{ Code = $script:FakeSample.Code; Out = $script:FakeSample.Out; Err = @(); LastLine = 'x' } }
        function Write-Info { param([string]$Message) $info.Add($Message) }
        $problems = [System.Collections.Generic.List[string]]::new()
        function Write-Problem { param([string]$Message) $problems.Add($Message) }
        $etl = Join-Path $script:SelfTestRoot 'cpu.etl'

        # 印が立っていなければ（-SampleEtl なし・始められなかった）取り消さない
        $script:SamplingEtl = ''
        Stop-RunSampling
        Assert-SelfTest ($calls.Count -eq 0) "no mark: expected no call, got '$($calls -join ' | ')'"
        foreach ($case in @(
                @{ Code = 5; Out = @('INVOKE-CPU-SAMPLE RESULT start code=5 version=x available=false reason=not_elevated'); Reason = 'not_elevated' }
                @{ Code = 1; Out = @('INVOKE-CPU-SAMPLE RESULT start code=1 version=x'); Reason = 'start_failed' })) {
            $script:FakeSample = $case; $calls.Clear(); $info.Clear()
            Start-RunSampling -Etl $etl
            Stop-RunSampling
            Assert-SelfTest ($calls.Count -eq 1 -and $calls[0] -eq "invoke-cpu-sample.ps1 -Start -Etl $etl") "start code $($case.Code): calls '$($calls -join ' | ')'"
            Assert-SelfTest ($info -contains "[invoke-perf-run] sampling start: code=$($case.Code) reason=$($case.Reason)") "start code $($case.Code): line '$($info -join ' | ')'"
            # 語の無い失敗は子の訳の行を 1 行出す（語の有る 5 は出さない）
            Assert-SelfTest (($problems.Count -gt 0) -eq ($case.Reason -eq 'start_failed')) "start code $($case.Code): $($problems.Count) reason lines"
            $problems.Clear()
        }

        # 始められたら印が立ち、取り消しは -Cancel を 1 回だけ呼んで印を下ろす
        $script:FakeSample = @{ Code = 0; Out = @('INVOKE-CPU-SAMPLE RESULT start code=0 version=x etl=e') }
        $calls.Clear(); $info.Clear()
        Start-RunSampling -Etl $etl
        Assert-SelfTest ($info -contains '[invoke-perf-run] sampling start: code=0 reason=ok') "start ok: line '$($info -join ' | ')'"
        Stop-RunSampling
        Stop-RunSampling
        Assert-SelfTest ($calls.Count -eq 2 -and $calls[1] -eq "invoke-cpu-sample.ps1 -Cancel -Etl $etl") "mark set: calls '$($calls -join ' | ')'"

        # 配線: Stop-Run は出力先を退ける前に取り消し、採取を始めるのは -SampleEtl のときだけ
        $ast = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'invoke-perf-run.ps1'), [ref]$null, [ref]$null)
        $cmds = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] }, $true))
        $stopRun = $ast.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Stop-Run' }, $true)
        $inStopRun = @($cmds | Where-Object { $_.Extent.StartOffset -ge $stopRun.Extent.StartOffset -and $_.Extent.EndOffset -le $stopRun.Extent.EndOffset })
        $cancelAt = @($inStopRun | Where-Object { $_.GetCommandName() -eq 'Stop-RunSampling' } | ForEach-Object { $_.Extent.StartOffset })
        $moveAt = @($inStopRun | Where-Object { $_.GetCommandName() -eq 'Move-FailedOutDir' } | ForEach-Object { $_.Extent.StartOffset })
        Assert-SelfTest ($cancelAt.Count -eq 1 -and $moveAt.Count -eq 1 -and $cancelAt[0] -lt $moveAt[0]) "Stop-Run: Stop-RunSampling at '$cancelAt', Move-FailedOutDir at '$moveAt'"
        $starts = @($cmds | Where-Object { $_.GetCommandName() -eq 'Start-RunSampling' })
        Assert-SelfTest ($starts.Count -eq 1) "Start-RunSampling called $($starts.Count) times in the runner (want 1)"
        $guard = $starts[0].Parent
        while ($guard -and -not ($guard -is [System.Management.Automation.Language.IfStatementAst])) { $guard = $guard.Parent }
        Assert-SelfTest ($guard -and $guard.Clauses[0].Item1.Extent.Text -eq '$SampleEtl') 'Start-RunSampling is not under if ($SampleEtl)'

        # -SampleEtl と -DryRun は一緒に使えない（3・出力先を作る前に止まる）。ほかの引数は -DryRun が 0 で通る形
        $bin = Join-Path $script:SelfTestRoot 'bin'
        $ghost = Join-Path $script:SelfTestRoot 'ghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master'), $bin
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt'), (Join-Path $bin 'areka.exe')
        $out = Join-Path $script:SelfTestRoot 'dry-out'
        $r = & $realChild -ScriptPath (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') -Quiet -Arguments @('-DryRun', '-SampleEtl', $etl,
            '-OutDir', $out, '-Profile', 'short', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $bin)
        Assert-SelfTest ($r.Code -eq 3 -and -not (Test-Path -LiteralPath $out) -and $r.LastLine -match '-SampleEtl') "-DryRun -SampleEtl: exit code $($r.Code) (want 3), out dir made: $(Test-Path -LiteralPath $out)"
    } }

    [pscustomobject]@{ Name = 'companion-args'; Body = {
        $ok = Test-CompanionArgs -Companions @('ssp,other_1') -CompanionGhost 'pasta-in-windows' -CompanionSurface '1002'
        Assert-SelfTest (-not $ok.Error -and ($ok.Names -join '|') -eq 'ssp|other_1' -and $ok.Surface -eq 1002) "valid: error '$($ok.Error)' names '$($ok.Names -join '|')' surface $($ok.Surface)"
        $ok = Test-CompanionArgs -Companions @('ssp') -CompanionSurface '0'
        Assert-SelfTest (-not $ok.Error -and $ok.Surface -eq 0) "surface 0: error '$($ok.Error)' surface $($ok.Surface)"
        $none = Test-CompanionArgs
        Assert-SelfTest (-not $none.Error -and $none.Names.Count -eq 0 -and $null -eq $none.Surface) "no companions: error '$($none.Error)'"
        foreach ($bad in @(
                @{ C = @('ssp.exe') }, @{ C = @('s sp') }, @{ C = @("`u{3048}`u{3082}") }, @{ C = @('ssp,,x') }, @{ C = @('ssp,ssp') },
                @{ C = @('ssp'); G = "`u{3048}`u{3082}`u{FF1F}`u{FF1F}" }, @{ C = @('ssp'); G = 'ghost\emo2' },
                @{ C = @('ssp'); S = '-1' }, @{ C = @('ssp'); S = '1.5' }, @{ C = @('ssp'); S = 'abc' }, @{ C = @('ssp'); S = '99999999999' },
                @{ G = 'emo2' }, @{ S = '1002' })) {
            $r = Test-CompanionArgs -Companions $bad['C'] -CompanionGhost $bad['G'] -CompanionSurface $bad['S']
            Assert-SelfTest ([bool]$r.Error) "accepted: companions '$($bad['C'] -join ',')' ghost '$(ConvertTo-SelfTestAscii $bad['G'])' surface '$($bad['S'])'"
            Assert-SelfTest ($r.Error -notmatch '[^\x20-\x7E]') "non-ASCII reason: $(ConvertTo-SelfTestAscii $r.Error)"
        }
        # 地域語の例外文・ゴーストのフォルダ名・改行が混ざっても failed: の行は ASCII の 1 行
        $p = [pscustomobject]@{ Reason = 'companion_ghost_mismatch'; Message = "cannot read the running ghosts over SSTP: `u{63A5}`u{7D9A}`r`n  `u{3067}`u{304D}`u{307E}`u{305B}`u{3093} (running: `u{3048}`u{3082},emo2)." }
        $line = "[invoke-perf-run] failed: $(Format-CompanionFailure -Precheck $p)"
        Assert-SelfTest ($line -notmatch '[^\x20-\x7E]') "non-ASCII failed: line: $(ConvertTo-SelfTestAscii $line)"
        Assert-SelfTest ($line -match '^\[invoke-perf-run\] failed: companion check failed: reason=companion_ghost_mismatch .*emo2\)\. areka was not started\.$') "failed: line shape: $(ConvertTo-SelfTestAscii $line)"
    } }

    [pscustomobject]@{ Name = 'sstp-response'; Body = {
        $utf8 = [System.Text.Encoding]::UTF8
        $name = "`u{3048}`u{3082}2DEBUG"
        $v = ConvertFrom-SstpResponse -Bytes ($utf8.GetBytes("SSTP/1.1 200 OK`r`n`r`n$name`r`n`r`n") + [byte]0)
        Assert-SelfTest ($v -eq $name) "200 utf-8: got '$(ConvertTo-SelfTestAscii $v)'"
        $v = ConvertFrom-SstpResponse -Bytes ($utf8.GetBytes("SSTP/1.1 200 OK`r`n`r`nC:\wintools\ssp\ghost\emo2\`r`n`r`n") + [byte]0)
        Assert-SelfTest ($v -eq 'C:\wintools\ssp\ghost\emo2\') "200 path: got '$v'"
        [System.Text.Encoding]::RegisterProvider([System.Text.CodePagesEncodingProvider]::Instance)
        $sjis = [System.Text.Encoding]::GetEncoding('Shift_JIS').GetBytes("SSTP/1.1 200 OK`r`nCharset: Shift_JIS`r`n`r`n$name`r`n`r`n")
        $v = ConvertFrom-SstpResponse -Bytes $sjis
        Assert-SelfTest ($v -eq $name) "200 Shift_JIS header: got '$(ConvertTo-SelfTestAscii $v)'"
        $v = ConvertFrom-SstpResponse -Bytes ($utf8.GetBytes("SSTP/1.1 204 No Content`r`n`r`n") + [byte]0)
        Assert-SelfTest ($null -eq $v) "204: got '$v'"
        foreach ($bad in @("SSTP/1.1 400 Bad Request`r`n`r`n", "HTTP/1.1 200 OK`r`n`r`nx`r`n")) {
            $threw = $false
            try { $null = ConvertFrom-SstpResponse -Bytes $utf8.GetBytes($bad) } catch { $threw = $true }
            Assert-SelfTest $threw "'$(($bad -split "`r")[0])' did not throw"
        }
        $paths = @('C:\home\x\debug\emo2-debug\', 'C:\wintools\ssp\ghost\EMO2\', 'C:\wintools\ssp\ghost\pasta-in-windows\')
        Assert-SelfTest ((Select-CompanionGhostPath -ActivePaths $paths -Ghost 'emo2') -eq $paths[1]) 'emo2: not the folder named emo2'
        Assert-SelfTest ($null -eq (Select-CompanionGhostPath -ActivePaths $paths[0] -Ghost 'emo2')) 'emo2-debug matched emo2'
        Assert-SelfTest ($null -eq (Select-CompanionGhostPath -ActivePaths @() -Ghost 'emo2')) 'no ghosts matched'
    } }

    # 相手のゴーストの名前と面は、前に居るゴーストでなく確かめで選んだゴーストの位置から読む
    [pscustomobject]@{ Name = 'companion-ghost-by-index'; Body = {
        $debug = "`u{3048}`u{3082}2DEBUG"
        $emo = "`u{3048}`u{3082}`u{FF1F}`u{FF1F}"
        $emoPath = 'C:\wintools\ssp\ghost\emo2\'
        $script:FakeSstp = @{}
        function Invoke-SstpGetProperty { param([string]$Property) if ($script:FakeSstp.ContainsKey($Property)) { $script:FakeSstp[$Property] } else { $null } }
        $fill = {
            param([string]$Current)
            $script:FakeSstp = @{
                'activeghostlist.count' = '2'
                'activeghostlist.index(0).path' = 'C:\home\x\debug\emo2-debug\'; 'activeghostlist.index(0).name' = $debug; 'activeghostlist.index(0).scope(0).surface.num' = '5'
                'activeghostlist.index(1).path' = $emoPath; 'activeghostlist.index(1).name' = $emo; 'activeghostlist.index(1).scope(0).surface.num' = '1000'
            }
            $script:FakeSstp['currentghost.name'] = $script:FakeSstp["activeghostlist.index($Current).name"]
            $script:FakeSstp['currentghost.scope(0).surface.num'] = $script:FakeSstp["activeghostlist.index($Current).scope(0).surface.num"]
        }
        $root = Join-Path $script:SelfTestRoot 'byindex'
        foreach ($current in 0, 1) {
            & $fill $current
            $pre = Invoke-CompanionPrecheck -Names @() -Ghost 'emo2' -ArekaGhostRoot $root
            Assert-SelfTest ($pre.GhostPath -eq $emoPath -and $pre.GhostIndex -eq 1) "current $($current): matched '$($pre.GhostPath)' at $($pre.GhostIndex)"
            $pre.Reason = 'ok'
            $pre.Pids['ssp'] = 500
            $c = New-Conditions -Names @('ssp') -Ghost 'emo2' -Surface 1002 -Precheck $pre -GhostRoot $root -RepoRoot $root -RustLog ''
            Assert-SelfTest ($c['companion_ssp_ghost'] -eq $emo -and $c['companion_ssp_surface_start'] -eq '1000') "current $($current): ghost '$(ConvertTo-SelfTestAscii $c['companion_ssp_ghost'])' surface '$($c['companion_ssp_surface_start'])'"
            $csv = Join-Path $script:SelfTestRoot "byindex-$current.csv"
            $state = New-ProcsState -CsvPath $csv -Precheck $pre -SurfaceNum 1002
            Add-ProcsRows -State $state -Samples @([pscustomobject]@{ Path = '\\HOST\process(ssp)\ID Process'; CookedValue = 500 }) -ArekaPid 100 -Stamp 'T'
            Complete-Conditions -Conditions $c -State $state -Names @('ssp') -ReadSstp $true
            Assert-SelfTest ((Get-Content -LiteralPath $csv) -eq 'T,ssp,500,,,,0,0,1000' -and $c['companion_ssp_surface_end'] -eq '1000') "current $($current): row '$(Get-Content -LiteralPath $csv)' end '$($c['companion_ssp_surface_end'])'"
        }
        # 走りの途中で並びが変わったら、別のゴーストの値を書かない
        $script:FakeSstp['activeghostlist.index(1).path'] = 'C:\wintools\ssp\ghost\other\'
        $v = Get-SstpValueOrNote $pre 'scope(0).surface.num'
        Assert-SelfTest ($v -like '(unavailable: ghost list changed*') "list changed: got '$v'"
        # -CompanionGhost が無ければ前に居るゴースト
        $v = Get-SstpValueOrNote ([pscustomobject]@{ GhostPath = ''; GhostIndex = -1 }) 'scope(0).surface.num'
        Assert-SelfTest ($v -eq '1000') "no ghost named: got '$v'"
    } }

    [pscustomobject]@{ Name = 'procs-lines'; Body = {
        $f = { param($inst, $c, $v) [pscustomobject]@{ Path = "\\HOST\$inst\$c"; CookedValue = $v } }
        $samples = @(
            (& $f 'process(areka)' 'ID Process' 300), (& $f 'process(areka)' '% Processor Time' 9.0), (& $f 'process(areka)' 'Creating Process ID' 1)
            (& $f 'process(areka#1)' 'ID Process' 100), (& $f 'process(areka#1)' '% Processor Time' 12.345)
            (& $f 'process(areka#1)' 'Working Set' 200000000), (& $f 'process(areka#1)' 'Private Bytes' 150000000), (& $f 'process(areka#1)' 'Creating Process ID' 7)
            (& $f 'process(areka-shiori-host.x86)' 'ID Process' 101), (& $f 'process(areka-shiori-host.x86)' '% Processor Time' 0.5)
            (& $f 'process(areka-shiori-host.x86)' 'Working Set' 30000000), (& $f 'process(areka-shiori-host.x86)' 'Private Bytes' 20000000)
            (& $f 'process(areka-shiori-host.x86)' 'Creating Process ID' 100)
            (& $f 'process(areka-impl-watch)' 'ID Process' 102), (& $f 'process(areka-impl-watch)' 'Creating Process ID' 100)
            (& $f 'process(ssp)' 'ID Process' 500), (& $f 'process(ssp)' '% Processor Time' 1.5)
            (& $f 'process(ssp)' 'Working Set' 115011584), (& $f 'process(ssp)' 'Private Bytes' 76447744)
            (& $f 'processor(_total)' '% Processor Time' 23.5)
            (& $f 'gpu process memory(pid_100_luid_0x0_0xa_phys_0)' 'Dedicated Usage' 1000), (& $f 'gpu process memory(pid_100_luid_0x0_0xb_phys_0)' 'Dedicated Usage' 24)
            (& $f 'gpu process memory(pid_100_luid_0x0_0xa_phys_0)' 'Shared Usage' 7)
        )
        $parsed = Read-ProcsSamples -Samples $samples
        Assert-SelfTest ($parsed.MachineCpu -eq 23.5) "machine cpu: got $($parsed.MachineCpu)"
        $pids = [ordered]@{ 'ssp' = 500; 'other' = 0 }
        $got = @(Format-ProcsLines -Parsed $parsed -Stamp 'T' -ArekaPid 100 -CompanionPids $pids -Surface '1002') -join '|'
        $want = @('T,areka,100,12.35,200000000,150000000,1024,7,', 'T,helper,101,0.50,30000000,20000000,0,0,',
                  'T,ssp,500,1.50,115011584,76447744,0,0,1002', 'T,other,,,,,,,') -join '|'
        Assert-SelfTest ($got -eq $want) "lines: got '$got'"
        # areka の行の CPU は cpu.csv と同じ選びの値
        $cpu = (Select-ProcessCpuValue -Samples $samples -TargetProcessId 100).ToString('F2', [Globalization.CultureInfo]::InvariantCulture)
        Assert-SelfTest ($got.StartsWith("T,areka,100,$cpu,")) "areka cpu $cpu differs from cpu.csv"

        # 途中で相手が消えたら欄を空にし、最初の時刻だけ残す（戻っても同じ pid でなければ空のまま）
        $csv = Join-Path $script:SelfTestRoot 'procs.csv'
        $state = New-ProcsState -CsvPath $csv -Precheck ([pscustomobject]@{ Pids = [ordered]@{ 'ssp' = 500 } }) -SurfaceNum $null
        Add-ProcsRows -State $state -Samples $samples -ArekaPid 100 -Stamp 'T1' -IsAlive { $false }
        $gone = @($samples | Where-Object { $_.Path -notlike '*process(ssp)*' })
        Add-ProcsRows -State $state -Samples $gone -ArekaPid 100 -Stamp 'T2' -IsAlive { $false }
        Add-ProcsRows -State $state -Samples $gone -ArekaPid 100 -Stamp 'T3' -IsAlive { $false }
        Add-ProcsRows -State $state -Samples $samples -ArekaPid 100 -Stamp 'T4' -IsAlive { $false }
        $ssp = @(Get-Content -LiteralPath $csv | Where-Object { $_ -match '^T\d,ssp,' })
        Assert-SelfTest (($ssp -join '|') -eq 'T1,ssp,500,1.50,115011584,76447744,0,0,|T2,ssp,,,,,,,|T3,ssp,,,,,,,|T4,ssp,,,,,,,') "lost rows: '$($ssp -join '|')'"
        Assert-SelfTest ($state.LostAt -eq 'T2' -and $state.MachineCpu.Count -eq 4) "lost at '$($state.LostAt)', machine cpu count $($state.MachineCpu.Count)"

        # 1 回の採取で相手の行が抜けても、まだ生きていれば消えた扱いにしない（その回は空の行・次の回は埋まる）
        $csv2 = Join-Path $script:SelfTestRoot 'procs-blip.csv'
        $state = New-ProcsState -CsvPath $csv2 -Precheck ([pscustomobject]@{ Pids = [ordered]@{ 'ssp' = 500 } }) -SurfaceNum $null
        Add-ProcsRows -State $state -Samples $gone -ArekaPid 100 -Stamp 'T1' -IsAlive { $true }
        Add-ProcsRows -State $state -Samples $samples -ArekaPid 100 -Stamp 'T2' -IsAlive { $true }
        $ssp = @(Get-Content -LiteralPath $csv2 | Where-Object { $_ -match '^T\d,ssp,' })
        Assert-SelfTest (($ssp -join '|') -eq 'T1,ssp,,,,,,,|T2,ssp,500,1.50,115011584,76447744,0,0,') "blip rows: '$($ssp -join '|')'"
        Assert-SelfTest ($state.LostAt -eq '' -and $state.Pids['ssp'] -eq 500) "blip lost at '$($state.LostAt)', pid $($state.Pids['ssp'])"
    } }

    [pscustomobject]@{ Name = 'companion-precheck-wiring'; Body = {
        $bin = Join-Path $script:SelfTestRoot 'cbin'
        $ghost = Join-Path $script:SelfTestRoot 'cghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master'), $bin
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt'), (Join-Path $bin 'areka.exe')
        $common = @('-Profile', 'short', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $bin, '-DryRun')
        $script_ = Join-Path $PSScriptRoot 'invoke-perf-run.ps1'
        # 引数の不正は出力先を作る前に 3
        foreach ($bad in @(@('-Companions', 'ssp', '-CompanionSurface', '-1'), @('-Companions', 'ssp.exe'), @('-CompanionGhost', 'emo2'))) {
            $out = Join-Path $script:SelfTestRoot ('bad-' + [Guid]::NewGuid().ToString('N'))
            $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments ($common + @('-OutDir', $out) + $bad)
            Assert-SelfTest ($r.Code -eq 3 -and -not (Test-Path -LiteralPath $out)) "$($bad -join ' '): exit code $($r.Code) (want 3), out dir made: $(Test-Path -LiteralPath $out)"
        }
        # 相手が居なければ areka を起こさず 6・理由の語を端末の行と run-meta.txt の [conditions] に残す
        $out = Join-Path $script:SelfTestRoot 'absent'
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments ($common + @('-OutDir', $out, '-Companions', 'areka_selftest_absent'))
        $meta = Join-Path "$out-FAILED" 'run-meta.txt'
        Assert-SelfTest ($r.Code -eq $EXIT_COMPANION -and $EXIT_COMPANION -eq 6) "absent: exit code $($r.Code) (want 6)"
        Assert-SelfTest ((@($r.Err) -match 'reason=companion_absent').Count -gt 0) "absent: no reason line in '$(ConvertTo-SelfTestAscii (@($r.Err) -join ' | '))'"
        Assert-SelfTest ((Test-Path -LiteralPath $meta) -and (Select-String -LiteralPath $meta -Pattern '^precheck = companion_absent$' -Quiet)) "absent: run-meta has no precheck = companion_absent"
        Assert-SelfTest (-not (Test-Path -LiteralPath (Join-Path "$out-FAILED" 'DRY-RUN.txt'))) 'absent: went on to the dry run'
        # 相手なしの -DryRun は 0 で、末尾の節が [conditions]（companions = none・precheck = ok）
        $out = Join-Path $script:SelfTestRoot 'none'
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments ($common + @('-OutDir', $out))
        $text = Get-Content -LiteralPath (Join-Path $out 'run-meta.txt') -Raw
        Assert-SelfTest ($r.Code -eq 0) "none: exit code $($r.Code) (want 0): $($r.LastLine)"
        $tail = ($text -split '\[conditions\]')[-1]
        Assert-SelfTest ($text -match '(?m)^\[conditions\]\r?$' -and $tail -match '(?m)^companions = none\r?$' -and $tail -match '(?m)^precheck = ok\r?$' -and $tail -notmatch '(?m)^\[') "none: [conditions] is not the last section with companions = none / precheck = ok"
        # -DryRun はカーソルを動かさず、動かさなかったことを run-meta.txt に残す
        Assert-SelfTest ($text -match '(?m)^cursor_park = skipped \(dry run\)\r?$') 'none: run-meta has no cursor_park = skipped (dry run)'
    } }

    [pscustomobject]@{ Name = 'hour-profile-dryrun'; Body = {
        $bin = Join-Path $script:SelfTestRoot 'hbin'
        $ghost = Join-Path $script:SelfTestRoot 'hghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master'), $bin
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt'), (Join-Path $bin 'areka.exe')
        $out = Join-Path $script:SelfTestRoot 'hour-out'
        $r = Invoke-PwshChild -ScriptPath (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') -Quiet -Arguments @('-DryRun', '-OutDir', $out,
            '-Profile', 'hour', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $bin)
        Assert-SelfTest ($r.Code -eq 0) "hour dry run: exit code $($r.Code) (want 0): $(ConvertTo-SelfTestAscii $r.LastLine)"
        $text = Get-Content -LiteralPath (Join-Path $out 'run-meta.txt') -Raw
        foreach ($want in @('profile = hour', 'env_smoke_exit_ms = 3600000', 'SMOKE_EXIT_MS_HOUR = 3600000', 'quiet_mode = not_required')) {
            Assert-SelfTest ($text -match ('(?m)^' + [regex]::Escape($want) + '\r?$')) "hour dry run: run-meta has no '$want'"
        }
    } }

    [pscustomobject]@{ Name = 'probe-profile-dryrun'; Body = {
        $bin = Join-Path $script:SelfTestRoot 'pbin'
        $ghost = Join-Path $script:SelfTestRoot 'pghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master'), $bin
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt'), (Join-Path $bin 'areka.exe')
        $out = Join-Path $script:SelfTestRoot 'probe-out'
        $r = Invoke-PwshChild -ScriptPath (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') -Quiet -Arguments @('-DryRun', '-OutDir', $out,
            '-Profile', 'probe', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $bin)
        Assert-SelfTest ($r.Code -eq 0) "probe dry run: exit code $($r.Code) (want 0): $(ConvertTo-SelfTestAscii $r.LastLine)"
        $text = Get-Content -LiteralPath (Join-Path $out 'run-meta.txt') -Raw
        foreach ($want in @('profile = probe', 'env_smoke_exit_ms = 2160000', 'SMOKE_EXIT_MS_HOUR = 3600000', 'quiet_mode = not_required')) {
            Assert-SelfTest ($text -match ('(?m)^' + [regex]::Escape($want) + '\r?$')) "probe dry run: run-meta has no '$want'"
        }
    } }

    [pscustomobject]@{ Name = 'rig-profile-dryrun'; Body = {
        $bin = Join-Path $script:SelfTestRoot 'rbin'
        $ghost = Join-Path $script:SelfTestRoot 'rghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master'), $bin
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt'), (Join-Path $bin 'areka.exe')
        $out = Join-Path $script:SelfTestRoot 'rig-out'
        $r = Invoke-PwshChild -ScriptPath (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') -Quiet -Arguments @('-DryRun', '-OutDir', $out,
            '-Profile', 'rig', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $bin)
        Assert-SelfTest ($r.Code -eq 0) "rig dry run: exit code $($r.Code) (want 0): $(ConvertTo-SelfTestAscii $r.LastLine)"
        $text = Get-Content -LiteralPath (Join-Path $out 'run-meta.txt') -Raw
        foreach ($want in @('profile = rig', 'env_smoke_exit_ms = 780000', 'SMOKE_EXIT_MS_HOUR = 3600000', 'quiet_mode = not_required')) {
            Assert-SelfTest ($text -match ('(?m)^' + [regex]::Escape($want) + '\r?$')) "rig dry run: run-meta has no '$want'"
        }
    } }

    [pscustomobject]@{ Name = 'hour-profile-quiet-gate'; Body = {
        $script_ = Join-Path $PSScriptRoot 'invoke-perf-run.ps1'
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments @('-Profile', 'hour', '-Build', 'bogus')
        Assert-SelfTest ($r.Code -eq 3) "hour without quiet args: exit code $($r.Code) (want 3)"
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments @('-Profile', 'probe', '-Build', 'bogus')
        Assert-SelfTest ($r.Code -eq 3) "probe without quiet args: exit code $($r.Code) (want 3)"
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments @('-Profile', 'rig', '-Build', 'bogus')
        Assert-SelfTest ($r.Code -eq 3) "rig without quiet args: exit code $($r.Code) (want 3)"
        $r = Invoke-PwshChild -ScriptPath $script_ -Quiet -Arguments @('-Profile', 'short', '-Build', 'bogus')
        Assert-SelfTest ($r.Code -eq 2) "short without quiet args: exit code $($r.Code) (want 2)"
    } }

    [pscustomobject]@{ Name = 'stop-run-ascii'; Body = {
        # 失敗の理由に地域語のパスが混ざっても、端末へ出る行は印字できる ASCII だけ
        $ghost = Join-Path $script:SelfTestRoot 'aghost'
        $null = New-Item -ItemType Directory -Path (Join-Path $ghost 'ghost\master')
        $null = New-Item -ItemType File -Path (Join-Path $ghost 'ghost\master\descript.txt')
        $bin = Join-Path $script:SelfTestRoot ('bin-' + [char]0x3042)
        $r = Invoke-PwshChild -ScriptPath (Join-Path $PSScriptRoot 'invoke-perf-run.ps1') -Quiet -Arguments @('-DryRun',
            '-OutDir', (Join-Path $script:SelfTestRoot 'ascii-out'), '-Profile', 'short', '-Build', 'dev', '-BinDir', $bin, '-GhostRoot', $ghost, '-BalloonRoot', $ghost)
        $lines = @($r.Out) + @($r.Err)
        $bad = @($lines | Where-Object { $_ -match '[^ -~]' })
        Assert-SelfTest ($r.Code -eq 3 -and $r.LastLine -match '-BinDir') "missing -BinDir: exit code $($r.Code) (want 3): $(ConvertTo-SelfTestAscii $r.LastLine)"
        Assert-SelfTest ($bad.Count -eq 0) "non-ASCII console lines: $(ConvertTo-SelfTestAscii ($bad -join ' | '))"
    } }

    [pscustomobject]@{ Name = 'cursor-park-wiring'; Body = {
        # 測る走りは毎回、areka を起こす前に 1 度だけカーソルを定位置へ置き、その値を run-meta.txt の [実行] に書く
        $ast = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'invoke-perf-run.ps1'), [ref]$null, [ref]$null)
        $calls = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Move-CursorToPark' }, $true))
        $starts = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Start-Process' }, $true))
        Assert-SelfTest ($calls.Count -eq 1) "Move-CursorToPark called $($calls.Count) times in the runner (want 1)"
        Assert-SelfTest ($starts.Count -ge 1 -and $calls[0].Extent.StartOffset -lt ($starts | ForEach-Object { $_.Extent.StartOffset } | Measure-Object -Minimum).Minimum) 'Move-CursorToPark is not before Start-Process'
        $keyed = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.HashtableAst] -and @($n.KeyValuePairs | Where-Object { $_.Item1.Extent.Text -eq "'cursor_park'" }).Count -eq 1 }, $true))
        Assert-SelfTest ($keyed.Count -eq 1 -and @($keyed[0].KeyValuePairs | Where-Object { $_.Item1.Extent.Text -eq "'quiet_mode'" }).Count -eq 1) 'cursor_park is not in the run section of run-meta.txt'
    } }
)

function Invoke-PerfRunSelfTest {
    $repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    $script:SelfTestRoot = Join-Path $repo ('target\perf-loop-tmp\selftest-' + [Guid]::NewGuid().ToString('N'))
    $script:SelfTestOk = 0
    $ng = 0
    $null = New-Item -ItemType Directory -Path $script:SelfTestRoot -Force
    try {
        foreach ($check in $PerfRunSelfTestChecks) {
            try {
                $null = & $check.Body
                $script:SelfTestOk++
            } catch {
                $ng++
                Write-Info "NG $($check.Name): $(ConvertTo-SelfTestAscii $_.Exception.Message)"
            }
        }
    } finally {
        Remove-Item -LiteralPath $script:SelfTestRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    return $ng
}
