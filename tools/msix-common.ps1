<#
.SYNOPSIS
  MSIX の包みの下回り（読み込み専用）: ConvertTo-MsixVersion（版の変換）・Get-RequiredRuntime（要る Windows App Runtime の名前と版）・Resolve-MsixIdentity（Identity の値を決めて検査する）・New-MsixManifest（雛形からマニフェストを作る）・New-MsixAssets（今のアイコンから絵 18 枚を書く）・ConvertFrom-MsixEntryName（.msix の項目の名前を復号する）・Test-MsixContent（.msix の中身を zip と突き合わせる）・Test-MsixManifest（.msix のマニフェストを読み戻して判定する）・Test-MsixBundle（束と提出用のファイルを読み戻して判定する）・Find-SdkTool（Windows SDK の道具を探す）・Read-MsixInfo（.msix か束の Identity と依存を読む）・Find-FrameworkFiles（依存のファイルを選ぶ）・Get-MissingFrameworks（足りない依存を返す）・Test-SandboxRun（Sandbox から写したログを判定する）・Read-WackReport（WACK の報告書を読む）。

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

# zip に在って .msix に入れない物。末尾が / の行はフォルダの全部。窓際のぱすたさんは zip だけに入れる（ストアの審査で絵が断られるおそれがある）
$MSIX_EXCLUDE   = @{
    x64   = @('areka-shiori-host.arm64.exe', 'areka-mcp-bridge.exe', 'ghost/pasta-in-windows/')
    arm64 = @('areka-mcp-bridge.exe', 'ghost/pasta-in-windows/')
}
function Test-MsixExcluded([string]$Name, [string]$Arch) {
    [bool]@($MSIX_EXCLUDE[$Arch] | Where-Object { $_.EndsWith('/') ? $Name.StartsWith($_, [StringComparison]::Ordinal) : $Name -ceq $_ })
}
$MSIX_FOOTPRINT = @('AppxManifest.xml', 'AppxBlockMap.xml', '[Content_Types].xml', 'resources.pri')

