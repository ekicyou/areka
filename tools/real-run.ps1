<#
.SYNOPSIS
  Functions for running one real-machine run under the hands-off banner (load only).

.DESCRIPTION
  Dot-source to get the functions (shows no window, sends no input, prints nothing):
    . (Join-Path $PSScriptRoot 'real-run.ps1')

    Split-RunArguments  the wrapper's own arguments and the command of the run
                          [-Desk "<purpose>"] -- <command> [args...]
                        Throws on anything else.
    Wait-HandsOff       waits until the mouse and keyboard stay unused for 3 seconds, at most 90
    Read-DeskStatus     what the output of "areka-impl-watch.exe status" says about one session
    Invoke-RealRun      desk, banner, hands-off wait, the run and the cleanup, in that order;
                        everything outside goes through a table of script blocks
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tool-common.ps1')

# $Argv: the raw command line after the script path. $args would split an argument like -Quiet:x in two.
# Returns @{ Purpose = '' without -Desk; Command = [string[]] }.
function Split-RunArguments([string[]]$Argv) {
    $at = [Array]::IndexOf($Argv, '--')
    if ($at -lt 0) { throw 'no -- before the command of the run' }
    $own = @($Argv | Select-Object -First $at)
    [string[]]$command = @($Argv | Select-Object -Skip ($at + 1))
    $purpose = ''
    if ($own.Count -gt 0) {
        if ($own[0] -ne '-Desk') { throw "unknown argument: $($own[0])" }
        if ($own.Count -lt 2 -or [string]::IsNullOrWhiteSpace($own[1])) { throw '-Desk needs a text that says what the run is' }
        if ($own.Count -gt 2) { throw "unknown argument: $($own[2])" }
        $purpose = $own[1]
    }
    if ($command.Count -eq 0 -or -not $command[0]) { throw 'no command after --' }
    @{ Purpose = $purpose; Command = $command }
}

# $Read -> @{ State = [string]; ButtonDown = [bool] }, throws when it cannot read; State holds the
# cursor position and the state of every key. $Clock -> milliseconds. $Sleep takes milliseconds.
# Returns '' when the run may start, else the reason. A key reported down all the time does not
# change State, so it does not count as use.
function Wait-HandsOff([scriptblock]$Read, [scriptblock]$Clock, [scriptblock]$Sleep) {
    $start = $quietSince = & $Clock
    $last = ''
    while ($true) {
        try {
            $seen = & $Read
            $state = [string]$seen.State
            $buttonDown = [bool]$seen.ButtonDown
        }
        catch { return "cannot read the mouse and keyboard: $($_.Exception.GetBaseException().Message)" }
        $now = & $Clock
        # Ordinal: -ne ignores some characters.
        if ($buttonDown -or -not [string]::Equals($state, $last)) { $quietSince = $now }
        $last = $state
        if ($now - $quietSince -ge 3000) { return '' }
        if ($now - $start -ge 90000) { return 'the mouse or keyboard was still in use after 90 s' }
        & $Sleep 100
    }
}

# $Text: the whole output of status. Returns @{ WatchAlive; TestMine; TestQueued; MergeMine } of
# [bool]; what the text does not say is $false.
function Read-DeskStatus([string]$Text, [string]$Id, [string]$Repo) {
    $lines = $Text -split '\r?\n'
    # status prints "none" for nobody, so an id of that name cannot be told apart.
    $isMine = { param([string]$Pattern)
        $Id -ne 'none' -and @($lines | Where-Object { $_ -cmatch $Pattern -and ($Matches[1] -split ',') -contains $Id }).Count -gt 0
    }
    @{
        # A mark after "working" (absent, awaiting-watch) means that the watch is not there.
        WatchAlive = @($lines | Where-Object { $_ -cmatch '^(\S+) (\S+) working$' -and $Matches[1] -eq $Id -and $Matches[2] -ceq $Repo }).Count -gt 0
        TestMine   = & $isMine '^participants=.* test=(\S+)'
        TestQueued = & $isMine '^test: .*\bqueue=(\S+)'
        MergeMine  = & $isMine '^merge \S+: holder=(\S+)'
    }
}

