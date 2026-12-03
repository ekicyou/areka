<#
.SYNOPSIS
  明示のターゲットで建てた arch ごとの helper を target\debug\shiori-host32-helper.<arch>.exe へ写し、写した先の機械の種類が名前の arch と合うかで合否を返す。

.DESCRIPTION
  全体テスト（tools/test-all.ps1）の最後の段 `helpers beside areka.exe` から別のプロセスで呼ぶ。
  画面へ出す文は固定の英文（ASCII）だけ。端末の文字コードは読みも書きもしない。
  例外は本文を出さず、型の名前と HResult の 16 進だけを出す（本文は日本語に訳されて出ることがあるため）。

    （引数なし） [-TargetDir <path>] [-HostArch x64|arm64]
        arch ごとに写し元 <TargetDir>\<ターゲット>\debug\shiori-host32-helper.exe を
        置き先 <TargetDir>\debug\shiori-host32-helper.<arch>.exe へ写す。
          x86   i686-pc-windows-msvc      0x014C
          x64   x86_64-pc-windows-msvc    0x8664
          arm64 aarch64-pc-windows-msvc   0xAA64
        x86 と今の機械の arch（-HostArch・既定は OS の arch）は必ず要り、ほかは建ててあれば置く。
        写すのは置き先が無い・大きさか更新の時刻が写し元と違うときだけ。写し元を一時名（<置き先>.<pid>.tmp）へ
        写してから Move-Item -Force で置き換え、失敗したら一時名を消す。cargo の出力（接尾辞なし）には触れない。
        相対パスはリポジトリの根から読む。arch ごとに 1 行を出す:
          helper up to date: {arch} {Dest}
          placed helper: {arch} {Source} -> {Dest}
          skipped helper (not built): {arch} {Source}
          cannot place helper: {arch} not built: {Source}
          cannot place helper: {arch} {型} (HResult 0x........): {Dest} (is areka.exe running?)
          helper machine mismatch: {arch} expects 0x...., got {0x.... | not PE}: {Dest}
        終了コード: 0 要る arch がそろい、置いた全部の機械の種類が合う／1 そうでない
    -SelfTest
        自分の検査。target\ の下のプロセス番号つきの作業場に偽の小さな PE を作り、本体を別のプロセスで回して
        分かれ道を終了コードと文で確かめ、「ok selftest {名前}」か「FAIL selftest {名前}」を出す。
          1 dest missing        → 0・x86 と x64 が置かれ、cargo の出力は変わらない・arm64 は飛ばす
          2 dest same           → 0・大きさと時刻が同じなら写さない
          3 dest older          → 0・時刻が違えば写す
          4 x86 not built       → 1
          5 host arch not built → 1
          6 arm64 built         → 0・arm64 も置く
          7 source wrong arch   → 1
          8 dest locked         → 1・*.tmp が残らない
        作業場は終わりに消す。終了コード: 0 通った／1 落ちた判定が在る

  機械の種類の読み（Get-PeMachine）は shiori-host32-host の helper_select::image_machine と同じ規則:
  先頭の MZ・e_lfanew の先の PE\0\0・続く 2 バイトの機械の種類。無い・短い・読めないは PE でない。

.EXAMPLE
  pwsh -NoProfile -File tools/sync-helpers.ps1
  pwsh -NoProfile -File tools/sync-helpers.ps1 -SelfTest
