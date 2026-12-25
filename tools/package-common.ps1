<#
.SYNOPSIS
  zip・PE・起動の記録を読む関数と定数（読み込み専用）: Read-PeInfo・Get-DeniedImports・Get-ZipEntryMap・
  Read-ZipEntry・Test-RunLog・$DLL_DENY_PREFIXES・$LOG_MARKER_*。

.DESCRIPTION
  読み込み用（. で読み込む）。単独で回しても何もしない。
    . (Join-Path $PSScriptRoot 'package-common.ps1')   # tools/ のスクリプトから

  tool-common.ps1（Show-Ascii・Get-ArekaVersion）も読み込む。定義のほかは何もしない。
#>

#Requires -Version 7

. (Join-Path $PSScriptRoot 'tool-common.ps1')

$DLL_DENY_PREFIXES    = @('vcruntime', 'msvcp', 'msvcr', 'api-ms-win-crt-', 'ucrtbase', 'concrt')
$LOG_MARKER_SMOKE_GATE     = 'smoke 自動 close ゲート有効'          # crates/areka-session/src/smoke_exit.rs の SMOKE_EXIT_ENV の info!
$LOG_MARKER_WINDOWS        = '本物のゴースト窓を開きました'          # crates/areka-session/src/ghost_session.rs
$LOG_MARKER_FAULTS         = @('SHIORI が動かなくなりました', 'event="connect_failed"', 'event="helper_exited"')
$LOG_MARKER_GREETING       = '起動グリーティングを再生起動'          # areka-kanade/src/schedule/boot.rs（204 側の文言は数えない）
$LOG_MARKER_SMOKE_EXIT     = 'smoke 自動 close: ゴースト窓を despawn しました'  # crates/areka-session/src/smoke_exit.rs の有界の自動終了が発火した行（quit_app の直後）
$LOG_MARKER_BALLOON        = 'バルーンを決めました'                  # crates/areka-session/src/boot_config.rs の balloon_resolved
$LOG_MARKER_BALLOON_ROUTE  = 'route=Companion'
$LOG_MARKER_BALLOON_DIR    = '\balloon\emo2-kakukaku'

# PE のバイト列から機種・窓の作り（subsystem）・取り込み表の DLL 名を読む（PE32 と PE32+ の両方）。
# 読めない形なら throw。遅延読み込みの表は読まない（拒否表の DLL を遅延で読むことは無い前提）。
function Read-PeInfo([byte[]]$Bytes) {
    $u16 = { param($o) [BitConverter]::ToUInt16($Bytes, $o) }
    $u32 = { param($o) [BitConverter]::ToUInt32($Bytes, $o) }
    $pe = & $u32 0x3c
    if ((& $u32 $pe) -ne 0x4550) { throw 'no PE signature' }
    $machine = & $u16 ($pe + 4)
    $sections = & $u16 ($pe + 6)
    $opt = $pe + 24
    $magic = & $u16 $opt
    $dirs = switch ($magic) { 0x10b { $opt + 96 } 0x20b { $opt + 112 } default { throw ('unknown optional header magic 0x{0:x}' -f $magic) } }
    $subsystem = & $u16 ($opt + 68)   # PE32 と PE32+ で同じ位置（2 = windows gui・3 = console）
    $importRva = & $u32 ($dirs + 8)   # データディレクトリの 1 番＝import
    $secTable = $opt + (& $u16 ($pe + 20))
    $toOffset = {
        param($rva)
        for ($i = 0; $i -lt $sections; $i++) {
            $s = $secTable + 40 * $i
            $va = & $u32 ($s + 12); $size = [Math]::Max((& $u32 ($s + 8)), (& $u32 ($s + 16)))
            if ($rva -ge $va -and $rva -lt $va + $size) { return $rva - $va + (& $u32 ($s + 20)) }
        }
        throw ('RVA 0x{0:x} is in no section' -f $rva)
    }
    $names = [Collections.Generic.List[string]]::new()
    if ($importRva) {
        for ($d = & $toOffset $importRva; ($nameRva = & $u32 ($d + 12)) -ne 0; $d += 20) {
            $n = & $toOffset $nameRva; $end = [Array]::IndexOf($Bytes, [byte]0, $n)
            $names.Add([Text.Encoding]::ASCII.GetString($Bytes, $n, $end - $n))
        }
    }
    [pscustomobject]@{ Machine = $machine; Subsystem = $subsystem; Imports = $names.ToArray() }
}

# 取り込み表の名前のうち拒否表（前方一致・大文字小文字を区別しない）に当たるもの（呼ぶ側は @() で包む）
function Get-DeniedImports([string[]]$Imports) {
    $Imports | Where-Object { $n = $_; $DLL_DENY_PREFIXES | Where-Object { $n.StartsWith($_, [StringComparison]::OrdinalIgnoreCase) } }
}

