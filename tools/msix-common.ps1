<#
.SYNOPSIS
  MSIX の包みの下回り（読み込み専用）: ConvertTo-MsixVersion（版の変換）・Get-RequiredRuntime（要る Windows App Runtime の名前と版）・Resolve-MsixIdentity（Identity の値を決めて検査する）・New-MsixManifest（雛形からマニフェストを作る）・New-MsixAssets（今のアイコンから絵 18 枚を書く）。

.DESCRIPTION
  読み込み用（. で読み込む）。単独で回しても何もしない。
    . (Join-Path $PSScriptRoot 'msix-common.ps1')   # tools/ のスクリプトから

  要る Windows App Runtime の版だけを得る（MSIX は作らない・リポジトリの根から）:
    pwsh -NoProfile -Command '. ./tools/msix-common.ps1; (Get-RequiredRuntime).Version'

  package-common.ps1（と、その先の tool-common.ps1）も読み込む。定義のほかは何もしない。
#>

#Requires -Version 7.3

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

$MSIX_DEV_IDENTITY = @{ Name = 'areka.LocalDev'; Publisher = 'CN=areka-localdev'; PublisherDisplayName = 'areka (local dev)' }

# Windows SDK の AppxManifestTypes.xsd の ST_Publisher_2010_v2 のパターンそのまま。
$MSIX_PUBLISHER_PATTERN = '(CN|L|O|OU|E|C|S|STREET|T|G|I|SN|DC|SERIALNUMBER|Description|PostalCode|POBox|Phone|X21Address|dnQualifier|(OID\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))+))=(([^,+="<>#;])+|".*")(, ((CN|L|O|OU|E|C|S|STREET|T|G|I|SN|DC|SERIALNUMBER|Description|PostalCode|POBox|Phone|X21Address|dnQualifier|(OID\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))+))=(([^,+="<>#;])+|".*")))*'
# ".*" が組の区切りをまたげるので、後戻りする照合だと長い不正な値で終わらない。
$MSIX_PUBLISHER_REGEX = [regex]::new("\A(?:$MSIX_PUBLISHER_PATTERN)\z", [Text.RegularExpressions.RegexOptions]::NonBacktracking)

# Identity の 3 つの値を引数（$Given）、環境変数（$EnvValues）、手元用の順で決めて検査する。
# 戻りは { Error; Kind; Name; Publisher; PublisherDisplayName }。通れば Error は $null。Error は値の名前だけを挙げる。
# Kind は決まった値で見る: Name と Publisher がどちらも手元用と同じなら（渡された値でも）'localdev'、ほかは 'store'。
function Resolve-MsixIdentity([hashtable]$Given, [hashtable]$EnvValues) {
    $keys = 'Name', 'Publisher', 'PublisherDisplayName'
    $result = [pscustomobject]@{ Error = $null; Kind = $null; Name = $null; Publisher = $null; PublisherDisplayName = $null }
    $fail = { param($Why, $Names) $result.Error = "MSIX identity: ${Why}: $($Names -join ', ')"; $result }

    $empty = @($keys | Where-Object { $Given.ContainsKey($_) -and [string]::IsNullOrWhiteSpace($Given[$_]) })
    if ($empty) { return & $fail 'empty argument' $empty }

    $values = @{}
    foreach ($k in $keys) {
        if ($Given.ContainsKey($k)) { $values[$k] = [string]$Given[$k] }
        elseif ($EnvValues[$k]) { $values[$k] = [string]$EnvValues[$k] }
    }
    if ($values.Count -eq 0) { $values = $MSIX_DEV_IDENTITY }
    $missing = @($keys | Where-Object { -not $values.ContainsKey($_) })
    if ($missing) { return & $fail 'missing value' $missing }

    # 前後の空白を断るのは、スキーマの ST_NonEmptyString の決まり
    $valid = @{
        Name                 = $values.Name -cmatch '\A[-.A-Za-z0-9]{3,50}\z'
        Publisher            = $values.Publisher.Length -le 8192 -and $values.Publisher -cnotmatch '\p{Cc}|\A | \z' -and
        $MSIX_PUBLISHER_REGEX.IsMatch($values.Publisher)
        PublisherDisplayName = $values.PublisherDisplayName.Length -le 256 -and $values.PublisherDisplayName -cmatch '\A(?! )\P{Cc}+(?<! )\z'
    }
    $bad = @($keys | Where-Object { -not $valid[$_] })
    if ($bad) { return & $fail 'bad form' $bad }

    $isDev = $values.Name -eq $MSIX_DEV_IDENTITY.Name -and $values.Publisher -eq $MSIX_DEV_IDENTITY.Publisher
    $result.Kind = $isDev ? 'localdev' : 'store'
    foreach ($k in $keys) { $result.$k = $values[$k] }
    $result
}

