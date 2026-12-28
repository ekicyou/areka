<#
.SYNOPSIS
  ストアの今の申請を読んで、その版の MSIX を提出するかを決める。

.DESCRIPTION
  持っているのは、判断の関数と自分の検査だけ。-SelfTest を付けずに回すと、何も提出せずに終了コード 1 で終わる。

  判断は Get-StoreAction の表で行う（上から順に当てる）。書きかけの申請と、ほかの版の申請には触らない。

  -SelfTest はネットも msstore も使わない。1 項目 1 行:
    ok selftest <名前>  /  FAIL selftest <名前>: <理由>
  終了コード: 0 全部通った／1 失敗

.EXAMPLE
  pwsh -NoProfile -File tools/store-submit.ps1 -SelfTest
#>
#Requires -Version 7.3
# 知らない引数（綴り違いを含む）は黙って捨てずに断る
[CmdletBinding()]
param([string]$Version, [string]$Package, [string]$Msstore, [switch]$SelfTest)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# 版の変換 ConvertTo-MsixVersion と、印字の下回り Show-Ascii
. (Join-Path $PSScriptRoot 'msix-common.ps1')

$STORE_ENV = @('PARTNER_CENTER_TENANT_ID', 'PARTNER_CENTER_SELLER_ID', 'PARTNER_CENTER_CLIENT_ID',
    'PARTNER_CENTER_CLIENT_SECRET', 'STORE_PRODUCT_ID')

# 提出が済んでいる申請の状態。ほかの状態（書きかけ・失敗・取り消し）の申請は、開発者が片づける
$SUBMITTED_STATUS = @('CommitStarted', 'PreProcessing', 'Certification', 'PendingPublication', 'Publishing', 'Published', 'Release')

# 空の値の名前を全部、$STORE_ENV の順に返す。$Values は名前 → 値（環境変数の一覧）
function Get-MissingNames([System.Collections.IDictionary]$Values) {
    $STORE_ENV | Where-Object { [string]::IsNullOrWhiteSpace($Values[$_]) }
}

# msstore の標準出力を読む。$Kind は app（apps get）か submission（submission get）。msstore はアプリが見つからないときも
# -1 を書いて終了コード 0 で終わるので、形で見分ける。JSON は期限つきで書き込める URL を含むので、例外の文に中身を入れない
function ConvertFrom-StoreJson([ValidateSet('app', 'submission')][string]$Kind, [string]$Json) {
    $isDict = { $args[0] -is [System.Collections.IDictionary] }
    $keys = $Kind -eq 'app' ? @('PendingApplicationSubmission', 'LastPublishedApplicationSubmission') : @('Status', 'ApplicationPackages')
    $value = try { ConvertFrom-Json $Json -AsHashtable -NoEnumerate } catch { $null }
    $ok = (& $isDict $value) -and $value['Id'] -and -not @($keys | Where-Object { -not $value.Contains($_) })
    if ($ok -and $Kind -eq 'submission' -and $null -ne $value['ApplicationPackages']) {
        $ok = @($value['ApplicationPackages'] | Where-Object { -not (& $isDict $_) }).Count -eq 0
    }
    if (-not $ok) { throw "msstore did not return the JSON of the $Kind" }
    $value
}

