<#
.SYNOPSIS
  全体テスト（tools/test-all.ps1）の記録で赤になったテストを、建て済みの同じ実行ファイルで指定の回数だけ回し直す。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log <記録> -Times <1 から 1000> [-RunTimeoutSec <秒>] [-DeskHeld]

  記録は、全体テストの標準出力と標準エラーを 1 つに保存したファイルで、この作業木の target\ の下に在る物だけを受ける。
  相対パスは作業木の根から数える。最後まで進んだ記録だけを読み、段の合否と、記録から読んだ赤を突き合わせる。

  赤のテストは 1 本ずつ、1 回ごとに別のプロセスで、crates\<クレート> を作業フォルダにして走らせる。ビルドはしない。
  -RunTimeoutSec は 1 回ごとの上限（省くと 600 秒）。越えたら止めて、その回を赤と数える。
  窓を出すテスト（gui_ で始まる名前か、gui tests の段）は、排他テストの机を持つときに付ける -DeskHeld が在るときだけ走らせる。

  終了コード:
    0  記録に赤が無い。または、回し直しがすべて緑
    2  回し直しで 1 回以上赤になった
    1  確かめられなかった（読めない記録、回し直せない赤、回されなかった段など）。理由を出す。回し直せる赤は走らせてから終わる

  出力は ASCII で 10 行以内。target\impl-check\rerun-<日時>-<pid>\ に次を残す:
    summary.txt      問題と、テストごとの赤の回数の全部
    <番号>-<回>.log  1 回ごとの出力
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'impl-check-common.ps1')

$root = Split-Path -Parent $PSScriptRoot

# 記録の終わりの一覧を読む。返り値: 段の名前ごとの OK、FAIL、SKIP
# 一覧か、終わりの行まで達していない記録と、読めない行の在る記録は throw する。
function Read-StepList([string[]]$Lines) {
    $notDone = 'the log does not reach the end of the full test (no list of steps with its last line)'
    # 検査の組の一覧（==== check results）は、全体の終わりではない。
    $at = [Array]::FindLastIndex($Lines, [Predicate[string]] { $args[0] -cmatch '\A==(> |== results \()' })
    if ($at -lt 0 -or $Lines[$at] -clike '==> *') { throw $notDone }
    $steps = [ordered]@{}
    foreach ($line in $Lines | Select-Object -Skip ($at + 1)) {
        if ($line -cmatch '\A(OK  |FAIL)  (.+) \(\d+ s, exit code -?\d+\)\z') { $steps[$Matches[2]] = $Matches[1].Trim() }
        elseif ($line -cmatch '\ASKIP  (.+) \(skipped \(.+\)\)\z') { $steps[$Matches[1]] = 'SKIP' }
        elseif ($line -cmatch '\A(?:all steps green|red: (\d+) steps)\z') {
            $failed = @($steps.Values | Where-Object { $_ -ceq 'FAIL' }).Count
            if (-not $steps.Count -or [int]$Matches[1] -ne $failed) { throw "cannot read the log: '$line', but the list has $failed red of $($steps.Count) steps" }
            return $steps
        }
        elseif ($line -and $line -cnotlike 'THIRD-PARTY-NOTICES.md has changes *') { throw "cannot read the log, unknown line in the list of steps: $line" }
    }
    throw $notDone
}

# 実行ファイルを今の作業木で回し直せない理由を返す。回し直せるなら ''。
function Get-Obstacle([string]$Exe) {
    if (-not $Exe) { return 'the log does not name its program' }
    if ($Exe -cnotmatch '\Atarget\\(?:[^\\]+\\)?debug\\build\\([^\\]+)\\') { return "cannot tell the crate from the path of the program: $Exe" }
    if (-not [IO.File]::Exists("$root\crates\$($Matches[1])\Cargo.toml")) { return "no such folder of a crate: crates\$($Matches[1])" }
    if (-not [IO.File]::Exists("$root\$Exe")) { return "no such program: $Exe" }
    if ([IO.File]::GetLastWriteTimeUtc("$root\$Exe") -gt $logTime) { return "rebuilt after the log: $Exe" }
    ''
}

