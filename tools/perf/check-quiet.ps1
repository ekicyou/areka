#Requires -Version 7.0
<#
================================================================================
check-quiet.ps1 — 測定マシンが静かであることの自動確認
  spec: areka-P0-draw-load-parity（要件 1.5 / 2.8・design「計測の道具（tools/perf/）
        → C6 check-quiet.ps1」）

何をするか:
  1. マシン全体の CPU（`\Processor(_Total)\% Processor Time`）を指定秒数・1 秒刻みで採り、
     平均と最大を出す
  2. 既知の重いプロセス名（ビルド・テスト・別の areka）が**実際に働いていないか**を調べる
     （測定対象の areka は -TargetPid で除外する。自分自身の PID も常に除外する）
  3. 平均が閾値以下 かつ 該当プロセス 0 件 のときだけ「静か」と判定する
  4. 判定と根拠を quiet-<Stage>.txt へ残し、同じ内容を標準出力にも出す

重いプロセスの見方は 2 通りある（2026-08-23 の是正）:
  * HeavyProcessNames … **負荷で見る**。名前が当たっても、上の採取窓の間に実際に CPU を
    使っていなければ該当としない。使った量は
      Δ(TotalProcessorTime) ÷（窓の秒数 × 論理 CPU 数）× 100
    ＝マシン全体 CPU（\Processor(_Total)）と同じ土俵の％で測り、
    HeavyProcessCpuMinPct 以上のときだけ「働いている」と読む。
    遊休の rust-analyzer（開発者の VS Code が常に起動している）や、待っているだけの
    python が「名前が在る」だけで採取をやり直させていたのを止めるため（要件 1.5＝
    開発者の手作業を前提条件にしない・要件 2.8＝閾値を超えていれば採り直す）。
  * HeavyProcessPresence … **在るだけで**該当。既定は areka——別の areka が起きていると
    負荷が軽くても GPU と合成器を分け合うので、測定条件そのものが変わる。
    Claude Desktop が MSIX 版の中継（areka.exe --mcp-bridge）を起こしていると、その名前も
    areka なので「静かでない」になる。使う前に Claude Desktop を終わらせること。
  CPU 時間を読めなかったプロセス（別の利用者・保護されたプロセス）は「遊休だと言えない」
  ので安全側に倒して該当とし、heavy_process_busy に n/a と書いて理由を見せる。

これは README.md §2 の「人が目で確かめる静寂確認」を機械の確認へ置き換えるものである
（要件 2.8＝人に確認を求めない）。**再試行は行わない**——静かでなければ 2 で終わるだけで、
retry_max 回まで待って確かめ直すのは呼び出し側（invoke-perf-run.ps1 の -AutoQuiet ／
perf-loop.ps1）の仕事である（design C6）。

判定に人の目は入らない。閾値は目標定義ファイル（-Goal / -GoalFile）か引数で与える。

--------------------------------------------------------------------------------
較正値・調整値の一覧（変更する場合はここだけを書き換える）
--------------------------------------------------------------------------------
  SCRIPT_VERSION                  本スクリプトの版（出力ファイルの先頭行へ記録される）
  DEFAULT_MACHINE_CPU_MAX_PCT     既定の閾値（マシン全体 CPU の平均・％）。
                                  目標定義 TOML の [quiet] machine_cpu_max_pct と同じ値
  DEFAULT_SAMPLE_SEC              既定の採取秒数（1 秒刻み）＝ [quiet] sample_sec と同じ値
  DEFAULT_HEAVY_PROCESS_NAMES     既定の「重いプロセス名」＝ [quiet] heavy_process_names と同じ
                                  （負荷で見る一覧）
  DEFAULT_HEAVY_PROCESS_CPU_MIN_PCT 上の一覧を「働いている」と読む下限（％）
                                  ＝ [quiet] heavy_process_cpu_min_pct と同じ値
  DEFAULT_HEAVY_PROCESS_PRESENCE  在るだけで該当とする名前＝ [quiet] heavy_process_presence と同じ
  COUNTER_PATH_MACHINE_CPU        マシン全体 CPU のカウンタ名（英語版 Windows の名称。
                                  名前が翻訳された環境では取得に失敗し 4 で終わる＝README §8）
  WARMUP_SAMPLE_COUNT = 1         捨てる先頭サンプル数。このカウンタの 1 本目は前回採取からの
                                  差分が無く 0 や無意味な値になるため、SampleSec+1 本採って
                                  先頭を捨て、本数ちょうどの実サンプルで平均と最大を出す

終了コード:
  0 … 静か（quiet-<Stage>.txt を残す）
  2 … 静かでない（quiet-<Stage>.txt を残す。CPU 超過 ／ 重いプロセス ／ その両方）
  3 … 引数・前提の不正（Stage/OutDir 欠落・目標定義ファイルが無い・値が不正）
  4 … 計測失敗（性能カウンタが読めない）。分かる範囲を書いた quiet-<Stage>.txt を残す。
      想定外の失敗（trap）も 4 で、そのときは quiet-<Stage>.txt を書かない（訳は最後の行）
  ※ -SelfTest のときだけ 0（道具は健全）／1（道具が壊れている）を返す