# Runs $Command once under the banner; with $Purpose it holds the exclusive-test desk meanwhile.
# Returns 90 = the run did not start, the run's own code when that is not 0, 91 = the run ended with
# 0 but the banner or the desk failed, else 0. $Ops, called only when needed ('' = no trouble):
#   Desk { [string[]] arguments of areka-impl-watch -> @{ Code; Out; ErrLines } }
#   Lock { -> [bool] }                 Run { [string[]] command -> exit code, throws if it cannot start }
#   BannerStart { -> handle }          BannerWait { handle, head of the line, seconds -> '' or a reason }
#   BannerAlive { handle -> [bool] }   BannerStop { handle }
#   HandsOff { -> '' or a reason }     Say { one line }
function Invoke-RealRun([string[]]$Command, [string]$Purpose, [string]$Id, [string]$Repo, [hashtable]$Ops) {
    $exe = "$env:AREKA_IMPL_WATCH_HOME\areka-impl-watch.exe"
    # A line that cannot be printed must not change the exit code or skip the cleanup.
    $say = { param([string]$Line) try { $null = & $Ops.Say (Show-Ascii "real-run: $Line" 0) } catch { } }
    $reasonOf = { param($Failure) $Failure.Exception.GetBaseException().Message }
    $deskFailure = { param([string]$Verb, $Reply)
        "areka-impl-watch $Verb exited with $($Reply.Code) $($Reply.Out) $($Reply.ErrLines)".Trim() -replace '\s+', ' '
    }
    $readDesk = {
        $reply = & $Ops.Desk @('status')
        if ($reply.Code -ne 0) { throw (& $deskFailure 'status' $reply) }
        Read-DeskStatus $reply.Out $Id $Repo
    }
    $noWatch = "no live watch for ${Id}; run in the background: `"$exe`" watch --id $Id --repo $Repo"

    $banner = $null
    $requested = $ran = $failed = $false
    $code = 90
    try {
        if (-not (& $Ops.Lock)) { throw 'another real-run of this worktree is already running' }
        if ($Purpose) {
            $desk = & $readDesk
            if ($desk.MergeMine) { throw "$Id holds the merge desk" }
            if ($desk.TestQueued) { throw "$Id is already in the queue for the test desk" }
            if (-not $desk.WatchAlive) { throw $noWatch }
            if (-not $desk.TestMine) {
                & $say 'waiting for the test desk'
                $requested = $true
                $reply = & $Ops.Desk @('request', '--id', $Id, '--repo', $Repo, '--desk', 'test', '--purpose', $Purpose, '--wait')
                if ($reply.Code -ne 0) {
                    # 3 = refused or already gone; cancel would then drop another request of this session.
                    if ($reply.Code -eq 3) { $requested = $false }
                    throw (& $deskFailure 'request' $reply)
                }
            }
        }
        $banner = & $Ops.BannerStart
        $why = & $Ops.BannerWait $banner 'banner shown' 60
        if ($why) { throw "the banner was not shown: $why" }
        $why = & $Ops.BannerWait $banner 'banner red' 30
        if ($why) { throw "the banner did not turn red: $why" }
        $why = & $Ops.HandsOff
        if ($why) { throw $why }
        if ($Purpose) {
            $desk = & $readDesk
            if (-not $desk.WatchAlive) { throw $noWatch }
            if (-not $desk.TestMine) { throw "$Id no longer holds the test desk" }
        }
        if (-not (& $Ops.BannerAlive $banner)) { throw 'the banner went away before the run' }

        # Set before the call: Ctrl+C during the run skips the catch and must still count as started.
        $ran = $true
        try { $code = [int](& $Ops.Run $Command | Select-Object -Last 1) } catch { $ran = $false; throw }
        $alive = try { & $Ops.BannerAlive $banner } catch { $false }
        if (-not $alive) {
            $failed = $true
            & $say "FAIL the banner went away during the run (run exit code $code)"
        }
    }
    catch { & $say "not started: $(& $reasonOf $_)" }
    finally {
        if ($null -ne $banner) {
            try { $null = & $Ops.BannerStop $banner }
            catch {
                $failed = $true
                & $say "FAIL the banner was not stopped: $(& $reasonOf $_)"
            }
        }
        if ($requested) {
            $giveBack = $ran ? @('return', '--id', $Id, '--desk', 'test') : @('cancel', '--id', $Id)
            try {
                $reply = & $Ops.Desk $giveBack
                # cancel ends with 3 when there is nothing left to drop.
                if ($reply.Code -ne 0 -and ($ran -or $reply.Code -ne 3)) { throw (& $deskFailure $giveBack[0] $reply) }
            }
            catch {
                $failed = $true
                & $say "FAIL the test desk was not returned: $(& $reasonOf $_); run: `"$exe`" $giveBack"
            }
        }
    }
    if ($ran -and $code -eq 0 -and $failed) { return 91 }
    $code
}
