<#
.SYNOPSIS
  cargo check の警告のうち、生成された束縛のファイルの外に出た新しい警告だけを数えて、場所を出す。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check-warnings.ps1 [-Package <名前>[,<名前>...]] [-I686]

  テストを含むワークスペース全体を検査する。-Package を渡すと、そのクレートの警告だけを数え、
  依存するクレートの警告は数えない。-I686 は 32 ビット向けのビルドを検査する。
  crates/tool-bindings/src/*.txt の --out が挙げるファイルの警告は除き、件数だけを出す。
  複数のビルド対象で出た同じ警告は 1 件と数える。時間の上限は無い。

  終了コード:
    0  新しい警告が無い
    2  新しい警告が在る
    1  確かめられなかった（コンパイルの失敗など）。理由を出す

  出力は ASCII で 10 行以内。target\impl-check\warnings-<日時>-<pid>\ に次を残す:
    new.txt        新しい警告の全部
    excluded.txt   除いた警告の全部
    check.json     cargo check の標準出力
    check.err.log  cargo check の標準エラー。cargo 自身の警告（Cargo.toml の書き方など）は、数えずにここへ残す
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'impl-check-common.ps1')

$root = Split-Path -Parent $PSScriptRoot

# 作業木の根から数えた、/ 区切りのパス。rustc は #[path] のファイルを、.. を含んだまま出す。
function Get-ShownPath([string]$Path) { [IO.Path]::GetRelativePath($root, [IO.Path]::GetFullPath($Path, $root)).Replace('\', '/') }

# フォルダの名前がクレートの名前と同じとき、package_id の # の後ろは版だけになる。
function Get-PackageName([string]$Id) { $Id -cmatch '#(.+)@' ? $Matches[1] : ($Id -creplace '#.*' -creplace '.*/') }

# 警告か誤りの 1 件。span が無ければ、場所はクレートの名前になる。
function Read-Diagnostic([object]$Line) {
    $message = $Line.message
    $span = $message.spans | Where-Object is_primary | Select-Object -First 1
    [pscustomobject]@{
        File   = $span ? (Get-ShownPath $span.file_name) : (Get-PackageName $Line.package_id)
        Line   = $span ? $span.line_start : 0
        Column = $span ? $span.column_start : 0
        Code   = $message.code ? $message.code.code : ''
        Text   = $message.message -replace '\s*\n\s*', ' '
    }
}

function Format-Diagnostic([object]$Item) {
    "$($Item.File):$($Item.Line ? "$($Item.Line):$($Item.Column)" : '') $($Item.Code ? "$($Item.Code): " : '')$($Item.Text)"
}

$code = 1
$items = [string[]]@()
$tail = @()
$folder = ''
try {
    $own = Read-CheckArgs $PSCommandPath @('Package') @('I686')
    if ($own.Rest.Count) { throw 'no arguments are taken after --' }
    $packages = @()
    if ($own.ContainsKey('Package')) {
        $packages = @($own['Package'] -split ',')
        # cargo は * や @ を含む指定も受けるが、警告をクレートの名前で選べなくなる。
        if (@($packages -cnotmatch '\A[A-Za-z0-9_-]+\z').Count) { throw "-Package takes the names of crates, separated by commas: $($own['Package'])" }
    }

    $sheets = "$root\crates\tool-bindings\src\*.txt"
    $generated = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($sheet in Get-ChildItem -Path $sheets -File) {
        foreach ($line in [IO.File]::ReadAllLines($sheet.FullName)) {
            if ($line -cmatch '\A\s*--out\s+(\S+)') { $null = $generated.Add((Get-ShownPath $Matches[1])) }
        }
    }
    if (-not $generated.Count) { throw "no --out line in $sheets" }

    $folder = New-RunFolder $root 'warnings'
    $tail = @("log: $folder")
    $arguments = @('check', '--locked', '--all-targets', '--message-format=json')
    $arguments += $packages.Count ? @($packages | ForEach-Object { '-p', $_ }) : '--workspace'
    if ($own['I686']) { $arguments += '--target', 'i686-pc-windows-msvc' }
    $run = Invoke-Logged cargo $arguments $root "$folder\check.json" "$folder\check.err.log" -1
    $lines = @(foreach ($line in [IO.File]::ReadAllLines("$folder\check.json")) { ConvertFrom-Json $line })
    $messages = @($lines | Where-Object { $_.reason -ceq 'compiler-message' })

    if ($run.Code -ne 0 -or -not @($lines | Where-Object { $_.reason -ceq 'build-finished' -and $_.success }).Count) {
        $first = $messages | Where-Object { $_.message.level -clike 'error*' } | Select-Object -First 1
        $why = $first ? (Format-Diagnostic (Read-Diagnostic $first)) : ([IO.File]::ReadAllLines("$folder\check.err.log") -cmatch '\Aerror' | Select-Object -First 1)
        throw "the check did not finish: $($why ? $why : "cargo check exited with $($run.Code)")"
    }
    foreach ($package in $packages) {
        if (-not @($lines | Where-Object { $_.reason -ceq 'compiler-artifact' -and (Get-PackageName $_.package_id) -ceq $package }).Count) { throw "cargo did not check this crate: $package" }
    }

    $warnings = @($messages | Where-Object { $_.message.level -ceq 'warning' -and (-not $packages.Count -or $packages -ccontains (Get-PackageName $_.package_id)) } |
            ForEach-Object { Read-Diagnostic $_ } | Sort-Object File, Line, Column, Code, Text -Unique -CaseSensitive)
    $items = [string[]]@($warnings | Where-Object { -not $generated.Contains($_.File) } | ForEach-Object { Format-Diagnostic $_ })
    $excluded = [string[]]@($warnings | Where-Object { $generated.Contains($_.File) } | ForEach-Object { Format-Diagnostic $_ })
    [IO.File]::WriteAllLines("$folder\new.txt", $items)
    [IO.File]::WriteAllLines("$folder\excluded.txt", $excluded)
    $head = "$($items.Count) new warnings, $($excluded.Count) excluded"
    $code = $items.Count ? 2 : 0
}
catch {
    $items = @()
    $head = "failed: $($_.Exception.GetBaseException().Message)"
}
Write-Report "impl-check-warnings: $head" $items $tail "$folder\new.txt"
exit $code
