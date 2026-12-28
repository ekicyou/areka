<#
.SYNOPSIS
  公開された GitHub Release から winget のマニフェストを組んで検査し、microsoft/winget-pkgs へ PR を 1 本だけ出す。

.DESCRIPTION
  順に行い、1 つ失敗したらそこで終わる。
    1. 値の確かめ: WINGET_PKGS_TOKEN と、2 つの引数
    2. その版の PR を、閉じた物も含めて探す。1 本でも在れば、その URL を出して終わる
    3. ekicyou/areka の Release から、2 つの zip の digest と公開日（UTC の日付）を読む
    4. dist/winget/ の 4 つの雛形の印を置き換え、target/winget/<版>/ に書く（在れば作り直す）。改行と BOM は雛形のまま。
       PR の本文も target/winget/<版>-pr-body.md に組む
    5. -SourceCommit の areka が要る Windows App Runtime の版を、マニフェストの MinimumVersion と比べる
    6. winget validate で検査する。先頭の行の URL の警告だけは通す（ランナーの古い winget は、新しい ManifestVersion を知らない）
    7. フォーク ekicyou/winget-pkgs に、フォーク自身の master から枝を作る。枝が在れば、そのまま使う
    8. 枝に足したコミットがまだ無ければ、4 つのファイルを 1 つのコミットで置く
    9. 枝を読み直す。足した物がその 4 つだけで、中身が手元と同じでなければ、PR を出さずに失敗する
    10. PR を出す。winget の側の検査と承認は待たない
  -DryRun は 3〜6 だけを HEAD の areka で行い、gh は読むだけに使う。
  途中で失敗したら、同じ引数でもう一度回せば続きから進む。9 で失敗したときは、先にフォークの枝を消す。

  読む環境変数（読んだ後、このプロセスから消す。gh を呼ぶ間だけ GH_TOKEN に入れる）:
    WINGET_PKGS_TOKEN  フォークへ書き込めるトークン。-DryRun では読まず、gh は今のサインインのまま呼ぶ

  結果は 1 行で印字し、GITHUB_STEP_SUMMARY が在ればそのファイルにも足す:
    winget: created <URL>
    winget: exists <URL>
    winget: valid <版> (dry run)
    FAIL winget-pr: <理由>
  終了コード: 0 PR を出した・すでに在る・-DryRun の検査に通った／1 失敗／3 値が足りないか引数が不正（知らない引数は 1）

  -SelfTest はネットも winget も使わない。1 項目 1 行:
    ok selftest <名前>  /  FAIL selftest <名前>: <理由>
  終了コード: 0 全部通った／1 失敗

.PARAMETER Version
  areka の版 X.Y.Z（v を付けない）。-DryRun で省くと、いちばん新しい Release を使う。

.PARAMETER SourceCommit
  その版のタグが指すコミット（40 桁の SHA）。手元のリポジトリに在ること。-DryRun には付けない。

.PARAMETER DryRun
  組んで検査するだけで終わる。

.EXAMPLE
  pwsh -NoProfile -File tools/winget-pr.ps1 -Version 0.4.2 -SourceCommit <sha>
  pwsh -NoProfile -File tools/winget-pr.ps1 -DryRun -Version 0.4.1
  pwsh -NoProfile -File tools/winget-pr.ps1 -SelfTest
#>
#Requires -Version 7.3
# 知らない引数（綴り違いを含む）は黙って捨てずに断る
[CmdletBinding()]
param([string]$Version, [string]$SourceCommit, [switch]$DryRun, [switch]$SelfTest)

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

