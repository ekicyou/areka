<#
.SYNOPSIS
  Self-test of the parts for real-machine runs (tools/real-run-banner.ps1, tools/real-run.ps1).
  Exit code 0 = all passed, 1 = a failure.

.DESCRIPTION
  pwsh -NoProfile -File tools/real-run.selftest.ps1

  Builds the banner forms for fake screens and drops them without showing them, and starts the
  banner tool only with arguments that end it before any window. The hands-off wait runs on a fake
  clock and the desk status is read from sample texts. Shows no window, sends no input, takes no
  desk. Prints one line per check, ASCII only:
    ok selftest <name>  /  FAIL selftest <name>: <reason>
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tool-common.ps1')
. (Join-Path $PSScriptRoot 'real-run-banner.ps1')
. (Join-Path $PSScriptRoot 'real-run.ps1')

function Assert([bool]$Cond, [string]$Why) { if (-not $Cond) { throw $Why } }

function New-Rect([int[]]$V) { [System.Drawing.Rectangle]::new($V[0], $V[1], $V[2], $V[3]) }

function Get-CheckLine([string]$Name, [scriptblock]$Body) {
    try { $null = & $Body; "ok selftest $Name" }
    catch { "FAIL selftest ${Name}: $(Show-Ascii $_.Exception.Message 0)" }
}

# あと 20 秒で実機の試験を始めます・手を離してください
$leadText = "`u{3042}`u{3068} 20 `u{79D2}`u{3067}`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{3092}`u{59CB}`u{3081}`u{307E}`u{3059}`u{30FB}`u{624B}`u{3092}`u{96E2}`u{3057}`u{3066}`u{304F}`u{3060}`u{3055}`u{3044}"
# 実機の試験中・マウスとキーボードに触らないでください
$redText = "`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{4E2D}`u{30FB}`u{30DE}`u{30A6}`u{30B9}`u{3068}`u{30AD}`u{30FC}`u{30DC}`u{30FC}`u{30C9}`u{306B}`u{89E6}`u{3089}`u{306A}`u{3044}`u{3067}`u{304F}`u{3060}`u{3055}`u{3044}"

# Beyond any real process id, so a banner that wrongly gets past its argument checks still ends.
$noProcess = '2147483647'

function Assert-BannerRefusal([string[]]$Arguments, [int]$Code, [string]$Line) {
    $r = Invoke-Utf8Child pwsh (@('-NoProfile', '-File', (Join-Path $PSScriptRoot 'real-run-banner.ps1')) + $Arguments)
    Assert ($r.Code -eq $Code) "[$Arguments]: exit $($r.Code), wanted $Code"
    Assert ($r.Out -cmatch "\A$Line\r?\n\z") "[$Arguments]: stdout $($r.Out)"
    Assert ($r.ErrLines.Count -eq 0) "[$Arguments]: stderr $($r.ErrLines)"
}

function Assert-RunArguments([string[]]$Argv, [string]$Purpose, [string[]]$Command) {
    $r = Split-RunArguments $Argv
    Assert ($r.Purpose -ceq $Purpose) "[$Argv]: purpose '$($r.Purpose)'"
    Assert ($r.Command -is [string[]] -and ($r.Command -join '|') -ceq ($Command -join '|')) "[$Argv]: command $($r.Command -join '|')"
}

function Assert-RunArgumentsRefused([string[]]$Argv, [string]$Why) {
    $message = $null
    try { $null = Split-RunArguments $Argv } catch { $message = $_.Exception.Message }
    Assert ($message -clike $Why) "[$Argv]: '$message', wanted '$Why'"
}

# $ReadAt gets the fake time in ms and returns what the reader returns.
function Assert-HandsOff([string]$Case, [scriptblock]$ReadAt, [int]$EndsAt, [string]$Reason) {
    $fake = @{ Ms = 0 }
    $got = Wait-HandsOff { & $ReadAt $fake.Ms } { $fake.Ms } { param($ms) $fake.Ms += $ms }
    Assert ($got -is [string] -and $got -clike $Reason) "${Case}: '$got', wanted '$Reason'"
    Assert ($fake.Ms -eq $EndsAt) "${Case}: ended at $($fake.Ms) ms, wanted $EndsAt"
}

$me = 'kiro-impl-sample-a1b2c3'

# $Want: the names of the answers that must be true; all the others must be false.
function Assert-DeskStatus([string]$Case, [string]$Text, [string[]]$Want, [string]$Id = $me) {
    $r = Read-DeskStatus $Text $Id 'areka'
    $got = @('WatchAlive', 'TestMine', 'TestQueued', 'MergeMine' | Where-Object { $r[$_] })
    Assert (($got -join ' ') -ceq ($Want -join ' ')) "${Case}: '$got', wanted '$Want'"
}

