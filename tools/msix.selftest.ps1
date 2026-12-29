<#
.SYNOPSIS
  Self-test items of the functions of tools/msix-common.ps1, as the table $msixChecks.

.DESCRIPTION
  pwsh -NoProfile -File tools/package.ps1 -SelfTest

  Dot-sourced by package.selftest.ps1, which adds the table to its own checks and runs them
  (never run on its own). Uses Assert of package.selftest.ps1. ASCII only.
#>

function Assert-Throws([scriptblock]$Body, [string]$Pattern, [string]$What) {
    $message = $null
    try { $null = & $Body } catch { $message = $_.Exception.Message }
    Assert ($null -ne $message) "${What}: did not throw"
    Assert ($message -cmatch $Pattern) "${What}: threw '$message'"
    Assert ($message -cnotmatch '[^\x20-\x7E]') "${What}: message is not printable ASCII"
}

# A failed result: names every $Named, and neither an $Unnamed name nor any of the $Values.
function Assert-IdentityError($Result, [string[]]$Named, [string[]]$Unnamed, [string[]]$Values) {
    $e = $Result.Error
    Assert ($e -is [string]) 'no error'
    Assert ($e -cnotmatch '[^\x20-\x7E]') 'error is not printable ASCII'
    # Argument and variable names (-MsixName and the like) do not count.
    foreach ($n in $Named) { Assert ($e -cmatch "(?<![-\w])$n\b") "'$e' does not name $n" }
    foreach ($n in $Unnamed) { Assert ($e -cnotmatch "(?<![-\w])$n\b") "'$e' names $n" }
    foreach ($v in $Values) { Assert (-not $e.Contains($v)) "'$e' contains a value" }
}

# Manifest text from the real template and the Runtime read from the real Rust sources.
function New-TestManifest([hashtable]$Identity = $MSIX_DEV_IDENTITY, [string]$Arch = 'x64', [string]$Template) {
    if (-not $PSBoundParameters.ContainsKey('Template')) {
        $Template = [IO.File]::ReadAllText((Join-Path (Split-Path -Parent $PSScriptRoot) 'dist/msix/AppxManifest.template.xml'))
    }
    New-MsixManifest $Template ([pscustomobject]$Identity) '1.2.3.0' $Arch (Get-RequiredRuntime)
}

function Read-TestManifest([string]$Text) {
    $doc = [Xml.XmlDocument]::new()
    $doc.LoadXml($Text)
    $ns = [Xml.XmlNamespaceManager]::new($doc.NameTable)
    $ns.AddNamespace('m', 'http://schemas.microsoft.com/appx/manifest/foundation/windows10')
    $ns.AddNamespace('uap', 'http://schemas.microsoft.com/appx/manifest/uap/windows10')
    # Returns the matched values (attribute value or element text) in order.
    { param($XPath) $doc.SelectNodes($XPath, $ns) | ForEach-Object { $_ -is [Xml.XmlAttribute] ? $_.Value : $_.InnerText } }.GetNewClosure()
}

# Builds a zip and the .msix made from it, lets $Mutate change the two entry tables ($zip, $msix), and returns the
# failures joined with ' | '.
function Get-MsixContentFails([scriptblock]$Mutate = {}, [string]$Arch = 'x64') {
    $bytes = { param($t) , [Text.Encoding]::ASCII.GetBytes($t) }
    $zip = [ordered]@{
        'areka.exe'                                                = New-Pe ($Arch -eq 'x64' ? 0x8664 : 0xAA64) $true @('KERNEL32.dll')
        'areka-shiori-host.x86.exe'                                = New-Pe 0x014c $false @('KERNEL32.dll')
        'areka-shiori-host.arm64.exe'                              = New-Pe 0xAA64 $true @('KERNEL32.dll')
        'areka-mcp-bridge.exe'                                     = New-Pe ($Arch -eq 'x64' ? 0x8664 : 0xAA64) $true @('KERNEL32.dll')
        'README.txt'                                               = & $bytes 'readme'
        'ghost/pasta-in-windows/install.txt'                       = & $bytes 'pasta'
        "ghost/a (1)+b/100%25 `u{982C}`u{5DEE}`u{5206}.pdn"        = & $bytes 'pdn'
        'ghost/empty/'                                             = [byte[]]@()
    }
    $msix = [ordered]@{
        'areka.exe'                                                = $zip['areka.exe']
        'areka-shiori-host.x86.exe'                                = $zip['areka-shiori-host.x86.exe']
        'README.txt'                                               = $zip['README.txt']
        'ghost/a%20%281%29+b/100%2525%20%E9%A0%AC%E5%B7%AE%E5%88%86.pdn' = & $bytes 'pdn'
        'Assets/Logo.png'                                          = & $bytes 'png'
    }
    foreach ($n in 'AppxManifest.xml', 'AppxBlockMap.xml', '[Content_Types].xml', 'resources.pri') { $msix[$n] = & $bytes $n }
    if ($Arch -eq 'arm64') { $msix['areka-shiori-host.arm64.exe'] = $zip['areka-shiori-host.arm64.exe'] }
    . $Mutate
    $path = Join-Path $base "msix-content-$([guid]::NewGuid())"
    New-Zip "$path.zip" $zip
    New-Zip "$path.msix" $msix
    $fails = @(Test-MsixContent "$path.msix" "$path.zip" $Arch @('Logo.png'))
    foreach ($f in $fails) { Assert ($f -is [string] -and $f -cmatch '\A[\x20-\x7E]+\z') "not a printable ASCII string: $(Show-Ascii "$f")" }
    $fails -join ' | '
}

# Puts a manifest from the real template into a fake .msix with the files it points at, applies $Swaps (from, to, from,
# to, ...; each "from" must be in the text exactly once), leaves out the entries $Without, and returns the failures.
function Get-MsixManifestFails([string[]]$Swaps = @(), [string[]]$Without = @(), [string]$Arch = 'x64', [hashtable]$Identity = $MSIX_DEV_IDENTITY, [hashtable]$ExpectedIdentity = $Identity) {
    $text = New-TestManifest $Identity $Arch
    for ($i = 0; $i -lt $Swaps.Count; $i += 2) {
        Assert ($text.Split($Swaps[$i]).Count -eq 2) "not in the manifest exactly once: $($Swaps[$i])"
        $text = $text.Replace($Swaps[$i], $Swaps[$i + 1])
    }
    $entries = [ordered]@{ 'AppxManifest.xml' = [Text.Encoding]::UTF8.GetBytes($text) }
    foreach ($n in 'areka.exe', 'Assets/StoreLogo.png', 'Assets/Square150x150Logo.png', 'Assets/Square44x44Logo%2Epng') {
        $entries[$n] = [byte[]]@()
    }
    foreach ($n in $Without) { $entries.Remove($n) }
    $path = Join-Path $base "msix-manifest-$([guid]::NewGuid()).msix"
    New-Zip $path $entries
    $expected = [pscustomobject]@{ Identity = [pscustomobject]$ExpectedIdentity; Version = '1.2.3.0'; Arch = $Arch; Runtime = Get-RequiredRuntime }
    $fails = @(Test-MsixManifest $path $expected)
    foreach ($f in $fails) { Assert ($f -is [string] -and $f -cmatch '\A[\x20-\x7E]+\z') "not a printable ASCII string: $(Show-Ascii "$f")" }
    [IO.File]::Delete($path)
    Assert (-not [IO.File]::Exists($path)) 'the .msix is still open'
    $fails
}

# Builds a fake bundle and the upload holding it, lets $Mutate change the bundle's entry table ($bundle) and
# $MutateUpload the upload's ($upload), applies $Swaps (from, to) to the bundle manifest, checks that both files are left closed, and returns the failures.
function Get-MsixBundleFails([scriptblock]$Mutate = {}, [scriptblock]$MutateUpload = {}, [string[]]$Swaps = @()) {
    $ascii = { param($t) , [Text.Encoding]::ASCII.GetBytes($t) }
    $names = 'areka-1.2.3-x64.msix', 'areka-1.2.3-arm64.msix'
    $xml = '<Bundle xmlns="http://schemas.microsoft.com/appx/2013/bundle"><Identity Name="n" Publisher="CN=p" Version="1.2.3.0"/><Packages>' +
        '<Package Type="application" Architecture="x64"/><Package Type="application" Architecture="arm64"/></Packages></Bundle>'
    if ($Swaps) {
        Assert $xml.Contains($Swaps[0]) "not in the manifest: $($Swaps[0])"
        $xml = $xml.Replace($Swaps[0], $Swaps[1])
    }
    $bundle = [ordered]@{ 'AppxMetadata/AppxBundleManifest.xml' = & $ascii $xml; 'AppxBlockMap.xml' = & $ascii 'map' }
    foreach ($n in $names) { $bundle[$n] = & $ascii $n }
    . $Mutate
    $dir = [IO.Directory]::CreateDirectory((Join-Path $base "msix-bundle-$([guid]::NewGuid())")).FullName
    $path = Join-Path $dir 'areka-1.2.3.msixbundle'
    New-Zip $path $bundle
    $upload = [ordered]@{ 'areka-1.2.3.msixbundle' = [IO.File]::ReadAllBytes($path) }
    . $MutateUpload
    New-Zip "$dir/areka.msixupload" $upload
    $fails = @(Test-MsixBundle $path "$dir/areka.msixupload" ([pscustomobject]@{ Version = '1.2.3.0'; MsixNames = $names }))
    foreach ($f in $path, "$dir/areka.msixupload") { [IO.File]::Delete($f) }
    foreach ($f in $fails) { Assert ($f -is [string] -and $f -cmatch '\A[\x20-\x7E]+\z') "not a printable ASCII string: $(Show-Ascii "$f")" }
    $fails -join ' | '
}

# Writes a fake package that has only what Read-MsixInfo reads. $Arch '' leaves ProcessorArchitecture out. Returns the path.
function New-TestPackage([string]$Path, [string]$Name, [string]$Arch, [string]$Version, [string]$Dependencies = '', [switch]$Signed) {
    $archText = $Arch ? "ProcessorArchitecture=`"$Arch`" " : ''
    $xml = '<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">' +
        "<Identity Name=`"$Name`" Publisher=`"CN=p`" ${archText}Version=`"$Version`"/><Dependencies>$Dependencies</Dependencies></Package>"
    $entries = [ordered]@{ 'AppxManifest.xml' = [Text.Encoding]::UTF8.GetBytes($xml) }
    if ($Signed) { $entries['AppxSignature.p7x'] = [byte[]]@(1) }
    $null = [IO.Directory]::CreateDirectory((Split-Path -Parent $Path))
    New-Zip $Path $entries
    $Path
}

# msix-local.ps1 runs an operation when it is loaded, so only its function definitions are taken. Dot-source the result.
function Get-LocalFunctions {
    $errors = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'msix-local.ps1'), [ref]$null, [ref]$errors)
    Assert (@($errors).Count -eq 0) "msix-local.ps1 does not parse: $errors"
    [scriptblock]::Create((@($ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] }, $false) | ForEach-Object { $_.Extent.Text }) -join "`n"))
}

