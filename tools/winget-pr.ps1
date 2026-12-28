<#
.SYNOPSIS
  公開された GitHub Release から winget のマニフェストを組み、winget validate で検査する。

.DESCRIPTION
  順に行い、1 つ失敗したらそこで終わる。
    1. ekicyou/areka の Release から、2 つの zip の digest と公開日（UTC の日付）を読む
    2. dist/winget/ の 4 つの雛形の印を置き換え、target/winget/<版>/ に書く（在れば作り直す）。改行と BOM は雛形のまま
    3. HEAD の areka が要る Windows App Runtime の版を、マニフェストの MinimumVersion と比べる
    4. winget validate で検査する
  外へは何も出さない。gh は読むだけに使う。-DryRun も -SelfTest も無ければ、何もせずに断る。

  結果は 1 行で印字し、GITHUB_STEP_SUMMARY が在ればそのファイルにも足す:
    winget: valid <版> (dry run)
    FAIL winget-pr: <理由>
  終了コード: 0 検査に通った／1 失敗／3 引数が不正（知らない引数は 1）

  -SelfTest はネットも winget も使わない。1 項目 1 行:
    ok selftest <名前>  /  FAIL selftest <名前>: <理由>
  終了コード: 0 全部通った／1 失敗

.PARAMETER Version
  areka の版 X.Y.Z（v を付けない）。省くと、いちばん新しい Release を使う。

.PARAMETER DryRun
  組んで検査するだけで終わる。

.EXAMPLE
  pwsh -NoProfile -File tools/winget-pr.ps1 -DryRun -Version 0.4.1
  pwsh -NoProfile -File tools/winget-pr.ps1 -SelfTest
#>
#Requires -Version 7.3
# 知らない引数（綴り違いを含む）は黙って捨てずに断る
[CmdletBinding()]
param([string]$Version, [switch]$DryRun, [switch]$SelfTest)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# 版の確かめ ConvertTo-MsixVersion・要るランタイムの版 Get-RequiredRuntime と、下回り Invoke-Utf8Child・Show-Ascii
. (Join-Path $PSScriptRoot 'msix-common.ps1')

# Release の JSON から、雛形の印 → 値の表を作る。zip が 1 つずつ無いか、digest か公開日を読めなければ throw
function Get-ReleaseMarks([string]$Json) {
    $release = ConvertFrom-Json $Json -AsHashtable
    $version = [string]$release['tag_name'] -creplace '\Av'
    $null = ConvertTo-MsixVersion $version
    # ConvertFrom-Json は ISO の日時を DateTime にする
    if ($release['published_at'] -isnot [datetime]) { throw "release v${version}: cannot read published_at" }
    $marks = [ordered]@{
        '@VERSION@'      = $version
        '@RELEASE_DATE@' = $release['published_at'].ToUniversalTime().ToString('yyyy-MM-dd', [cultureinfo]::InvariantCulture)
    }
    foreach ($arch in 'x64', 'arm64') {
        $name = "areka-$version-$arch.zip"
        $assets = @($release['assets'] | Where-Object { $_ -and $_['name'] -ceq $name })
        if ($assets.Count -ne 1) { throw "release v${version}: expected exactly 1 asset $name, found $($assets.Count)" }
        $digest = [string]$assets[0]['digest']
        if ($digest -cnotmatch '\Asha256:([0-9a-f]{64})\z') { throw "digest of $name is not sha256: and 64 hex digits: '$digest'" }
        $marks["@SHA256_$($arch.ToUpperInvariant())@"] = $Matches[1].ToUpperInvariant()
    }
    $marks
}

# 雛形のバイトの印を置き換えて、バイトで返す。BOM は U+FEFF の字として通るので、改行と同じくそのまま残る
function Expand-Template([byte[]]$Template, [System.Collections.IDictionary]$Marks) {
    $utf8 = [Text.UTF8Encoding]::new($false, $true)
    $text = $utf8.GetString($Template)
    foreach ($mark in $Marks.Keys) { $text = $text.Replace($mark, $Marks[$mark]) }
    $left = @([regex]::Matches($text, '@[^@\s]+@') | ForEach-Object Value | Select-Object -Unique)
    if ($left) { throw "marks left in the manifest: $($left -join ', ')" }
    , $utf8.GetBytes($text)
}

# マニフェストの MinimumVersion が、areka の要る版（a.b.c.d）の頭の 3 つの数字と違えば throw
function Assert-RuntimeVersion([string]$InstallerText, [string]$Required) {
    $found = [regex]::Matches($InstallerText, '(?m)^[ -]*MinimumVersion:[ \t]*(\S+)[ \t]*\r?$')
    if ($found.Count -ne 1) { throw "expected exactly 1 MinimumVersion in the installer manifest, found $($found.Count)" }
    $have = $found[0].Groups[1].Value
    $want = ($Required -split '\.')[0..2] -join '.'
    if ($have -cne $want) { throw "Windows App Runtime version mismatch: the manifest has MinimumVersion $have, areka requires $want" }
}