function New-DeskStatus([string]$Mine = "$me areka working", [string]$Test = 'none', [string]$TestQueue = 'none',
    [string]$Merge = 'none', [string]$Sole = 'none', [string]$SoleQueue = 'none') {
    @"
participants=3 sole=$Sole test=$Test requests=1 merging=1 merge-queued=0 not-working=1 waits=3
kiro-impl-other-0f0f0f areka working
$Mine
kiro-start-third-9e9e9e pasta stop-requested
merge areka: holder=none queue=0 last=PR#281 414d43eb impl-watch 2026-10-10T01:00:00Z
merge pasta: holder=$Merge queue=1 last=none
impl: riding=2 sole=$Sole queue=$SoleQueue phase=stopping waiting-for=$me,kiro-start-third-9e9e9e
test: holder=$Test queue=$TestQueue

"@
}

$screens = @(
    @{ Screen = @(0, 0, 2880, 1800); Banner = @(0, 0, 1152, 56) }
    @{ Screen = @(-1920, 200, 1920, 1200); Banner = @(-1920, 200, 768, 38) }
    @{ Screen = @(2880, -100, 1080, 1920); Banner = @(2880, -100, 432, 60) }
    @{ Screen = @(0, 0, 1920, 1080); Banner = @(0, 0, 768, 34) }
)
$forms = [System.Collections.Generic.List[System.Windows.Forms.Form]]::new()

