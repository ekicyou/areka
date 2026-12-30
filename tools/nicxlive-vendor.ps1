<#
.SYNOPSIS
  Check, verify and replace the nicxlive and Boost sources vendored in crates/nicxlive-sys/vendor.

.DESCRIPTION
  This file is ASCII only. Runs on PowerShell 7 on Windows and Linux, from any directory:
    pwsh -NoProfile -File <repository>/tools/nicxlive-vendor.ps1 [-Check | -Verify | -Update -Commit <sha> | -SelfTest]

  -Check (default)  No network, writes nothing. Compares the files under vendor/ with
                    MANIFEST.nicxlive.tsv and MANIFEST.boost.tsv, and README.md with PIN.toml.
                    Names every changed file, file not in a table, missing file, path longer than
                    100 characters (counted from vendor/) and README mismatch.
  -Verify           Network. Fetches the commit named in PIN.toml and the Boost archive, checks the
                    SHA-256 of the archive, and compares both tables and PIN.toml with them.
                    Does not write under the crate folder. It does not read the vendored files;
                    -Check does.
  -Update           Network. Replaces vendor/nicxlive, vendor/boost, both tables and PIN.toml with
                    the commit <sha> (40 hex digits) and the Boost release named in this script.
                    The same commit gives the same bytes. Nothing under the crate folder is touched
                    before everything has been fetched and checked.
  -SelfTest         No network. Calibration of -Check and of the Boost scan on small samples in
                    target/nicxlive-vendor-selftest/<pid>/ (removed at the end).

  -CrateDir names another crate folder (a sample) instead of crates/nicxlive-sys.

  Boost range: from the boost/ headers that nicxlive includes, follow every #include line and every
  quoted or bracketed boost/ path, whatever condition it is under. Each folder directly under boost/
  that holds a reached header is taken whole; reached files directly under boost/ are taken singly.

  Table line: <path from vendor/nicxlive/ or vendor/boost/><TAB><sha256>. nicxlive is in git ls-tree
  order, Boost in ordinal order. Work files are kept in target/nicxlive-vendor/.
  Needs git, curl and tar (with xz). Output is ASCII. Exit code: 0 = green, 1 = red.
#>
#Requires -Version 7
[CmdletBinding(DefaultParameterSetName = 'Check')]
param(
    [Parameter(ParameterSetName = 'Check')][switch]$Check,
    [Parameter(ParameterSetName = 'Verify', Mandatory)][switch]$Verify,
    [Parameter(ParameterSetName = 'Update', Mandatory)][switch]$Update,
    [Parameter(ParameterSetName = 'Update', Mandatory)][string]$Commit,
    [Parameter(ParameterSetName = 'SelfTest', Mandatory)][switch]$SelfTest,
    [string]$CrateDir
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# Invoke-Utf8Child (UTF-8 child output) and Show-Ascii
. (Join-Path $PSScriptRoot 'tool-common.ps1')

$NICXLIVE_URL = 'https://github.com/nijigenerate/nicxlive'
$NICXLIVE_ITEMS = 'CMakeLists.txt', 'LICENSE', 'cmake', 'core', 'fmt', 'utils'
$BOOST_VERSION = '1.90.0'
$BOOST_URL = 'https://github.com/boostorg/boost/releases/download/boost-1.90.0/boost-1.90.0-b2-nodocs.tar.xz'
$BOOST_SHA256 = '9e6bee9ab529fb2b0733049692d57d10a72202af085e553539a05b4204211a6f'
$MAX_PATH_CHARS = 100

$Root = Split-Path -Parent $PSScriptRoot
$Work = Join-Path $Root 'target' 'nicxlive-vendor'
$CrateDir = $CrateDir ? $PSCmdlet.GetUnresolvedProviderPathFromPSPath($CrateDir) : (Join-Path $Root 'crates' 'nicxlive-sys')
# Git for Windows can put a GNU tar without drive-letter support first on PATH.
$Curl = $IsWindows ? (Join-Path $env:SystemRoot 'System32\curl.exe') : 'curl'
$Tar = $IsWindows ? (Join-Path $env:SystemRoot 'System32\tar.exe') : 'tar'

function Get-Sha256Hex([string]$Path) {
    [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData([System.IO.File]::ReadAllBytes($Path))).ToLowerInvariant()
}

function Write-Lines([string]$Path, [string[]]$Lines) {
    [System.IO.File]::WriteAllText($Path, ($Lines -join "`n") + "`n")
}

function Reset-Dir([string]$Path) {
    if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Recurse -Force }
    $null = New-Item -ItemType Directory -Path $Path -Force
}