# =============================================================================
# -SelfTest
# =============================================================================
if ($SelfTest) {
    $failed = 0
    function Test-Item([string]$Name, [scriptblock]$Body) {
        try { $null = & $Body; Write-Output "ok selftest $Name" }
        catch { Write-Output "FAIL selftest ${Name}: $(Show-Ascii $_.Exception.Message 0)"; $script:failed++ }
    }
    function Assert-Equal($Got, $Want) { if ("$Got" -cne "$Want") { throw "got '$Got', wanted '$Want'" } }
    # $Body が、$Want の全部を含む文で失敗すること
    function Assert-Throw([scriptblock]$Body, [string[]]$Want) {
        $message = try { $null = & $Body; 'no error' } catch { $_.Exception.Message }
        foreach ($text in $Want) { if (-not $message.Contains($text)) { throw "message '$message' has no '$text'" } }
    }

    $utf8 = [Text.UTF8Encoding]::new($false)
    $x64 = 'ab' * 32; $arm64 = 'cd' * 32
    function New-ReleaseJson([string]$Digest = "sha256:$x64", [string]$PublishedAt = '2026-01-02T03:04:05Z', [string]$X64Name = 'areka-0.4.10-x64.zip', [string]$Tag = 'v0.4.10') {
        ConvertTo-Json @{
            tag_name     = $Tag
            published_at = $PublishedAt
            assets       = @(
                @{ name = 'areka-0.4.10-x64.zip.sha256'; digest = "sha256:$('ef' * 32)" }
                @{ name = 'areka-0.4.10-arm64.zip'; digest = "sha256:$arm64" }
                @{ name = $X64Name; digest = $Digest }
            )
        }
    }
    function Assert-Expand([string]$Template, [string]$Want) {
        $got = Expand-Template $utf8.GetBytes($Template) (Get-ReleaseMarks (New-ReleaseJson))
        Assert-Equal ([Convert]::ToHexString($got)) ([Convert]::ToHexString($utf8.GetBytes($Want)))
    }

    Test-Item 'release-marks' {
        $marks = Get-ReleaseMarks (New-ReleaseJson)
        Assert-Equal (($marks.Keys | Sort-Object | ForEach-Object { "$_=$($marks[$_])" }) -join ' ') (
            "@RELEASE_DATE@=2026-01-02 @SHA256_ARM64@=$($arm64.ToUpperInvariant()) @SHA256_X64@=$($x64.ToUpperInvariant()) @VERSION@=0.4.10")
    }
    Test-Item 'release-date-is-utc' {
        # 1 日の両端を見るので、手元の時刻帯が UTC のどちら側でも、手元の日付を使えば外れる
        foreach ($at in '2026-01-02T00:00:01Z', '2026-01-02T23:59:59Z', '2026-01-03T08:00:00+09:00') {
            Assert-Equal (Get-ReleaseMarks (New-ReleaseJson -PublishedAt $at))['@RELEASE_DATE@'] '2026-01-02'
        }
        Assert-Throw { Get-ReleaseMarks (New-ReleaseJson -PublishedAt '') } 'published_at'
    }
    Test-Item 'release-assets' {
        Assert-Throw { Get-ReleaseMarks (New-ReleaseJson -X64Name 'areka-0.4.9-x64.zip') } 'areka-0.4.10-x64.zip, found 0'
        Assert-Throw { Get-ReleaseMarks (New-ReleaseJson -X64Name 'areka-0.4.10-arm64.zip') } 'areka-0.4.10-x64.zip, found 0'
        Assert-Throw { Get-ReleaseMarks (New-ReleaseJson -Tag 'v0.4.10-rc.1') } 'not X.Y.Z'
    }
    Test-Item 'digest-form' {
        foreach ($digest in '', $x64, "sha512:$x64", "sha256:$($x64.Substring(1))", "sha256:${x64}0", "sha256:$('g' * 64)", "sha256:$x64`n") {
            Assert-Throw { Get-ReleaseMarks (New-ReleaseJson -Digest $digest) } 'digest of areka-0.4.10-x64.zip', "'$digest'"
        }
    }
    Test-Item 'expand' {
        Assert-Expand 'v@VERSION@/areka-@VERSION@-x64.zip @RELEASE_DATE@' 'v0.4.10/areka-0.4.10-x64.zip 2026-01-02'
        Assert-Expand '@SHA256_X64@ @SHA256_ARM64@' "$($x64.ToUpperInvariant()) $($arm64.ToUpperInvariant())"
    }
    Test-Item 'expand-keeps-newlines-and-bom' {
        Assert-Expand "a: @VERSION@`nb: `u{4F3A}`n" "a: 0.4.10`nb: `u{4F3A}`n"
        Assert-Expand "a: @VERSION@`r`nb`n`r`nc" "a: 0.4.10`r`nb`n`r`nc"
        Assert-Expand "`u{FEFF}a: @VERSION@`r`n" "`u{FEFF}a: 0.4.10`r`n"
    }
    Test-Item 'expand-mark-left' {
        Assert-Throw { Assert-Expand 'a: @VERSION@ @SHA256_X86@ @other@' '' } '@SHA256_X86@, @other@'
    }
    Test-Item 'runtime-version' {
        $installer = "MinimumOSVersion: 10.0.22000.0`n  - PackageIdentifier: Fake.Runtime`n    MinimumVersion: 2.6.4`nInstallers:`n"
        Assert-RuntimeVersion $installer '2.6.4.0'
        Assert-RuntimeVersion $installer.Replace("`n", "`r`n") '2.6.4.9'
        foreach ($required in '2.6.5.0', '2.7.4.0', '3.6.4.0', '2.6.40.0') {
            Assert-Throw { Assert-RuntimeVersion $installer $required } 'MinimumVersion 2.6.4,', "requires $($required -replace '\.0\z')"
        }
        Assert-Throw { Assert-RuntimeVersion $installer.Replace('MinimumVersion', 'Other') '2.6.4.0' } 'found 0'
        Assert-Throw { Assert-RuntimeVersion ($installer * 2) '2.6.4.0' } 'found 2'
    }
    exit ($failed ? 1 : 0)
}

