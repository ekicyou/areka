<#
.SYNOPSIS
  ストアの今の申請を読んで、その版の MSIX を提出するかを決め、要るときだけ msstore で提出する。

.DESCRIPTION
  順に行い、1 つ失敗したらそこで終わる。
    1. 値の確かめ: 下の 5 つの環境変数と、3 つの引数
    2. msstore reconfigure で資格情報を設定する
    3. msstore apps get と submission get で、今の申請を読む
    4. Get-StoreAction の表で決める（上から順に当てる）。書きかけの申請と、ほかの版の申請には触らない
    5. 提出するときだけ msstore publish を呼ぶ。認定の結果は待たない
  読む環境変数（読んだ後、このプロセスから消す）:
    PARTNER_CENTER_TENANT_ID・PARTNER_CENTER_SELLER_ID・PARTNER_CENTER_CLIENT_ID・PARTNER_CENTER_CLIENT_SECRET・
    STORE_PRODUCT_ID

  結果は 1 行で印字し、GITHUB_STEP_SUMMARY が在ればそのファイルにも足す:
    store: submitted <版>
    store: already in progress <版> (<状態>)
    store: already published <版>
    FAIL store-submit: <理由>
  msstore の標準出力は、期限つきで書き込める URL を含むので印字しない。失敗のときに、標準エラーの末尾を出す。
  その前に次の物を消す:
    表の行（申請のエラーなど。捨てたことと、詳細が Partner Center に在ることを出す）・5 つの値・
    apps get が返したパッケージの名前と発行者・URL の ? より後ろ
  終了コード: 0 提出した・すでに提出か公開が済んでいる／1 失敗／3 値が足りないか引数が不正（知らない引数は 1）

  -SelfTest はネットも msstore も使わない。1 項目 1 行:
    ok selftest <名前>  /  FAIL selftest <名前>: <理由>
  終了コード: 0 全部通った／1 失敗

.PARAMETER Version
  提出する areka の版 X.Y.Z（v を付けない）。

.PARAMETER Package
  提出する .msixupload のファイル。

.PARAMETER Msstore
  msstore.exe のファイル。

.EXAMPLE
  pwsh -NoProfile -File tools/store-submit.ps1 -Version 0.4.2 -Package areka-0.4.2.msixupload -Msstore msstore/msstore.exe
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
function Remove-UrlQuery([string]$Text) {
    $scheme = 'https'.ToCharArray() -join '[\r\n]*' -replace 's\z', 's?[\r\n]*:[\r\n]*/[\r\n]*/'
    $Text -replace "($scheme[^?\x20\t]*)\?[^\x20\t]*", '$1'
}

# 外の道具が書いた文から、端末の色の指示・$Secrets の値・URL の ? より後ろを消す。値は、折り返しで途中に空白か改行が
# 入った形と、URL 用に符号化した形も消す。切り詰める前の全文に当てる（切った後だと、値の一部が残る）
function Protect-Text([string]$Text, [string[]]$Secrets) {
    $Text = $Text -replace '\x1b(\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\))'
    $forms = $Secrets | ForEach-Object { $_; [Uri]::EscapeDataString($_) } | ForEach-Object { $_ -replace '\s' } |
        Where-Object { $_ } | Sort-Object Length -Descending
    $patterns = $forms | ForEach-Object { ($_.ToCharArray() | ForEach-Object { [regex]::Escape($_) }) -join '\s*' }
    if ($patterns) { $Text = $Text -replace ($patterns -join '|'), '***' }
    Remove-UrlQuery $Text
}

# アプリの JSON から、記録に出さないパッケージの名前と発行者を返す
function Get-IdentityValues([System.Collections.IDictionary]$App) {
    'PackageIdentityName', 'PublisherName', 'PackageFamilyName' | ForEach-Object { $App[$_] } | Where-Object { $_ }
}