# .msix の項目の名前の % 符号化（UTF-8）を 1 回だけ復号し、区切りを / に揃える。
function ConvertFrom-MsixEntryName([string]$Name) { [Uri]::UnescapeDataString($Name).Replace('\', '/') }

# .msix の中身を、判定済みの zip と突き合わせる。否の文を全部返す（空なら合格・呼ぶ側は @() で包む）。読めないファイルは throw。
# M1＝項目の過不足・M2＝zip にもある項目のバイト・M3＝x64 に Arm の実行ファイルが無い。$AssetNames は Assets/ の付かない名前。
function Test-MsixContent([string]$MsixPath, [string]$ZipPath, [string]$Arch, [string[]]$AssetNames) {
    # .NET の例外は文を打ち切るだけなので、呼び手の設定によらず止める
    $ErrorActionPreference = 'Stop'
    if (-not $MSIX_EXCLUDE.ContainsKey($Arch)) { throw "unknown arch: $(Show-Ascii $Arch)" }
    $bad = [Collections.Generic.List[string]]::new()
    $msix = $zip = $null
    try {
        $zip = Get-ZipEntryMap $ZipPath
        $msix = Get-ZipEntryMap $MsixPath
        # 末尾が / の項目はフォルダ
        $files = @($zip.Map.Keys | Where-Object { -not $_.EndsWith('/') })
        if (-not $files) { $bad.Add('M1 the zip has no files') }
        $wanted = [Collections.Generic.HashSet[string]]::new([string[]](@($files | Where-Object { -not (Test-MsixExcluded $_ $Arch) }) +
                $MSIX_FOOTPRINT + @($AssetNames | ForEach-Object { "Assets/$_" })), [StringComparer]::Ordinal)
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)

        # .Map は同じ名前の項目を 1 つにまとめてしまうので、項目を直に回す
        foreach ($entry in $msix.Zip.Entries) {
            $name = ConvertFrom-MsixEntryName $entry.FullName
            $shown = Show-Ascii $name 0
            if (-not $seen.Add($name)) { $bad.Add("M1 entries with the same decoded name: $shown") }
            if (-not $wanted.Contains($name)) { $bad.Add("M1 unexpected entry: $shown") }
            elseif ($zip.Map.ContainsKey($name) -and
                -not [Linq.Enumerable]::SequenceEqual([byte[]](Read-ZipEntry $entry), [byte[]](Read-ZipEntry $zip.Map[$name]))) {
                $bad.Add("M2 bytes differ from the zip: $shown")
            }
            if ($Arch -eq 'x64' -and $name -match '\.(exe|dll)\z') {
                try {
                    $machine = (Read-PeInfo (Read-ZipEntry $entry)).Machine
                    if ($machine -in 0xAA64, 0x01C4) { $bad.Add(('M3 Arm machine type 0x{0:x4}: {1}' -f $machine, $shown)) }
                } catch { $bad.Add("M3 cannot read as PE: $shown") }
            }
        }
        $wanted | Where-Object { -not $seen.Contains($_) } | Sort-Object | ForEach-Object { $bad.Add("M1 entry missing: $(Show-Ascii $_ 0)") }
    } finally {
        foreach ($z in $msix, $zip) { if ($z) { $z.Zip.Dispose() } }
    }
    $bad.ToArray()
}

# .msix のマニフェストを読み戻し、判定 F1〜F7 の否の文を全部返す（空なら合格・呼ぶ側は @() で包む）。読めない .msix は throw、
# マニフェストが無いか XML でなければ F1 の否。$Expected は { Identity = { Name; Publisher; PublisherDisplayName }; Version; Arch; Runtime = { Name; Version } }。
function Test-MsixManifest([string]$MsixPath, [pscustomobject]$Expected) {
    # .NET の例外は文を打ち切るだけなので、呼び手の設定によらず止める
    $ErrorActionPreference = 'Stop'
    $msix = $null
    try {
        $msix = Get-ZipEntryMap $MsixPath
        $files = [Collections.Generic.HashSet[string]]::new([string[]]@($msix.Zip.Entries | ForEach-Object { ConvertFrom-MsixEntryName $_.FullName }), [StringComparer]::Ordinal)
        $entry = $msix.Map['AppxManifest.xml']
        if (-not $entry) { return 'F1 AppxManifest.xml is missing' }
        $bytes = Read-ZipEntry $entry
    } finally { if ($msix) { $msix.Zip.Dispose() } }
    $doc = [Xml.XmlDocument]::new()
    # XmlException の文は中身（Identity の値）を引くことがあるので、外へ出さない
    try { $doc.Load([IO.MemoryStream]::new($bytes)) } catch { return 'F1 AppxManifest.xml does not parse as XML' }

    $foundation = 'http://schemas.microsoft.com/appx/manifest/foundation/windows10'
    $uap = 'http://schemas.microsoft.com/appx/manifest/uap/windows10'
    $ns = [Xml.XmlNamespaceManager]::new($doc.NameTable)
    $ns.AddNamespace('m', $foundation)
    $ns.AddNamespace('uap', $uap)
    $ns.AddNamespace('uap5', "$uap/5")
    $nav = $doc.CreateNavigator()
    # $XPath に当たる節ごとに式 $Value の文字列を出す
    $read = { param($XPath, $Value) foreach ($n in $nav.Select($XPath, $ns)) { $n.Evaluate("string($Value)", $ns) } }

    $id = $Expected.Identity
    $vclibs = 'Microsoft.VCLibs.140.00.UWPDesktop'
    $element = 'concat(namespace-uri(), " ", local-name(), " ", @Name)'
    $alias = 'concat(ancestor::m:Application/@Executable, " > ", ancestor::uap5:Extension[@Category="windows.appExecutionAlias"]/@Executable, " > ", self::uap5:ExecutionAlias/@Alias)'
    # 名前・節・節から読む式・期待の並び（順は問わない）・値を文に出さない印
    $rows = @(
        , @('F1 Identity Name', '/m:Package/m:Identity', '@Name', $id.Name, $true)
        , @('F1 Identity Publisher', '/m:Package/m:Identity', '@Publisher', $id.Publisher, $true)
        , @('F1 Identity Version', '/m:Package/m:Identity', '@Version', $Expected.Version)
        , @('F1 Identity ProcessorArchitecture', '/m:Package/m:Identity', '@ProcessorArchitecture', $Expected.Arch)
        , @('F2 package display name', '/m:Package/m:Properties/m:DisplayName', '.', 'areka')
        , @('F2 app display name', '/m:Package/m:Applications/m:Application[1]/uap:VisualElements', '@DisplayName', 'areka')
        , @('F2 PublisherDisplayName', '/m:Package/m:Properties/m:PublisherDisplayName', '.', $id.PublisherDisplayName, $true)
        , @('F2 device family', '/m:Package/m:Dependencies/m:TargetDeviceFamily', '@Name', 'Windows.Desktop')
        , @('F2 OS minimum', '/m:Package/m:Dependencies/m:TargetDeviceFamily', '@MinVersion', '10.0.22000.0')
        , @('F2 languages', '/m:Package/m:Resources/m:Resource', '@Language', 'ja-JP')
        , @('F3 dependencies', '/m:Package/m:Dependencies/*[not(self::m:TargetDeviceFamily)]', $element,
            @("$foundation PackageDependency $($Expected.Runtime.Name)", "$foundation PackageDependency $vclibs"))
        , @('F3 runtime minimum version', "/m:Package/m:Dependencies/m:PackageDependency[@Name!='$vclibs']", '@MinVersion', $Expected.Runtime.Version)
        , @('F4 capabilities', '//*[local-name()="Capabilities"]/*', $element,
            @("$uap/3 Capability userNotificationListener", "$foundation/restrictedcapabilities Capability runFullTrust"))
        , @('F5 aliases', '//*[local-name()="ExecutionAlias"]', $alias, 'areka.exe > areka.exe > areka.exe')
        , @('F6 applications', '//*[local-name()="Application"]', '@Executable', 'areka.exe')
        , @('F6 visible apps', '//m:Application[not(uap:VisualElements/@AppListEntry="none")]', '@Executable', 'areka.exe')
    )
    foreach ($row in $rows) {
        $name, $xpath, $value, $want, $secret = $row
        $got = [string[]]@(& $read $xpath $value | Sort-Object)
        $want = [string[]]@($want | Sort-Object)
        # -ceq は幅の無い文字などを読み飛ばすので使わない
        if ([Linq.Enumerable]::SequenceEqual($got, $want)) { continue }
        $secret ? "${name}: differs from the expected value" : "${name}: got '$(Show-Ascii ($got -join ', ') 0)', expected '$(Show-Ascii ($want -join ', ') 0)'"
    }
    & $read '//@Executable | //@*[contains(local-name(), "Logo")] | //*[local-name()="Logo"]' '.' | ForEach-Object { $_.Replace('\', '/') } |
        Where-Object { -not $files.Contains($_) } | Sort-Object -Unique -CaseSensitive | ForEach-Object { "F7 file missing: $(Show-Ascii $_ 0)" }
}

# 束と提出用（.msixupload）を読み戻し、判定 B1〜B3 の否の文を全部返す（空なら合格・呼ぶ側は @() で包む）。読めないファイルは throw、
# 束のマニフェストが無いか XML でなければ B2 の否。$Expected は { Version = パッケージの版; MsixNames = 束に入れた .msix のファイル名 2 つ }。
function Test-MsixBundle([string]$BundlePath, [string]$UploadPath, [pscustomobject]$Expected) {
    # .NET の例外は文を打ち切るだけなので、呼び手の設定によらず止める
    $ErrorActionPreference = 'Stop'
    # -ceq は幅の無い文字などを読み飛ばすので、並びは SequenceEqual で比べる
    $differ = {
        param($Check, [string[]]$Got, [string[]]$Want)
        $Got = [string[]]@($Got | Sort-Object); $Want = [string[]]@($Want | Sort-Object)
        if (-not [Linq.Enumerable]::SequenceEqual($Got, $Want)) {
            "${Check}: got '$(Show-Ascii ($Got -join ', ') 0)', expected '$(Show-Ascii ($Want -join ', ') 0)'"
        }
    }
    $inside = 'AppxMetadata/AppxBundleManifest.xml'
    $bytes = $null
    $bundle = $upload = $null
    try {
        $bundle = Get-ZipEntryMap $BundlePath
        $msix = @($bundle.Zip.Entries | ForEach-Object { ConvertFrom-MsixEntryName $_.FullName } | Where-Object { $_ -like '*.msix' })
        & $differ 'B1 .msix in the bundle' $msix $Expected.MsixNames
        if ($bundle.Map[$inside]) { $bytes = Read-ZipEntry $bundle.Map[$inside] }

        $upload = Get-ZipEntryMap $UploadPath
        $name = Split-Path -Leaf $BundlePath
        $names = @($upload.Zip.Entries | ForEach-Object { ConvertFrom-MsixEntryName $_.FullName })
        $b3 = @(& $differ 'B3 upload entries' $names $name)
        # 束は約 100 MB なので、どちらもメモリに載せずにハッシュで比べる
        foreach ($entry in $upload.Zip.Entries) {
            if (-not [string]::Equals((ConvertFrom-MsixEntryName $entry.FullName), $name, [StringComparison]::Ordinal)) { continue }
            $a = $entry.Open()
            try {
                $f = [IO.File]::OpenRead($BundlePath)
                try {
                    if (-not [Linq.Enumerable]::SequenceEqual([Security.Cryptography.SHA256]::HashData($a), [Security.Cryptography.SHA256]::HashData($f))) {
                        $b3 += 'B3 bytes differ from the bundle'
                    }
                } finally { $f.Dispose() }
            } finally { $a.Dispose() }
        }
    } finally {
        foreach ($z in $bundle, $upload) { if ($z) { $z.Zip.Dispose() } }
    }

    if ($null -eq $bytes) { "B2 $inside is missing" }
    else {
        $doc = [Xml.XmlDocument]::new()
        # XmlException の文は中身（Identity の値）を引くことがあるので、外へ出さない
        try { $doc.Load([IO.MemoryStream]::new($bytes)) } catch { $doc = $null }
        if (-not $doc) { "B2 $inside does not parse as XML" }
        else {
            $ns = [Xml.XmlNamespaceManager]::new($doc.NameTable)
            $ns.AddNamespace('b', 'http://schemas.microsoft.com/appx/2013/bundle')
            & $differ 'B2 Identity Version' @($doc.SelectNodes('/b:Bundle/b:Identity/@Version', $ns).Value) $Expected.Version
            # Type を省いた Package はスキーマの既定で resource になる
            $packages = @($doc.SelectNodes('/b:Bundle/b:Packages/b:Package', $ns) |
                    ForEach-Object { "$($_.GetAttribute('Type')) $($_.GetAttribute('Architecture'))" })
            & $differ 'B2 packages' $packages @('application x64', 'application arm64')
        }
    }
    $b3
}

# Windows SDK の道具（makeappx.exe・makepri.exe・signtool.exe）のうち、今の機械の CPU 種別で版の一番新しい物のパス。無ければ $null。
function Find-SdkTool([string]$Exe, [string]$KitsRoot = "$([Environment]::GetFolderPath('ProgramFilesX86'))\Windows Kits\10") {
    $arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
    Get-ChildItem -LiteralPath (Join-Path $KitsRoot 'bin') -Directory -ErrorAction Ignore |
        Where-Object { $_.Name -as [version] } | Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "$arch\$Exe" } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}

# .msix・.appx・束の Identity と依存を読む。戻りは { Name; Publisher; Version; Archs; Signed; Dependencies = { Name; MinVersion }[] }。
# 束は $Arch の .msix を開いて読む。束に $Arch が無ければ Dependencies は空なので、呼ぶ側は Archs を見る。読めなければ throw。
function Read-MsixInfo([string]$Path, [string]$Arch) {
    # .NET の例外は文を打ち切るだけなので、呼び手の設定によらず止める
    $ErrorActionPreference = 'Stop'
    $load = {
        param($Entry, $Name)
        if (-not $Entry) { throw "$Name is missing" }
        $bytes = Read-ZipEntry $Entry
        $doc = [Xml.XmlDocument]::new()
        # XmlException の文は中身（Identity の値）を引くことがあるので、外へ出さない
        try { $doc.Load([IO.MemoryStream]::new($bytes)) } catch { throw "$Name does not parse as XML" }
        $doc
    }
    $version = { param($Text) ($Text -as [version]) ?? $(throw "bad version '$(Show-Ascii $Text)' in the manifest") }
    $msix = $inner = $null
    try {
        $msix = Get-ZipEntryMap $Path
        $signed = $msix.Map.ContainsKey('AppxSignature.p7x')
        $bundle = $msix.Map['AppxMetadata/AppxBundleManifest.xml']
        if ($bundle) {
            $doc = & $load $bundle 'AppxBundleManifest.xml'
            $packages = @($doc.SelectNodes('/*/*[local-name()="Packages"]/*[local-name()="Package"][@Type="application"]'))
            $archs = @($packages | ForEach-Object { $_.GetAttribute('Architecture') })
            $package = $packages | Where-Object { $_.GetAttribute('Architecture') -eq $Arch } | Select-Object -First 1
            if ($package) {
                $file = $package.GetAttribute('FileName').Replace('\', '/')
                $entry = $msix.Zip.Entries | Where-Object { [string]::Equals((ConvertFrom-MsixEntryName $_.FullName), $file, [StringComparison]::Ordinal) } | Select-Object -First 1
                if (-not $entry) { throw "$(Show-Ascii $file) is missing from the bundle" }
                $inner = [IO.Compression.ZipArchive]::new([IO.MemoryStream]::new((Read-ZipEntry $entry)))
                $doc = & $load $inner.GetEntry('AppxManifest.xml') 'AppxManifest.xml'
            }
        } else {
            $doc = & $load $msix.Map['AppxManifest.xml'] 'AppxManifest.xml'
            $archs = @($doc.SelectNodes('/*/*[local-name()="Identity"]') | ForEach-Object { $_.GetAttribute('ProcessorArchitecture') })
        }
    } finally {
        if ($inner) { $inner.Dispose() }
        if ($msix) { $msix.Zip.Dispose() }
    }
    $id = $doc.SelectSingleNode('/*/*[local-name()="Identity"]')
    if (-not $id) { throw 'the manifest has no Identity' }
    [pscustomobject]@{
        Name         = $id.GetAttribute('Name')
        Publisher    = $id.GetAttribute('Publisher')
        Version      = & $version $id.GetAttribute('Version')
        # CPU 種別を省いたパッケージは、スキーマの既定で neutral になる
        Archs        = [string[]]@($archs | ForEach-Object { $_ ? $_ : 'neutral' })
        Signed       = $signed
        Dependencies = @($doc.SelectNodes('/*/*[local-name()="Dependencies"]/*[local-name()="PackageDependency"]') |
                ForEach-Object { [pscustomobject]@{ Name = $_.GetAttribute('Name'); MinVersion = & $version $_.GetAttribute('MinVersion') } })
    }
}

# 依存ごとに、名前と CPU 種別が同じで版が足りるファイルのうち一番新しい物を選ぶ。戻りは依存の名前 → パスの表で、無い依存は入らない。
# $Folder は下の階層まで見て、ファイルの名前でなくマニフェストで見分ける。読めないファイルは名前を印字して飛ばす。
function Find-FrameworkFiles([string]$Folder, [object[]]$Dependencies, [string]$Arch) {
    $ErrorActionPreference = 'Stop'
    if (-not (Test-Path -LiteralPath $Folder -PathType Container)) { throw "dependency folder not found: $(Show-Ascii $Folder 0)" }
    $packages = @(foreach ($f in Get-ChildItem -LiteralPath $Folder -Recurse -File | Where-Object Extension -In '.msix', '.appx') {
            try { [pscustomobject]@{ Path = $f.FullName; Info = Read-MsixInfo $f.FullName $Arch } }
            catch { Write-Host "WARN skipped unreadable package $(Show-Ascii $f.Name 0): $(Show-Ascii $_.Exception.GetBaseException().Message)" }
        })
    $files = @{}
    foreach ($d in $Dependencies) {
        $best = $packages | Where-Object {
            [string]::Equals($_.Info.Name, $d.Name, [StringComparison]::Ordinal) -and $Arch -in $_.Info.Archs -and $_.Info.Version -ge $d.MinVersion
        } | Sort-Object { $_.Info.Version } -Descending | Select-Object -First 1
        if ($best) { $files[$d.Name] = $best.Path }
    }
    $files
}

# Find-FrameworkFiles の結果 $Files にも、入っている物 $Installed（{ Name; Arch; Version } の並び）にも無い依存を { Name; MinVersion } で返す（呼ぶ側は @() で包む）。
function Get-MissingFrameworks([object[]]$Dependencies, [hashtable]$Files, [object[]]$Installed, [string]$Arch) {
    foreach ($d in $Dependencies) {
        $enough = $Installed | Where-Object {
            $_ -and [string]::Equals($_.Name, $d.Name, [StringComparison]::Ordinal) -and $_.Arch -eq $Arch -and [version]$_.Version -ge $d.MinVersion
        }
        if (-not $Files.ContainsKey($d.Name) -and -not $enough) { $d }
    }
}

# Sandbox から写したログを、起動の確認と同じ Test-RunLog で判定し、3 つの条件の行だけを返す。
function Test-SandboxRun([AllowEmptyString()][string]$LogText) {
    Test-RunLog $LogText 0 $false | Where-Object Name -In 'ghost window opened', 'talk started', 'no SHIORI connection failure'
}

# WACK の報告書を読む。戻りは { Overall; Items = { Result; Name; Messages[] }[] }。全体の結果を読めなければ throw。
# 全体が WARNING でも FAIL の項目が在りうるので、項目は合格の物も含めて全部返す。
function Read-WackReport([string]$XmlText) {
    $doc = [Xml.XmlDocument]::new()
    # XmlException の文は中身（パスなど）を引くことがあるので、外へ出さない
    try { $doc.LoadXml($XmlText.TrimStart([char]0xFEFF)) } catch { throw 'the WACK report does not parse as XML' }
    $overall = $doc.SelectSingleNode('/REPORT/@OVERALL_RESULT')?.Value
    if ([string]::IsNullOrWhiteSpace($overall)) { throw 'the WACK report has no overall result' }
    [pscustomobject]@{
        Overall = $overall
        Items   = @($doc.SelectNodes('/REPORT/REQUIREMENTS/REQUIREMENT/TEST') | ForEach-Object {
                [pscustomobject]@{
                    Result   = $_.SelectSingleNode('RESULT')?.InnerText
                    Name     = $_.GetAttribute('NAME')
                    Messages = @($_.SelectNodes('MESSAGES/MESSAGE/@TEXT') | ForEach-Object Value)
                }
            })
    }
}