# zip の項目名（区切りを / に揃える・大文字小文字を区別する）→ 項目。呼ぶ側が .Zip を Dispose する。
# プロパティの Entries で読むと、PowerShell が例外を飲み込み、壊れた zip が空に見える
function Get-ZipEntryMap([string]$Path) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    $map = [hashtable]::new([StringComparer]::Ordinal)
    try { foreach ($e in $zip.get_Entries()) { $map[$e.FullName.Replace('\', '/')] = $e } }
    catch { $zip.Dispose(); throw }
    [pscustomobject]@{ Zip = $zip; Map = $map }
}

function Read-ZipEntry($Entry) {
    $ms = [IO.MemoryStream]::new(); $s = $Entry.Open()
    try { $s.CopyTo($ms) } finally { $s.Dispose() }
    , $ms.ToArray()
}

# 記録の判定（完了 alpha-package の要件 3.3・3.5）。2 つの記録を連結した文字列・子の終了コード・番犬で止めたかを受け、
# 条件ごとに { Name; Ok; Detail } を返す。全部見てから呼び手が 1 回主張する（1 つ目で止めない）。
function Test-RunLog([AllowEmptyString()][string]$Text, [int]$ExitCode, [bool]$WatchdogKilled) {
    $lines = $Text -split "`r?`n"
    $count = { param($m) @($lines | Where-Object { $_.Contains($m) }).Count }
    $row = { param($name, $ok, $detail) [pscustomobject]@{ Name = $name; Ok = [bool]$ok; Detail = $detail } }
    $gate = & $count $LOG_MARKER_SMOKE_GATE
    # 目印の文言は印字しない（端末へは ASCII だけ）。詳細の文では目印を変数名で示す
    & $row 'not killed by watchdog' (-not $WatchdogKilled) ($WatchdogKilled ? 'killed by watchdog' : 'exited by itself')
    & $row 'ran bounded' ($gate -gt 0) "LOG_MARKER_SMOKE_GATE: $gate line(s)"
    & $row 'exit code 0' ($ExitCode -eq 0) "exit code $ExitCode"
    $win = & $count $LOG_MARKER_WINDOWS
    & $row 'ghost window opened' ($win -gt 0) "LOG_MARKER_WINDOWS: $win line(s)"
    $faults = @(for ($i = 0; $i -lt $LOG_MARKER_FAULTS.Count; $i++) { $n = & $count $LOG_MARKER_FAULTS[$i]; if ($n) { "LOG_MARKER_FAULTS[$i]: $n line(s)" } })
    & $row 'no SHIORI connection failure' (-not $faults.Count) ($faults.Count ? ($faults -join '; ') : 'fault markers: 0 lines')
    # 204 側の「epilogue-only 起動記録トーク…」は同じ event="boot_talk" だが文言が違うので数えない
    # 自動終了より後の挨拶は数えない（完了 alpha-package の要件 3.3 の空振り）。両方とも run.log に出るので行の位置で比べる。
    # 自動終了の目印が無ければ全行を見る（そのときは「有界で走った」側か終了コードで落ちる）
    $exitAt = [array]::FindIndex([string[]]$lines, [Predicate[string]]{ param($l) $l.Contains($LOG_MARKER_SMOKE_EXIT) })
    $before = ($exitAt -ge 0) ? @($lines | Select-Object -First $exitAt) : $lines
    $greet = @($before | Where-Object { $_.Contains($LOG_MARKER_GREETING) }).Count
    $all = & $count $LOG_MARKER_GREETING
    & $row 'talk started' ($greet -gt 0) "LOG_MARKER_GREETING: $greet line(s) before auto exit, $all in total"
    # 初回のバルーン: 最初の「バルーンを決めました」の行。dir= は行末までの値（パスに空白が入り得る）
    $b = @($lines | Where-Object { $_.Contains($LOG_MARKER_BALLOON) }) | Select-Object -First 1
    if (-not $b) {
        & $row 'first balloon is bundled' $false 'no LOG_MARKER_BALLOON line'
    } else {
        $dir = ($b -match 'dir=(.*)$') ? $Matches[1].Trim() : ''
        $companion = $b.Contains($LOG_MARKER_BALLOON_ROUTE)
        $ok = $companion -and $dir.EndsWith($LOG_MARKER_BALLOON_DIR, [StringComparison]::OrdinalIgnoreCase)
        & $row 'first balloon is bundled' $ok ($companion ? "route=Companion dir=$dir" : "route=other dir=$dir")
    }
}