# 雛形の印 {{…}} を全部差し替えた XML の文字列を返す。知らない印や対にならない波括弧が在るか、XML として読めなければ throw。
function New-MsixManifest([string]$Template, [pscustomobject]$Identity, [string]$Version, [string]$Arch, [pscustomobject]$Runtime) {
    $values = @{
        NAME                   = $Identity.Name
        PUBLISHER              = $Identity.Publisher
        PUBLISHER_DISPLAY_NAME = $Identity.PublisherDisplayName
        VERSION                = $Version
        ARCH                   = $Arch
        RUNTIME_NAME           = $Runtime.Name
        RUNTIME_VERSION        = $Runtime.Version
    }
    # 印の調べは差し替えの前に雛形だけを見る（差し替え中の throw は OS の言語の文に包まれる）
    $mark = '\{\{([^{}]*)\}\}|\{\{|\}\}'
    foreach ($m in [regex]::Matches($Template, $mark)) {
        if ($m.Groups[1].Value -cnotin $values.Keys) { throw "manifest template: unknown or broken placeholder $(Show-Ascii $m.Value)" }
    }
    # 雛形を 1 回だけなめるので、値の中の {{…}} や $1 はそのまま入る
    $text = [regex]::Replace($Template, $mark, [Text.RegularExpressions.MatchEvaluator] {
            param($m)
            [Security.SecurityElement]::Escape($values[$m.Groups[1].Value])
        })
    # XmlException の文は中身（Identity の値）を引くことがあるので、外へ出さない
    try { [Xml.XmlDocument]::new().LoadXml($text) } catch { throw 'manifest: the result does not parse as XML' }
    $text
}

# MSIX の絵 18 枚を $AssetsDir（無ければ作る）に書き、ファイル名の一覧を返す。どちらも絶対パス。
function New-MsixAssets([string]$IconDir, [string]$AssetsDir) {
    # .NET の例外は文を打ち切るだけなので、呼び手の設定によらず止める
    $ErrorActionPreference = 'Stop'
    $scaled = [ordered]@{ 'Square44x44Logo.png' = 44; 'Square150x150Logo.png' = 150; 'StoreLogo.png' = 50 }
    $copied = [ordered]@{}
    foreach ($n in 16, 24, 32, 48, 256) {
        foreach ($q in '', '_altform-unplated', '_altform-lightunplated') { $copied["Square44x44Logo.targetsize-$n$q.png"] = "app-$n.png" }
    }
    $missing = @(@('app.png') + @($copied.Values) | Select-Object -Unique |
            Where-Object { -not (Test-Path -LiteralPath (Join-Path $IconDir $_) -PathType Leaf) })
    if ($missing) { throw "icon source missing: $($missing -join ', ')" }

    $null = [IO.Directory]::CreateDirectory($AssetsDir)
    foreach ($name in $scaled.Keys) { Save-ScaledPng (Join-Path $IconDir 'app.png') $scaled[$name] (Join-Path $AssetsDir $name) }
    foreach ($name in $copied.Keys) { [IO.File]::Copy((Join-Path $IconDir $copied[$name]), (Join-Path $AssetsDir $name), $true) }
    @($scaled.Keys) + @($copied.Keys)
}