# 提出するかを決める。$App と $Submission は ConvertFrom-StoreJson の返り値、$ArekaVersion は X.Y.Z。
# Action は Submit（提出する）・Skip（済んでいるので提出しない）・Fail（提出せずに失敗）。
# Message は Skip なら結果の 1 行、Fail なら理由、Submit なら空。
function Get-StoreAction([System.Collections.IDictionary]$App, [System.Collections.IDictionary]$Submission, [string]$ArekaVersion) {
    function New-Action([string]$Action, [string]$Message) { [pscustomobject]@{ Action = $Action; Message = $Message } }

    $want = ConvertTo-MsixVersion $ArekaVersion
    $status = Show-Ascii $Submission['Status']
    $packages = @($Submission['ApplicationPackages'] | Where-Object { $_ -and $_['FileStatus'] -cne 'PendingDelete' })

    # msstore と同じく、Id の無い申請は無い物として扱う
    if (-not $App['LastPublishedApplicationSubmission']?['Id']) {
        return New-Action Fail 'the app has no published submission; submit the first one by hand (doc/store/checklist.md)'
    }
    if ($App['PendingApplicationSubmission']?['Id']) {
        $mine = @($packages | Where-Object { $_['Version'] -ceq $want -or $_['FileName'] -ceq "areka-$ArekaVersion.msixupload" })
        if ($mine -and $Submission['Status'] -cin $SUBMITTED_STATUS) {
            return New-Action Skip "store: already in progress $ArekaVersion ($status)"
        }
        return New-Action Fail "a pending submission (status $status) is not a submitted $ArekaVersion; it was left untouched"
    }

    $published = @($packages | ForEach-Object { $v = $null; if ($_['Version'] -match '\A\d+(\.\d+){3}\z' -and [version]::TryParse($_['Version'], [ref]$v)) { $v } })
    if (-not $packages -or $published.Count -ne $packages.Count) {
        return New-Action Fail 'cannot read the published package version'
    }
    $latest = ($published | Measure-Object -Maximum).Maximum
    if ($latest -eq [version]$want) { return New-Action Skip "store: already published $ArekaVersion" }
    if ($latest -gt [version]$want) { return New-Action Fail "the published package version $latest is newer than $want" }
    New-Action Submit ''
}