$code = 1
$items = [string[]]@()
$tail = @()
$folder = ''
try {
    $own = Read-CheckArgs $PSCommandPath @('Log', 'Times', 'RunTimeoutSec') @('DeskHeld')
    if ($own.Rest.Count) { throw 'no arguments are taken after --' }
    foreach ($name in 'Log', 'Times') { if (-not $own[$name]) { throw "no -$name" } }
    if ($own['Times'] -cnotmatch '\A([1-9][0-9]{0,2}|1000)\z') { throw "-Times takes a whole number from 1 to 1000: $($own['Times'])" }
    $times = [int]$own['Times']
    $seconds = $own['RunTimeoutSec'] ?? '600'
    if ($seconds -cnotmatch '\A[1-9][0-9]{0,5}\z') { throw "-RunTimeoutSec takes whole seconds from 1 to 999999: $seconds" }
    $limit = [int]$seconds * 1000

    $log = [IO.Path]::GetFullPath($own['Log'], $root)
    # 同じ相対パスの実行ファイルがこの作業木にも在りうるので、ほかの作業木の記録は中身では見分けられない。
    if (-not $log.StartsWith("$root\target\", [StringComparison]::OrdinalIgnoreCase)) { throw "the log is not under target of this worktree: $log" }
    if (-not [IO.File]::Exists($log)) { throw "no such log: $log" }
    $logTime = [IO.File]::GetLastWriteTimeUtc($log)
    $lines = [IO.File]::ReadAllLines($log)
    $steps = Read-StepList $lines
    $groups = @(Read-TestLog $lines)
    if (-not @($groups | Where-Object Exe).Count) { throw 'cannot read the log: no line names a test program (Running ...); save both stdout and stderr' }
    $redGroups = @($groups | Where-Object { $_.Failed -or $_.Abnormal })

    # 段ごとの、cargo が赤と知らせた実行ファイルと文書テストの数。見出しを読めずに前の組へ混ざった赤を見つける。
    $told = @{}
    $at = ''
    switch -Regex -CaseSensitive ($lines) {
        '\A==> (.+)\z' { $at = $Matches[1] }
        'error: (?:doc)?test failed, to rerun' { $told[$at]++ }
    }

    # alloc_talk_* の段は、この実行ファイルを cargo を通さずに起こすので、段の中に見出しが無い。
    $talkExe = @($lines | Where-Object { $_ -cmatch 'Running unittests src\\main\.rs \((target\\debug\\build\\areka[\\/].+)\)\z' } | ForEach-Object { $Matches[1] } | Select-Object -Unique)

    $problems = @(
        foreach ($group in $redGroups) { if (-not $steps.Contains($group.Step)) { "$($group.Step): not in the list of steps, but the log has a red test program in it" } }
    )
    $reds = @()
    foreach ($step in $steps.Keys) {
        $found = @($redGroups | Where-Object { $_.Step -ceq $step })
        $programs = @($found | ForEach-Object { $_.Doc ? 'doc tests' : ($_.Exe -replace '.*\\') }) -join ', '
        if ($steps[$step] -ceq 'SKIP') { $problems += "${step}: skipped, its tests did not run"; continue }
        if ($steps[$step] -ceq 'OK') {
            if ($found.Count) { $problems += "${step}: OK in the list, but the log has a red test program: $programs" }
            continue
        }
        if (-not $found.Count) { $problems += "${step}: failed, but the log has no red test of this step (not a test step, or a failed build)" }
        elseif ($told[$step] -gt $found.Count) { $problems += "${step}: cargo reports $($told[$step]) red test programs, but only $($found.Count) can be read from the log" }
        foreach ($group in $found) {
            $program = $group.Exe -replace '.*\\'
            if ($group.Abnormal) { $problems += "${step}: ended abnormally, the names of the tests are not known: $($group.Doc ? 'doc tests' : $program)"; continue }
            if ($group.Doc) { $problems += "${step}: $($group.Failed) red doc tests, they have no program to run: $($group.Names -join ', ')"; continue }
            if ($group.Failed -ne $group.Names.Count) { $problems += "${step}: $($group.Failed) red, but the names of the tests cannot be read: $program"; continue }
            $exe = $group.Exe
            if (-not $exe -and $step -clike 'alloc_talk_*' -and $talkExe.Count -eq 1) { $exe = $talkExe[0] }
            foreach ($test in $group.Names) { $reds += [pscustomobject]@{ Step = $step; Test = $test; Exe = $exe.Replace('/', '\') } }
        }
    }

    $folder = New-RunFolder $root 'rerun'
    $tail = @("log: $folder")
    $results = @()
    $again = 0
    $number = 0
    foreach ($red in $reds) {
        $number++
        $name = "$($red.Step)  $($red.Test)"
        $gui = $red.Step -ceq 'gui tests' -or ($red.Test -split '::')[-1] -clike 'gui_*'
        if ($gui -and -not $own['DeskHeld']) { $problems += "${name}: shows a window, not run; hold the exclusive-test desk and add -DeskHeld"; continue }
        $words = @('--exact', $red.Test) + @(if ($gui) { '--ignored', '--test-threads=1' })
        $failed = 0
        $late = 0
        for ($run = 1; $run -le $times; $run++) {
            $why = Get-Obstacle $red.Exe
            if ($why) { break }
            $crate = $red.Exe -replace '\A.*?\\build\\([^\\]+)\\.*\z', '$1'
            $output = "$folder\$number-$run.log"
            $clock = [System.Diagnostics.Stopwatch]::StartNew()
            try { $r = Invoke-Logged "$root\$($red.Exe)" $words "$root\crates\$crate" $output '' $limit }
            catch {
                # 上限で止めた後に、記録を放さないプロセスが残った。その回も上限越えである。
                if ($clock.ElapsedMilliseconds -lt $limit) { throw }
                $r = @{ TimedOut = $true }
            }
            if ($r.TimedOut) { $late++; $failed++; continue }
            # テストが残した子が、まだ書き込み用に開いていることが在る。
            $reader = [IO.StreamReader]::new([IO.File]::Open($output, 'Open', 'Read', 'ReadWrite'))
            try { $seen = @(Read-TestLog ($reader.ReadToEnd() -split '\r?\n')) } finally { $reader.Dispose() }
            $last = $seen[-1]
            if ($r.Code -eq 0 -and $last.Ran -and -not $last.Failed -and -not $last.Abnormal) { continue }
            if (-not @($seen | Where-Object { $_.Ran -or $_.Abnormal }).Count) { $why = "no test ran in run $run of $times (exit code $($r.Code)); ignored, or not in this program"; break }
            $failed++
        }
        if ($why) { $problems += "${name}: $why"; continue }
        if ($failed) { $again++ }
        $results += "$failed/$times red  $name$($late ? "  timed out $late" : '')"
    }

    $items = [string[]]@($problems; $results)
    [IO.File]::WriteAllLines("$folder\summary.txt", $items)
    $head = $items.Count ? "$($problems.Count) problems, $again of $($results.Count) rerun tests red" : '0 red tests in the log'
    $code = $problems.Count ? 1 : $again ? 2 : 0
}
catch {
    $items = @()
    $head = "failed: $($_.Exception.GetBaseException().Message)"
}
Write-Report "impl-check-rerun: $head" $items $tail "$folder\summary.txt"
exit $code
