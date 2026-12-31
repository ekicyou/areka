<#
.SYNOPSIS
  Fetch the puppet models used by tests: every row of vendors/puppet_models/models.tsv is placed at
  target/puppet-models/<name>.

.DESCRIPTION
  This file is ASCII only. Runs on PowerShell 7 on Windows and Linux, from any directory:
    pwsh -NoProfile -File <repository>/tools/puppet-model-fetch.ps1 [-SelfTest]

  Row: <name><TAB><bytes><TAB><sha256><TAB><url>. A placed file with the listed SHA-256 is not
  fetched again. A fetched file is placed only when its SHA-256 is the listed one; until then it is
  <name>.part-<pid>, removed on every path but success. A failed row leaves an already placed file
  as it was and does not stop the other rows. Only https is used, also after a redirect.

  -SelfTest  No network. Fake lists with file:/// sources in
             target/puppet-model-fetch-selftest/<pid>/ (removed at the end).

  Needs curl. Output is ASCII, one line per row: present, fetched or FAILED with the reason.
  Exit code: 0 = every row is placed, 1 = a failed row or an unreadable list.
#>
#Requires -Version 7
param([switch]$SelfTest)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# Invoke-Utf8Child (UTF-8 child output) and Show-Ascii
. (Join-Path $PSScriptRoot 'tool-common.ps1')

$Root = Split-Path -Parent $PSScriptRoot
$Curl = $IsWindows ? (Join-Path $env:SystemRoot 'System32\curl.exe') : 'curl'
$script:failed = 0

function Test-Sha256([string]$Path, [string]$Sha256) {
    (Test-Path -LiteralPath $Path -PathType Leaf) -and (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -eq $Sha256
}

# Throws curl's reason on failure.
function Save-Url([string]$Url, [string]$OutFile, [switch]$AnyScheme) {
    $https = $AnyScheme ? @() : @('--proto', '=https', '--proto-redir', '=https')
    $r = Invoke-Utf8Child $Curl (@('--fail', '--location', '--silent', '--show-error', '--connect-timeout', '30',
            '--speed-limit', '1', '--speed-time', '60') + $https + @('--output', $OutFile, $Url))
    if ($r.Code) { throw "curl exit $($r.Code): $($r.ErrLines -join ' | ')" }
}

# Places one row. Returns present or fetched; throws the reason of a failure.
# -AnyScheme lets -SelfTest use file:/// sources.
function Sync-Model([string]$Row, [string]$Shelf, [switch]$AnyScheme) {
    if ($Row -cnotmatch '\A([^\t/\\]+)\t(\d+)\t([0-9a-f]{64})\t(\S+)\z') { throw 'malformed row (name, bytes, sha256, url)' }
    $name, $bytes, $sha, $url = $Matches[1..4]
    if (-not $AnyScheme -and -not $url.StartsWith('https://', 'Ordinal')) { throw "only https:// URLs are fetched: $url" }
    $path = Join-Path $Shelf $name
    $result = 'present'
    if (-not (Test-Sha256 $path $sha)) {
        $null = New-Item -ItemType Directory -Path $Shelf -Force
        $part = "$path.part-$PID"
        try {
            Save-Url $url $part -AnyScheme:$AnyScheme
            if (-not (Test-Sha256 $part $sha)) {
                throw "SHA-256 mismatch for $url (listed $sha, got $((Get-FileHash -LiteralPath $part -Algorithm SHA256).Hash.ToLowerInvariant())); not placed"
            }
            [System.IO.File]::Move($part, $path, $true)
        }
        finally { if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force } }
        $result = 'fetched'
    }
    $length = [System.IO.FileInfo]::new($path).Length
    if ("$length" -cne $bytes) { throw "the list says $bytes bytes, but the file with the listed SHA-256 has $length; correct the list" }
    $result
}