使い方:
  pwsh -File tools/perf/check-quiet.ps1 -Stage before -OutDir C:\出力先 -Goal draw-load-parity
  pwsh -File tools/perf/check-quiet.ps1 -Stage after  -OutDir C:\出力先 `
      -MachineCpuMaxPct 10.0 -SampleSec 20 -HeavyProcessNames cargo,rustc -TargetPid 1234
  pwsh -File tools/perf/check-quiet.ps1 -SelfTest
================================================================================
#>

[CmdletBinding()]
param(
    # 段階名。出力ファイル名 quiet-<Stage>.txt に使う（例 before / after）
    [string]$Stage,
    # 出力先ディレクトリ（無ければ作る）
    [string]$OutDir,
    # 目標定義の名前。tools/perf/goals/<Goal>.toml の [quiet] を読む
    [string]$Goal,
    # 目標定義ファイルを直接指定する（-Goal の代わり。試験・別所在用）
    [string]$GoalFile,
    # 閾値（マシン全体 CPU の平均・％）。TOML より優先する
    [double]$MachineCpuMaxPct,
    # 採取秒数（1 秒刻み）。TOML より優先する
    [int]$SampleSec,
    # 重いプロセス名の一覧（負荷で見る）。TOML より優先する
    [string[]]$HeavyProcessNames,
    # 上の一覧を「働いている」と読む下限（％）。TOML より優先する
    [double]$HeavyProcessCpuMinPct,
    # 在るだけで該当とする名前の一覧。TOML より優先する
    [string[]]$HeavyProcessPresence,
    # 測定対象 areka の PID。重いプロセスの一覧から除外する
    [int]$TargetPid,
    # 道具そのものの点検（文面の決定論・書式・判定・TOML 解釈）
    [switch]$SelfTest
)

# shortcut: 型の付いた引数の読めない値（-SampleSec abc）は PowerShell の束ねの段で RESULT 行の無い 1 になる
# （script の中から捕まえる口が無い）。呼び手（ランナー・perf-loop）がそうした値を渡すようになったら字で受けて自分で確かめる
# 想定外の失敗は理由の 1 行と RESULT 行で 4（計測失敗）。-SelfTest のときは 1（自分の検査が赤）
trap {
    # 共通部品より前の失敗（読み込めない）でも元の原因と RESULT 行を出す（決まった終了コードは字で持つ）
    if (-not (Get-Variable -Name 'VERDICT_FAILED' -Scope Script -ErrorAction Ignore)) {
        [Console]::Error.WriteLine("[check-quiet] failed: unexpected failure before the shared helpers loaded: $($_.Exception.Message -replace '\s*\r?\n\s*', ' ')")
        if ($SelfTest) { [Console]::Out.WriteLine('CHECK-QUIET RESULT stage=selftest verdict=SELFTEST_NG code=1 file=-'); exit 1 }
        [Console]::Out.WriteLine("CHECK-QUIET RESULT stage=$(if ($Stage) { $Stage } else { '-' }) verdict=MEASURE_FAILED code=4 file=-")
        exit 4
    }
    Write-Problem "[check-quiet] failed: $(Format-UnexpectedError -ErrorRecord $_)"
    if ($SelfTest) {
        Write-Info "CHECK-QUIET RESULT stage=selftest verdict=SELFTEST_NG code=$EXIT_SELFTEST_NG file=-"
        exit $EXIT_SELFTEST_NG
    }
    Write-Info "CHECK-QUIET RESULT stage=$(if ($Stage) { $Stage } else { '-' }) verdict=$VERDICT_FAILED code=$EXIT_MEASURE file=-"
    exit $EXIT_MEASURE
}

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# 表示・時刻・目標定義の読みは共通部品から（写しを持たない）
. (Join-Path $PSScriptRoot 'perf-tool-base.ps1')

# =============================================================================
# 較正値・調整値（上部の一覧と対応。変更はここだけ）
# =============================================================================
$SCRIPT_VERSION              = '1.1.0'
$DEFAULT_MACHINE_CPU_MAX_PCT = 10.0
$DEFAULT_SAMPLE_SEC          = 20
$DEFAULT_HEAVY_PROCESS_NAMES = @('cargo', 'rustc', 'rust-analyzer', 'msbuild', 'link', 'cl', 'areka', 'python')
$DEFAULT_HEAVY_PROCESS_CPU_MIN_PCT = 1.0
$DEFAULT_HEAVY_PROCESS_PRESENCE    = @('areka')
$COUNTER_PATH_MACHINE_CPU    = '\Processor(_Total)\% Processor Time'
$WARMUP_SAMPLE_COUNT         = 1

# 終了コード
$EXIT_QUIET       = 0
$EXIT_SELFTEST_NG = 1
$EXIT_NOT_QUIET   = 2
$EXIT_BAD_ARGS    = 3
$EXIT_MEASURE     = 4

# 判定語・理由語（読む側＝perf-ledger.py などと突き合わせる字面。変更は下流と同時に）
$VERDICT_QUIET  = 'QUIET'
$VERDICT_NOT    = 'NOT_QUIET'
$VERDICT_FAILED = 'MEASURE_FAILED'
$REASON_OK      = 'ok'
$REASON_CPU     = 'cpu_mean_over_threshold'
$REASON_PROC    = 'heavy_process_present'
$REASON_BOTH    = 'both'
$REASON_COUNTER = 'counter_read_failed'

$INV = [Globalization.CultureInfo]::InvariantCulture

# =============================================================================
# 補助関数
# =============================================================================
# 失敗して終了する。理由を必ず表示する（黙って失敗しない）。
function Stop-Bad {
    param([int]$Code, [string]$Message)
    Write-Problem "[check-quiet] failed: $Message"
    exit $Code
}

# 小数 1 桁の固定書式。値が無い（計測できなかった）ときは n/a。
function Format-Pct {
    param($Value)
    if ($null -eq $Value) { return 'n/a' }
    return ([double]$Value).ToString('F1', $INV)
}

# 該当プロセス一覧を「pid:name;pid:name」へ。0 件なら「-」。順序は pid 昇順で決定論。
function Format-HeavyList {
    param($List)
    $items = @($List)
    if ($items.Count -eq 0) { return '-' }
    $sorted = @($items | Sort-Object -Property pid, name)
    return (($sorted | ForEach-Object { "$($_.pid):$($_.name)" }) -join ';')
}

# 名前の一覧を「a,b,c」へ。0 件なら「-」（空文字だと「指定なし」と区別できない）。
function Format-NameList {
    param($Names)
    $items = @($Names)
    if ($items.Count -eq 0) { return '-' }
    return ($items -join ',')
}

# 働いていたプロセスを「pid:name:％」へ。0 件なら「-」。順序は pid 昇順で決定論。
# 読めなかった CPU 時間（$null）は n/a と書く（黙って 0 にしない）。
function Format-BusyList {
    param($List)
    $items = @($List)
    if ($items.Count -eq 0) { return '-' }
    $sorted = @($items | Sort-Object -Property pid, name)
    return (($sorted | ForEach-Object { "$($_.pid):$($_.name):$(Format-Pct $_.pct)" }) -join ';')
}

# 該当プロセスを選ぶ（純関数）。Candidates は pid・name・pct（読めなければ $null）を持つ組。
#   * 在るだけで該当とする名前（PresenceNames）は pct を見ずに該当。
#   * それ以外は pct が CpuMinPct 以上のときだけ該当＝「名前が在る」だけでは落とさない。
#   * pct が読めなかった（$null）ものは遊休だと言えないので安全側に倒して該当とする。
# 返り値: hits（該当＝pid・name）と busy（負荷を見た結果として記録に残す＝pid・name・pct）。
function Select-HeavyProcesses {
    param($Candidates, [string[]]$PresenceNames, [double]$CpuMinPct)
    $presence = @(@($PresenceNames) | ForEach-Object { ([string]$_).ToLowerInvariant() })
    $hits = @()
    $busy = @()
    foreach ($c in @($Candidates)) {
        # 候補 0 件の @() は関数の戻りで $null に化け、@($null) は要素 1 つ（$null）になる。
        if ($null -eq $c) { continue }
        $isPresence = ($presence -contains ([string]$c.name).ToLowerInvariant())
        $isBusy     = ($null -eq $c.pct) -or ([double]$c.pct -ge $CpuMinPct)
        if ($isBusy) { $busy += [pscustomobject]@{ pid = [int]$c.pid; name = [string]$c.name; pct = $c.pct } }
        if ($isPresence -or $isBusy) { $hits += [pscustomobject]@{ pid = [int]$c.pid; name = [string]$c.name } }
    }
    return [pscustomobject]@{ hits = @($hits); busy = @($busy) }
}

# 判定（純関数）。静か＝平均が閾値以下 かつ 該当プロセス 0 件。
function Get-QuietVerdict {
    param($MeanPct, [double]$ThresholdPct, [int]$HeavyCount)
    if ($null -eq $MeanPct) {
        return [pscustomobject]@{ verdict = $VERDICT_FAILED; reason = $REASON_COUNTER; code = $EXIT_MEASURE }
    }
    $cpuOver = ([double]$MeanPct -gt $ThresholdPct)
    $procHit = ($HeavyCount -gt 0)
    if (-not $cpuOver -and -not $procHit) {
        return [pscustomobject]@{ verdict = $VERDICT_QUIET; reason = $REASON_OK; code = $EXIT_QUIET }
    }
    $reason = if ($cpuOver -and $procHit) { $REASON_BOTH } elseif ($cpuOver) { $REASON_CPU } else { $REASON_PROC }
    return [pscustomobject]@{ verdict = $VERDICT_NOT; reason = $reason; code = $EXIT_NOT_QUIET }
}

# 報告の文面を組む（純関数）。同じ入力から必ず同じ文面が出る＝ -SelfTest が固定する。
# 行は key=value・LF 区切り。読む側（perf-ledger.py・judge 系）はこの字面に依存する。
function Format-QuietReport {
    param([hashtable]$D)
    $lines = @(
        "[check-quiet] version=$($D.version)",
        "stage=$($D.stage)",
        "time_utc=$($D.time_utc)",
        "sample_sec=$($D.sample_sec)",
        "machine_cpu_mean_pct=$(Format-Pct $D.mean_pct)",
        "machine_cpu_max_pct=$(Format-Pct $D.max_pct)",
        "threshold_mean_pct=$(Format-Pct $D.threshold_pct)",
        "heavy_process_names=$(Format-NameList $D.heavy_names)",
        "heavy_processes_found=$(@($D.heavy_list).Count)",
        "heavy_process_list=$(Format-HeavyList $D.heavy_list)",
        "target_pid_excluded=$(if ([int]$D.target_pid -gt 0) { [int]$D.target_pid } else { '-' })",
        "verdict=$($D.verdict)",
        "reason=$($D.reason)",
        # ここから下は 2026-08-23 の是正で足した行。**末尾へ足すこと**——上の行の並びは
        # 読む側（perf-ledger.py・judge 系）が字面で当てている。
        "heavy_process_cpu_min_pct=$(Format-Pct $D.cpu_min_pct)",
        "heavy_process_presence=$(Format-NameList $D.presence_names)",
        "heavy_process_busy=$(Format-BusyList $D.busy_list)"
    )
    return (($lines -join "`n") + "`n")
}

# TOML の [quiet] 節だけを読む薄い引き口（読みは perf-tool-base の Read-TomlSections／Get-Toml*）。
# 読むのは machine_cpu_max_pct（小数）・sample_sec（整数）・heavy_process_names（文字列配列）・
# heavy_process_cpu_min_pct（小数）・heavy_process_presence（文字列配列）。
# 他の節・他のキーは黙って読み飛ばす。鍵の一覧と型はここ 1 か所（$typed）。
# 鍵は在るのに型どおりに読めない値は投げる（黙って既定値へ落とすと、書いた閾値が効かない）。
# 空の配列（`[]`）は「名前を 1 つも置かない」という指定であって、既定へ落ちる合図ではない
# （heavy_process_names・heavy_process_presence とも。黙って既定の名前を戻すと指定が効かない）。
function Read-QuietSettingsFromToml {
    param([string]$Text)
    $out = @{}
    $toml = Read-TomlSections -Text $Text
    $typed = @{ machine_cpu_max_pct = 'Get-TomlDouble'; heavy_process_cpu_min_pct = 'Get-TomlDouble'
                sample_sec = 'Get-TomlInt'; heavy_process_names = 'Get-TomlStringArray'; heavy_process_presence = 'Get-TomlStringArray' }
    foreach ($k in $typed.Keys) {
        $raw = Get-TomlRaw -Toml $toml -Section 'quiet' -Key $k
        if ($null -eq $raw) { continue }
        $v = & $typed[$k] -Toml $toml -Section 'quiet' -Key $k
        if ($null -eq $v) { throw "[quiet] $k cannot be read as $($typed[$k] -replace '^Get-Toml', ''): $raw" }
        $out[$k] = $v
    }
    return $out
}

# マシン全体 CPU を Seconds 秒・1 秒刻みで採る。先頭 Warmup 本（暖機）は捨てる。
# 失敗は握り潰さない——例外はそのまま呼び手（try/catch）へ返す。ただし PDH の一過性の
# 失敗（「値のないカウンター」＝最初の 1 本が出ないだけで、数秒後には読める）は 3 回まで
# 採り直す（2026-08-23 に 7 秒間隔で 2 度踏み、ベースラインの採り直し 2 回とも MEASURE_FAILED に
# なった）。3 回とも失敗なら最後の例外をそのまま返す。
function Measure-MachineCpu {
    param([int]$Seconds, [string]$CounterPath, [int]$Warmup)
    $last = $null
    for ($try = 1; $try -le 3; $try++) {
        try {
            $set = Get-Counter -Counter $CounterPath -SampleInterval 1 -MaxSamples ($Seconds + $Warmup) -ErrorAction Stop
            $values = @($set | ForEach-Object { [double]$_.CounterSamples[0].CookedValue })
            if ($values.Count -le $Warmup) { throw "not enough samples ($($values.Count))" }
            return @($values[$Warmup..($values.Count - 1)])
        } catch {
            $last = $_
            Write-Host "[check-quiet] performance counter sampling failed ($try/3): $($_.Exception.Message)"
            if ($try -lt 3) { Start-Sleep -Seconds 3 }
        }
    }
    throw $last
}

# 見張る名前のプロセスについて、今この瞬間の累積 CPU 時間（秒）を採る。
# 返り値は pid → @{ pid; name; cpu_sec }（cpu_sec は読めなければ $null）。
# 窓の**前と後**で 2 回呼び、差を採る（そのために 2 つ目の採取窓は作らない）。
function Get-ProcessCpuSnapshot {
    param([string[]]$Names, [int[]]$ExcludePids)
    $wanted = @(@($Names) | ForEach-Object { ([string]$_).ToLowerInvariant() })
    $excluded = @(@($ExcludePids) | Where-Object { $_ -gt 0 })
    $snapshot = @{}
    if ($wanted.Count -eq 0) { return $snapshot }
    foreach ($p in (Get-Process -ErrorAction SilentlyContinue)) {
        if ($excluded -contains [int]$p.Id) { continue }
        if (-not ($wanted -contains $p.ProcessName.ToLowerInvariant())) { continue }
        $cpuSec = $null
        # 別の利用者のプロセス・保護されたプロセスは CPU 時間を読めない（Access is denied）。
        # 読めなかったことは $null として残し、判定側が安全側に倒す。
        try { $cpuSec = [double]$p.TotalProcessorTime.TotalSeconds } catch { $cpuSec = $null }
        $snapshot[[int]$p.Id] = [pscustomobject]@{
            pid = [int]$p.Id; name = [string]$p.ProcessName; cpu_sec = $cpuSec
        }
    }
    return $snapshot
}

# 前後 2 つの写真から「窓の間にどれだけ働いたか」を％で出す。
# ％＝Δ(CPU 時間) ÷（窓の秒数 × 論理 CPU 数）× 100（マシン全体 CPU と同じ土俵）。
# 窓の途中で現れたプロセス（前の写真に無い）は、測れる分＝そのプロセスの累積で数える。
function Get-HeavyCandidates {
    param($StartSnapshot, $EndSnapshot, [double]$WindowSec, [int]$LogicalCpuCount)
    $divisor = [double]$WindowSec * [double]$LogicalCpuCount
    $candidates = @()
    foreach ($id in @($EndSnapshot.Keys)) {
        $end = $EndSnapshot[$id]
        $pct = $null
        if ($null -ne $end.cpu_sec -and $divisor -gt 0.0) {
            $before = 0.0
            if ($StartSnapshot.ContainsKey($id) -and $null -ne $StartSnapshot[$id].cpu_sec) {
                $before = [double]$StartSnapshot[$id].cpu_sec
            }
            $delta = [double]$end.cpu_sec - $before
            if ($delta -lt 0.0) { $delta = 0.0 }
            $pct = 100.0 * $delta / $divisor
        }
        $candidates += [pscustomobject]@{ pid = [int]$end.pid; name = [string]$end.name; pct = $pct }
    }
    return @($candidates)
}

# =============================================================================
# 道具そのものの点検（-SelfTest）
# =============================================================================
function Invoke-SelfTest {
    $ng = @()

    # (1) 文面の決定論＋書式：固定の入力から期待どおりの字面が出ること
    $fixture = @{
        version       = $SCRIPT_VERSION
        stage         = 'selftest'
        time_utc      = '2026-01-02T03:04:05.678Z'
        sample_sec    = 20
        mean_pct      = 4.24
        max_pct       = 9.87
        threshold_pct = 10.0
        heavy_names   = @('cargo', 'rustc')
        heavy_list    = @([pscustomobject]@{ pid = 4321; name = 'rustc' }, [pscustomobject]@{ pid = 1234; name = 'cargo' })
        target_pid    = 9999
        verdict       = $VERDICT_NOT
        reason        = $REASON_PROC
        cpu_min_pct   = 1.0
        presence_names = @('areka')
        busy_list     = @(
            [pscustomobject]@{ pid = 4321; name = 'rustc'; pct = 62.5 },
            [pscustomobject]@{ pid = 1234; name = 'cargo'; pct = $null }
        )
    }
    $expected = (@(
        "[check-quiet] version=$SCRIPT_VERSION",
        'stage=selftest',
        'time_utc=2026-01-02T03:04:05.678Z',
        'sample_sec=20',
        'machine_cpu_mean_pct=4.2',
        'machine_cpu_max_pct=9.9',
        'threshold_mean_pct=10.0',
        'heavy_process_names=cargo,rustc',
        'heavy_processes_found=2',
        'heavy_process_list=1234:cargo;4321:rustc',
        'target_pid_excluded=9999',
        'verdict=NOT_QUIET',
        'reason=heavy_process_present',
        'heavy_process_cpu_min_pct=1.0',
        'heavy_process_presence=areka',
        'heavy_process_busy=1234:cargo:n/a;4321:rustc:62.5'
    ) -join "`n") + "`n"
    $actual = Format-QuietReport $fixture
    if ($actual -cne $expected) {
        $ng += "report text does not match the expected text.`n--- expected ---`n$expected--- actual ---`n$actual"
    }
    if ((Format-QuietReport $fixture) -cne $actual) { $ng += 'same input gave a different report (not deterministic).' }

    # (2) 該当 0 件・PID 未指定・丸めの表記
    $empty = @{
        version     = $SCRIPT_VERSION; stage = 'x'; time_utc = 'T'; sample_sec = 5
        mean_pct    = 0.04; max_pct = 0.1; threshold_pct = 1.0
        heavy_names = @('cargo'); heavy_list = @(); target_pid = 0
        verdict     = $VERDICT_QUIET; reason = $REASON_OK
        cpu_min_pct = 1.0; presence_names = @('areka'); busy_list = @()
    }
    $emptyText = Format-QuietReport $empty
    if ($emptyText -notmatch 'heavy_process_list=-\n')     { $ng += 'zero hits is not written as "-".' }
    if ($emptyText -notmatch 'heavy_process_busy=-\n')     { $ng += 'zero busy processes is not written as "-".' }
    # 在るだけで落とす名前が 0 件のときも「-」（空文字だと「指定なし」と読めない）。
    $noPresence0 = $empty.Clone()
    $noPresence0['presence_names'] = @()
    if ((Format-QuietReport $noPresence0) -notmatch 'heavy_process_presence=-\n') {
        $ng += 'zero presence names is not written as "-".'
    }
    if ($emptyText -notmatch 'target_pid_excluded=-\n')    { $ng += 'no target PID is not written as "-".' }
    if ($emptyText -notmatch 'machine_cpu_mean_pct=0\.0\n'){ $ng += 'rounding to 1 decimal place differs from the expected value.' }
    if ($emptyText -notmatch 'heavy_processes_found=0\n')  { $ng += 'hit count 0 is written wrongly.' }

    # (3) 判定の全通り（境界＝閾値ちょうどは静か・計測失敗は MEASURE_FAILED）
    $cases = @(
        @{ mean = 4.0;  th = 10.0; n = 0; v = $VERDICT_QUIET; r = $REASON_OK;   c = $EXIT_QUIET },
        @{ mean = 40.0; th = 10.0; n = 0; v = $VERDICT_NOT;   r = $REASON_CPU;  c = $EXIT_NOT_QUIET },
        @{ mean = 4.0;  th = 10.0; n = 2; v = $VERDICT_NOT;   r = $REASON_PROC; c = $EXIT_NOT_QUIET },
        @{ mean = 40.0; th = 10.0; n = 2; v = $VERDICT_NOT;   r = $REASON_BOTH; c = $EXIT_NOT_QUIET },
        @{ mean = 10.0; th = 10.0; n = 0; v = $VERDICT_QUIET; r = $REASON_OK;   c = $EXIT_QUIET }
    )
    foreach ($c in $cases) {
        $got = Get-QuietVerdict $c.mean $c.th $c.n
        if ($got.verdict -cne $c.v -or $got.reason -cne $c.r -or $got.code -ne $c.c) {
            $ng += "wrong verdict: mean=$($c.mean) th=$($c.th) n=$($c.n) -> $($got.verdict)/$($got.reason)/$($got.code)"
        }
    }
    $failed = Get-QuietVerdict $null 10.0 0
    if ($failed.verdict -cne $VERDICT_FAILED -or $failed.code -ne $EXIT_MEASURE) { $ng += 'wrong verdict for a failed measurement.' }

    # (3b) 働いているか遊んでいるかの選り分け（2026-08-23 の是正の核心）。
    #   遊休の rust-analyzer は落とさない／同じ名前でも働いていれば落とす／
    #   在るだけで落とす名前（areka）は負荷 0 でも落とす／CPU 時間を読めなければ安全側。
    $cands = @(
        [pscustomobject]@{ pid = 32516; name = 'rust-analyzer'; pct = 0.0 },
        [pscustomobject]@{ pid = 4100;  name = 'python';        pct = 6.30 },
        [pscustomobject]@{ pid = 7;     name = 'areka';         pct = 0.0 },
        [pscustomobject]@{ pid = 8;     name = 'cargo';         pct = $null },
        [pscustomobject]@{ pid = 9;     name = 'cargo';         pct = 0.9 }
    )
    $sel = Select-HeavyProcesses $cands @('areka') 1.0
    if ((Format-HeavyList $sel.hits) -cne '7:areka;8:cargo;4100:python') {
        $ng += "wrong selection of busy processes: $(Format-HeavyList $sel.hits)"
    }
    if ((Format-BusyList $sel.busy) -cne '8:cargo:n/a;4100:python:6.3') {
        $ng += "wrong record of busy processes: $(Format-BusyList $sel.busy)"
    }
    # 下限ちょうどは「働いている」（狭義の未満だけが遊休）。
    $edge = Select-HeavyProcesses @([pscustomobject]@{ pid = 1; name = 'python'; pct = 1.0 }) @() 1.0
    if (@($edge.hits).Count -ne 1) { $ng += 'a process exactly at the lower limit is not read as busy.' }
    # 在るだけで落とす一覧が空なら、遊休の areka も落とさない（一覧は指定どおりに効く）。
    $noPresence = Select-HeavyProcesses @([pscustomobject]@{ pid = 7; name = 'areka'; pct = 0.0 }) @() 1.0
    if (@($noPresence.hits).Count -ne 0) { $ng += 'a process is rejected although the presence list is empty.' }

    # (3c) ％の算出（Δ CPU 時間 ÷（窓の秒数 × 論理 CPU 数））と、窓の途中で現れた分の扱い。
    $startSnap = @{ 10 = [pscustomobject]@{ pid = 10; name = 'python'; cpu_sec = 100.0 } }
    $endSnap = @{
        10 = [pscustomobject]@{ pid = 10; name = 'python'; cpu_sec = 104.0 }   # 4 秒ぶん働いた
        11 = [pscustomobject]@{ pid = 11; name = 'cargo';  cpu_sec = 3.0 }     # 窓の途中で現れた
        12 = [pscustomobject]@{ pid = 12; name = 'cl';     cpu_sec = $null }   # 読めなかった
    }
    $calc = @(Get-HeavyCandidates $startSnap $endSnap 20.0 8 | Sort-Object -Property pid)
    if ((Format-Pct $calc[0].pct) -cne '2.5') { $ng += "wrong percent (4s/20s/8 cores): $(Format-Pct $calc[0].pct)" }
    if ((Format-Pct $calc[1].pct) -cne '1.9') { $ng += "wrong percent for a process that appeared mid-window: $(Format-Pct $calc[1].pct)" }
    if ($null -ne $calc[2].pct)               { $ng += 'unreadable CPU time is not written as n/a.' }

    # (4) TOML の [quiet] 節の解釈（他の節の同名キー・注釈行・行内注釈を混ぜる）
    $toml = @"
