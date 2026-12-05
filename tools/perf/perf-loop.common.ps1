#Requires -Version 7.0
<#
================================================================================
perf-loop.common.ps1 — perf-loop.ps1 が dot-source する共通部品
  spec: areka-P0-draw-load-parity（要件 1.2 / 2.10 / 2.11・design「計測の道具
        （tools/perf/）→ C5 perf-loop.ps1 → Batch / Job Contract」）

このファイルは単体では何も実行しない（関数と定数を置くだけ）。perf-loop.ps1 の先頭で

    . (Join-Path $PSScriptRoot 'perf-loop.common.ps1')

として読み込むことで、次の部品が呼び出し側の scope に入る。読み込むのは
perf-tool-base.ps1（表示・時刻・子の起こし方・目標定義の読み・検体の在り処）だけで、
単独で読み込んでも動く（tools/encoding-check.ps1 が Invoke-Child／Invoke-PwshChild を使う形）。

  終了と定数        … Exit-WithResult / Stop-Run / Exit-OnUnexpectedError（trap から）・終了コード（$EXIT_*）・$BUILD_KINDS・$repoRoot
                       終了は必ず Exit-WithResult を通る。ここが標準出力の末尾へ
                       `PERF-LOOP RESULT <sub> code=<n> dir=<path>` の 1 行を出す
                       唯一の場所である（背景実行の終了で会話へ届く形＝要件 1.11）
  目標定義の引き口   … Get-GoalConfig / Get-JudgeScriptVersion
                       Get-MeasureToml / Get-MeasureTomlInt / Get-MeasureTomlArray
                       Get-Measure* は $script:GoalConfig.Toml を引く節・鍵の読み口で、
                       呼び手は計測の本体（perf-loop.measure.ps1）＝置き場だけがここ
  任意の鍵とその集計 … Get-MeasureVerdictRunDirs / Get-MeasureCompanionArgs / Get-MeasureFinalCriteria /
                       Get-MeasureCriteriaVerdict（純関数）/ Invoke-MeasureBreakdown(Compare) / Invoke-MeasureVsBaseline
                       これも呼び手は計測の本体（行数上限のため置き場だけがここ）
  出力先の配置       … Get-LoopDir / Resolve-RunDir / Resolve-LoopPath / New-LoopDir / Test-ResumeArtifact
  preflight の判定   … Get-PreflightCode / Test-GoalTextCharCount（純関数）/ Get-PythonVersionText
                       %LOCALAPPDATA%\areka-diag\perf-loop\<goal>\… の唯一の所在

なぜ別ファイルなのか:
  同じ入口が計測サブコマンド 8 本（measure-baseline／rank-run／rank／prepare-ab／
  measure-ab／compare／followup／final）まで持つ。1 ファイル 1,000 行の上限
  （要件・steering）に収めるため、入口（perf-loop.ps1）・共通部品（本ファイル）・
  計測の本体（perf-loop.measure.ps1。実行体の用意 perf-loop.build.ps1 と出力先の扱い
  perf-loop.rundir.ps1 を自分で読み込む）に分けてある。

呼び出し側が事前に置いておく script scope の変数（Exit-WithResult ほかが読む）:
  $script:CurrentSub   … 実行中のサブコマンド名（RESULT 行の <sub>）
  $script:CurrentDir   … そのサブコマンドの出力先（無ければ '-'）
  $script:OutRootPath  … 出力先の根（既定は %LOCALAPPDATA%\areka-diag\perf-loop）
  $script:GoalName     … 目標の名前（出力先の第 2 階層）
  次の 5 つは perf-loop.measure.ps1 と perf-loop.build.ps1 が読む（このファイルは読まない）:
  $script:DryRunMode   … -DryRun の真偽（走らせずに配管だけを確かめる）
  $script:ResumeMode   … -Resume の真偽（終わりきった走行と実行体を使い回す）
  $script:BinDirArg    … -BinDir の値（無ければ空。実行体の所在の上書き）
  $script:IterArg      … -Iter の値（整数。周の出力先 iter-<n> の番号）
  $script:RecheckMode  … -Recheck の真偽（measure-ab／compare が iter-<n>\ab-recheck を使う。既定の偽は measure 側が置く）
================================================================================
#>

Set-StrictMode -Version 3.0

# 表示・時刻・子の起こし方・目標定義の読み・検体の在り処（道具どうしの共通部品）
. (Join-Path $PSScriptRoot 'perf-tool-base.ps1')

