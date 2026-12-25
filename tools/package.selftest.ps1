<#
.SYNOPSIS
  Self-test of the judging functions of tools/package.ps1 and tools/msix-common.ps1. Exit code 0 = all passed, 1 = a failure.

.DESCRIPTION
  pwsh -NoProfile -File tools/package.ps1 -SelfTest

  Dot-sourced by package.ps1 -SelfTest after its functions are defined (never run on its own).
  The items for msix-common.ps1 are in msix.selftest.ps1; a name used in both files stops the run.
  No build, no cargo, no git, no launch check. The children are package.ps1 itself with a bad
  -Arch value, which stops at the argument check, and short PowerShell children.
  Writes only under target\package-selftest\<pid>\ and removes it in finally. The two readme files are only read from vendors/sample_ghost/emo2.nar.
  Prints one line per check, ASCII only:
    ok selftest <name>  /  FAIL selftest <name>: <reason>
#>

$top = Join-Path (Split-Path -Parent $PSScriptRoot) 'target/package-selftest'
$base = Join-Path $top "$PID"

function Assert([bool]$Cond, [string]$Why) { if (-not $Cond) { throw $Why } }

# Smallest PE that Read-PeInfo reads: header, 1 section at RVA 0x1000 (file offset 0x200),
# import table at its start naming $Dlls. $Plus = PE32+ (64-bit optional header).
function New-Pe([int]$Machine, [bool]$Plus, [string[]]$Dlls) {
    $b = [byte[]]::new(0x400)
    $put16 = { param($o, $v) [BitConverter]::GetBytes([uint16]$v).CopyTo($b, $o) }
    $put32 = { param($o, $v) [BitConverter]::GetBytes([uint32]$v).CopyTo($b, $o) }
    $pe = 0x80; $opt = $pe + 24; $optSize = $Plus ? 240 : 224
    & $put32 0x3c $pe
    & $put32 $pe 0x4550
    & $put16 ($pe + 4) $Machine
    & $put16 ($pe + 6) 1
    & $put16 ($pe + 20) $optSize
    & $put16 $opt ($Plus ? 0x20b : 0x10b)
    & $put16 ($opt + 68) 2
    & $put32 ($opt + ($Plus ? 112 : 96) + 8) 0x1000
    $s = $opt + $optSize
    & $put32 ($s + 8) 0x200; & $put32 ($s + 12) 0x1000; & $put32 ($s + 16) 0x200; & $put32 ($s + 20) 0x200
    for ($i = 0; $i -lt $Dlls.Count; $i++) {
        & $put32 (0x200 + 20 * $i + 12) (0x1100 + 0x40 * $i)
        [Text.Encoding]::ASCII.GetBytes($Dlls[$i]).CopyTo($b, 0x300 + 0x40 * $i)
    }
    , $b
}

function New-Zip([string]$Path, $Entries) {
    $z = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($k in $Entries.Keys) {
            $s = $z.CreateEntry($k).Open()
            try { $s.Write($Entries[$k], 0, $Entries[$k].Length) } finally { $s.Dispose() }
        }
    } finally { $z.Dispose() }
}

function Read-NarEntry([string]$Name) {
    $m = Get-ZipEntryMap (Join-Path (Split-Path -Parent $PSScriptRoot) 'vendors/sample_ghost/emo2.nar')
    try { Read-ZipEntry $m.Map[$Name] } finally { $m.Zip.Dispose() }
}

# Names of the rows that Test-RunLog judged not Ok, joined with ','
function Get-RunLogFails([string[]]$Lines, [int]$Code = 0, [bool]$Killed = $false) {
    $rows = @(Test-RunLog ($Lines -join "`n") $Code $Killed)
    Assert ($rows.Count -eq 7) "rows: $($rows.Count)"
    (@($rows | Where-Object { -not $_.Ok } | ForEach-Object Name)) -join ','
}