# winget validate の結果が、合格か、雛形の先頭の行の URL の警告だけなら $true。
# ManifestVersion を知らない古い winget は、知っている版の URL と比べてこの警告を出す。ほかの警告は通さない
function Test-ValidateResult([int]$Code, [string]$Text) {
    if ($Code -eq 0) { return $true }
    # 0x8A150028 = 警告つきの合格
    if ($Code -ne -1978335192) { return $false }
    $flat = $Text -replace '\s+', ' '
    $all = [regex]::Matches($flat, 'Manifest (Warning|Error):').Count
    $all -gt 0 -and $all -eq [regex]::Matches($flat, 'Manifest Warning: The schema header URL does not match the expected pattern\.').Count
}

# compare の JSON が、$Blobs（パス → blob の SHA）を足しただけの 1 コミットでなければ throw
function Assert-BranchChanges([string]$Json, [System.Collections.IDictionary]$Blobs) {
    $compare = ConvertFrom-Json $Json -AsHashtable
    if ($compare['ahead_by'] -ne 1) { throw "the branch is ahead by $($compare['ahead_by']) commits, expected 1" }
    $got = @($compare['files'] | Where-Object { $_ } | ForEach-Object { "$($_['status']) $($_['filename']) $($_['sha'])" })
    $want = @($Blobs.Keys | ForEach-Object { "added $_ $($Blobs[$_])" })
    $diff = @(Compare-Object $want $got -CaseSensitive | ForEach-Object { "$($_.SideIndicator -eq '=>' ? 'unexpected' : 'missing'): $($_.InputObject)" })
    if ($diff) { throw "the branch does not have exactly the $($want.Count) manifest files ($($diff -join '; '))" }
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
    Test-Item 'validate-result' {
        $header = "Manifest Warning: The schema header URL does not match`r`n the expected pattern. Value: x File: a.yaml`r`n"
        $lead = "Manifest validation succeeded with warnings.`r`n"
        Assert-Equal (Test-ValidateResult 0 '') $true
        Assert-Equal (Test-ValidateResult -1978335192 ($lead + $header * 4)) $true
        Assert-Equal (Test-ValidateResult -1978335192 ($lead + $header + 'Manifest Warning: Other.')) $false
        Assert-Equal (Test-ValidateResult -1978335192 ($lead + $header + 'Manifest Error: Other.')) $false
        Assert-Equal (Test-ValidateResult -1978335192 $lead) $false
        Assert-Equal (Test-ValidateResult -1978335191 ($lead + $header)) $false
    }
    Test-Item 'branch-changes' {
        $blobs = [ordered]@{}
        foreach ($n in 1..4) { $blobs["manifests/$n.yaml"] = "$n" * 40 }
        function New-Compare([scriptblock]$Edit = {}, [int]$Ahead = 1) {
            $files = [Collections.ArrayList]@(4..1 | ForEach-Object { @{ status = 'added'; filename = "manifests/$_.yaml"; sha = "$_" * 40 } })
            $null = & $Edit
            ConvertTo-Json @{ ahead_by = $Ahead; files = $files } -Depth 3
        }
        Assert-BranchChanges (New-Compare) $blobs
        foreach ($ahead in 0, 2) { Assert-Throw { Assert-BranchChanges (New-Compare -Ahead $ahead) $blobs } "ahead by $ahead" }
        Assert-Throw { Assert-BranchChanges (New-Compare { $files.Add(@{ status = 'added'; filename = 'other.yaml'; sha = '5' * 40 }) }) $blobs } "added other.yaml $('5' * 40)"
        Assert-Throw { Assert-BranchChanges (New-Compare { $files.RemoveAt(0) }) $blobs } "added manifests/4.yaml $('4' * 40)"
        Assert-Throw { Assert-BranchChanges (New-Compare { $files.Clear() }) $blobs } 'manifests/1.yaml', 'manifests/4.yaml'
        Assert-Throw { Assert-BranchChanges (New-Compare { $files[1].status = 'modified' }) $blobs } "modified manifests/3.yaml $('3' * 40)"
        Assert-Throw { Assert-BranchChanges (New-Compare { $files[2].sha = 'f' * 40 }) $blobs } "added manifests/2.yaml $('f' * 40)"
        Assert-Throw { Assert-BranchChanges (New-Compare { $files[2].filename = 'Manifests/2.yaml' }) $blobs } 'added Manifests/2.yaml'
        Assert-Throw { Assert-BranchChanges '{}' $blobs } 'ahead by '
    }
    exit ($failed ? 1 : 0)
}