$checks = [ordered]@{
    'banner per screen'       = {
        foreach ($s in $screens) { $forms.Add((New-BannerForm (New-Rect $s.Screen) 20)) }
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        for ($i = 0; $i -lt $screens.Count; $i++) {
            $b = $forms[$i].Bounds
            $got = "$($b.X),$($b.Y),$($b.Width),$($b.Height)"
            Assert ($got -eq ($screens[$i].Banner -join ',')) "screen $($screens[$i].Screen -join ','): banner $got"
        }
    }
    'banner window settings'  = {
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        $styles = [ordered]@{ LAYERED = 0x80000; TRANSPARENT = 0x20; TOOLWINDOW = 0x80; NOACTIVATE = 0x8000000; TOPMOST = 0x8 }
        foreach ($f in $forms) {
            foreach ($k in $styles.Keys) { Assert (($f.BannerExStyle -band $styles[$k]) -ne 0) "no WS_EX_$k" }
            Assert $f.BannerShowsWithoutActivation 'ShowWithoutActivation is false'
            # Without its own handler Windows Forms rescales a banner on a screen whose scale differs from the primary's.
            Assert ([RealRunBanner].GetMethod('OnDpiChanged', [System.Reflection.BindingFlags]'Instance, NonPublic').DeclaringType -eq [RealRunBanner]) 'the form leaves OnDpiChanged to Windows Forms'
            Assert (-not $f.Visible -and -not $f.IsHandleCreated) 'a window was created'
        }
    }
    'banner texts fit'        = {
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        foreach ($f in $forms) {
            foreach ($t in $leadText, $redText) {
                $m = [System.Windows.Forms.TextRenderer]::MeasureText($t, $f.Controls[0].Font)
                Assert ($m.Width -le $f.Width * 0.95 -and $m.Height -le $f.Height) "text $($m.Width)x$($m.Height) in banner $($f.Width)x$($f.Height)"
            }
        }
        $size = $forms[3].Controls[0].Font.Size
        Assert ([Math]::Abs($size - 34 * 0.45) -lt 0.01) "font shrunk on 1920x1080: $size"
    }
    'banner texts and colors' = {
        $yellow = Get-BannerLook 20
        Assert ($yellow.Text -ceq $leadText) "20: $($yellow.Text)"
        Assert ($yellow.Back -eq 'Gold' -and $yellow.Fore -eq 'Black') "20: $($yellow.Back) $($yellow.Fore)"
        $last = Get-BannerLook 1
        Assert ($last.Text -ceq $leadText.Replace('20', '1')) "1: $($last.Text)"
        Assert ($last.Back -eq 'Gold' -and $last.Fore -eq 'Black') "1: $($last.Back) $($last.Fore)"
        $red = Get-BannerLook 0
        Assert ($red.Text -ceq $redText) "0: $($red.Text)"
        Assert ($red.Back -eq 'Firebrick' -and $red.Fore -eq 'White') "0: $($red.Back) $($red.Fore)"
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        foreach ($f in $forms) {
            $l = $f.Controls[0]
            Assert ($l.Text -ceq $leadText -and $f.BackColor.Name -eq 'Gold' -and $l.ForeColor.Name -eq 'Black') "first look: $($l.Text) $($f.BackColor.Name) $($l.ForeColor.Name)"
        }
    }
    'banner argument errors'  = {
        Assert-BannerRefusal @() 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId') 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId', 'abc') 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, '-Lead', '0') 2 'error -Lead [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, '-MaxSeconds', '0') 2 'error -MaxSeconds [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, "-`u{5E2F}", '5') 2 'error unknown argument: -\\u5E2F'
    }
    'banner parent not found' = {
        Assert-BannerRefusal @('-ParentId', $noProcess) 1 'error [ -~]+'
    }
    # Called directly: the tool itself would show the banner if it wrongly got past this process.
    'banner parent not openable' = {
        $e = $null
        try { $null = Open-BannerParent 4 } catch { $e = $_.Exception.GetBaseException() }
        Assert ($null -ne $e) 'no error for the System process'
        Assert ($e -is [System.ComponentModel.Win32Exception] -and $e.NativeErrorCode -eq 5) "not access denied: $e"
    }
    'run arguments kept'      = {
        Assert-RunArguments @('--', 'cargo') '' @('cargo')
        Assert-RunArguments @('-Desk', 'drag test', '--', 'cargo', 'test') 'drag test' @('cargo', 'test')
        Assert-RunArguments @('-desk', 'x', '--', 'cargo') 'x' @('cargo')
        Assert-RunArguments @('--', 'cargo', 'test', '--', '--nocapture') '' @('cargo', 'test', '--', '--nocapture')
        Assert-RunArguments @('--', '--', 'x') '' @('--', 'x')
        Assert-RunArguments @('--', 'tool', '-Quiet:x', '-Desk', 'y', '', 'a b') '' @('tool', '-Quiet:x', '-Desk', 'y', '', 'a b')
    }
    'run arguments refused'   = {
        Assert-RunArgumentsRefused @() 'no -- *'
        Assert-RunArgumentsRefused @('cargo', 'test') 'no -- *'
        Assert-RunArgumentsRefused @('-Desk', 'x') 'no -- *'
        Assert-RunArgumentsRefused @('--') 'no command after --'
        Assert-RunArgumentsRefused @('-Desk', 'x', '--') 'no command after --'
        Assert-RunArgumentsRefused @('--', '', 'x') 'no command after --'
        Assert-RunArgumentsRefused @('-Desk', '--', 'cargo') '-Desk needs *'
        Assert-RunArgumentsRefused @('-Desk', '', '--', 'cargo') '-Desk needs *'
        Assert-RunArgumentsRefused @('-Desk', ' ', '--', 'cargo') '-Desk needs *'
        Assert-RunArgumentsRefused @('-Quiet', '--', 'cargo') 'unknown argument: -Quiet'
        Assert-RunArgumentsRefused @('-Desk:x', '--', 'cargo') 'unknown argument: -Desk:x'
        Assert-RunArgumentsRefused @('-Desk', 'x', 'y', '--', 'cargo') 'unknown argument: y'
        Assert-RunArgumentsRefused @('-Desk', 'x', '-Desk', 'y', '--', 'cargo') 'unknown argument: -Desk'
    }
    'hands off'               = {
        Assert-HandsOff 'still' { @{ State = '5,5'; ButtonDown = $false } } 3000 ''
        Assert-HandsOff 'key reported down all the time' { @{ State = '5,5 k16'; ButtonDown = $false } } 3000 ''
        Assert-HandsOff 'moves for 5 s' { param($ms) @{ State = "$([Math]::Min($ms, 5000)),5"; ButtonDown = $false } } 8000 ''
        Assert-HandsOff 'key at 2.9 s' { param($ms) @{ State = "5,5 $($ms -eq 2900)"; ButtonDown = $false } } 6000 ''
        Assert-HandsOff 'button for 4 s' { param($ms) @{ State = '5,5'; ButtonDown = $ms -le 4000 } } 7000 ''
        Assert-HandsOff 'still just in time' { param($ms) @{ State = "$([Math]::Min($ms, 87000)),5"; ButtonDown = $false } } 90000 ''
    }
    'hands stay on'           = {
        $gaveUp = '*in use*90 s*'
        Assert-HandsOff 'moves on' { param($ms) @{ State = "$ms,5"; ButtonDown = $false } } 90000 $gaveUp
        Assert-HandsOff 'moves until 87.1 s' { param($ms) @{ State = "$([Math]::Min($ms, 87100)),5"; ButtonDown = $false } } 90000 $gaveUp
        Assert-HandsOff 'button held' { @{ State = '5,5'; ButtonDown = $true } } 90000 $gaveUp
        Assert-HandsOff 'state differs in case only' { param($ms) @{ State = ($ms % 200 ? 'a' : 'A'); ButtonDown = $false } } 90000 $gaveUp
        Assert-HandsOff 'state differs in a control character only' { param($ms) @{ State = ($ms % 200 ? '5' : "5`0"); ButtonDown = $false } } 90000 $gaveUp
    }
    'hands unreadable'        = {
        Assert-HandsOff 'from the start' { throw 'screen locked' } 0 '*cannot read*screen locked*'
        Assert-HandsOff 'later' { param($ms) if ($ms -ge 1000) { throw 'screen locked' }; @{ State = '5,5'; ButtonDown = $false } } 1000 '*cannot read*screen locked*'
    }
    'desk watch'              = {
        Assert-DeskStatus 'working' (New-DeskStatus) @('WatchAlive')
        Assert-DeskStatus 'CRLF' ((New-DeskStatus) -replace '\r?\n', "`r`n") @('WatchAlive')
        Assert-DeskStatus 'caller id in upper case' (New-DeskStatus) @('WatchAlive') $me.ToUpperInvariant()
        foreach ($line in "$me areka working absent", "$me areka working awaiting-watch", "$me areka stop-requested",
            "$me areka stop-requested absent", "$me areka stopped", "$me areka stopped absent", "$me pasta working",
            "$me-2 areka working", "x-$me areka working", 'kiro-impl-fourth-7d7d7d areka working') {
            Assert-DeskStatus $line (New-DeskStatus -Mine $line) @()
        }
        Assert-DeskStatus 'id is a prefix of another' (New-DeskStatus) @() 'kiro-impl'
        Assert-DeskStatus 'id with pattern characters' (New-DeskStatus) @() $me.Replace('-', '.')
        Assert-DeskStatus 'no state file' "no state file`n" @()
        Assert-DeskStatus 'empty' '' @()
    }
    'desk test holder'        = {
        Assert-DeskStatus 'me' (New-DeskStatus -Test $me) @('WatchAlive', 'TestMine')
        Assert-DeskStatus 'me with the sole desk' (New-DeskStatus -Test $me -Sole $me) @('WatchAlive', 'TestMine')
        Assert-DeskStatus 'caller id in upper case' (New-DeskStatus -Test $me) @('WatchAlive', 'TestMine') $me.ToUpperInvariant()
        Assert-DeskStatus 'me without a watch' (New-DeskStatus -Mine "$me areka working absent" -Test $me) @('TestMine')
        Assert-DeskStatus 'another' (New-DeskStatus -Test 'kiro-impl-other-0f0f0f') @('WatchAlive')
        Assert-DeskStatus 'a longer id' (New-DeskStatus -Test "$me-2") @('WatchAlive')
        Assert-DeskStatus 'only the sole desk' (New-DeskStatus -Sole $me) @('WatchAlive')
        Assert-DeskStatus 'nobody, and an id named none' (New-DeskStatus) @() 'none'
    }
    'desk test queue'         = {
        Assert-DeskStatus 'alone' (New-DeskStatus -TestQueue $me) @('WatchAlive', 'TestQueued')
        Assert-DeskStatus 'among others' (New-DeskStatus -Test 'x' -TestQueue "a,$me,b") @('WatchAlive', 'TestQueued')
        Assert-DeskStatus 'last' (New-DeskStatus -TestQueue "a,$me" -SoleQueue "a,$me") @('WatchAlive', 'TestQueued')
        Assert-DeskStatus 'more fields after it' ((New-DeskStatus -TestQueue "a,$me").TrimEnd() + ' phase=none') @('WatchAlive', 'TestQueued')
        Assert-DeskStatus 'others' (New-DeskStatus -TestQueue "a,$me-2,x-$me") @('WatchAlive')
        Assert-DeskStatus 'only in the sole queue' (New-DeskStatus -SoleQueue $me) @('WatchAlive')
    }
    'desk merge holder'       = {
        Assert-DeskStatus 'me' (New-DeskStatus -Merge $me) @('WatchAlive', 'MergeMine')
        Assert-DeskStatus 'caller id in upper case' (New-DeskStatus -Merge $me) @('WatchAlive', 'MergeMine') $me.ToUpperInvariant()
        Assert-DeskStatus 'another' (New-DeskStatus -Merge 'kiro-impl-other-0f0f0f') @('WatchAlive')
        Assert-DeskStatus 'a longer id' (New-DeskStatus -Merge "$me-2") @('WatchAlive')
    }
    'failure line is ASCII'   = {
        $line = Get-CheckLine 'x' { throw "boom `u{5E2F}" }
        Assert ($line -ceq 'FAIL selftest x: boom \u5E2F') $line
    }
}

$failed = 0
try {
    foreach ($name in $checks.Keys) {
        $line = Get-CheckLine $name $checks[$name]
        if ($line -clike 'FAIL *') { $failed++ }
        $line
    }
}
finally { foreach ($f in $forms) { $f.Dispose() } }
exit ([int]($failed -gt 0))