# Every row of the list: one line each. Adds the failed rows to $script:failed.
function Sync-Models([string]$List, [string]$Shelf, [switch]$AnyScheme) {
    $rows = [System.IO.File]::ReadAllLines($List)
    if (-not $rows) { throw "the list is empty: $List" }
    foreach ($row in $rows) {
        $name = Show-Ascii $row.Split("`t")[0] 0
        try { "puppet-model-fetch: ${name}: $(Sync-Model $row $Shelf -AnyScheme:$AnyScheme)" }
        catch { $script:failed++; "puppet-model-fetch: ${name}: FAILED $(Show-Ascii $_.Exception.Message 0)" }
    }
}

if ($SelfTest) {
    $base = Join-Path $Root 'target' 'puppet-model-fetch-selftest'
    $place = Join-Path $base "$PID"
    $shelf = Join-Path $place 'shelf'
    $source = Join-Path $place 'source.bin'
    $list = Join-Path $place 'models.tsv'
    $ABC_SHA = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'  # FIPS 180-2 SHA-256("abc")
    $script:fails = 0
    $script:all = [System.Collections.Generic.List[string]]::new()
    function Judge([string]$Name, [bool]$Ok) {
        if ($Ok) { "PASS $Name" } else { $script:fails++; "FAIL $Name" }
    }
    function Row([string]$Name, [string]$Url, [string]$Sha256 = $ABC_SHA, [string]$Bytes = '3') { $Name, $Bytes, $Sha256, $Url -join "`t" }
    # Runs the rows; the result is "<line without the prefix>|...|failed=<n>".
    function Run([string[]]$Rows, [switch]$AnyScheme) {
        [System.IO.File]::WriteAllText($list, ($Rows -join "`n") + "`n")
        $script:failed = 0
        $lines = [string[]]@(Sync-Models $list $shelf -AnyScheme:$AnyScheme)
        $script:all.AddRange($lines)
        (@($lines | ForEach-Object { $_ -creplace '\Apuppet-model-fetch: ', '' }) + "failed=$($script:failed)") -join '|'
    }
    function Get-Shelf {
        if (Test-Path -LiteralPath $shelf) {
            @(Get-ChildItem -LiteralPath $shelf -Force | Sort-Object Name | ForEach-Object { "$($_.Name)=$([System.IO.File]::ReadAllText($_.FullName))" }) -join '|'
        }
    }
    try {
        $null = New-Item -ItemType Directory -Path $place -Force
        [System.IO.File]::WriteAllText($source, 'abc')
        $url = ([uri]"file://$source").AbsoluteUri  # on Linux a bare /path is not cast to an absolute URI
        $gone = "$url.gone"

        Judge 'an empty shelf is fetched' ((Run (Row 'a b.inp' $url) -AnyScheme) -ceq 'a b.inp: fetched|failed=0' -and (Get-Shelf) -ceq 'a b.inp=abc')
        Judge 'a placed file is present without a fetch' ((Run (Row 'a b.inp' $gone) -AnyScheme) -ceq 'a b.inp: present|failed=0' -and (Get-Shelf) -ceq 'a b.inp=abc')
        $null = New-Item -ItemType Directory -Path $shelf -Force
        [System.IO.File]::WriteAllText((Join-Path $shelf 'a b.inp'), 'abd')
        Judge 'a failed fetch keeps the placed file' ((Run (Row 'a b.inp' $gone) -AnyScheme) -cmatch '\Aa b\.inp: FAILED .*curl exit.*\|failed=1\z' -and (Get-Shelf) -ceq 'a b.inp=abd')
        Judge 'a corrupted placed file is fetched again' ((Run (Row 'a b.inp' $url) -AnyScheme) -ceq 'a b.inp: fetched|failed=0' -and (Get-Shelf) -ceq 'a b.inp=abc')

        $other = 'f' * 64
        Judge 'a wrong SHA-256 places nothing and names both' ((Run (Row 'bad' $url $other) -AnyScheme) -cmatch "\Abad: FAILED .*$other.*$ABC_SHA.*\|failed=1\z" -and (Get-Shelf) -ceq 'a b.inp=abc')
        Judge 'a wrong SHA-256 keeps the placed file' ((Run (Row 'a b.inp' $url $other) -AnyScheme) -cmatch '\Aa b\.inp: FAILED .*\|failed=1\z' -and (Get-Shelf) -ceq 'a b.inp=abc')
        Judge 'a wrong byte count in the list is red' ((Run (Row 'a b.inp' $url $ABC_SHA '4') -AnyScheme) -cmatch '\Aa b\.inp: FAILED .*\b4 bytes.*\b3\b.*\|failed=1\z')

        $r = Run @((Row 'f' $url), (Row 'h' 'http://localhost/h'), (Row 'a b.inp' 'https://localhost/a'))
        Judge 'a url that is not https is red and the next row still runs' ($r -cmatch '\Af: FAILED only https[^|]*\|h: FAILED only https[^|]*\|a b\.inp: present\|failed=2\z' -and (Get-Shelf) -ceq 'a b.inp=abc')
        $part = Join-Path $place 'refused'
        $reason = try { Save-Url $url $part; '' } catch { $_.Exception.Message }
        Judge 'curl itself refuses a protocol other than https' ($reason -cmatch '\Acurl exit 1\b' -and -not (Test-Path -LiteralPath $part))

        $r = Run @("no tabs \ $([char]0x7248)", (Row '../up' $url), (Row 'c' $url)) -AnyScheme
        Judge 'a malformed row is red and the next row still runs' ($r -cmatch '\A[^|]*FAILED malformed[^|]*\|[^|]*FAILED malformed[^|]*\|c: fetched\|failed=2\z' -and (Get-Shelf) -ceq 'a b.inp=abc|c=abc')
        Judge 'every line is ASCII' ($script:all.Count -gt 0 -and @($script:all | Where-Object { $_ -cnotmatch '\A[\x20-\x7E]*\z' }).Count -eq 0)

        # The whole script on a fake repository: its own list, shelf and exit code.
        $repo = Join-Path $place 'repo'
        $models = Join-Path $repo 'vendors' 'puppet_models'
        $null = New-Item -ItemType Directory -Path (Join-Path $repo 'tools'), $models, (Join-Path $repo 'target' 'puppet-models') -Force
        Copy-Item -LiteralPath $PSCommandPath, (Join-Path $PSScriptRoot 'tool-common.ps1'), (Join-Path $PSScriptRoot 'utf8-child.ps1') -Destination (Join-Path $repo 'tools')
        [System.IO.File]::WriteAllText((Join-Path $repo 'target' 'puppet-models' 'm'), 'abc')
        $child = { Invoke-Utf8Child ([Environment]::ProcessPath) @('-NoProfile', '-File', (Join-Path $repo 'tools' 'puppet-model-fetch.ps1')) }
        $ok = Row 'm' 'https://localhost/m'
        foreach ($c in @(
                @('all rows placed', "$ok`n", 0, 'm: present'),
                @('a failed row', "$(Row 'f' $url)`n$ok`n", 1, 'm: present'),
                @('an empty list', '', 1, 'FAILED'),
                @('a missing list', $null, 1, 'FAILED'))) {
            $path = Join-Path $models 'models.tsv'
            if ($null -eq $c[1]) { Remove-Item -LiteralPath $path } else { [System.IO.File]::WriteAllText($path, $c[1]) }
            $r = & $child
            Judge "$($c[0]): exit code $($c[2])" ($r.Code -eq $c[2] -and $r.Out.Contains($c[3]) -and $r.Out -cmatch '\A[\x20-\x7E\r\n]*\z')
        }
    }
    catch { $script:fails++; "FAIL selftest stopped: $(Show-Ascii $_.Exception.Message 0)" }
    finally {
        if (Test-Path -LiteralPath $place) { Remove-Item -LiteralPath $place -Recurse -Force }
        if ((Test-Path -LiteralPath $base) -and @(Get-ChildItem -LiteralPath $base -Force).Count -eq 0) { Remove-Item -LiteralPath $base -Force }
    }
    if ($script:fails) { "selftest: $($script:fails) failure(s)"; exit 1 }
    'selftest: all passed'
    exit 0
}

try { Sync-Models (Join-Path $Root 'vendors' 'puppet_models' 'models.tsv') (Join-Path $Root 'target' 'puppet-models') }
catch { $script:failed++; "puppet-model-fetch: FAILED $(Show-Ascii $_.Exception.Message 0)" }
exit [int]($script:failed -gt 0)