# =============================================================================
# 較正値・調整値（perf-loop.ps1 の一覧と対応。変更はここだけ）
# =============================================================================

#: RESULT 行の冠。読む側（perf-loop-iteration スキル・台帳）はこの字面に依存する。
$PERF_LOOP_RESULT_PREFIX = 'PERF-LOOP RESULT'

#: 出力先の既定の根。%LOCALAPPDATA% が無い環境では TEMP へ落ちる。
$PERF_LOOP_OUTROOT_SUBDIR = 'areka-diag\perf-loop'

#: 周（iteration）の出力先に置く小部屋の語彙（design C5 の配置そのもの）。
$PERF_LOOP_ITER_LEAVES = @('rank', 'A1', 'B1', 'A2', 'B2', 'bin-A', 'bin-B', 'followup')

#: 値が無いことを表す字面（台帳・RESULT 行と同じ・所在は perf-tool-base）。
$PERF_LOOP_EMPTY = $PERF_TOOL_EMPTY

#: 終了コード（入口・測る側・実行体の用意・出力先の扱いが共に使う）
$EXIT_OK             = 0
$EXIT_RUN_FAILED     = 1
$EXIT_NOT_QUIET      = 2
$EXIT_BAD_ARGS       = 3
$EXIT_MEASURE_FAILED = 4
$EXIT_UNAVAILABLE    = 5
$EXIT_COMPANION      = 6

#: 計測するビルドの種類（-Build の語彙）
$BUILD_KINDS = @('dev', 'release')

#: リポジトリの根（tools/perf の 2 つ上）
$repoRoot = $PERF_TOOL_REPO_ROOT

# =============================================================================
# 終了
# =============================================================================

# 終了する唯一の口。標準出力の末尾へ必ず RESULT 行を出してから exit する。
# どの経路（正常・引数不正・計測失敗・能力不足）もここを通ること。
function Exit-WithResult {
    param(
        [Parameter(Mandatory = $true)][int]$Code,
        [string]$Sub,
        [string]$Dir
    )
    if (-not $Sub) { $Sub = if ($script:CurrentSub) { $script:CurrentSub } else { $PERF_LOOP_EMPTY } }
    if (-not $Dir) { $Dir = if ($script:CurrentDir) { $script:CurrentDir } else { $PERF_LOOP_EMPTY } }
    Write-Info "$PERF_LOOP_RESULT_PREFIX $Sub code=$Code dir=$Dir"
    exit $Code
}

# 失敗して終了する。理由を必ず表示する（黙って失敗しない＝要件 2.11）。
function Stop-Run {
    param(
        [Parameter(Mandatory = $true)][int]$Code,
        [Parameter(Mandatory = $true)][string]$Message,
        [string]$Sub,
        [string]$Dir
    )
    Write-Problem "[perf-loop] FAILED: $Message"
    Exit-WithResult -Code $Code -Sub $Sub -Dir $Dir
}

# 想定外の失敗（入口の頭の trap から呼ぶ）。理由を 1 行出し、4（計測失敗の枠＝道具の不具合）で終える。
function Exit-OnUnexpectedError {
    param([Parameter(Mandatory = $true)][System.Management.Automation.ErrorRecord]$ErrorRecord)
    Stop-Run -Code $EXIT_MEASURE_FAILED -Message (Format-UnexpectedError -ErrorRecord $ErrorRecord -Label 'unexpected failure (tool bug)')
}

# =============================================================================
# 目標定義の引き口（節・鍵の読みそのものは perf-tool-base.ps1）
# =============================================================================

# 目標定義ファイルの所在。-GoalFile が最優先、無ければ goals/<Goal>.toml。
function Resolve-GoalFile {
    param([string]$Goal, [string]$GoalFile, [Parameter(Mandatory = $true)][string]$ScriptRoot)
    if ($GoalFile) { return $GoalFile }
    return (Join-Path $ScriptRoot (Join-Path 'goals' "$Goal.toml"))
}