#>
#Requires -Version 7
[CmdletBinding(DefaultParameterSetName = 'Sync')]
param(
    [Parameter(ParameterSetName = 'Sync')][string]$TargetDir = 'target',
    [Parameter(ParameterSetName = 'Sync')][ValidateSet('x64', 'arm64')][string]$HostArch,
    [Parameter(ParameterSetName = 'SelfTest', Mandatory)][switch]$SelfTest
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot -Parent
$arches = [ordered]@{
    x86   = @{ Triple = 'i686-pc-windows-msvc'; Machine = 0x014C }
    x64   = @{ Triple = 'x86_64-pc-windows-msvc'; Machine = 0x8664 }
    arm64 = @{ Triple = 'aarch64-pc-windows-msvc'; Machine = 0xAA64 }
}

function Get-PeMachine([string]$Path) {
    try {
        $fs = [IO.File]::OpenRead($Path)
        try {
            $dos = [byte[]]::new(0x40)
            if ($fs.Read($dos, 0, 0x40) -lt 0x40 -or $dos[0] -ne 0x4D -or $dos[1] -ne 0x5A) { return $null }
            $null = $fs.Seek([BitConverter]::ToUInt32($dos, 0x3C), 'Begin')
            $pe = [byte[]]::new(6)
            if ($fs.Read($pe, 0, 6) -lt 6) { return $null }
        } finally { $fs.Dispose() }
        if ($pe[0] -ne 0x50 -or $pe[1] -ne 0x45 -or $pe[2] -ne 0 -or $pe[3] -ne 0) { return $null }
        return [BitConverter]::ToUInt16($pe, 4)
    } catch { return $null }
}

if (-not $SelfTest) {
    if (-not $HostArch) {
        $HostArch = switch ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
            'X64' { 'x64' }
            'Arm64' { 'arm64' }
            default { '' }
        }
    }
    $base = if ([IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }
    $failed = $HostArch -eq ''
    if ($failed) { 'cannot place helper: unsupported machine arch: {0}' -f [Runtime.InteropServices.RuntimeInformation]::OSArchitecture }
    foreach ($arch in $arches.Keys) {
        $a = $arches[$arch]
        $src = Join-Path $base "$($a.Triple)\debug\shiori-host32-helper.exe"
        $dest = Join-Path $base "debug\shiori-host32-helper.$arch.exe"
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
            if ($arch -eq 'x86' -or $arch -eq $HostArch) { "cannot place helper: $arch not built: $src"; $failed = $true }
            else { "skipped helper (not built): $arch $src" }
            continue
        }
        $s = Get-Item -LiteralPath $src
        $d = Get-Item -LiteralPath $dest -ErrorAction SilentlyContinue
        if ($d -and $d.Length -eq $s.Length -and $d.LastWriteTimeUtc -eq $s.LastWriteTimeUtc) {
            "helper up to date: $arch $dest"
        } else {
            $tmp = "$dest.$PID.tmp"
            try {
                $null = New-Item -ItemType Directory -Path (Split-Path $dest -Parent) -Force
                Copy-Item -LiteralPath $src -Destination $tmp -Force
                Move-Item -LiteralPath $tmp -Destination $dest -Force
                "placed helper: $arch $src -> $dest"
            } catch {
                $x = $_.Exception
                'cannot place helper: {0} {1} (HResult 0x{2:X8}): {3} (is areka.exe running?)' -f $arch, $x.GetType().Name, $x.HResult, $dest
                $failed = $true
                Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
                continue
            }
        }
        $m = Get-PeMachine $dest
        if ($m -ne $a.Machine) {
            $got = if ($null -eq $m) { 'not PE' } else { '0x{0:X4}' -f $m }
            'helper machine mismatch: {0} expects 0x{1:X4}, got {2}: {3}' -f $arch, $a.Machine, $got, $dest
            $failed = $true
        }
    }
    if ($failed) { exit 1 }
    exit 0
}

# =============================================================================
# 自分の検査
# =============================================================================
$script:selfFails = 0
function Judge([string]$Name, [bool]$Ok) {
    if ($Ok) { "ok selftest $Name" } else { $script:selfFails++; "FAIL selftest $Name" }
}

# 偽の小さな PE（MZ・e_lfanew=0x40・PE\0\0・機械の種類）。$Tag で中身を変えて「写したか」を見分ける
function New-FakePe([string]$Path, [uint16]$Machine, [byte]$Tag = 0) {
    $null = New-Item -ItemType Directory -Path (Split-Path $Path -Parent) -Force
    $b = [byte[]]::new(0x47)
    $b[0] = 0x4D; $b[1] = 0x5A
    $b[0x3C] = 0x40
    $b[0x40] = 0x50; $b[0x41] = 0x45
    $b[0x44] = $Machine -band 0xFF; $b[0x45] = $Machine -shr 8
    $b[0x46] = $Tag
    [IO.File]::WriteAllBytes($Path, $b)
}

function Src([string]$Dir, [string]$Arch) { Join-Path $Dir "$($arches[$Arch].Triple)\debug\shiori-host32-helper.exe" }
function Dst([string]$Dir, [string]$Arch) { Join-Path $Dir "debug\shiori-host32-helper.$Arch.exe" }
function Tag([string]$Path) { [IO.File]::ReadAllBytes($Path)[0x46] }

# 本体を別のプロセスで回し、終了コードと全部の行を返す（今の機械は x64 として回す）
function Invoke-Sync([string]$Dir) {
    $out = @(& pwsh -NoProfile -File $PSCommandPath -TargetDir $Dir -HostArch x64 2>&1 | ForEach-Object { [string]$_ })
    [pscustomobject]@{ Code = $LASTEXITCODE; Lines = $out; Text = $out -join "`n" }
}

function New-Built([string]$Dir, [string[]]$Arch) {
    foreach ($x in $Arch) { New-FakePe (Src $Dir $x) $arches[$x].Machine 7 }
}