# Every file under $Dir as a / path from $Dir, in ordinal order.
function Get-RelativeFiles([string]$Dir) {
    if (-not (Test-Path -LiteralPath $Dir -PathType Container)) { return }
    $files = [string[]]@([System.IO.Directory]::EnumerateFiles($Dir, '*', 'AllDirectories') |
            ForEach-Object { [System.IO.Path]::GetRelativePath($Dir, $_).Replace([System.IO.Path]::DirectorySeparatorChar, '/') })
    [Array]::Sort($files, [System.StringComparer]::Ordinal)
    $files
}

function Get-TableLines([string]$Dir, [string[]]$Paths) {
    foreach ($p in $Paths) { "$p`t$(Get-Sha256Hex (Join-Path $Dir $p))" }
}

# Table lines to path -> sha256. Throws on a malformed line or a path listed twice.
function ConvertTo-Map([string[]]$Lines, [string]$Name) {
    $map = [System.Collections.Generic.Dictionary[string, string]]::new([System.StringComparer]::Ordinal)
    foreach ($l in $Lines) {
        if ($l -cnotmatch '\A([^\t]+)\t([0-9a-f]{64})\z') { throw "$Name has a malformed line: $l" }
        if (-not $map.TryAdd($Matches[1], $Matches[2])) { throw "$Name lists a path twice: $($Matches[1])" }
    }
    , $map
}

# Names of the differences of $Actual from $Expected (both path -> sha256).
function Compare-Map($Expected, $Actual, [string]$Prefix, [string]$Changed, [string]$Extra, [string]$Missing) {
    foreach ($k in $Expected.Keys) {
        if (-not $Actual.ContainsKey($k)) { "${Missing}: $Prefix$k" }
        elseif ($Actual[$k] -cne $Expected[$k]) { "${Changed}: $Prefix$k" }
    }
    foreach ($k in $Actual.Keys) { if (-not $Expected.ContainsKey($k)) { "${Extra}: $Prefix$k" } }
}

function Get-PinText([string]$CommitId, [string]$Date) {
    @(
        '# Written by tools/nicxlive-vendor.ps1 -Update. Do not edit by hand.'
        '[nicxlive]'
        "url = `"$NICXLIVE_URL`""
        "commit = `"$CommitId`""
        "date = `"$Date`""
        ''
        '[boost]'
        "version = `"$BOOST_VERSION`""
        "url = `"$BOOST_URL`""
        "sha256 = `"$BOOST_SHA256`""
    )
}

function Read-Pin([string]$Path) {
    $text = [System.IO.File]::ReadAllText($Path)
    if ($text -cnotmatch '(?m)^commit = "([0-9a-f]{40})"\s*$') { throw 'vendor/PIN.toml has no commit = "<40 hex digits>" line' }
    $id = $Matches[1]
    if ($text -cnotmatch '(?m)^version = "(\d+\.\d+\.\d+)"\s*$') { throw 'vendor/PIN.toml has no version = "<x.y.z>" line' }
    [pscustomobject]@{ Commit = $id; Boost = $Matches[1]; Text = $text }
}

