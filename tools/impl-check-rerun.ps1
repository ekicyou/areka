<#
.SYNOPSIS
  全体テスト（tools/test-all.ps1）の記録を読み、赤のテストを、回し直せる物と回し直せない問題に分ける。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log <記録> -Times <回数>

  記録は、全体テストの標準出力と標準エラーを 1 つに保存したファイルで、この作業木の target\ の下に在る物だけを受ける。
  相対パスは作業木の根から数える。最後まで進んだ記録だけを読み、段の合否と、記録から読んだ赤を突き合わせる。

  終了コード:
    0  記録に赤が無い
    1  確かめられなかった（読めない記録、回し直せない赤、回されなかった段、まだ回し直していない赤など）。理由を出す

  出力は ASCII で 10 行以内。target\impl-check\rerun-<日時>-<pid>\ に次を残す:
    summary.txt   問題と赤のテストの全部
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
    $own = Read-CheckArgs $PSCommandPath @('Log', 'Times') @()
    if ($own.Rest.Count) { throw 'no arguments are taken after --' }
    foreach ($name in 'Log', 'Times') { if (-not $own[$name]) { throw "no -$name" } }
    if ($own['Times'] -cnotmatch '\A[1-9][0-9]{0,5}\z') { throw "-Times takes a whole number from 1 to 999999: $($own['Times'])" }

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
        foreach ($group in $found) {
            $program = $group.Exe -replace '.*\\'
            if ($group.Abnormal) { $problems += "${step}: ended abnormally, the names of the tests are not known: $($group.Doc ? 'doc tests' : $program)"; continue }
            if ($group.Doc) { $problems += "${step}: $($group.Failed) red doc tests, they have no program to run: $($group.Names -join ', ')"; continue }
            if ($group.Failed -ne $group.Names.Count) { $problems += "${step}: $($group.Failed) red, but the names of the tests cannot be read: $program"; continue }
            $exe = $group.Exe
            if (-not $exe -and $step -clike 'alloc_talk_*' -and $talkExe.Count -eq 1) { $exe = $talkExe[0] }
            $exe = $exe.Replace('/', '\')
            $why = Get-Obstacle $exe
            foreach ($test in $group.Names) {
                if ($why) { $problems += "$step  ${test}: $why" }
                else { $reds += [pscustomobject]@{ Step = $step; Test = $test; Exe = $exe } }
            }
        }
    }

    $folder = New-RunFolder $root 'rerun'
    $tail = @("log: $folder")
    $items = [string[]]@($problems; foreach ($red in $reds) { "$($red.Step)  $($red.Test)  not rerun" })
    [IO.File]::WriteAllLines("$folder\summary.txt", $items)
    if ($items.Count) { $head = "$($problems.Count) problems, $($reds.Count) red tests not rerun" }
    else {
        $head = '0 red tests in the log'
        $code = 0
    }
}
catch {
    $items = @()
    $head = "failed: $($_.Exception.GetBaseException().Message)"
}
Write-Report "impl-check-rerun: $head" $items $tail "$folder\summary.txt"
exit $code