# 目標定義を読み、道具が要る値だけを取り出す。
# 返す: Path・Name・SpecDir・LedgerPath・ResultsDir・JudgeScriptPath・JudgeVersion・CheckinMinutes・Toml
function Get-GoalConfig {
    param(
        [Parameter(Mandatory = $true)][string]$GoalFilePath,
        [Parameter(Mandatory = $true)][string]$RepoRoot
    )
    $text = Get-Content -LiteralPath $GoalFilePath -Raw -Encoding utf8
    $toml = Read-TomlSections -Text $text

    $name        = Get-TomlString -Toml $toml -Section 'goal' -Key 'name'
    $specDir     = Get-TomlString -Toml $toml -Section 'goal' -Key 'spec_dir'
    $ledgerRel   = Get-TomlString -Toml $toml -Section 'goal' -Key 'ledger'
    $resultsDir  = Get-TomlString -Toml $toml -Section 'goal' -Key 'results_dir'
    $judgeScript = Get-TomlString -Toml $toml -Section 'goal' -Key 'judge_script'
    $judgeVer    = Get-TomlString -Toml $toml -Section 'goal' -Key 'judge_version'
    $checkin     = Get-TomlInt    -Toml $toml -Section 'goal_runtime' -Key 'checkin_minutes'
    # 書いた値を黙って既定へ落とさない（読めなければ 3・Get-MeasureTomlInt と同じ決まり）
    if ($null -eq $checkin -and $null -ne ($rawCheckin = Get-TomlRaw -Toml $toml -Section 'goal_runtime' -Key 'checkin_minutes')) {
        Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [goal_runtime] checkin_minutes cannot be read as an integer: $rawCheckin"
    }
    # 走行の後の静かさの確かめの回数・待ち秒数も、ビルドと走行の前に確かめる（-DryRun でも。後の Invoke-MeasureQuietAfter の確かめも残す）
    foreach ($quietKey in 'retry_max', 'retry_wait_sec') {
        $rawQuiet = Get-TomlRaw -Toml $toml -Section 'quiet' -Key $quietKey
        $quiet = Get-TomlInt -Toml $toml -Section 'quiet' -Key $quietKey
        if ($null -ne $rawQuiet -and ($null -eq $quiet -or $quiet -lt 0)) {
            Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [quiet] $quietKey must be an integer 0 or more: $rawQuiet"
        }
    }

    $ledgerPath = $null
    if ($specDir -and $ledgerRel) {
        $ledgerPath = [System.IO.Path]::GetFullPath((Join-Path (Join-Path $RepoRoot $specDir) $ledgerRel))
    }
    $judgePath = $null
    if ($judgeScript) {
        $judgePath = [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $judgeScript))
    }

    return [pscustomobject]@{
        Path            = $GoalFilePath
        Name            = $name
        SpecDir         = $specDir
        LedgerPath      = $ledgerPath
        ResultsDir      = $resultsDir
        JudgeScriptPath = $judgePath
        JudgeVersion    = $judgeVer
        CheckinMinutes  = $checkin
        Toml            = $toml
    }
}

# =============================================================================
# 目標定義の読み（節・鍵が無ければ既定値。目標定義が唯一の所在＝要件 1.1）
# =============================================================================
# 読む対象は $script:GoalConfig.Toml（入口の perf-loop.ps1 が Get-GoalConfig で入れる）。
# 計測サブコマンド（perf-loop.measure.ps1）から呼ばれるが、置き場はここ（行数上限）。
function Get-MeasureToml {
    param([Parameter(Mandatory = $true)][string]$Section, [Parameter(Mandatory = $true)][string]$Key, [string]$Default)
    if (-not $script:GoalConfig) { return $Default }
    $value = Get-TomlString -Toml $script:GoalConfig.Toml -Section $Section -Key $Key
    if ($null -eq $value -or [string]::IsNullOrWhiteSpace($value)) { return $Default }
    return $value
}