# =============================================================================
# マニフェスト
# =============================================================================
function Exit-Result([int]$Code, [string]$Line) {
    Write-Host $Line -ForegroundColor ($Code ? 'Red' : 'Green')
    if ($env:GITHUB_STEP_SUMMARY) { [IO.File]::AppendAllText($env:GITHUB_STEP_SUMMARY, "$Line`n", [Text.UTF8Encoding]::new($false)) }
    exit $Code
}

function Exit-Failure([int]$Code, [string]$Message) { Exit-Result $Code "FAIL winget-pr: $(Show-Ascii $Message 0)" }

# 標準出力を返す。終了コードが 0 でなければ、出力を 1 行にして throw（winget は理由を標準出力に書く）
function Invoke-Tool([string]$What, [string]$File, [string[]]$Arguments) {
    $r = Invoke-Utf8Child $File $Arguments
    if ($r.Code) { throw "$What exited with code $($r.Code): $(((@($r.Out) + $r.ErrLines) -join ' ' -replace '\s+', ' ').Trim())" }
    $r.Out
}

if (-not $DryRun) { Exit-Failure 3 'nothing was done: pass -DryRun or -SelfTest' }
$release = 'latest'
if ($PSBoundParameters.ContainsKey('Version')) {
    try { $null = ConvertTo-MsixVersion $Version } catch { Exit-Failure 3 $_.Exception.Message }
    $release = "tags/v$Version"
}

try {
    $root = Split-Path -Parent $PSScriptRoot
    $sourceCommit = 'HEAD'

    $marks = Get-ReleaseMarks (Invoke-Tool 'gh api' 'gh' @('api', "repos/ekicyou/areka/releases/$release"))
    $Version = $marks['@VERSION@']

    $templates = @(Get-ChildItem -LiteralPath (Join-Path $root 'dist/winget') -Filter '*.yaml' -File)
    if ($templates.Count -ne 4) { throw "expected 4 templates in dist/winget, found $($templates.Count)" }
    $outDir = Join-Path $root "target/winget/$Version"
    if (Test-Path -LiteralPath $outDir) { Remove-Item -LiteralPath $outDir -Recurse -Force }
    $null = New-Item -ItemType Directory -Path $outDir
    foreach ($template in $templates) {
        $bytes = Expand-Template ([IO.File]::ReadAllBytes($template.FullName)) $marks
        [IO.File]::WriteAllBytes((Join-Path $outDir $template.Name), $bytes)
    }

    $sources = 'api.rs', 'runtime_check.rs' | ForEach-Object {
        Invoke-Tool "git show $_" 'git' @('-C', $root, 'show', "${sourceCommit}:crates/areka-reactor/src/$_")
    }
    $installer = [IO.File]::ReadAllText((Join-Path $outDir 'Areka.Areka.Portable.installer.yaml'))
    Assert-RuntimeVersion $installer (Get-RequiredRuntime $sources[0] $sources[1]).Version

    $null = Invoke-Tool 'winget validate' 'winget' @('validate', '--manifest', $outDir, '--disable-interactivity')
} catch { Exit-Failure 1 $_.Exception.Message }

Exit-Result 0 "winget: valid $Version (dry run)"
