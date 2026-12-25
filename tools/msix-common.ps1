<#
.SYNOPSIS
  MSIX の包みの下回り（読み込み専用）: ConvertTo-MsixVersion（版の変換）・Get-RequiredRuntime（要る Windows App Runtime の名前と版）。

.DESCRIPTION
  読み込み用（. で読み込む）。単独で回しても何もしない。
    . (Join-Path $PSScriptRoot 'msix-common.ps1')   # tools/ のスクリプトから

  要る Windows App Runtime の版だけを得る（MSIX は作らない・リポジトリの根から）:
    pwsh -NoProfile -Command '. ./tools/msix-common.ps1; (Get-RequiredRuntime).Version'

  package-common.ps1（と、その先の tool-common.ps1）も読み込む。定義のほかは何もしない。
#>

#Requires -Version 7

. (Join-Path $PSScriptRoot 'package-common.ps1')

# 版の数字 4 つを a.b.c.d につなぐ。65535 を超える数字が在れば throw（$What は文の頭に出す元の値）。
function Join-MsixVersion([bigint[]]$Numbers, [string]$What) {
    $joined = $Numbers -join '.'
    if (@($Numbers | Where-Object { $_ -gt 65535 })) { throw "$What gives package version ${joined}: a number is over 65535" }
    $joined
}

# areka の版 X.Y.Z からパッケージの版を作る。X.Y.Z の形でないか、数字が 65535 を超えれば throw。
function ConvertTo-MsixVersion([string]$ArekaVersion) {
    $what = "areka version '$(Show-Ascii $ArekaVersion)'"
    if ($ArekaVersion -cnotmatch '\A(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}\z') { throw "$what is not X.Y.Z (a suffix is not accepted)" }
    $x, $y, $z = $ArekaVersion -split '\.' | ForEach-Object { [bigint]::Parse($_) }
    # ストアが頭の 0 を断ったら、この行の $x を ($x + 1) に変える
    Join-MsixVersion @($x, $y, $z, 0) $what
}

# Rust の文 1 つを行の頭から探す。ちょうど 1 件でなければ throw（注釈にした行は行の頭が合わないので数えない）。
function Find-RustConst([string]$Text, [string]$File, [string]$Name, [string]$Rest) {
    $found = [regex]::Matches($Text, "(?m)^(?:pub(?:\s*\(\s*crate\s*\))?\s+)?const\s+$Name\s*:\s*$Rest\s*;")
    if ($found.Count -ne 1) { throw "${File}: expected exactly 1 readable line of $Name, found $($found.Count)" }
    $found[0]
}

# areka が起動時に探すフレームワークの名前と、要る最低の版を Rust のソースから読む: { Name; Family; Version }。
# 引数を省けば本物の api.rs と runtime_check.rs を読む。読めなければ throw。
function Get-RequiredRuntime([string]$ApiText, [string]$RuntimeCheckText) {
    $src = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates/areka-reactor/src'
    if (-not $PSBoundParameters.ContainsKey('ApiText')) { $ApiText = [IO.File]::ReadAllText((Join-Path $src 'api.rs')) }
    if (-not $PSBoundParameters.ContainsKey('RuntimeCheckText')) { $RuntimeCheckText = [IO.File]::ReadAllText((Join-Path $src 'runtime_check.rs')) }

    $number = '\s*([0-9]+)\s*'
    $version = Find-RustConst $ApiText 'api.rs' 'REQUIRED_RUNTIME' "RuntimeVersion\s*=\s*RuntimeVersion\s*\(\s*\[$number,$number,$number,$number,?\s*\]\s*,?\s*\)"
    $family = (Find-RustConst $RuntimeCheckText 'runtime_check.rs' 'FRAMEWORK_FAMILY' 'PCWSTR\s*=\s*w!\s*\(\s*"([^"]*)"\s*\)').Groups[1].Value
    if ($family -cnotmatch '\A([0-9A-Za-z.-]+)_[0-9a-z]{13}\z') {
        throw "runtime_check.rs: FRAMEWORK_FAMILY '$(Show-Ascii $family)' does not end with _ and a 13 character publisher id"
    }
    [pscustomobject]@{
        Name    = $Matches[1]
        Family  = $family
        Version = Join-MsixVersion ($version.Groups[1..4].Value | ForEach-Object { [bigint]::Parse($_) }) 'api.rs: REQUIRED_RUNTIME'
    }
}
