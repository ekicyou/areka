<#
.SYNOPSIS
  Self-test of the parts for real-machine runs (tools/real-run-banner.ps1, tools/real-run.ps1).
  Exit code 0 = all passed, 1 = a failure.

.DESCRIPTION
  pwsh -NoProfile -File tools/real-run.selftest.ps1

  Builds the banner forms for fake screens and drops them without showing them, and starts the
  banner tool only with arguments that end it before any window. The hands-off wait runs on a fake
  clock, the desk status is read from sample texts, and the order of desk, banner and run is checked
  with fake operations. The pieces that touch the outside are checked with windowless pwsh children;
  tools/real-run.ps1 itself is called only in ways it refuses before the desk and the banner. Shows
  no window, sends no input, takes no desk. Writes only under target\real-run-selftest\<pid>\ and
  removes it at the end. Prints one line per check, ASCII only:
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

function New-DeskReply([int]$Code, [string]$Out = '', [string[]]$ErrLines = @()) {
    [pscustomobject]@{ Code = $Code; Out = $Out; ErrLines = $ErrLines }
}

$deskHome = 'C:\desk home'
$waiting = 'real-run: waiting for the test desk'
$giveBack = "run: `"$deskHome\areka-impl-watch.exe`" return --id $me --desk test"
$withdraw = "run: `"$deskHome\areka-impl-watch.exe`" cancel --id $me"
$noWatch = "real-run: not started: no live watch for $me; run in the background: `"$deskHome\areka-impl-watch.exe`" watch --id $me --repo areka"

# Runs Invoke-RealRun on fake operations. $Fake: step name -> what that step does instead of going
# well. The steps, in the order of a good run: lock status1 request start shown red hands status2
# alive1 run alive2 stop return; also cancel and say.
# $Steps: the steps that must be called, in order. $Lines: patterns of the lines that must be printed.
function Assert-RealRun([string]$Case, [hashtable]$Fake, [int]$Code, [string]$Steps, [string[]]$Lines, [string]$For = 'drag test') {
    $seen = @{ Steps = @(); Lines = @(); Details = @(); Status = 0; Alive = 0 }
    $step = { param([string]$Name, $Normal)
        if ($Name -ne 'say') { $seen.Steps += $Name }
        if ($Fake.ContainsKey($Name)) { & $Fake[$Name] } else { $Normal }
    }
    $fakeOps = @{
        Lock        = { & $step 'lock' $true }
        Desk        = { param([string[]]$Words)
            $seen.Details += $Words -join '|'
            if ($Words[0] -ne 'status') { return & $step $Words[0] (New-DeskReply 0) }
            $seen.Status++
            & $step "status$($seen.Status)" (New-DeskReply 0 ($seen.Status -eq 1 ? (New-DeskStatus) : (New-DeskStatus -Test $me)))
        }
        BannerStart = { & $step 'start' 'handle' }
        BannerWait  = { param($Handle, [string]$Head, [int]$Seconds)
            $seen.Details += "$Handle|$Head|$Seconds"
            & $step ($Head -creplace '^banner ') ''
        }
        BannerAlive = { param($Handle) $seen.Alive++; & $step "alive$($seen.Alive)" ($Handle -eq 'handle') }
        BannerStop  = { param($Handle) $seen.Details += "stop $Handle"; & $step 'stop' 'noise' }
        HandsOff    = { & $step 'hands' '' }
        Run         = { param([string[]]$Words) $seen.Details += "run $($Words -join '|')"; 'noise'; & $step 'run' 0 }
        Say         = { param([string]$Text) $seen.Lines += $Text; & $step 'say' 'noise' }
    }
    $homeBefore = $env:AREKA_IMPL_WATCH_HOME
    try {
        $env:AREKA_IMPL_WATCH_HOME = $deskHome
        $got = Invoke-RealRun @('tool', '-Quiet:x', '', 'a b') $For $me 'areka' $fakeOps
    }
    finally { $env:AREKA_IMPL_WATCH_HOME = $homeBefore }
    Assert ($got -is [int] -and $got -eq $Code) "${Case}: returned '$got', wanted $Code"
    Assert (($seen.Steps -join ' ') -ceq $Steps) "${Case}: steps '$($seen.Steps)', wanted '$Steps'"
    Assert ($seen.Lines.Count -eq $Lines.Count) "${Case}: lines '$($seen.Lines -join "' '")'"
    for ($i = 0; $i -lt $Lines.Count; $i++) {
        Assert ($seen.Lines[$i] -cmatch '\A[ -~]+\z') "${Case}: line not printable ASCII: $($seen.Lines[$i])"
        Assert ($seen.Lines[$i] -clike $Lines[$i]) "${Case}: line '$($seen.Lines[$i])', wanted '$($Lines[$i])'"
    }
    $seen.Details
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$work = Join-Path $repoRoot "target\real-run-selftest\$PID"

# Calls the real tool. Every call must be refused before the desk and the banner: the commands do not
# exist, and $DeskHome never names a folder with the desk app in it.
function Assert-RunRefusal([string[]]$Arguments, [string]$Why, [string]$DeskHome = '', [string]$In = $PSScriptRoot) {
    $homeBefore = $env:AREKA_IMPL_WATCH_HOME
    Push-Location -LiteralPath $In
    try {
        $env:AREKA_IMPL_WATCH_HOME = $DeskHome
        $r = Invoke-Utf8Child pwsh (@('-NoProfile', '-File', (Join-Path $PSScriptRoot 'real-run.ps1')) + $Arguments)
    }
    finally {
        $env:AREKA_IMPL_WATCH_HOME = $homeBefore
        Pop-Location
    }
    Assert ($r.Code -eq 90) "[$Arguments]: exit $($r.Code), wanted 90"
    Assert ($r.Out -cmatch '\A[ -~]+\r?\n\z') "[$Arguments]: not one ASCII line: $($r.Out)"
    Assert ($r.Out.TrimEnd() -clike "real-run: not started: $Why") "[$Arguments]: '$($r.Out.TrimEnd())', wanted '$Why'"
    Assert ($r.ErrLines.Count -eq 0) "[$Arguments]: stderr $($r.ErrLines)"
}

# A windowless pwsh that runs $Script; the real wait reads its lines.
function Assert-BannerWait([string]$Script, [scriptblock]$Body) {
    $child = Start-LineProcess @('-NoProfile', '-Command', $Script)
    try { & $Body $child } finally { Stop-LineProcess $child }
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
    'run goes well'           = {
        $withDesk = Assert-RealRun 'desk' @{} 0 'lock status1 request start shown red hands status2 alive1 run alive2 stop return' @($waiting)
        $wanted = @('status', "request|--id|$me|--repo|areka|--desk|test|--purpose|drag test|--wait", 'handle|banner shown|60',
            'handle|banner red|30', 'status', 'run tool|-Quiet:x||a b', 'stop handle', "return|--id|$me|--desk|test")
        Assert (($withDesk -join "`n") -ceq ($wanted -join "`n")) "details: $($withDesk -join ' / ')"
        Assert-RealRun 'no desk' @{} 0 'lock start shown red hands alive1 run alive2 stop' @() ''
        Assert-RealRun 'desk held before' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Test $me) } } 0 'lock status1 start shown red hands status2 alive1 run alive2 stop' @()
        Assert-RealRun 'printing fails' @{ say = { throw 'pipe closed' } } 0 'lock status1 request start shown red hands status2 alive1 run alive2 stop return' @($waiting)
    }
    'run not started, no desk taken' = {
        Assert-RealRun 'locked' @{ lock = { $false } } 90 'lock' @('real-run: not started: *already running*')
        Assert-RealRun 'lock error' @{ lock = { throw 'no mutex' } } 90 'lock' @('real-run: not started: no mutex')
        Assert-RealRun 'status fails' @{ status1 = { New-DeskReply 1 '' @('state file is broken') } } 90 'lock status1' @('real-run: not started: *status*1*state file is broken')
        Assert-RealRun 'status throws' @{ status1 = { throw "two`nlines `u{5E2F}" } } 90 'lock status1' @('real-run: not started: two*lines \u5E2F')
        Assert-RealRun 'no watch' @{ status1 = { New-DeskReply 0 "no state file`n" } } 90 'lock status1' @($noWatch)
        Assert-RealRun 'no watch, desk held before' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Mine "$me areka working absent" -Test $me) } } 90 'lock status1' @($noWatch)
        Assert-RealRun 'queued before' @{ status1 = { New-DeskReply 0 (New-DeskStatus -TestQueue "a,$me") } } 90 'lock status1' @('real-run: not started: *already*queue*')
        Assert-RealRun 'merge desk held' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Merge $me) } } 90 'lock status1' @('real-run: not started: *merge desk*')
        Assert-RealRun 'merge and test desk held' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Merge $me -Test $me) } } 90 'lock status1' @('real-run: not started: *merge desk*')
        Assert-RealRun 'request refused' @{ request = { New-DeskReply 3 '' @('not applied: holds merge') } } 90 'lock status1 request' @($waiting, 'real-run: not started: *request*3*not applied: holds merge')
    }
    'run not started, desk cleaned up' = {
        Assert-RealRun 'wait for the desk fails' @{ request = { New-DeskReply 1 '' @('state.lock is busy') } } 90 'lock status1 request cancel' @($waiting, 'real-run: not started: *request*1*state.lock is busy')
        Assert-RealRun 'wait for the desk throws' @{ request = { throw 'killed' } } 90 'lock status1 request cancel' @($waiting, 'real-run: not started: killed')
        Assert-RealRun 'banner does not start' @{ start = { throw 'no pwsh' } } 90 'lock status1 request start cancel' @($waiting, 'real-run: not started: no pwsh')
        Assert-RealRun 'banner not shown' @{ shown = { 'no line in 60 s' } } 90 'lock status1 request start shown stop cancel' @($waiting, 'real-run: not started: *banner*no line in 60 s')
        Assert-RealRun 'banner not red' @{ red = { 'the process ended' } } 90 'lock status1 request start shown red stop cancel' @($waiting, 'real-run: not started: *banner*the process ended')
        Assert-RealRun 'hands on' @{ hands = { 'still in use' } } 90 'lock status1 request start shown red hands stop cancel' @($waiting, 'real-run: not started: still in use')
        Assert-RealRun 'watch ended meanwhile' @{ status2 = { New-DeskReply 0 (New-DeskStatus -Mine "$me areka working absent" -Test $me) } } 90 'lock status1 request start shown red hands status2 stop cancel' @($waiting, $noWatch)
        Assert-RealRun 'desk lost meanwhile' @{ status2 = { New-DeskReply 0 (New-DeskStatus) } } 90 'lock status1 request start shown red hands status2 stop cancel' @($waiting, 'real-run: not started: *no longer*test desk')
        Assert-RealRun 'second status fails' @{ status2 = { New-DeskReply 1 '' @('broken') } } 90 'lock status1 request start shown red hands status2 stop cancel' @($waiting, 'real-run: not started: *status*1*broken')
        Assert-RealRun 'banner gone before the run' @{ alive1 = { $false } } 90 'lock status1 request start shown red hands status2 alive1 stop cancel' @($waiting, 'real-run: not started: *banner*')
        Assert-RealRun 'command cannot start' @{ run = { throw 'access denied' } } 90 'lock status1 request start shown red hands status2 alive1 run stop cancel' @($waiting, 'real-run: not started: access denied')
        Assert-RealRun 'nothing to cancel' @{ hands = { 'still in use' }; cancel = { New-DeskReply 3 } } 90 'lock status1 request start shown red hands stop cancel' @($waiting, 'real-run: not started: still in use')
        Assert-RealRun 'cancel fails' @{ hands = { 'still in use' }; cancel = { New-DeskReply 1 '' @('busy') } } 90 'lock status1 request start shown red hands stop cancel' @($waiting, 'real-run: not started: still in use', "real-run: FAIL the test desk was not returned: *cancel*1*busy; $withdraw")
        Assert-RealRun 'banner cannot be stopped' @{ hands = { 'still in use' }; stop = { throw 'stuck' } } 90 'lock status1 request start shown red hands stop cancel' @($waiting, 'real-run: not started: still in use', 'real-run: FAIL the banner was not stopped: stuck')
        Assert-RealRun 'desk held before' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Test $me) }; hands = { 'still in use' } } 90 'lock status1 start shown red hands stop' @('real-run: not started: still in use')
        Assert-RealRun 'no desk' @{ hands = { 'still in use' } } 90 'lock start shown red hands stop' @('real-run: not started: still in use') ''
    }
    'run started, then a failure' = {
        $all = 'lock status1 request start shown red hands status2 alive1 run alive2 stop return'
        $gone = 'real-run: FAIL the banner went away during the run (run exit code {0})'
        $kept = "real-run: FAIL the test desk was not returned: *return*1*busy; $giveBack"
        $busy = { New-DeskReply 1 '' @('state.lock', 'is busy') }
        Assert-RealRun 'run fails' @{ run = { 5 } } 5 $all @($waiting)
        Assert-RealRun 'run crashes' @{ run = { -1073741819 } } -1073741819 $all @($waiting)
        Assert-RealRun 'run fails, desk held before' @{ status1 = { New-DeskReply 0 (New-DeskStatus -Test $me) }; run = { 5 } } 5 'lock status1 start shown red hands status2 alive1 run alive2 stop' @()
        Assert-RealRun 'run fails, no desk' @{ run = { 5 } } 5 'lock start shown red hands alive1 run alive2 stop' @() ''
        Assert-RealRun 'banner gone' @{ alive2 = { $false } } 91 $all @($waiting, ($gone -f 0))
        Assert-RealRun 'banner gone, run fails' @{ alive2 = { $false }; run = { 5 } } 5 $all @($waiting, ($gone -f 5))
        Assert-RealRun 'banner unreadable, run fails' @{ alive2 = { throw 'x' }; run = { 5 } } 5 $all @($waiting, ($gone -f 5))
        Assert-RealRun 'desk kept' @{ return = $busy } 91 $all @($waiting, $kept)
        Assert-RealRun 'desk kept, run fails' @{ return = $busy; run = { 5 } } 5 $all @($waiting, $kept)
        Assert-RealRun 'desk already gone' @{ return = { New-DeskReply 3 } } 91 $all @($waiting, "real-run: FAIL the test desk was not returned: *return*3; $giveBack")
        Assert-RealRun 'return throws' @{ return = { throw 'no exe' } } 91 $all @($waiting, "real-run: FAIL the test desk was not returned: no exe; $giveBack")
        Assert-RealRun 'banner gone, desk kept' @{ alive2 = { $false }; return = $busy } 91 $all @($waiting, ($gone -f 0), $kept)
        Assert-RealRun 'banner gone, desk kept, run fails' @{ alive2 = { $false }; return = $busy; run = { 5 } } 5 $all @($waiting, ($gone -f 5), $kept)
        Assert-RealRun 'banner cannot be stopped' @{ stop = { throw 'stuck' } } 91 $all @($waiting, 'real-run: FAIL the banner was not stopped: stuck')
        Assert-RealRun 'banner cannot be stopped, run fails' @{ stop = { throw 'stuck' }; run = { 5 } } 5 $all @($waiting, 'real-run: FAIL the banner was not stopped: stuck')
    }
    'banner line comes'       = {
        Assert-BannerWait "'noise'; 'banner shown n=2'; 'banner red'; Start-Sleep 60" { param($child)
            $got = Wait-ProcessLine $child 'banner shown' 60
            Assert ($got -ceq '') "shown: '$got'"
            $got = Wait-ProcessLine $child 'banner red' 60
            Assert ($got -ceq '') "red: '$got'"
            Assert (Test-LineProcess $child) 'the child is reported gone'
            Stop-LineProcess $child
            Assert (-not (Test-LineProcess $child)) 'the child is reported alive after the stop'
        }
    }
    'banner ends without the line' = {
        Assert-BannerWait "'noise'" { param($child)
            $got = Wait-ProcessLine $child 'banner shown' 60
            Assert ($got -clike '*process ended*') "'$got'"
            $child.Process.WaitForExit()
            Assert (-not (Test-LineProcess $child)) 'the child is reported alive'
        }
        $child = Start-LineProcess @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'real-run-banner.ps1'), '-ParentId', $noProcess)
        try {
            $got = Wait-ProcessLine $child 'banner shown' 60
            Assert ($got -clike "error cannot open the parent process $noProcess*") "'$got'"
        }
        finally { Stop-LineProcess $child }
    }
    'banner line comes too late' = {
        Assert-BannerWait "'ready'; 1..60 | ForEach-Object { Start-Sleep -Milliseconds 100; 'noise' }; 'banner shown n=1'; Start-Sleep 60" { param($child)
            $got = Wait-ProcessLine $child 'ready' 60
            Assert ($got -ceq '') "ready: '$got'"
            $got = Wait-ProcessLine $child 'banner shown' 1
            Assert ($got -clike '*no*1 s*') "'$got'"
            # The read that was still open at the timeout must serve the next wait.
            $got = Wait-ProcessLine $child 'banner shown' 60
            Assert ($got -ceq '') "after a timeout: '$got'"
            $got = Wait-ProcessLine $child 'banner red' 1
            Assert ($got -clike '*no*1 s*') "silent child: '$got'"
        }
    }
    'run gets its arguments'  = {
        $words = @('-Quiet:x', '', 'a b', 'q"x', 'c:\tail dir\', '--', '--nocapture', "`u{5E2F}")
        $null = New-Item -ItemType Directory -Force $work
        $echo = Join-Path $work 'echo.ps1'
        Set-Content -LiteralPath $echo ". '$PSScriptRoot\real-run.ps1'
ConvertTo-Json -Compress -EscapeHandling EscapeNonAscii @((Get-Location).Path, @(Get-RawArguments `$PSCommandPath))
exit -1073741819"
        $start = Join-Path $work 'start.ps1'
        Set-Content -LiteralPath $start ". '$PSScriptRoot\real-run.ps1'
`$run = Split-RunArguments @(Get-RawArguments `$PSCommandPath)
`$run.Command[0] = Resolve-RunCommand `$run.Command[0]
exit (Invoke-RunCommand `$run.Command)"
        Push-Location -LiteralPath $work
        try { $r = Invoke-Utf8Child pwsh (@('-NoProfile', '-File', $start, '--', 'pwsh', '-NoProfile', '-File', $echo) + $words) }
        finally { Pop-Location }
        Assert ($r.Code -eq -1073741819) "exit $($r.Code) $($r.Out) $($r.ErrLines)"
        $got = $r.Out | ConvertFrom-Json
        Assert ($got[0] -eq $work) "ran in $($got[0])"
        Assert (($got[1] -join '|') -ceq ($words -join '|')) "arguments $($got[1] -join '|')"
    }
    'run command cannot start' = {
        $null = New-Item -ItemType Directory -Force $work
        $broken = Join-Path $work 'broken.exe'
        Set-Content -LiteralPath $broken 'not a program'
        $e = $null
        try { $null = Invoke-RunCommand @($broken) } catch { $e = $_.Exception.GetBaseException() }
        Assert ($e -is [System.ComponentModel.Win32Exception]) "no start error: $e"
    }
    'hands reader'            = {
        $locked = $null
        try { $seen = Read-Hands } catch { $locked = $_.Exception.GetBaseException().Message }
        # A locked screen has no readable cursor; the reader must say so.
        if ($null -ne $locked) { Assert ($locked -clike '*cursor*') $locked; return }
        Assert ($seen.State -cmatch '\A-?\d+,-?\d+ [01]{254}\z') "state $($seen.State)"
        Assert ($seen.ButtonDown -is [bool]) "button $($seen.ButtonDown)"
    }
    'one run per worktree'    = {
        Assert ($runLockName -ceq "Local\areka-real-run-$((Split-Path -Leaf $repoRoot).ToLowerInvariant())") $runLockName
        $name = "Local\areka-real-run-selftest-$PID"
        # Open, not taken: the name must outlive the child for its lock to count as abandoned.
        $open = [System.Threading.Mutex]::new($false, $name)
        $child = Start-LineProcess @('-NoProfile', '-Command', ". '$PSScriptRoot\real-run.ps1'; `$lock = Enter-RunLock '$name'; `"taken `$(`$null -ne `$lock)`"; Start-Sleep 60")
        try {
            $got = Wait-ProcessLine $child 'taken True' 60
            Assert ($got -ceq '') "child: '$got'"
            Assert ($null -eq (Enter-RunLock $name)) 'taken twice'
            Stop-LineProcess $child
            $lock = Enter-RunLock $name
            Assert ($null -ne $lock) 'the lock of a killed process was not taken'
            $lock.ReleaseMutex()
        }
        finally { Stop-LineProcess $child; $open.Dispose() }
    }
    'desk names'              = {
        $main = (Invoke-Utf8Child git @('-C', $repoRoot, 'worktree', 'list', '--porcelain')).Out -split '\r?\n' | Select-Object -First 1
        Push-Location -LiteralPath $PSScriptRoot
        try { $names = Get-DeskNames } finally { Pop-Location }
        Assert ($names.Id -ceq (Split-Path -Leaf $repoRoot)) "id $($names.Id)"
        Assert ("worktree $($names.Repo)" -ceq "worktree $(Split-Path -Leaf $main)") "repo $($names.Repo)"
    }
    'tool refuses bad arguments' = {
        Assert-RunRefusal @() 'no -- *'
        Assert-RunRefusal @('no-such-tool') 'no -- *'
        Assert-RunRefusal @('--') 'no command after --'
        Assert-RunRefusal @('-Quiet:x', '--', 'no-such-tool') 'unknown argument: -Quiet:x'
        Assert-RunRefusal @('-Desk', '', '--', 'no-such-tool') '-Desk needs *'
    }
    'tool refuses a missing command' = {
        Assert-RunRefusal @('--', 'no-such-tool', '--', '-Quiet:x', '', 'a "b"') 'command not found: no-such-tool*'
        Assert-RunRefusal @('--', 'no-such-tool*') 'command not found: no-such-tool[*]*'
        Assert-RunRefusal @('--', "no-`u{5E2F}") 'command not found: no-\u5E2F*'
        Assert-RunRefusal @('--', (Join-Path $PSScriptRoot 'real-run.ps1')) 'command not found: *real-run.ps1*'
        Assert-RunRefusal @('-Desk', 'x', '--', 'no-such-tool') 'command not found: no-such-tool*'
    }
    'tool refuses without a desk app' = {
        Assert-RunRefusal @('-Desk', 'x', '--', 'pwsh') 'AREKA_IMPL_WATCH_HOME *'
        Assert-RunRefusal @('-Desk', 'x', '--', 'pwsh') '*areka-impl-watch.exe*' $PSScriptRoot
    }
    'tool refuses bad desk names' = {
        # An empty file stands in for the desk app: it can never start.
        $fakeHome = Join-Path $work 'desk'
        $badName = Join-Path $work 'bad name'
        $null = New-Item -ItemType Directory -Force $fakeHome
        $null = New-Item -ItemType File -Force (Join-Path $fakeHome 'areka-impl-watch.exe')
        $r = Invoke-Utf8Child git @('init', '--quiet', $badName)
        Assert ($r.Code -eq 0) "git init: $($r.ErrLines)"
        Assert-RunRefusal @('-Desk', 'x', '--', 'pwsh') '*bad name*' $fakeHome $badName
        $gitDirBefore = $env:GIT_DIR
        try {
            $env:GIT_DIR = Join-Path $work 'nowhere'
            Assert-RunRefusal @('-Desk', 'x', '--', 'pwsh') 'git rev-parse *' $fakeHome
        }
        finally { $env:GIT_DIR = $gitDirBefore }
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
finally {
    foreach ($f in $forms) { $f.Dispose() }
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
exit ([int]($failed -gt 0))