function Get-ArgsError([hashtable]$P) {
    $d = @{ Arch = 'x64'; Check = $false; CheckDir = ''; KeepExpanded = $false; SmokeExitMsGiven = $false; SmokeExitMs = ''; RepoRoot = 'C:\repo\' }
    foreach ($k in $P.Keys) { $d[$k] = $P[$k] }
    Test-PackageArgs @d
}

$checks = [ordered]@{
    'run log'                  = {
        $balloon = $LOG_MARKER_BALLOON, $LOG_MARKER_BALLOON_ROUTE, ('dir=C:\x' + $LOG_MARKER_BALLOON_DIR) -join ' '
        $good = @($LOG_MARKER_SMOKE_GATE, $LOG_MARKER_WINDOWS, $balloon, $LOG_MARKER_GREETING, $LOG_MARKER_SMOKE_EXIT)
        Assert ((Get-RunLogFails $good) -eq '') "good: $(Get-RunLogFails $good)"
        $late = @($LOG_MARKER_SMOKE_GATE, $LOG_MARKER_WINDOWS, $balloon, $LOG_MARKER_SMOKE_EXIT, $LOG_MARKER_GREETING)
        Assert ((Get-RunLogFails $late) -eq 'talk started') "greeting after exit: $(Get-RunLogFails $late)"
        Assert ((Get-RunLogFails $good 1 $true) -eq 'not killed by watchdog,exit code 0') "killed: $(Get-RunLogFails $good 1 $true)"
        foreach ($f in $LOG_MARKER_FAULTS) {
            Assert ((Get-RunLogFails ($good + "x $f")) -eq 'no SHIORI connection failure') 'fault marker'
        }
        $other = @($LOG_MARKER_SMOKE_GATE, $LOG_MARKER_WINDOWS, ($LOG_MARKER_BALLOON, $LOG_MARKER_BALLOON_ROUTE, 'dir=C:\x\balloon\other' -join ' '),
            $balloon, $LOG_MARKER_GREETING, $LOG_MARKER_SMOKE_EXIT)
        Assert ((Get-RunLogFails $other) -eq 'first balloon is bundled') "first balloon: $(Get-RunLogFails $other)"
    }
    'pe read'                  = {
        foreach ($c in @(@(0x014c, $false), @(0x8664, $true), @(0xAA64, $true))) {
            $i = Read-PeInfo (New-Pe $c[0] $c[1] @('KERNEL32.dll', 'USER32.dll'))
            Assert ($i.Machine -eq $c[0]) ('machine 0x{0:x}' -f $i.Machine)
            Assert ($i.Subsystem -eq 2) "subsystem $($i.Subsystem)"
            Assert (($i.Imports -join ',') -ceq 'KERNEL32.dll,USER32.dll') "imports $($i.Imports -join ',')"
        }
        $threw = $false
        try { $null = Read-PeInfo ([byte[]]::new(0x100)) } catch { $threw = "$_" -eq 'no PE signature' }
        Assert $threw 'no PE signature did not throw'
    }
    'deny list'                = {
        $d = @(Get-DeniedImports @('KERNEL32.dll', 'VCRUNTIME140.dll', 'api-ms-win-crt-runtime-l1-1-0.dll'))
        Assert (($d -join ',') -ceq 'VCRUNTIME140.dll,api-ms-win-crt-runtime-l1-1-0.dll') "denied: $($d -join ',')"
    }
    'zip content'              = {
        $root = Split-Path -Parent $PSScriptRoot
        $notices = Join-Path $base 'notices.md'
        [IO.File]::WriteAllText($notices, 'fake notices')
        $script:Version = '9.9.9'; $script:Commit = 'abc1234'; $script:Dirty = 0; $script:Notices = $notices
        $gui = New-Pe 0x8664 $true @('KERNEL32.dll')
        $x86 = New-Pe 0x014c $false @('KERNEL32.dll')
        $a64 = New-Pe 0xAA64 $true @('KERNEL32.dll')
        $txt = [Text.Encoding]::ASCII.GetBytes('x')
        $e = [ordered]@{
            'areka.exe' = $gui; 'areka-mcp-bridge.exe' = $gui
            'areka-shiori-host.x86.exe' = $x86; 'areka-shiori-host.x64.exe' = $gui; 'areka-shiori-host.arm64.exe' = $a64
            'ghost/emo2/ghost/master/pasta.dll' = $x86; 'ghost/emo2/ghost/master/descript.txt' = $txt; 'ghost/emo2/install.txt' = $txt
            'ghost/emo2/readme.txt' = (Read-NarEntry 'readme.txt'); 'ghost/emo2/shell/master/readme.txt' = (Read-NarEntry 'shell/master/readme.txt')
            'balloon/emo2-kakukaku/descript.txt' = $txt; 'balloon/StayseeBalloon/descript.txt' = $txt; 'balloon/areka-balloon/descript.txt' = $txt
            'README.txt' = [IO.File]::ReadAllBytes((Join-Path $root 'dist/README.txt'))
            'LICENSE-MIT' = [IO.File]::ReadAllBytes((Join-Path $root 'LICENSE-MIT'))
            'THIRD-PARTY-NOTICES.md' = [IO.File]::ReadAllBytes($notices)
            'BUILD-INFO.txt' = [Text.Encoding]::UTF8.GetBytes("version=9.9.9`narch=x64`ncommit=abc1234`ndirty=0`n")
        }
        if ($BUNDLE_PASTA) { $e += [ordered]@{ 'ghost/pasta-in-windows/ghost/master/pasta.dll' = $x86; 'ghost/pasta-in-windows/ghost/master/descript.txt' = $txt; 'ghost/pasta-in-windows/install.txt' = $txt } }
        $judge = {
            param($Name, $Entries)
            $p = Join-Path $base "$Name.zip"
            New-Zip $p $Entries
            $bad = Test-ZipContent $p 'x64' 6>$null   # returns one string[]
            $bad -join ' | '
        }
        $r = & $judge 'good' $e
        Assert ($r -eq '') "good: $r"
        $m = [ordered]@{} + $e; $m.Remove('README.txt')
        $r = & $judge 'missing' $m
        Assert ($r -ceq '1 required entry missing: README.txt') "missing: $r"
        $m = [ordered]@{} + $e; $m['ghost/emo2/ghost/master/profile/x.dat'] = $txt
        $r = & $judge 'profile' $m
        Assert ($r -clike '3 1 entries contain profile/ *') "profile: $r"
        $m = [ordered]@{} + $e; $m['areka.exe'] = New-Pe 0x014c $true @('KERNEL32.dll')
        $r = & $judge 'machine' $m
        Assert ($r -clike '5 wrong machine: areka.exe is 0x014c *') "machine: $r"
        $m = [ordered]@{} + $e; $m['areka-shiori-host.x64.exe'] = $a64; $m['areka-shiori-host.arm64.exe'] = $gui
        $r = & $judge 'helper machine' $m
        Assert ($r -ceq '5 wrong machine: areka-shiori-host.x64.exe is 0xaa64 (expected 0x8664) | 5 wrong machine: areka-shiori-host.arm64.exe is 0x8664 (expected 0xaa64)') "helper machine: $r"
        $m = [ordered]@{} + $e; $m['areka-shiori-host.exe'] = $x86
        $r = & $judge 'suffixless helper' $m
        Assert ($r -ceq '2 entry not in the allow list: areka-shiori-host.exe | 4 executable not in the allow list: areka-shiori-host.exe') "suffixless helper: $r"
    }
    'zip map broken zip'       = {
        $dir = Join-Path (Split-Path -Parent $PSScriptRoot) "target/package-selftest/zipmap-$PID"
        $null = [IO.Directory]::CreateDirectory($dir)
        try {
            $zip = "$dir/broken.zip"
            $z = [IO.Compression.ZipFile]::Open($zip, 'Create')
            try { $z.CreateEntry('a.txt').Open().Dispose() } finally { $z.Dispose() }
            $bytes = [IO.File]::ReadAllBytes($zip)
            $at = [Text.Encoding]::Latin1.GetString($bytes).IndexOf("PK`u{1}`u{2}", [StringComparison]::Ordinal)
            Assert ($at -gt 0) 'no central directory in the test zip'
            $bytes[$at] = 0
            [IO.File]::WriteAllBytes($zip, $bytes)
            $threw = $false
            try { $null = Get-ZipEntryMap $zip } catch { $threw = $true }
            Assert $threw 'a broken zip was read'
            $held = $false
            try { [IO.File]::Open($zip, 'Open', 'ReadWrite', 'None').Dispose() } catch { $held = $true }
            Assert (-not $held) 'the broken zip is still open'
        }
        finally { [GC]::Collect(); [GC]::WaitForPendingFinalizers(); [IO.Directory]::Delete($dir, $true) }
    }
    'args'                     = {
        $bad = [ordered]@{
            "-SmokeExitMs must be a positive integer (got: 'x')"                                     = @{ Check = $true; SmokeExitMsGiven = $true; SmokeExitMs = 'x' }
            "-SmokeExitMs must be a positive integer (got: '0')"                                     = @{ Check = $true; SmokeExitMsGiven = $true; SmokeExitMs = '0' }
            "-Arch must be one of x64, arm64, all (got: 'x86')"                                       = @{ Arch = 'x86' }
            "-Arch must be one of x64, arm64, all (got: 'X64')"                                       = @{ Arch = 'X64' }
            "-Check needs the x64 zip (combine with -Arch x64 or all; got: 'arm64')"                  = @{ Arch = 'arm64'; Check = $true }
            "-CheckDir must be an absolute path (got: 'rel\x')"                                       = @{ Check = $true; CheckDir = 'rel\x' }
            "-CheckDir inside the repository must be under C:\repo\target\ (got: 'C:\repo\src')"      = @{ Check = $true; CheckDir = 'C:\repo\src' }
            '-KeepExpanded, -SmokeExitMs and -CheckDir need -Check (got: -KeepExpanded)'              = @{ KeepExpanded = $true }
            '-KeepExpanded, -SmokeExitMs and -CheckDir need -Check (got: -SmokeExitMs)'               = @{ SmokeExitMsGiven = $true; SmokeExitMs = '500' }
            '-KeepExpanded, -SmokeExitMs and -CheckDir need -Check (got: -CheckDir)'                  = @{ CheckDir = 'C:\out' }
            '-MsixName, -MsixPublisher and -MsixPublisherDisplayName need -Msix (got: -MsixName)'     = @{ MsixArgs = @('-MsixName') }
            '-MsixName, -MsixPublisher and -MsixPublisherDisplayName need -Msix (got: -MsixPublisher, -MsixPublisherDisplayName)' = @{ MsixArgs = @('-MsixPublisher', '-MsixPublisherDisplayName') }
        }
        foreach ($want in $bad.Keys) {
            $got = (Get-ArgsError $bad[$want]).Error
            Assert ($got -ceq $want) "want '$want' got '$got'"
        }
        $r = Get-ArgsError @{ Arch = 'all' }
        Assert ($null -eq $r.Error -and ($r.BuildArchs -join ',') -eq 'x64,arm64' -and $r.SmokeMs -eq $SMOKE_EXIT_MS) "all: $($r.Error)"
        foreach ($ok in @(@{ Check = $true; KeepExpanded = $true }, @{ Check = $true; CheckDir = 'C:\repo\target\x' },
                @{ Check = $true; CheckDir = 'D:\out' }, @{ Msix = $true }, @{ Msix = $true; Check = $true; MsixArgs = @('-MsixName') })) {
            $r = Get-ArgsError $ok
            Assert ($null -eq $r.Error) "refused: $($r.Error)"
        }
        $r = Get-ArgsError @{ Check = $true; SmokeExitMsGiven = $true; SmokeExitMs = '500' }
        Assert ($null -eq $r.Error -and $r.SmokeMs -eq 500) "smoke ms: $($r.Error) $($r.SmokeMs)"
    }
    'msix preflight'           = {
        # the called function sees these stand-ins, not the installed SDK and the real Rust sources
        $kits = @{ 'makeappx.exe' = 'C:\kits\makeappx.exe'; 'makepri.exe' = 'C:\kits\makepri.exe' }
        $rust = @{ Error = $null }
        function Find-SdkTool([string]$Exe) { $kits[$Exe] }
        function Get-RequiredRuntime { if ($rust.Error) { throw $rust.Error }; 'runtime' }
        $r = Resolve-MsixSetup @{} @{} '1.2.3' 6>$null
        Assert ($null -eq $r.Error) "good: $($r.Error)"
        Assert (($r.Identity.Kind, $r.Version, $r.Runtime, $r.MakeAppx, $r.MakePri -join '|') -ceq 'localdev|1.2.3.0|runtime|C:\kits\makeappx.exe|C:\kits\makepri.exe') 'values'
        Assert ((Resolve-MsixSetup @{ Name = '12345.example'; Publisher = 'CN=x' } @{ PublisherDisplayName = 'y' } '1.2.3' 6>$null).Identity.Kind -ceq 'store') 'argument and variable not combined'
        # everything is wrong at first; each repair uncovers the next check
        $kits.Clear(); $rust.Error = 'api.rs: broken'
        $e = (Resolve-MsixSetup @{ Name = '12345.example' } @{} '1.2.3-rc.1').Error
        Assert ($e -ceq 'MSIX identity: missing value: Publisher, PublisherDisplayName') "identity: $e"
        $e = (Resolve-MsixSetup @{} @{} '1.2.3-rc.1').Error
        Assert ($e -ceq "cannot build an MSIX (areka version '1.2.3-rc.1' is not X.Y.Z (a suffix is not accepted))") "version: $e"
        $e = (Resolve-MsixSetup @{} @{} '1.2.3').Error
        Assert ($e -ceq 'cannot build an MSIX (api.rs: broken)') "runtime: $e"
        $rust.Error = $null
        $how = ' not found (add the Windows 11 SDK with Visual Studio Installer)'
        $e = (Resolve-MsixSetup @{} @{} '1.2.3').Error
        Assert ($e -ceq "makeappx.exe, makepri.exe$how") "both tools: $e"
        $kits['makeappx.exe'] = 'C:\kits\makeappx.exe'
        $e = (Resolve-MsixSetup @{} @{} '1.2.3' 6>$null).Error
        Assert ($e -ceq "makepri.exe$how") "one tool: $e"
    }
    'previous artifacts'       = {
        $script:Version = '9.9.9'
        $dir = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../target/package')) + '\'
        $names = {
            param($BuildArchs, $Kind)
            $paths = @(Get-PreviousArtifacts $BuildArchs $Kind)
            foreach ($p in $paths) { Assert ($p.StartsWith($dir, [StringComparison]::Ordinal)) "outside target/package: $p" }
            @($paths | ForEach-Object { $_.Substring($dir.Length) }) -join ' '
        }
        $x64 = 'areka-9.9.9-x64.zip areka-9.9.9-x64.zip.sha256 areka-9.9.9-x64.zip.tmp areka-9.9.9-x64.zip.sha256.tmp'
        $got = & $names @('x64') ''
        Assert ($got -ceq $x64) "zip only: $got"
        $got = & $names @('x64') 'store'
        Assert ($got -ceq "$x64 areka-9.9.9-x64.msix areka-9.9.9.msixbundle areka-9.9.9.msixupload") "store x64: $got"
        $got = & $names @('x64', 'arm64') 'localdev'
        Assert ($got -ceq ("$x64 $($x64.Replace('x64', 'arm64')) areka-localdev-9.9.9-x64.msix areka-localdev-9.9.9-arm64.msix " +
                'areka-localdev-9.9.9.msixbundle areka-localdev-9.9.9.msixupload')) "localdev all: $got"
    }
    'ascii exit message'       = {
        $r = Invoke-Utf8Child pwsh @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'package.ps1'), '-Arch', [string][char]0x65E5)
        $lines = @($r.Out -split '\r?\n' | Where-Object { $_ -ne '' }) + $r.ErrLines
        $all = Show-Ascii ($lines -join ' | ') 0
        Assert ($r.Code -eq 3) "code $($r.Code): $all"
        foreach ($l in $lines) { Assert ($l -cmatch '^[\x20-\x7E]*$') "not ASCII: $(Show-Ascii $l 0)" }
        Assert (@($lines | Where-Object { $_.Contains('\u65E5') }).Count -eq 1) "no \u65E5: $all"
        Assert (@($lines | Where-Object { $_ -clike '==> *' -and $_ -cne '==> preflight' }).Count -eq 0) "went past preflight: $all"
    }
    'cleanup idempotent'       = {
        $v = 'AREKA_PACKAGE_SELFTEST_VAR'
        $path = $env:PATH
        $f = Join-Path $base 'x.zip.tmp'
        [IO.File]::WriteAllText($f, 'x')
        $script:TmpFiles.Add($f)
        Set-EnvTemp $v 'changed'
        $env:PATH = "$path;C:\package-selftest"
        Invoke-Cleanup 1
        Invoke-Cleanup 1
        Assert ($null -eq [Environment]::GetEnvironmentVariable($v)) "$v left"
        Assert ($env:PATH -ceq $path) 'PATH not restored'
        Assert (-not (Test-Path -LiteralPath $f)) 'tmp file left'
    }
    'cleanup with a held file' = {
        # no real wait between the retries (the called functions see this Start-Sleep)
        function Start-Sleep { }
        $v = 'AREKA_PACKAGE_SELFTEST_VAR'
        $path = $env:PATH
        $zip = Join-Path $base 'held.zip'; $sha = "$zip.sha256"; $tmp = Join-Path $base 'y.zip.tmp'
        foreach ($f in $zip, $sha, $tmp) { [IO.File]::WriteAllText($f, 'x') }
        $script:TmpFiles.Add($tmp)
        $script:Finalized.Add($zip); $script:Finalized.Add($sha)
        Set-EnvTemp $v 'changed'
        $env:PATH = "$path;C:\package-selftest"
        $child = [pscustomobject]@{ HasExited = $false; Kills = 0 }
        $child | Add-Member ScriptMethod Kill { $this.Kills++; throw 'kill refused' }
        $script:Child = $child
        $held = [IO.File]::Open($zip, 'Open', 'Read', 'None')
        try { $out = @(Invoke-Cleanup 1 6>&1) } finally { $held.Dispose() }
        Assert (-not (Test-Path -LiteralPath $sha)) 'finished file after the held one left'
        Assert (-not (Test-Path -LiteralPath $tmp)) 'tmp file left'
        Assert (Test-Path -LiteralPath $zip) 'the held file was not held'
        Assert ($child.Kills -eq 1 -and $null -eq $script:Child) "child: kills $($child.Kills)"
        Assert ($null -eq [Environment]::GetEnvironmentVariable($v)) "$v left"
        Assert ($env:PATH -ceq $path) 'PATH not restored'
        Assert (@($out | Where-Object { $_ -isnot [Management.Automation.InformationRecord] }).Count -eq 0) 'cleanup wrote to the output stream'
        $lines = @($out | ForEach-Object { "$_" })
        Assert (@($lines | Where-Object { $_.StartsWith('could not remove ') -and $_.Contains((Show-Ascii $zip 0)) }).Count -eq 1) "held path not printed: $($lines -join ' | ')"
        $order = @($lines | Where-Object { $_.StartsWith('removed: ') })
        Assert ($order.Count -eq 2 -and $order[0].EndsWith('.sha256') -and $order[1].EndsWith('.tmp')) "order: $($order -join ' | ')"
    }
    'removal tries every file' = {
        $gone = Join-Path $base 'gone.zip'
        $paths = 'a.zip', 'b.zip', 'c.zip' | ForEach-Object { Join-Path $base $_ }
        foreach ($f in $paths) { [IO.File]::WriteAllText($f, 'x') }
        $held = [IO.File]::Open($paths[0], 'Open', 'Read', 'None')
        try {
            function Start-Sleep { }
            $left = @(Remove-WithRetry (@($gone) + $paths) 6>$null)
            Assert (($left -join '|') -ceq $paths[0]) "left: $($left -join '|')"
            Assert (-not (Test-Path -LiteralPath $paths[1]) -and -not (Test-Path -LiteralPath $paths[2])) 'stopped at the held file'
            # released during the first wait: the retry removes it
            function Start-Sleep { $held.Dispose() }
            $left = @(Remove-WithRetry $paths 6>$null)
            Assert ($left.Count -eq 0 -and -not (Test-Path -LiteralPath $paths[0])) "not retried: $($left -join '|')"
            $dir = Join-Path $base 'tree'
            [void][IO.Directory]::CreateDirectory("$dir\sub"); [IO.File]::WriteAllText("$dir\sub\f", 'x')
            $left = @(Remove-WithRetry $dir -Recurse 6>$null)
            Assert ($left.Count -eq 0 -and -not (Test-Path -LiteralPath $dir)) 'tree left'
        }
        finally { $held.Dispose() }
    }
    'msvc link path'           = {
        # a folder with link.exe but no cl.exe goes; the rest stay, also a folder on a drive that does not exist
        $gnu = Join-Path $base 'gnu'; $msvc = Join-Path $base 'msvc'; $plain = Join-Path $base 'plain'
        foreach ($d in $gnu, $msvc, $plain) { [void][IO.Directory]::CreateDirectory($d) }
        foreach ($f in "$gnu\link.exe", "$msvc\link.exe", "$msvc\cl.exe") { [IO.File]::WriteAllText($f, 'x') }
        $letter = [char[]]'ZYXWVUTSRQPONMLKJIHGFED' | Where-Object { -not [IO.Directory]::Exists("${_}:\") } | Select-Object -First 1
        Assert ($null -ne $letter) 'every drive letter D-Z exists'
        $keep = "$msvc;$plain;;${letter}:\no-such-folder"
        $got = Get-MsvcLinkPath "$gnu;$keep"
        Assert ($got -ceq $keep) "got $got"
    }
    'utf16 child output'       = {
        # makepri writes UTF-16LE without a BOM, on both streams
        $emit = '$b = [Text.Encoding]::Unicode.GetBytes("a" + [char]0x65E5 + "`r`n"); foreach ($s in [Console]::OpenStandardOutput(), [Console]::OpenStandardError()) { $s.Write($b, 0, $b.Length); $s.Flush() }; exit 5'
        $got = @(Invoke-Utf8Step pwsh @('-NoProfile', '-NonInteractive', '-Command', $emit) ([Text.Encoding]::Unicode))
        $code = $LASTEXITCODE; $global:LASTEXITCODE = 0
        $want = 'a' + [char]0x65E5
        Assert (($got -join '|') -ceq "$want|$want") "got $(Show-Ascii ($got -join '|') 0)"
        Assert ($code -eq 5) "code $code"
    }
    'head commit without git'  = {
        # git not on PATH: no throw, so preflight reaches its exit code 3 line (git does not run)
        $path = $env:PATH
        try { $env:PATH = ''; $c = Get-HeadCommit } finally { $env:PATH = $path }
        Assert (-not $c) "got $c"
    }
    'steps inside try finally' = {
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'package.ps1'), [ref]$null, [ref]$null)
        $isCall = { param($n, $name) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -ceq $name }
        $inFunction = {
            param($n)
            for ($p = $n.Parent; $p; $p = $p.Parent) { if ($p -is [Management.Automation.Language.FunctionDefinitionAst]) { return $true } }
            $false
        }
        $steps = @($ast.FindAll({ param($n) (& $isCall $n 'Step') -and -not (& $inFunction $n) }, $true))
        Assert ($steps.Count -ge 10) "Step calls: $($steps.Count)"
        $tries = @($ast.FindAll({
                    param($n) $n -is [Management.Automation.Language.TryStatementAst] -and $n.Finally -and
                    $n.Finally.Find({ param($c) & $isCall $c 'Invoke-Cleanup' }, $true)
                }, $true))
        Assert ($tries.Count -eq 1) "try with Invoke-Cleanup in finally: $($tries.Count)"
        $body = $tries[0].Body.Extent
        foreach ($s in $steps) {
            Assert ($s.Extent.StartOffset -ge $body.StartOffset -and $s.Extent.EndOffset -le $body.EndOffset) "Step outside the try at line $($s.Extent.StartLineNumber)"
        }
        $exit = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq 'Exit-Script' }, $true)
        Assert ($null -ne $exit) 'no Exit-Script'
        Assert ($null -eq $exit.Find({ param($c) & $isCall $c 'Invoke-Cleanup' }, $true)) 'Exit-Script calls Invoke-Cleanup'
    }
}

. (Join-Path $PSScriptRoot 'msix.selftest.ps1')
foreach ($name in $msixChecks.Keys) { $checks.Add($name, $msixChecks[$name]) }

$failed = 0
try {
    [void][IO.Directory]::CreateDirectory($base)
    foreach ($name in $checks.Keys) {
        try { $null = & $checks[$name] 6>$null; "ok selftest $name" }
        catch { $failed++; "FAIL selftest ${name}: $(Show-Ascii $_.Exception.Message 0)" }
    }
}
finally {
    try {
        if ([IO.Directory]::Exists($base)) { [IO.Directory]::Delete($base, $true) }
        if ([IO.Directory]::Exists($top) -and -not [IO.Directory]::EnumerateFileSystemEntries($top).GetEnumerator().MoveNext()) {
            [IO.Directory]::Delete($top)
        }
    }
    catch { $failed++; "FAIL selftest cleanup: $(Show-Ascii $_.Exception.Message 0)" }
}
exit ([int]($failed -gt 0))