# URL の ? より後ろを消す。msstore は長い行を折り返すので、URL は空白が来るまで改行をまたいで続く物とみなす（次の行の
# 頭の語も消えうる）。行に分けたり切り詰めたりする前の全文に当てる
function Remove-UrlQuery([string]$Text) { $Text -replace '(https?://[^?\x20\t]*)\?[^\x20\t]*', '$1' }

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

    function New-Package([string]$PackageVersion, [string]$FileName = 'other.msix', [string]$FileStatus = 'Uploaded') {
        @{ Version = $PackageVersion; FileName = $FileName; FileStatus = $FileStatus }
    }
    # msstore が書く形の JSON を通してから判断に渡す（areka 0.4.10 を提出するとき）
    function Assert-Action([string]$Want, [string]$WantText, [string]$Status, [object[]]$Packages, [switch]$Pending, [switch]$Unpublished) {
        $app = ConvertFrom-StoreJson app (@{
                Id                                 = 'app'
                PendingApplicationSubmission       = $Pending ? @{ Id = '2' } : $null
                LastPublishedApplicationSubmission = $Unpublished ? $null : @{ Id = '1' }
            } | ConvertTo-Json)
        $submission = ConvertFrom-StoreJson submission (@{ Id = '1'; Status = $Status; ApplicationPackages = $Packages } | ConvertTo-Json -Depth 4)
        $got = Get-StoreAction $app $submission '0.4.10'
        Assert-Equal $got.Action $Want
        if (-not $got.Message.Contains($WantText)) { throw "message '$($got.Message)' has no '$WantText'" }
    }
    $same = New-Package '0.4.10.0'; $older = New-Package '0.4.9.0'; $newer = New-Package '0.4.11.0'

    Test-Item 'row1-never-published' {
        Assert-Action Fail 'doc/store/checklist.md' PendingCommit @($same) -Pending -Unpublished
        Assert-Action Fail 'doc/store/checklist.md' Certification @($same) -Pending -Unpublished
    }
    foreach ($status in 'CommitStarted', 'PreProcessing', 'Certification', 'PendingPublication', 'Publishing', 'Published', 'Release') {
        Test-Item "row2-in-progress-$status" {
            Assert-Action Skip "store: already in progress 0.4.10 ($status)" $status @($older, $same) -Pending
        }
    }
    Test-Item 'row2-by-file-name' {
        Assert-Action Skip 'already in progress' CommitStarted @((New-Package '' 'areka-0.4.10.msixupload' PendingUpload)) -Pending
    }
    foreach ($status in 'None', 'Canceled', 'PendingCommit', 'CommitFailed', 'PublishFailed', 'PreProcessingFailed', 'CertificationFailed', 'ReleaseFailed', 'Unknown') {
        Test-Item "row3-not-submitted-$status" { Assert-Action Fail "status $status" $status @($same) -Pending }
    }
    Test-Item 'row3-other-version' {
        Assert-Action Fail 'status Certification' Certification @($older) -Pending
        Assert-Action Fail 'status Certification' Certification @((New-Package '' 'areka-0.4.1.msixupload')) -Pending
        Assert-Action Fail 'status Certification' Certification $null -Pending
    }
    Test-Item 'row3-same-version-pending-delete' {
        Assert-Action Fail 'status Certification' Certification @((New-Package '0.4.10.0' 'areka-0.4.10.msixupload' PendingDelete), $older) -Pending
    }
    Test-Item 'row4-published' { Assert-Action Skip 'store: already published 0.4.10' Published @($older, $same) }
    Test-Item 'row5-newer-on-store' { Assert-Action Fail '0.4.11.0' Published @($same, $newer) }
    Test-Item 'row6-older-on-store' {
        Assert-Action Submit '' Published @($older)
        Assert-Action Submit '' Published @((New-Package '0.4.11.0' 'other.msix' PendingDelete), $older)
    }
    Test-Item 'row7-version-unreadable' {
        Assert-Action Fail 'cannot read' Published $null
        Assert-Action Fail 'cannot read' Published @()
        Assert-Action Fail 'cannot read' Published @((New-Package ''))
        Assert-Action Fail 'cannot read' Published @($older, (New-Package '0.4'))
        Assert-Action Fail 'cannot read' Published @((New-Package '0.4.99999999999.0'))
    }
    Test-Item 'missing-names' {
        Assert-Equal (Get-MissingNames @{}) ($STORE_ENV -join ' ')
        $values = @{}; foreach ($name in $STORE_ENV) { $values[$name] = 'made-up' }
        Assert-Equal (Get-MissingNames $values) ''
        $values.PARTNER_CENTER_SELLER_ID = ''; $values.STORE_PRODUCT_ID = ' '
        Assert-Equal (Get-MissingNames $values) 'PARTNER_CENTER_SELLER_ID STORE_PRODUCT_ID'
    }
    Test-Item 'not-store-json' {
        $app = '{"Id":"1","PendingApplicationSubmission":null,"LastPublishedApplicationSubmission":null}'
        $submission = '{"Id":"1","Status":"Published","ApplicationPackages":[]}'
        $null = ConvertFrom-StoreJson app $app
        $null = ConvertFrom-StoreJson submission $submission
        $common = '-1', '', 'null', '"text"', '[]', '{}', 'LEAK {', "[$app]", "[$submission]", '{"Id":"LEAK"}'
        $bad = @{
            app        = $common + $submission + $app.Replace('"1"', 'null')
            submission = $common + $app + $submission.Replace('[]', '["LEAK"]') + $submission.Replace('[]', '[null]')
        }
        foreach ($kind in $bad.Keys) {
            foreach ($text in $bad[$kind]) {
                $message = ''
                try { $null = ConvertFrom-StoreJson $kind $text } catch { $message = $_.Exception.Message }
                Assert-Equal $message "msstore did not return the JSON of the $kind"
            }
        }
    }
    Test-Item 'url-query' {
        Assert-Equal (Remove-UrlQuery 'PUT https://a.example/b?sig=LEAK&se=LEAK failed; see HTTP://c.example/d?x=LEAK') 'PUT https://a.example/b failed; see HTTP://c.example/d'
        Assert-Equal (Remove-UrlQuery "at https://a.example/lo`nng?sig=LE`nAK`nLEAK end") "at https://a.example/lo`nng end"
        Assert-Equal (Remove-UrlQuery 'really? https://a.example/b (why?)') 'really? https://a.example/b (why?)'
    }
    exit ($failed ? 1 : 0)
}

Write-Host 'FAIL store-submit: nothing was submitted; this script has no submit path, only -SelfTest' -ForegroundColor Red
exit 1