[goal]
name = "draw-load-parity"
sample_sec = 999                     # `u{5225}`u{306E}`u{7BC0}`u{306E}`u{540C}`u{540D}`u{30AD}`u{30FC}`u{306F}`u{8AAD}`u{307E}`u{306A}`u{3044}

# `u{6CE8}`u{91C8}`u{884C}
[quiet]
machine_cpu_max_pct = 10.5           # `u{884C}`u{5185}`u{6CE8}`u{91C8}
sample_sec = 7
heavy_process_names = ["cargo", "rustc", "rust-analyzer"]
heavy_process_cpu_min_pct = 2.5      # `u{884C}`u{5185}`u{6CE8}`u{91C8}
heavy_process_presence = ["areka", "ssp"]
retry_max = 3

[followup]
sample_sec = 111
heavy_process_cpu_min_pct = 99.0
"@
    $parsed = Read-QuietSettingsFromToml $toml
    if ($parsed['machine_cpu_max_pct'] -ne 10.5) { $ng += "TOML: machine_cpu_max_pct is $($parsed['machine_cpu_max_pct'])" }
    if ($parsed['sample_sec'] -ne 7)             { $ng += "TOML: sample_sec is $($parsed['sample_sec'])" }
    if ((@($parsed['heavy_process_names']) -join ',') -cne 'cargo,rustc,rust-analyzer') { $ng += 'TOML: heavy_process_names is parsed wrongly.' }
    if ($parsed['heavy_process_cpu_min_pct'] -ne 2.5) { $ng += "TOML: heavy_process_cpu_min_pct is $($parsed['heavy_process_cpu_min_pct'])" }
    if ((@($parsed['heavy_process_presence']) -join ',') -cne 'areka,ssp') { $ng += 'TOML: heavy_process_presence is parsed wrongly.' }
    # 空の配列は「指定なし」ではなく「1 つも置かない」（既定へ黙って落ちない）。
    $emptyLists = Read-QuietSettingsFromToml "[quiet]`nheavy_process_presence = []`nheavy_process_names = []`n"
    foreach ($k in 'heavy_process_presence', 'heavy_process_names') {
        if (-not $emptyLists.ContainsKey($k) -or @($emptyLists[$k]).Count -ne 0) { $ng += "TOML: an empty $k falls back to the default." }
    }

    # 単引用符の配列も読む（読み口を共通部品へ寄せても落とさない）
    $single = Read-QuietSettingsFromToml "[quiet]`nheavy_process_names = ['cargo', 'link']`n"
    if ((@($single['heavy_process_names']) -join ',') -cne 'cargo,link') { $ng += 'TOML: single-quoted heavy_process_names is parsed wrongly.' }

    # 鍵は在るのに読めない値は既定へ落とさず投げる（呼び手が 3 で止める）
    foreach ($bad in @("sample_sec = 20.0", "machine_cpu_max_pct = `"5`"", "heavy_process_names = cargo")) {
        $threw = $false
        try { $null = Read-QuietSettingsFromToml "[quiet]`n$bad`n" } catch { $threw = $true }
        if (-not $threw) { $ng += "TOML: unreadable value '$bad' falls back to the default." }
    }

    if ($ng.Count -gt 0) {
        Write-Problem "[check-quiet] self-test NG ($($ng.Count) problems)"
        foreach ($m in $ng) { Write-Problem "  - $m" }
        Write-Info "CHECK-QUIET RESULT stage=selftest verdict=SELFTEST_NG code=$EXIT_SELFTEST_NG file=-"
        exit $EXIT_SELFTEST_NG
    }
    Write-Info '[check-quiet] self-test OK (report determinism, format, 6 verdict cases, busy process selection, percent calculation, TOML [quiet] parsing)'
    Write-Info "CHECK-QUIET RESULT stage=selftest verdict=SELFTEST_OK code=$EXIT_QUIET file=-"
    exit $EXIT_QUIET
}

if ($SelfTest) { Invoke-SelfTest }

# =============================================================================
# 引数・前提の検証
# =============================================================================
if ([string]::IsNullOrWhiteSpace($Stage)) {
    Stop-Bad $EXIT_BAD_ARGS '-Stage is required (used for the output file name quiet-<Stage>.txt).'
}
if ($Stage.IndexOfAny([IO.Path]::GetInvalidFileNameChars()) -ge 0) {
    Stop-Bad $EXIT_BAD_ARGS "-Stage contains characters not allowed in a file name: $Stage"
}
if ([string]::IsNullOrWhiteSpace($OutDir)) { Stop-Bad $EXIT_BAD_ARGS '-OutDir is required.' }
if ($Goal -and $GoalFile) { Stop-Bad $EXIT_BAD_ARGS '-Goal and -GoalFile cannot be given together.' }

# 既定値 → 目標定義ファイル → 明示引数、の順に上書きする。
# 【落とし穴】PowerShell の変数名は大小を区別しない。実効値を入れる変数に $SampleSec と
# 同じ綴りを使うと、既定値の代入がそのまま引数を上書きしてしまい、-SampleSec が黙って
# 効かなくなる（2026-08-23 に実測で踏んだ）。ゆえに実効値は eff* の名前で持つ。
$effThresholdPct = $DEFAULT_MACHINE_CPU_MAX_PCT
$effSampleSec    = $DEFAULT_SAMPLE_SEC
$effHeavyNames   = @($DEFAULT_HEAVY_PROCESS_NAMES)
$effCpuMinPct    = $DEFAULT_HEAVY_PROCESS_CPU_MIN_PCT
$effPresence     = @($DEFAULT_HEAVY_PROCESS_PRESENCE)
$goalPath        = ''

if ($Goal -or $GoalFile) {
    $goalPath = if ($GoalFile) { $GoalFile } else { Join-Path $PSScriptRoot "goals\$Goal.toml" }
    if (-not (Test-Path -LiteralPath $goalPath -PathType Leaf)) {
        Stop-Bad $EXIT_BAD_ARGS "goal definition file not found: $goalPath"
    }
    $goalPath = (Resolve-Path -LiteralPath $goalPath).Path
    try { $settings = Read-QuietSettingsFromToml ([IO.File]::ReadAllText($goalPath)) }
    catch { Stop-Bad $EXIT_BAD_ARGS "goal definition file ${goalPath}: $($_.Exception.Message)" }
    if ($settings.ContainsKey('machine_cpu_max_pct')) { $effThresholdPct = [double]$settings['machine_cpu_max_pct'] }
    if ($settings.ContainsKey('sample_sec'))          { $effSampleSec    = [int]$settings['sample_sec'] }
    if ($settings.ContainsKey('heavy_process_names')) { $effHeavyNames   = @($settings['heavy_process_names']) }
    if ($settings.ContainsKey('heavy_process_cpu_min_pct')) { $effCpuMinPct = [double]$settings['heavy_process_cpu_min_pct'] }
    if ($settings.ContainsKey('heavy_process_presence'))    { $effPresence  = @($settings['heavy_process_presence']) }
}

if ($PSBoundParameters.ContainsKey('MachineCpuMaxPct'))  { $effThresholdPct = [double]$MachineCpuMaxPct }
if ($PSBoundParameters.ContainsKey('SampleSec'))         { $effSampleSec    = [int]$SampleSec }
# 名前の一覧は 'a,b' の 1 つの字でも受ける（pwsh -File では a,b が割れずに 1 つの名前になり、どの名前にも当たらない）
if ($PSBoundParameters.ContainsKey('HeavyProcessNames')) { $effHeavyNames   = @($HeavyProcessNames -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
if ($PSBoundParameters.ContainsKey('HeavyProcessCpuMinPct')) { $effCpuMinPct = [double]$HeavyProcessCpuMinPct }
if ($PSBoundParameters.ContainsKey('HeavyProcessPresence'))  { $effPresence  = @($HeavyProcessPresence -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }

if ($effSampleSec -lt 1)      { Stop-Bad $EXIT_BAD_ARGS "invalid sample seconds (must be 1 or more): $effSampleSec" }
# 正の向きで書く（NaN は比べるとどれも偽なので、-le 0 の形だと素通りして判定が必ず静かになる）
if (-not ($effThresholdPct -gt 0.0)) { Stop-Bad $EXIT_BAD_ARGS "invalid threshold (must be greater than 0): $effThresholdPct" }
if (-not ($effCpuMinPct -ge 0.0)) { Stop-Bad $EXIT_BAD_ARGS "invalid heavy process lower limit (must be 0 or more): $effCpuMinPct" }

try {
    if (-not (Test-Path -LiteralPath $OutDir)) { New-Item -ItemType Directory -Path $OutDir -Force | Out-Null }
} catch {
    Stop-Bad $EXIT_BAD_ARGS "cannot create the output folder: $OutDir ($($_.Exception.Message))"
}
$outFile = Join-Path (Resolve-Path -LiteralPath $OutDir).Path "quiet-$Stage.txt"

# =============================================================================
# 計測 → 判定 → 記録
# =============================================================================
$goalShown = if ($goalPath) { $goalPath } else { '(arguments/defaults)' }
Write-Info "[check-quiet] stage=$Stage sample_sec=$effSampleSec threshold=$(Format-Pct $effThresholdPct)% goal=$goalShown"

# 見張る名前＝負荷で見る一覧 ∪ 在るだけで落とす一覧（後者だけに書いた名前も見張る）。
$watchNames  = @(@($effHeavyNames) + @($effPresence) | Sort-Object -Unique)
$excludePids = @($PID, $TargetPid)
$startSnapshot = Get-ProcessCpuSnapshot $watchNames $excludePids
$windowClock   = [Diagnostics.Stopwatch]::StartNew()

$meanPct      = $null
$maxPct       = $null
$counterError = ''
try {
    $samples = Measure-MachineCpu $effSampleSec $COUNTER_PATH_MACHINE_CPU $WARMUP_SAMPLE_COUNT
    $stat    = $samples | Measure-Object -Average -Maximum
    $meanPct = [double]$stat.Average
    $maxPct  = [double]$stat.Maximum
} catch {
    $counterError = $_.Exception.Message
    Write-Problem "[check-quiet] failed to read performance counter '$COUNTER_PATH_MACHINE_CPU': $counterError"
}

$windowClock.Stop()
# カウンタが読めずに即座に戻ったときは窓が 0 秒になりうる。**指定秒数を下限に置く**
# ——0 除算を避けるだけなら極小の値でも足りるが、それだと分母が消えて％が数千に跳ね、
# 記録の heavy_process_busy が「働いていた証拠」に見えてしまう（実際は測れていない）。
$windowSec = [Math]::Max($windowClock.Elapsed.TotalSeconds, [double]$effSampleSec)

# 既知の重いプロセス（測定対象 areka と自分自身は除外）。名前が当たるだけでは落とさず、
# 窓の間に実際に働いていたか（＝上の採取と同じ窓の Δ CPU 時間）で決める。
$endSnapshot = Get-ProcessCpuSnapshot $watchNames $excludePids
$candidates  = Get-HeavyCandidates $startSnapshot $endSnapshot $windowSec ([Environment]::ProcessorCount)
$selected    = Select-HeavyProcesses $candidates $effPresence $effCpuMinPct
$heavyList   = @($selected.hits)
$busyList    = @($selected.busy)

$v = Get-QuietVerdict $meanPct $effThresholdPct @($heavyList).Count
$report = Format-QuietReport @{
    version       = $SCRIPT_VERSION
    stage         = $Stage
    time_utc      = Get-UtcStamp
    sample_sec    = $effSampleSec
    mean_pct      = $meanPct
    max_pct       = $maxPct
    threshold_pct = $effThresholdPct
    heavy_names   = $effHeavyNames
    heavy_list    = $heavyList
    target_pid    = $TargetPid
    verdict       = $v.verdict
    reason        = $v.reason
    cpu_min_pct   = $effCpuMinPct
    presence_names = $effPresence
    busy_list     = $busyList
}

[IO.File]::WriteAllText($outFile, $report, (New-Object Text.UTF8Encoding($false)))
[Console]::Out.Write($report)
if ($counterError) { Write-Info "counter_error=$counterError" }
Write-Info "CHECK-QUIET RESULT stage=$Stage verdict=$($v.verdict) code=$($v.code) file=$outFile"
exit $v.code