# Every problem of the vendored tree, one line each (nothing = green).
function Test-VendorTree([string]$Crate) {
    $vendor = Join-Path $Crate 'vendor'
    $files = @(Get-RelativeFiles $vendor)
    foreach ($p in $files) {
        if ($p.Length -gt $MAX_PATH_CHARS) { "path longer than $MAX_PATH_CHARS characters ($($p.Length)): vendor/$p" }
    }

    $own = '.gitattributes', 'PIN.toml', 'MANIFEST.nicxlive.tsv', 'MANIFEST.boost.tsv'
    foreach ($n in $own) { if ($files -cnotcontains $n) { "missing file: vendor/$n" } }
    foreach ($p in $files) { if ($own -cnotcontains $p -and $p -cnotmatch '\A(nicxlive|boost)/') { "file not in a table: vendor/$p" } }

    foreach ($n in 'nicxlive', 'boost') {
        if ($files -cnotcontains "MANIFEST.$n.tsv") { continue }
        $dir = Join-Path $vendor $n
        try {
            $table = ConvertTo-Map ([System.IO.File]::ReadAllLines((Join-Path $vendor "MANIFEST.$n.tsv"))) "vendor/MANIFEST.$n.tsv"
        }
        catch { $_.Exception.Message; continue }
        $real = ConvertTo-Map @(Get-TableLines $dir (Get-RelativeFiles $dir)) $n
        if ($table.Count -eq 0) { "empty table: vendor/MANIFEST.$n.tsv" }
        Compare-Map $table $real "vendor/$n/" 'changed file' 'file not in a table' 'missing file'
    }

    $readme = Join-Path $Crate 'README.md'
    if (-not (Test-Path -LiteralPath $readme -PathType Leaf)) { 'missing file: README.md'; return }
    if ($files -cnotcontains 'PIN.toml') { return }
    try { $pin = Read-Pin (Join-Path $vendor 'PIN.toml') } catch { $_.Exception.Message; return }
    $text = [System.IO.File]::ReadAllText($readme)
    $ids = @([regex]::Matches($text, '(?i)\b[0-9a-f]{40}\b') | ForEach-Object { $_.Value } | Select-Object -Unique)
    if (($ids -join ', ') -cne $pin.Commit) {
        "README.md does not match vendor/PIN.toml: commit is $($pin.Commit), README.md has $($ids ? $ids -join ', ' : 'none')"
    }
    $versions = @([regex]::Matches($text, '(?i)\bboost\W{1,4}(\d+\.\d+\.\d+)') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
    if (($versions -join ', ') -cne $pin.Boost) {
        "README.md does not match vendor/PIN.toml: Boost is $($pin.Boost), README.md has $($versions ? $versions -join ', ' : 'none (write it as: Boost ' + $pin.Boost + ')')"
    }
}

# Files of a Boost tree ($Dir holds boost/) needed by the headers in $Seeds (boost/... paths).
function Get-BoostPaths([string]$Dir, [string[]]$Seeds) {
    $seen = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    $queue = [System.Collections.Generic.Queue[string]]::new()
    foreach ($s in $Seeds) {
        if (-not [System.IO.File]::Exists((Join-Path $Dir $s))) { throw "nicxlive includes a header that the Boost archive does not have: $s" }
        if ($seen.Add($s)) { $queue.Enqueue($s) }
    }
    while ($queue.Count) {
        $file = $queue.Dequeue()
        $folder = $file.Substring(0, $file.LastIndexOf('/') + 1)
        $text = [System.IO.File]::ReadAllText((Join-Path $Dir $file))
        $names = @([regex]::Matches($text, '[<"](boost/[^<>"\r\n]+)[>"]') | ForEach-Object { $_.Groups[1].Value }) +
        @([regex]::Matches($text, '(?m)^[ \t]*#[ \t]*include[ \t]*"([^"\r\n]+)"') | ForEach-Object { $folder + $_.Groups[1].Value })
        foreach ($n in $names) {
            $full = [System.IO.Path]::GetFullPath((Join-Path $Dir $n))
            $p = [System.IO.Path]::GetRelativePath($Dir, $full).Replace([System.IO.Path]::DirectorySeparatorChar, '/')
            if ($p.StartsWith('boost/', 'Ordinal') -and -not $seen.Contains($p) -and [System.IO.File]::Exists($full)) {
                $null = $seen.Add($p)
                $queue.Enqueue($p)
            }
        }
    }
    $folders = @($seen | Where-Object { $_.Split('/').Count -gt 2 } | ForEach-Object { $_.Split('/')[1] } | Select-Object -Unique)
    $paths = [string[]]@(
        $seen | Where-Object { $_.Split('/').Count -eq 2 }
        foreach ($f in $folders) { Get-RelativeFiles (Join-Path $Dir 'boost' $f) | ForEach-Object { "boost/$f/$_" } }
    )
    [Array]::Sort($paths, [System.StringComparer]::Ordinal)
    $paths
}

function Invoke-Tool([string]$Command, [string[]]$Arguments) {
    $r = Invoke-Utf8Child $Command $Arguments
    if ($r.Code) { throw "$(Split-Path -Leaf $Command) exited with code $($r.Code): $($r.ErrLines -join ' | ')" }
    $r.Out
}

# Fetches the commit and returns its byte-exact tree: Dir, Date, Paths (git ls-tree order).
function Get-Upstream([string]$CommitId) {
    $dir = Join-Path $Work 'nicxlive'
    Reset-Dir $dir
    $gitDir = Join-Path $dir '.git'
    # Without --git-dir, a broken folder here would make git act on the areka repository around it.
    $git = '--git-dir', $gitDir, '--work-tree', $dir, '-c', 'core.longpaths=true'
    $null = Invoke-Tool git ($git + @('init', '--quiet'))
    # Highest-priority attributes: no conversion of any kind, whatever the user's git settings are.
    $null = New-Item -ItemType Directory -Path (Join-Path $gitDir 'info') -Force
    Write-Lines (Join-Path $gitDir 'info' 'attributes') '* -text -ident -filter -working-tree-encoding'
    $null = Invoke-Tool git ($git + @('fetch', '--quiet', '--depth', '1', $NICXLIVE_URL, $CommitId))
    $null = Invoke-Tool git ($git + @('checkout', '--quiet', '--force', '--detach', $CommitId))
    $date = (Invoke-Tool git ($git + @('show', '--no-patch', '--format=%cs', $CommitId))).Trim()
    $paths = foreach ($e in (Invoke-Tool git ($git + @('ls-tree', '-r', '-z', '--full-tree', $CommitId, '--') + $NICXLIVE_ITEMS)).Split([char]0, [System.StringSplitOptions]::RemoveEmptyEntries)) {
        if ($e -cnotmatch '\A100(?:644|755) blob [0-9a-f]+\t([^\t\r\n]+)\z') { throw "upstream has an entry that is not a plain file: $e" }
        $Matches[1]
    }
    foreach ($i in $NICXLIVE_ITEMS) {
        if (-not @($paths | Where-Object { $_ -ceq $i -or $_.StartsWith("$i/", 'Ordinal') })) { throw "upstream commit $CommitId has no $i" }
    }
    [pscustomobject]@{ Dir = $dir; Date = $date; Paths = [string[]]$paths }
}

# Fetches (once) and unpacks the Boost archive. Returns the folder that holds boost/ and LICENSE_1_0.txt.
function Get-BoostTree {
    $archive = Join-Path $Work ($BOOST_URL.Split('/')[-1])
    if (-not (Test-Path -LiteralPath $archive -PathType Leaf)) {
        $part = "$archive.part-$PID"
        try {
            $null = Invoke-Tool $Curl @('--fail', '--location', '--silent', '--show-error', '--connect-timeout', '30',
                '--speed-limit', '1', '--speed-time', '60', '--proto', '=https', '--proto-redir', '=https', '--output', $part, $BOOST_URL)
            Move-Item -LiteralPath $part -Destination $archive -Force
        }
        finally { if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force } }
    }
    $sha = Get-Sha256Hex $archive
    if ($sha -cne $BOOST_SHA256) {
        Remove-Item -LiteralPath $archive -Force
        throw "the Boost archive does not match (expected SHA-256 $BOOST_SHA256, got $sha); removed $archive"
    }
    $dir = Join-Path $Work 'boost'
    Reset-Dir $dir
    $top = "boost-$BOOST_VERSION"
    $null = Invoke-Tool $Tar @('-xf', $archive, '-C', $dir, "$top/LICENSE_1_0.txt", "$top/boost")
    Join-Path $dir $top
}