$msixChecks = [ordered]@{
    'msix version'               = {
        foreach ($c in @(@('0.4.1', '0.4.1.0'), @('0.0.0', '0.0.0.0'), @('65535.65535.65535', '65535.65535.65535.0'))) {
            $got = ConvertTo-MsixVersion $c[0]
            Assert ($got -ceq $c[1]) "$($c[0]) -> $got"
        }
    }
    'msix version refused'       = {
        foreach ($v in '0.4.1-rc.1', '0.4.1+b1', '0.4', '0.4.1.0', '', ' 0.4.1', "0.4.1`n", "`n0.4.1", '-1.4.1', '0.04.1', '0..1', "0.4.`u{0661}", "0.`u{FF14}.1") {
            Assert-Throws { ConvertTo-MsixVersion $v } 'not X\.Y\.Z' "'$(Show-Ascii $v)'"
        }
        Assert-Throws { ConvertTo-MsixVersion '0.4.1-rc.1' } '0\.4\.1-rc\.1' 'the message names the version'
        foreach ($v in '0.65536.0', '65536.0.0', '0.0.65536', '0.4294967297.0', "0.0.$('9' * 60)") {
            Assert-Throws { ConvertTo-MsixVersion $v } "$([regex]::Escape($v)).*65535" $v
        }
    }
    'runtime real files'         = {
        $r = Get-RequiredRuntime
        Assert ($r.Name -cmatch '\AMicrosoft\.WindowsAppRuntime\.[0-9.]+\z') "name $($r.Name)"
        Assert ($r.Family -ceq "$($r.Name)_8wekyb3d8bbwe") "family $($r.Family)"
        Assert ($r.Version -cmatch '\A[0-9]+(\.[0-9]+){3}\z') "version $($r.Version)"

        $src = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates/areka-reactor/src'
        $api = [IO.File]::ReadAllText((Join-Path $src 'api.rs'))
        $check = [IO.File]::ReadAllText((Join-Path $src 'runtime_check.rs'))
        $bumped = $api -creplace 'RuntimeVersion\(\[[^\]]*\]\)', 'RuntimeVersion([31, 7, 65535, 0])'
        $n = Get-RequiredRuntime $bumped $check
        Assert ($n.Version -ceq '31.7.65535.0') "changed value: $($n.Version)"
        Assert ($n.Name -ceq $r.Name) "changed value: name $($n.Name)"
        $n = Get-RequiredRuntime $api ($check.Replace($r.Family, 'Some.Runtime.3_0123456789abc'))
        Assert ($n.Name -ceq 'Some.Runtime.3' -and $n.Family -ceq 'Some.Runtime.3_0123456789abc') "changed family: $($n.Name) $($n.Family)"
        Assert ($n.Version -ceq $r.Version) "changed family: version $($n.Version)"
    }
    'runtime spelling tolerated' = {
        $api = 'pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);'
        $check = 'pub(crate) const FRAMEWORK_FAMILY: PCWSTR = w!("Some.Runtime.2_8wekyb3d8bbwe");'
        $apis = $api, $api.Replace('pub ', ''), $api.Replace('pub ', 'pub(crate) '),
        "// const REQUIRED_RUNTIME`n$api`n// $api`n    // $api`n/// $api`nlet v = REQUIRED_RUNTIME;`n",
        "x`r`npub const REQUIRED_RUNTIME:`r`n    RuntimeVersion =`r`n    RuntimeVersion([`r`n        2,`r`n        6,`r`n        4,`r`n        0,`r`n    ]);`r`n",
        "pub  const`tREQUIRED_RUNTIME :RuntimeVersion=RuntimeVersion( [2,6,4,0] ) ;"
        foreach ($a in $apis) {
            $got = (Get-RequiredRuntime $a $check).Version
            Assert ($got -ceq '2.6.4.0') "$(Show-Ascii $a) -> $got"
        }
        $checks2 = $check, $check.Replace('pub(crate) ', ''), $check.Replace('pub(crate) ', 'pub '), "// $check`n$check",
        "const FRAMEWORK_FAMILY: PCWSTR =`n    w!(`n        `"Some.Runtime.2_8wekyb3d8bbwe`"`n    );"
        foreach ($c in $checks2) {
            $got = (Get-RequiredRuntime $api $c).Name
            Assert ($got -ceq 'Some.Runtime.2') "$(Show-Ascii $c) -> $got"
        }
    }
    'runtime unreadable'         = {
        $api = 'pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);'
        $check = 'pub(crate) const FRAMEWORK_FAMILY: PCWSTR = w!("Some.Runtime.2_8wekyb3d8bbwe");'
        foreach ($a in '', "// $api", "    // $api", $api.Replace('REQUIRED', 'required'), $api.Replace(', 0]', ']'),
            $api.Replace('0]', '0, 0]'), $api.Replace('6', "`u{0666}"), $api.Replace('REQUIRED_', 'OLD_REQUIRED_')) {
            Assert-Throws { Get-RequiredRuntime $a $check } 'api\.rs.*REQUIRED_RUNTIME.*found 0' "api 0: $(Show-Ascii $a)"
        }
        Assert-Throws { Get-RequiredRuntime "$api`n$api" $check } 'api\.rs.*REQUIRED_RUNTIME.*found 2' 'api 2'
        foreach ($c in '', "// $check", $check.Replace('w!', 's!')) {
            Assert-Throws { Get-RequiredRuntime $api $c } 'runtime_check\.rs.*FRAMEWORK_FAMILY.*found 0' "family 0: $c"
        }
        Assert-Throws { Get-RequiredRuntime $api "$check`n$check" } 'runtime_check\.rs.*FRAMEWORK_FAMILY.*found 2' 'family 2'
        foreach ($n in '65536', ('9' * 60)) {
            Assert-Throws { Get-RequiredRuntime $api.Replace('6', $n) $check } "REQUIRED_RUNTIME.*2\.$n\.4\.0.*65535" "number $n"
        }
        foreach ($f in 'Some.Runtime.2', 'Some.Runtime.2_8wekyb3d8bbw', 'Some.Runtime.2_8wekyb3d8bbwee', '_8wekyb3d8bbwe', "Some.Runtime.2_8wekyb3d8bbwe`n") {
            Assert-Throws { Get-RequiredRuntime $api $check.Replace('Some.Runtime.2_8wekyb3d8bbwe', $f) } 'FRAMEWORK_FAMILY.*13' "family $(Show-Ascii $f)"
        }
    }
    'identity local dev'         = {
        foreach ($env2 in @{}, @{ Name = ''; Publisher = $null }) {
            $r = Resolve-MsixIdentity @{} $env2
            Assert ($null -eq $r.Error) "error $($r.Error)"
            Assert ($r.Kind -ceq 'localdev') "kind $($r.Kind)"
            Assert ($r.Name -ceq 'areka.LocalDev' -and $r.Publisher -ceq 'CN=areka-localdev' -and $r.PublisherDisplayName -ceq 'areka (local dev)') 'dev values'
        }
        $dev = $MSIX_DEV_IDENTITY
        $name = @{ Name = $dev.Name; PublisherDisplayName = 'a' }
        foreach ($c in @(@($dev, @{}, 'localdev'), @(@{}, $dev, 'localdev'), @($name, @{ Publisher = $dev.Publisher }, 'localdev'),
                @($name, @{ Publisher = 'CN=a' }, 'store'), @(@{ Name = 'abc' }, $dev, 'store'))) {
            $r = Resolve-MsixIdentity $c[0] $c[1]
            Assert ($null -eq $r.Error) "error $($r.Error)"
            Assert ($r.Kind -ceq $c[2]) "kind $($r.Kind), expected $($c[2]): $($r.Name) / $($r.Publisher)"
        }
    }
    'identity given'             = {
        $a = @{ Name = '12345.example'; Publisher = 'CN=00000000-0000-0000-0000-000000000000'; PublisherDisplayName = 'Ex & "Co"' }
        $e = @{ Name = 'env.name'; Publisher = 'CN=env'; PublisherDisplayName = 'env' }
        foreach ($c in @(@($a, @{}, $a), @(@{}, $a, $a), @($a, $e, $a),
                @(@{ Name = $a.Name }, $e, @{ Name = $a.Name; Publisher = 'CN=env'; PublisherDisplayName = 'env' }),
                @(@{ Publisher = $a.Publisher }, @{ Name = $a.Name; PublisherDisplayName = $a.PublisherDisplayName; Publisher = 'bad' }, $a))) {
            $r = Resolve-MsixIdentity $c[0] $c[1]
            Assert ($null -eq $r.Error) "error $($r.Error)"
            Assert ($r.Kind -ceq 'store') "kind $($r.Kind)"
            foreach ($k in 'Name', 'Publisher', 'PublisherDisplayName') { Assert ($r.$k -ceq $c[2].$k) "$k = $($r.$k)" }
        }
    }
    'identity partial'           = {
        $v = @{ Name = 'some.secret'; Publisher = 'CN=secret'; PublisherDisplayName = 'secret' }
        $keys = 'Name', 'Publisher', 'PublisherDisplayName'
        foreach ($k in $keys) {
            $one = @{ $k = $v[$k] }
            $two = $v.Clone(); $two.Remove($k)
            foreach ($c in @(@($one, @{}), @(@{}, $one), @($two, @{}), @(@{}, $two))) {
                $given = @($c[0].Keys) + @($c[1].Keys)
                Assert-IdentityError (Resolve-MsixIdentity $c[0] $c[1]) @($keys | Where-Object { $_ -notin $given }) @($given) $v.Values
            }
        }
    }
    'identity empty argument'    = {
        $v = @{ Name = 'some.secret'; Publisher = 'CN=secret'; PublisherDisplayName = 'secret' }
        foreach ($empty in '', '   ', $null) {
            Assert-IdentityError (Resolve-MsixIdentity @{ Name = $empty } @{}) 'Name' 'Publisher', 'PublisherDisplayName' $v.Values
            Assert-IdentityError (Resolve-MsixIdentity @{ Name = $empty; Publisher = $empty } $v) 'Name', 'Publisher' 'PublisherDisplayName' $v.Values
        }
    }
    'identity form'              = {
        $ok = @{ Name = 'abc'; Publisher = 'CN=a'; PublisherDisplayName = 'a' }
        $good = @{
            Name                 = 'a.-', ('a' * 50)
            Publisher            = 'CN=a, O="b, inc"', 'CN="a=b;c", OID.1.2.3=x, PostalCode=1', "CN=$('a' * 8189)"
            PublisherDisplayName = ('a' * 256), "`u{3042} inc."
        }
        $bad = @{
            Name                 = 'ar_eka', "`u{3042}reka", "`u{FF41}reka", 'ab', ('a' * 51), 'abc ', "abc`n"
            Publisher            = 'areka', 'cn=a', 'CN=', 'CN=a,O=b', 'CN=a, O=b, inc', 'CN=a, XX=b', 'OID.1=a', ' CN=a', 'CN=a ', "CN=a`n", "CN=`"a`r`nb`"", "CN=$('a' * 8190)"
            PublisherDisplayName = ('a' * 257), "a`tb", "a`n", "a`u{0085}b", ' a', 'a '
        }
        foreach ($k in $ok.Keys) {
            foreach ($x in $good[$k]) {
                $given = $ok.Clone(); $given[$k] = $x
                $r = Resolve-MsixIdentity $given @{}
                Assert ($null -eq $r.Error) "$k refused: $(Show-Ascii $x)"
            }
            foreach ($x in $bad[$k]) {
                $given = $ok.Clone(); $given[$k] = $x
                $others = @($ok.Keys | Where-Object { $_ -ne $k })
                Assert-IdentityError (Resolve-MsixIdentity $given @{}) $k $others @($x | Where-Object { $_.Length -gt 8 })
            }
        }
        $all = @{ Name = 'ar_eka'; Publisher = 'areka-secret'; PublisherDisplayName = 'secret ' }
        Assert-IdentityError (Resolve-MsixIdentity $all @{}) @($all.Keys) @() $all.Values
    }
    'identity long bad input'    = {
        # ".*" can span the separators, so a backtracking match would never finish on this input.
        $slow = @{ Name = 'abc'; Publisher = 'CN=""' + (', CN=""' * 1000) + ','; PublisherDisplayName = 'a' }
        $watch = [Diagnostics.Stopwatch]::StartNew()
        Assert-IdentityError (Resolve-MsixIdentity $slow @{}) 'Publisher' 'Name', 'PublisherDisplayName' @()
        Assert ($watch.Elapsed.TotalSeconds -lt 10) "took $($watch.Elapsed)"
    }
    'manifest values'            = {
        $at = Read-TestManifest (New-TestManifest)
        $runtime = Get-RequiredRuntime
        $identity = '/m:Package/m:Identity'
        $deps = '/m:Package/m:Dependencies'
        $expected = [ordered]@{
            "$identity/@Name"                                = 'areka.LocalDev'
            "$identity/@Publisher"                           = 'CN=areka-localdev'
            "$identity/@Version"                             = '1.2.3.0'
            "$identity/@ProcessorArchitecture"               = 'x64'
            '/m:Package/m:Properties/m:DisplayName'          = 'areka'
            '/m:Package/m:Properties/m:PublisherDisplayName' = 'areka (local dev)'
            '//uap:VisualElements/@DisplayName'              = 'areka'
            "$deps/m:TargetDeviceFamily/@MinVersion"         = '10.0.22000.0'
            "$deps/m:PackageDependency/@Name"                = $runtime.Name, 'Microsoft.VCLibs.140.00.UWPDesktop'
            "$deps/m:PackageDependency[1]/@MinVersion"       = $runtime.Version
            '/m:Package/m:Resources/m:Resource/@Language'    = 'ja-JP'
            "/m:Package/m:Capabilities/*[local-name()='Capability']/@Name" = 'userNotificationListener', 'runFullTrust'
        }
        foreach ($path in $expected.Keys) {
            $got = @(& $at $path) -join '|'
            Assert ($got -ceq ($expected[$path] -join '|')) "$path = $(Show-Ascii $got)"
        }
        Assert ("$($runtime.Name)_8wekyb3d8bbwe" -ceq $runtime.Family) 'dependency name is not the family areka looks for'
    }
    'manifest arch only differs'  = {
        $x = New-TestManifest -Arch 'x64'
        $a = New-TestManifest -Arch 'arm64'
        Assert ((@(& (Read-TestManifest $a) '/m:Package/m:Identity/@ProcessorArchitecture') -join '|') -ceq 'arm64') 'arm64 not set'
        Assert ($x.Replace('ProcessorArchitecture="x64"', 'ProcessorArchitecture="arm64"') -ceq $a) 'x64 and arm64 differ elsewhere'
    }
    'manifest escaping'           = {
        $identity = @{
            Name                 = '{{VERSION}}'
            Publisher            = 'CN="a & b", O=<c> ''d'' $1 $& {{NAME}}'
            PublisherDisplayName = "`u{3042} & `"<x>`" ]]> {{ARCH}} `$0"
        }
        $at = Read-TestManifest (New-TestManifest $identity)
        Assert ((& $at '/m:Package/m:Identity/@Name') -ceq $identity.Name) 'Name changed'
        Assert ((& $at '/m:Package/m:Identity/@Publisher') -ceq $identity.Publisher) 'Publisher changed'
        Assert ((& $at '/m:Package/m:Properties/m:PublisherDisplayName') -ceq $identity.PublisherDisplayName) 'PublisherDisplayName changed'
    }
    'manifest refused'            = {
        foreach ($t in '<a b="{{OTHER}}"/>', '<a b="{{name}}"/>', '<a b="{{ NAME }}"/>', '<a b="{{NAME}}" c="{{NAME"/>', '<a>NAME}}</a>') {
            Assert-Throws { New-TestManifest -Template $t } 'placeholder' $t
        }
        Assert-Throws { New-TestManifest -Template '<a b="{{OTHER}}"/>' } '\{\{OTHER\}\}' 'the message names the placeholder'
        Assert-Throws { New-TestManifest -Template '<a>{{NAME}}' } 'does not parse as XML' 'broken template'
        # Characters XML cannot carry.
        foreach ($bad in "`u{0001}", "`u{0000}", "`u{FFFE}", [string][char]0xD800) {
            foreach ($k in 'Name', 'PublisherDisplayName') {
                $identity = $MSIX_DEV_IDENTITY.Clone()
                $identity[$k] = "secret$bad"
                $what = "$k U+$('{0:X4}' -f [int]$bad[0])"
                Assert-Throws { New-TestManifest $identity } 'does not parse as XML' $what
                try { $null = New-TestManifest $identity } catch { Assert ($_.Exception.Message -cnotmatch 'secret') "${what}: value in message" }
            }
        }
    }
    'msix assets'                = {
        $icons = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates/areka/icon'
        $out = Join-Path $base 'msix-assets/Assets'
        $returned = @(New-MsixAssets $icons $out)
        # name = size, source of a byte copy (null when scaled)
        $expected = [ordered]@{ 'Square44x44Logo.png' = @(44, $null); 'Square150x150Logo.png' = @(150, $null); 'StoreLogo.png' = @(50, $null) }
        foreach ($n in 16, 24, 32, 48, 256) {
            foreach ($q in '', '_altform-unplated', '_altform-lightunplated') {
                $expected["Square44x44Logo.targetsize-$n$q.png"] = @($n, "app-$n.png")
            }
        }
        $want = @($expected.Keys | Sort-Object) -join '|'
        $got = @(Get-ChildItem -LiteralPath $out -Force | ForEach-Object Name | Sort-Object) -join '|'
        Assert ($expected.Count -eq 18 -and $got -ceq $want) "files: $got"
        Assert ((@($returned | Sort-Object) -join '|') -ceq $want) "returned: $($returned -join '|')"
        foreach ($name in $expected.Keys) {
            $size, $source = $expected[$name]
            $b = [IO.File]::ReadAllBytes((Join-Path $out $name))
            Assert ([Text.Encoding]::ASCII.GetString($b, 12, 4) -ceq 'IHDR') "${name}: no IHDR"
            # IHDR width and height, big-endian
            $w, $h = 16, 20 | ForEach-Object { [Net.IPAddress]::NetworkToHostOrder([BitConverter]::ToInt32($b, $_)) }
            Assert ($w -eq $size -and $h -eq $size) "$name is ${w}x$h"
            $src = Join-Path $icons ($source ?? 'app.png')
            if (-not $source) {
                $scaled = Join-Path $base "msix-scaled-$name"
                Save-ScaledPng $src $size $scaled
                $src = $scaled
            }
            Assert ([Linq.Enumerable]::SequenceEqual($b, [IO.File]::ReadAllBytes($src))) "$name differs from $src"
        }
    }
    'msix assets missing source' = {
        $icons = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates/areka/icon'
        foreach ($gone in 'app.png', 'app-256.png') {
            $in = Join-Path $base "msix-icons-without-$gone"
            [void][IO.Directory]::CreateDirectory($in)
            foreach ($f in 'app.png', 'app-16.png', 'app-24.png', 'app-32.png', 'app-48.png', 'app-256.png') {
                if ($f -ne $gone) { [IO.File]::Copy((Join-Path $icons $f), (Join-Path $in $f)) }
            }
            $out = Join-Path $base "msix-assets-without-$gone"
            Assert-Throws { New-MsixAssets $in $out } "missing.*$([regex]::Escape($gone))" $gone
            Assert (-not [IO.Directory]::Exists($out)) "${gone}: wrote before failing"
        }
    }
    'msix entry name'            = {
        $jp = "`u{982C}`u{5DEE}`u{5206}.pdn"
        foreach ($c in @(@('a/%E9%A0%AC%E5%B7%AE%E5%88%86.pdn', "a/$jp"), @('a/%e9%a0%ac%e5%b7%ae%e5%88%86.pdn', "a/$jp"), @("a/$jp", "a/$jp"),
                @('a\b%5Cc%2Fd', 'a/b/c/d'), @('a+b%20c%2B', 'a+b c+'), @('100%25', '100%'), @('%2541', '%41'), @('[Content_Types].xml', '[Content_Types].xml'))) {
            $got = ConvertFrom-MsixEntryName $c[0]
            Assert ($got -ceq $c[1]) "$(Show-Ascii $c[0]) -> $(Show-Ascii $got)"
        }
    }
    'msix content good'          = {
        foreach ($arch in 'x64', 'arm64') {
            $r = Get-MsixContentFails -Arch $arch
            Assert ($r -ceq '') "${arch}: $r"
        }
    }
    'msix content entries'       = {
        $cases = [ordered]@{
            'M1 entry missing: README.txt'                        = { $msix.Remove('README.txt') }
            'M1 entry missing: resources.pri'                     = { $msix.Remove('resources.pri') }
            'M1 entry missing: Assets/Logo.png'                   = { $msix.Remove('Assets/Logo.png') }
            'M1 entry missing: ghost/a (1)+b/100%25 \u982C\u5DEE\u5206.pdn' = { $msix.Remove('ghost/a%20%281%29+b/100%2525%20%E9%A0%AC%E5%B7%AE%E5%88%86.pdn') }
            'M1 unexpected entry: AppxSignature.p7x'              = { $msix['AppxSignature.p7x'] = [byte[]]@(1) }
            'M1 unexpected entry: ghost/\u3042'                   = { $msix['ghost/%E3%81%82'] = [byte[]]@(1) }
            'M1 unexpected entry: ghost/empty/'                   = { $msix['ghost/empty/'] = [byte[]]@() }
            'M1 unexpected entry: readme.txt | M1 entry missing: README.txt' = { $b = $msix['README.txt']; $msix.Remove('README.txt'); $msix['readme.txt'] = $b }
            'M1 entries with the same decoded name: README.txt'   = { $msix['README%2Etxt'] = $msix['README.txt'] }
            'M1 entries with the same decoded name: d/x.txt'      = { $zip['d/x.txt'] = $msix['d/x.txt'] = $msix['d\x.txt'] = [byte[]]@(1) }
            'M2 bytes differ from the zip: README.txt'            = { $b = $msix['README.txt'].Clone(); $b[-1]++; $msix['README.txt'] = $b }
        }
        foreach ($want in $cases.Keys) {
            $r = Get-MsixContentFails $cases[$want]
            Assert ($r -ceq $want) "want '$want' got '$r'"
        }
        foreach ($arch in 'x64', 'arm64') {
            $r = Get-MsixContentFails { $msix['ghost/pasta-in-windows/install.txt'] = $zip['ghost/pasta-in-windows/install.txt'] } $arch
            Assert ($r -ceq 'M1 unexpected entry: ghost/pasta-in-windows/install.txt') "excluded folder, ${arch}: $r"
            $r = Get-MsixContentFails { $zip['ghost/pasta-in-windows2/a.txt'] = [byte[]]@(1) } $arch
            Assert ($r -ceq 'M1 entry missing: ghost/pasta-in-windows2/a.txt') "similar folder name, ${arch}: $r"
            $r = Get-MsixContentFails { $msix['areka-mcp-bridge.exe'] = $zip['areka-mcp-bridge.exe'] } $arch
            Assert ($r -ceq 'M1 unexpected entry: areka-mcp-bridge.exe') "excluded exe, ${arch}: $r"
        }
    }
    'msix content machine'       = {
        $r = Get-MsixContentFails { $msix['areka-shiori-host.arm64.exe'] = $zip['areka-shiori-host.arm64.exe'] }
        Assert ($r -ceq 'M1 unexpected entry: areka-shiori-host.arm64.exe | M3 Arm machine type 0xaa64: areka-shiori-host.arm64.exe') "excluded exe: $r"
        foreach ($m in 0xAA64, 0x01C4) {
            $r = Get-MsixContentFails { $zip['ghost/x.DLL'] = $msix['ghost/x.DLL'] = New-Pe $m $true @('KERNEL32.dll') }
            Assert ($r -ceq ('M3 Arm machine type 0x{0:x4}: ghost/x.DLL' -f $m)) "dll: $r"
        }
        $r = Get-MsixContentFails { $zip['x.exe'] = $msix['x.exe'] = [byte[]]@(1, 2) }
        Assert ($r -ceq 'M3 cannot read as PE: x.exe') "not a PE: $r"
    }
    'msix content all failures'  = {
        $r = Get-MsixContentFails { $msix.Remove('areka.exe'); $msix['x.txt'] = [byte[]]@(1); $msix['README.txt'] = [byte[]]@() }
        foreach ($want in 'M1 entry missing: areka.exe', 'M1 unexpected entry: x.txt', 'M2 bytes differ from the zip: README.txt') {
            Assert (($r -split ' \| ') -ccontains $want) "no '$want' in: $r"
        }
        # Nothing to compare with must not pass, even when the .msix has no app files either.
        $r = Get-MsixContentFails { $zip.Clear(); $msix = [ordered]@{} + $msix; foreach ($k in @($msix.Keys -cmatch '^(areka|README|ghost)')) { $msix.Remove($k) } }
        Assert ($r -ceq 'M1 the zip has no files') "empty zip: $r"
    }
    'msix content unreadable'    = {
        $junk = Join-Path $base 'msix-junk'
        [IO.File]::WriteAllText($junk, 'junk')
        $zip = Join-Path $base 'msix-readable.zip'
        New-Zip $zip ([ordered]@{ 'a.txt' = [byte[]]@(1) })
        foreach ($c in @(@($junk, $zip, 'x64'), @($zip, $junk, 'x64'), @($zip, "$zip.none", 'x64'), @($zip, $zip, 'x86'))) {
            $threw = $false
            try { $null = Test-MsixContent $c[0] $c[1] $c[2] @() } catch { $threw = $true }
            Assert $threw "did not throw: $($c -join ', ')"
        }
        # A .NET exception stops the function anywhere under a try, so only a caller without one shows that it stops by itself.
        foreach ($call in 'Test-MsixContent $Junk $Zip x64 @()', 'Test-MsixManifest $Junk ([pscustomobject]@{})', 'Test-MsixBundle $Junk $Zip ([pscustomobject]@{})', 'Read-MsixInfo $Junk x64') {
            $ps = [powershell]::Create()
            try {
                $null = $ps.AddScript("param(`$Lib, `$Junk, `$Zip) . `$Lib; `$null = $call; 'went on'")
                $null = $ps.AddArgument((Join-Path $PSScriptRoot 'msix-common.ps1')).AddArgument($junk).AddArgument($zip)
                $out = try { $ps.Invoke() } catch { "stopped: $($_.Exception.InnerException.GetType().Name)" }
                Assert ("$out" -cmatch '\Astopped: ' -and "$out" -cnotmatch 'CommandNotFound') "caller without try, ${call}: $out"
            } finally { $ps.Dispose() }
        }
        $threw = $false
        try { $null = Test-MsixBundle $zip $junk ([pscustomobject]@{}) } catch { $threw = $true }
        Assert $threw 'did not throw on an unreadable upload'
        [IO.File]::Delete($zip)
        Assert (-not [IO.File]::Exists($zip)) 'the zip is still open'
    }
    'msix manifest good'         = {
        $store = @{ Name = '12345.example'; Publisher = 'CN="a & b", O=<c>'; PublisherDisplayName = "`u{3042} & `"Co`"" }
        foreach ($arch in 'x64', 'arm64') {
            foreach ($identity in $MSIX_DEV_IDENTITY, $store) {
                $r = @(Get-MsixManifestFails -Arch $arch -Identity $identity) -join ' | '
                Assert ($r -ceq '') "${arch}: $r"
            }
        }
    }
    'msix manifest failures'     = {
        $runtime = Get-RequiredRuntime
        $dep = '<PackageDependency Name="Microsoft.VCLibs.140.00.UWPDesktop"'
        $listener = '<uap3:Capability Name="userNotificationListener"/>'
        $trust = '<rescap:Capability Name="runFullTrust"/>'
        $areka = 'Category="windows.appExecutionAlias" Executable="areka.exe"'
        $registration = '<uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="areka.exe"/></uap5:AppExecutionAlias>'
        $second = '<Application Id="second" Executable="areka.exe" EntryPoint="Windows.FullTrustApplication"><uap:VisualElements DisplayName="second"'
        # expected check, from, to, from, to, ...
        $cases = @(
            , @('F1 Identity Version', 'Version="1.2.3.0"', 'Version="1.2.3.1"')
            , @('F1 Identity ProcessorArchitecture', 'ProcessorArchitecture="x64"', 'ProcessorArchitecture="arm64"')
            , @('F1 Identity ProcessorArchitecture', ' ProcessorArchitecture="x64"', '')
            , @('F1 Identity Name', 'Name="areka.LocalDev"', 'Name="Areka.LocalDev"')
            # A zero width space, which a culture-aware comparison would ignore.
            , @('F1 Identity Publisher', 'CN=areka-localdev', 'CN=areka-localdev&#x200B;')
            , @('F2 PublisherDisplayName', 'areka (local dev)', 'areka')
            , @('F2 package display name', '<DisplayName>areka<', '<DisplayName>Areka<')
            , @('F2 app display name', 'DisplayName="areka" ', 'DisplayName="Areka" ')
            , @('F2 device family', 'Name="Windows.Desktop"', 'Name="Windows.Universal"')
            , @('F2 OS minimum', '10.0.22000.0', '10.0.19041.0')
            , @('F2 languages', 'Language="ja-JP"', 'Language="en-US"')
            , @('F2 languages', '<Resource Language="ja-JP"/>', '<Resource Language="ja-JP"/><Resource Language="en-US"/>')
            , @('F3 runtime minimum version', "MinVersion=`"$($runtime.Version)`"", 'MinVersion="1.0.0.0"')
            , @('F3 dependencies', "Name=`"$($runtime.Name)`"", 'Name="Microsoft.WindowsAppRuntime.1.8"')
            , @('F3 dependencies|F3 runtime minimum version', 'Microsoft.VCLibs.140.00.UWPDesktop" MinVersion="14.0.24217.0', "$($runtime.Name)`" MinVersion=`"$($runtime.Version)")
            , @('F3 dependencies', '</Dependencies>', '<uap3:MainPackageDependency Name="a"/></Dependencies>')
            , @('F4 capabilities', $trust, "$trust<Capability Name=`"internetClient`"/>")
            , @('F4 capabilities', $trust, "$trust<DeviceCapability Name=`"microphone`"/>")
            , @('F4 capabilities', $trust, "$trust$trust")
            , @('F4 capabilities', $trust, '')
            , @('F4 capabilities', $trust, '<Capability Name="runFullTrust"/>')
            , @('F4 capabilities', $listener, '<rescap:Capability Name="userNotificationListener"/>')
            , @('F5 aliases', 'Alias="areka.exe"', 'Alias="other.exe"')
            , @('F5 aliases', $areka, 'Category="windows.appExecutionAlias"')
            , @('F5 aliases', $areka, 'Category="windows.other" Executable="areka.exe"')
            , @('F5 aliases', '<uap5:ExecutionAlias Alias="areka.exe"/>', '')
            , @('F5 aliases', '<uap5:ExecutionAlias Alias="areka.exe"/>', '<uap5:ExecutionAlias Alias="areka.exe"/><uap3:ExecutionAlias Alias="a.exe"/>')
            , @('F5 aliases', '<uap5:ExecutionAlias Alias="areka.exe"/>', '<uap5:ExecutionAlias Alias="areka.exe"/><uap5:ExecutionAlias Alias="areka-mcp-bridge.exe"/>')
            , @('F5 aliases|F7 file missing', $areka, 'Category="windows.appExecutionAlias" Executable="areka-mcp-bridge.exe"')
            , @('F5 aliases|F6 applications|F6 visible apps|F7 file missing', 'Id="areka" Executable="areka.exe"', 'Id="areka" Executable="areka-mcp-bridge.exe"')
            , @('F5 aliases|F6 applications|F6 visible apps', '</Applications>',
                "$second/><Extensions><uap5:Extension $areka>$registration</uap5:Extension></Extensions></Application></Applications>")
            , @('F6 applications', '</Applications>', "$second AppListEntry=`"none`"/></Application></Applications>")
            , @('F6 visible apps', 'DisplayName="areka" ', 'DisplayName="areka" AppListEntry="none" ')
        )
        foreach ($c in $cases) {
            $r = @(Get-MsixManifestFails $c[1..($c.Count - 1)])
            Assert ((@($r -creplace ':.*') -join '|') -ceq $c[0]) "$($c -join ' ~ '): got $($r -join ' | ')"
        }
    }
    'msix manifest files'        = {
        foreach ($n in 'areka.exe', 'Assets/StoreLogo.png', 'Assets/Square150x150Logo.png') {
            $r = @(Get-MsixManifestFails -Without $n) -join ' | '
            Assert ($r -ceq "F7 file missing: $n") "without ${n}: $r"
        }
        foreach ($c in @(@('<Logo>Assets\StoreLogo.png', '<Logo>Assets\Other.png'),
                @('Square44x44Logo="Assets\Square44x44Logo.png"/>', 'Square44x44Logo="Assets\Other.png"/>'),
                @('Square44x44Logo="', 'Wide310x150Logo="Assets\Other.png" Square44x44Logo="'))) {
            $r = @(Get-MsixManifestFails $c) -join ' | '
            Assert ($r -ceq 'F7 file missing: Assets/Other.png') "$($c[1]): $r"
        }
    }
    'msix manifest all failures' = {
        $r = @(Get-MsixManifestFails @('10.0.22000.0', '10.0.19041.0', 'DisplayName="areka" ', 'DisplayName="areka" AppListEntry="none" ') -Without 'Assets/StoreLogo.png')
        $want = "F2 OS minimum: got '10.0.19041.0', expected '10.0.22000.0'", "F6 visible apps: got '', expected 'areka.exe'", 'F7 file missing: Assets/StoreLogo.png'
        Assert (($r -join ' | ') -ceq ($want -join ' | ')) "got: $($r -join ' | ')"

        # Values of the identity stay out of the messages, whichever side they are on.
        $store = @{ Name = 'secret.name'; Publisher = 'CN=secret'; PublisherDisplayName = 'secret inc.' }
        foreach ($pair in @(@($store, $MSIX_DEV_IDENTITY), @($MSIX_DEV_IDENTITY, $store))) {
            $r = @(Get-MsixManifestFails -Identity $pair[0] -ExpectedIdentity $pair[1])
            Assert ((@($r -creplace ':.*') -join '|') -ceq 'F1 Identity Name|F1 Identity Publisher|F2 PublisherDisplayName') "got: $($r -join ' | ')"
            Assert (($r -join ' | ') -notmatch 'secret|local') "value in message: $($r -join ' | ')"
        }
    }
    'msix manifest unreadable'   = {
        $r = @(Get-MsixManifestFails -Without 'AppxManifest.xml') -join ' | '
        Assert ($r -ceq 'F1 AppxManifest.xml is missing') "missing: $r"
        $r = @(Get-MsixManifestFails @('</Package>', '')) -join ' | '
        Assert ($r -ceq 'F1 AppxManifest.xml does not parse as XML') "broken: $r"
    }
    'msix bundle good'           = {
        $r = Get-MsixBundleFails
        Assert ($r -ceq '') $r
    }
    'msix bundle failures'       = {
        $m = 'AppxMetadata/AppxBundleManifest.xml'
        $x64 = '<Package Type="application" Architecture="x64"/>'
        $arm = '<Package Type="application" Architecture="arm64"/>'
        $cases = @(
            , @('B1 .msix in the bundle', { $bundle.Remove('areka-1.2.3-arm64.msix') })
            , @('B1 .msix in the bundle', { $bundle['extra.msix'] = [byte[]]@(1) })
            , @('B1 .msix in the bundle', { $bundle.Remove('areka-1.2.3-x64.msix'); $bundle['areka-1.2.3-X64.msix'] = [byte[]]@(1) })
            , @('B2 Identity Version', 'Version="1.2.3.0"', 'Version="1.2.3.1"')
            , @('B2 Identity Version', 'Version="1.2.3.0"', 'Version="1.2.3.0&#x200B;"')
            , @('B2 packages', $arm, '')
            , @('B2 packages', $arm, $x64)
            , @('B2 packages', $arm, "$arm$arm")
            , @('B2 packages', $arm, "$arm<Package Architecture=`"neutral`"/>")
            , @('B2 packages', 'Type="application" Architecture="x64"', 'Architecture="x64"')
            , @('B2 AppxMetadata/AppxBundleManifest.xml is missing', { $bundle.Remove($m) })
            , @('B2 AppxMetadata/AppxBundleManifest.xml does not parse as XML', '</Bundle>', '')
        )
        foreach ($c in $cases) {
            $r = $c[1] -is [scriptblock] ? (Get-MsixBundleFails $c[1]) : (Get-MsixBundleFails -Swaps $c[1..2])
            Assert (($r -creplace ':.*') -ceq $c[0]) "$($c[0]) $($c[1]): got $r"
        }
        $name = 'areka-1.2.3.msixbundle'
        foreach ($c in @(
                @('B3 bytes differ from the bundle', { $upload[$name][-1] = $upload[$name][-1] -bxor 1 }),
                @('B3 upload entries', { $upload['extra.txt'] = [byte[]]@(1) }),
                @('B3 upload entries', { $upload.Remove($name); $upload['x'] = [byte[]]@(1) }),
                @('B3 upload entries', { $upload.Remove($name) }))) {
            $r = Get-MsixBundleFails -MutateUpload $c[1]
            Assert (($r -creplace ':.*') -ceq $c[0]) "$($c[0]) $($c[1]): got $r"
        }
    }
    'msix bundle all failures'   = {
        $r = Get-MsixBundleFails { $bundle['extra.msix'] = [byte[]]@(1); $bundle.Remove('AppxMetadata/AppxBundleManifest.xml') } { $upload['x'] = [byte[]]@(1) }
        Assert ((@($r -split ' \| ' -creplace ' .*') -join ' ') -ceq 'B1 B2 B3') "got: $r"
    }
    'msix sdk tool'              = {
        $kits = Join-Path $base 'kits'
        $arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
        $other = $arch -eq 'x64' ? 'arm64' : 'x64'
        Assert ($null -eq (Find-SdkTool 'makeappx.exe' $kits)) 'no kits folder'
        $put = {
            param($Folder, $Exe = 'makeappx.exe')
            $dir = [IO.Directory]::CreateDirectory((Join-Path $kits "bin/$Folder")).FullName
            [IO.File]::WriteAllText((Join-Path $dir $Exe), '')
        }
        $find = { param($Exe = 'makeappx.exe') $r = Find-SdkTool $Exe $kits; $r ? [IO.Path]::GetRelativePath((Join-Path $kits 'bin'), $r).Replace('\', '/') : $null }
        # Folders that are not versions, holding the tool right where a version folder would.
        foreach ($d in 'x64', 'x86', 'arm64') { & $put $d; & $put "$d/$arch" }
        & $put "10.0.28000.0/$other"
        $r = & $find
        Assert ($null -eq $r) "only other folders: $r"
        & $put "10.0.9.0/$arch"
        $r = & $find
        Assert ($r -ceq "10.0.9.0/$arch/makeappx.exe") "one version: $r"
        & $put "10.0.26100.0/$arch"
        $r = & $find
        Assert ($r -ceq "10.0.26100.0/$arch/makeappx.exe") "two versions: $r"
        # The newest folder of this CPU has another tool only.
        & $put "10.0.28000.0/$arch" 'makepri.exe'
        $r = & $find
        Assert ($r -ceq "10.0.26100.0/$arch/makeappx.exe") "newest without the tool: $r"
        $r = & $find 'signtool.exe'
        Assert ($null -eq $r) "missing tool: $r"
    }
    'msix info package'          = {
        $path = Join-Path $base 'msix-info/a.msix'
        $dep = '<TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0"/><PackageDependency Name="Fw.A" MinVersion="2.6.4.0"/><PackageDependency Name="Fw.B" MinVersion="14.0.0.0"/>'
        $show = { param($r) "$($r.Name) $($r.Publisher) $($r.Version) [$($r.Archs -join ',')] $($r.Signed) $(@($r.Dependencies | ForEach-Object { "$($_.Name)>=$($_.MinVersion)" }) -join ',')" }
        $r = Read-MsixInfo (New-TestPackage $path 'n' 'arm64' '1.2.3.0' $dep -Signed) 'x64'
        Assert ((& $show $r) -ceq 'n CN=p 1.2.3.0 [arm64] True Fw.A>=2.6.4.0,Fw.B>=14.0.0.0') "signed: $(& $show $r)"
        Assert ($r.Version -is [version] -and $r.Archs -is [string[]] -and $r.Dependencies[0].MinVersion -is [version]) 'types'
        [IO.File]::Delete($path)
        Assert (-not [IO.File]::Exists($path)) 'the .msix is still open'

        $r = Read-MsixInfo (New-TestPackage "$path.2" 'n' '' '1.2.3.0') 'x64'
        Assert ((& $show $r) -ceq 'n CN=p 1.2.3.0 [neutral] False ') "unsigned: $(& $show $r)"
        Assert (@($r.Dependencies).Count -eq 0) 'no dependency'

        # A bundle: signed outside only, the dependencies differ by CPU.
        $inner = foreach ($a in 'x64', 'arm64') {
            , [IO.File]::ReadAllBytes((New-TestPackage "$path.$a" 'n' $a '1.2.3.0' "<PackageDependency Name=`"Fw.$a`" MinVersion=`"1.0.0.0`"/>"))
        }
        $xml = '<Bundle xmlns="http://schemas.microsoft.com/appx/2013/bundle"><Identity Name="n" Publisher="CN=p" Version="1.2.3.0"/><Packages>' +
            '<Package Architecture="x86" FileName="lang.msix"/><Package Type="application" Architecture="x64" FileName="a b-x64.msix"/>' +
            '<Package Type="application" Architecture="arm64" FileName="arm64.msix"/></Packages></Bundle>'
        $entries = [ordered]@{ 'AppxMetadata/AppxBundleManifest.xml' = [Text.Encoding]::ASCII.GetBytes($xml); 'a%20b-x64.msix' = $inner[0]
            'arm64.msix' = $inner[1]; 'AppxSignature.p7x' = [byte[]]@(1) }
        $bundle = "$path.msixbundle"
        New-Zip $bundle $entries
        foreach ($c in @(@('x64', 'Fw.x64>=1.0.0.0'), @('arm64', 'Fw.arm64>=1.0.0.0'), @('x86', ''))) {
            $r = & $show (Read-MsixInfo $bundle $c[0])
            Assert ($r -ceq "n CN=p 1.2.3.0 [x64,arm64] True $($c[1])") "bundle $($c[0]): $r"
        }
        [IO.File]::Delete($bundle)
        Assert (-not [IO.File]::Exists($bundle)) 'the bundle is still open'

        $entries.Remove('arm64.msix')
        New-Zip $bundle $entries
        Assert-Throws { Read-MsixInfo $bundle 'arm64' } 'arm64\.msix' 'package listed but not in the bundle'
        New-Zip "$path.none" ([ordered]@{ 'a.txt' = [byte[]]@(1) })
        Assert-Throws { Read-MsixInfo "$path.none" 'x64' } 'AppxManifest\.xml is missing' 'no manifest'
        New-Zip "$path.xml" ([ordered]@{ 'AppxManifest.xml' = [byte[]]@(1) })
        Assert-Throws { Read-MsixInfo "$path.xml" 'x64' } 'does not parse as XML' 'broken manifest'
        Assert-Throws { Read-MsixInfo (New-TestPackage "$path.v" 'n' 'x64' "`u{3042}") 'x64' } 'version' 'bad version'
    }
    'msix framework files'       = {
        $dir = Join-Path $base 'frameworks'
        $need = @([pscustomobject]@{ Name = 'Fw.A'; MinVersion = [version]'2.6.4.0' }, [pscustomobject]@{ Name = 'Fw.B'; MinVersion = [version]'14.0.0.0' })
        $find = {
            $r = Find-FrameworkFiles $dir $need 'x64' 6>$null
            Assert ($r -is [hashtable]) "not a hashtable: $r"
            @($r.Keys | Sort-Object | ForEach-Object { "$_=$([IO.Path]::GetRelativePath($dir, $r[$_]).Replace('\', '/'))" }) -join ' '
        }
        Assert-Throws { Find-FrameworkFiles $dir $need 'x64' } 'folder not found' 'no folder'
        # The file name says Fw.A x64 2.6.4.0 every time; only the manifest counts.
        $null = New-TestPackage "$dir/other/Fw.A_2.6.4.0_x64.msix" 'Fw.Other' 'x64' '2.6.4.0'
        $null = New-TestPackage "$dir/arm64/Fw.A_2.6.4.0_x64.msix" 'Fw.A' 'arm64' '9.0.0.0'
        $null = New-TestPackage "$dir/neutral/Fw.A_2.6.4.0_x64.msix" 'Fw.A' '' '9.0.0.0'
        $null = New-TestPackage "$dir/old/Fw.A_2.6.4.0_x64.msix" 'Fw.A' 'x64' '2.6.3.9'
        $null = New-TestPackage "$dir/kind/Fw.A.zip" 'Fw.A' 'x64' '9.0.0.0'
        $r = & $find
        Assert ($r -ceq '') "no candidate: $r"
        $null = New-TestPackage "$dir/exact/x.msix" 'Fw.A' 'x64' '2.6.4.0'
        $r = & $find
        Assert ($r -ceq 'Fw.A=exact/x.msix') "exactly the minimum: $r"
        $null = New-TestPackage "$dir/m/deep/x.msix" 'Fw.A' 'x64' '2.10.0.0'
        $null = New-TestPackage "$dir/z/x.msix" 'Fw.A' 'x64' '2.9.0.0'
        $null = New-TestPackage "$dir/b.appx" 'Fw.B' 'x64' '14.0.1.0'
        $r = & $find
        Assert ($r -ceq 'Fw.A=m/deep/x.msix Fw.B=b.appx') "newest: $r"
        # A broken file neither hides the good ones nor passes silently.
        [IO.File]::WriteAllText("$dir/a-broken.msix", 'junk')
        $r = & $find
        Assert ($r -ceq 'Fw.A=m/deep/x.msix Fw.B=b.appx') "with a broken file: $r"
        $warnings = @(Find-FrameworkFiles $dir $need 'x64' 6>&1 | Where-Object { $_ -is [Management.Automation.InformationRecord] })
        Assert ($warnings.Count -eq 1 -and "$warnings" -cmatch 'a-broken\.msix' -and "$warnings" -cnotmatch '[^\x20-\x7E]') "warnings: $warnings"
    }
    'msix frameworks missing'    = {
        $need = @([pscustomobject]@{ Name = 'Fw.A'; MinVersion = [version]'2.6.4.0' }, [pscustomobject]@{ Name = 'Fw.B'; MinVersion = [version]'14.0.0.0' })
        # Shaped like the result of Get-AppxPackage, whose CPU type is written X64.
        $have = { param($Name, $Arch, $Version) [pscustomobject]@{ Name = $Name; Arch = $Arch; Version = $Version } }
        $b = & $have 'Fw.B' 'X64' '14.0.0.0'
        $cases = @(
            , @('Fw.A>=2.6.4.0 Fw.B>=14.0.0.0', @{}, @())
            , @('Fw.A>=2.6.4.0 Fw.B>=14.0.0.0', @{}, $null)   # an empty pipeline result
            , @('Fw.B>=14.0.0.0', @{ 'Fw.A' = 'a.msix' }, @())
            , @('', @{ 'Fw.A' = 'a.msix'; 'Fw.B' = 'b.appx' }, @())
            , @('', @{ 'Fw.A' = 'a.msix' }, @($b))
            , @('Fw.A>=2.6.4.0', @{}, @($b, (& $have 'Fw.A' 'X64' '2.6.3.9')))
            , @('Fw.A>=2.6.4.0', @{}, @($b, (& $have 'Fw.A' 'X86' '2.7.0.0')))
            , @('', @{}, @($b, (& $have 'Fw.A' 'X64' '2.6.3.0'), (& $have 'Fw.A' 'X64' '2.10.0.0')))
        )
        foreach ($c in $cases) {
            $r = @(Get-MissingFrameworks $need $c[1] $c[2] 'x64' | ForEach-Object { "$($_.Name)>=$($_.MinVersion)" }) -join ' '
            Assert ($r -ceq $c[0]) "want '$($c[0])' got '$r'"
        }
        Assert (@(Get-MissingFrameworks @() @{} @() 'x64').Count -eq 0) 'nothing needed'
    }
    'msix local functions'       = {
        . (Get-LocalFunctions)

        foreach ($c in @(
                , @('sign', 'a.msix', '', @(), '\A\z')
                , @('install', 'a.msix', '', @(), '\A\z')
                , @('install', 'a.msix', 'fw', @(), '\A\z')
                , @('remove', '', '', @(), '\A\z')
                , @('clean-cert', '', '', @(), '\A\z')
                , @('', '', '', @(), 'operation')
                , @('sandbox', 'a.msix', 'fw', @(), '\A\z')
                , @('sandbox', '', 'fw', @(), 'sandbox needs -Path')
                , @('sandbox', 'a.msix', '', @(), 'sandbox needs -DependencyPath')
                , @('wack', 'a.msix', '', @(), '\A\z')
                , @('wack', '', '', @(), 'wack needs -Path')
                , @('wack', 'a.msix', 'fw', @(), 'wack takes no -DependencyPath')
                , @('wacky', 'a.msix', '', @(), "'wacky'.*sign, install, remove, clean-cert, sandbox, wack")
                , @("si`u{3042}", '', '', @(), 'operation')
                , @('sign', '', '', @(), 'sign needs -Path')
                , @('install', '', 'fw', @(), 'install needs -Path')
                , @('remove', 'a.msix', '', @(), 'remove takes no -Path')
                , @('clean-cert', 'a.msix', '', @(), 'clean-cert takes no -Path')
                , @('sign', 'a.msix', 'fw', @(), 'sign takes no -DependencyPath')
                , @('remove', '', 'fw', @(), 'remove takes no -DependencyPath')
                , @('sign', 'a.msix', '', @('-Foo', 'x'), '-Foo x')
                , @('remove', '', '', @('x'), 'unexpected')
            )) {
            $e = "$(Get-LocalArgsError $c[0] $c[1] $c[2] $c[3])"
            Assert ($e -cmatch $c[4]) "args '$($c[0])' '$($c[1])' '$($c[2])' '$($c[3])': '$e'"
        }

        $id = { param($Name, $Publisher) [pscustomobject]@{ Name = $Name; Publisher = $Publisher } }
        Assert ($null -eq (Get-DevIdentityError (& $id 'areka.LocalDev' 'CN=areka-localdev'))) 'the localdev identity is refused'
        foreach ($c in @(@('12345.example', 'CN=00000000-0000-0000-0000-000000000000'), @('areka.LocalDev', 'CN=p'), @('12345.example', 'CN=areka-localdev'),
                @('areka.localdev', 'CN=areka-localdev'), @('areka.LocalDev', 'cn=areka-localdev'), @("areka.LocalDev`u{200B}", 'CN=areka-localdev'))) {
            $e = Get-DevIdentityError (& $id $c[0] $c[1])
            Assert ($e -is [string]) "accepted: $(Show-Ascii ($c -join ' '))"
            Assert (-not $e.Contains('12345') -and -not $e.Contains('00000000')) "the error shows a value: $e"
        }

        $DEV_CERT_FRIENDLY_NAME = 'areka MSIX local dev (tools/msix-local.ps1)'
        $now = [datetime]'2030-06-01'
        $cert = {
            param($Id, $Subject = 'CN=areka-localdev', $Friendly = $DEV_CERT_FRIENDLY_NAME, $From = '2029-01-01', $To = '2031-01-01', $Key = $true)
            [pscustomobject]@{ Thumbprint = $Id; Subject = $Subject; FriendlyName = $Friendly; NotBefore = [datetime]$From; NotAfter = [datetime]$To; HasPrivateKey = $Key }
        }
        $all = @((& $cert 'subject' 'CN=areka-localdev2'), (& $cert 'friendly' -Friendly ''), (& $cert 'case' -Friendly $DEV_CERT_FRIENDLY_NAME.ToUpperInvariant()),
            (& $cert 'expired' -To '2030-05-31'), (& $cert 'future' -From '2030-06-02'), (& $cert 'nokey' -Key $false), (& $cert 'good'), (& $cert 'newer' -To '2032-01-01'))
        $own = @(Select-OwnCertificates $all)
        Assert (($own.Thumbprint -join ',') -ceq 'expired,future,nokey,good,newer') "own: $($own.Thumbprint -join ',')"
        Assert ((Select-UsableCertificate $own $now).Thumbprint -ceq 'newer') 'usable'
        Assert ($null -eq (Select-UsableCertificate @($own | Where-Object Thumbprint -In 'expired', 'future', 'nokey') $now)) 'an unusable one is taken'
        Assert (@(Select-OwnCertificates @()).Count -eq 0 -and $null -eq (Select-UsableCertificate @() $now)) 'empty store'

        # The command has a line of its own, so that it can be copied whole.
        $lines = @(Write-TrustCommand 'C:\a b\areka-localdev.cer' 6>&1 | ForEach-Object { "$_".Trim() })
        Assert ($lines -ccontains 'certutil -addstore TrustedPeople "C:\a b\areka-localdev.cer"') "trust command: $($lines -join ' | ')"

        # The command is of use only when the .cer at hand is the one that signed the package.
        $DEV_CER = 'C:\w\areka-localdev.cer'
        foreach ($c in @(, @('AA', 'AA', $true) + , @('AA', 'BB', $false) + , @('AA', '', $false) + , @('', '', $false))) {
            $text = "$(Write-UntrustedHelp $c[0] $c[1] 6>&1)"
            Assert ($text.Contains('certutil') -eq $c[2] -and $text.Contains(' sign -Path') -ne $c[2]) "help for signer '$($c[0])', cer '$($c[1])': $text"
        }

        $pkg = { param($Name, $Publisher, $Version) [pscustomobject]@{ Name = $Name; Publisher = $Publisher; Version = $Version; InstallLocation = "C:\Apps\$Name" } }
        $dev = & $pkg 'areka.LocalDev' 'CN=areka-localdev' '0.10.0.0'
        $picked = @(Select-DevPackages @((& $pkg '12345.example' 'CN=areka-localdev' '1.0.0.0'), (& $pkg 'areka.LocalDev' 'CN=p' '1.0.0.0'),
                (& $pkg 'areka.localdev' 'CN=areka-localdev' '1.0.0.0'), (& $pkg "areka.LocalDev`u{200B}" 'CN=areka-localdev' '1.0.0.0'), $dev))
        Assert ($picked.Count -eq 1 -and [object]::ReferenceEquals($picked[0], $dev)) "removal targets: $($picked.Count)"
        Assert (@(Select-DevPackages @()).Count -eq 0 -and @(Select-DevPackages $null).Count -eq 0) 'removal targets from nothing'

        foreach ($c in @(@('0.10.0.0', 1), @('0.9.0.0', 1), @('0.10.0.1', 0), @('0.11.0.0', 0))) {
            $n = @(Select-BlockingPackages @($dev) ([version]$c[0])).Count
            Assert ($n -eq $c[1]) "installing $($c[0]) over 0.10.0.0 removes $n"
        }
        Assert (@(Select-BlockingPackages @() ([version]'1.0.0.0')).Count -eq 0) 'nothing installed'

        $process = { param($Id, $Path) [pscustomobject]@{ Id = $Id; Path = $Path } }
        $running = @(Select-PackageProcesses @((& $process 1 $null), (& $process 2 'C:\Apps\areka.LocalDev2\areka.exe'), (& $process 3 'c:\apps\areka.localdev\areka.exe'), (& $process 4 'C:\zip\areka.exe')) @($dev))
        Assert (($running.Id -join ',') -ceq '3') "running: $($running.Id -join ',')"

        # The text is run by a real parser with a stand-in for the cmdlet: every path must arrive whole, as one literal.
        function Add-AppxPackage([string[]]$Path, [string[]]$DependencyPath) { $script:added = @{ Path = $Path; Dep = $DependencyPath } }
        $odd = "C:\a b[1]\it's `u{2019}`u{3042} `$(x);`"``\a.msix"
        foreach ($deps in @(), @($odd), @($odd, 'C:\b.appx')) {
            $script:added = $null
            & ([scriptblock]::Create((New-AddPackageCommand $odd $deps)))
            Assert ($script:added.Path.Count -eq 1 -and [WildcardPattern]::Unescape($script:added.Path[0]) -ceq $odd) 'the path of the package changed'
            $got = @($script:added.Dep | Where-Object { $_ } | ForEach-Object { [WildcardPattern]::Unescape($_) })
            Assert (($got -join '|') -ceq ($deps -join '|')) "dependency paths: $($got.Count) of $($deps.Count)"
        }
        Assert ([WildcardPattern]::new($script:added.Path[0]).IsMatch($odd)) 'brackets in the path act as wildcards'
    }
    'msix sandbox log'           = {
        $good = 'a', $LOG_MARKER_WINDOWS, $LOG_MARKER_GREETING, 'b'
        $judge = {
            param([string[]]$Lines)
            $rows = @(Test-SandboxRun ($Lines -join "`r`n"))
            Assert (($rows.Name | Sort-Object) -join ',' -ceq 'ghost window opened,no SHIORI connection failure,talk started') "rows: $($rows.Name -join ',')"
            Assert (@($rows | Where-Object { -not $_.Detail -or $_.Detail -cmatch '[^\x20-\x7E]' }).Count -eq 0) 'a detail is empty or not ASCII'
            @($rows | Where-Object { -not $_.Ok } | ForEach-Object Name) -join ','
        }
        $cases = @(
            , @('', $good)
            , @('ghost window opened', ($good -ne $LOG_MARKER_WINDOWS))
            , @('talk started', ($good -ne $LOG_MARKER_GREETING))
            , @('ghost window opened,talk started', @(''))
        ) + @($LOG_MARKER_FAULTS | ForEach-Object { , @('no SHIORI connection failure', ($good + "x $_")) })
        foreach ($c in $cases) {
            $r = & $judge $c[1]
            Assert (((($r -split ',') | Sort-Object) -join ',') -ceq $c[0]) "want '$($c[0])' got '$r'"
        }
    }
    'msix wack report'           = {
        $name = "`u{691C}`u{67FB}"; $text = "`u{7406}`u{7531} & 1"
        $report = {
            param([string]$Root, [string]$Doctype = '')
            "`u{FEFF}<?xml version=`"1.0`" encoding=`"utf-8`"?>`r`n<?xml-stylesheet type=`"text/xsl`" href=`"results.xsl`"?>`r`n$Doctype<$Root>`r`n" +
            "  <REQUIREMENTS>`r`n    <REQUIREMENT NUMBER=`"1`">`r`n" +
            "      <TEST NAME=`"$name`" OPTIONAL=`"TRUE`"><MESSAGES><MESSAGE TEXT=`"$($text.Replace('&', '&amp;'))`" /><MESSAGE TEXT=`"b`" /></MESSAGES><RESULT><![CDATA[FAIL]]></RESULT></TEST>`r`n" +
            "      <TEST NAME=`"p`"><MESSAGES />`r`n        <RESULT><![CDATA[PASS]]></RESULT></TEST>`r`n    </REQUIREMENT>`r`n" +
            "    <REQUIREMENT NUMBER=`"2`"><TEST NAME=`"w`"><MESSAGES><MESSAGE TEXT=`"c`" /></MESSAGES><RESULT><![CDATA[WARNING]]></RESULT></TEST></REQUIREMENT>`r`n" +
            "  </REQUIREMENTS>`r`n  <APPLICATIONS><TEST NAME=`"not an item`"><RESULT>FAIL</RESULT></TEST></APPLICATIONS>`r`n</REPORT>"
        }
        foreach ($overall in 'PASS', 'WARNING', 'FAIL') {
            $r = Read-WackReport (& $report "REPORT OVERALL_RESULT=`"$overall`"")
            Assert ($r.Overall -ceq $overall) "overall: want $overall got $(Show-Ascii $r.Overall)"
            # An item that failed does not depend on the overall result.
            $got = @($r.Items | ForEach-Object { "$($_.Result) $($_.Name) $($_.Messages.Count) $($_.Messages -join '/')" }) -join '|'
            Assert ($got -ceq "FAIL $name 2 $text/b|PASS p 0 |WARNING w 1 c") "${overall}: items: $(Show-Ascii $got 0)"
            Assert ($r.Items[1].Messages -is [array]) 'no messages is not an empty array'
        }
        $r = Read-WackReport '<REPORT OVERALL_RESULT="PASS"/>'
        Assert ($r.Items -is [array] -and $r.Items.Count -eq 0) 'no items is not an empty array'

        foreach ($bad in '', 'x', (& $report 'REPORT OVERALL_RESULT="PASS"').Replace('</REPORT>', "`u{691C}")) {
            Assert-Throws { Read-WackReport $bad } 'WACK report does not parse as XML' "broken: $(Show-Ascii $bad)"
        }
        foreach ($root in 'REPORT', 'REPORT OVERALL_RESULT=""', 'REPORT OVERALL_RESULT=" "', 'REPORT overall_result="PASS"') {
            Assert-Throws { Read-WackReport (& $report $root) } 'WACK report has no overall result' $root
        }
        Assert-Throws { Read-WackReport '<OTHER OVERALL_RESULT="PASS"/>' } 'WACK report has no overall result' 'other root'

        $outside = Join-Path $base 'wack outside.txt'
        [IO.File]::WriteAllText($outside, 'OUTSIDE')
        $xml = (& $report 'REPORT OVERALL_RESULT="PASS"' "<!DOCTYPE REPORT [<!ENTITY e SYSTEM `"$([Uri]::new($outside).AbsoluteUri)`">]>").Replace('<![CDATA[PASS]]>', '&e;')
        $got = try { (Read-WackReport $xml).Items[1].Result } catch { '' }
        Assert (-not $got) "a file outside the report was read: $(Show-Ascii $got)"
    }
    'msix sandbox files'         = {
        . (Get-LocalFunctions)
        $in = "C:\a & b\<it's> `u{3042}\in"
        $doc = [Xml.XmlDocument]::new()
        $doc.LoadXml((New-SandboxConfig $in 'C:\r&d\out'))
        $value = { param($XPath) @($doc.SelectNodes($XPath) | ForEach-Object { $_.InnerText }) -join '|' }
        Assert ((& $value '/Configuration/Networking') -ceq 'Disable') 'networking'
        Assert ((& $value '/Configuration/vGPU') -ceq 'Enable') 'vGPU'
        Assert ((& $value '//MappedFolder/HostFolder') -ceq "$in|C:\r&d\out") 'host folders'
        Assert ((& $value '//MappedFolder/SandboxFolder') -ceq 'C:\in|C:\out') 'sandbox folders'
        # A folder without ReadOnly is writable, so each one must say it.
        Assert ((& $value '//MappedFolder/ReadOnly') -ceq 'true|false') 'only the out folder is writable'
        Assert ((& $value '/Configuration/LogonCommand/Command') -ceq 'powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\in\guest.ps1') 'logon command'

        $SANDBOX_TIMEOUT_SEC = 600
        $dir = Join-Path $base 'sandbox files [1]'
        $judge = {
            param([hashtable]$Files)
            $out = [IO.Directory]::CreateDirectory((Join-Path $dir (++$script:sandboxCase))).FullName
            foreach ($f in $Files.Keys) {
                $null = [IO.Directory]::CreateDirectory((Split-Path -Parent "$out/$f"))
                [IO.File]::WriteAllText("$out/$f", $Files[$f])
            }
            Get-SandboxVerdict $out
        }
        $script:sandboxCase = 0
        $log = $LOG_MARKER_WINDOWS, $LOG_MARKER_GREETING -join "`r`n"
        $v = & $judge @{ 'result.txt' = "ok`r`n"; 'logs/1-areka-2026-01-01.log' = $log }
        Assert ($v.Ok -and $v.Lines.Count -eq 3 -and @($v.Lines | Where-Object { $_.StartsWith('PASS ') }).Count -eq 3) "pass: $(Show-Ascii ($v.Lines -join ' | ') 0)"
        $v = & $judge @{ 'result.txt' = "ok`r`n"; 'logs/1-areka-2026-01-01.log' = $LOG_MARKER_WINDOWS; 'logs/2-areka-2026-01-02.log' = $LOG_MARKER_GREETING }
        Assert $v.Ok 'two logs are not read as one'
        $v = & $judge @{ 'result.txt' = "ok`r`n"; 'logs/1-areka-2026-01-01.log' = $LOG_MARKER_WINDOWS }
        Assert (-not $v.Ok -and @($v.Lines -cmatch '\AFAIL ').Count -eq 1 -and "$($v.Lines)".Contains('FAIL talk started')) "one condition: $($v.Lines -join ' | ')"
        # The log is good, but the guest says that it stopped.
        $v = & $judge @{ 'result.txt' = "logs FAIL `u{4E0D}`u{6B63}`r`n"; 'logs/1-areka-2026-01-01.log' = $log }
        Assert (-not $v.Ok -and "$($v.Lines)".Contains("logs FAIL `u{4E0D}`u{6B63}")) "guest failure: $(Show-Ascii "$($v.Lines)" 0)"
        $v = & $judge @{ 'result.txt' = '' }
        Assert (-not $v.Ok) 'an empty result passes'
        $v = & $judge @{ 'progress.txt' = "start ok`r`ncert ok`r`nframew" }
        Assert (-not $v.Ok -and "$($v.Lines)".EndsWith('last stage: cert ok')) "timeout: $($v.Lines)"
        foreach ($files in @{}, @{ 'progress.txt' = '' }, @{ 'progress.txt' = 'star' }) {
            $v = & $judge $files
            Assert (-not $v.Ok -and "$($v.Lines)".Contains('last stage: none')) "timeout before any stage: $($v.Lines)"
        }

        $file = Join-Path $dir 'held.txt'
        $held = [IO.File]::Open($file, 'Create', 'Write', 'ReadWrite')
        try {
            $held.Write([Text.Encoding]::UTF8.GetBytes("a `u{3042}")); $held.Flush()
            Assert ((Read-GuestText $file) -ceq "a `u{3042}") 'a file being written is not read'
        } finally { $held.Dispose() }
        Assert ($null -eq (Read-GuestText "$file.none") -and $null -eq (Read-GuestText "$dir/none/a.txt")) 'missing file'
        $held = [IO.File]::Open($file, 'Open', 'ReadWrite', 'None')
        try { Assert ($null -eq (Read-GuestText $file)) 'a file held alone' } finally { $held.Dispose() }
    }
    # The whole operation with stand-ins for the signature, the processes and the launch, so no Sandbox opens.
    'msix sandbox operation'     = {
        . (Get-LocalFunctions)
        $EXIT_FAILED = 1; $EXIT_CHECK_FAILED = 2; $EXIT_BAD_ARGS = 3
        $MACHINE_ARCH = 'x64'
        $SANDBOX_GUEST = Join-Path $PSScriptRoot 'msix-sandbox-guest.ps1'
        $dir = Join-Path $base 'sandbox run & [1]'
        $need = '<PackageDependency Name="Fw.A" MinVersion="2.0.0.0"/><PackageDependency Name="Fw.B" MinVersion="1.0.0.0"/>'
        $signed = New-TestPackage "$dir/p[1].msix" 'n' 'x64' '1.0.0.0' $need -Signed
        $unsigned = New-TestPackage "$dir/unsigned.msix" 'n' 'x64' '1.0.0.0' $need
        $other = New-TestPackage "$dir/other.msix" 'n' 'arm64' '1.0.0.0' $need -Signed
        # Two frameworks whose files have the same name
        $null = New-TestPackage "$dir/fw/a/x.msix" 'Fw.A' 'x64' '2.0.0.0'
        $null = New-TestPackage "$dir/fw/b/x.msix" 'Fw.B' 'x64' '1.0.0.0'
        $null = New-TestPackage "$dir/half/x.msix" 'Fw.B' 'x64' '1.0.0.0'
        $null = [IO.Directory]::CreateDirectory("$dir/empty")

        function Read-DevPackage([string]$Path) { [pscustomobject]@{ File = $Path; Info = Read-MsixInfo $Path $MACHINE_ARCH } }
        function Get-DevCerThumbprint { $c['Cer'] ?? 'AA' }
        function Get-AuthenticodeSignature([string]$LiteralPath) {
            $status = $LiteralPath.StartsWith("$dir/fw") -or $LiteralPath.StartsWith("$dir\fw") ? ($c['FwStatus'] ?? 'Valid') : ($c['Status'] ?? 'UnknownError')
            [pscustomobject]@{ Status = $status; SignerCertificate = [pscustomobject]@{ Thumbprint = 'AA' } }
        }
        # vmmemCmZygote stays after the Sandbox is closed.
        function Get-Process([string]$Name) {
            @('vmmemCmZygote') + @(if ($script:sandboxOpened ? $c['Left'] : $c['Open']) { 'WindowsSandboxServer' }) |
                Where-Object { $_ -like $Name } | ForEach-Object { [pscustomobject]@{ Name = $_ } }
        }
        function Stop-Process { throw 'the Sandbox is closed by this tool' }
        function Write-GuestFiles {
            foreach ($f in ($c['Out'] ?? @{}).Keys) {
                $null = [IO.Directory]::CreateDirectory((Split-Path -Parent "$($script:sandboxOut)/$f"))
                [IO.File]::WriteAllText("$($script:sandboxOut)/$f", $c.Out[$f])
            }
        }
        # With Late the files appear only at that sleep of the wait, after Start-Process has returned.
        function Start-Sleep { if (++$script:sandboxSlept -eq $c['Late']) { Write-GuestFiles } }
        function Start-Process([string]$FilePath, [string]$ArgumentList) {
            $script:sandboxOpened++
            Assert ($FilePath -ceq $SANDBOX_EXE) "opened: $FilePath"
            $doc = [Xml.XmlDocument]::new()
            $doc.Load($ArgumentList.Trim('"'))
            $in, $script:sandboxOut = @($doc.SelectNodes('//HostFolder') | ForEach-Object { $_.InnerText })
            $script:sandboxIn = @(Get-ChildItem -LiteralPath $in -Recurse -File | ForEach-Object { [IO.Path]::GetRelativePath($in, $_.FullName).Replace('\', '/') } | Sort-Object) -join ','
            if (-not $c['Late']) { Write-GuestFiles }
        }
        $exe = Join-Path $PSScriptRoot 'msix-local.ps1'
        $log = $LOG_MARKER_WINDOWS, $LOG_MARKER_GREETING -join "`n"
        $cases = @(
            @{ Name = 'pass'; Code = 1; Want = 'PASS talk started'; Out = @{ 'result.txt' = 'ok'; 'logs/1-a.log' = $log } }
            @{ Name = 'fault'; Code = 2; Want = 'FAIL no SHIORI connection failure'; Out = @{ 'result.txt' = 'ok'; 'logs/1-a.log' = ($log, $LOG_MARKER_FAULTS[0] -join "`n") } }
            @{ Name = 'guest'; Code = 2; Want = 'package FAIL \\u4E0D'; Out = @{ 'result.txt' = "package FAIL `u{4E0D}" } }
            @{ Name = 'late'; Code = 1; Want = 'PASS talk started'; Late = 2; Out = @{ 'result.txt' = 'ok'; 'logs/1-a.log' = $log } }
            @{ Name = 'timeout'; Code = 2; Want = 'last stage: start ok'; Print = 'left open'; Never = 'no longer running'; Left = $true; Out = @{ 'progress.txt' = "start ok`r`n" } }
            @{ Name = 'closed'; Code = 2; Want = 'last stage: start ok'; Print = 'no longer running'; Never = 'left open'; Out = @{ 'progress.txt' = "start ok`r`n" } }
            @{ Name = 'disabled'; Code = 3; Want = 'restart.*dism\.exe /online /enable-feature /featurename:Containers-DisposableClientVM /all /norestart'; Exe = "$dir/none.exe" }
            @{ Name = 'open'; Code = 3; Want = 'already open'; Open = $true }
            @{ Name = 'unsigned'; Code = 3; Want = 'not signed'; Path = $unsigned }
            @{ Name = 'cpu'; Code = 3; Want = 'for arm64'; Path = $other }
            @{ Name = 'other-cer'; Code = 3; Want = 'sign -Path'; Cer = 'BB' }
            @{ Name = 'damaged'; Code = 3; Want = 'HashMismatch'; Status = 'HashMismatch' }
            @{ Name = 'fw-damaged'; Code = 3; Want = 'UnknownError'; FwStatus = 'UnknownError' }
            @{ Name = 'fw-empty'; Code = 3; Want = 'Fw\.A 2\.0\.0\.0.*Fw\.B 1\.0\.0\.0'; Fw = "$dir/empty" }
            @{ Name = 'fw-half'; Code = 3; Want = 'Fw\.A 2\.0\.0\.0'; Fw = "$dir/half" }
            @{ Name = 'fw-none'; Code = 3; Want = 'folder not found'; Fw = "$dir/none" }
        )
        foreach ($c in $cases) {
            $LOCAL_DIR = Join-Path $dir $c.Name
            $DEV_CER = "$dir/areka-localdev.cer"
            [IO.File]::WriteAllText($DEV_CER, 'cer')
            $SANDBOX_EXE = $c['Exe'] ?? $exe
            $SANDBOX_TIMEOUT_SEC = $c['Late'] ? 5 : 0
            $script:sandboxOpened = 0; $script:sandboxSlept = 0; $script:sandboxIn = ''
            $script:ExitCode = $EXIT_BAD_ARGS
            $text = @(try { Invoke-Sandbox ($c['Path'] ?? $signed) ($c['Fw'] ?? "$dir/fw") 6>&1 } catch { $_.Exception.Message }) -join ' '
            Assert ($text -cmatch $c.Want) "$($c.Name): $(Show-Ascii $text 0)"
            if ($c['Print']) { Assert ($text.Contains($c.Print) -and -not $text.Contains($c.Never)) "$($c.Name): $(Show-Ascii $text 0)" }
            Assert ($script:ExitCode -eq $c.Code) "$($c.Name): exit code $($script:ExitCode)"
            Assert ($script:sandboxOpened -eq [int]($c.Code -ne 3)) "$($c.Name): opened $($script:sandboxOpened)"
            if ($c.Code -eq 3) { Assert (-not [IO.Directory]::Exists($LOCAL_DIR)) "$($c.Name): wrote files"; continue }
            Assert ($script:sandboxIn -ceq 'areka-localdev.cer,frameworks/Fw.A.msix,frameworks/Fw.B.msix,guest.ps1,p[1].msix') "$($c.Name): in: $($script:sandboxIn)"
            $verdict = [IO.File]::ReadAllText(@(Get-ChildItem -LiteralPath $LOCAL_DIR -Recurse -Filter verdict.txt)[0].FullName)
            Assert ((Show-Ascii $verdict 0) -cmatch $c.Want) "$($c.Name): verdict.txt: $(Show-Ascii $verdict 0)"
        }
        # Outside the try: a pass returns, and only then does the exit code become 0.
        $c = $cases[0]
        $LOCAL_DIR = Join-Path $dir 'pass again'; $SANDBOX_EXE = $exe
        $null = Invoke-Sandbox $signed "$dir/fw" 6>&1
    }
    # The whole operation with stand-ins for the rights, the session and appcert, so appcert never starts.
    'msix wack operation'        = {
        . (Get-LocalFunctions)
        $EXIT_FAILED = 1; $EXIT_CHECK_FAILED = 2; $EXIT_BAD_ARGS = 3
        $MACHINE_ARCH = 'x64'
        $dir = Join-Path $base 'wack run & [1]'
        # A store package is never signed.
        $store = New-TestPackage "$dir/p[1].msix" '12345.example' 'x64' '1.0.0.0'
        $signed = New-TestPackage "$dir/signed.msix" 'n' 'x64' '1.0.0.0' -Signed
        $name = "`u{691C}`u{67FB}"; $why = "`u{7406}`u{7531}"
        $report = {
            param([string]$Overall)
            "<REPORT OVERALL_RESULT=`"$Overall`"><REQUIREMENTS><REQUIREMENT>" +
            "<TEST NAME=`"ok-item`"><MESSAGES><MESSAGE TEXT=`"ok-text`"/></MESSAGES><RESULT>PASS</RESULT></TEST>" +
            "<TEST NAME=`"$name`"><MESSAGES><MESSAGE TEXT=`"$why`"/><MESSAGE TEXT=`"second`"/></MESSAGES><RESULT>FAIL</RESULT></TEST>" +
            "<TEST NAME=`"warn-item`"><MESSAGES/><RESULT>WARNING</RESULT></TEST>" +
            "<TEST NAME=`"empty-item`"><MESSAGES/><RESULT></RESULT></TEST>" +
            "<TEST NAME=`"none-item`"><MESSAGES/></TEST>" +
            "<TEST NAME=`"odd-item`"><MESSAGES/><RESULT>pass</RESULT></TEST></REQUIREMENT></REQUIREMENTS></REPORT>"
        }
        function Test-Elevated { -not $c['Plain'] }
        function Get-SessionId { $c['Session'] ?? 1 }
        function Invoke-AppCert([string[]]$Arguments) {
            $script:wackCalls += , $Arguments
            Write-Host 'stub appcert'
            if ($Arguments[0] -eq 'reset') { return [int]$c['ResetCode'] }
            if ($null -ne $c['Report']) { [IO.File]::WriteAllText($Arguments[-1], $c.Report) }
            [int]$c['TestCode']
        }
        $cases = @(
            @{ Name = 'warning'; Code = 1; Want = 'overall result: WARNING' ; Report = & $report 'WARNING' }
            @{ Name = 'signed'; Code = 1; Want = 'overall result: WARNING'; Path = $signed; Report = & $report 'WARNING' }
            @{ Name = 'pass'; Code = 1; Want = 'overall result: PASS'; Report = & $report 'PASS' }
            @{ Name = 'fail'; Code = 2; Want = 'overall result: FAIL'; Report = & $report 'FAIL' }
            @{ Name = 'odd'; Code = 2; Want = 'overall result: warning'; Report = & $report 'warning' }
            @{ Name = 'no-report'; Code = 1; Want = 'no report.*code 5'; TestCode = 5 }
            @{ Name = 'broken'; Code = 1; Want = 'does not parse'; Report = '<REPORT' }
            @{ Name = 'reset'; Code = 1; Want = 'reset exited with code 7'; ResetCode = 7; Report = & $report 'PASS' }
            @{ Name = 'plain'; Code = 3; Want = 'needs administrator rights'; Plain = $true; Session = 0; Appcert = "$dir/none.exe" }
            @{ Name = 'session'; Code = 3; Want = 'session 0'; Session = 0; Appcert = "$dir/none.exe" }
            @{ Name = 'no-appcert'; Code = 3; Want = 'appcert\.exe not found.*install'; Appcert = "$dir/none.exe" }
            @{ Name = 'missing'; Code = 3; Want = 'file not found'; Path = "$dir/none.msix" }
            @{ Name = 'upload'; Code = 3; Want = 'not a \.msix or \.msixbundle'; Path = "$dir/p.msixupload" }
        )
        foreach ($c in $cases) {
            $LOCAL_DIR = Join-Path $dir $c.Name
            $APPCERT = $c['Appcert'] ?? (Join-Path $PSScriptRoot 'msix-local.ps1')
            $script:wackCalls = @()
            $script:ExitCode = $EXIT_BAD_ARGS
            $pkg = $c['Path'] ?? $store
            $text = @(try { Invoke-Wack $pkg 6>&1 } catch { $_.Exception.Message }) -join "`n"
            $shown = Show-Ascii $text 0
            Assert ($text -cmatch $c.Want) "$($c.Name): $shown"
            Assert ($script:ExitCode -eq $c.Code) "$($c.Name): exit code $($script:ExitCode)"
            if ($c.Code -eq 3) {
                Assert ($script:wackCalls.Count -eq 0 -and -not [IO.Directory]::Exists($LOCAL_DIR)) "$($c.Name): appcert ran or files were written"
                continue
            }
            if ($c.Name -eq 'reset') { Assert ($script:wackCalls.Count -eq 1) "reset failed but test ran"; continue }
            Assert ($script:wackCalls.Count -eq 2 -and ($script:wackCalls[0] -join '|') -ceq 'reset') "$($c.Name): first call: $($script:wackCalls[0] -join '|')"
            $xml = $script:wackCalls[1][-1]
            Assert (($script:wackCalls[1] -join '|') -ceq "test|-appxpackagepath|$([IO.Path]::GetFullPath($pkg))|-reportoutputpath|$xml") "$($c.Name): $($script:wackCalls[1] -join '|')"
            Assert ((Split-Path -Parent $xml) -eq $LOCAL_DIR -and (Split-Path -Leaf $xml) -cmatch '\Awack-\d{8}-\d{6}\.xml\z') "$($c.Name): report path $xml"
            $before = $text.Substring(0, $text.IndexOf('stub appcert'))
            Assert ($before -cmatch 'mouse or keyboard' -and $before -cmatch '1\.5 minutes') "$($c.Name): no warning before the run"
            if (-not $c['Report'] -or $c.Name -eq 'broken') { continue }
            Assert ($text.Contains($xml) -and $text -cmatch 'items: 6, not PASS: 5') "$($c.Name): $shown"
            foreach ($w in 'FAIL \\u691C\\u67FB', '\\u7406\\u7531', 'second', 'WARNING warn-item', '\(no result\) empty-item', '\(no result\) none-item', 'pass odd-item') {
                Assert ($text -cmatch $w) "$($c.Name): not printed: $w"
            }
            Assert ($text -cnotmatch 'ok-item|ok-text|[^\x0A\x20-\x7E]') "$($c.Name): a PASS item or a non-ASCII character: $shown"
            $summary = [IO.File]::ReadAllText([IO.Path]::ChangeExtension($xml, '.txt'))
            Assert ($summary.Contains("FAIL $name") -and $summary.Contains($why)) "$($c.Name): the summary does not keep the text"
            Assert ([IO.File]::Exists($xml)) "$($c.Name): the report is gone"
        }
        # Outside the try: a pass returns, and only then does the exit code become 0.
        $c = $cases[0]
        $LOCAL_DIR = Join-Path $dir 'warning again'; $APPCERT = Join-Path $PSScriptRoot 'msix-local.ps1'
        $null = Invoke-Wack $store 6>&1
    }
    # The guest script installs a package and shuts the computer down, so here it only runs with a stand-in for every
    # command that does so, in a Windows PowerShell child that has no PATH.
    'msix sandbox guest'         = {
        $source = Join-Path $PSScriptRoot 'msix-sandbox-guest.ps1'
        Assert (Test-Path -LiteralPath $source) 'no msix-sandbox-guest.ps1'
        $text = [IO.File]::ReadAllText($source)
        Assert ($text -cnotmatch '[^\t\r\n\x20-\x7E]') 'not ASCII only: Windows PowerShell reads a file without a BOM in the ANSI code page'
        Assert ($text.Contains("'$($MSIX_DEV_IDENTITY.Name)'")) 'the package name is not the localdev one'

        $errors = $null
        $ast = [Management.Automation.Language.Parser]::ParseInput($text, [ref]$null, [ref]$errors)
        Assert (@($errors).Count -eq 0) "does not parse: $errors"
        $first = $ast.EndBlock.Statements[0].Extent.Text
        Assert ($first -cmatch '\Aif \(\[Environment\]::UserName -cne ''WDAGUtilityAccount''\) \{[^{}]*\bexit 3 \}\z') "the first statement is not the check of the Sandbox user: $first"
        $stubs = 'Import-Certificate', 'Test-Path', 'Add-AppxPackage', 'Get-AppxPackage', 'Start-Process', 'Start-Sleep', 'shutdown.exe'
        $commands = @($ast.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() ?? $_.Extent.Text } | Sort-Object -Unique)
        $unknown = @($commands | Where-Object { $_ -notin $stubs + 'Get-ChildItem', 'Where-Object', 'Sort-Object', 'Write-Output', 'Install-File', '& $STAGES[$name]' })
        Assert ($unknown.Count -eq 0) "commands without a stand-in, not run: $($unknown -join ', ')"

        $all = 'start', 'cert', 'frameworks', 'package', 'launch', 'logs'
        $boom = 'FAIL broken twice'
        # scenario, stages that pass, start of the failure line
        $cases = @(
            , @('good', 6, '')
            , @('refused', 0, '')
            , @('cert', 1, "cert $boom")
            , @('cert-gone', 1, 'cert FAIL ')
            , @('cert-empty', 1, 'cert FAIL ')
            , @('no-frameworks', 2, 'frameworks FAIL ')
            , @('frameworks', 2, "frameworks $boom")
            , @('no-package', 3, 'package FAIL ')
            , @('two-packages', 3, 'package FAIL ')
            , @('package', 3, "package $boom")
            , @('package-gone', 3, 'package FAIL ')
            , @('launch', 4, "launch $boom")
            , @('no-logs', 5, 'logs FAIL ')
            , @('no-progress', 0, 'start FAIL ')
            , @('no-result', 6, '')
        )
        $dir = Join-Path $base 'sandbox [1]'
        foreach ($c in $cases) {
            $name = $c[0]
            $root = [IO.Directory]::CreateDirectory((Join-Path $dir $name)).FullName
            foreach ($d in 'in/frameworks', 'out', 'local') { $null = [IO.Directory]::CreateDirectory("$root/$d") }
            $user = $name -eq 'refused' ? 'WDAGUtilityAccount' : [Environment]::UserName
            $guest = $text.Replace("'C:\out'", "'$("$root\out".Replace("'", "''"))'").Replace("'WDAGUtilityAccount'", "'$($user.Replace("'", "''"))'")
            Assert ($guest.Contains("$name\out'")) 'the out folder is not replaced'
            [IO.File]::WriteAllText("$root/in/guest.ps1", $guest, [Text.UTF8Encoding]::new($true))
            $files = @('areka-localdev.cer')
            if ($name -ne 'no-frameworks') { $files += 'frameworks/b.msix', 'frameworks/a.appx' }
            if ($name -ne 'no-package') { $files += 'p[1].msixbundle' }
            if ($name -eq 'two-packages') { $files += 'q.msix' }
            foreach ($f in $files) { [IO.File]::WriteAllText("$root/in/$f", '') }
            if ($name -eq 'no-progress') { $null = [IO.Directory]::CreateDirectory("$root/out/progress.txt") }
            if ($name -eq 'no-result') { $null = [IO.Directory]::CreateDirectory("$root/out/result.tmp") }
            if ($name -ne 'no-logs') {
                foreach ($l in 'Packages/areka.LocalDev_x/LocalCache/Local/areka/profile/areka/logs/areka-2.log', 'areka/profile/areka/logs/areka-2.log',
                    'areka/profile/areka/logs/other.log', 'areka/areka-3.log', 'Packages/other_x/logs/areka-4.log') {
                    $null = [IO.Directory]::CreateDirectory((Split-Path -Parent "$root/local/$l"))
                    [IO.File]::WriteAllText("$root/local/$l", "$l `u{7A93}")
                }
            }
        }

        # The stand-ins fail with an error that does not stop the caller, like the real cmdlets: the guest itself must ask for the stop.
        $harness = @"
`$ErrorActionPreference = 'Stop'; `$env:PATH = ''
function Add-Call([string]`$Text) { [IO.File]::AppendAllText("`$root\calls.txt", "`$Text``n"); if (`$scenario -eq `$Text.Split(' ')[0]) { Write-Error "broken``r``n  twice" } }
function Import-Certificate(`$FilePath, `$CertStoreLocation) { Add-Call "cert `$([IO.Path]::GetFileName(`$FilePath)) `$CertStoreLocation"; if (`$scenario -notin 'cert', 'cert-empty') { New-Object PSObject -Property @{ Thumbprint = 'AA' } } }
function Test-Path(`$LiteralPath) { Add-Call "test `$LiteralPath"; `$scenario -ne 'cert-gone' }
function Add-AppxPackage(`$Path) {
    `$kind = 'package'; if (`$Path -like '*\frameworks\*') { `$kind = 'frameworks' }
    Add-Call "`$kind `$([IO.Path]::GetFileName([WildcardPattern]::Unescape(`$Path))) `$((New-Object WildcardPattern `$Path).IsMatch([WildcardPattern]::Unescape(`$Path)))"
}
function Get-AppxPackage(`$Name) { Add-Call "get `$Name"; if (`$scenario -ne 'package-gone') { New-Object PSObject -Property @{ PackageFamilyName = 'areka.LocalDev_x' } } }
function Start-Process(`$FilePath) { Add-Call "launch `$FilePath" }
function Start-Sleep(`$Seconds) { Add-Call "sleep `$Seconds" }
function shutdown.exe { Add-Call "shutdown `$args result=`$([IO.File]::Exists("`$root\out\result.txt"))" }
foreach (`$d in [IO.Directory]::GetDirectories('$($dir.Replace("'", "''"))')) {
    `$ErrorActionPreference = 'Stop'; `$root = `$d; `$scenario = [IO.Path]::GetFileName(`$d); `$env:LOCALAPPDATA = "`$d\local"
    `$held = `$null; `$log = "`$d\local\areka\profile\areka\logs\areka-2.log"
    if ([IO.File]::Exists(`$log)) { `$held = [IO.File]::Open(`$log, 'Open', 'Write', 'ReadWrite') }
    # an error that leaves the guest is judged by the files it left
    try { `$ErrorActionPreference = 'Continue'; & ([WildcardPattern]::Escape("`$d\in\guest.ps1")) } catch { } finally { if (`$held) { `$held.Dispose() } }
}
"@
        $r = Invoke-Utf8Child powershell.exe @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($harness)))
        Assert ($r.Code -eq 0) "the child exited with code $($r.Code): $($r.Out) $($r.ErrLines -join ' ')"

        $read = { param($Path) (Test-Path -LiteralPath $Path -PathType Leaf) ? @([IO.File]::ReadAllText($Path) -split '\r?\n' | Where-Object { $_ }) : @() }
        foreach ($c in $cases) {
            $name, $passed, $failure = $c
            $root = Join-Path $dir $name
            $calls = & $read "$root/calls.txt"
            $progress = @(& $read "$root/out/progress.txt")
            $result = @(& $read "$root/out/result.txt")
            if ($name -eq 'refused') {
                Assert (-not $calls -and -not [IO.Directory]::EnumerateFileSystemEntries("$root/out").GetEnumerator().MoveNext()) "outside a Sandbox: $($calls -join ' | ')"
                continue
            }
            if ($name -eq 'no-result') {
                Assert (@($calls)[-1] -ceq 'shutdown /s /t 2 result=False') "${name}: last call: $(@($calls)[-1])"
                continue
            }
            Assert (@($calls)[-1] -ceq 'shutdown /s /t 2 result=True') "${name}: last call: $(@($calls)[-1])"
            Assert ($result.Count -eq 1 -and -not (Test-Path -LiteralPath "$root/out/result.tmp")) "${name}: result: $($result -join ' | ')"
            $want = @($all | Select-Object -First $passed | ForEach-Object { "$_ ok" })
            if ($failure) {
                Assert ($result[0].StartsWith($failure, [StringComparison]::Ordinal) -and $result[0].Length -gt $failure.Length - 1) "${name}: result: $($result[0])"
                if ($name -ne 'no-progress') { $want += $result[0] }
            } else { Assert ($result[0] -ceq 'ok') "${name}: result: $($result[0])" }
            Assert (($progress -join '|') -ceq ($want -join '|')) "${name}: progress: $($progress -join '|')"
        }

        $local = Join-Path $dir 'good/local'
        $want = 'cert areka-localdev.cer Cert:\LocalMachine\TrustedPeople', 'test Cert:\LocalMachine\TrustedPeople\AA', 'frameworks a.appx True', 'frameworks b.msix True',
            'package p[1].msixbundle True', 'get areka.LocalDev', "launch $local\Microsoft\WindowsApps\areka.exe", 'sleep 90', 'get areka.LocalDev', 'shutdown /s /t 2 result=True'
        $got = (& $read (Join-Path $dir 'good/calls.txt')) -join '|'
        Assert ($got.Replace('/', '\') -ceq ($want -join '|').Replace('/', '\')) "good: calls: $got"
        $logs = @(Get-ChildItem -LiteralPath (Join-Path $dir 'good/out/logs') | Sort-Object Name)
        Assert (($logs.Name -join ',') -ceq '1-areka-2.log,2-areka-2.log') "logs: $($logs.Name -join ',')"
        $bodies = @($logs | ForEach-Object { [IO.File]::ReadAllText($_.FullName) })
        Assert ($bodies[0].StartsWith('Packages/areka.LocalDev_x/') -and $bodies[1].StartsWith('areka/') -and $bodies[1].EndsWith("`u{7A93}")) 'the copies of the logs changed'
    }
}
