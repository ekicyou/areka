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
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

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