# Both sources as they must be vendored: Name, Dir, Paths, Lines (table), plus the PIN.toml text.
function Get-Sources([string]$CommitId) {
    $null = New-Item -ItemType Directory -Path $Work -Force
    $up = Get-Upstream $CommitId
    $boostDir = Get-BoostTree
    $seeds = [string[]]@($up.Paths | Where-Object { $_ -cmatch '\A(core|fmt|utils)/' } | ForEach-Object {
            [regex]::Matches([System.IO.File]::ReadAllText((Join-Path $up.Dir $_)), '(?m)^[ \t]*#[ \t]*include[ \t]*[<"](boost/[^>"\r\n]+)[>"]')
        } | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
    [Array]::Sort($seeds, [System.StringComparer]::Ordinal)
    $boostPaths = [string[]](@('LICENSE_1_0.txt') + @(Get-BoostPaths $boostDir $seeds))
    [Array]::Sort($boostPaths, [System.StringComparer]::Ordinal)
    [pscustomobject]@{
        Pin   = (Get-PinText $CommitId $up.Date) -join "`n"
        Seeds = $seeds
        Trees = @(
            [pscustomobject]@{ Name = 'nicxlive'; Dir = $up.Dir; Paths = $up.Paths; Lines = [string[]]@(Get-TableLines $up.Dir $up.Paths) }
            [pscustomobject]@{ Name = 'boost'; Dir = $boostDir; Paths = $boostPaths; Lines = [string[]]@(Get-TableLines $boostDir $boostPaths) }
        )
    }
}

function Show-Sources($Sources) {
    "nicxlive-vendor: headers nicxlive includes: $($Sources.Seeds -join ', ')"
    $boost = $Sources.Trees[1].Paths
    $folders = @($boost | Where-Object { $_.Split('/').Count -gt 2 } | ForEach-Object { $_.Split('/')[1] } | Select-Object -Unique)
    $top = @($boost | Where-Object { $_.Split('/').Count -eq 2 })
    "nicxlive-vendor: nicxlive $($Sources.Trees[0].Paths.Count) files; Boost $($boost.Count) files ($($folders.Count) folders, $($top.Count) files directly under boost/)"
}

if ($SelfTest) {
    $base = Join-Path $Root 'target' 'nicxlive-vendor-selftest'
    $place = Join-Path $base "$PID"
    $script:fails = 0
    function Judge([string]$Name, [bool]$Ok) {
        if ($Ok) { "PASS $Name" } else { $script:fails++; "FAIL $Name" }
    }
    function Write-Sample([string]$Path, [string]$Text) {
        $null = New-Item -ItemType Directory -Path (Split-Path -Parent $Path) -Force
        [System.IO.File]::WriteAllText($Path, $Text)
    }
    $id = '0123456789abcdef0123456789abcdef01234567'
    $longName = 'core/' + ('n' * 100) + '.hpp'
    # A green crate folder; $Long adds a listed file whose path is too long.
    function New-Sample([string]$Crate, [switch]$Long) {
        Reset-Dir $Crate
        $v = Join-Path $Crate 'vendor'
        Write-Sample (Join-Path $v 'nicxlive/core/a.cpp') "int a;`n"
        Write-Sample (Join-Path $v 'nicxlive/LICENSE') "text`r`n"
        if ($Long) { Write-Sample (Join-Path $v "nicxlive/$longName") 'x' }
        Write-Sample (Join-Path $v 'boost/boost/config.hpp') "#pragma once`n"
        Write-Sample (Join-Path $v '.gitattributes') "* -text`n"
        foreach ($n in 'nicxlive', 'boost') {
            $d = Join-Path $v $n
            Write-Lines (Join-Path $v "MANIFEST.$n.tsv") (Get-TableLines $d (Get-RelativeFiles $d))
        }
        Write-Lines (Join-Path $v 'PIN.toml') (Get-PinText $id '2026-01-02')
        Write-Sample (Join-Path $Crate 'README.md') "Built from nicxlive $id with Boost $BOOST_VERSION.`n"
    }
    try {
        $crate = Join-Path $place 'crate'
        $core = Join-Path $crate 'vendor/nicxlive/core/a.cpp'
        $readme = Join-Path $crate 'README.md'
        $pwsh = [Environment]::ProcessPath

        New-Sample $crate
        Judge 'untouched sample is green' (@(Test-VendorTree $crate).Count -eq 0)
        $r = Invoke-Utf8Child $pwsh @('-NoProfile', '-File', $PSCommandPath, '-CrateDir', $crate)
        Judge 'untouched sample exits 0' ($r.Code -eq 0)

        $cases = @(
            @('one changed character', { [System.IO.File]::WriteAllText($core, "int b;`n") }, 'changed file: vendor/nicxlive/core/a.cpp'),
            @('changed line ending', { [System.IO.File]::WriteAllText($core, "int a;`r`n") }, 'changed file: vendor/nicxlive/core/a.cpp'),
            @('extra file in Boost', { Write-Sample (Join-Path $crate 'vendor/boost/boost/x.hpp') 'x' }, 'file not in a table: vendor/boost/boost/x.hpp'),
            @('extra file beside the two trees', { Write-Sample (Join-Path $crate 'vendor/other/x.hpp') 'x' }, 'file not in a table: vendor/other/x.hpp'),
            @('missing file', { Remove-Item -LiteralPath $core }, 'missing file: vendor/nicxlive/core/a.cpp'),
            @('missing table', { Remove-Item -LiteralPath (Join-Path $crate 'vendor/MANIFEST.boost.tsv') }, 'missing file: vendor/MANIFEST.boost.tsv'),
            @('README with another commit', { Write-Sample $readme "nicxlive $('f' * 40), Boost $BOOST_VERSION" }, 'README.md does not match vendor/PIN.toml: commit'),
            @('README without the commit', { Write-Sample $readme "Boost $BOOST_VERSION" }, 'README.md does not match vendor/PIN.toml: commit'),
            @('README with another Boost', { Write-Sample $readme "nicxlive $id, Boost 1.89.0" }, 'README.md does not match vendor/PIN.toml: Boost')
        )
        foreach ($c in $cases) {
            New-Sample $crate
            & $c[1]
            $found = @(Test-VendorTree $crate)
            Judge "$($c[0]) is red by name" (@($found | Where-Object { $_.StartsWith($c[2], [System.StringComparison]::Ordinal) }).Count -eq 1)
        }
        New-Sample $crate -Long
        $found = @(Test-VendorTree $crate)
        Judge 'path over the limit is red by name' ($found.Count -eq 1 -and $found[0].StartsWith('path longer than', 'Ordinal') -and $found[0].EndsWith("vendor/nicxlive/$longName", 'Ordinal'))
        $r = Invoke-Utf8Child $pwsh @('-NoProfile', '-File', $PSCommandPath, '-CrateDir', $crate)
        Judge 'red sample exits 1 and prints the name' ($r.Code -eq 1 -and $r.Out.Contains($longName))

        $b = Join-Path $place 'scan'
        Write-Sample (Join-Path $b 'boost/lib/start.hpp') "#if 0`n#  include <boost/top.hpp>`n#endif`n#define X `"boost/str/s.hpp`"`n#include `"detail/near.hpp`"`n#include <boost/absent.hpp>`n"
        Write-Sample (Join-Path $b 'boost/lib/detail/near.hpp') "#include <boost/deep/d.hpp>`n"
        Write-Sample (Join-Path $b 'boost/lib/unread.ipp') 'x'
        Write-Sample (Join-Path $b 'boost/top.hpp') 'x'
        Write-Sample (Join-Path $b 'boost/other_top.hpp') 'x'
        Write-Sample (Join-Path $b 'boost/str/s.hpp') 'x'
        Write-Sample (Join-Path $b 'boost/deep/d.hpp') 'x'
        Write-Sample (Join-Path $b 'boost/unused/u.hpp') 'x'
        $want = 'boost/deep/d.hpp,boost/lib/detail/near.hpp,boost/lib/start.hpp,boost/lib/unread.ipp,boost/str/s.hpp,boost/top.hpp'
        Judge 'Boost scan takes reached folders whole and reached top files singly' ((@(Get-BoostPaths $b @('boost/lib/start.hpp')) -join ',') -ceq $want)
    }
    finally {
        if (Test-Path -LiteralPath $place) { Remove-Item -LiteralPath $place -Recurse -Force }
        if ((Test-Path -LiteralPath $base) -and @(Get-ChildItem -LiteralPath $base -Force).Count -eq 0) { Remove-Item -LiteralPath $base -Force }
    }
    if ($script:fails) { "selftest: $($script:fails) failure(s)"; exit 1 }
    'selftest: all passed'
    exit 0
}

$vendor = Join-Path $CrateDir 'vendor'
$problems = @()
try {
    if ($Update) {
        if ($Commit -cnotmatch '\A[0-9a-f]{40}\z') { throw "-Commit must be 40 lower-case hex digits: $Commit" }
        $src = Get-Sources $Commit
        Show-Sources $src
        $null = New-Item -ItemType Directory -Path $vendor -Force
        foreach ($t in $src.Trees) {
            $to = Join-Path $vendor $t.Name
            Reset-Dir $to
            foreach ($d in @($t.Paths | ForEach-Object { Split-Path -Parent $_ } | Select-Object -Unique)) {
                $null = [System.IO.Directory]::CreateDirectory((Join-Path $to $d))
            }
            foreach ($p in $t.Paths) { [System.IO.File]::Copy((Join-Path $t.Dir $p), (Join-Path $to $p)) }
            Write-Lines (Join-Path $vendor "MANIFEST.$($t.Name).tsv") $t.Lines
        }
        Write-Lines (Join-Path $vendor 'PIN.toml') $src.Pin
        "nicxlive-vendor: updated to $Commit; now correct README.md and run -Check"
        exit 0
    }
    if ($Verify) {
        $pin = Read-Pin (Join-Path $vendor 'PIN.toml')
        $src = Get-Sources $pin.Commit
        Show-Sources $src
        $problems = @(
            if ($pin.Text -cne "$($src.Pin)`n") { 'vendor/PIN.toml is not what -Update writes for its commit' }
            foreach ($t in $src.Trees) {
                $name = "vendor/MANIFEST.$($t.Name).tsv"
                $lines = [System.IO.File]::ReadAllLines((Join-Path $vendor "MANIFEST.$($t.Name).tsv"))
                $diff = @(Compare-Map (ConvertTo-Map $t.Lines $t.Name) (ConvertTo-Map $lines $name) "$($t.Name)/" "$name differs from the source" "$name has a path the source does not" "$name lacks a path of the source")
                $diff
                if (-not $diff -and ($lines -join "`n") -cne ($t.Lines -join "`n")) { "$name is not in the order -Update writes" }
            }
        )
    }
    else { $problems = @(Test-VendorTree $CrateDir) }
}
catch { $problems = @($_.Exception.Message) }

foreach ($p in $problems) { "nicxlive-vendor: RED $(Show-Ascii $p 0)" }
if ($problems) { "nicxlive-vendor: $($problems.Count) problem(s)"; exit 1 }
$Verify ? 'nicxlive-vendor: green (both tables and PIN.toml match the sources; -Check compares the files)' : 'nicxlive-vendor: green (the files match both tables and README.md matches PIN.toml)'
exit 0