# 鍵が無ければ既定値。鍵は在るのに整数で読めなければ 3 で止める（書いた値を黙って既定へ落とさない）
function Get-MeasureTomlInt {
    param([Parameter(Mandatory = $true)][string]$Section, [Parameter(Mandatory = $true)][string]$Key, [int]$Default)
    if (-not $script:GoalConfig) { return $Default }
    $value = Get-TomlInt -Toml $script:GoalConfig.Toml -Section $Section -Key $Key
    if ($null -ne $value) { return $value }
    $raw = Get-TomlRaw -Toml $script:GoalConfig.Toml -Section $Section -Key $Key
    if ($null -ne $raw) { Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [$Section] $Key cannot be read as an integer: $raw" }
    return $Default
}

# 1 行の配列（["A", "B", "A", "B"]）を文字列の配列へ。鍵が無ければ既定値
# （目標定義ファイルは配列を 1 行に保つ決まり＝tasks.md Implementation Notes (5.1)）。
# 鍵は在るのに 1 行の配列として読めない・空の配列なら 3 で止める（どの呼び手も空の集合では回せない）。
function Get-MeasureTomlArray {
    param([Parameter(Mandatory = $true)][string]$Section, [Parameter(Mandatory = $true)][string]$Key, [string[]]$Default)
    if (-not $script:GoalConfig) { return $Default }
    $raw = Get-TomlRaw -Toml $script:GoalConfig.Toml -Section $Section -Key $Key
    if ($null -eq $raw) { return $Default }
    $items = Get-TomlStringArray -Toml $script:GoalConfig.Toml -Section $Section -Key $Key
    if ($null -eq $items -or $items.Count -eq 0) {
        Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [$Section] $Key must be a non-empty one-line array of strings: $raw"
    }
    return $items
}

# =============================================================================
# 目標定義の任意の鍵（どれも無ければ今の振る舞い）と、その鍵が呼ぶ集計
# =============================================================================

#: measure-ab -Recheck の出力先（iter-<n>\ab-recheck\{A1,B1,A2,B2}）
$PERF_LOOP_RECHECK_LEAF = 'ab-recheck'

#: [target] final_criteria の語 -> judge-perf.py の総合判定（[7]）の行の頭の印（字句を ASCII に保つため `u{} で書く）
$PERF_LOOP_CRITERIA_TAGS = @{ '1' = "`u{2474}"; '2' = "`u{2475}"; '3' = "`u{2476}"; '4a' = "`u{2477}a"; '4b' = "`u{2477}b" }

#: 総合判定の行の語（合格・不合格）。ほか（判定不能・適用外）は判定が付かない
$PERF_LOOP_CRITERIA_WORDS = @{ "`u{5408}`u{683C}" = 'PASS'; "`u{4E0D}`u{5408}`u{683C}" = 'FAIL' }

# BASELINE と FINAL の走行の出力先。[levels] verdict_runs が無いか 1 なら渡された出力先そのもの、n なら <出力先>-1 … -n
function Get-MeasureVerdictRunDirs {
    param([Parameter(Mandatory = $true)][string]$Dir)
    $runs = Get-MeasureTomlInt -Section 'levels' -Key 'verdict_runs' -Default 1
    if ($runs -lt 1) { Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [levels] verdict_runs must be 1 or more (got: $runs)" }
    if ($runs -eq 1) { return @($Dir) }
    return @(1..$runs | ForEach-Object { "$Dir-$_" })
}

# [companions] を invoke-perf-run.ps1 の引数へ（無ければ空＝相手を採らない）
function Get-MeasureCompanionArgs {
    if (-not $script:GoalConfig) { return @() }
    $names = @(Get-MeasureTomlArray -Section 'companions' -Key 'names' -Default @())
    if ($names.Count -eq 0) { return @() }
    $arguments = @('-Companions', ($names -join ','))
    $ghost = Get-MeasureToml -Section 'companions' -Key 'ghost'
    if ($ghost) { $arguments += @('-CompanionGhost', $ghost) }
    return $arguments
}

# [target] final_criteria（無ければ空＝judge-perf.py の総合の語で決める）
function Get-MeasureFinalCriteria {
    if (-not $script:GoalConfig) { return @() }
    $criteria = @(Get-MeasureTomlArray -Section 'target' -Key 'final_criteria' -Default @())
    foreach ($c in $criteria) {
        if (-not $PERF_LOOP_CRITERIA_TAGS.ContainsKey($c)) {
            Stop-Run -Code $EXIT_BAD_ARGS -Message "goal [target] final_criteria has an unknown criterion: '$c' (allowed: 1, 2, 3, 4a, 4b)"
        }
    }
    return $criteria
}

# judge-perf.py --mode verdict の総合判定（[7]）の行から、選んだ判定式の語を決める（純関数）。
# 全部合格なら PASS、1 つでも不合格なら FAIL、ほか（判定不能・適用外・行が無い）は $null（判定が付かない）
function Get-MeasureCriteriaVerdict {
    param([string[]]$Lines = @(), [Parameter(Mandatory = $true)][string[]]$Criteria)
    $words = @{}
    $inSummary = $false
    foreach ($line in $Lines) {
        if ($line -match '^\[\d+\]') { $inSummary = ($line -match '^\[7\]'); continue }
        if ($inSummary -and $line -match '^\s+(\S+) .*: (\S+)\s*$') { $words[$Matches[1]] = $Matches[2] }
    }
    $got = @($Criteria | ForEach-Object { $PERF_LOOP_CRITERIA_WORDS[[string]$words[$PERF_LOOP_CRITERIA_TAGS[$_]]] })
    if ($got -contains 'FAIL') { return 'FAIL' }
    if (@($got | Where-Object { $_ -ne 'PASS' }).Count -gt 0) { return $null }
    return 'PASS'
}

# idle-breakdown.py を 1 度呼ぶ。失敗は警告の 1 行で続ける（順位表と採否は止めない）。戻り: 成功したか
function Invoke-MeasureBreakdown {
    param([Parameter(Mandatory = $true)][string[]]$Arguments)
    $result = Invoke-PythonChild -Python (Get-MeasurePython) -Arguments (@((Join-Path $PSScriptRoot 'idle-breakdown.py')) + $Arguments) -Quiet
    if ($result.Code -eq 0) {
        Write-Info "[perf-loop] $($result.LastLine)"
        return $true
    }
    Write-Problem "[perf-loop] warning: idle-breakdown.py $($Arguments[0]) failed (exit code $($result.Code)), continuing: $($result.LastLine)"
    return $false
}

# 交互の 4 本の内訳（run）と区分ごとの差（compare -> <IterDir>\breakdown-compare.txt）。失敗は警告の 1 行だけで続ける
function Invoke-MeasureBreakdownCompare {
    param([Parameter(Mandatory = $true)][string]$IterDir)
    $dirs = @('A1', 'A2', 'B1', 'B2' | ForEach-Object { Join-Path $IterDir $_ })
    foreach ($d in $dirs) { if (-not (Invoke-MeasureBreakdown -Arguments @('run', $d))) { return } }
    $null = Invoke-MeasureBreakdown -Arguments @('compare', '--a', $dirs[0], $dirs[1], '--b', $dirs[2], $dirs[3], '--out', $IterDir)
}

# 最も新しい baseline-<date> のうち、<build>-1 … -<Count> が全部判定まで済んだもの（無ければ $null）
function Find-MeasureBaselineDirs {
    param([Parameter(Mandatory = $true)][string]$Build, [Parameter(Mandatory = $true)][int]$Count)
    $goalDir = Get-LoopDir -Kind 'goal'
    if (-not (Test-Path -LiteralPath $goalDir -PathType Container)) { return $null }
    $candidates = @(Get-ChildItem -LiteralPath $goalDir -Directory | Where-Object { $_.Name -match '^baseline-\d{8}$' } | Sort-Object Name -Descending)
    foreach ($candidate in $candidates) {
        $dirs = @(1..$Count | ForEach-Object { Join-Path $candidate.FullName "$Build-$_" })
        $missing = @($dirs | Where-Object { -not (Test-Path -LiteralPath (Join-Path $_ $MEASURE_FILE_VERDICT) -PathType Leaf) })
        if ($missing.Count -eq 0) { return $dirs }
    }
    return $null
}

# FINAL の ⑴〜⑶ を BASELINE の走行と比べる。A＝BASELINE・B＝FINAL で perf-compare.py の副指標の規則を使う
# （床を持つ副指標の幅は |A1-A2|＝BASELINE の 2 本のぶれ）。主指標の採否の語は使わない。戻り: 悪化した副指標の名前
function Invoke-MeasureVsBaseline {
    param([Parameter(Mandatory = $true)][string[]]$FinalDirs, [Parameter(Mandatory = $true)][string]$Build, [Parameter(Mandatory = $true)][string]$OutDir)
    $baseDirs = Find-MeasureBaselineDirs -Build $Build -Count $FinalDirs.Count
    if (-not $baseDirs) {
        Stop-Run -Code $EXIT_BAD_ARGS -Message ("no BASELINE runs judged as $Build-1 .. $Build-$($FinalDirs.Count) in " +
            "$(Get-LoopDir -Kind 'goal')\baseline-<date> to compare (1)-(3) with (run measure-baseline first)")
    }
    $arguments = @((Join-Path $PSScriptRoot 'perf-compare.py'), '--a') + $baseDirs + @('--b') + $FinalDirs +
        @('--build', $Build, '--repo-root', $repoRoot, '--out-dir', $OutDir) + (Get-MeasureGoalArgsPython)
    $result = Invoke-PythonChild -Python (Get-MeasurePython) -Arguments $arguments -Quiet
    if ($result.Code -ne 0) {
        Stop-Run -Code (Convert-MeasureChildExit -Code $result.Code) -Dir $OutDir `
            -Message "could not compare (1)-(3) with BASELINE (perf-compare.py exit code $($result.Code)): $($result.LastLine)"
    }
    $json = Get-Content -LiteralPath (Join-Path $OutDir 'compare.json') -Raw -Encoding utf8 | ConvertFrom-Json
    Write-Info "[perf-loop] (1)-(3) vs BASELINE $($baseDirs -join ' '): $OutDir\$MEASURE_FILE_COMPARE"
    return @($json.worse_secondaries)
}

# judge-perf.py の SCRIPT_VERSION の先頭語（例 "0.4.0"）を、スクリプトを起動せずに読む。
# 判定スクリプトは複数行の括弧つき文字列で版を持つ（judge-perf.py の SCRIPT_VERSION の定義）ため、
# 最初の引用符の中の最初の空白までを版と見る。読めなければ $null（呼び手が計測失敗にする）。
function Get-JudgeScriptVersion {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    $text = Get-Content -LiteralPath $Path -Raw -Encoding utf8
    $match = [regex]::Match($text, '(?m)^SCRIPT_VERSION\s*=\s*\(?\s*"([^"\s]+)')
    if ($match.Success) { return $match.Groups[1].Value }
    return $null
}

# =============================================================================
# ⒟ 出力先の配置（design C5 の配置の唯一の所在）
# =============================================================================

# 出力先の根。-OutRoot が最優先、次に目標定義の [goal] out_root（リポジトリの根からの相対）、
# 無ければ %LOCALAPPDATA%\areka-diag\perf-loop。
function Resolve-OutRoot {
    param([string]$OutRoot, [string]$GoalOutRoot)
    if ($OutRoot) { return [System.IO.Path]::GetFullPath($OutRoot).TrimEnd('\') }
    if ($GoalOutRoot) { return [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($repoRoot, $GoalOutRoot)).TrimEnd('\') }
    $base = $env:LOCALAPPDATA
    if (-not $base) { $base = $env:TEMP }
    if (-not $base) { return $null }
    return [System.IO.Path]::GetFullPath((Join-Path $base $PERF_LOOP_OUTROOT_SUBDIR)).TrimEnd('\')
}

# 出力先の 1 か所を組む（作りはしない）。
#   -Kind goal      … <root>\<goal>                      （preflight.txt の置き場）
#   -Kind baseline  … <root>\<goal>\baseline-<date>       （1 周目の 25 分 × 2 本）
#   -Kind iter      … <root>\<goal>\iter-<n>              （周の作業場）
#   -Kind final     … <root>\<goal>\final-<date>          （最終判定）
# -Leaf を付けると小部屋（rank／A1／B1／A2／B2／bin-A／bin-B／followup）まで下る。
# 小部屋は -Kind iter のときだけ語彙を検査する（打ち間違いを黙って通さない）。
function Get-LoopDir {
    param(
        [Parameter(Mandatory = $true)][ValidateSet('goal', 'baseline', 'iter', 'final')][string]$Kind,
        [int]$Iter = 0,
        [string]$Date,
        [string]$Leaf,
        [string]$OutRoot,
        [string]$Goal
    )
    $root = if ($OutRoot) { $OutRoot } else { $script:OutRootPath }
    $goalName = if ($Goal) { $Goal } else { $script:GoalName }
    if (-not $root) { throw 'output root is not set (call Resolve-OutRoot first).' }
    if (-not $goalName) { throw 'goal name is not set.' }

    $path = Join-Path $root $goalName
    switch ($Kind) {
        'goal' { }
        'iter' {
            if ($Iter -lt 1) { throw "-Iter must be 1 or more (got: $Iter)." }
            $path = Join-Path $path "iter-$Iter"
        }
        'baseline' {
            $stamp = if ($Date) { $Date } else { Get-LoopDateStamp }
            $path = Join-Path $path "baseline-$stamp"
        }
        'final' {
            $stamp = if ($Date) { $Date } else { Get-LoopDateStamp }
            $path = Join-Path $path "final-$stamp"
        }
    }
    if ($Leaf) {
        if ($Kind -eq 'iter' -and $PERF_LOOP_ITER_LEAVES -notcontains $Leaf) {
            throw "iteration subfolder name is not in the vocabulary: '$Leaf' (allowed: $($PERF_LOOP_ITER_LEAVES -join ', '))"
        }
        $path = Join-Path $path $Leaf
    }
    return $path
}

# 出力先の名前に使う日付（既定は最初に聞かれた時のローカル時刻・yyyyMMdd）。1 回の呼び出しの中では
# 一度決めたら変えない（日付をまたぐ final の走行フォルダと結果の写し先が別の日付にならない）。
# 入口の -Date（$script:DateStamp）で上書きできるのは、同じ日付の出力先を後から作り直す／試験で決定論にするため。
# 決めた今日は $script:LoopDateToday に置く（$script:DateStamp は「-Date が渡された」の印でもあるので書き替えない）。
$script:LoopDateToday = $null
function Get-LoopDateStamp {
    if ($script:DateStamp) { return $script:DateStamp }
    if (-not $script:LoopDateToday) { $script:LoopDateToday = (Get-Date).ToString('yyyyMMdd', [Globalization.CultureInfo]::InvariantCulture) }
    return $script:LoopDateToday
}

# 走行の出力先を決める唯一の口。-RunDir が与えられていればそれを使い（既定の配置の外へ
# 出したいとき・既にある走行を読み直すとき）、無ければ Get-LoopDir の配置に従う。
# 計測サブコマンドは自分で Join-Path せず、必ずこれを通すこと。
function Resolve-RunDir {
    param(
        [string]$RunDir,
        [Parameter(Mandatory = $true)][ValidateSet('goal', 'baseline', 'iter', 'final')][string]$Kind,
        [int]$Iter = 0,
        [string]$Date,
        [string]$Leaf
    )
    if ($RunDir) { return (Resolve-LoopPath $RunDir).TrimEnd('\') }
    return (Get-LoopDir -Kind $Kind -Iter $Iter -Date $Date -Leaf $Leaf)
}

# パスの引数を PowerShell の今の場所（プロセスの今の場所ではない）につないで絶対にする。空なら空を返す。
# 入口（perf-loop.ps1）がパスの引数ごとに一度だけ呼ぶ（27＝解き方を 1 通りにする）。
function Resolve-LoopPath {
    param([string]$Path)
    if (-not $Path) { return $Path }
    return $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
}

# 出力先を作る（既にあれば何もしない）。
function New-LoopDir {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        New-Item -ItemType Directory -Force -Path $Path | Out-Null
    }
    return [System.IO.Path]::GetFullPath($Path).TrimEnd('\')
}

# 冪等（-Resume）の判定。同じ出力先に成果物が既にあり、-Resume が付いていれば
# 「作り直さず再利用する」と答える。-Resume が無ければ常に $false（採り直す）。
# 何を成果物と見るかは呼び手が渡す（各サブコマンドが自分の完了印を渡す）。
function Test-ResumeArtifact {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [switch]$Resume
    )
    if (-not $Resume) { return $false }
    if (-not (Test-Path -LiteralPath $Path)) { return $false }
    Write-Info "[perf-loop] -Resume: reusing existing output: $Path"
    return $true
}

# =============================================================================
# 環境の見立て（preflight が読む）
# =============================================================================

# invoke-cpu-sample.ps1 -Probe の 1 行を読む（昇格・xperf の在り処・段③の可否の出どころはここだけ）:
#   available=<真偽> reason=<語> elevated=<真偽> xperf_path=<パス|->（在り処は行の最後で空白や括弧を含み得る）
# 戻り: Available・Reason・Elevated・XperfPath（無ければ $null）・Code・Lines。読めなければ reason=probe_failed。
function Get-SamplingProbe {
    $path = Join-Path $PSScriptRoot 'invoke-cpu-sample.ps1'
    $result = Invoke-PwshChild -ScriptPath $path -Arguments @('-Probe') -Quiet
    $probe = [pscustomobject]@{ Available = $false; Reason = 'probe_failed'; Elevated = $false; XperfPath = $null; Code = $result.Code; Lines = $result.Lines }
    # -Probe は必ず 0 で返る約束。非ゼロは道具自身の異常
    $read = $false
    if ($result.Code -eq 0) {
        foreach ($line in $result.Lines) {
            if ($line -match '^available=(true|false) reason=(\S+) elevated=(true|false) xperf_path=(.+)$') {
                $probe.Available = ($Matches[1] -eq 'true')
                $probe.Reason    = $Matches[2]
                $probe.Elevated  = ($Matches[3] -eq 'true')
                $probe.XperfPath = if ($Matches[4] -eq '-') { $null } else { $Matches[4] }
                $read = $true
            }
        }
    }
    # 昇格と xperf の値もこの 1 行が唯一の出どころなので、読めなかった訳を黙って落とさない
    if (-not $read) { Write-Problem "[perf-loop] warning: invoke-cpu-sample.ps1 -Probe failed (exit code $($result.Code)): $($result.LastLine) - elevated and xperf are reported as false." }
    return $probe
}

# python の版を「3.13.15」の形で得る（読めなければ $null）。
function Get-PythonVersionText {
    param([pscustomobject]$Python)
    if (-not $Python) { return $null }
    $result = Invoke-Child -Exe $Python.Exe -Arguments (@($Python.Prefix) + @('-c', 'import sys;print("%d.%d.%d" % sys.version_info[:3])')) -Quiet
    # 標準出力の最後の行だけ（python の警告は標準エラーに出るので混ぜない）
    $out = @($result.Out | Where-Object { $_ })
    if ($result.Code -ne 0 -or $out.Count -eq 0) { return $null }
    $last = $out[-1].Trim()
    if ($last -match '^\d+\.\d+') { return $last }
    return $null
}

# python の版の判断（純関数）。preflight と selftest の両方が使う。Note は見つからない／読めない／「python <版> (need <Min> or later)」。
function Get-PythonVerdict {
    param([bool]$Found, [string]$VersionText, [Parameter(Mandatory = $true)][Version]$Min)
    if (-not $Found) { return [pscustomobject]@{ Ok = $false; Note = 'python not found' } }
    if (-not $VersionText) { return [pscustomobject]@{ Ok = $false; Note = 'cannot read the python version' } }
    return [pscustomobject]@{ Ok = ([Version]$VersionText -ge $Min); Note = "python $VersionText (need $Min or later)" }
}

# preflight の合否（純関数）。順に見て最初に落ちたものを理由にする:
# 判定スクリプトの版 → python の版 → 自分の検査 → goal-check。どれか落ちれば 4（計測失敗）。
# goal-check の 'skipped'（台帳がまだ無い）は落ちたことにしない。
function Get-PreflightCode {
    param(
        [bool]$JudgeMatch, [string]$JudgeNote,
        [bool]$PythonOk, [string]$PythonNote,
        [bool]$SelftestOk, [int]$SelftestNgCount,
        [string]$GoalCheck, [string]$GoalCheckNote
    )
    $reason = if (-not $JudgeMatch) { "judge script version differs from the goal definition ($JudgeNote)" }
    elseif (-not $PythonOk)         { "python check failed: $PythonNote" }
    elseif (-not $SelftestOk)       { "tool selftest has $SelftestNgCount red" }
    elseif ($GoalCheck -eq 'ng')    { "ledger vs goal definition check (goal-check) failed: $GoalCheckNote" }
    else                            { '' }
    $code = if ($reason) { $EXIT_MEASURE_FAILED } else { $EXIT_OK }
    return [pscustomobject]@{ Code = $code; Reason = $reason }
}

# goal-text の字数の突き合わせ（純関数）。写しの頭書（「本文は 1,012 字」）に字数が無いときだけ飛ばす（Ok）。
# 頭書に在るのに goal-text の報告（標準エラーの「1012 文字」）から読めないときと、数が違うときは赤。
# 突き合わせる日本語（「本文は」「字」「文字」）は字句を ASCII に保つため `u{} で書く（字は同じ）。
function Test-GoalTextCharCount {
    param([string]$ErrText, [string]$MdText)
    if ($MdText -notmatch "`u{672C}`u{6587}`u{306F}\s*([\d,]+)\s*`u{5B57}") {
        return [pscustomobject]@{ Ok = $true; Note = 'no char count in the copy header (count check skipped)' }
    }
    $declared = [int](($Matches[1]) -replace ',', '')
    if ($ErrText -notmatch "(\d+)\s*`u{6587}`u{5B57}") {
        return [pscustomobject]@{ Ok = $false; Note = "cannot read the char count from the goal-text report (the copy header says $declared chars)" }
    }
    $reported = [int]$Matches[1]
    if ($reported -ne $declared) {
        return [pscustomobject]@{ Ok = $false; Note = "the copy header says $declared chars but goal-text reports $reported (fix only the number in the header)" }
    }
    return [pscustomobject]@{ Ok = $true; Note = "$reported chars, also matches the copy header" }
}

# 真偽を字面へ（capabilities 行・preflight.txt の値）。
function Format-LoopBool {
    param([bool]$Value)
    if ($Value) { return 'true' }
    return 'false'
}

# 値が無いときは '-'（台帳・RESULT 行と同じ字面）。
function Format-LoopValue {
    param($Value)
    if ($null -eq $Value) { return $PERF_LOOP_EMPTY }
    $text = [string]$Value
    if ($text.Trim() -eq '') { return $PERF_LOOP_EMPTY }
    return $text
}