# =============================================================================
# マニフェストと PR
# =============================================================================
$token = $DryRun ? '' : "$env:WINGET_PKGS_TOKEN".Trim()
Remove-Item Env:WINGET_PKGS_TOKEN -ErrorAction Ignore

function Exit-Result([int]$Code, [string]$Line) {
    Write-Host $Line -ForegroundColor ($Code ? 'Red' : 'Green')
    if ($env:GITHUB_STEP_SUMMARY) { [IO.File]::AppendAllText($env:GITHUB_STEP_SUMMARY, "$Line`n", [Text.UTF8Encoding]::new($false)) }
    exit $Code
}

function Exit-Failure([int]$Code, [string]$Message) {
    if ($token) { $Message = $Message.Replace($token, '***') }
    Exit-Result $Code "FAIL winget-pr: $(Show-Ascii $Message 0)"
}

# 標準出力を返す。終了コードが 0 でなければ、出力を 1 行にして throw（winget は理由を標準出力に書く）
function Invoke-Tool([string]$What, [string]$File, [string[]]$Arguments) {
    $r = Invoke-Utf8Child $File $Arguments
    if ($r.Code) { throw "$What exited with code $($r.Code): $(((@($r.Out) + $r.ErrLines) -join ' ' -replace '\s+', ' ').Trim())" }
    $r.Out
}

# トークンは gh にだけ見せる。git と winget の環境には残さない
function Invoke-Gh([string[]]$Arguments) {
    $saved = $env:GH_TOKEN
    try {
        if ($token) { $env:GH_TOKEN = $token }
        Invoke-Tool "gh $($Arguments[0..1] -join ' ')" 'gh' $Arguments
    } finally { $env:GH_TOKEN = $saved }
}

function Get-HeadSha([string]$Branch) {
    (ConvertFrom-Json (Invoke-Gh @('api', "repos/$FORK/git/ref/heads/$Branch"))).object.sha
}

if (-not $DryRun -and -not $token) { Exit-Failure 3 'missing values: WINGET_PKGS_TOKEN' }
$release = 'latest'
if (-not $DryRun -or $PSBoundParameters.ContainsKey('Version')) {
    try { $null = ConvertTo-MsixVersion $Version } catch { Exit-Failure 3 $_.Exception.Message }
    $release = "tags/v$Version"
}
if ($DryRun) {
    if ($PSBoundParameters.ContainsKey('SourceCommit')) { Exit-Failure 3 '-DryRun reads HEAD: drop -SourceCommit' }
    $SourceCommit = 'HEAD'
} elseif ($SourceCommit -cnotmatch '\A[0-9a-f]{40}\z') { Exit-Failure 3 "-SourceCommit is not a 40-digit commit SHA: '$SourceCommit'" }

$UPSTREAM = 'microsoft/winget-pkgs'
$FORK = 'ekicyou/winget-pkgs'
$branch = "Areka.Areka.Portable-$Version"