# 標準エラーの末尾を 1 行にして返す（頭に ": " が付く）。何も無ければ空。
# 表の行は、罫線を含む行ごと捨てる。セルの中で折り返した値は罫線と空白で分かれ、Protect-Text では消せない
function Get-ErrorTail([string[]]$Lines, [string[]]$Secrets) {
    $kept = @($Lines -notmatch '[\u2500-\u257F]')
    $text = ((Protect-Text ($kept -join "`n") $Secrets) -replace '\s+', ' ').Trim()
    if ($text.Length -gt 500) { $text = '...' + $text.Substring($text.Length - 500) }
    if ($kept.Count -lt $Lines.Count) { $text = "$text (a table was omitted; its details are in Partner Center)".Trim() }
    $text ? ": $text" : ''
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
        Assert-Equal (Remove-UrlQuery "uri='ht`ntps:/`r`n/a.example/b?sig=LEAK end") "uri='ht`ntps:/`r`n/a.example/b end"
        Assert-Equal (Remove-UrlQuery 'really? https://a.example/b (why?)') 'really? https://a.example/b (why?)'
    }
    Test-Item 'protect-text' {
        $secrets = 'ab+c/1', 'ab+c/12', '9XYZ', ' '
        Assert-Equal (Protect-Text 'one two' @('one', 'two')) '*** ***'
        Assert-Equal (Protect-Text "x ab+c/12 AB+`n  c/1 ab%2Bc%2F1 9x`r`nyz end" $secrets) 'x *** *** *** *** end'
        Assert-Equal (Protect-Text "`e[31m9X`e[0mYZ`e[0m https://a.example/9XYZ?sig=LE`nAK end" $secrets) '*** https://a.example/*** end'
        Assert-Equal (Protect-Text 'a b' @()) 'a b'
    }
    Test-Item 'identity-values' {
        $app = @{ PackageIdentityName = '1Fake.Id'; PublisherName = 'CN=Fake Pub'; PackageFamilyName = '1Fake.Id_abc' }
        Assert-Equal (Protect-Text "1fake.Id_abc 1Fake.`nId CN=Fake`nPub end" (Get-IdentityValues $app)) '*** *** *** end'
        Assert-Equal @(Get-IdentityValues @{ PublisherName = ''; PackageFamilyName = $null }).Count 0
    }
    Test-Item 'error-tail' {
        $omitted = '(a table was omitted; its details are in Partner Center)'
        $border = "`u{250C}`u{2500}`u{252C}`u{2500}`u{2510}"
        $productId = "`u{2502} 1/2 `u{2502} https://a.example/9X `u{2502}", "`u{2502}     `u{2502} YZ/submissions/1    `u{2502}"
        $query = "`u{2502} Upload `u{2502} https://a.example/b?sig=LE `u{2502}", "`u{2502}        `u{2502} AK&se=LEAK                 `u{2502}"
        foreach ($rows in $productId, $query, @("Details `u{2502} expected: CN=Fake")) {
            Assert-Equal (Get-ErrorTail (@('Errors', $border) + $rows + 'failed.') @('9XYZ')) ": Errors failed. $omitted"
        }
        Assert-Equal (Get-ErrorTail @($border) @()) ": $omitted"
        Assert-Equal (Get-ErrorTail (@($border) + 'x' * 600) @()) ": ...$('x' * 500) $omitted"
        Assert-Equal (Get-ErrorTail @('one', 'two') @()) ': one two'
        Assert-Equal (Get-ErrorTail @() @()) ''
    }
    exit ($failed ? 1 : 0)
}

# =============================================================================
# 提出
# =============================================================================
$values = @{}
foreach ($name in $STORE_ENV) { $values[$name] = [Environment]::GetEnvironmentVariable($name) }
# msstore には引数で渡すので、子のプロセスの環境には残さない
$STORE_ENV | ForEach-Object { Remove-Item "Env:$_" -ErrorAction Ignore }
$secrets = @($values.Values)

function Exit-Result([int]$Code, [string]$Line) {
    Write-Host $Line -ForegroundColor ($Code ? 'Red' : 'Green')
    if ($env:GITHUB_STEP_SUMMARY) { [IO.File]::AppendAllText($env:GITHUB_STEP_SUMMARY, "$Line`n", [Text.UTF8Encoding]::new($false)) }
    exit $Code
}

function Exit-Failure([int]$Code, [string]$Message) {
    Exit-Result $Code "FAIL store-submit: $(Show-Ascii (Protect-Text $Message $secrets) 0)"
}

# $What は失敗の文に出す名前。引数は資格情報を含むので、文に出さない
function Invoke-Msstore([string]$What, [string[]]$Arguments) {
    $r = Invoke-Utf8Child $msstoreFile $Arguments
    if ($r.Code) { throw "msstore $What exited with code $($r.Code)$(Get-ErrorTail $r.ErrLines $secrets)" }
    $r
}

function Read-Store([string]$Kind, [string]$What, [string[]]$Arguments) {
    $r = Invoke-Msstore $What $Arguments
    try { ConvertFrom-StoreJson $Kind $r.Out } catch { throw "$($_.Exception.Message)$(Get-ErrorTail $r.ErrLines $secrets)" }
}

$missing = @(Get-MissingNames $values)
if ($missing) { Exit-Failure 3 "missing values: $($missing -join ', ')" }
try { $null = ConvertTo-MsixVersion $Version } catch { Exit-Failure 3 $_.Exception.Message }
foreach ($name in 'Package', 'Msstore') {
    $path = Get-Variable $name -ValueOnly
    if (-not $path -or -not (Test-Path -LiteralPath $path -PathType Leaf)) { Exit-Failure 3 "-$name is not a file: $path" }
}

try {
    $packageFile = Convert-Path -LiteralPath $Package
    $msstoreFile = Convert-Path -LiteralPath $Msstore
    $product = $values.STORE_PRODUCT_ID

    $null = Invoke-Msstore 'reconfigure' @('reconfigure', '--tenantId', $values.PARTNER_CENTER_TENANT_ID, '--sellerId', $values.PARTNER_CENTER_SELLER_ID,
        '--clientId', $values.PARTNER_CENTER_CLIENT_ID, '--clientSecret', $values.PARTNER_CENTER_CLIENT_SECRET)
    $app = Read-Store app 'apps get' @('apps', 'get', $product)
    $secrets += @(Get-IdentityValues $app)
    $submission = Read-Store submission 'submission get' @('submission', 'get', $product)
    $action = Get-StoreAction $app $submission $Version
    # --replacePackages が無いと、msstore が古い物を外しきらないことがある
    if ($action.Action -eq 'Submit') {
        $null = Invoke-Msstore 'publish' @('publish', $packageFile, '--appId', $product, '--replacePackages', '--uploadTimeout', '1800')
    }
} catch { Exit-Failure 1 $_.Exception.Message }

switch ($action.Action) {
    'Submit' { Exit-Result 0 "store: submitted $Version" }
    'Skip' { Exit-Result 0 $action.Message }
    default { Exit-Failure 1 $action.Message }
}