$work = Join-Path $root "target\sync-helpers-selftest-$PID"
try {
    $null = New-Item -ItemType Directory -Path $work -Force
    $dirs = 1..8 | ForEach-Object { Join-Path $work "b$_" }

    # 1 置き先が無い → 0・x86 と x64 が置かれ、cargo の出力は変わらない・arm64 は飛ばす
    $d = $dirs[0]
    New-Built $d x86, x64
    $cargoOut = Join-Path $d 'debug\shiori-host32-helper.exe'
    New-FakePe $cargoOut 0x8664 9
    $r = Invoke-Sync $d
    Judge '1 dest missing' ($r.Code -eq 0 -and $r.Text.Contains('placed helper: x86 ') -and $r.Text.Contains('placed helper: x64 ') -and
        $r.Text.Contains('skipped helper (not built): arm64 ') -and (Get-PeMachine (Dst $d x86)) -eq 0x014C -and
        (Get-PeMachine (Dst $d x64)) -eq 0x8664 -and -not (Test-Path (Dst $d arm64)) -and (Tag $cargoOut) -eq 9)

    # 2 大きさと時刻が同じ → 写さない（置き先の中身を変えても残る）
    $d = $dirs[1]
    New-Built $d x86, x64
    foreach ($x in 'x86', 'x64') {
        New-FakePe (Dst $d $x) $arches[$x].Machine 3
        (Get-Item (Dst $d $x)).LastWriteTimeUtc = (Get-Item (Src $d $x)).LastWriteTimeUtc
    }
    $r = Invoke-Sync $d
    Judge '2 dest same' ($r.Code -eq 0 -and $r.Text.Contains('helper up to date: x86 ') -and (Tag (Dst $d x86)) -eq 3 -and (Tag (Dst $d x64)) -eq 3)

    # 3 大きさは同じで時刻が違う → 写す
    $d = $dirs[2]
    New-Built $d x86, x64
    New-FakePe (Dst $d x86) 0x014C 3
    (Get-Item (Dst $d x86)).LastWriteTimeUtc = (Get-Item (Src $d x86)).LastWriteTimeUtc.AddMinutes(-5)
    $r = Invoke-Sync $d
    Judge '3 dest older' ($r.Code -eq 0 -and $r.Text.Contains('placed helper: x86 ') -and (Tag (Dst $d x86)) -eq 7)

    # 4 x86 が建っていない → 1
    $d = $dirs[3]
    New-Built $d x64
    $r = Invoke-Sync $d
    Judge '4 x86 not built' ($r.Code -eq 1 -and $r.Text.Contains('cannot place helper: x86 not built: '))

    # 5 今の機械の arch が建っていない → 1
    $d = $dirs[4]
    New-Built $d x86
    $r = Invoke-Sync $d
    Judge '5 host arch not built' ($r.Code -eq 1 -and $r.Text.Contains('cannot place helper: x64 not built: '))

    # 6 arm64 も建ててある → 0・arm64 も置く
    $d = $dirs[5]
    New-Built $d x86, x64, arm64
    $r = Invoke-Sync $d
    Judge '6 arm64 built' ($r.Code -eq 0 -and $r.Text.Contains('placed helper: arm64 ') -and (Get-PeMachine (Dst $d arm64)) -eq 0xAA64)

    # 7 x86 の置き場の出力が x64 → 1
    $d = $dirs[6]
    New-Built $d x64
    New-FakePe (Src $d x86) 0x8664
    $r = Invoke-Sync $d
    Judge '7 source wrong arch' ($r.Code -eq 1 -and $r.Text.Contains('helper machine mismatch: x86 expects 0x014C, got 0x8664: '))

    # 8 置き先を FileShare.None で開いて塞いだまま → 1・*.tmp が残らない
    $d = $dirs[7]
    New-Built $d x86, x64
    New-FakePe (Dst $d x86) 0x8664
    $lock = [IO.File]::Open((Dst $d x86), 'Open', 'Read', 'None')
    try { $r = Invoke-Sync $d } finally { $lock.Dispose() }
    $line = @($r.Lines | Where-Object { $_.StartsWith('cannot place helper: x86 ') })
    Judge '8 dest locked' ($r.Code -eq 1 -and $line.Count -eq 1 -and $line[0].EndsWith('(is areka.exe running?)') -and
        @(Get-ChildItem -LiteralPath (Join-Path $d 'debug') -Filter '*.tmp').Count -eq 0)
} catch {
    $script:selfFails++
    'FAIL selftest setup: {0} (HResult 0x{1:X8})' -f $_.Exception.GetType().Name, $_.Exception.HResult
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
if (Test-Path -LiteralPath $work) { $script:selfFails++; "FAIL selftest workspace removed: $work" }
if ($script:selfFails -gt 0) { exit 1 }
exit 0