try {
    if (-not $DryRun) {
        $prs = @(ConvertFrom-Json (Invoke-Gh @('pr', 'list', '--repo', $UPSTREAM, '--head', $branch, '--state', 'all', '--json', 'url')))
        if ($prs) { Exit-Result 0 "winget: exists $($prs[0].url)" }
    }

    $root = Split-Path -Parent $PSScriptRoot
    $marks = Get-ReleaseMarks (Invoke-Gh @('api', "repos/ekicyou/areka/releases/$release"))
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
    $bodyFile = "$outDir-pr-body.md"
    [IO.File]::WriteAllBytes($bodyFile, (Expand-Template ([IO.File]::ReadAllBytes((Join-Path $root 'dist/winget/pr-body.md'))) $marks))

    $sources = 'api.rs', 'runtime_check.rs' | ForEach-Object {
        Invoke-Tool "git show $_" 'git' @('-C', $root, 'show', "${SourceCommit}:crates/areka-reactor/src/$_")
    }
    $installer = [IO.File]::ReadAllText((Join-Path $outDir 'Areka.Areka.Portable.installer.yaml'))
    Assert-RuntimeVersion $installer (Get-RequiredRuntime $sources[0] $sources[1]).Version

    $r = Invoke-Utf8Child 'winget' @('validate', '--manifest', $outDir, '--disable-interactivity')
    $said = ((@($r.Out) + $r.ErrLines) -join ' ' -replace '\s+', ' ').Trim()
    if (-not (Test-ValidateResult $r.Code $said)) { throw "winget validate exited with code $($r.Code): $said" }
    if ($r.Code) { Write-Host "winget validate: passed with schema header warnings only: $(Show-Ascii $said 0)" }
    if ($DryRun) { Exit-Result 0 "winget: valid $Version (dry run)" }

    # 上流の master から作ると、フォークに無いワークフローのファイルが入り、workflow の権限が無いトークンでは断られる
    $master = Get-HeadSha 'master'
    try { $null = Invoke-Gh @('api', "repos/$FORK/git/refs", '-f', "ref=refs/heads/$branch", '-f', "sha=$master") }
    catch { if (-not $_.Exception.Message.Contains('Reference already exists')) { throw } }

    $files = @($templates | ForEach-Object { Join-Path $outDir $_.Name })
    $paths = @($templates | ForEach-Object { "manifests/a/Areka/Areka/Portable/$Version/$($_.Name)" })
    $title = "New version: Areka.Areka.Portable version $Version"
    $compare = @('api', "repos/$UPSTREAM/compare/master...ekicyou:$branch")
    if ((ConvertFrom-Json (Invoke-Gh $compare) -AsHashtable)['ahead_by'] -eq 0) {
        $commitFile = "$outDir-commit.json"
        $commit = ConvertTo-Json -Depth 6 @{
            query     = 'mutation($input:CreateCommitOnBranchInput!){createCommitOnBranch(input:$input){commit{oid}}}'
            variables = @{
                input = @{
                    branch          = @{ repositoryNameWithOwner = $FORK; branchName = $branch }
                    expectedHeadOid = Get-HeadSha $branch
                    message         = @{ headline = $title }
                    fileChanges     = @{
                        additions = @(0..($files.Count - 1) | ForEach-Object {
                                @{ path = $paths[$_]; contents = [Convert]::ToBase64String([IO.File]::ReadAllBytes($files[$_])) }
                            })
                    }
                }
            }
        }
        [IO.File]::WriteAllText($commitFile, $commit)
        $null = Invoke-Gh @('api', 'graphql', '--input', $commitFile)
    }

    $shas = @((Invoke-Tool 'git hash-object' 'git' (@('hash-object', '--no-filters') + $files)).Trim() -split '\r?\n')
    $blobs = [ordered]@{}
    for ($i = 0; $i -lt $files.Count; $i++) { $blobs[$paths[$i]] = $shas[$i] }
    $placed = Invoke-Gh $compare
    try { Assert-BranchChanges $placed $blobs }
    catch { throw "no PR was made; delete the branch $branch of $FORK (and sync its master) before the next run: $($_.Exception.Message)" }

    $url = (Invoke-Gh @('pr', 'create', '--repo', $UPSTREAM, '--base', 'master', '--head', "ekicyou:$branch", '--title', $title, '--body-file', $bodyFile)).Trim()
} catch { Exit-Failure 1 $_.Exception.Message }

Exit-Result 0 "winget: created $url"
